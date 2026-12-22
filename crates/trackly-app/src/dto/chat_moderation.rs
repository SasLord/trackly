//! Контракт модерации чата (Фаза 52). Одни и те же DTO служат HTTP-маршрутам и
//! Tauri-близнецам `chatmod_*` (план 52-18), поэтому на них `specta::Type`. Имена
//! маршрутов зафиксированы в [`CHATMOD_ROUTES`] и далее не переименовываются. Ни одно
//! имя не начинается с `im_`, а Link-прокси отклоняет всё с префиксом `chatmod_`.

use serde::{Deserialize, Serialize};
use specta::Type;

/// 18 маршрутов модерации (после префикса `/api/`).
pub const CHATMOD_ROUTES: [&str; 18] = [
    "chatmod_mode_get",
    "chatmod_mode_set",
    "chatmod_log_list",
    "chatmod_deleted_list",
    "chatmod_deleted_show",
    "chatmod_message_purge",
    "chatmod_message_delete",
    "chatmod_conversations_list",
    "chatmod_conversation_open",
    "chatmod_history",
    "chatmod_message_info",
    "chatmod_revisions",
    "chatmod_file_download_log",
    "chatmod_rooms_list",
    "chatmod_people_search",
    "chatmod_author_assign",
    "chatmod_room_archive",
    "chatmod_room_unarchive",
];

/// Канал действия администратора: подпись «Администратор (десктоп)» выводится из него (D-02).
pub const VIA_BROWSER: &str = "browser";
pub const VIA_DESKTOP: &str = "desktop";

/// Состояние режима расследования. Срок серверный (D-01).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModeStateDto {
    pub active: bool,
    #[serde(default)]
    pub since_utc: Option<i64>,
    #[serde(default)]
    pub expires_at_utc: Option<i64>,
    /// `browser` | `desktop`; None, когда режим выключен.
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
    pub actor_user_id: Option<i64>,
    #[serde(default)]
    pub conversation_query: Option<String>,
    /// Курсор: id последней полученной строки.
    #[serde(default)]
    pub before_id: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModLogRowDto {
    pub id: i64,
    pub at_utc: i64,
    pub actor_user_id: i64,
    pub actor_name: String,
    /// `browser` | `desktop`.
    pub via: String,
    /// Готовая подпись, например «Администратор (десктоп)».
    pub actor_label: String,
    pub action: String,
    #[serde(default)]
    pub second_line: Option<String>,
    #[serde(default)]
    pub conversation_id: Option<i64>,
    #[serde(default)]
    pub conversation_title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModLogListResponseDto {
    pub rows: Vec<ModLogRowDto>,
    #[serde(default)]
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
    pub before_id: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeletedRowDto {
    pub conversation_id: i64,
    pub conversation_title: String,
    pub message_id: i64,
    pub author_name: String,
    pub deleted_at_utc: i64,
    pub deleted_by_admin: bool,
    pub attachment_count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeletedListResponseDto {
    pub rows: Vec<DeletedRowDto>,
    #[serde(default)]
    pub next_before_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MessageRefDto {
    pub conversation_id: i64,
    pub message_id: i64,
}

/// Запись о скачивании файла чужой беседы (D-06): только id вложения, имени файла нет.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FileDownloadLogRequestDto {
    pub attachment_id: i64,
}

/// Вложение в теле «Показать»/версиях; `unavailable` — файла на диске уже нет.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModAttachmentDto {
    pub id: i64,
    pub name: String,
    pub mime: String,
    pub size: i64,
    #[serde(default)]
    pub unavailable: bool,
    /// В версиях правки: вложение убрано этой правкой.
    #[serde(default)]
    pub removed_by_edit: bool,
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
    pub offset: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModConversationRowDto {
    pub id: i64,
    pub title: String,
    pub kind: String,
    /// Беседа, в которой администратор не состоит.
    pub foreign: bool,
    pub archived: bool,
    /// Первые три участника.
    pub participants: Vec<String>,
    pub rest_count: i64,
    /// Время последнего сообщения; текст не отдаётся.
    #[serde(default)]
    pub last_message_at_utc: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModConversationsListResponseDto {
    pub rows: Vec<ModConversationRowDto>,
    pub total: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModParticipantDto {
    pub user_id: i64,
    pub name: String,
    pub role: String,
    pub active: bool,
}

/// Сообщение для администратора: поля обычного сообщения плюс признаки удаления.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChatModMessageDto {
    pub id: i64,
    pub conversation_id: i64,
    pub seq: i64,
    pub rev: i64,
    pub kind: String,
    pub author_user_id: Option<i64>,
    #[serde(default)]
    pub author_full_name: Option<String>,
    pub body_json: String,
    pub body_text: String,
    pub created_at_utc: i64,
    #[serde(default)]
    pub edited_at_utc: Option<i64>,
    #[serde(default)]
    pub attachments: Vec<ModAttachmentDto>,
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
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
    pub conversation_id: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModConversationOpenResponseDto {
    pub conversation: ModConversationRowDto,
    pub participants: Vec<ModParticipantDto>,
    pub messages: Vec<ChatModMessageDto>,
    pub has_more: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModHistoryRequestDto {
    pub conversation_id: i64,
    /// Страница старше этого seq; None — самая свежая.
    #[serde(default)]
    pub before_seq: Option<i64>,
    #[serde(default)]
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
    pub message_id: i64,
    pub author_name: String,
    pub created_at_utc: i64,
    #[serde(default)]
    pub edited_at_utc: Option<i64>,
    pub reads: Vec<ModReadRowDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModReadRowDto {
    pub user_id: i64,
    pub name: String,
    #[serde(default)]
    pub read_at_utc: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRevisionDto {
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
    pub conversation_id: i64,
    pub message_id: i64,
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
    pub offset: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRoomRowDto {
    pub conversation_id: i64,
    pub title: String,
    #[serde(default)]
    pub author_name: Option<String>,
    pub no_author: bool,
    pub active_members: i64,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRoomsListResponseDto {
    pub rows: Vec<ModRoomRowDto>,
    pub total: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModPeopleSearchRequestDto {
    pub conversation_id: i64,
    pub query: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModPersonDto {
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
    pub conversation_id: i64,
    pub author_user_id: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRoomArchiveRequestDto {
    pub conversation_id: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModRoomUnarchiveRequestDto {
    pub conversation_id: i64,
    /// Кому вернуть роль Автора при разархивации; необязателен.
    #[serde(default)]
    pub author_user_id: Option<i64>,
}
