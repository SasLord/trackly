//! Чистые правила ядра мессенджера im_* (Phase 43, DLV-02/DLV-03).
//!
//! Идентификаторы клиента, документ-обёртка тела сообщения, окно видимости
//! участника и пагинация sync. Нормализацию и лимит длины текста сервис берёт из
//! `domain::chat::{normalize_text, exceeds_limit}` — здесь не дублируются.

use serde_json::json;

/// Максимальная длина клиентского идентификатора (id сообщения / заявки).
pub const CLIENT_ID_MAX_LEN: usize = 64;
/// Размер страницы sync по умолчанию (ADR 0003, раздел протокола).
pub const SYNC_PAGE_DEFAULT: i64 = 50;
/// Верхняя граница размера страницы sync (ADR 0003, раздел протокола).
pub const SYNC_PAGE_MAX: i64 = 200;
/// Порог числа пропущенных событий, после которого sync отвечает `reload:true`
/// (ADR 0003, раздел протокола).
pub const SYNC_RELOAD_THRESHOLD: i64 = 200;

/// Клиентский id допустим: UUID или `[A-Za-z0-9_-]`, длина 1..=64.
pub fn is_valid_client_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= CLIENT_ID_MAX_LEN
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Версионируемая обёртка документа для простого текста (D-01). Валидатор
/// rich-документа — Фаза 47.
pub fn body_doc_json(text: &str) -> String {
    json!({
        "v": 1,
        "doc": {
            "type": "doc",
            "content": [{
                "type": "paragraph",
                "content": [{ "type": "text", "text": text }]
            }]
        }
    })
    .to_string()
}

/// Ключ диалога двух пользователей: меньший id первым.
pub fn dialog_key(a: i64, b: i64) -> String {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    format!("{lo}:{hi}")
}

/// Размер страницы: None -> по умолчанию, иначе в пределах 1..=SYNC_PAGE_MAX.
pub fn clamp_page_limit(limit: Option<i64>) -> i64 {
    match limit {
        None => SYNC_PAGE_DEFAULT,
        Some(n) => n.clamp(1, SYNC_PAGE_MAX),
    }
}

/// Вид беседы (D-09): закрытый набор, все политики - `match` без `_`.
///
/// `PartialEq` не выводится намеренно: сравнение через `==` не компилируется, и новый
/// вид не может молча получить поведение комнаты.
///
/// Беседа заявки (`Request`, Фаза 56): упоминания без «@все» (D-12), пересылка только из
/// неё (D-15), расследование по id (D-21). В список бесед чата она не входит.
/// `Announcement` закрыт во всех политиках до Фазы 59 (D-07).
///
/// `Everyone` (55.1) - комната «для всех»: состав не хранится списком, а вычисляется
/// по `users`, поэтому `has_members = false`; остальное поведение как у комнаты.
#[derive(Debug, Clone, Copy)]
pub enum ConversationKind {
    Dialog,
    Room,
    Request,
    Announcement,
    Everyone,
}

impl ConversationKind {
    /// Все виды беседы.
    pub const ALL: [ConversationKind; 5] = [
        Self::Dialog,
        Self::Room,
        Self::Request,
        Self::Announcement,
        Self::Everyone,
    ];

