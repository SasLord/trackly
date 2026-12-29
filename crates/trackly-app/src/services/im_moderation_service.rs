//! Модерация чата (Фаза 52): единственный путь чтения чужих бесед; членство
//! обходится только здесь.
//!
//! Состояние режима расследования живёт ТОЛЬКО в памяти процесса (реестр по ключу
//! сеанса, D-01): ни в cookie-сессии, ни в БД оно не хранится и перезапуск его не
//! переживает. Срок бездействия считает сервер по внедрённым часам `Clock`; единственный
//! источник срока - константа `MODE_IDLE_SECS` (конфиг, окружение и БД его не читают).
//! Включение и выключение (в том числе автоматическое) пишутся парными записями
//! `mode_on`/`mode_off` с общим `mode_id` в журнал `im_moderation_log` (D-06); проверка
//! режима и запись журнала идут в одной транзакции писателя. В журнал не попадают
//! тексты сообщений и имена файлов (D-08).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::json;
use trackly_core::auth::{authorize, Action, Identity, Role};
use trackly_core::domain::im::{name_matches, ConversationKind, PEOPLE_SEARCH_LIMIT_MAX};
use trackly_core::error::AppError;
use trackly_core::primitives::clock::Clock;
use trackly_infra::db::{pools::ReaderPool, writer_worker::WriterHandle};
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::attachments_sqlite::SqliteAttachmentRepository;
use trackly_infra::repos::im_access::{moderated_conversation_on, recipients_on};
use trackly_infra::repos::im_moderation_sqlite::{
    actions_of_group, ModLogFilter, ModLogRow, NewModLogEntry, SqliteImModerationRepository,
};
use trackly_infra::repos::im_ops;
use trackly_infra::repos::im_sqlite::{
    ForeignMessageRow, HistoryPointer, ModConversationRow, ModRequestListRow, SqliteImRepository,
};
use trackly_infra::repos::request_chat;

use super::attachment_store::AttachmentStore;
use super::im_publish::{ImPublisher, StateScope};
use super::request_chat_service::{events_dto_on, merged_into};
use crate::dto::chat_moderation::{
    ChatModMessageDto, DeletedListRequestDto, DeletedListResponseDto, DeletedRowDto,
    DeletedShowResponseDto, FileDownloadLogRequestDto, MessageRefDto, ModActionResponseDto,
    ModAttachmentDto, ModAuthorAssignRequestDto, ModConversationOpenRequestDto,
    ModConversationOpenResponseDto, ModConversationRowDto, ModConversationsListRequestDto,
    ModConversationsListResponseDto, ModHistoryRequestDto, ModHistoryResponseDto,
    ModLogListRequestDto, ModLogListResponseDto, ModLogRowDto, ModMessageInfoResponseDto,
    ModParticipantDto, ModPeopleSearchRequestDto, ModPeopleSearchResponseDto, ModPersonDto,
    ModReadRowDto, ModRequestDto, ModRequestRowDto, ModRequestsListRequestDto,
    ModRequestsListResponseDto, ModRevisionDto, ModRevisionsResponseDto, ModRoomArchiveRequestDto,
    ModRoomOpenToAllRequestDto, ModRoomRowDto, ModRoomUnarchiveRequestDto, ModRoomsListRequestDto,
    ModRoomsListResponseDto, ModeStateDto, VIA_DESKTOP, VIA_LINK,
};

/// Срок бездействия режима, секунды (D-01). Единственный источник срока в продакшене.
pub const MODE_IDLE_SECS: i64 = 3600;

/// Ключ режима: сеанс браузера, десктоп (D-02) или запуск клиента Link (D-25).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ModKey {
    Session(String),
    Desktop,
    /// `user_id` в ключе не даёт другому пользователю того же запуска унаследовать режим.
    Link {
        device_id: String,
        instance: String,
        user_id: i64,
    },
}

impl ModKey {
    /// Канал, которым действует владелец ключа.
    pub fn via(&self) -> Via {
        match self {
            ModKey::Session(_) => Via::Browser,
            ModKey::Desktop => Via::Desktop,
            ModKey::Link { .. } => Via::Link,
        }
    }
}

/// Канал действия в журнале.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Browser,
    Desktop,
    Link,
}

impl Via {
    pub fn as_str(self) -> &'static str {
        match self {
            Via::Browser => "browser",
            Via::Desktop => "desktop",
            Via::Link => VIA_LINK,
        }
    }
}

/// Причина закрытия режима (D-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeOffReason {
    Button,
    Timeout,
    Logout,
    NoAdminRights,
    Restart,
    /// Прежний запуск клиента Link закрыт (D-25).
    LinkClosed,
}

impl ModeOffReason {
    pub fn as_str(self) -> &'static str {
        match self {
            ModeOffReason::Button => "button",
            ModeOffReason::Timeout => "timeout",
            ModeOffReason::Logout => "logout",
            ModeOffReason::NoAdminRights => "no_admin_rights",
            ModeOffReason::Restart => "restart",
            ModeOffReason::LinkClosed => "link_closed",
        }
    }
}

/// Продлевает ли проверка режима срок бездействия (D-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    /// Серверное чтение чужого содержимого: открытие беседы, история, сведения,
    /// ревизии, файл, «Показать».
    Yes,
    /// Только проверка (список бесед, удаление): чужого содержимого не читают.
    No,
}

/// Состояние включённого режима.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModState {
    pub actor_user_id: i64,
    pub via: Via,
    pub mode_id: String,
    pub since: i64,
    pub last_seen: i64,
}

/// Реестр режимов в памяти процесса.
#[derive(Debug)]
pub struct ModerationRegistry {
    idle_secs: i64,
    map: Mutex<HashMap<ModKey, ModState>>,
}

impl Default for ModerationRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ModerationRegistry {
    pub fn new() -> Self {
        Self::build(MODE_IDLE_SECS)
    }

    /// Сокращённый срок для стенда D-20 и интеграционных тестов.
    #[doc(hidden)]
    pub fn with_idle_secs(secs: i64) -> Self {
        Self::build(secs)
    }

