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
//! macOS (WR-04): путь на Mac строится только от точки монтирования smbfs, у которой
//! источник (`f_mntfromname`) совпадает с `//[user@]host/share` из ссылки. Имя шары из
//! ссылки само по себе в `/Volumes/<share>` не превращается: иначе `\\любой\docs\…`
//! показал бы чужой том `docs`, а `\\любой\Macintosh HD\…` — локальный диск. Нет такого
//! монтирования — `NotMounted`; канонический путь обязан остаться внутри точки
//! монтирования (симлинки наружу — `Invalid`); объекта нет — `NotFound`.
//!
//! Путь не логируется и не входит в тексты ошибок: он может нести имя сервера
//! организации, а обращение к нему — утечка NTLM.

use std::fmt;

/// Максимальная длина входа в code point (паритет с грамматикой D-19).
pub const INPUT_MAX_CHARS: usize = 2048;

/// macOS: ожидание `canonicalize` по smbfs — «мёртвое» монтирование не держит клик (IN-03).
#[cfg(target_os = "macos")]
const MAC_STAT_TIMEOUT_SECS: u64 = 3;

/// Ошибка показа пути. Тексты не содержат путь.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevealError {
    /// Вход не прошёл строгий разбор.
    Invalid,
    /// ОС не поддерживает показ сетевых путей.
    Unsupported,
    /// macOS: общая папка (этот host + share) не смонтирована.
    NotMounted,
    /// macOS: шара смонтирована, но объекта по пути в ней нет.
    NotFound,
    /// Процесс не удалось запустить.
    Failed,
}

impl fmt::Display for RevealError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Invalid => "Недопустимый сетевой путь",
            Self::Unsupported => "Открытие сетевых путей поддерживается только в Windows и macOS",
            Self::NotMounted => "Общая папка не подключена в системе",
            Self::NotFound => "Файл или папка не найдены в подключённой общей папке",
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

/// Числовая запись IPv4 в духе `inet_aton`: части через точку, каждая — десятичное число
/// или `0x`-hex (WR-05). Такие хосты Windows понимает как адрес (`2130706433`,
/// `0x7f000001`, `0177.0.0.1`, `0` = 127.0.0.1/0.0.0.0).
fn is_numeric_ipv4_like(h: &str) -> bool {
    !h.is_empty()
        && h.split('.').all(|p| match p.strip_prefix("0x") {
            Some(x) => x.bytes().all(|b| b.is_ascii_hexdigit()),
            None => !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()),
        })
}

/// Канонический dotted-quad: ровно 4 десятичных октета 0..=255 без ведущих нулей.
fn canonical_quad(h: &str) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut n = 0;
    for p in h.split('.') {
        if n == 4
            || p.is_empty()
            || p.len() > 3
            || !p.bytes().all(|b| b.is_ascii_digit())
            || (p.len() > 1 && p.starts_with('0'))
        {
            return None;
        }
        out[n] = p.parse().ok()?;
        n += 1;
    }
    (n == 4).then_some(out)
}

/// Хост-петля, локальное устройство или неканоническая числовая запись (WR-05):
/// `localhost*`, `127.0.0.0/8`, `0.0.0.0/8`, любые не-dotted-quad числовые формы IPv4,
/// IPv6-литералы (любой `:`, в т.ч. `::1`) и `*.ipv6-literal.net`, псевдохосты
/// `wsl$`, `wsl.localhost`, `tsclient`, а также `.`/`?`; хвостовые точки срезаются.
/// Правила совпадают у `trackly-reveal`, `im_link` и JS-зеркала `docSchema.ts`.
fn is_loopback_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    let h = h.trim_end_matches('.');
    if is_numeric_ipv4_like(h) {
        // Разрешена только каноническая запись вне 0.0.0.0/8 и 127.0.0.0/8.
        return !matches!(canonical_quad(h), Some([o, ..]) if o != 0 && o != 127);
    }
    h.is_empty()
        || h == "?"
        || h.starts_with("localhost")
        || h == "wsl$"
        || h == "wsl.localhost"
        || h == "tsclient"
        || h.contains(':')
        || h == "[::1]"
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
    mac_local: Option<&str>,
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
            // Локальный путь даёт только `resolve_mac` (от проверенной точки монтирования).
            let local = mac_local.ok_or(RevealError::NotMounted)?;
            if !local.starts_with('/') || local == "/" {
                return Err(RevealError::Invalid);
            }
            Ok(RevealPlan {
                program: MACOS_OPEN.to_string(),
                args: vec!["-R".to_string(), local.to_string()],
                raw_windows_arg: false,
            })
        }
        Platform::Other => Err(RevealError::Unsupported),
    }
}

