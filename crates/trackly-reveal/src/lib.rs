//! Общее ядро «показать сетевой путь в Проводнике» (G-11, Фаза 49).
//!
//! Адрес приходит из ссылки чужого сообщения чата, то есть недоверенный. Крейт:
//! 1. строго разбирает его (`parse_share_path`) — только `\\host\share[\...]` и
//!    `file://host/share[/...]`; всё прочее отклоняется ДО запуска процесса;
//! 2. строит чистый план запуска (`plan_reveal`) — в Windows это `explorer.exe` с одним
//!    аргументом `/select,"<unc>"` и для файла, и для папки: Проводник открывает родителя
//!    и выделяет объект, но сам объект не открывает и не исполняет. Голого пути («открыть
//!    объект») в аргументах нет никогда (WR-02): вид пути не запрашивается по SMB, поэтому
//!    нет ни гонки «каталог подменили файлом», ни папок-ярлыков `name.{CLSID}`;
//! 3. исполняет только построенный план (`reveal_share_path`).
//!
//! Путь не логируется и не входит в тексты ошибок: он может нести имя сервера
//! организации, а обращение к нему — утечка NTLM.

use std::fmt;

/// Максимальная длина входа в code point (паритет с грамматикой D-19).
pub const INPUT_MAX_CHARS: usize = 2048;

/// Ошибка показа пути. Тексты не содержат путь.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevealError {
    /// Вход не прошёл строгий разбор.
    Invalid,
    /// ОС не поддерживает показ сетевых путей.
    Unsupported,
    /// macOS: общая папка не смонтирована.
    NotMounted,
    /// Процесс не удалось запустить.
    Failed,
}

impl fmt::Display for RevealError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Invalid => "Недопустимый сетевой путь",
            Self::Unsupported => "Открытие сетевых путей поддерживается только в Windows",
            Self::NotMounted => "Общая папка не подключена в системе",
            Self::Failed => "Не удалось открыть путь",
        })
    }
}

impl std::error::Error for RevealError {}

/// Разобранный сетевой путь.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharePath {
    pub host: String,
    pub share: String,
    pub rest: Vec<String>,
}

impl SharePath {
    /// Канонический UNC: `\\host\share[\rest...]`.
    pub fn as_unc(&self) -> String {
        let mut s = format!("\\\\{}\\{}", self.host, self.share);
        for seg in &self.rest {
            s.push('\\');
            s.push_str(seg);
        }
        s
    }
}

/// Запрещённая кодовая точка (управляющие, пробельные кроме U+0020, bidi, BOM).
fn is_forbidden_cp(c: char) -> bool {
    let u = c as u32;
    u < 0x20
        || (0x7F..=0x9F).contains(&u)
        || u == 0xA0
        || u == 0x1680
        || (0x2000..=0x200F).contains(&u)
        || (0x2028..=0x202F).contains(&u)
        || (0x205F..=0x206F).contains(&u)
        || u == 0x3000
        || u == 0xFEFF
}

fn is_loopback_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    let h = h.trim_end_matches('.');
    h.is_empty()
        || h == "localhost"
        || h == "::1"
        || h == "[::1]"
        || h == "::"
        || h == "[::]"
        || h == "0.0.0.0"
        || h.starts_with("127.")
        || h.ends_with(".ipv6-literal.net")
}

fn valid_host(host: &str) -> bool {
    if host.is_empty() || host == "." || host == "?" || is_loopback_host(host) {
        return false;
    }
    // Одиночная буква — диск, не хост.
    if host.chars().count() == 1 && host.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    !host.chars().any(|c| {
        is_forbidden_cp(c)
            || c == ' '
            || matches!(
                c,
                ':' | '@' | '%' | '/' | '\\' | '"' | '<' | '>' | '|' | '*' | '?' | '[' | ']'
            )
    })
}

fn valid_segment(seg: &str) -> bool {
    if seg.is_empty() || seg == "." || seg == ".." {
        return false;
    }
    // Windows срезает хвостовые пробелы и точки: `..  ` = `..`.
    if seg.ends_with(' ') || seg.ends_with('.') || seg.starts_with(' ') {
        return false;
    }
    !seg.chars().any(|c| {
        is_forbidden_cp(c) || matches!(c, '"' | '<' | '>' | '|' | '*' | '?' | ':' | '/' | '\\')
    })
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Процентное декодирование сегмента file:// в UTF-8.
fn percent_decode(seg: &str) -> Result<String, RevealError> {
    let b = seg.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = b.get(i + 1).copied().and_then(hex);
            let l = b.get(i + 2).copied().and_then(hex);
            match (h, l) {
                (Some(h), Some(l)) => out.push(h * 16 + l),
                _ => return Err(RevealError::Invalid),
            }
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| RevealError::Invalid)
}

