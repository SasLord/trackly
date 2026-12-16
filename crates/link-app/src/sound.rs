//! Запасной нативный путь звука (ALR-10, D-25, D-27; RESEARCH A2/OQ-5).
//!
//! Основной путь — HTMLAudio в webview. Если WebView2 отвергает автовоспроизведение,
//! soundPlayer просит Rust сыграть те же вшитые WAV через `PlaySoundW`.
//! Решение «играть ли вообще» (enabled, антидребезг) принимает soundPlayer до вызова.

/// Вид звука: только белый список.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundKind {
    Normal,
    Call,
}

/// Выбранный путь воспроизведения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundPath {
    Webview,
    Native,
    None,
}

/// Нативный путь поддержан только на Windows.
pub const NATIVE_SUPPORTED: bool = cfg!(windows);

static NORMAL_WAV: &[u8] = include_bytes!("../../../packages/chat/src/sounds/message.wav");
static CALL_WAV: &[u8] = include_bytes!("../../../packages/chat/src/sounds/mention.wav");

/// Разбор вида звука из недоверенной строки: ровно `normal` или `call`.
pub fn parse_kind(raw: &str) -> Option<SoundKind> {
    match raw {
        "normal" => Some(SoundKind::Normal),
        "call" => Some(SoundKind::Call),
        _ => None,
    }
}

/// Чистый выбор пути: webview, пока он не отказал; затем нативный, если он есть.
pub fn choose_sound_path(webview_refused: bool, native_supported: bool) -> SoundPath {
    match (webview_refused, native_supported) {
        (false, _) => SoundPath::Webview,
        (true, true) => SoundPath::Native,
        (true, false) => SoundPath::None,
    }
}

/// Вшитые байты WAV.
pub fn sound_bytes(kind: SoundKind) -> &'static [u8] {
    match kind {
        SoundKind::Normal => NORMAL_WAV,
        SoundKind::Call => CALL_WAV,
    }
}

/// Нативное воспроизведение. На не-Windows всегда `false`.
#[cfg(windows)]
pub fn play_native(kind: SoundKind) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    let bytes = sound_bytes(kind);
    // SAFETY: байты `'static` (include_bytes), живут весь процесс, поэтому асинхронное
    // воспроизведение из памяти безопасно; при SND_MEMORY указатель трактуется как образ WAV,
    // а не как строка. Путей и пользовательского ввода нет.
    unsafe {
        PlaySoundW(
            PCWSTR(bytes.as_ptr().cast()),
            None,
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        )
        .as_bool()
    }
}

/// Нативное воспроизведение. На не-Windows всегда `false`.
#[cfg(not(windows))]
pub fn play_native(_kind: SoundKind) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_kind_whitelist() {
        let long = "x".repeat(4096);
        let rows: &[(&str, Option<SoundKind>)] = &[
            ("normal", Some(SoundKind::Normal)),
            ("call", Some(SoundKind::Call)),
            ("", None),
            ("NORMAL", None),
            ("../x", None),
            ("normal ", None),
            (long.as_str(), None),
        ];
        for (raw, want) in rows {
            assert_eq!(parse_kind(raw), *want, "{raw:?}");
        }
    }

    #[test]
    fn choose_path_table() {
        assert_eq!(choose_sound_path(false, true), SoundPath::Webview);
        assert_eq!(choose_sound_path(false, false), SoundPath::Webview);
        assert_eq!(choose_sound_path(true, true), SoundPath::Native);
        assert_eq!(choose_sound_path(true, false), SoundPath::None);
    }

    #[test]
    fn bytes_are_wav() {
        for k in [SoundKind::Normal, SoundKind::Call] {
            let b = sound_bytes(k);
            assert!(b.len() > 12);
            assert_eq!(&b[0..4], b"RIFF");
            assert_eq!(&b[8..12], b"WAVE");
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn native_unsupported_off_windows() {
        assert!(!play_native(SoundKind::Normal));
    }
}
