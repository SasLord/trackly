//! Контракт чата заявки (Phase 56): открыть, события, прочтение событий,
//! непрочитанное, люди для «@», заглушение. Одни и те же DTO служат маршрутам и командам.
//! Сообщения, черновики и прочтение сообщений идут через обычные `im_*`.
//! Здесь же лента `requests_feed` и поиск `requests_search` по данным заявок (Phase 57).

use serde::{Deserialize, Serialize};
use specta::Type;

use super::im::{ImConversationDto, ImDraftDto};
use super::request::RequestDto;

/// Готова ли переписка заявок к работе (D-26).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RequestChatOpenState {
    Ok,
    /// Старая переписка ещё не перенесена: событиям и полосе состояния это не мешает,
    /// беседы нет.
    NotMigrated,
}

/// Файл из события; `available = false` - удалён или стёрт.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestChatEventFileDto {
    #[specta(type = i32)]
    pub id: i64,
    pub name: String,
    /// Пусто у стёртого файла.
    pub mime: String,
    pub available: bool,
}

/// Событие заявки в ленте. Подпись по `action` выбирает клиент.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestChatEventDto {
    /// `None` - записи аудита нет, прочтение по такому событию не отмечается.
    #[specta(type = Option<i32>)]
    pub audit_id: Option<i64>,
    /// Код как в `audit_log`, с приставкой `custom:` или без неё.
    pub action: String,
    #[specta(type = i32)]
    pub at_utc: i64,
    #[specta(type = Option<i32>)]
    pub actor_user_id: Option<i64>,
    pub actor_name: Option<String>,
    pub notes: Option<String>,
    #[specta(type = Option<i32>)]
    pub related_request_id: Option<i64>,
    /// Полный путь места, снятый в момент события.
    pub place_path: Option<String>,
    /// Последний результат заявки: под ним виден комментарий специалиста.
    pub show_notes: bool,
    /// Комментарий специалиста; только вместе с `show_notes`.
    pub resolution_notes: Option<String>,
    pub attachment: Option<RequestChatEventFileDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestChatOpenDto {
    pub state: RequestChatOpenState,
    pub conversation: Option<ImConversationDto>,
    pub events: Vec<RequestChatEventDto>,
    /// События до этого id включительно прочитаны.
    #[specta(type = i32)]
    pub read_audit_id: i64,
    pub draft: Option<ImDraftDto>,
    /// Заявка, с которой объединили эту.
    #[specta(type = Option<i32>)]
    pub merged_into_request_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestChatEventsDto {
    pub events: Vec<RequestChatEventDto>,
    #[specta(type = i32)]
    pub read_audit_id: i64,
}

/// Непрочитанное одной заявки: сообщения и события вместе.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestChatUnreadItemDto {
    #[specta(type = i32)]
    pub request_id: i64,
    #[specta(type = i32)]
    pub count: i64,
    pub request_type: String,
    /// Пользователь - автор или участник заявки.
    pub involved: bool,
    /// Упоминания и ответы мне, в том числе упоминания, добавленные правкой прочитанного.
    #[specta(type = i32)]
    pub mentions: i64,
    /// Мои сообщения с непросмотренными реакциями.
    #[specta(type = i32)]
    pub reactions: i64,
    /// Наибольший `seq` непрочитанного чужого сообщения; 0 - таких нет.
    #[specta(type = i32)]
    pub last_seq: i64,
    /// Наибольший id непрочитанного чужого события; 0 - таких нет.
    #[specta(type = i32)]
    pub last_audit_id: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestChatUnreadDto {
    pub migrated: bool,
    /// Бывают строки с `count` 0: в них есть только упоминания или реакции.
    pub items: Vec<RequestChatUnreadItemDto>,
    /// Заглушённые, в том числе без непрочитанного.
    #[specta(type = Vec<i32>)]
    pub muted_request_ids: Vec<i64>,
    /// Последняя запись всего журнала: события с id не больше этого произошли до ответа.
    /// Настоящий и до переноса переписки.
    #[specta(type = i32)]
    pub max_audit_id: i64,
}

/// Человек для «@» (D-12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestChatPersonDto {
    #[specta(type = i32)]
    pub user_id: i64,
    pub full_name: String,
    /// Участвует в заявке (D-07), а не просто имеет доступ.
    pub involved: bool,
    pub is_author: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestChatPeopleDto {
    pub items: Vec<RequestChatPersonDto>,
}

/// Для `request_chat_open`, `request_chat_events` и `request_chat_people`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequestChatRefDto {
    #[specta(type = i32)]
    pub request_id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequestChatEventsReadRequestDto {
    #[specta(type = i32)]
    pub request_id: i64,
    #[specta(type = i32)]
    pub up_to_audit_id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequestChatMuteRequestDto {
    #[specta(type = i32)]
    pub request_id: i64,
    pub muted: bool,
}

/// Поиск по сообщениям заявок (Phase 57, D-12).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequestChatSearchRequestDto {
    pub query: String,
    /// `messageId` последнего показанного совпадения: вернуть более старые.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub before_id: Option<i64>,
    /// Не больше страницы `im_search`; без значения - вся страница.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub limit: Option<i64>,
}

/// Совпадение: `match_start`/`match_len` считаются в знаках `snippet`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestChatSearchItemDto {
    #[specta(type = i32)]
    pub message_id: i64,
    #[specta(type = i32)]
    pub request_id: i64,
    pub request_type: String,
    #[specta(type = i32)]
    pub seq: i64,
    pub author_name: Option<String>,
    #[specta(type = i32)]
    pub created_at_utc: i64,
    pub snippet: String,
    #[specta(type = i32)]
    pub match_start: i64,
    #[specta(type = i32)]
    pub match_len: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestChatSearchResponseDto {
    pub items: Vec<RequestChatSearchItemDto>,
    pub has_more: bool,
}

/// Место в ленте или в поиске заявок: следующая страница начинается сразу за ним.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequestsFeedCursorDto {
    #[specta(type = i32)]
    pub activity_at_utc: i64,
    #[specta(type = i32)]
    pub id: i64,
}

