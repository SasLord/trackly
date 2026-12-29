//! Контракт модерации чата (Фаза 52). Одни и те же DTO служат HTTP-маршрутам и
//! Tauri-близнецам `chatmod_*` (план 52-18), поэтому на них `specta::Type`. Имена
//! маршрутов зафиксированы в [`CHATMOD_ROUTES`] и далее не переименовываются. Ни одно
//! имя не начинается с `im_`; Link-прокси пропускает их только по точному списку (D-25).

use serde::{Deserialize, Serialize};
use specta::Type;

use super::request_chat::RequestChatEventDto;

/// 20 маршрутов модерации (после префикса `/api/v1/`). Прокси Link пропускает все, кроме
/// `chatmod_requests_list` (DSN-15).
pub const CHATMOD_ROUTES: [&str; 20] = [
    "chatmod_mode_get",
    "chatmod_mode_set",
    "chatmod_log_list",
    "chatmod_deleted_list",
    "chatmod_deleted_show",
    "chatmod_message_purge",
    "chatmod_message_delete",
    "chatmod_conversations_list",
    "chatmod_requests_list",
    "chatmod_conversation_open",
    "chatmod_history",
    "chatmod_message_info",
    "chatmod_revisions",
    "chatmod_file_download_log",
    "chatmod_rooms_list",
    "chatmod_people_search",
    "chatmod_author_assign",
    "chatmod_room_archive",
    "chatmod_room_open_to_all",
    "chatmod_room_unarchive",
];

/// Канал действия администратора: подпись «Администратор (десктоп)» выводится из него (D-02).
pub const VIA_BROWSER: &str = "browser";
pub const VIA_DESKTOP: &str = "desktop";
/// Клиент Trackly Link (D-25): подпись «ФИО (Link)».
pub const VIA_LINK: &str = "link";

/// Состояние режима расследования. Срок серверный (D-01).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModeStateDto {
    pub active: bool,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub since_utc: Option<i64>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub expires_at_utc: Option<i64>,
    /// `browser` | `desktop` | `link`; None, когда режим выключен.
    #[serde(default)]
    pub via: Option<String>,
}

/// Причины у включения нет (D-03): только флаг; лишнее поле (например `reason`) отклоняется.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModeSetRequestDto {
    pub enabled: bool,
}

/// Фильтр журнала. `action_group`: all | mode | views | deletions | rooms.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModLogListRequestDto {
    #[serde(default)]
    pub action_group: Option<String>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub actor_user_id: Option<i64>,
    #[serde(default)]
    pub conversation_query: Option<String>,
    /// Курсор: id последней полученной строки.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub before_id: Option<i64>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModLogRowDto {
    #[specta(type = i32)]
    pub id: i64,
    #[specta(type = i32)]
    pub at_utc: i64,
    #[specta(type = i32)]
    pub actor_user_id: i64,
    pub actor_name: String,
    /// `browser` | `desktop` | `link`.
    pub via: String,
    /// Готовая подпись, например «Администратор (десктоп)».
    pub actor_label: String,
    pub action: String,
    #[serde(default)]
    pub second_line: Option<String>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub conversation_id: Option<i64>,
    #[serde(default)]
    pub conversation_title: Option<String>,
    /// Заявка беседы; None - беседа другого вида.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub request_id: Option<i64>,
    #[serde(default)]
    pub request_deleted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModLogListResponseDto {
    pub rows: Vec<ModLogRowDto>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub next_before_id: Option<i64>,
}

/// Список удалённых (D-09): отдаётся всегда, без режима.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeletedListRequestDto {
    /// Фильтр «Беседа или автор»: название беседы, участник диалога или автор сообщения.
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub before_id: Option<i64>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeletedRowDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    pub conversation_title: String,
    #[specta(type = i32)]
    pub message_id: i64,
    pub author_name: String,
    #[specta(type = i32)]
    pub deleted_at_utc: i64,
    pub deleted_by_admin: bool,
    #[specta(type = i32)]
    pub attachment_count: i64,
    /// Заявка беседы; None - беседа другого вида.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub request_id: Option<i64>,
    #[serde(default)]
    pub request_deleted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeletedListResponseDto {
    pub rows: Vec<DeletedRowDto>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub next_before_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MessageRefDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = i32)]
    pub message_id: i64,
}

/// Запись о скачивании файла чужой беседы (D-06): только id вложения, имени файла нет.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FileDownloadLogRequestDto {
    #[specta(type = i32)]
    pub attachment_id: i64,
}

/// Вложение в теле «Показать»/версиях; `unavailable` — файла на диске уже нет.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModAttachmentDto {
    #[specta(type = i32)]
    pub id: i64,
    pub name: String,
    pub mime: String,
    #[specta(type = i32)]
    pub size: i64,
    #[serde(default)]
    pub unavailable: bool,
    /// В версиях правки: вложение убрано этой правкой.
    #[serde(default)]
    pub removed_by_edit: bool,
    /// Файл удалён из «Вложений» заявки, сообщение при этом не правили (D-19 ф.56).
    /// Вместе с `removed_by_edit` не бывает.
    #[serde(default)]
    pub file_deleted: bool,
}

/// Тело «Показать» — только в режиме (D-09).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeletedShowResponseDto {
    pub body_json: String,
    pub body_text: String,
    pub attachments: Vec<ModAttachmentDto>,
}

/// Итог действия администратора над сообщением (удаление, стирание навсегда).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModActionResponseDto {
    pub changed: bool,
}

