//! DTO ядра мессенджера (Phase 43). `specta::Type` есть у тех, что входят в запросы и ответы
//! команд десктопа: чат заявки и операции `im_*` из `tauri_cmds/im.rs` (Phase 56). Остальные
//! ходят только по HTTP: раздел «Чат» в десктопе скрыт.

use serde::{Deserialize, Serialize};
use specta::Type;

/// Состояние присутствия пользователя (Phase 55.2, D-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum PresenceState {
    Online,
    Away,
    Offline,
}

/// Присутствие одного пользователя в снимке.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImPresenceUserDto {
    #[specta(type = i32)]
    pub user_id: i64,
    pub state: PresenceState,
}

/// Снимок присутствия (ONL-01): начальное состояние, дальше идут кадры `im_presence`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImPresenceSnapshotDto {
    pub users: Vec<ImPresenceUserDto>,
}

/// Что делает собеседник в поле ввода (Phase 55.2, D-14..D-16).
/// `Type` нужен из-за `WsEvent::RequestChatTyping` (Phase 56).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum TypingState {
    Typing,
    Sticker,
    Stop,
}

/// Сигнал набора от клиента (ONL-02). Отправителя и его имени здесь нет: их
/// берёт сервер из сессии и БД.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImTypingRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    pub state: TypingState,
    /// Ключ устройства (вкладки, окна Link) в пределах пользователя: `stop` одного не гасит
    /// набор другого (IN-01 ревью 55.2). Нет у старых клиентов - одно устройство.
    #[serde(default)]
    pub device: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImMessageDto {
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
    /// Отдаётся только автору сообщения.
    pub client_msg_id: Option<String>,
    pub is_own: bool,
    pub body_json: String,
    pub body_text: String,
    #[specta(type = i32)]
    pub created_at_utc: i64,
    #[serde(default)]
    #[specta(type = Option<i32>)]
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
    /// Время последней правки (Фаза 50); None — не правилось.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub edited_at_utc: Option<i64>,
    /// Сообщение удалено: тело пустая обёртка, текст, вложения и реакции не отдаются (D-06).
    #[serde(default)]
    pub deleted: bool,
    /// Стёрто навсегда (Фаза 52, D-10): надгробие в дельте по `rev`, клиент убирает строку.
    /// У такой строки `deleted` тоже true, тело пустое, автора и вложений нет.
    #[serde(default)]
    pub purged: bool,
    /// Реакции по эмодзи с признаком «моя» (D-12).
    #[serde(default)]
    pub reactions: Vec<ImReactionDto>,
    /// Первоисточник пересланного сообщения (D-18).
    #[serde(default)]
    pub forwarded_from: Option<ImForwardedFromDto>,
    /// Повод внимания читателя: `mention` | `reply` | `all` | `added` (Фаза 51, D-06).
    /// Считается сервером по строкам читателя; автор своё сообщение не получает.
    #[serde(default)]
    pub attention: Option<String>,
    /// Ревизия, на которой повод появился: новое упоминание при правке отличается от старого.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub attention_rev: Option<i64>,
    /// Упоминание читателя добавлено правкой уже прочитанного сообщения и ещё не снято
    /// (есть строка `im_mention_unread`). `attention`/`attentionRev` этим признаком не меняются.
    #[serde(default)]
    pub mention_unseen: bool,
    /// «из заявки №N»: сообщение пришло при объединении заявок (Phase 56, D-29).
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub moved_from_request_id: Option<i64>,
    /// Своё сообщение заявки прочитано другой стороной, хотя `peerLastReadSeq` до него
    /// не дошёл (Phase 56, D-08).
    #[serde(default)]
    pub read_by_other: bool,
}

/// Реакция одним эмодзи: сколько человек поставили и ставил ли читатель.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImReactionDto {
    pub emoji: String,
    #[specta(type = i32)]
    pub count: i64,
    pub mine: bool,
}

/// Автор первоисточника пересланного сообщения.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImForwardedFromDto {
    #[specta(type = Option<i32>)]
    pub author_user_id: Option<i64>,
    pub author_name: String,
}

