//! Контракт чата заявки (Phase 56): открыть, события, прочтение событий,
//! непрочитанное, люди для «@», заглушение. Одни и те же DTO служат маршрутам и командам.
//! Сообщения, черновики и прочтение сообщений идут через обычные `im_*`.

use serde::{Deserialize, Serialize};
use specta::Type;

use super::im::{ImConversationDto, ImDraftDto};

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
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestChatUnreadDto {
    pub migrated: bool,
    pub items: Vec<RequestChatUnreadItemDto>,
    /// Заглушённые, в том числе без непрочитанного.
    #[specta(type = Vec<i32>)]
    pub muted_request_ids: Vec<i64>,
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

/// Поиск по сообщениям заявок (D-16). Только HTTP: в десктопе раздел «Чат» скрыт, поэтому
/// в `bindings.ts` этих типов нет.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequestChatSearchRequestDto {
    pub query: String,
    /// `messageId` последнего показанного совпадения: вернуть более старые.
    #[serde(default)]
    pub before_id: Option<i64>,
    /// Не больше страницы `im_search`; без значения - вся страница.
    #[serde(default)]
    pub limit: Option<i64>,
}

/// Совпадение: `match_start`/`match_len` считаются в знаках `snippet`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestChatSearchItemDto {
    pub message_id: i64,
    pub request_id: i64,
    pub request_type: String,
    pub seq: i64,
    pub author_name: Option<String>,
    pub created_at_utc: i64,
    pub snippet: String,
    pub match_start: i64,
    pub match_len: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestChatSearchResponseDto {
    pub items: Vec<RequestChatSearchItemDto>,
    pub has_more: bool,
}