fn build(host: &str, segs: Vec<String>) -> Result<SharePath, RevealError> {
    if !valid_host(host) || segs.is_empty() || !segs.iter().all(|s| valid_segment(s)) {
        return Err(RevealError::Invalid);
    }
    let mut it = segs.into_iter();
    let share = it.next().ok_or(RevealError::Invalid)?;
    Ok(SharePath {
        host: host.to_string(),
        share,
        rest: it.collect(),
    })
}

/// Строгий разбор `\\host\share[\...]` и `file://host/share[/...]`.
pub fn parse_share_path(input: &str) -> Result<SharePath, RevealError> {
    if input.is_empty() || input.chars().count() > INPUT_MAX_CHARS {
        return Err(RevealError::Invalid);
    }
    if input.chars().any(is_forbidden_cp) {
        return Err(RevealError::Invalid);
    }
    if let Some(rest) = input.strip_prefix("\\\\") {
        let rest = rest.strip_suffix('\\').unwrap_or(rest);
        let mut parts = rest.split('\\');
        let host = parts.next().unwrap_or("");
        let segs: Vec<String> = parts.map(str::to_string).collect();
        return build(host, segs);
    }
    let lower = input.get(..7).map(str::to_ascii_lowercase);
    if lower.as_deref() == Some("file://") {
        let rest = &input[7..];
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        let mut parts = rest.split('/');
        let host = parts.next().unwrap_or("");
        let mut segs = Vec::new();
        for p in parts {
            segs.push(percent_decode(p)?);
        }
        return build(host, segs);
    }
    Err(RevealError::Invalid)
}

/// Платформа исполнения плана.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Other,
}

/// План запуска процесса.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevealPlan {
    pub program: String,
    pub args: Vec<String>,
    /// Windows: аргумент передаётся как есть (`raw_arg`), кавычки не удваиваются.
    pub raw_windows_arg: bool,
}

/// Запасной каталог Windows, если `SystemRoot`/`windir` не заданы или не абсолютны.
const WINDOWS_DIR_FALLBACK: &str = "C:\\Windows";

/// Finder показывает объект через системный `open`, по абсолютному пути (WR-03).
const MACOS_OPEN: &str = "/usr/bin/open";

/// Абсолютный Windows-путь вида `X:\...` без кавычек.
fn is_windows_abs_dir(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' && !s.contains('"')
}

/// Абсолютный путь к `explorer.exe` от каталога Windows (WR-03). Имя без каталога
/// искалось бы сначала в каталоге приложения — portable-папка доступна на запись,
/// и подложенный там `explorer.exe` запустился бы вместо системного.
fn explorer_program_from(windows_dir: Option<&str>) -> String {
    let root = windows_dir
        .filter(|d| is_windows_abs_dir(d))
        .unwrap_or(WINDOWS_DIR_FALLBACK);
    format!("{}\\explorer.exe", root.trim_end_matches('\\'))
}

/// Каталог Windows из окружения: `SystemRoot`, затем `windir`.
fn explorer_program() -> String {
    let dir = std::env::var("SystemRoot")
        .ok()
        .filter(|d| is_windows_abs_dir(d))
        .or_else(|| std::env::var("windir").ok());
    explorer_program_from(dir.as_deref())
}

/// Строит план без запуска процессов; из окружения читается только каталог Windows.
pub fn plan_reveal(
    path: &SharePath,
    platform: Platform,
    volume_mounted: bool,
) -> Result<RevealPlan, RevealError> {
    match platform {
        Platform::Windows => {
            // Всегда «выделить в родителе», в том числе для папки (WR-02).
            let arg = format!("/select,\"{}\"", path.as_unc());
            Ok(RevealPlan {
                program: explorer_program(),
                args: vec![arg],
                raw_windows_arg: true,
            })
        }
        Platform::MacOs => {
            if !volume_mounted {
                return Err(RevealError::NotMounted);
            }
            Ok(RevealPlan {
                program: MACOS_OPEN.to_string(),
                args: vec!["-R".to_string(), volumes_path(path)],
                raw_windows_arg: false,
            })
        }
        Platform::Other => Err(RevealError::Unsupported),
    }
}

fn volumes_path(path: &SharePath) -> String {
    let mut s = format!("/Volumes/{}", path.share);
    for seg in &path.rest {
        s.push('/');
        s.push_str(seg);
    }
    s
}

fn current_platform() -> Platform {
    if cfg!(windows) {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::MacOs
    } else {
        Platform::Other
    }
}

/// Показывает сетевой путь в Проводнике/Finder. Путь не логируется.
pub fn reveal_share_path(input: &str) -> Result<(), RevealError> {
    let path = parse_share_path(input)?;
    let platform = current_platform();
    let mounted =
        platform == Platform::MacOs && std::path::Path::new(&volumes_path(&path)).exists();
    let plan = plan_reveal(&path, platform, mounted)?;
    run_plan(&plan)
}