/// Цитата ответа. При `available = false` автор и текст не отдаются (оригинал
/// до окна видимости читателя).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImReplyToDto {
    #[specta(type = i32)]
    pub id: i64,
    #[specta(type = i32)]
    pub seq: i64,
    pub available: bool,
    pub author_full_name: Option<String>,
    pub preview: Option<String>,
    /// Оригинал удалён: автор и превью не отдаются (D-04).
    #[serde(default)]
    pub deleted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImMessageAttachmentDto {
    #[specta(type = i32)]
    pub id: i64,
    pub name: String,
    pub mime: String,
    #[specta(type = i32)]
    pub size: i64,
    pub has_thumb: bool,
    /// Файл удалён из «Вложений» заявки (D-19): на его месте плитка «Файл удалён».
    /// У стёртого навсегда `name` и `mime` пустые. В диалогах и комнатах всегда `false`.
    #[serde(default)]
    pub deleted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImSendRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    pub client_msg_id: String,
    /// Простой текст; ровно одно из `text` / `doc`.
    #[serde(default)]
    pub text: Option<String>,
    /// JSON-строка обёртки документа `{v, doc}` (валидируется сервером).
    #[serde(default)]
    pub doc: Option<String>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub reply_to_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImSendOutcomeDto {
    pub message: ImMessageDto,
    pub replay: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImCursorDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = i32)]
    pub rev: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImSyncRequestDto {
    #[serde(default)]
    pub cursors: Vec<ImCursorDto>,
    #[specta(type = Option<i32>)]
    pub limit: Option<i64>,
    /// Если задано, беседы без курсора вне списка пропускаются (Фаза 48).
    #[serde(default)]
    #[specta(type = Option<Vec<i32>>)]
    pub conversation_ids: Option<Vec<i64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImConversationDto {
    #[specta(type = i32)]
    pub id: i64,
    pub kind: String,
    pub title: Option<String>,
    #[specta(type = i32)]
    pub last_seq: i64,
    #[specta(type = i32)]
    pub last_read_seq: i64,
    pub read_only: bool,
    #[specta(type = Option<i32>)]
    pub left_seq: Option<i64>,
    /// Значение БД (`creator`/`member`); подпись «Автор» рисует клиент (D-01).
    #[serde(default)]
    pub my_role: Option<String>,
    #[serde(default)]
    pub archived: bool,
    /// `left` / `archived` / `peer_disabled` / `request_closed`.
    #[serde(default)]
    pub read_only_reason: Option<String>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub pinned_at_utc: Option<i64>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub peer_user_id: Option<i64>,
    #[serde(default)]
    pub peer_full_name: Option<String>,
    #[serde(default)]
    pub last_message: Option<ImLastMessageDto>,
    /// Серверный счётчик непрочитанного (D-07).
    #[serde(default)]
    #[specta(type = i32)]
    pub unread_count: i64,
    /// Непрочитанные обращения к читателю: упоминание, «@все», ответ ему (Фаза 51, D-04).
    /// Считается и в заглушённой беседе.
    #[serde(default)]
    #[specta(type = i32)]
    pub unread_mention_count: i64,
    /// Сообщения с непрочитанными реакциями читателя (Фаза 51, D-07/D-31); не зависит от
    /// настройки «Уведомлять о реакциях» и от заглушения.
    #[serde(default)]
    #[specta(type = i32)]
    pub unread_reaction_count: i64,
    /// Максимальная rev окна беседы - стартовый курсор `im_sync` для закрытых бесед.
    #[serde(default)]
    #[specta(type = i32)]
    pub last_rev: i64,
    /// Курсор прочтения собеседника диалога (галочки, D-05); в заявке - наибольший курсор
    /// «другой стороны» (Phase 56, D-08); в комнате null.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub peer_last_read_seq: Option<i64>,
    /// ФИО текущих участников комнаты; в диалоге и у комнаты «для всех» пусто.
    #[serde(default)]
    pub member_names: Vec<String>,
    /// Число сотрудников с доступом (включая самого читателя); только у вида `everyone` (55.1).
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub member_count: Option<i64>,
    /// Закреплённое в беседе сообщение (D-09); удаление снимает закреп.
    #[serde(default)]
    pub pinned_message: Option<ImPinnedMessageDto>,
    /// Заглушена ли беседа самим пользователем (Phase 51, D-01/D-03).
    #[serde(default)]
    pub muted: bool,
    /// Номер заявки; только у вида `request` (Phase 56).
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub request_id: Option<i64>,
    /// Может ли читатель закреплять сообщения.
    #[serde(default)]
    pub can_pin: bool,
}

/// Закреплённое сообщение беседы.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImPinnedMessageDto {
    #[specta(type = i32)]
    pub id: i64,
    #[specta(type = i32)]
    pub seq: i64,
    pub author_full_name: Option<String>,
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImLastMessageDto {
    pub kind: String,
    #[specta(type = Option<i32>)]
    pub author_user_id: Option<i64>,
    pub body_text: String,
    #[specta(type = i32)]
    pub created_at_utc: i64,
    #[serde(default)]
    pub author_full_name: Option<String>,
    /// Последнее сообщение удалено: bodyText пуст.
    #[serde(default)]
    pub deleted: bool,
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
    /// Комната «для всех» (55.1, D-01): список участников при этом обязан быть пуст.
    #[serde(default)]
    pub everyone: bool,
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

/// Для `im_everyone_overview` (55.1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImEveryoneOverviewRequestDto {
    /// Фильтр по названию вышедших комнат; учитываются первые 80 знаков.
    #[serde(default)]
    pub query: Option<String>,
}

/// Число «всех» и комнаты «для всех», из которых вызывающий вышел (D-05, D-15).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImEveryoneOverviewDto {
    pub member_count: i64,
    pub left: Vec<ImEveryoneLeftDto>,
    /// Вызывающий сам входит во «всех» (D-03). Системная запись десктопа - нет: ей клиент
    /// не предлагает «Все сотрудники» и «Открыть для всех», сервер их всё равно отвергнет
    /// (WR-02).
    pub eligible: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImEveryoneLeftDto {
    pub conversation_id: i64,
    pub title: String,
    pub last_activity_at_utc: i64,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImMarkReadRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = i32)]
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
    /// Кому перейдёт роль Автора при его выходе: true только в ответе Автору комнаты
    /// «для всех».
    #[serde(default)]
    pub is_successor: bool,
    /// Вышел из комнаты «для всех»: в составе виден, но не присутствует.
    #[serde(default)]
    pub left: bool,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImSyncConversationDto {
    pub conversation: ImConversationDto,
    pub messages: Vec<ImMessageDto>,
    pub reload: bool,
}

