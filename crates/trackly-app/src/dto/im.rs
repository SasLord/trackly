//! DTO ядра мессенджера (Phase 43). Маршруты Tauri-близнецов не имеют (D-02),
//! поэтому specta не нужна — обычный serde.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImMessageDto {
    pub id: i64,
    pub conversation_id: i64,
    pub seq: i64,
    pub rev: i64,
    pub kind: String,
    pub author_user_id: Option<i64>,
    /// Отдаётся только автору сообщения.
    pub client_msg_id: Option<String>,
    pub is_own: bool,
    pub body_json: String,
    pub body_text: String,
    pub created_at_utc: i64,
    #[serde(default)]
    pub reply_to_id: Option<i64>,
    /// ФИО автора; у системной строки пусто.
    #[serde(default)]
    pub author_full_name: Option<String>,
    /// Снимок цитируемого сообщения, собранный сервером по окну читателя (RTE-06).
    #[serde(default)]
    pub reply_to: Option<ImReplyToDto>,
    /// Живые вложения сообщения; клиент не ходит за метаданными по id из документа.
    #[serde(default)]
    pub attachments: Vec<ImMessageAttachmentDto>,
}

/// Цитата ответа. При `available = false` автор и текст не отдаются (оригинал
/// до окна видимости читателя).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImReplyToDto {
    pub id: i64,
    pub seq: i64,
    pub available: bool,
    pub author_full_name: Option<String>,
    pub preview: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImMessageAttachmentDto {
    pub id: i64,
    pub name: String,
    pub mime: String,
    pub size: i64,
    pub has_thumb: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImSendRequestDto {
    pub conversation_id: i64,
    pub client_msg_id: String,
    /// Простой текст; ровно одно из `text` / `doc`.
    #[serde(default)]
    pub text: Option<String>,
    /// JSON-строка обёртки документа `{v, doc}` (валидируется сервером).
    #[serde(default)]
    pub doc: Option<String>,
    #[serde(default)]
    pub reply_to_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImSendOutcomeDto {
    pub message: ImMessageDto,
    pub replay: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImCursorDto {
    pub conversation_id: i64,
    pub rev: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImSyncRequestDto {
    #[serde(default)]
    pub cursors: Vec<ImCursorDto>,
    pub limit: Option<i64>,
    /// Если задано, беседы без курсора вне списка пропускаются (Фаза 48).
    #[serde(default)]
    pub conversation_ids: Option<Vec<i64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImConversationDto {
    pub id: i64,
    pub kind: String,
    pub title: Option<String>,
    pub last_seq: i64,
    pub last_read_seq: i64,
    pub read_only: bool,
    pub left_seq: Option<i64>,
    /// Значение БД (`creator`/`member`); подпись «Автор» рисует клиент (D-01).
    #[serde(default)]
    pub my_role: Option<String>,
    #[serde(default)]
    pub archived: bool,
    /// `left` / `archived` / `peer_disabled`.
    #[serde(default)]
    pub read_only_reason: Option<String>,
    #[serde(default)]
    pub pinned_at_utc: Option<i64>,
    #[serde(default)]
    pub peer_user_id: Option<i64>,
    #[serde(default)]
    pub peer_full_name: Option<String>,
    #[serde(default)]
    pub last_message: Option<ImLastMessageDto>,
    /// Серверный счётчик непрочитанного (D-07).
    #[serde(default)]
    pub unread_count: i64,
    /// Курсор прочтения собеседника диалога (галочки, D-05); в комнате null.
    #[serde(default)]
    pub peer_last_read_seq: Option<i64>,
    /// ФИО текущих участников комнаты; в диалоге пусто.
    #[serde(default)]
    pub member_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImLastMessageDto {
    pub kind: String,
    pub author_user_id: Option<i64>,
    pub body_text: String,
    pub created_at_utc: i64,
    #[serde(default)]
    pub author_full_name: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImPeopleSearchRequestDto {
    #[serde(default)]
    pub query: String,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImOpenDialogRequestDto {
    pub peer_user_id: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImRoomCreateRequestDto {
    pub title: String,
    #[serde(default)]
    pub member_user_ids: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImMembersAddRequestDto {
    pub conversation_id: i64,
    #[serde(default)]
    pub user_ids: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImMemberRemoveRequestDto {
    pub conversation_id: i64,
    pub user_id: i64,
}

/// Для `im_leave` и `im_members_list`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImConversationRefDto {
    pub conversation_id: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImTransferAuthorRequestDto {
    pub conversation_id: i64,
    pub user_id: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImPinRequestDto {
    pub conversation_id: i64,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImMarkReadRequestDto {
    pub conversation_id: i64,
    pub up_to_seq: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImPersonDto {
    pub user_id: i64,
    pub full_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImMemberDto {
    pub user_id: i64,
    pub full_name: String,
    /// Значение БД: `creator` / `member`.
    pub role: String,
    pub joined_at_utc: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImPinResponseDto {
    pub pinned_count: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImListResponseDto {
    pub conversations: Vec<ImConversationDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImSyncConversationDto {
    pub conversation: ImConversationDto,
    pub messages: Vec<ImMessageDto>,
    pub reload: bool,
}

/// Запрос страницы истории беседы (Фаза 48): не более одного указателя.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImHistoryRequestDto {
    pub conversation_id: i64,
    #[serde(default)]
    pub before_seq: Option<i64>,
    #[serde(default)]
    pub after_seq: Option<i64>,
    #[serde(default)]
    pub around_seq: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// Страница истории по возрастанию seq.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImHistoryResponseDto {
    pub messages: Vec<ImMessageDto>,
    pub has_older: bool,
    pub has_newer: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImSyncResponseDto {
    pub conversations: Vec<ImSyncConversationDto>,
}

/// Тело `im_draft_put`: пустое `body` удаляет черновик (D-01).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImDraftPutRequestDto {
    pub conversation_id: i64,
    pub body: String,
    #[serde(default)]
    pub format: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImDraftPutResponseDto {
    pub updated_at_utc: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImDraftDto {
    pub conversation_id: i64,
    pub body: String,
    pub format: String,
    pub updated_at_utc: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImDraftListResponseDto {
    pub drafts: Vec<ImDraftDto>,
}

/// «Часто используемые» эмодзи пользователя (Phase 49, D-18): по убыванию частоты.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImEmojiRecentDto {
    pub items: Vec<String>,
}

/// Запрос «эмодзи использовано».
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImEmojiUseRequestDto {
    pub emoji: String,
}

/// Оформление Link/чата пользователя (D-08/D-10).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkPrefsDto {
    /// `A` | `B` | `V`.
    pub direction: String,
    /// 1..=3.
    pub icon: i64,
}

/// Поля userId нет намеренно: пишется только строка пользователя из сессии.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkPrefsSetRequestDto {
    #[serde(default)]
    pub direction: Option<String>,
    #[serde(default)]
    pub icon: Option<i64>,
}
