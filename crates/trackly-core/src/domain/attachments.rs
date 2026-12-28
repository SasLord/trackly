//! Вложения: типы родителя, коды отказов, лимиты и чистые помощники.
//!
//! Без I/O. Валидатор хеша — единственный способ собрать сегмент пути на диске.

/// Лимит размера по умолчанию (D-07).
pub const DEFAULT_MAX_BYTES: u64 = 20 * 1024 * 1024;
/// Верхняя граница настраиваемого лимита (D-07).
pub const MAX_BYTES_CEILING: u64 = 100 * 1024 * 1024;
/// Ключ настройки лимита размера.
pub const SETTING_MAX_BYTES: &str = "attachment_max_bytes";
/// Предел размера видеофайла чата по умолчанию (Фаза 55.4, D-03).
pub const DEFAULT_VIDEO_MAX_BYTES: u64 = 100 * 1024 * 1024;
/// Верхняя граница настраиваемого предела видео; она же потолок любого файла.
pub const VIDEO_MAX_BYTES_CEILING: u64 = 500 * 1024 * 1024;
/// Ключ настройки предела видео.
pub const SETTING_VIDEO_MAX_BYTES: &str = "attachment_video_max_bytes";
/// Ключ настройки отчёта целостности.
pub const SETTING_INTEGRITY_REPORT: &str = "attachments_integrity_report";

/// К чему привязано вложение. Принтеры — это устройства (D-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentKind {
    Request,
    Device,
    Cartridge,
    /// Черновик сообщения чата (41.5): файл до отправки сообщения.
    MessageDraft,
    /// Файл в черновике сообщения чата (Фаза 49, D-03): родитель — беседа,
    /// файл виден только автору.
    ImDraft,
    /// Файл отправленного сообщения чата (Фаза 49): читает участник беседы
    /// в окне видимости.
    ImMessage,
}

/// Максимум живых файлов черновика пары (пользователь, беседа) (D-02).
pub const IM_DRAFT_MAX_FILES: usize = 10;
/// Сколько файлов одного пользователя сервер принимает одновременно (55.4).
pub const MAX_PARALLEL_UPLOADS: usize = 3;

/// MIME-типы фото, для которых загрузка строит миниатюру. Единый список для загрузки и для
/// признака `has_thumb` у вложений сообщения чата (IN-02 ревью фазы 49).
pub const PHOTO_MIMES: [&str; 4] = ["image/jpeg", "image/png", "image/webp", "image/gif"];

/// Видео и аудио, которые проигрывает webview (Фаза 55.4, D-01).
pub const VIDEO_MIMES: [&str; 3] = ["video/mp4", "video/quicktime", "video/webm"];
pub const AUDIO_MIMES: [&str; 7] = [
    "audio/mpeg",
    "audio/mp4",
    "audio/aac",
    "audio/wav",
    "audio/ogg",
    "audio/flac",
    "audio/webm",
];

/// Показывается ли файл с этим MIME прямо в приложении: фото, PDF, видео и аудио.
#[must_use]
pub fn is_inline_mime(mime: &str) -> bool {
    mime == "application/pdf"
        || PHOTO_MIMES.contains(&mime)
        || VIDEO_MIMES.contains(&mime)
        || AUDIO_MIMES.contains(&mime)
}

/// Есть ли у вложения с этим MIME миниатюра.
#[must_use]
pub fn has_thumbnail_mime(mime: &str) -> bool {
    PHOTO_MIMES.contains(&mime)
}

impl ParentKind {
    /// Принимает ли родитель аудио и видео: только чат (Фаза 55.4, D-02).
    #[must_use]
    pub fn accepts_media(self) -> bool {
        matches!(self, ParentKind::ImDraft)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ParentKind::Request => "request",
            ParentKind::Device => "device",
            ParentKind::Cartridge => "cartridge",
            ParentKind::MessageDraft => "message_draft",
            ParentKind::ImDraft => "im_draft",
            ParentKind::ImMessage => "im_message",
        }
    }

    /// `None` для неизвестного значения (в том числе `message`: родитель файла
    /// сообщения остаётся заявкой, добавлен только `message_draft`).
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "request" => Some(ParentKind::Request),
            "device" => Some(ParentKind::Device),
            "cartridge" => Some(ParentKind::Cartridge),
            "message_draft" => Some(ParentKind::MessageDraft),
            "im_draft" => Some(ParentKind::ImDraft),
            "im_message" => Some(ParentKind::ImMessage),
            _ => None,
        }
    }
}