    /// Значение колонки `kind`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dialog => "dialog",
            Self::Room => "room",
            Self::Request => "request",
            Self::Announcement => "announcement",
            Self::Everyone => "everyone",
        }
    }

    /// `None` для неизвестного значения (регистр значим).
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "dialog" => Some(Self::Dialog),
            "room" => Some(Self::Room),
            "request" => Some(Self::Request),
            "announcement" => Some(Self::Announcement),
            "everyone" => Some(Self::Everyone),
            _ => None,
        }
    }

    /// Беседа видна в списке бесед, sync и глобальном поиске.
    pub fn is_listed(self) -> bool {
        match self {
            Self::Dialog => true,
            Self::Room => true,
            Self::Request => false,
            Self::Announcement => false,
            Self::Everyone => true,
        }
    }

    /// Беседа доступна модерации и расследованию по id. Список «Беседы» уже: заявки в
    /// него не входят (D-22).
    pub fn is_moderated(self) -> bool {
        match self {
            Self::Dialog => true,
            Self::Room => true,
            Self::Request => true,
            Self::Announcement => false,
            Self::Everyone => true,
        }
    }

    /// Доступ и состав определяются участниками беседы.
    pub fn has_members(self) -> bool {
        match self {
            Self::Dialog => true,
            Self::Room => true,
            Self::Request => false,
            Self::Announcement => false,
            Self::Everyone => false,
        }
    }

    /// Пересылка из беседы.
    pub fn allows_forward_from(self) -> bool {
        match self {
            Self::Dialog => true,
            Self::Room => true,
            Self::Request => true,
            Self::Announcement => false,
            Self::Everyone => true,
        }
    }

    /// Пересылка в беседу.
    pub fn allows_forward_to(self) -> bool {
        match self {
            Self::Dialog => true,
            Self::Room => true,
            Self::Request => false,
            Self::Announcement => false,
            Self::Everyone => true,
        }
    }

    /// Личное закрепление беседы.
    pub fn allows_personal_pin(self) -> bool {
        match self {
            Self::Dialog => true,
            Self::Room => true,
            Self::Request => false,
            Self::Announcement => false,
            Self::Everyone => true,
        }
    }

    /// Упоминания людей.
    pub fn allows_mentions(self) -> bool {
        match self {
            Self::Dialog => true,
            Self::Room => true,
            Self::Request => true,
            Self::Announcement => false,
            Self::Everyone => true,
        }
    }

    /// Упоминание `@все`. `false` - отказ всем, включая Администратора; при `true` право
    /// ещё зависит от роли вызывающего.
    pub fn allows_mention_all(self) -> bool {
        match self {
            Self::Dialog => true,
            Self::Room => true,
            Self::Request => false,
            Self::Announcement => false,
            Self::Everyone => true,
        }
    }
}

/// Окно видимости участника в беседе.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisibleWindow {
    /// Нижняя граница seq (включительно).
    pub lo_seq: i64,
    /// Верхняя граница seq (включительно); None — без ограничения.
    pub hi_seq: Option<i64>,
    /// Верхняя граница rev; правки после выхода не доставляются (D-06).
    pub max_rev: Option<i64>,
}

/// Строка участника -> окно видимости (D-06): исключённый видит замороженную
/// копию до `left_seq`.
pub fn member_window(visible_from_seq: i64, left_seq: Option<i64>) -> VisibleWindow {
    VisibleWindow {
        lo_seq: visible_from_seq,
        hi_seq: left_seq,
        max_rev: left_seq,
    }
}

/// Писать в беседу может только не вышедший участник.
pub fn can_post(left_at_utc: Option<i64>) -> bool {
    left_at_utc.is_none()
}

/// Потолок текста сообщения мессенджера, знаков (D-21).
pub const IM_MAX_TEXT_CHARS: usize = 20_000;
/// Максимум знаков в названии комнаты (D-15).
pub const ROOM_TITLE_MAX_CHARS: usize = 80;
/// Потолок участников за одну операцию добавления (D-14); общего лимита состава нет.
pub const ADD_MEMBERS_MAX_PER_OP: usize = 200;
/// Максимум закреплённых бесед (D-16).
pub const PINS_MAX: i64 = 10;
/// Максимум реакций одного пользователя на сообщение (D-14); единственный источник лимита.
pub const REACTIONS_PER_USER_MAX: i64 = 3;
/// Максимум адресатов одной пересылки (D-18).
pub const FORWARD_MAX_TARGETS: usize = 10;
/// Размер страницы поиска по сообщениям (D-29).
pub const SEARCH_PAGE: i64 = 20;
/// Минимум знаков запроса поиска.
pub const SEARCH_MIN_CHARS: usize = 2;
/// Потолок строк в окне «Сведения о сообщении».
pub const MESSAGE_INFO_ROWS_MAX: i64 = 200;
/// Потолок просматриваемых строк при коротком запросе (путь через `tr_fold`).
pub const SEARCH_SHORT_SCAN_MAX: i64 = 5000;
/// Каноническая пустая обёртка документа удалённого сообщения (D-06).
/// Серверная: `validate_doc` её отвергает (`empty_content`), клиент прислать её не может.
pub const EMPTY_DOC_JSON: &str = r#"{"v":1,"doc":{"type":"doc","content":[]}}"#;
pub const PEOPLE_SEARCH_LIMIT_DEFAULT: i64 = 20;
pub const PEOPLE_SEARCH_LIMIT_MAX: i64 = 50;
pub const PIN_LIMIT_MESSAGE: &str = "Можно закрепить не более 10 бесед";