/// Список бесед расследования: ТОЛЬКО в режиме, иначе 409 INVESTIGATION_OFF; срок
/// не продлевается и журнал не пишется.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModConversationsListRequestDto {
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub offset: Option<i64>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModConversationRowDto {
    #[specta(type = i32)]
    pub id: i64,
    pub title: String,
    pub kind: String,
    /// Беседа, в которой администратор не состоит.
    pub foreign: bool,
    pub archived: bool,
    /// Первые три участника.
    pub participants: Vec<String>,
    #[specta(type = i32)]
    pub rest_count: i64,
    /// Число участников комнаты «для всех»; у остальных видов None. У этого вида
    /// `participants` и `rest_count` не заполняются.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub member_count: Option<i64>,
    /// Время последнего сообщения; текст не отдаётся.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub last_message_at_utc: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModConversationsListResponseDto {
    pub rows: Vec<ModConversationRowDto>,
    #[specta(type = i32)]
    pub total: i64,
}

/// Список заявок расследования (D-22 ф.56): правила те же, что у списка бесед.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRequestsListRequestDto {
    /// Начало номера заявки или ФИО участвующего.
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub offset: Option<i64>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRequestRowDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = i32)]
    pub request_id: i64,
    pub request_type: String,
    pub request_deleted: bool,
    /// Первые три участвующих, автор заявки первым.
    pub participant_names: Vec<String>,
    #[specta(type = i32)]
    pub participant_total: i64,
    /// Время последнего сообщения; текст не отдаётся.
    #[specta(type = Option<i32>)]
    pub last_message_at_utc: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRequestsListResponseDto {
    /// `false` - старая переписка ещё не перенесена, `rows` пуст.
    pub migrated: bool,
    pub rows: Vec<ModRequestRowDto>,
    #[specta(type = i32)]
    pub total: i64,
}

/// Заявка открытой беседы: шапка и полоса состояния (D-24 ф.56).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRequestDto {
    #[specta(type = i32)]
    pub id: i64,
    pub request_type: String,
    pub status: String,
    pub resolution_notes: Option<String>,
    pub deleted: bool,
    pub author_name: String,
    /// Где устройство сейчас; только у ремонта.
    pub place_path: Option<String>,
    /// Место открытого захода в сервис.
    pub service_place_path: Option<String>,
    #[specta(type = Option<i32>)]
    pub merged_into_request_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModParticipantDto {
    #[specta(type = i32)]
    pub user_id: i64,
    pub name: String,
    pub role: String,
    pub active: bool,
}

/// Сообщение для администратора: поля обычного сообщения плюс признаки удаления.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChatModMessageDto {
    #[specta(type = i32)]
    pub id: i64,
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = i32)]
    pub seq: i64,
    #[specta(type = i32)]
    pub rev: i64,
    pub kind: String,
    #[specta(type = Option<i32>)]
    pub author_user_id: Option<i64>,
    #[serde(default)]
    pub author_full_name: Option<String>,
    pub body_json: String,
    pub body_text: String,
    #[specta(type = i32)]
    pub created_at_utc: i64,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub edited_at_utc: Option<i64>,
    #[serde(default)]
    pub attachments: Vec<ModAttachmentDto>,
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub deleted_at_utc: Option<i64>,
    #[serde(default)]
    pub deleted_by_admin: bool,
    /// Тело удалённого сообщения (только в режиме); у живых None.
    #[serde(default)]
    pub deleted_body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModConversationOpenRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModConversationOpenResponseDto {
    pub conversation: ModConversationRowDto,
    pub participants: Vec<ModParticipantDto>,
    pub messages: Vec<ChatModMessageDto>,
    pub has_more: bool,
    /// Только у беседы заявки.
    #[serde(default)]
    pub request: Option<ModRequestDto>,
    /// События заявки, как в ней самой; у других бесед пусто.
    #[serde(default)]
    pub events: Vec<RequestChatEventDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModHistoryRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    /// Страница старше этого seq; None — самая свежая.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub before_seq: Option<i64>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModHistoryResponseDto {
    pub messages: Vec<ChatModMessageDto>,
    pub has_more: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModMessageInfoResponseDto {
    #[specta(type = i32)]
    pub message_id: i64,
    pub author_name: String,
    #[specta(type = i32)]
    pub created_at_utc: i64,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub edited_at_utc: Option<i64>,
    pub reads: Vec<ModReadRowDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModReadRowDto {
    #[specta(type = i32)]
    pub user_id: i64,
    pub name: String,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub read_at_utc: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRevisionDto {
    #[specta(type = i32)]
    pub at_utc: i64,
    /// Первая версия (оригинал).
    pub original: bool,
    pub body_json: String,
    pub body_text: String,
    pub attachments: Vec<ModAttachmentDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRevisionsResponseDto {
    pub revisions: Vec<ModRevisionDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModFileDownloadLogRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = i32)]
    pub message_id: i64,
    #[specta(type = i32)]
    pub attachment_id: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRoomsListRequestDto {
    #[serde(default)]
    pub query: Option<String>,
    /// Фильтр «Состояние»: `active` - активные, `archived` - в архиве; иначе все.
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub offset: Option<i64>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRoomRowDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    pub title: String,
    /// `room` | `everyone`.
    pub kind: String,
    #[serde(default)]
    pub author_name: Option<String>,
    pub no_author: bool,
    #[specta(type = i32)]
    pub active_members: i64,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRoomsListResponseDto {
    pub rows: Vec<ModRoomRowDto>,
    #[specta(type = i32)]
    pub total: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModPeopleSearchRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    pub query: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModPersonDto {
    #[specta(type = i32)]
    pub user_id: i64,
    pub name: String,
    pub is_member: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModPeopleSearchResponseDto {
    pub people: Vec<ModPersonDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModAuthorAssignRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = i32)]
    pub author_user_id: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRoomOpenToAllRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRoomArchiveRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRoomUnarchiveRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    /// Кому вернуть роль Автора при разархивации; необязателен.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub author_user_id: Option<i64>,
}