/// Машинные коды отказа; текст по коду выбирает UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectCode {
    TooLarge,
    Empty,
    TypeNotAllowed,
    HeicFailed,
    Forbidden,
    /// Больше `IM_DRAFT_MAX_FILES` файлов в черновике (D-02).
    TooMany,
    /// На диске сервера не осталось места с запасом (55.4, T-55.4-11).
    NoSpace,
}

impl RejectCode {
    pub fn as_code(self) -> &'static str {
        match self {
            RejectCode::TooLarge => "too_large",
            RejectCode::Empty => "empty",
            RejectCode::TypeNotAllowed => "type_not_allowed",
            RejectCode::HeicFailed => "heic_failed",
            RejectCode::Forbidden => "forbidden",
            RejectCode::TooMany => "too_many",
            RejectCode::NoSpace => "no_space",
        }
    }
}

/// `^[0-9a-f]{64}$`.
pub fn is_valid_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Безопасное отображаемое имя: базовое имя без разделителей путей,
/// без управляющих символов, CR/LF и кавычек; не длиннее 255 символов.
pub fn sanitize_file_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != '\'')
        .collect();
    let cleaned: String = cleaned.chars().take(255).collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "файл".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_mimes_are_photos_only() {
        for m in ["image/jpeg", "image/png", "image/webp", "image/gif"] {
            assert!(has_thumbnail_mime(m), "{m}");
        }
        for m in ["image/heic", "application/pdf", "text/plain", ""] {
            assert!(!has_thumbnail_mime(m), "{m}");
        }
    }

    #[test]
    fn parent_kind_roundtrip() {
        for k in [
            ParentKind::Request,
            ParentKind::Device,
            ParentKind::Cartridge,
            ParentKind::MessageDraft,
            ParentKind::ImDraft,
            ParentKind::ImMessage,
        ] {
            assert_eq!(ParentKind::parse(k.as_str()), Some(k));
        }
        assert_eq!(ParentKind::MessageDraft.as_str(), "message_draft");
        assert_eq!(ParentKind::parse("message"), None);
        assert_eq!(ParentKind::parse(""), None);
    }

    #[test]
    fn attachments_hash_validation() {
        assert!(is_valid_hash(&"a1".repeat(32)));
        assert!(!is_valid_hash(&"A1".repeat(32)));
        assert!(!is_valid_hash(&"a".repeat(63)));
        assert!(!is_valid_hash(&"a".repeat(65)));
        assert!(!is_valid_hash("../x"));
        assert!(!is_valid_hash(""));
    }

    #[test]
    fn attachments_sanitize_name() {
        assert_eq!(
            sanitize_file_name("../../etc/скан-акта.pdf"),
            "скан-акта.pdf"
        );
        assert_eq!(sanitize_file_name("C:\\dir\\a.pdf"), "a.pdf");
        assert_eq!(sanitize_file_name("a\r\nb\"c.pdf"), "abc.pdf");
        assert_eq!(sanitize_file_name(""), "файл");
        assert_eq!(sanitize_file_name("dir/"), "файл");
        assert_eq!(sanitize_file_name(&"я".repeat(400)).chars().count(), 255);
    }

    #[test]
    fn attachments_reject_codes_and_limits() {
        assert_eq!(RejectCode::TooLarge.as_code(), "too_large");
        assert_eq!(RejectCode::Forbidden.as_code(), "forbidden");
        const { assert!(DEFAULT_MAX_BYTES < MAX_BYTES_CEILING) };
        const { assert!(DEFAULT_VIDEO_MAX_BYTES < VIDEO_MAX_BYTES_CEILING) };
        const { assert!(MAX_BYTES_CEILING <= VIDEO_MAX_BYTES_CEILING) };
    }

    #[test]
    fn media_only_in_chat_and_inline() {
        for k in [
            ParentKind::Request,
            ParentKind::Device,
            ParentKind::Cartridge,
            ParentKind::MessageDraft,
            ParentKind::ImMessage,
        ] {
            assert!(!k.accepts_media(), "{k:?}");
        }
        assert!(ParentKind::ImDraft.accepts_media());
        for m in VIDEO_MIMES.iter().chain(&AUDIO_MIMES) {
            assert!(is_inline_mime(m), "{m}");
            assert!(!has_thumbnail_mime(m), "{m}");
        }
        assert!(!is_inline_mime("image/heic"));
        assert!(!is_inline_mime("text/html"));
    }
}