/// Нормализация `ё→е` (и для FTS-индекса).
///
/// Только `ё=е` делает эта функция (Rust). Регистр сворачивает токенайзер FTS5 trigram
/// (`case_sensitive 0` по умолчанию), а не `norm_fts`; комментарий в V063 в этой части
/// неточен, но миграция НЕ правится (контрольная сумма refinery).
pub fn norm_fts(s: &str) -> String {
    s.replace('ё', "е").replace('Ё', "Е")
}

/// Регистронезависимая свёртка с `ё = е` (только Rust: SQLite lower() не знает кириллицы).
pub fn fold_name(s: &str) -> String {
    norm_fts(&s.to_lowercase())
}

/// Совпадение подстроки ФИО (D-08); пустой запрос совпадает со всеми.
pub fn name_matches(full_name: &str, query: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return true;
    }
    fold_name(full_name).contains(&fold_name(q))
}

/// Символы без видимого начертания, не входящие в `is_spoofing_char` (GWR-04).
fn is_invisible_title_char(c: char) -> bool {
    matches!(
        c as u32,
        0x3164 | 0x115F | 0x1160 | 0x180E | 0x206A..=0x206F | 0x00AD | 0x200D
    )
}

/// Название комнаты: trim, 1..=80 знаков, без управляющих символов (D-15).
pub fn normalize_room_title(raw: &str) -> Result<String, &'static str> {
    let t = raw.trim();
    let n = t.chars().count();
    if n == 0 {
        return Err("Укажите название комнаты");
    }
    if n > ROOM_TITLE_MAX_CHARS {
        return Err("Название не длиннее 80 знаков");
    }
    if t.chars()
        .any(|c| c.is_control() || super::im_doc::is_spoofing_char(c))
    {
        return Err("В названии недопустимые символы");
    }
    // GWR-04: хотя бы один видимый символ (Hangul-филлеры, Mongolian VS, мягкий перенос,
    // устаревшие форматные коды и одиночный ZWJ глазу не видны).
    if t.chars()
        .all(|c| c.is_whitespace() || is_invisible_title_char(c))
    {
        return Err("Название должно содержать видимые символы");
    }
    Ok(t.to_string())
}

/// Преемник Автора: кортеж (user_id, joined_at_utc), минимум по (joined, user_id) (D-02).
pub fn pick_successor(candidates: &[(i64, i64)]) -> Option<i64> {
    candidates
        .iter()
        .min_by_key(|(uid, joined)| (*joined, *uid))
        .map(|(uid, _)| *uid)
}

/// Системные события беседы (D-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImSystemEvent {
    RoomCreated,
    MemberAdded,
    MemberLeft,
    MemberRemoved,
    MemberDisabled,
    AuthorAuto,
    AuthorTransferred,
    RoomArchived,
    MessagePinned,
    /// Администратор назначил Автора (Phase 52, D-15).
    AuthorAssignedByAdmin,
    /// Комната возвращена из архива (Phase 52, D-16).
    RoomUnarchived,
    /// Создана комната «для всех» (55.1).
    RoomCreatedEveryone,
    /// Обычная комната открыта для всех (55.1, D-04).
    RoomOpenedToAll,
}

impl ImSystemEvent {
    pub fn code(self) -> &'static str {
        match self {
            Self::RoomCreated => "room_created",
            Self::MemberAdded => "member_added",
            Self::MemberLeft => "member_left",
            Self::MemberRemoved => "member_removed",
            Self::MemberDisabled => "member_disabled",
            Self::AuthorAuto => "author_auto",
            Self::AuthorTransferred => "author_transferred",
            Self::RoomArchived => "room_archived",
            Self::MessagePinned => "message_pinned",
            Self::AuthorAssignedByAdmin => "author_assigned_by_admin",
            Self::RoomUnarchived => "room_unarchived",
            Self::RoomCreatedEveryone => "room_created_everyone",
            Self::RoomOpenedToAll => "room_opened_to_all",
        }
    }
}