/// Запрос страницы истории беседы (Фаза 48): не более одного указателя.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImHistoryRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub before_seq: Option<i64>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub after_seq: Option<i64>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub around_seq: Option<i64>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub limit: Option<i64>,
}

/// Страница истории по возрастанию seq.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImHistoryResponseDto {
    pub messages: Vec<ImMessageDto>,
    pub has_older: bool,
    pub has_newer: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImSyncResponseDto {
    pub conversations: Vec<ImSyncConversationDto>,
}

/// Тело `im_draft_put`: пустое `body` удаляет черновик (D-01).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImDraftPutRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    pub body: String,
    #[serde(default)]
    pub format: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImDraftPutResponseDto {
    #[specta(type = i32)]
    pub updated_at_utc: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImDraftDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    pub body: String,
    pub format: String,
    #[specta(type = i32)]
    pub updated_at_utc: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImDraftListResponseDto {
    pub drafts: Vec<ImDraftDto>,
}

/// «Часто используемые» эмодзи пользователя (Phase 49, D-18): по убыванию частоты.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImEmojiRecentDto {
    pub items: Vec<String>,
}

/// Запрос «эмодзи использовано».
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImEmojiUseRequestDto {
    pub emoji: String,
}

/// Оформление Link/чата пользователя (D-08/D-10).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LinkPrefsDto {
    /// `A` | `B` | `V`.
    pub direction: String,
    /// 1..=3.
    #[specta(type = i32)]
    pub icon: i64,
    /// `system` | `light` | `dark` (D-20).
    pub theme: String,
    pub notif_enabled: bool,
    /// `own` | `system`.
    pub notif_kind: String,
    /// `timed` | `sticky`.
    pub notif_mode: String,
    pub notif_sound: bool,
    /// Прежнее поле для установленных Link: равно `notif_chat_reactions` (D-19).
    pub notif_reactions: bool,
    /// `bright` | `soft` | `bell`.
    pub notif_sound_set: String,
    /// Сообщения чата: диалоги, комнаты и «Общий чат».
    pub notif_chat_messages: bool,
    /// Упоминания в чате.
    pub notif_chat_mentions: bool,
    /// Реакции в чате.
    pub notif_chat_reactions: bool,
    /// Сообщения заявок.
    pub notif_req_messages: bool,
    /// Упоминания в заявках.
    pub notif_req_mentions: bool,
    /// Реакции в заявках.
    pub notif_req_reactions: bool,
    /// Новые заявки (Менеджер и Администратор, D-20).
    pub notif_req_new: bool,
    /// Изменения статуса заявки.
    pub notif_req_status: bool,
    /// Прочие события заявок.
    pub notif_req_other: bool,
}