/// Смонтированная ФС (из `getfsstat`).
#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct MountEntry {
    from: String,
    on: String,
    fstype: String,
}

/// Хост для сравнения: нижний регистр, без хвостовых точек.
#[cfg(any(target_os = "macos", test))]
fn norm_host(h: &str) -> String {
    h.to_ascii_lowercase().trim_end_matches('.').to_string()
}

/// `//[user[:pw]@]host/share` → (host, share). Подпуть, порт или иная форма — `None`:
/// при сомнении отказ, а не догадка.
#[cfg(any(target_os = "macos", test))]
fn parse_smb_from(from: &str) -> Option<(String, String)> {
    let rest = from.strip_prefix("//")?;
    let (authority, share) = rest.split_once('/')?;
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    if host.is_empty() || host.contains(':') || share.is_empty() || share.contains('/') {
        return None;
    }
    let share = percent_decode(share).ok()?;
    Some((norm_host(host), share))
}

/// Точка монтирования smbfs ровно этой шары этого хоста (без учёта регистра).
#[cfg(any(target_os = "macos", test))]
fn find_smb_mount<'a>(path: &SharePath, mounts: &'a [MountEntry]) -> Option<&'a MountEntry> {
    let host = norm_host(&path.host);
    mounts.iter().find(|m| {
        m.fstype.eq_ignore_ascii_case("smbfs")
            && m.on.starts_with('/')
            && m.on != "/"
            && parse_smb_from(&m.from)
                .is_some_and(|(h, sh)| h == host && sh.to_lowercase() == path.share.to_lowercase())
    })
}

/// Путь внутри точки монтирования (до канонизации).
#[cfg(any(target_os = "macos", test))]
fn local_target(mount_on: &str, rest: &[String]) -> String {
    let mut s = mount_on.trim_end_matches('/').to_string();
    for seg in rest {
        s.push('/');
        s.push_str(seg);
    }
    s
}

/// Канонический путь не вышел за точку монтирования (симлинк на `/` и т.п.).
#[cfg(any(target_os = "macos", test))]
fn within_mount(canon: &str, mount_on: &str) -> bool {
    let on = mount_on.trim_end_matches('/');
    !on.is_empty() && (canon == on || canon.strip_prefix(on).is_some_and(|r| r.starts_with('/')))
}