/// Готовый русский текст системной строки; `name` — ФИО в именительном падеже.
pub fn system_text(event: ImSystemEvent, title: &str, name: &str) -> String {
    match event {
        ImSystemEvent::RoomCreated => format!("Комната «{title}» создана · Автор: {name}"),
        ImSystemEvent::MemberAdded => format!("В комнату добавлен участник: {name}"),
        ImSystemEvent::MemberLeft => format!("Комнату покинул участник: {name}"),
        ImSystemEvent::MemberRemoved => format!("Из комнаты исключён участник: {name}"),
        ImSystemEvent::MemberDisabled => format!("Участник отключён: {name}"),
        ImSystemEvent::AuthorAuto => format!("Новый Автор: {name}"),
        ImSystemEvent::AuthorTransferred => format!("Роль Автора передана: {name}"),
        ImSystemEvent::RoomArchived => "Комната перенесена в архив".to_string(),
        ImSystemEvent::MessagePinned => format!("Закреплено сообщение: {name}"),
        ImSystemEvent::AuthorAssignedByAdmin => format!("Администратор назначил Автора: {name}"),
        ImSystemEvent::RoomUnarchived => "Комната возвращена из архива".to_string(),
        ImSystemEvent::RoomCreatedEveryone => {
            format!("Комната «{title}» создана для всех сотрудников · Автор: {name}")
        }
        ImSystemEvent::RoomOpenedToAll => {
            format!("Комната открыта для всех сотрудников · {name}")
        }
    }
}

/// body_json системного сообщения; ФИО сюда не кладётся (текст живёт в body_text).
pub fn system_body_json(
    event: ImSystemEvent,
    actor_user_id: Option<i64>,
    target_user_id: Option<i64>,
    title: Option<&str>,
) -> String {
    json!({"v":1,"system":{
        "event": event.code(),
        "actorUserId": actor_user_id,
        "targetUserId": target_user_id,
        "title": title,
    }})
    .to_string()
}

/// Причина «только чтение» (CHT-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadOnlyReason {
    Left,
    Archived,
    PeerDisabled,
    /// Заявка закрыта (Phase 56, D-17); ставит сервис, [`read_only_reason`] её не знает.
    RequestClosed,
}

impl ReadOnlyReason {
    pub fn code(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Archived => "archived",
            Self::PeerDisabled => "peer_disabled",
            Self::RequestClosed => "request_closed",
        }
    }
}

/// Единый вычислитель; приоритет Left > Archived > PeerDisabled; `peer_active` — только для диалога (D-10).
pub fn read_only_reason(
    left_at_utc: Option<i64>,
    archived_at_utc: Option<i64>,
    is_dialog: bool,
    peer_active: bool,
) -> Option<ReadOnlyReason> {
    if left_at_utc.is_some() {
        Some(ReadOnlyReason::Left)
    } else if archived_at_utc.is_some() {
        Some(ReadOnlyReason::Archived)
    } else if is_dialog && !peer_active {
        Some(ReadOnlyReason::PeerDisabled)
    } else {
        None
    }
}

pub fn can_post_in(
    left_at_utc: Option<i64>,
    archived_at_utc: Option<i64>,
    is_dialog: bool,
    peer_active: bool,
) -> bool {
    read_only_reason(left_at_utc, archived_at_utc, is_dialog, peer_active).is_none()
}

/// Набор эмодзи чата - тот же файл данных, что у клиента
/// (`packages/chat/src/emoji/data/emoji-ru.json`, вкомпилирован): ключ без U+FE0F ->
/// каноническая форма набора (с U+FE0F там, где он нужен для эмодзи-представления).
fn emoji_set() -> &'static std::collections::HashMap<String, String> {
    static SET: std::sync::OnceLock<std::collections::HashMap<String, String>> =
        std::sync::OnceLock::new();
    SET.get_or_init(|| {
        #[derive(serde::Deserialize)]
        struct Item {
            #[serde(rename = "char")]
            ch: String,
        }
        let items: Vec<Item> = serde_json::from_str(include_str!(
            "../../../../packages/chat/src/emoji/data/emoji-ru.json"
        ))
        .unwrap_or_default();
        items
            .into_iter()
            .map(|i| (i.ch.replace('\u{FE0F}', ""), i.ch))
            .collect()
    })
}

/// Проверка эмодзи (D-12): общая для реакций и «часто используемых». Отвергает пустую
/// строку, длину свыше `MAX_EMOJI_CHARS`, разметку и управляющие символы, подмену
/// (невидимые и bidi-символы, ZWJ вне пары пиктограмм) - та же проверка, что у узла
/// `emoji` в `validate_doc`. Принадлежность набору не проверяет - см. [`canonical_emoji`].
pub fn validate_emoji(emoji: &str) -> Result<(), &'static str> {
    let n = emoji.chars().count();
    if n == 0
        || n > super::im_doc::MAX_EMOJI_CHARS
        || emoji.chars().any(|c| {
            matches!(c, '<' | '>' | '&' | '"' | '\'') || (c as u32) < 0x20 || c as u32 == 0x7F
        })
        || super::im_doc::contains_spoofing(emoji)
    {
        return Err("Недопустимое эмодзи");
    }
    Ok(())
}