/// Поля userId нет намеренно: пишется только строка пользователя из сессии.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkPrefsSetRequestDto {
    #[serde(default)]
    pub direction: Option<String>,
    #[serde(default)]
    pub icon: Option<i64>,
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub notif_enabled: Option<bool>,
    #[serde(default)]
    pub notif_kind: Option<String>,
    #[serde(default)]
    pub notif_mode: Option<String>,
    #[serde(default)]
    pub notif_sound: Option<bool>,
    /// Прежнее поле (старый Link): действует на обе группы, если у группы нет своего значения.
    #[serde(default)]
    pub notif_reactions: Option<bool>,
    #[serde(default)]
    pub notif_sound_set: Option<String>,
    #[serde(default)]
    pub notif_chat_messages: Option<bool>,
    #[serde(default)]
    pub notif_chat_mentions: Option<bool>,
    #[serde(default)]
    pub notif_chat_reactions: Option<bool>,
    #[serde(default)]
    pub notif_req_messages: Option<bool>,
    #[serde(default)]
    pub notif_req_mentions: Option<bool>,
    #[serde(default)]
    pub notif_req_reactions: Option<bool>,
    #[serde(default)]
    pub notif_req_new: Option<bool>,
    #[serde(default)]
    pub notif_req_status: Option<bool>,
    #[serde(default)]
    pub notif_req_other: Option<bool>,
}

/// Заглушение беседы; поля userId нет намеренно: пишется строка пользователя из сессии.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImMuteRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    pub muted: bool,
}

/// Правка сообщения: ровно одно из `text` / `doc`, как в отправке.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImEditRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = i32)]
    pub message_id: i64,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub doc: Option<String>,
    /// Клиент умеет таблицы (ревью 54, WR-01). Старые клиенты поле не шлют: их редактор при
    /// разборе отбрасывает узел `table`, и правка без признака не вправе убрать таблицу.
    #[serde(default)]
    pub tables_supported: bool,
}

/// Удаление сообщения; ответ - `ImMessageDto` с `deleted = true`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImDeleteRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = i32)]
    pub message_id: i64,
}

/// Реакция: идемпотентная установка (`present`), не переключатель.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImReactRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = i32)]
    pub message_id: i64,
    pub emoji: String,
    pub present: bool,
}

/// Закрепление сообщения беседы; `message_id = None` - открепить.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImMessagePinRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub message_id: Option<i64>,
}

/// Одна цель пересылки с собственным идемпотентным ключом.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImForwardTargetDto {
    pub conversation_id: i64,
    pub client_msg_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImForwardRequestDto {
    pub source_conversation_id: i64,
    pub message_id: i64,
    #[serde(default)]
    pub targets: Vec<ImForwardTargetDto>,
}

/// Итог пересылки в одну цель (D-18): отказ одной цели не рвёт остальные.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImForwardResultDto {
    pub conversation_id: i64,
    pub ok: bool,
    #[serde(default)]
    pub replay: bool,
    #[serde(default)]
    pub message: Option<ImMessageDto>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImForwardResponseDto {
    pub results: Vec<ImForwardResultDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImMessageInfoRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = i32)]
    pub message_id: i64,
}