/// Байты C-строки из массива `c_char` до первого нуля.
#[cfg(target_os = "macos")]
fn c_chars_to_string(a: &[libc::c_char]) -> String {
    let bytes: Vec<u8> = a
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Список монтирований ядра. `MNT_NOWAIT` — без обращения к серверам, не виснет на
/// мёртвом smbfs. `getfsstat` пишет в свой буфер (в отличие от `getmntinfo`).
#[cfg(target_os = "macos")]
fn list_mounts() -> Vec<MountEntry> {
    // SAFETY: нулевой буфер — запрос числа монтирований.
    let n = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    if n <= 0 {
        return Vec::new();
    }
    let cap = n as usize + 8;
    let mut buf: Vec<libc::statfs> = Vec::with_capacity(cap);
    let Ok(bytes) = libc::c_int::try_from(cap * std::mem::size_of::<libc::statfs>()) else {
        return Vec::new();
    };
    // SAFETY: буфер на `cap` элементов; ядро пишет не больше `bytes` байт.
    let got = unsafe { libc::getfsstat(buf.as_mut_ptr(), bytes, libc::MNT_NOWAIT) };
    if got <= 0 {
        return Vec::new();
    }
    // SAFETY: первые `got` (≤ cap) элементов заполнены ядром.
    unsafe { buf.set_len((got as usize).min(cap)) };
    buf.iter()
        .map(|s| MountEntry {
            from: c_chars_to_string(&s.f_mntfromname),
            on: c_chars_to_string(&s.f_mntonname),
            fstype: c_chars_to_string(&s.f_fstypename),
        })
        .collect()
}

/// macOS: локальный путь объекта на смонтированной шаре этого хоста.
#[cfg(target_os = "macos")]
fn resolve_mac(path: &SharePath) -> Result<String, RevealError> {
    use std::sync::mpsc;
    use std::time::Duration;
    let mounts = list_mounts();
    let m = find_smb_mount(path, &mounts).ok_or(RevealError::NotMounted)?;
    let on = m.on.clone();
    let target = local_target(&on, &path.rest);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let canon = |p: &str| std::fs::canonicalize(p).map(|c| c.to_string_lossy().into_owned());
        let res = match (canon(&on), canon(&target)) {
            (Ok(on), Ok(t)) if within_mount(&t, &on) => Ok(t),
            (Ok(_), Ok(_)) => Err(RevealError::Invalid),
            (Ok(_), Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                Err(RevealError::NotFound)
            }
            _ => Err(RevealError::Failed),
        };
        let _ = tx.send(res);
    });
    rx.recv_timeout(Duration::from_secs(MAC_STAT_TIMEOUT_SECS))
        .unwrap_or(Err(RevealError::Failed))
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
    #[cfg(target_os = "macos")]
    let mac_local = Some(resolve_mac(&path)?);
    #[cfg(not(target_os = "macos"))]
    let mac_local: Option<String> = None;
    let plan = plan_reveal(&path, platform, mac_local.as_deref())?;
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
        // WR-05: канонический dotted-quad и «похожие на число» имена — допустимы.
        for ok in [
            r"\\192.0.2.10\share",
            r"\\cafe\share",
            r"\\1c-srv\share",
            r"\\wsl-srv\share",
            "file://192.0.2.10/share/a.txt",
        ] {
            assert!(parse_share_path(ok).is_ok(), "должен пройти: {ok}");
        }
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
            // WR-05: числовые формы IPv4, IPv6, локальные псевдохосты.
            r"\\2130706433\c$",
            r"\\0x7f000001\c$",
            r"\\0X7F000001\c$",
            r"\\0177.0.0.1\c$",
            r"\\0x7f.0.0.1\c$",
            r"\\0\c$",
            r"\\10.1\share",
            r"\\010.0.0.1\share",
            r"\\1.2.3.4.5\share",
            r"\\192.0.2.256\share",
            r"\\127.255.0.9\c$",
            r"\\0.1.2.3\c$",
            r"\\0.0.0.0\c$",
            r"\\0:0:0:0:0:0:0:1\c$",
            r"\\::1\c$",
            r"\\[::1]\c$",
            r"\\localhost6\c$",
            r"\\localhost.localdomain\c$",
            r"\\wsl$\Ubuntu\etc",
            r"\\WSL.LOCALHOST\Ubuntu\etc",
            r"\\tsclient\c\x",
            r"\\TSCLIENT.\c\x",
            "file://2130706433/c$/a",
            "file://0x7f000001/c$/a",
            "file://0/c$/a",
            "file://wsl$/Ubuntu/etc",
            "file://wsl.localhost/Ubuntu/etc",
            "file://tsclient/c/x",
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
            let plan = plan_reveal(&p, Platform::Windows, None).unwrap();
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
            plan_reveal(&p, Platform::MacOs, None),
            Err(RevealError::NotMounted)
        );
        let plan = plan_reveal(&p, Platform::MacOs, Some("/Volumes/docs-1/a.txt")).unwrap();
        assert_eq!(plan.program, "/usr/bin/open");
        assert_eq!(plan.args, vec!["-R", "/Volumes/docs-1/a.txt"]);
        for bad in ["/", "rel/a.txt"] {
            assert_eq!(
                plan_reveal(&p, Platform::MacOs, Some(bad)),
                Err(RevealError::Invalid)
            );
        }
        assert_eq!(
            plan_reveal(&p, Platform::Other, Some("/Volumes/docs/a.txt")),
            Err(RevealError::Unsupported)
        );
    }

    fn mnt(from: &str, on: &str, fstype: &str) -> MountEntry {
        MountEntry {
            from: from.into(),
            on: on.into(),
            fstype: fstype.into(),
        }
    }

    /// WR-04: точка монтирования ищется по источнику host+share, не по имени тома.
    #[test]
    fn mac_mount_matches_host_and_share() {
        let mounts = vec![
            mnt("/dev/disk3s1s1", "/", "apfs"),
            mnt("/dev/disk3s5", "/System/Volumes/Data", "apfs"),
            mnt("/dev/disk4s1", "/Volumes/docs", "msdos"),
            mnt("//user@srv-b/docs", "/Volumes/docs-1", "smbfs"),
            mnt("//GUEST:@SRV-A./My%20Share", "/Volumes/My Share", "smbfs"),
            mnt("//srv-a/sub/path", "/Volumes/path", "smbfs"),
            mnt("//srv-a:1445/port", "/Volumes/port", "smbfs"),
            // Не-smbfs ФС с похожим источником (FUSE и т.п.) — не шара.
            mnt("//srv-a/fake", "/Volumes/fake", "macfuse"),
        ];
        let on = |input: &str| {
            let p = parse_share_path(input).unwrap();
            find_smb_mount(&p, &mounts).map(|m| m.on.clone())
        };
        // Другой сервер с тем же именем шары и локальная флешка `docs` — не наш том.
        assert_eq!(on(r"\\srv-a\docs\report.xlsx"), None);
        assert_eq!(
            on(r"\\srv-b\docs\report.xlsx").as_deref(),
            Some("/Volumes/docs-1")
        );
        assert_eq!(on(r"\\SRV-B.\DOCS").as_deref(), Some("/Volumes/docs-1"));
        // Пользователь/пароль и процентное кодирование в источнике.
        assert_eq!(
            on(r"\\srv-a\my share\x").as_deref(),
            Some("/Volumes/My Share")
        );
        // Локальный диск под видом шары не находится.
        assert_eq!(on(r"\\srv-a\Macintosh HD\Users\x"), None);
        assert_eq!(on(r"\\srv-a\Data\x"), None);
        // Подпуть и порт в источнике — отказ (нет уверенности).
        assert_eq!(on(r"\\srv-a\sub\x"), None);
        assert_eq!(on(r"\\srv-a\port\x"), None);
        assert_eq!(on(r"\\srv-a\fake\x"), None);
    }

    /// Настоящий `getfsstat`: корень виден, несмонтированная шара — `NotMounted`
    /// (до запуска процесса, локальный путь не раскрывается).
    #[cfg(target_os = "macos")]
    #[test]
    fn mac_real_mount_table() {
        let mounts = list_mounts();
        assert!(mounts.iter().any(|m| m.on == "/"), "нет корня в {mounts:?}");
        assert_eq!(
            reveal_share_path(r"\\srv-not-mounted.invalid\Macintosh HD\Users"),
            Err(RevealError::NotMounted)
        );
    }

    #[test]
    fn mac_local_target_stays_inside_mount() {
        assert_eq!(
            local_target("/Volumes/docs-1", &["a".into(), "b.txt".into()]),
            "/Volumes/docs-1/a/b.txt"
        );
        assert_eq!(local_target("/Volumes/docs-1/", &[]), "/Volumes/docs-1");
        assert!(within_mount("/Volumes/docs-1/a", "/Volumes/docs-1"));
        assert!(within_mount("/Volumes/docs-1", "/Volumes/docs-1/"));
        assert!(!within_mount("/Volumes/docs-10/a", "/Volumes/docs-1"));
        assert!(!within_mount("/Users/x", "/Volumes/docs-1"));
        assert!(!within_mount("/", "/Volumes/docs-1"));
        assert!(!within_mount("/a", "/"));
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

    /// IN-01: текст крейта совпадает с адаптером Trackly (Windows и macOS).
    #[test]
    fn unsupported_text_names_both_platforms() {
        assert_eq!(
            RevealError::Unsupported.to_string(),
            "Открытие сетевых путей поддерживается только в Windows и macOS"
        );
    }

    #[test]
    fn error_texts_have_no_path() {
        for e in [
            RevealError::Invalid,
            RevealError::Unsupported,
            RevealError::NotMounted,
            RevealError::NotFound,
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