/// Лента заявок по активности (Phase 57, D-06..D-09).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequestsFeedRequestDto {
    /// `active`, `closed` или `all`.
    pub group: String,
    #[serde(default)]
    pub cursor: Option<RequestsFeedCursorDto>,
    /// От 1 до 50; без значения - 50.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub limit: Option<i64>,
    /// Не больше 50. Если передан, группа, курсор и размер страницы не действуют:
    /// возвращаются доступные из названных заявок.
    #[serde(default)]
    #[specta(type = Option<Vec<i32>>)]
    pub request_ids: Option<Vec<i64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RequestFeedLastKind {
    Message,
    Event,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestFeedFileDto {
    pub name: String,
    pub mime: String,
}

/// Последнее сообщение или событие заявки (D-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestFeedLastDto {
    pub kind: RequestFeedLastKind,
    #[specta(type = Option<i32>)]
    pub author_user_id: Option<i64>,
    pub author_name: Option<String>,
    #[specta(type = i32)]
    pub at_utc: i64,
    /// Пусто у события, удалённого сообщения и сообщения из одних файлов.
    pub body_text: String,
    /// Сообщение удалено: текст и файлы не отдаются.
    pub deleted: bool,
    /// Живые файлы сообщения.
    pub files: Vec<RequestFeedFileDto>,
    /// Заполнено только у события.
    pub event: Option<RequestChatEventDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestFeedRowDto {
    pub request: RequestDto,
    #[specta(type = i32)]
    pub activity_at_utc: i64,
    pub last: Option<RequestFeedLastDto>,
    /// Непрочитанные сообщения и события вместе.
    #[specta(type = i32)]
    pub unread: i64,
    #[specta(type = i32)]
    pub mentions: i64,
    #[specta(type = i32)]
    pub reactions: i64,
    pub muted: bool,
    /// Пользователь - автор или участник заявки.
    pub involved: bool,
    pub draft: Option<ImDraftDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestsFeedDto {
    /// `admin`, `manager` или `employee` - из БД, а не из сеанса. Решает, что показывать;
    /// прав не даёт.
    pub role: String,
    /// `false` - переписка не перенесена: заявки есть, счётчиков и сообщений нет.
    pub migrated: bool,
    pub items: Vec<RequestFeedRowDto>,
    /// `None` - дальше заявок нет.
    pub next_cursor: Option<RequestsFeedCursorDto>,
}

/// Поиск заявок по данным (Phase 57, D-10, D-13).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequestsSearchRequestDto {
    /// От одного знака.
    pub query: String,
    #[serde(default)]
    pub cursor: Option<RequestsFeedCursorDto>,
    /// От 1 до 20; без значения - 20.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub limit: Option<i64>,
    /// Искать и среди заявок `ad_register`; действует только у Администратора.
    #[serde(default)]
    pub include_ad_register: Option<bool>,
}

/// Поле с совпадением; `subject` - устройство или принтер, `resolution` - итог.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RequestSearchField {
    Number,
    Subject,
    Description,
    Inventory,
    Author,
    Category,
    Resolution,
}

/// Найденная заявка: `match_start`/`match_len` считаются в знаках `snippet`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestSearchHitDto {
    pub row: RequestFeedRowDto,
    pub field: RequestSearchField,
    pub snippet: String,
    #[specta(type = i32)]
    pub match_start: i64,
    #[specta(type = i32)]
    pub match_len: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestsSearchDto {
    pub items: Vec<RequestSearchHitDto>,
    /// `None` - дальше ничего нет.
    pub next_cursor: Option<RequestsFeedCursorDto>,
}