/// Реакция (S-WR-03): строка обязана пройти [`validate_emoji`] и быть одним эмодзи из
/// набора чата - произвольный текст («ДУРАК», «+100500») всем участникам чипом не
/// показывается. Возвращает каноническую форму набора: `👍` и `👍` с U+FE0F - одна
/// реакция и один чип, а не две в лимите D-14.
pub fn canonical_emoji(emoji: &str) -> Result<String, &'static str> {
    validate_emoji(emoji)?;
    emoji_set()
        .get(&emoji.replace('\u{FE0F}', ""))
        .cloned()
        .ok_or("Недопустимое эмодзи")
}

/// Склонение существительного после числа по правилам русского языка.
fn plural_ru<'a>(n: usize, one: &'a str, few: &'a str, many: &'a str) -> &'a str {
    let m100 = n % 100;
    let m10 = n % 10;
    if (11..=14).contains(&m100) {
        many
    } else if m10 == 1 {
        one
    } else if (2..=4).contains(&m10) {
        few
    } else {
        many
    }
}

/// Предельная длина имени файла в строке превью.
pub const MEDIA_PREVIEW_NAME_MAX: usize = 40;

/// Превью сообщения без текста (D-06): одна картинка - «Изображение», один файл -
/// «Файл: имя», несколько - «N файл/файла/файлов». Элементы - пары `(mime, имя)`.
/// Правило зеркалится в JS по общей фикстуре `scripts/fixtures/chat-preview/cases.json`.
pub fn media_preview(items: &[(String, String)]) -> String {
    match items {
        [] => String::new(),
        [(mime, name)] => {
            if mime.starts_with("image/") {
                "Изображение".to_string()
            } else if name.chars().count() > MEDIA_PREVIEW_NAME_MAX {
                let cut: String = name.chars().take(MEDIA_PREVIEW_NAME_MAX).collect();
                format!("Файл: {cut}…")
            } else {
                format!("Файл: {name}")
            }
        }
        many => format!(
            "{} {}",
            many.len(),
            plural_ru(many.len(), "файл", "файла", "файлов")
        ),
    }
}

/// Разделитель текстов ячеек в превью таблицы (D-15).
const TABLE_CELL_SEPARATOR: &str = " · ";
/// Превью таблицы без единого слова (D-15).
const EMPTY_TABLE_PREVIEW: &str = "Таблица";