    fn build(idle_secs: i64) -> Self {
        Self {
            idle_secs,
            map: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<ModKey, ModState>> {
        self.map.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn idle_secs(&self) -> i64 {
        self.idle_secs
    }

    pub fn is_expired(&self, st: &ModState, now: i64) -> bool {
        now - st.last_seen >= self.idle_secs
    }

    pub fn get(&self, key: &ModKey) -> Option<ModState> {
        self.lock().get(key).cloned()
    }

    pub fn insert(&self, key: ModKey, st: ModState) {
        self.lock().insert(key, st);
    }

    pub fn remove(&self, key: &ModKey) -> Option<ModState> {
        self.lock().remove(key)
    }

    /// Ключ есть и не просрочен; иначе `InvestigationOff`.
    pub fn check(&self, key: &ModKey, now: i64) -> Result<ModState, AppError> {
        match self.lock().get(key) {
            Some(st) if !self.is_expired(st, now) => Ok(st.clone()),
            _ => Err(AppError::InvestigationOff),
        }
    }

    /// Продлевает срок бездействия; просроченный ключ не оживает.
    pub fn touch(&self, key: &ModKey, now: i64) -> Result<(), AppError> {
        self.check_and_touch(key, now, Touch::Yes).map(|_| ())
    }

    fn check_and_touch(&self, key: &ModKey, now: i64, touch: Touch) -> Result<ModState, AppError> {
        let mut map = self.lock();
        match map.get_mut(key) {
            Some(st) if now - st.last_seen < self.idle_secs => {
                if touch == Touch::Yes {
                    st.last_seen = now;
                }
                Ok(st.clone())
            }
            _ => Err(AppError::InvestigationOff),
        }
    }

    /// Просроченные ключи на момент `now`.
    pub fn expired(&self, now: i64) -> Vec<(ModKey, ModState)> {
        let mut v: Vec<(ModKey, ModState)> = self
            .lock()
            .iter()
            .filter(|(_, st)| self.is_expired(st, now))
            .map(|(k, st)| (k.clone(), st.clone()))
            .collect();
        v.sort_by_key(|(_, st)| st.since);
        v
    }

    /// Режимы Link устройства, кроме пары (instance, user_id) из `keep`.
    pub fn link_modes(
        &self,
        device_id: &str,
        keep: Option<(&str, i64)>,
    ) -> Vec<(ModKey, ModState)> {
        let mut v: Vec<(ModKey, ModState)> = self
            .lock()
            .iter()
            .filter(|(k, _)| match k {
                ModKey::Link {
                    device_id: d,
                    instance,
                    user_id,
                } => d == device_id && keep != Some((instance.as_str(), *user_id)),
                ModKey::Session(_) | ModKey::Desktop => false,
            })
            .map(|(k, st)| (k.clone(), st.clone()))
            .collect();
        v.sort_by_key(|(_, st)| st.since);
        v
    }

    /// Режим ли это с таким `mode_id` в реестре.
    pub fn has_mode_id(&self, mode_id: &str) -> bool {
        self.lock().values().any(|st| st.mode_id == mode_id)
    }

    /// Проверка режима для операций чтения чужого содержимого: роль Admin, тот же
    /// пользователь, что включил режим, ключ активен и не просрочен. Любая причина
    /// отказа выглядит одинаково (`InvestigationOff`, без утечки причины).
    pub fn require_mode(
        &self,
        actor: &Identity,
        key: &ModKey,
        touch: Touch,
        now: i64,
    ) -> Result<ModState, AppError> {
        if actor.role != Role::Admin {
            return Err(AppError::InvestigationOff);
        }
        let st = self.check_and_touch(key, now, touch)?;
        if actor.user_id != Some(st.actor_user_id) {
            return Err(AppError::InvestigationOff);
        }
        Ok(st)
    }

    /// Причина и время записи `mode_off` для закрываемого сейчас режима: просроченный
    /// закрывается как `timeout` временем `last_seen + срок`, остальные - как просили.
    pub fn close_plan(
        &self,
        st: &ModState,
        reason: ModeOffReason,
        now: i64,
    ) -> (ModeOffReason, i64) {
        if self.is_expired(st, now) {
            (ModeOffReason::Timeout, st.last_seen + self.idle_secs)
        } else {
            (reason, now)
        }
    }
}

/// Запись `mode_off` в журнал.
fn write_mode_off(
    repo: &SqliteImModerationRepository,
    conn: &rusqlite::Connection,
    actor_user_id: Option<i64>,
    via: &str,
    mode_id: &str,
    reason: ModeOffReason,
    at_utc: i64,
) -> Result<(), AppError> {
    repo.insert_on(
        conn,
        &NewModLogEntry {
            at_utc,
            actor_user_id,
            via: via.to_string(),
            action: "mode_off".to_string(),
            conversation_id: None,
            mode_id: Some(mode_id.to_string()),
            detail_json: Some(json!({ "reason": reason.as_str() })),
        },
    )?;
    Ok(())
}

/// Подпись канала десктопа в журнале (D-02): не зависит от `actor_user_id`.
pub const DESKTOP_ACTOR_LABEL: &str = "Администратор (десктоп)";
/// Подпись «Кто» по каналу записи: десктоп - константа, Link - «ФИО (Link)» (D-25).
/// Строится на сервере, поэтому одинакова в журнале Trackly и Link.
fn actor_label(via: &str, name: &str) -> String {
    match via {
        VIA_DESKTOP => DESKTOP_ACTOR_LABEL.to_string(),
        VIA_LINK => format!("{name} (Link)"),
        _ => name.to_string(),
    }
}
/// Страница журнала по умолчанию.
const LOG_PAGE_DEFAULT: i64 = 50;

/// «дд.мм.гггг чч:мм» по московскому времени (приложение однопоясное).
fn fmt_msk(ts: i64) -> Option<String> {
    let off = time::UtcOffset::from_hms(3, 0, 0).ok()?;
    let dt = time::OffsetDateTime::from_unix_timestamp(ts)
        .ok()?
        .to_offset(off);
    Some(format!(
        "{:02}.{:02}.{} {:02}:{:02}",
        dt.day(),
        u8::from(dt.month()),
        dt.year(),
        dt.hour(),
        dt.minute()
    ))
}

/// Идентификаторы пользователей, ФИО которых нужны для вторых строк журнала.
fn detail_user_ids(row: &ModLogRow) -> Vec<i64> {
    let Some(d) = parse_detail(row) else {
        return Vec::new();
    };
    ["msg_author_user_id", "target_user_id"]
        .iter()
        .filter_map(|k| d.get(*k).and_then(|v| v.as_i64()))
        .collect()
}

fn parse_detail(row: &ModLogRow) -> Option<serde_json::Value> {
    row.detail_json
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
}

/// Вторая строка «Действия» (UI-SPEC §6): собирается на сервере из `action` и
/// `detail_json`; клиент показывает как есть. Текстов сообщений и имён файлов
/// здесь нет: автор берётся по id на момент чтения, время и автор сообщения - из
/// `detail_json`, записанного при действии.
fn second_line(row: &ModLogRow, names: &HashMap<i64, String>) -> Option<String> {
    let d = parse_detail(row);
    let get_i = |k: &str| d.as_ref().and_then(|d| d.get(k)).and_then(|v| v.as_i64());
    let name_of = |k: &str| get_i(k).and_then(|id| names.get(&id).cloned());
    match row.action.as_str() {
        "mode_off" => match d
            .as_ref()
            .and_then(|d| d.get("reason"))
            .and_then(|v| v.as_str())
        {
            Some("timeout") => Some("час без просмотров чужих бесед".to_string()),
            Some("logout") => Some("выход из учётной записи".to_string()),
            Some("no_admin_rights") => Some("нет прав администратора".to_string()),
            Some("restart") => Some("Trackly был закрыт или перезапущен".to_string()),
            Some("link_closed") => Some("Link был закрыт".to_string()),
            _ => None,
        },
        "revisions_open" | "file_download" | "deleted_show" | "message_delete"
        | "message_purge" => {
            let when = get_i("msg_created_at").and_then(fmt_msk)?;
            let author = name_of("msg_author_user_id");
            Some(match author {
                Some(a) => format!("сообщение от {when} · автор: {a}"),
                None => format!("сообщение от {when}"),
            })
        }
        "author_assign" | "room_unarchive" => {
            name_of("target_user_id").map(|n| format!("Автор: {n}"))
        }
        _ => None,
    }
}

/// Потолок страницы чужой истории и списка бесед.
const FOREIGN_PAGE_MAX: i64 = 200;

fn conv_row_dto(r: ModConversationRow, title: String) -> ModConversationRowDto {
    ModConversationRowDto {
        id: r.id,
        title,
        kind: r.kind.as_str().to_string(),
        foreign: r.foreign,
        archived: r.archived,
        participants: r.participants,
        rest_count: r.rest_count,
        member_count: r.member_count,
        last_message_at_utc: r.last_message_at_utc,
    }
}

fn request_row_dto(r: ModRequestListRow) -> ModRequestRowDto {
    ModRequestRowDto {
        conversation_id: r.conversation_id,
        request_id: r.request_id,
        request_type: r.request_type,
        request_deleted: r.request_deleted,
        participant_names: r.participant_names,
        participant_total: r.participant_total,
        last_message_at_utc: r.last_message_at_utc,
    }
}

/// Почему файл, на который ссылается ПОСЛЕДНИЙ документ сообщения, помечен удалённым:
/// `(removed_by_edit, file_deleted)`. Правка файла из документа убирает и ссылку, поэтому
/// в заявке остаётся одна причина - удаление из «Вложений» (D-19). В чате отдельного
/// удаления файла нет.
fn removal_marks(of_request: bool, row_deleted: bool) -> (bool, bool) {
    (row_deleted && !of_request, row_deleted && of_request)
}

/// Сообщения чужой ленты: собственный DTO, не `to_dto` мессенджера (тот зачищает удалённое).
/// Полей `is_own`/`mine` нет: администратор не автор. Только чтение.
fn mod_messages_on(
    conn: &rusqlite::Connection,
    store: &AttachmentStore,
    kind: ConversationKind,
    rows: Vec<ForeignMessageRow>,
) -> Result<Vec<ChatModMessageDto>, AppError> {
    let mut author_ids: Vec<i64> = rows
        .iter()
        .filter(|r| r.row.kind == "text")
        .filter_map(|r| r.row.author_user_id)
        .collect();
    author_ids.sort_unstable();
    author_ids.dedup();
    let names = SqliteImRepository.user_names_on(conn, &author_ids)?;
    let docs: Vec<(i64, &str)> = rows
        .iter()
        .filter(|r| r.row.kind == "text")
        .map(|r| (r.row.id, r.row.body_json.as_str()))
        .collect();
    let att_rows = im_ops::attachments_of_docs_on(conn, &docs)?;
    let att_ids: Vec<i64> = att_rows.iter().map(|a| a.id).collect();
    let state = im_ops::attachment_state_on(conn, &att_ids)?;
    let mut by_msg: HashMap<i64, Vec<ModAttachmentDto>> = HashMap::new();
    for a in att_rows {
        let (hash, removed) = state.get(&a.id).cloned().unwrap_or_default();
        let on_disk = store.blob_path(&hash).is_ok_and(|p| p.is_file());
        let (removed_by_edit, file_deleted) = removal_marks(is_request(kind), removed);
        by_msg
            .entry(a.message_id)
            .or_default()
            .push(ModAttachmentDto {
                id: a.id,
                name: a.name,
                mime: a.mime,
                size: a.size_bytes,
                unavailable: !on_disk,
                removed_by_edit,
                file_deleted,
            });
    }
    Ok(rows
        .into_iter()
        .map(|f| {
            let r = f.row;
            ChatModMessageDto {
                author_full_name: if r.kind == "text" {
                    r.author_user_id.and_then(|a| names.get(&a).cloned())
                } else {
                    None
                },
                attachments: by_msg.remove(&r.id).unwrap_or_default(),
                id: r.id,
                conversation_id: r.conversation_id,
                seq: r.seq,
                rev: r.rev,
                kind: r.kind,
                author_user_id: r.author_user_id,
                body_json: r.body_json,
                body_text: r.body_text,
                created_at_utc: r.created_at_utc,
                edited_at_utc: r.edited_at_utc,
                deleted: r.deleted,
                deleted_at_utc: f.deleted_at_utc,
                deleted_by_admin: f.deleted_by_admin,
                deleted_body: None,
            }
        })
        .collect())
}

fn not_found_conv(id: i64) -> AppError {
    AppError::NotFound {
        entity: "im_conversation",
        id,
    }
}

/// D-07: расследование видит только модерируемые виды бесед (`is_moderated`).
/// Остальные отвечают `missing` - тем же, что и отсутствующий объект пути.
fn require_moderated_on(
    conn: &rusqlite::Connection,
    conversation_id: i64,
    missing: AppError,
) -> Result<ConversationKind, AppError> {
    match moderated_conversation_on(conn, conversation_id)? {
        Some(conv) => Ok(conv.kind),
        None => Err(missing),
    }
}

/// Беседа заявки: членства нет, а файл сообщения можно удалить отдельно от него.
fn is_request(kind: ConversationKind) -> bool {
    match kind {
        ConversationKind::Request => true,
        ConversationKind::Dialog
        | ConversationKind::Room
        | ConversationKind::Everyone
        | ConversationKind::Announcement => false,
    }
}

fn not_found_message(id: i64) -> AppError {
    AppError::NotFound {
        entity: "im_message",
        id,
    }
}

fn join_err(what: &str, e: tokio::task::JoinError) -> AppError {
    AppError::Internal {
        source_chain: format!("{what} join: {e}"),
    }
}

pub struct ImModerationService {
    pub writer: Arc<WriterHandle>,
    pub readers: Arc<ReaderPool>,
    /// Хранилище вложений: стирание файлов (план 07) идёт через него.
    pub store: Arc<AttachmentStore>,
    pub clock: Arc<dyn Clock + Send + Sync>,
    pub registry: Arc<ModerationRegistry>,
    repo: SqliteImModerationRepository,
    /// Издатель сигналов; в фикстурах без каналов молчит. Действующее лицо модерации в
    /// сигнал не кладётся: участникам незачем знать, кто именно вмешался.
    publisher: ImPublisher,
}

impl ImModerationService {
    pub fn new(
        writer: Arc<WriterHandle>,
        readers: Arc<ReaderPool>,
        store: Arc<AttachmentStore>,
        clock: Arc<dyn Clock + Send + Sync>,
    ) -> Self {
        Self::build(writer, readers, store, clock, ModerationRegistry::new())
    }

    /// Подмена часов и срока для интеграционных тестов и стенда D-20.
    #[doc(hidden)]
    pub fn new_with_clock(
        writer: Arc<WriterHandle>,
        readers: Arc<ReaderPool>,
        store: Arc<AttachmentStore>,
        clock: Arc<dyn Clock + Send + Sync>,
        idle_secs: i64,
    ) -> Self {
        Self::build(
            writer,
            readers,
            store,
            clock,
            ModerationRegistry::with_idle_secs(idle_secs),
        )
    }

    /// То же, что `new_with_clock`: сокращённый срок бездействия.
    #[doc(hidden)]
    pub fn new_with_idle_secs(
        writer: Arc<WriterHandle>,
        readers: Arc<ReaderPool>,
        store: Arc<AttachmentStore>,
        clock: Arc<dyn Clock + Send + Sync>,
        secs: i64,
    ) -> Self {
        Self::new_with_clock(writer, readers, store, clock, secs)
    }

    fn build(
        writer: Arc<WriterHandle>,
        readers: Arc<ReaderPool>,
        store: Arc<AttachmentStore>,
        clock: Arc<dyn Clock + Send + Sync>,
        registry: ModerationRegistry,
    ) -> Self {
        Self {
            writer,
            readers,
            store,
            clock,
            registry: Arc::new(registry),
            repo: SqliteImModerationRepository,
            publisher: ImPublisher::default(),
        }
    }

    /// Издатель сигналов; без него сервис молчит.
    #[must_use]
    pub fn with_publisher(mut self, publisher: ImPublisher) -> Self {
        self.publisher = publisher;
        self
    }

    /// Проверка режима по часам сервиса (для обработчиков без собственной транзакции).
    pub fn require_mode(
        &self,
        actor: &Identity,
        key: &ModKey,
        touch: Touch,
    ) -> Result<ModState, AppError> {
        self.registry
            .require_mode(actor, key, touch, self.clock.unix_seconds())
    }

    /// Включение режима (D-01, D-06). Повтор при активном режиме идемпотентен.
    pub async fn mode_enable(&self, caller: &Identity, key: ModKey) -> Result<ModState, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let repo = self.repo.clone();
        let registry = self.registry.clone();
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                if let Some(old) = registry.get(&key) {
                    if old.actor_user_id == user_id && !registry.is_expired(&old, now) {
                        return Ok(old);
                    }
                    let (reason, at) = if old.actor_user_id == user_id {
                        registry.close_plan(&old, ModeOffReason::Logout, now)
                    } else {
                        (ModeOffReason::Logout, now)
                    };
                    write_mode_off(
                        &repo,
                        &tx,
                        Some(old.actor_user_id),
                        old.via.as_str(),
                        &old.mode_id,
                        reason,
                        at,
                    )?;
                }
                let st = ModState {
                    actor_user_id: user_id,
                    via: key.via(),
                    mode_id: uuid::Uuid::new_v4().to_string(),
                    since: now,
                    last_seen: now,
                };
                repo.insert_on(
                    &tx,
                    &NewModLogEntry {
                        at_utc: now,
                        actor_user_id: Some(user_id),
                        via: st.via.as_str().to_string(),
                        action: "mode_on".to_string(),
                        conversation_id: None,
                        mode_id: Some(st.mode_id.clone()),
                        detail_json: None,
                    },
                )?;
                tx.commit().map_err(map_rusqlite)?;
                registry.insert(key, st.clone());
                Ok(st)
            })
            .await
    }