fn run_plan(plan: &RevealPlan) -> Result<(), RevealError> {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(&plan.program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if plan.raw_windows_arg {
            for a in &plan.args {
                cmd.raw_arg(a);
            }
        } else {
            cmd.args(&plan.args);
        }
    }
    #[cfg(not(windows))]
    {
        cmd.args(&plan.args);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Код возврата explorer.exe не ждём: он равен 1 и при успехе.
    cmd.spawn().map(|_| ()).map_err(|_| RevealError::Failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_unc_and_file() {
        let p = parse_share_path(r"\\srv\docs\a.txt").unwrap();
        assert_eq!((p.host.as_str(), p.share.as_str()), ("srv", "docs"));
        assert_eq!(p.as_unc(), r"\\srv\docs\a.txt");
        let p = parse_share_path("file://srv/docs/a%20b.txt").unwrap();
        assert_eq!(p.as_unc(), r"\\srv\docs\a b.txt");
        assert_eq!(
            parse_share_path("FILE://srv/docs/x").unwrap().as_unc(),
            r"\\srv\docs\x"
        );
        assert_eq!(parse_share_path(r"\\srv\docs").unwrap().rest.len(), 0);
    }

    #[test]
    fn rejects_bad_inputs() {
        let long = format!(r"\\srv\docs\{}", "a".repeat(2100));
        let bad: Vec<&str> = vec![
            r"\\srv",
            r"\\localhost\c$",
            r"\\127.0.0.1\x",
            r"\\.\pipe\x",
            r"\\?\C:\x",
            "file:///C:/x",
            "file://localhost/x",
            r"C:\x",
            r"\\srv\docs\..\x",
            r"\\srv\docs\a*.txt",
            r"\\srv\docs\a?.txt",
            r"\\srv\docs\a:ads",
            "\\\\srv\\docs\\\"x",
            "file://srv/docs/%2e%2e/x",
            "file://srv/docs/a%5Cb",
            "file://srv/docs/a%2Fb",
            "file://srv/docs/%00",
            "file://srv/docs/%ff",
            "\\\\srv\\docs\\a\nb",
            "",
            &long,
            r"\\\docs\x",
            r"\\c\docs\x",
            "http://srv/docs",
        ];
        for b in bad {
            assert_eq!(
                parse_share_path(b),
                Err(RevealError::Invalid),
                "должен быть отказ: {}",
                &b.chars().take(40).collect::<String>()
            );
        }
    }

    #[test]
    fn windows_argument_shape_invariant() {
        let inputs = [
            r"\\srv\docs\a.txt",
            r"\\srv\docs",
            "file://srv/docs/a%20b.txt",
            r"\\srv\docs\sub\dir\",
        ];
        for i in inputs {
            let p = parse_share_path(i).unwrap();
            let unc = p.as_unc();
            let plan = plan_reveal(&p, Platform::Windows, false).unwrap();
            // Абсолютный путь, а не поиск по каталогу приложения (WR-03).
            assert!(is_windows_abs_dir(&plan.program), "не абсолютный путь");
            assert!(plan.program.ends_with("\\explorer.exe"));
            assert!(plan.raw_windows_arg);
            // Ровно один аргумент и только форма «выделить»: и для файла, и для папки
            // (WR-02) — голого пути «открыть объект» нет.
            assert_eq!(plan.args, vec![format!("/select,\"{unc}\"")]);
            let a = &plan.args[0];
            assert!(!a.starts_with("\\\\") && !a.starts_with('"'));
            assert!(!a.ends_with("\\\""));
        }
    }

    #[test]
    fn macos_and_other_platforms() {
        let p = parse_share_path(r"\\srv\docs\a.txt").unwrap();
        assert_eq!(
            plan_reveal(&p, Platform::MacOs, false),
            Err(RevealError::NotMounted)
        );
        let plan = plan_reveal(&p, Platform::MacOs, true).unwrap();
        assert_eq!(plan.program, "/usr/bin/open");
        assert_eq!(plan.args, vec!["-R", "/Volumes/docs/a.txt"]);
        assert_eq!(
            plan_reveal(&p, Platform::Other, true),
            Err(RevealError::Unsupported)
        );
    }

    #[test]
    fn explorer_path_is_absolute() {
        assert_eq!(
            explorer_program_from(Some(r"D:\WIN\")),
            r"D:\WIN\explorer.exe"
        );
        assert_eq!(
            explorer_program_from(Some(r"C:\Windows")),
            r"C:\Windows\explorer.exe"
        );
        for bad in [None, Some(""), Some("."), Some(r"\\srv\w"), Some("rel\\w")] {
            assert_eq!(explorer_program_from(bad), r"C:\Windows\explorer.exe");
        }
    }

    #[test]
    fn error_texts_have_no_path() {
        for e in [
            RevealError::Invalid,
            RevealError::Unsupported,
            RevealError::NotMounted,
            RevealError::Failed,
        ] {
            assert!(!e.to_string().contains('\\'));
        }
    }

    #[test]
    fn invalid_input_never_spawns() {
        assert_eq!(
            reveal_share_path(r"C:\Windows\x.exe"),
            Err(RevealError::Invalid)
        );
    }
}