/// Текст узла без проверки схемы: та же проекция, что у `validate_doc`.
fn node_text(node: &serde_json::Value) -> String {
    let attr = |name: &str| node["attrs"][name].as_str().unwrap_or("");
    let children = || {
        node["content"]
            .as_array()
            .map(|c| c.iter().map(node_text).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    match node["type"].as_str().unwrap_or("") {
        "text" => node["text"].as_str().unwrap_or("").to_string(),
        "hardBreak" => "\n".to_string(),
        "mention" => format!("@{}", attr("label")),
        "emoji" => attr("char").to_string(),
        "image" | "attachment" => String::new(),
        "paragraph" | "heading" | "codeBlock" => children().concat(),
        _ => children().join("\n"),
    }
}

/// Текст сообщения для превью (D-15). Без таблицы - `body_text` как есть. С таблицей: текст
/// блоков до первой таблицы, иначе тексты её ячеек через « · », для пустой - «Таблица».
/// Таблица бывает только прямым ребёнком `doc`. Зеркало JS `previewText`, общая фикстура
/// `scripts/fixtures/chat-preview/table-cases.json`.
pub fn preview_text(body_json: &str, body_text: &str) -> String {
    // Дешёвый предфильтр: превью строится на каждую строку сайдбара.
    if !body_json.contains("\"table\"") {
        return body_text.to_string();
    }
    let Ok(body) = serde_json::from_str::<serde_json::Value>(body_json) else {
        return body_text.to_string();
    };
    let Some(blocks) = body["doc"]["content"].as_array() else {
        return body_text.to_string();
    };
    let Some(at) = blocks.iter().position(|b| b["type"] == "table") else {
        return body_text.to_string();
    };
    let before = blocks[..at]
        .iter()
        .map(node_text)
        .collect::<Vec<_>>()
        .join("\n");
    if !before.trim().is_empty() {
        return before;
    }
    let cells: Vec<String> = blocks[at]["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row["content"].as_array())
        .flatten()
        .map(|cell| {
            node_text(cell)
                .replace(['\n', '\t'], " ")
                .trim()
                .to_string()
        })
        .filter(|t| !t.is_empty())
        .collect();
    if cells.is_empty() {
        EMPTY_TABLE_PREVIEW.to_string()
    } else {
        cells.join(TABLE_CELL_SEPARATOR)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn validate_emoji_accepts_pictograms_and_rejects_junk() {
        assert!(validate_emoji("👍").is_ok());
        assert!(validate_emoji("").is_err());
        assert!(validate_emoji("<b>").is_err());
        assert!(validate_emoji("a\u{202E}b").is_err());
        assert!(validate_emoji(&"😀".repeat(17)).is_err());
    }

    #[test]
    fn canonical_emoji_is_one_emoji_of_the_chat_set() {
        assert!(super::emoji_set().len() > 100, "набор вкомпилирован");
        for bad in ["abc", "ДУРАК", "+100500", "admin", "👍👍", "\u{FE0F}"] {
            assert!(canonical_emoji(bad).is_err(), "{bad:?}");
        }
        assert_eq!(canonical_emoji("👍").unwrap(), "👍");
        assert_eq!(canonical_emoji("👍\u{FE0F}").unwrap(), "👍");
        assert_eq!(canonical_emoji("\u{2764}").unwrap(), "\u{2764}\u{FE0F}");
        assert_eq!(canonical_emoji("❤️").unwrap(), "❤️");
        // Структурная проверка D-12 (общая с «частыми») прежняя: текст ей не мешает.
        assert!(validate_emoji("abc").is_ok());
    }

    use super::*;

    #[test]
    fn media_preview_matches_golden_fixture() {
        let cases: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../scripts/fixtures/chat-preview/cases.json"
        ))
        .unwrap();
        let arr = cases.as_array().unwrap();
        assert!(arr.len() >= 14);
        for c in arr {
            let items: Vec<(String, String)> = c["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| {
                    (
                        i["mime"].as_str().unwrap().to_string(),
                        i["name"].as_str().unwrap().to_string(),
                    )
                })
                .collect();
            assert_eq!(
                media_preview(&items),
                c["expect"].as_str().unwrap(),
                "{}",
                c["id"]
            );
        }
    }

    #[test]
    fn preview_text_matches_golden_fixture() {
        let cases: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../scripts/fixtures/chat-preview/table-cases.json"
        ))
        .unwrap();
        let arr = cases.as_array().unwrap();
        assert!(arr.len() >= 13);
        for c in arr {
            let body_json = match c.get("doc") {
                Some(doc) => serde_json::json!({ "v": 1, "doc": doc }).to_string(),
                None => c["bodyJson"].as_str().unwrap().to_string(),
            };
            assert_eq!(
                super::preview_text(&body_json, c["bodyText"].as_str().unwrap()),
                c["expect"].as_str().unwrap(),
                "{}",
                c["id"]
            );
        }
    }

    #[test]
    fn client_id_accepts_uuid_and_simple() {
        assert!(is_valid_client_id("123e4567-e89b-12d3-a456-426614174000"));
        assert!(is_valid_client_id("a_B-9"));
        assert!(is_valid_client_id(&"x".repeat(64)));
    }

    #[test]
    fn client_id_rejects_bad() {
        assert!(!is_valid_client_id(""));
        assert!(!is_valid_client_id(&"x".repeat(65)));
        assert!(!is_valid_client_id("a b"));
        assert!(!is_valid_client_id("привет"));
        assert!(!is_valid_client_id("a\nb"));
        assert!(!is_valid_client_id("a\u{0}b"));
    }

    #[test]
    fn body_doc_wraps_text() {
        let s = body_doc_json("привет\nмир");
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["v"], 1);
        assert_eq!(v["doc"]["content"][0]["content"][0]["text"], "привет\nмир");
    }

    #[test]
    fn window_active_member_unbounded() {
        let w = member_window(0, None);
        assert_eq!(
            w,
            VisibleWindow {
                lo_seq: 0,
                hi_seq: None,
                max_rev: None
            }
        );
    }

    #[test]
    fn window_left_member_bounded() {
        let w = member_window(3, Some(10));
        assert_eq!(w.lo_seq, 3);
        assert_eq!(w.hi_seq, Some(10));
        assert_eq!(w.max_rev, Some(10));
    }

    #[test]
    fn page_limit_clamps() {
        assert_eq!(clamp_page_limit(None), SYNC_PAGE_DEFAULT);
        assert_eq!(clamp_page_limit(Some(0)), 1);
        assert_eq!(clamp_page_limit(Some(-5)), 1);
        assert_eq!(clamp_page_limit(Some(30)), 30);
        assert_eq!(clamp_page_limit(Some(10_000)), SYNC_PAGE_MAX);
    }

    #[test]
    fn dialog_key_is_symmetric() {
        assert_eq!(dialog_key(7, 3), "3:7");
        assert_eq!(dialog_key(3, 7), dialog_key(7, 3));
    }

    #[test]
    fn can_post_only_for_active() {
        assert!(can_post(None));
        assert!(!can_post(Some(1_700_000_000)));
    }

    #[test]
    fn room_title_rejects_spoofing_chars_allows_zwj() {
        assert!(normalize_room_title("Бухгалтерия\u{202E}").is_err());
        assert!(normalize_room_title("Отдел\u{200B}1").is_err());
        assert!(normalize_room_title("Отдел\u{FEFF}1").is_err());
        assert_eq!(normalize_room_title("Отдел 1").unwrap(), "Отдел 1");
        assert!(normalize_room_title("Семья \u{1F468}\u{200D}\u{1F469}").is_ok());
    }

    #[test]
    fn norm_fts_folds_yo() {
        assert_eq!(norm_fts("Ёлкин Ёж"), "Елкин Еж");
        assert_eq!(norm_fts("Иванов"), "Иванов");
    }

    #[test]
    fn name_matches_cases() {
        assert!(name_matches("Иванов И.И.", "иванов"));
        assert!(name_matches("Ёлкин А.А.", "елкин"));
        assert!(name_matches("Елкин А.А.", "ЁЛК"));
        assert!(name_matches("Иванов И.И.", ""));
        assert!(name_matches("Иванов И.И.", "  иван "));
        assert!(!name_matches("Иванов И.И.", "петров"));
    }

    #[test]
    fn room_title_rejects_invisible_only() {
        for c in [
            '\u{3164}', '\u{115F}', '\u{1160}', '\u{180E}', '\u{206A}', '\u{206F}', '\u{00AD}',
            '\u{200D}',
        ] {
            assert!(
                normalize_room_title(&c.to_string()).is_err(),
                "{:X}",
                c as u32
            );
            assert!(normalize_room_title(&format!(" {c}{c} ")).is_err());
        }
        assert!(normalize_room_title("Бухгалтерия").is_ok());
    }

    #[test]
    fn room_title_rules() {
        assert_eq!(
            normalize_room_title("  Отдел снабжения  "),
            Ok("Отдел снабжения".to_string())
        );
        assert!(normalize_room_title("").is_err());
        assert!(normalize_room_title("   ").is_err());
        assert!(normalize_room_title(&"я".repeat(80)).is_ok());
        assert!(normalize_room_title(&"я".repeat(81)).is_err());
        assert!(normalize_room_title("a\nb").is_err());
        assert!(normalize_room_title("a\u{0}b").is_err());
    }

    #[test]
    fn pick_successor_deterministic() {
        assert_eq!(pick_successor(&[(7, 100), (5, 100), (9, 50)]), Some(9));
        assert_eq!(pick_successor(&[(7, 100), (5, 100)]), Some(5));
        assert_eq!(pick_successor(&[]), None);
    }

    #[test]
    fn system_text_phase52_events() {
        use ImSystemEvent::*;
        assert_eq!(AuthorAssignedByAdmin.code(), "author_assigned_by_admin");
        assert_eq!(RoomUnarchived.code(), "room_unarchived");
        assert_eq!(
            system_text(AuthorAssignedByAdmin, "", "Сидорова А.В."),
            "Администратор назначил Автора: Сидорова А.В."
        );
        assert_eq!(
            system_text(RoomUnarchived, "", ""),
            "Комната возвращена из архива"
        );
    }

    #[test]
    fn system_text_everyone_events() {
        assert_eq!(
            system_text(ImSystemEvent::RoomCreatedEveryone, "Общая", "Иванов И.И."),
            "Комната «Общая» создана для всех сотрудников · Автор: Иванов И.И."
        );
        assert_eq!(
            system_text(ImSystemEvent::RoomOpenedToAll, "Общая", "Иванов И.И."),
            "Комната открыта для всех сотрудников · Иванов И.И."
        );
        assert_eq!(
            ImSystemEvent::RoomCreatedEveryone.code(),
            "room_created_everyone"
        );
        assert_eq!(ImSystemEvent::RoomOpenedToAll.code(), "room_opened_to_all");
    }

    #[test]
    fn system_text_d06() {
        use ImSystemEvent::*;
        assert_eq!(
            system_text(RoomCreated, "Отдел снабжения", "Иванов И.И."),
            "Комната «Отдел снабжения» создана · Автор: Иванов И.И."
        );
        assert_eq!(
            system_text(MemberAdded, "", "Сидорова А.В."),
            "В комнату добавлен участник: Сидорова А.В."
        );
        assert_eq!(
            system_text(MemberLeft, "", "Петров П.П."),
            "Комнату покинул участник: Петров П.П."
        );
        assert_eq!(
            system_text(MemberRemoved, "", "Петров П.П."),
            "Из комнаты исключён участник: Петров П.П."
        );
        assert_eq!(
            system_text(MemberDisabled, "", "Петров П.П."),
            "Участник отключён: Петров П.П."
        );
        assert_eq!(
            system_text(AuthorAuto, "", "Сидорова А.В."),
            "Новый Автор: Сидорова А.В."
        );
        assert_eq!(
            system_text(AuthorTransferred, "", "Сидорова А.В."),
            "Роль Автора передана: Сидорова А.В."
        );
        assert_eq!(
            system_text(RoomArchived, "", ""),
            "Комната перенесена в архив"
        );
        assert_eq!(MessagePinned.code(), "message_pinned");
        assert_eq!(
            system_text(MessagePinned, "", "Иванов И.И."),
            "Закреплено сообщение: Иванов И.И."
        );
    }

    #[test]
    fn message_ops_constants() {
        assert_eq!(REACTIONS_PER_USER_MAX, 3);
        assert_eq!(FORWARD_MAX_TARGETS, 10);
        assert_eq!(SEARCH_PAGE, 20);
    }

    #[test]
    fn system_body_json_shape() {
        let v: serde_json::Value = serde_json::from_str(&system_body_json(
            ImSystemEvent::MemberAdded,
            Some(1),
            Some(2),
            None,
        ))
        .unwrap();
        assert_eq!(v["system"]["event"], "member_added");
        assert_eq!(v["system"]["targetUserId"], 2);
    }

    #[test]
    fn read_only_reason_priority() {
        use ReadOnlyReason::*;
        assert_eq!(read_only_reason(Some(1), None, false, true), Some(Left));
        assert_eq!(read_only_reason(None, Some(5), false, true), Some(Archived));
        assert_eq!(
            read_only_reason(None, None, true, false),
            Some(PeerDisabled)
        );
        assert_eq!(read_only_reason(None, None, true, true), None);
        assert_eq!(read_only_reason(None, None, false, false), None);
        assert_eq!(read_only_reason(Some(1), Some(2), true, false), Some(Left));
        assert_eq!(read_only_reason(None, Some(2), true, false), Some(Archived));
        assert!(can_post_in(None, None, false, true));
        assert!(!can_post_in(None, Some(1), false, true));
    }

    #[test]
    fn conversation_kind_roundtrip() {
        for k in super::ConversationKind::ALL {
            let parsed = super::ConversationKind::parse(k.as_str()).expect("known kind");
            assert_eq!(parsed.as_str(), k.as_str());
        }
        let names = super::ConversationKind::ALL.map(super::ConversationKind::as_str);
        assert_eq!(
            names,
            ["dialog", "room", "request", "announcement", "everyone"]
        );
        assert!(super::ConversationKind::parse("").is_none());
        assert!(super::ConversationKind::parse("Room").is_none());
    }

    #[test]
    fn conversation_kind_policies() {
        use super::ConversationKind as Kind;
        for k in Kind::ALL {
            // is_listed, is_moderated, has_members, allows_forward_from,
            // allows_forward_to, allows_personal_pin, allows_mentions, allows_mention_all.
            let expected = match k {
                Kind::Dialog | Kind::Room => [true; 8],
                Kind::Request => [false, true, false, true, false, false, true, false],
                Kind::Announcement => [false; 8],
                Kind::Everyone => [true, true, false, true, true, true, true, true],
            };
            let actual = [
                k.is_listed(),
                k.is_moderated(),
                k.has_members(),
                k.allows_forward_from(),
                k.allows_forward_to(),
                k.allows_personal_pin(),
                k.allows_mentions(),
                k.allows_mention_all(),
            ];
            assert_eq!(actual, expected, "{}", k.as_str());
        }
    }
}