    /// Выключение режима вызывающим. `false`, если режима не было (ничего не пишется).
    pub async fn mode_disable(
        &self,
        caller: &Identity,
        key: ModKey,
        reason: ModeOffReason,
    ) -> Result<bool, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let repo = self.repo.clone();
        let registry = self.registry.clone();
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let Some(st) = registry.get(&key) else {
                    return Ok(false);
                };
                if st.actor_user_id != user_id {
                    return Err(AppError::Forbidden);
                }
                let (reason, at) = registry.close_plan(&st, reason, now);
                write_mode_off(
                    &repo,
                    &tx,
                    Some(st.actor_user_id),
                    st.via.as_str(),
                    &st.mode_id,
                    reason,
                    at,
                )?;
                tx.commit().map_err(map_rusqlite)?;
                registry.remove(&key);
                Ok(true)
            })
            .await
    }

    /// Состояние режима для ключа вызывающего (D-01): только чтение, срок НЕ продлевается.
    /// `expiresAtUtc` - серверный срок `last_seen + idle`, по нему клиент гасит баннер сам.
    pub async fn mode_get(&self, caller: &Identity, key: ModKey) -> Result<ModeStateDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let readers = self.readers.clone();
        let registry = self.registry.clone();
        let now = self.clock.unix_seconds();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let live = registry
                .get(&key)
                .filter(|st| st.actor_user_id == user_id && !registry.is_expired(st, now));
            Ok(match live {
                Some(st) => ModeStateDto {
                    active: true,
                    since_utc: Some(st.since),
                    expires_at_utc: Some(st.last_seen + registry.idle_secs()),
                    via: Some(st.via.as_str().to_string()),
                },
                None => ModeStateDto {
                    active: false,
                    since_utc: None,
                    expires_at_utc: None,
                    via: None,
                },
            })
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("mode_get join: {e}"),
        })?
    }

    /// Включение или выключение режима кнопкой (причины нет, D-03). Делегирует в
    /// `mode_enable` / `mode_disable`, где стоят проверки и запись журнала.
    pub async fn mode_set(
        &self,
        caller: &Identity,
        key: ModKey,
        enabled: bool,
    ) -> Result<ModeStateDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        if enabled {
            self.mode_enable(caller, key.clone()).await?;
        } else {
            self.mode_disable(caller, key.clone(), ModeOffReason::Button)
                .await?;
        }
        self.mode_get(caller, key).await
    }

    /// Страница журнала (D-07, D-08): новые сверху, без режима, без текстов сообщений.
    pub async fn log_list(
        &self,
        caller: &Identity,
        req: ModLogListRequestDto,
    ) -> Result<ModLogListResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let actions: Vec<String> = match req.action_group.as_deref() {
            None | Some("") | Some("all") => Vec::new(),
            Some(g) => actions_of_group(g)
                .ok_or_else(|| AppError::Validation {
                    field: "actionGroup".to_string(),
                    message: "неизвестная группа действий".to_string(),
                })?
                .iter()
                .map(|a| a.to_string())
                .collect(),
        };
        let limit = req.limit.unwrap_or(LOG_PAGE_DEFAULT).clamp(
            1,
            trackly_infra::repos::im_moderation_sqlite::MOD_LOG_MAX_LIMIT,
        );
        let query = req
            .conversation_query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(str::to_string);
        let (actor, before_id) = (req.actor_user_id, req.before_id);
        let repo = self.repo.clone();
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let conversation_ids = match &query {
                Some(q) => Some(repo.conversation_ids_matching_on(&tx, q)?),
                None => None,
            };
            let cursor = match before_id {
                Some(id) => match repo.at_of_on(&tx, id)? {
                    Some(at) => Some((at, id)),
                    None => {
                        return Ok(ModLogListResponseDto {
                            rows: Vec::new(),
                            next_before_id: None,
                        })
                    }
                },
                None => None,
            };
            let filter = ModLogFilter {
                actions,
                actor_user_id: actor,
                conversation_id: None,
                conversation_ids,
            };
            let rows = repo.list_on(&tx, &filter, cursor, limit)?;
            let mut user_ids: Vec<i64> = rows.iter().filter_map(|r| r.actor_user_id).collect();
            for r in &rows {
                user_ids.extend(detail_user_ids(r));
            }
            user_ids.sort_unstable();
            user_ids.dedup();
            let names = repo.user_names_on(&tx, &user_ids)?;
            let mut conv_ids: Vec<i64> = rows.iter().filter_map(|r| r.conversation_id).collect();
            conv_ids.sort_unstable();
            conv_ids.dedup();
            let titles = repo.conversation_titles_on(&tx, &conv_ids)?;
            let requests = repo.request_refs_on(&tx, &conv_ids)?;
            let next_before_id = if rows.len() as i64 == limit {
                rows.last().map(|r| r.id)
            } else {
                None
            };
            let out = rows
                .iter()
                .map(|r| {
                    let actor_name = r
                        .actor_user_id
                        .and_then(|id| names.get(&id).cloned())
                        .unwrap_or_default();
                    let actor_label = actor_label(&r.via, &actor_name);
                    let request = r.conversation_id.and_then(|c| requests.get(&c).copied());
                    ModLogRowDto {
                        id: r.id,
                        at_utc: r.at_utc,
                        actor_user_id: r.actor_user_id.unwrap_or(0),
                        actor_name,
                        via: r.via.clone(),
                        actor_label,
                        action: r.action.clone(),
                        second_line: second_line(r, &names),
                        conversation_id: r.conversation_id,
                        conversation_title: r.conversation_id.and_then(|c| titles.get(&c).cloned()),
                        request_id: request.map(|(id, _)| id),
                        request_deleted: request.is_some_and(|(_, deleted)| deleted),
                    }
                })
                .collect();
            Ok(ModLogListResponseDto {
                rows: out,
                next_before_id,
            })
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("log_list join: {e}"),
        })?
    }

    /// ADM-03, D-10, D-14: стирание одного уже удалённого сообщения навсегда. От режима
    /// расследования не зависит (D-09). Журнал `message_purge` пишется в той же транзакции;
    /// файлы удаляются ПОСЛЕ коммита и только при нуле ссылок на `content_hash` (D-13).
    pub async fn message_purge(
        &self,
        caller: &Identity,
        key: ModKey,
        req: &MessageRefDto,
    ) -> Result<ModActionResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let (conv, mid) = (req.conversation_id, req.message_id);
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();
        let via = key.via();
        let outcome = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                require_moderated_on(&tx, conv, not_found_message(mid))?;
                // Метаданные ДО стирания: автор обнуляется надгробием.
                let meta = SqliteImRepository
                    .get_message_on(&tx, mid)?
                    .filter(|r| r.conversation_id == conv)
                    .map(|r| (r.created_at_utc, r.author_user_id));
                let outcome = im_ops::purge_message_on(&tx, conv, mid, now)?;
                let (created, author) = meta.unwrap_or((0, None));
                repo.insert_on(
                    &tx,
                    &NewModLogEntry {
                        at_utc: now,
                        actor_user_id: Some(user_id),
                        via: via.as_str().to_string(),
                        action: "message_purge".to_string(),
                        conversation_id: Some(conv),
                        mode_id: None,
                        detail_json: Some(json!({
                            "msg_created_at": created,
                            "msg_author_user_id": author,
                        })),
                    },
                )?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(outcome)
            })
            .await?;
        self.publisher.changed(&outcome.effect, None);
        if outcome.had_files {
            self.publisher
                .attachments_changed(outcome.effect.request.as_ref());
        }
        for source in &outcome.sources {
            self.publisher.attachments_changed(Some(source));
        }
        // Файлы - после коммита; ошибка файла оставляет сироту для чистки, не строку.
        for h in &outcome.hashes_to_remove {
            if let Err(e) = self.store.remove_blob(h) {
                tracing::warn!("chatmod purge: blob removal failed: {e}");
            }
        }
        Ok(ModActionResponseDto { changed: true })
    }

    /// ADM-03, D-12: удаление чужого неудалённого сообщения администратором. Требует
    /// включённый режим (иначе `InvestigationOff`); срок режима не продлевается.
    /// Обычное мягкое удаление, журнал `message_delete` в той же транзакции.
    pub async fn message_delete(
        &self,
        caller: &Identity,
        key: ModKey,
        req: &MessageRefDto,
    ) -> Result<ModActionResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let who = caller.clone();
        let (conv, mid) = (req.conversation_id, req.message_id);
        let repo = self.repo.clone();
        let registry = self.registry.clone();
        let now = self.clock.unix_seconds();
        let effect = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let st = registry.require_mode(&who, &key, Touch::No, now)?;
                require_moderated_on(&tx, conv, not_found_message(mid))?;
                let outcome = im_ops::delete_message_as_admin_on(&tx, conv, mid, user_id, now)?;
                repo.insert_on(
                    &tx,
                    &NewModLogEntry {
                        at_utc: now,
                        actor_user_id: Some(user_id),
                        via: st.via.as_str().to_string(),
                        action: "message_delete".to_string(),
                        conversation_id: Some(conv),
                        mode_id: Some(st.mode_id.clone()),
                        detail_json: Some(json!({
                            "msg_created_at": outcome.row.created_at_utc,
                            "msg_author_user_id": outcome.row.author_user_id,
                        })),
                    },
                )?;
                // Получатели по виду: у «для всех» строки `im_members` членства не означают.
                let effect = im_ops::effect_at_on(&tx, conv, outcome.row.rev)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(effect)
            })
            .await?;
        self.publisher.changed(&effect, None);
        Ok(ModActionResponseDto { changed: true })
    }

    /// ADM-03, D-09: список удалённых сообщений. Отдаётся ВСЕГДА, режим не нужен: в строке
    /// только метаданные (беседа, автор, дата удаления, признак «удалил администратор»,
    /// число вложений), тела нет. Серверная пагинация по 50 (потолок 200) с курсором.
    pub async fn deleted_list(
        &self,
        caller: &Identity,
        req: DeletedListRequestDto,
    ) -> Result<DeletedListResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let limit = req.limit.unwrap_or(LOG_PAGE_DEFAULT).clamp(
            1,
            trackly_infra::repos::im_moderation_sqlite::MOD_LOG_MAX_LIMIT,
        );
        let query = req
            .query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(str::to_string);
        let before_id = req.before_id;
        let repo = self.repo.clone();
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let page = im_ops::deleted_list_on(&tx, query.as_deref(), before_id, limit)?;
            let mut conv_ids: Vec<i64> = page.rows.iter().map(|r| r.conversation_id).collect();
            conv_ids.sort_unstable();
            conv_ids.dedup();
            let titles = repo.conversation_titles_on(&tx, &conv_ids)?;
            let rows = page
                .rows
                .into_iter()
                .map(|r| DeletedRowDto {
                    conversation_title: titles.get(&r.conversation_id).cloned().unwrap_or_default(),
                    conversation_id: r.conversation_id,
                    message_id: r.message_id,
                    author_name: r.author_name,
                    deleted_at_utc: r.deleted_at_utc,
                    deleted_by_admin: r.deleted_by_admin,
                    attachment_count: r.attachment_count,
                    request_id: r.request_id,
                    request_deleted: r.request_deleted,
                })
                .collect();
            Ok(DeletedListResponseDto {
                rows,
                next_before_id: page.next_before_id,
            })
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("deleted_list join: {e}"),
        })?
    }

    /// ADM-03, D-04, D-09: «Показать» тело удалённого сообщения. ТОЛЬКО в режиме:
    /// `require_mode` - первая проверка после активности вызывающего, в той же транзакции,
    /// где пишется журнал `deleted_show` (время и автор сообщения, без текста, D-08).
    /// Без режима - 409 `INVESTIGATION_OFF`, текст не читается вовсе.
    pub async fn deleted_show(
        &self,
        caller: &Identity,
        key: ModKey,
        req: &MessageRefDto,
    ) -> Result<DeletedShowResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let who = caller.clone();
        let (conv, mid) = (req.conversation_id, req.message_id);
        let repo = self.repo.clone();
        let registry = self.registry.clone();
        let now = self.clock.unix_seconds();
        let (kind, body) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let st = registry.require_mode(&who, &key, Touch::Yes, now)?;
                let kind = require_moderated_on(&tx, conv, not_found_message(mid))?;
                let body = im_ops::deleted_body_on(&tx, conv, mid)?;
                repo.insert_on(
                    &tx,
                    &NewModLogEntry {
                        at_utc: now,
                        actor_user_id: Some(user_id),
                        via: st.via.as_str().to_string(),
                        action: "deleted_show".to_string(),
                        conversation_id: Some(conv),
                        mode_id: Some(st.mode_id.clone()),
                        detail_json: Some(json!({
                            "msg_created_at": body.created_at_utc,
                            "msg_author_user_id": body.author_user_id,
                        })),
                    },
                )?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((kind, body))
            })
            .await?;
        let attachments = body
            .attachments
            .into_iter()
            .map(|a| {
                let on_disk = a
                    .content_hash
                    .as_deref()
                    .and_then(|h| self.store.blob_path(h).ok())
                    .is_some_and(|p| p.is_file());
                let (removed_by_edit, file_deleted) =
                    removal_marks(is_request(kind), a.removed_by_edit);
                ModAttachmentDto {
                    id: a.id,
                    name: a.name,
                    mime: a.mime,
                    size: a.size_bytes,
                    unavailable: !on_disk,
                    removed_by_edit,
                    file_deleted,
                }
            })
            .collect();
        Ok(DeletedShowResponseDto {
            body_json: body.body_json,
            body_text: body.body_text,
            attachments,
        })
    }

    /// ADM-04, D-01: список всех бесед. Только в режиме (серверная проверка), срок режима
    /// НЕ продлевается (`Touch::No`), журнал не пишется. Тексты сообщений не отдаются:
    /// у последнего сообщения только время.
    pub async fn conversations_list(
        &self,
        caller: &Identity,
        key: ModKey,
        req: ModConversationsListRequestDto,
    ) -> Result<ModConversationsListResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let who = caller.clone();
        let limit = req
            .limit
            .unwrap_or(LOG_PAGE_DEFAULT)
            .clamp(1, FOREIGN_PAGE_MAX);
        let offset = req.offset.unwrap_or(0).max(0);
        let query = req
            .query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(str::to_string);
        let repo = self.repo.clone();
        let registry = self.registry.clone();
        let readers = self.readers.clone();
        let now = self.clock.unix_seconds();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            registry.require_mode(&who, &key, Touch::No, now)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let (rows, total) = SqliteImRepository.conversations_all_on(
                &tx,
                user_id,
                query.as_deref(),
                offset,
                limit,
            )?;
            let ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
            let titles = repo.conversation_titles_on(&tx, &ids)?;
            let rows = rows
                .into_iter()
                .map(|r| {
                    let title = titles.get(&r.id).cloned().unwrap_or_default();
                    conv_row_dto(r, title)
                })
                .collect();
            Ok(ModConversationsListResponseDto { rows, total })
        })
        .await
        .map_err(|e| join_err("conversations_list", e))?
    }

    /// D-22 ф.56: список переписок по заявкам, включая удалённые заявки. Правила те же, что
    /// у списка бесед: только в режиме, срок не продлевается, журнала и текстов нет.
    pub async fn requests_list(
        &self,
        caller: &Identity,
        key: ModKey,
        req: ModRequestsListRequestDto,
    ) -> Result<ModRequestsListResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let who = caller.clone();
        let limit = req
            .limit
            .unwrap_or(LOG_PAGE_DEFAULT)
            .clamp(1, FOREIGN_PAGE_MAX);
        let offset = req.offset.unwrap_or(0).max(0);
        let query = req
            .query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(str::to_string);
        let registry = self.registry.clone();
        let readers = self.readers.clone();
        let now = self.clock.unix_seconds();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            registry.require_mode(&who, &key, Touch::No, now)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let migrated = request_chat::migrated_flag_on(&tx)?;
            let (rows, total) = if migrated {
                SqliteImRepository.mod_requests_list_on(&tx, query.as_deref(), offset, limit)?
            } else {
                (Vec::new(), 0)
            };
            Ok(ModRequestsListResponseDto {
                migrated,
                rows: rows.into_iter().map(request_row_dto).collect(),
                total,
            })
        })
        .await
        .map_err(|e| join_err("requests_list", e))?
    }

    /// ADM-06, D-06: список комнат для управления. Режим расследования не нужен: в строке
    /// ни одного текста сообщения. Порядок: активные, затем архив; внутри по названию.
    /// Пагинация по 50 (потолок 200).
    pub async fn rooms_list(
        &self,
        caller: &Identity,
        req: ModRoomsListRequestDto,
    ) -> Result<ModRoomsListResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let limit = req
            .limit
            .unwrap_or(LOG_PAGE_DEFAULT)
            .clamp(1, FOREIGN_PAGE_MAX);
        let offset = req.offset.unwrap_or(0).max(0);
        let query = req
            .query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(str::to_string);
        let archived = match req.state.as_deref() {
            Some("active") => Some(false),
            Some("archived") => Some(true),
            _ => None,
        };
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let (rows, total) =
                SqliteImRepository.rooms_all_on(&tx, query.as_deref(), archived, offset, limit)?;
            let rows = rows
                .into_iter()
                .map(|r| ModRoomRowDto {
                    conversation_id: r.id,
                    title: r.title,
                    kind: r.kind.as_str().to_string(),
                    no_author: r.author_name.is_none(),
                    author_name: r.author_name,
                    active_members: r.active_members,
                    archived: r.archived,
                })
                .collect();
            Ok(ModRoomsListResponseDto { rows, total })
        })
        .await
        .map_err(|e| join_err("rooms_list", e))?
    }

    /// ADM-06, D-15: поиск людей для назначения Автора. Правила отбора общие с обычным
    /// поиском людей чата (`active_users_on`); текущий Автор комнаты в выдачу не входит.
    pub async fn people_search(
        &self,
        caller: &Identity,
        req: ModPeopleSearchRequestDto,
    ) -> Result<ModPeopleSearchResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let conv = req.conversation_id;
        let query = req.query;
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let repo = SqliteImRepository;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            // Немодерируемый вид отвечает как отсутствующая беседа: без Автора и участников.
            let (author, members) = match moderated_conversation_on(&tx, conv)? {
                Some(_) => (
                    repo.active_author_id_on(&tx, conv)?,
                    recipients_on(&tx, conv)?,
                ),
                None => (None, Vec::new()),
            };
            // Администратор не участник поиска «себя»: исключения по id нет, id 0 не существует.
            let all = repo.active_users_on(&tx, 0)?;
            let people = all
                .into_iter()
                .filter(|(id, name)| Some(*id) != author && name_matches(name, &query))
                .take(PEOPLE_SEARCH_LIMIT_MAX as usize)
                .map(|(id, name)| ModPersonDto {
                    user_id: id,
                    name,
                    is_member: members.contains(&id),
                })
                .collect();
            Ok(ModPeopleSearchResponseDto { people })
        })
        .await
        .map_err(|e| join_err("people_search", e))?
    }

    /// ADM-06, D-15: назначение Автора любому активному пользователю. Режим не нужен
    /// (D-17); журнал `author_assign` - в той же транзакции.
    pub async fn author_assign(
        &self,
        caller: &Identity,
        key: ModKey,
        req: &ModAuthorAssignRequestDto,
    ) -> Result<ModActionResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let (conv, target) = (req.conversation_id, req.author_user_id);
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();
        let via = key.via();
        let effect = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let effect = im_ops::assign_author_on(&tx, user_id, conv, target, now)?;
                repo.insert_on(
                    &tx,
                    &NewModLogEntry {
                        at_utc: now,
                        actor_user_id: Some(user_id),
                        via: via.as_str().to_string(),
                        action: "author_assign".to_string(),
                        conversation_id: Some(conv),
                        mode_id: None,
                        detail_json: Some(json!({ "target_user_id": target })),
                    },
                )?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(effect)
            })
            .await?;
        self.publisher.changed(&effect, None);
        Ok(ModActionResponseDto { changed: true })
    }

    /// ADM-06: перенос комнаты в архив; журнал `room_archive` в той же транзакции.
    pub async fn room_archive(
        &self,
        caller: &Identity,
        key: ModKey,
        req: &ModRoomArchiveRequestDto,
    ) -> Result<ModActionResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let conv = req.conversation_id;
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();
        let via = key.via();
        let effect = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let effect = im_ops::archive_room_on(&tx, user_id, conv, now)?;
                repo.insert_on(
                    &tx,
                    &NewModLogEntry {
                        at_utc: now,
                        actor_user_id: Some(user_id),
                        via: via.as_str().to_string(),
                        action: "room_archive".to_string(),
                        conversation_id: Some(conv),
                        mode_id: None,
                        detail_json: None,
                    },
                )?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(effect)
            })
            .await?;
        self.publisher.changed(&effect, None);
        Ok(ModActionResponseDto { changed: true })
    }

    /// 55.1, D-04: «Открыть для всех» из модерации; участие администратора не нужно,
    /// журнал `room_open_to_all` - в той же транзакции.
    pub async fn room_open_to_all(
        &self,
        caller: &Identity,
        key: ModKey,
        req: &ModRoomOpenToAllRequestDto,
    ) -> Result<ModActionResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let conv = req.conversation_id;
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();
        let via = key.via();
        let (effect, dropped) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                // WR-03: негодные участники после смены вида в получателях не значатся.
                let dropped = im_ops::ineligible_member_ids_on(&tx, conv)?;
                let effect = im_ops::open_room_to_all_as_admin_on(&tx, user_id, conv, now)?;
                repo.insert_on(
                    &tx,
                    &NewModLogEntry {
                        at_utc: now,
                        actor_user_id: Some(user_id),
                        via: via.as_str().to_string(),
                        action: "room_open_to_all".to_string(),
                        conversation_id: Some(conv),
                        mode_id: None,
                        detail_json: None,
                    },
                )?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((effect, dropped))
            })
            .await?;
        self.publisher.changed(&effect, None);
        // Комната у них в кэше: сигнал списка, как у вышедшего из комнаты.
        self.publisher
            .state(StateScope::List, Some(conv), None, &dropped, None);
        Ok(ModActionResponseDto { changed: true })
    }

    /// ADM-06, D-16: возврат из архива. У комнаты без действующего Автора нужен
    /// `authorUserId` (иначе `AUTHOR_REQUIRED`, ничего не меняется); журнал
    /// `room_unarchive` - в той же транзакции.
    pub async fn room_unarchive(
        &self,
        caller: &Identity,
        key: ModKey,
        req: &ModRoomUnarchiveRequestDto,
    ) -> Result<ModActionResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let (conv, author) = (req.conversation_id, req.author_user_id);
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();
        let via = key.via();
        let effect = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let effect = im_ops::unarchive_room_on(&tx, user_id, conv, author, now)?;
                repo.insert_on(
                    &tx,
                    &NewModLogEntry {
                        at_utc: now,
                        actor_user_id: Some(user_id),
                        via: via.as_str().to_string(),
                        action: "room_unarchive".to_string(),
                        conversation_id: Some(conv),
                        mode_id: None,
                        detail_json: author.map(|a| json!({ "target_user_id": a })),
                    },
                )?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(effect)
            })
            .await?;
        self.publisher.changed(&effect, None);
        Ok(ModActionResponseDto { changed: true })
    }

    /// ADM-04, D-05: «Открыть беседу» - одно нажатие, одна запись `conv_open` в той же
    /// транзакции, где проверен режим. Отдаёт сводку, полный состав и первую страницу
    /// чужой истории, у заявки - ещё её состояние и события (D-24 ф.56), в том числе удалённой
    /// (D-23). Прочтения не двигаются.
    pub async fn conversation_open(
        &self,
        caller: &Identity,
        key: ModKey,
        req: &ModConversationOpenRequestDto,
    ) -> Result<ModConversationOpenResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let who = caller.clone();
        let conv = req.conversation_id;
        let repo = self.repo.clone();
        let registry = self.registry.clone();
        let store = self.store.clone();
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let st = registry.require_mode(&who, &key, Touch::Yes, now)?;
                let kind = require_moderated_on(&tx, conv, not_found_conv(conv))?;
                let summary = SqliteImRepository
                    .conversation_mod_row_on(&tx, user_id, conv)?
                    .ok_or_else(|| not_found_conv(conv))?;
                let title = repo
                    .conversation_titles_on(&tx, &[conv])?
                    .remove(&conv)
                    .unwrap_or_default();
                repo.insert_on(
                    &tx,
                    &NewModLogEntry {
                        at_utc: now,
                        actor_user_id: Some(user_id),
                        via: st.via.as_str().to_string(),
                        action: "conv_open".to_string(),
                        conversation_id: Some(conv),
                        mode_id: Some(st.mode_id.clone()),
                        detail_json: None,
                    },
                )?;
                let participants = SqliteImRepository
                    .mod_participants_on(&tx, conv)?
                    .into_iter()
                    .map(|p| ModParticipantDto {
                        user_id: p.user_id,
                        name: p.name,
                        role: p.role,
                        active: p.active,
                    })
                    .collect();
                let (rows, has_more, _) = SqliteImRepository.foreign_history_page_on(
                    &tx,
                    conv,
                    HistoryPointer::Last,
                    LOG_PAGE_DEFAULT,
                )?;
                let messages = mod_messages_on(&tx, &store, kind, rows)?;
                let (request, events) = match request_chat::mod_request_on(&tx, conv)? {
                    Some(r) => {
                        let events = events_dto_on(&tx, r.id)?;
                        let request = ModRequestDto {
                            id: r.id,
                            request_type: r.request_type,
                            status: r.status,
                            resolution_notes: r.resolution_notes,
                            deleted: r.deleted,
                            author_name: r.author_name,
                            place_path: r.place_path,
                            service_place_path: r.service_place_path,
                            merged_into_request_id: merged_into(&events),
                        };
                        (Some(request), events)
                    }
                    None => (None, Vec::new()),
                };
                tx.commit().map_err(map_rusqlite)?;
                Ok(ModConversationOpenResponseDto {
                    conversation: conv_row_dto(summary, title),
                    participants,
                    messages,
                    has_more,
                    request,
                    events,
                })
            })
            .await
    }

    /// ADM-04, D-05: страница чужой истории (прокрутка, догрузка, «Обновить»). Журнала нет;
    /// срок режима продлевается (`Touch::Yes`, D-01); прочтения не двигаются.
    pub async fn history(
        &self,
        caller: &Identity,
        key: ModKey,
        req: &ModHistoryRequestDto,
    ) -> Result<ModHistoryResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let who = caller.clone();
        let conv = req.conversation_id;
        let limit = req
            .limit
            .unwrap_or(LOG_PAGE_DEFAULT)
            .clamp(1, FOREIGN_PAGE_MAX);
        let pointer = req
            .before_seq
            .map_or(HistoryPointer::Last, HistoryPointer::Before);
        let registry = self.registry.clone();
        let readers = self.readers.clone();
        let store = self.store.clone();
        let now = self.clock.unix_seconds();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            registry.require_mode(&who, &key, Touch::Yes, now)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let kind = require_moderated_on(&tx, conv, not_found_conv(conv))?;
            let (rows, has_more, _) =
                SqliteImRepository.foreign_history_page_on(&tx, conv, pointer, limit)?;
            Ok(ModHistoryResponseDto {
                messages: mod_messages_on(&tx, &store, kind, rows)?,
                has_more,
            })
        })
        .await
        .map_err(|e| join_err("history", e))?
    }

    /// ADM-04: «Информация о сообщении» чужой беседы. Список «прочитали» строится по
    /// участникам беседы (`im_members`), администратора-неучастника в нём нет
    /// структурно: просмотр ничего не пишет в прочтения. Журнала нет (D-05), срок режима
    /// продлевается.
    pub async fn message_info(
        &self,
        caller: &Identity,
        key: ModKey,
        req: &MessageRefDto,
    ) -> Result<ModMessageInfoResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let who = caller.clone();
        let (conv, mid) = (req.conversation_id, req.message_id);
        let registry = self.registry.clone();
        let readers = self.readers.clone();
        let now = self.clock.unix_seconds();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            registry.require_mode(&who, &key, Touch::Yes, now)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let kind = require_moderated_on(&tx, conv, not_found_message(mid))?;
            let not_found = || not_found_message(mid);
            let row = SqliteImRepository
                .get_message_on(&tx, mid)?
                .ok_or_else(not_found)?;
            if row.conversation_id != conv || row.kind != "text" || row.purged {
                return Err(not_found());
            }
            let author_name = match row.author_user_id {
                Some(a) => SqliteImRepository
                    .user_names_on(&tx, &[a])?
                    .remove(&a)
                    .unwrap_or_default(),
                None => String::new(),
            };
            let mut reads: Vec<ModReadRowDto> = if is_request(kind) {
                // У заявки время бывает поимённым и неизвестным (D-27): выборка своя.
                request_chat::message_readers_on(&tx, conv, mid, row.seq, row.author_user_id)?
                    .into_iter()
                    .map(|r| ModReadRowDto {
                        user_id: r.user_id,
                        name: if r.is_system {
                            DESKTOP_ACTOR_LABEL.to_string()
                        } else {
                            r.full_name
                        },
                        read_at_utc: r.read_at_utc,
                    })
                    .collect()
            } else {
                let readers_all = SqliteImRepository.message_readers_on(
                    &tx,
                    conv,
                    row.seq,
                    row.author_user_id,
                )?;
                let ids: Vec<i64> = readers_all.iter().map(|(i, _)| *i).collect();
                let times = SqliteImRepository.read_times_on(&tx, conv, row.seq, &ids)?;
                readers_all
                    .into_iter()
                    .map(|(user_id, name)| ModReadRowDto {
                        read_at_utc: times.get(&user_id).copied().flatten(),
                        user_id,
                        name,
                    })
                    .collect()
            };
            reads.sort_by_key(|r| (r.read_at_utc.is_none(), r.read_at_utc));
            Ok(ModMessageInfoResponseDto {
                message_id: mid,
                author_name,
                created_at_utc: row.created_at_utc,
                edited_at_utc: row.edited_at_utc,
                reads,
            })
        })
        .await
        .map_err(|e| join_err("message_info", e))?
    }

    /// ADM-05, D-06: история правок сообщения чужой беседы. Только в режиме; открытие
    /// пишет одну запись `revisions_open` (беседа, время и автор сообщения, без текста,
    /// D-08) в той же транзакции. Версии дедуплицированы по времени правки, вложения
    /// каждой версии берутся из её снимка, убранные правкой помечены.
    pub async fn revisions(
        &self,
        caller: &Identity,
        key: ModKey,
        req: &MessageRefDto,
    ) -> Result<ModRevisionsResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let who = caller.clone();
        let (conv, mid) = (req.conversation_id, req.message_id);
        let repo = self.repo.clone();
        let registry = self.registry.clone();
        let store = self.store.clone();
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let st = registry.require_mode(&who, &key, Touch::Yes, now)?;
                let kind = require_moderated_on(&tx, conv, not_found_message(mid))?;
                let data = SqliteImRepository.revisions_for_on(&tx, conv, mid)?;
                let ids: Vec<i64> = data
                    .versions
                    .iter()
                    .flat_map(|v| v.attachments.iter().map(|a| a.row.id))
                    .collect();
                let state = im_ops::attachment_state_on(&tx, &ids)?;
                // Файлы последней версии, помеченные удалёнными: правка их не убирала, так что
                // отметка о файле одна во всех версиях.
                let file_deleted: Vec<i64> = data
                    .versions
                    .first()
                    .into_iter()
                    .flat_map(|v| v.attachments.iter().map(|a| a.row.id))
                    .filter(|id| {
                        let deleted = state.get(id).is_some_and(|s| s.1);
                        removal_marks(is_request(kind), deleted).1
                    })
                    .collect();
                repo.insert_on(
                    &tx,
                    &NewModLogEntry {
                        at_utc: now,
                        actor_user_id: Some(user_id),
                        via: st.via.as_str().to_string(),
                        action: "revisions_open".to_string(),
                        conversation_id: Some(conv),
                        mode_id: Some(st.mode_id.clone()),
                        detail_json: Some(json!({
                            "msg_created_at": data.created_at_utc,
                            "msg_author_user_id": data.author_user_id,
                        })),
                    },
                )?;
                tx.commit().map_err(map_rusqlite)?;
                let revisions = data
                    .versions
                    .into_iter()
                    .map(|v| {
                        let mut attachments: Vec<ModAttachmentDto> = v
                            .attachments
                            .into_iter()
                            .map(|a| {
                                let hash = state.get(&a.row.id).map(|s| s.0.clone());
                                let on_disk = hash
                                    .as_deref()
                                    .and_then(|h| store.blob_path(h).ok())
                                    .is_some_and(|p| p.is_file());
                                let file_deleted = file_deleted.contains(&a.row.id);
                                ModAttachmentDto {
                                    id: a.row.id,
                                    name: a.row.name,
                                    mime: a.row.mime,
                                    size: a.row.size_bytes,
                                    unavailable: !on_disk,
                                    removed_by_edit: a.removed_by_edit && !file_deleted,
                                    file_deleted,
                                }
                            })
                            .collect();
                        attachments.extend(v.missing_attachment_ids.into_iter().map(|id| {
                            ModAttachmentDto {
                                id,
                                name: String::new(),
                                mime: String::new(),
                                size: 0,
                                unavailable: true,
                                removed_by_edit: false,
                                file_deleted: false,
                            }
                        }));
                        ModRevisionDto {
                            at_utc: v.at_utc,
                            original: v.original,
                            body_json: v.body_json,
                            body_text: v.body_text,
                            attachments,
                        }
                    })
                    .collect();
                Ok(ModRevisionsResponseDto { revisions })
            })
            .await
    }

    /// Продлевает срок режима после реально выданного чужого файла (D-01). Проверка
    /// режима для выдачи идёт с `Touch::No`: продление только за успешный просмотр.
    pub fn touch_mode(&self, key: &ModKey) -> Result<(), AppError> {
        self.registry.touch(key, self.clock.unix_seconds())
    }

    /// ADM-04, D-06, Q4: явная запись о скачивании файла чужой беседы. Клиент вызывает
    /// её перед сохранением; технически просмотр и скачивание неотличимы, поэтому журнал
    /// есть подотчётность добросовестного администратора, а не защита от злонамеренного
    /// (ограничение записано в ADR 0003). В `detail_json` - беседа, время и автор
    /// сообщения и id вложения; имени файла нет (D-08). Продлевает срок режима.
    pub async fn file_download_log(
        &self,
        caller: &Identity,
        key: ModKey,
        req: &FileDownloadLogRequestDto,
    ) -> Result<ModActionResponseDto, AppError> {
        authorize(caller, &Action::ModerateChat)?;
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let who = caller.clone();
        let aid = req.attachment_id;
        let repo = self.repo.clone();
        let registry = self.registry.clone();
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let st = registry.require_mode(&who, &key, Touch::Yes, now)?;
                let not_found = || AppError::NotFound {
                    entity: "attachment",
                    id: aid,
                };
                let att = SqliteAttachmentRepository
                    .get_by_id_on(&tx, aid)?
                    .filter(|a| a.parent_kind == "im_message")
                    .ok_or_else(not_found)?;
                let msg = SqliteImRepository
                    .get_message_on(&tx, att.parent_id)?
                    .filter(|m| !m.purged)
                    .ok_or_else(not_found)?;
                require_moderated_on(&tx, msg.conversation_id, not_found())?;
                repo.insert_on(
                    &tx,
                    &NewModLogEntry {
                        at_utc: now,
                        actor_user_id: Some(user_id),
                        via: st.via.as_str().to_string(),
                        action: "file_download".to_string(),
                        conversation_id: Some(msg.conversation_id),
                        mode_id: Some(st.mode_id.clone()),
                        detail_json: Some(json!({
                            "msg_created_at": msg.created_at_utc,
                            "msg_author_user_id": msg.author_user_id,
                            "attachment_id": aid,
                        })),
                    },
                )?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(ModActionResponseDto { changed: true })
            })
            .await
    }

    /// Закрытие режима по ключу системой: выход, потеря роли, отключение учётной записи
    /// (подключается к `session.flush()` планом 52-40). Системный вызов без caller.
    pub async fn close_key(&self, key: ModKey, reason: ModeOffReason) -> Result<bool, AppError> {
        let repo = self.repo.clone();
        let registry = self.registry.clone();
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                let Some(st) = registry.get(&key) else {
                    return Ok(false);
                };
                let (reason, at) = registry.close_plan(&st, reason, now);
                write_mode_off(
                    &repo,
                    &tx,
                    Some(st.actor_user_id),
                    st.via.as_str(),
                    &st.mode_id,
                    reason,
                    at,
                )?;
                tx.commit().map_err(map_rusqlite)?;
                registry.remove(&key);
                Ok(true)
            })
            .await
    }

    /// Закрывает просроченные режимы записью `mode_off` причины `timeout` временем
    /// `last_seen + срок`. Возвращает число закрытых. Системный вызов без caller.
    pub async fn sweep(&self, now: i64) -> Result<usize, AppError> {
        if self.registry.expired(now).is_empty() {
            return Ok(0);
        }
        let repo = self.repo.clone();
        let registry = self.registry.clone();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                // Повторно под писателем: между проверкой и транзакцией режим могли продлить.
                let due = registry.expired(now);
                for (_, st) in &due {
                    write_mode_off(
                        &repo,
                        &tx,
                        Some(st.actor_user_id),
                        st.via.as_str(),
                        &st.mode_id,
                        ModeOffReason::Timeout,
                        st.last_seen + registry.idle_secs(),
                    )?;
                }
                tx.commit().map_err(map_rusqlite)?;
                for (k, _) in &due {
                    registry.remove(k);
                }
                Ok(due.len())
            })
            .await
    }

    /// Закрывает режимы прежних запусков Link этого устройства (D-25): все, кроме пары
    /// (instance, user_id) из `keep`. Просроченный закрывается как `timeout` временем
    /// `last_seen + срок`. Возвращает число закрытых. Системный вызов без caller.
    pub async fn close_link_modes(
        &self,
        device_id: &str,
        keep: Option<(&str, i64)>,
    ) -> Result<usize, AppError> {
        if self.registry.link_modes(device_id, keep).is_empty() {
            return Ok(0);
        }
        let repo = self.repo.clone();
        let registry = self.registry.clone();
        let now = self.clock.unix_seconds();
        let device_id = device_id.to_string();
        let keep = keep.map(|(instance, user_id)| (instance.to_string(), user_id));
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                let keep = keep.as_ref().map(|(i, u)| (i.as_str(), *u));
                // Повторно под писателем: реестр мог измениться до транзакции.
                let due = registry.link_modes(&device_id, keep);
                for (_, st) in &due {
                    let (reason, at) = registry.close_plan(st, ModeOffReason::LinkClosed, now);
                    write_mode_off(
                        &repo,
                        &tx,
                        Some(st.actor_user_id),
                        st.via.as_str(),
                        &st.mode_id,
                        reason,
                        at,
                    )?;
                }
                tx.commit().map_err(map_rusqlite)?;
                for (k, _) in &due {
                    registry.remove(k);
                }
                Ok(due.len())
            })
            .await
    }

    /// Парность после аварийного завершения: каждому `mode_on` без `mode_off` пишет
    /// `mode_off` причины `restart` временем последней известной записи режима.
    /// Режимы, живущие в реестре, не трогает. Вызов при старте - план 52-40.
    pub async fn restore_unpaired(&self) -> Result<usize, AppError> {
        let repo = self.repo.clone();
        let registry = self.registry.clone();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                let mut n = 0usize;
                for m in repo.unpaired_modes_on(&tx)? {
                    if registry.has_mode_id(&m.mode_id) {
                        continue;
                    }
                    write_mode_off(
                        &repo,
                        &tx,
                        m.actor_user_id,
                        &m.via,
                        &m.mode_id,
                        ModeOffReason::Restart,
                        m.last_at_utc,
                    )?;
                    n += 1;
                }
                tx.commit().map_err(map_rusqlite)?;
                Ok(n)
            })
            .await
    }
}

#[cfg(test)]
#[path = "im_moderation_service_tests.rs"]
mod tests;