/// Прочитавший; `time_unknown` - время восстановить нельзя (бэкфилл, D-31).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImInfoReaderDto {
    #[specta(type = i32)]
    pub user_id: i64,
    pub full_name: String,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub read_at_utc: Option<i64>,
    #[serde(default)]
    pub time_unknown: bool,
    /// Общая учётная запись десктопов (Phase 56, D-30).
    #[serde(default)]
    pub is_desktop_admin: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImInfoPersonDto {
    #[specta(type = i32)]
    pub user_id: i64,
    pub full_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImInfoReactionDto {
    pub emoji: String,
    pub users: Vec<ImInfoPersonDto>,
}

/// «Информация о сообщении» (D-25, D-31).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImMessageInfoDto {
    #[serde(default)]
    pub readers: Vec<ImInfoReaderDto>,
    #[serde(default)]
    pub unread: Vec<ImInfoPersonDto>,
    #[serde(default)]
    pub reactions: Vec<ImInfoReactionDto>,
    /// Диалог: время прочтения собеседником.
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub peer_read_at_utc: Option<i64>,
    #[serde(default)]
    pub peer_read_time_unknown: bool,
    #[serde(default)]
    pub readers_more: bool,
    #[serde(default)]
    pub unread_more: bool,
    /// Вызывающий - вышедший участник: данные заморожены на момент выхода, «Все прочитали»
    /// о нём сказать нельзя (клиент пишет «Нет данных»).
    #[serde(default)]
    pub frozen: bool,
    /// Чьё прочтение даёт ✓✓: `employee` | `specialist` | `specialistParty`. Только у
    /// своего сообщения в заявке (Phase 56, DSN-08).
    #[serde(default)]
    pub legend: Option<String>,
}

/// Поиск по сообщениям доступных читателю бесед (D-29).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImSearchRequestDto {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub before_id: Option<i64>,
}

/// Совпадение: `match_start`/`match_len` считаются в знаках `snippet`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImSearchItemDto {
    pub message_id: i64,
    pub conversation_id: i64,
    pub seq: i64,
    pub created_at_utc: i64,
    #[serde(default)]
    pub author_full_name: Option<String>,
    #[serde(default)]
    pub conversation_title: Option<String>,
    pub snippet: String,
    pub match_start: i64,
    pub match_len: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImSearchResponseDto {
    pub items: Vec<ImSearchItemDto>,
    pub has_more: bool,
}

/// Phase 51 (D-08): запрос списка непрочитанных реакций; без беседы - по всем.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImReactionsUnreadRequestDto {
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub conversation_id: Option<i64>,
}

/// Непрочитанная реакция на сообщение читателя.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImReactionUnreadDto {
    #[specta(type = i32)]
    pub message_id: i64,
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = i32)]
    pub seq: i64,
    #[specta(type = i32)]
    pub reactor_user_id: i64,
    pub reactor_full_name: String,
    pub emoji: String,
    #[specta(type = i32)]
    pub created_at_utc: i64,
    pub message_preview: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImReactionsUnreadResponseDto {
    pub items: Vec<ImReactionUnreadDto>,
}

/// Фаза 52 (R-WR-04): упоминания от правок в беседе просмотрены.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImMentionsSeenRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
}

/// G2: пометки отправителя об отсутствующих упомянутых в беседе.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImMentionNoticesRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImMentionNoticeDto {
    #[specta(type = i32)]
    pub message_id: i64,
    pub full_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImMentionNoticesResponseDto {
    pub notices: Vec<ImMentionNoticeDto>,
}

/// G2 «Скрыть»: пометка одного своего сообщения.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImMentionNoticeHideRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = i32)]
    pub message_id: i64,
}

/// Phase 51 (D-08): реакции на перечисленные сообщения просмотрены.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImReactionsSeenRequestDto {
    #[specta(type = i32)]
    pub conversation_id: i64,
    #[specta(type = Vec<i32>)]
    pub message_ids: Vec<i64>,
}
