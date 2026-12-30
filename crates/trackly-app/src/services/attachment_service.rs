//! `AttachmentService` - read side of the attachment storage (Phase 41.3).
//!
//! `authorize` is the single access check (D-04): list, file, thumb, upload,
//! delete, restore, purge and history all go through it. Knowing an attachment
//! id or a content hash grants nothing; the file path is built only from the
//! hash stored in the DB row.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rusqlite::OptionalExtension;
use sha2::{Digest, Sha256};
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::{
    is_inline_mime, sanitize_file_name, ParentKind, RejectCode, DEFAULT_MAX_BYTES,
    DEFAULT_VIDEO_MAX_BYTES, IM_DRAFT_MAX_FILES, MAX_BYTES_CEILING, MAX_PARALLEL_UPLOADS,
    PHOTO_MIMES, SETTING_MAX_BYTES, SETTING_VIDEO_MAX_BYTES, VIDEO_MAX_BYTES_CEILING,
};
use trackly_core::domain::im::ConversationKind;
use trackly_core::error::AppError;
use trackly_core::primitives::clock::Clock;
use trackly_infra::db::{pools::ReaderPool, writer_worker::WriterHandle};
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::attachments_sqlite::{
    AttachmentNew, AttachmentRow, SqliteAttachmentRepository,
};
use trackly_infra::repos::audit_log_sqlite::{AuditEntry, SqliteAuditLogRepository};
use trackly_infra::repos::im_access::{access_on, moderated_conversation_on};
use trackly_infra::repos::im_ops::{self, ImEffect};
use trackly_infra::repos::im_sqlite::ImMessageRow;

use super::attachment_media;
use super::attachment_store::AttachmentStore;
use super::disk_space;
use super::im_publish::ImPublisher;
use crate::dto::attachment::{
    AttachmentDto, AttachmentHistoryEventDto, AttachmentListDto, AttachmentUploadDto,
};
use crate::dto::printer::WsEvent;

/// Parent object reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParentRef {
    pub kind: ParentKind,
    pub id: i64,
}

/// What the caller wants to do. `DeleteOwn` carries the uploader of the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Read,
    Attach,
    DeleteOwn { uploaded_by: Option<i64> },
    DeleteAny,
    ManageDeleted,
}

/// Caller permissions on a parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Perms {
    pub can_attach: bool,
    pub can_delete_any: bool,
    pub can_manage_deleted: bool,
    pub readonly: bool,
}

/// Which representation to open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadKind {
    File,
    Thumb,
}

/// Resolved file ready to stream; the path never comes from user input.
#[derive(Debug, Clone)]
pub struct OpenedAttachment {
    pub path: PathBuf,
    pub mime: String,
    pub original_name: String,
    pub size: i64,
    pub inline: bool,
}

/// Employee access to device/printer/cartridge attachments.
///
/// Осознанное решение v1.4 (quick 261121-heg, NEW-6): сотрудник не видит
/// вложений устройства. Запрет по умолчанию введён в 41.3 (D-27); фаза 41.6
/// открыла сотруднику раздел устройств, но вложения не открывала. Открытие —
/// отдельное решение с новой веткой роль-матрицы.
fn employee_can_read_device(_caller: &Identity, _kind: ParentKind, _parent_id: i64) -> bool {
    false
}

pub(crate) fn internal(e: tokio::task::JoinError) -> AppError {
    AppError::Internal {
        source_chain: format!("spawn_blocking: {e}"),
    }
}

/// Process-wide cap for CPU-heavy media work (sniff, HEIC, thumbnail);
/// shared with avatars.
pub(crate) static MEDIA_PERMITS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

/// Bytes of the head read for signature sniffing.
const HEAD_BYTES: usize = 32 * 1024;

/// Multipart framing allowed on top of the file size.
pub(crate) const BODY_OVERHEAD: u64 = 1024 * 1024;

/// Failure while receiving the body into staging.
#[derive(Debug)]
pub enum StageError {
    /// Per-file reject (size limit); never aborts other files.
    Reject(RejectCode),
    /// Disk failure on the staging file.
    Internal(AppError),
}

/// Upload body being received into a temp file under `<root>/.tmp`.
pub struct StagedUpload {
    file: tempfile::NamedTempFile,
    count: u64,
    /// Counted while receiving, so a large file is not read again.
    hasher: Sha256,
}

/// Permission to receive one body: everything that can be refused without
/// reading it has been checked. Holds the caller's upload slot until dropped.
pub struct UploadTicket {
    pub parent: ParentRef,
    pub limit: i64,
    _slot: tokio::sync::OwnedSemaphorePermit,
    _space: disk_space::Reservation,
}

/// Outcome of the check made before the first body byte is read.
pub enum Admission {
    Accepted(UploadTicket),
    Rejected(RejectCode),
}

impl StagedUpload {
    /// Appends a chunk; fails with `TooLarge` as soon as the running size
    /// exceeds `min(limit, VIDEO_MAX_BYTES_CEILING)` (D-07, T-41.3-24).
    pub fn write_chunk(&mut self, chunk: &[u8], limit: i64) -> Result<(), StageError> {
        let limit = (limit.max(0) as u64).min(VIDEO_MAX_BYTES_CEILING);
        self.count += chunk.len() as u64;
        if self.count > limit {
            return Err(StageError::Reject(RejectCode::TooLarge));
        }
        self.hasher.update(chunk);
        self.file.write_all(chunk).map_err(|e| {
            StageError::Internal(AppError::Validation {
                field: "attachments_path".to_string(),
                message: format!("Не удалось записать вложение: {e}"),
            })
        })
    }

    /// Bytes received so far.
    pub fn len(&self) -> u64 {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// Result of the blocking media stage.
enum Prepared {
    Rejected(RejectCode),
    Ready {
        temp: tempfile::NamedTempFile,
        hash: String,
        mime: &'static str,
        size: i64,
        name: String,
        /// The thumbnail was there after this stage.
        thumb: bool,
    },
}

/// Limits applied once the content type is known (55.4 D-02, D-04).
struct TypeLimits {
    /// The parent accepts audio and video.
    media: bool,
    general: i64,
    video: i64,
}

fn audit_entity(kind: ParentKind) -> &'static str {
    match kind {
        ParentKind::Request => "request",
        ParentKind::Device => "device",
        ParentKind::Cartridge => "cartridge",
        // Диалоги и комнаты аудита вложений не ведут, файл сообщения заявки пишется на
        // заявку (`insert_message_audit`); значение нужно только для полноты match.
        ParentKind::ImDraft | ParentKind::ImMessage => "im_conversation",
    }
}

/// Виды родителя мессенджера: доступ к ним решает [`authorize_im`].
fn is_im(kind: ParentKind) -> bool {
    matches!(kind, ParentKind::ImDraft | ParentKind::ImMessage)
}

/// Отказ тому, у кого нет доступа к беседе: у диалога и комнаты прежний `Forbidden`,
/// у беседы заявки, объявления и комнаты «для всех» - `NotFound` пути, чтобы ответ не
/// выдавал, что она есть. У комнаты «для всех» без доступа только негодная учётная
/// запись (D-03); вышедший доступ сохраняет и сюда не попадает.
fn no_access(kind: ConversationKind, missing: AppError) -> AppError {
    match kind {
        ConversationKind::Dialog | ConversationKind::Room => AppError::Forbidden,
        ConversationKind::Request | ConversationKind::Announcement | ConversationKind::Everyone => {
            missing
        }
    }
}

/// Доступ к файлам чата (Фаза 49, D-03; Фаза 55, D-04). Права решает доступ к беседе
/// ([`access_on`]): у диалога и комнаты - членство (администратор без него не читает
/// ни черновики, ни сообщения), у беседы заявки - доступ к заявке, объявления закрыты,
/// у комнаты «для всех» - годность учётной записи (без неё `NotFound`, см. [`no_access`]).
/// `ImDraft`: parent_id = беседа; Read/Attach/DeleteOwn — тому, кто может писать
/// (чтение - и участнику диалога с отключённым собеседником).
/// `ImMessage`: parent_id = id сообщения; Read — в окне видимости. У сообщения заявки
/// права на файл дают правила самой заявки (D-18), см. [`authorize_request_message`].
fn authorize_im(
    conn: &rusqlite::Connection,
    parent: ParentRef,
    caller: &Identity,
    intent: Intent,
) -> Result<Perms, AppError> {
    use trackly_core::domain::im::member_window;
    use trackly_infra::repos::SqliteImRepository;
    let repo = SqliteImRepository;
    let Some(user) = caller.user_id else {
        return Err(AppError::Forbidden);
    };
    match parent.kind {
        ParentKind::ImDraft => {
            let missing = || AppError::NotFound {
                entity: "conversation",
                id: parent.id,
            };
            let conv = repo
                .conversation_row_on(conn, parent.id)?
                .ok_or_else(missing)?;
            let access =
                access_on(conn, parent.id, user)?.ok_or_else(|| no_access(conv.kind, missing()))?;
            if access.member.left_at_utc.is_some() || access.conv.archived_at_utc.is_some() {
                return Err(AppError::Forbidden);
            }
            // Закрытая заявка и выход из комнаты «для всех»: черновика нет ни на
            // чтение, ни на запись.
            let needs_write = match access.conv.kind {
                ConversationKind::Request | ConversationKind::Everyone => true,
                ConversationKind::Dialog
                | ConversationKind::Room
                | ConversationKind::Announcement => false,
            };
            if needs_write && !access.can_write {
                return Err(AppError::Forbidden);
            }
            match intent {
                Intent::Read => {}
                // Загрузка — только туда, куда можно отправить (IN-06): в диалог с отключённым
                // собеседником сообщение не уйдёт, значит и файлы черновика туда не нужны.
                Intent::Attach => {
                    if !access.can_write {
                        return Err(AppError::Forbidden);
                    }
                }
                Intent::DeleteOwn { uploaded_by } => {
                    if uploaded_by != Some(user) {
                        return Err(AppError::Forbidden);
                    }
                }
                // Администратор чужой черновик не удаляет и не восстанавливает.
                Intent::DeleteAny | Intent::ManageDeleted => return Err(AppError::Forbidden),
            }
            Ok(Perms {
                can_attach: true,
                can_delete_any: false,
                can_manage_deleted: false,
                readonly: false,
            })
        }
        ParentKind::ImMessage => {
            let missing = || AppError::NotFound {
                entity: "message",
                id: parent.id,
            };
            // Доступ проверяется раньше намерения: иначе отказ на не-Read выдавал бы,
            // что сообщение чужой беседы заявки существует.
            let msg = repo.get_message_on(conn, parent.id)?.ok_or_else(missing)?;
            let conv = repo
                .conversation_row_on(conn, msg.conversation_id)?
                .ok_or_else(missing)?;
            let access = access_on(conn, msg.conversation_id, user)?
                .ok_or_else(|| no_access(conv.kind, missing()))?;
            match access.conv.kind {
                ConversationKind::Request => {
                    let request_id = access.conv.request_id.ok_or_else(missing)?;
                    return authorize_request_message(conn, &msg, request_id, caller, intent);
                }
                ConversationKind::Dialog
                | ConversationKind::Room
                | ConversationKind::Everyone
                | ConversationKind::Announcement => {}
            }
            // Прямая загрузка в сообщение запрещена всем; удаление тоже.
            if intent != Intent::Read {
                return Err(AppError::Forbidden);
            }
            let member = access.member;
            let left_seq = match (member.left_at_utc, member.left_seq) {
                (Some(_), Some(seq)) => Some(seq),
                // Вышедший без границы окна ничего не видит.
                (Some(_), None) => return Err(AppError::Forbidden),
                (None, _) => None,
            };
            // D-08/D-30: файл удалённого сообщения не выдаётся. Текущему участнику - по
            // строке; вышедшему - по снимку на `left_seq` (удаление после выхода он не видит,
            // файл ему по-прежнему выдаётся; строки вложений остаются на сервере).
            let visible = match left_seq {
                Some(hi) => {
                    let mut w = member_window(member.visible_from_seq, Some(hi));
                    w.max_rev = None;
                    repo.message_in_window_on(conn, msg.conversation_id, msg.id, &w)?
                        && !repo.left_effective_on(conn, msg.clone(), hi)?.deleted
                }
                None => {
                    let w = member_window(member.visible_from_seq, None);
                    repo.message_live_in_window_on(conn, msg.conversation_id, msg.id, &w)?
                }
            };
            if !visible {
                return Err(AppError::Forbidden);
            }
            Ok(Perms {
                can_attach: false,
                can_delete_any: false,
                can_manage_deleted: false,
                readonly: true,
            })
        }
        _ => Err(AppError::Forbidden),
    }
}

/// Файл сообщения заявки: доступ к беседе уже проверен. Удалённое сообщение файлов не
/// прячет (D-18), стёртое навсегда - как отсутствующее. Удалять, восстанавливать и
/// стирать файл можно тем же, кому и обычное вложение заявки; загружать - никому.
fn authorize_request_message(
    conn: &rusqlite::Connection,
    msg: &ImMessageRow,
    request_id: i64,
    caller: &Identity,
    intent: Intent,
) -> Result<Perms, AppError> {
    if msg.purged {
        return Err(AppError::NotFound {
            entity: "message",
            id: msg.id,
        });
    }
    if intent == Intent::Attach {
        return Err(AppError::Forbidden);
    }
    let request = ParentRef {
        kind: ParentKind::Request,
        id: request_id,
    };
    let (author, participants) = load_parent(conn, request)?;
    let perms = decide(request, author, &participants, caller, intent)?;
    Ok(Perms {
        can_attach: false,
        readonly: true,
        ..perms
    })
}

/// Файл сообщения заявки внутри записи: сообщение и заявка на момент транзакции.
struct MessageFile {
    message_id: i64,
    request_id: i64,
    /// Убран правкой: восстановить нельзя, стереть навсегда может Администратор.
    removed_by_edit: bool,
}

/// Файл сообщения для удаления; `None` - вложение не из сообщения. Убранного правкой для
/// удаления нет: он уже удалён.
fn live_message_file_on(
    conn: &rusqlite::Connection,
    parent: ParentRef,
    id: i64,
) -> Result<Option<MessageFile>, AppError> {
    if parent.kind != ParentKind::ImMessage {
        return Ok(None);
    }
    match message_file_on(conn, parent, id)? {
        Some(f) if f.removed_by_edit => Err(AppError::NotFound {
            entity: "attachment",
            id,
        }),
        file => Ok(file),
    }
}

/// `None` - вложение не из сообщения. Исходная строка у заявки, объединённой до переноса, -
/// тоже файл сообщения, если его убрали правкой. Файлов стёртого сообщения нет ни для кого.
fn message_file_on(
    conn: &rusqlite::Connection,
    parent: ParentRef,
    id: i64,
) -> Result<Option<MessageFile>, AppError> {
    if parent.kind == ParentKind::Request {
        let source = im_ops::source_removed_by_edit_on(conn, id)?;
        return Ok(source.map(|message_id| MessageFile {
            message_id,
            request_id: parent.id,
            removed_by_edit: true,
        }));
    }
    if parent.kind != ParentKind::ImMessage {
        return Ok(None);
    }
    im_ops::request_message_files_on(conn, parent.id)?
        .filter(|f| !f.purged)
        .map(|f| {
            Some(MessageFile {
                message_id: parent.id,
                request_id: f.request_id,
                removed_by_edit: !f.file_ids.contains(&id),
            })
        })
        .ok_or(AppError::NotFound {
            entity: "attachment",
            id,
        })
}

/// Что известить после коммита.
struct Changed {
    /// Чей блок «Вложения» изменился.
    parent: ParentRef,
    /// Лента беседы, если файл из сообщения.
    feed: Option<ImEffect>,
}

impl Changed {
    fn of(parent: ParentRef) -> Self {
        Self { parent, feed: None }
    }

    fn message(file: &MessageFile, feed: Option<ImEffect>) -> Self {
        Self {
            parent: ParentRef {
                kind: ParentKind::Request,
                id: file.request_id,
            },
            feed,
        }
    }
}

/// Путь по id вложения: отказ «нет родителя» чата называется отсутствующим вложением,
/// иначе `entity` и id родителя выдавали бы, что вложение есть.
fn as_missing_attachment(e: AppError, parent: ParentRef, id: i64) -> AppError {
    match e {
        AppError::NotFound { .. } if is_im(parent.kind) => AppError::NotFound {
            entity: "attachment",
            id,
        },
        other => other,
    }
}

/// S-CR-01 (D-10/D-30): файлы сообщения чата, видимые вышедшему участнику, - ровно те,
/// на которые ссылается документ снимка на его `left_seq`. Добавленный правкой после
/// выхода файл ему не выдаётся; убранный правкой после выхода - выдаётся (он есть в
/// замороженной ленте). `None` - вызывающий не вышел: действует обычное правило по
/// живым строкам. Вызывать после `authorize_im` (окно и удалённость уже проверены).
fn im_left_files_on(
    conn: &rusqlite::Connection,
    message_id: i64,
    caller: &Identity,
) -> Result<Option<std::collections::HashSet<i64>>, AppError> {
    use trackly_infra::repos::SqliteImRepository;
    let repo = SqliteImRepository;
    let Some(user) = caller.user_id else {
        return Err(AppError::Forbidden);
    };
    let Some(msg) = repo.get_message_on(conn, message_id)? else {
        return Err(AppError::NotFound {
            entity: "message",
            id: message_id,
        });
    };
    let member = access_on(conn, msg.conversation_id, user)?
        .ok_or(AppError::Forbidden)?
        .member;
    let hi = match (member.left_at_utc, member.left_seq) {
        (None, _) => return Ok(None),
        (Some(_), Some(hi)) => hi,
        (Some(_), None) => return Err(AppError::Forbidden),
    };
    let eff = repo.left_effective_on(conn, msg, hi)?;
    if eff.deleted {
        return Ok(Some(std::collections::HashSet::new()));
    }
    Ok(Some(
        trackly_infra::repos::im_ops::doc_attachment_ids(&eff.body_json)
            .into_iter()
            .collect(),
    ))
}

/// Replaces the extension of `name` with `jpg` (HEIC converted to JPEG).
fn with_jpg_ext(name: &str) -> String {
    let stem = match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    };
    format!("{stem}.jpg")
}

/// Application service for attachments. `Arc` fields keep `Clone` O(1).
#[derive(Clone)]
pub struct AttachmentService {
    pub writer: Arc<WriterHandle>,
    pub readers: Arc<ReaderPool>,
    pub(crate) clock: Arc<dyn Clock + Send + Sync>,
    pub(crate) store: Arc<AttachmentStore>,
    pub(crate) repo: Arc<SqliteAttachmentRepository>,
    pub(crate) audit_repo: Arc<SqliteAuditLogRepository>,
    /// Shared WS sender; `None` in test fixtures, wired by `AppCtx::build`.
    pub(crate) ws_tx: Option<Arc<tokio::sync::broadcast::Sender<WsEvent>>>,
    /// Сигналы ленты чата заявки; без подключения молчит.
    publisher: ImPublisher,
    /// Upload slots per user (55.4, T-55.4-11).
    upload_slots: Arc<Mutex<HashMap<Option<i64>, Arc<tokio::sync::Semaphore>>>>,
    /// Disk space promised to the uploads in progress.
    promised: disk_space::Promised,
}

impl AttachmentService {
    pub fn new(
        writer: Arc<WriterHandle>,
        readers: Arc<ReaderPool>,
        clock: Arc<dyn Clock + Send + Sync>,
        store: Arc<AttachmentStore>,
    ) -> Self {
        Self {
            writer,
            readers,
            clock,
            store,
            repo: Arc::new(SqliteAttachmentRepository),
            audit_repo: Arc::new(SqliteAuditLogRepository),
            ws_tx: None,
            publisher: ImPublisher::default(),
            upload_slots: Arc::default(),
            promised: disk_space::Promised::default(),
        }
    }

    /// Convenience constructor over a blob root directory (used by fixtures
    /// that cannot name the `pub(crate)` store type).
    pub fn with_root(
        writer: Arc<WriterHandle>,
        readers: Arc<ReaderPool>,
        clock: Arc<dyn Clock + Send + Sync>,
        root: PathBuf,
    ) -> Self {
        Self::new(writer, readers, clock, Arc::new(AttachmentStore::new(root)))
    }

    /// Builder: wire the shared WS broadcast sender.
    #[must_use]
    pub fn with_ws_tx(mut self, ws_tx: Arc<tokio::sync::broadcast::Sender<WsEvent>>) -> Self {
        self.ws_tx = Some(ws_tx);
        self
    }

    /// Builder: подключить сигналы чата заявки.
    #[must_use]
    pub fn with_publisher(mut self, publisher: ImPublisher) -> Self {
        self.publisher = publisher;
        self
    }

    pub fn store(&self) -> &Arc<AttachmentStore> {
        &self.store
    }

    /// Single access check (D-04). Returns the caller's permissions on the
    /// parent or an error: `NotFound` for a missing/soft-deleted parent
    /// (D-19/D-26), `Forbidden` for a denied caller. Chat parents hide
    /// themselves from a stranger with `NotFound` (Phase 55 D-04).
    pub async fn authorize(
        &self,
        parent: ParentRef,
        caller: &Identity,
        intent: Intent,
    ) -> Result<Perms, AppError> {
        let readers = self.readers.clone();
        if is_im(parent.kind) {
            let caller = caller.clone();
            return tokio::task::spawn_blocking(move || {
                let conn = readers.acquire();
                authorize_im(&conn, parent, &caller, intent)
            })
            .await
            .map_err(internal)?;
        }
        let role = caller.role.clone();
        let (owner, participants) = tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            let loaded = load_parent(&conn, parent)?;
            // REQ-06: вложения заявки ad_register видит только администратор.
            if parent.kind == ParentKind::Request && trackly_core::auth::excludes_ad_register(&role)
            {
                let request_type: String = conn
                    .query_row(
                        "SELECT request_type FROM requests WHERE id = ?1",
                        rusqlite::params![parent.id],
                        |r| r.get(0),
                    )
                    .map_err(map_rusqlite)?;
                if request_type == "ad_register" {
                    return Err(AppError::Forbidden);
                }
            }
            Ok::<_, AppError>(loaded)
        })
        .await
        .map_err(internal)??;
        decide(parent, owner, &participants, caller, intent)
    }

    /// Parent's attachments with the caller's permissions.
    pub async fn list(
        &self,
        parent: ParentRef,
        caller: &Identity,
    ) -> Result<AttachmentListDto, AppError> {
        let perms = self.authorize(parent, caller, Intent::Read).await?;
        let readers = self.readers.clone();
        let repo = self.repo.clone();
        let who = caller.clone();
        let (rows, left_files) = tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            // S-CR-01: вышедшему - набор файлов снимка, включая убранные правкой позже.
            let left_files = if parent.kind == ParentKind::ImMessage {
                im_left_files_on(&conn, parent.id, &who)?
            } else {
                None
            };
            let include_deleted = perms.can_manage_deleted || left_files.is_some();
            let rows = match parent.kind {
                ParentKind::Request => {
                    repo.list_request_files_on(&conn, parent.id, include_deleted)?
                }
                _ => {
                    repo.list_by_parent_on(&conn, parent.kind.as_str(), parent.id, include_deleted)?
                }
            };
            let rows = im_ops::request_files_view_on(&conn, rows, perms.can_manage_deleted)?;
            Ok::<_, AppError>((rows, left_files))
        })
        .await
        .map_err(internal)??;
        let max = self.max_bytes().await?;
        let max_video = self.video_limit().await?;
        let mut items = Vec::new();
        let mut deleted = Vec::new();
        for (r, removed_by_edit) in &rows {
            // D-03: в черновике чата виден только собственный файл.
            if parent.kind == ParentKind::ImDraft && r.uploaded_by_user_id != caller.user_id {
                continue;
            }
            if let Some(files) = &left_files {
                if files.contains(&r.id) {
                    // В замороженной ленте вышедшего файл жив: удаление после выхода не видно.
                    let mut dto = self.to_dto(r);
                    dto.deleted_at_utc = None;
                    dto.deleted_by_id = None;
                    dto.deleted_by_name = None;
                    items.push(dto);
                }
                continue;
            }
            let mut dto = self.to_dto(r);
            dto.removed_by_edit = *removed_by_edit;
            if r.deleted_at_utc.is_some() {
                deleted.push(dto);
            } else {
                items.push(dto);
            }
        }
        Ok(AttachmentListDto {
            items,
            deleted,
            max_size_bytes: max,
            max_video_bytes: max_video,
            can_attach: perms.can_attach,
            can_delete_any: perms.can_delete_any,
            can_manage_deleted: perms.can_manage_deleted,
            readonly: perms.readonly,
        })
    }

    pub(crate) fn to_dto(&self, r: &AttachmentRow) -> AttachmentDto {
        let photo = PHOTO_MIMES.contains(&r.mime.as_str());
        let has_thumbnail = photo
            && self
                .store
                .thumb_path(&r.content_hash)
                .map(|p| p.is_file())
                .unwrap_or(false);
        AttachmentDto {
            id: r.id,
            original_name: r.original_name.clone(),
            mime: r.mime.clone(),
            size_bytes: r.size_bytes,
            has_thumbnail,
            viewable: is_inline_mime(&r.mime),
            missing: !self.store.blob_exists(&r.content_hash),
            uploaded_by_name: r.uploaded_by_name.clone(),
            uploaded_by_id: r.uploaded_by_user_id,
            created_at_utc: r.created_at_utc,
            deleted_by_name: r.deleted_by_name.clone(),
            deleted_by_id: r.deleted_by_user_id,
            deleted_at_utc: r.deleted_at_utc,
            from_message: r.message_id.is_some() || r.parent_kind == ParentKind::ImMessage.as_str(),
            removed_by_edit: false,
        }
    }

    /// Size limit from `app_settings`, falling back to the default.
    pub async fn max_bytes(&self) -> Result<i64, AppError> {
        self.limit_setting(SETTING_MAX_BYTES, DEFAULT_MAX_BYTES)
            .await
    }

    async fn limit_setting(&self, key: &'static str, default: u64) -> Result<i64, AppError> {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            let v: Option<String> = conn
                .query_row(
                    "SELECT value FROM app_settings WHERE key = ?1",
                    rusqlite::params![key],
                    |r| r.get(0),
                )
                .optional()
                .map_err(map_rusqlite)?;
            Ok(v.and_then(|s| s.trim().parse::<i64>().ok())
                .filter(|n| *n > 0)
                .unwrap_or(default as i64))
        })
        .await
        .map_err(internal)?
    }

    /// Video limit (55.4 D-03): its own setting, never above its ceiling.
    pub async fn video_limit(&self) -> Result<i64, AppError> {
        Ok(self
            .limit_setting(SETTING_VIDEO_MAX_BYTES, DEFAULT_VIDEO_MAX_BYTES)
            .await?
            .min(VIDEO_MAX_BYTES_CEILING as i64))
    }

    /// What the transport may receive before the type is known. Where video is
    /// accepted this is the larger of the two limits; `ingest` then applies
    /// the limit of the actual type.
    pub async fn receive_limit(&self, kind: ParentKind) -> Result<i64, AppError> {
        let general = self.effective_limit().await?;
        if kind.accepts_media() {
            Ok(general.max(self.video_limit().await?))
        } else {
            Ok(general)
        }
    }

    /// Resolves the file of attachment `id` for streaming after `authorize`.
    pub async fn open_for_read(
        &self,
        id: i64,
        caller: &Identity,
        kind: ReadKind,
    ) -> Result<OpenedAttachment, AppError> {
        let readers = self.readers.clone();
        let repo = self.repo.clone();
        let row = tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            repo.get_by_id_on(&conn, id)
        })
        .await
        .map_err(internal)??
        .ok_or(AppError::NotFound {
            entity: "attachment",
            id,
        })?;
        let pkind = ParentKind::parse(&row.parent_kind).ok_or(AppError::NotFound {
            entity: "attachment",
            id,
        })?;
        let parent = ParentRef {
            kind: pkind,
            id: row.parent_id,
        };
        let perms = self
            .authorize(parent, caller, Intent::Read)
            .await
            .map_err(|e| as_missing_attachment(e, parent, id))?;
        if parent.kind == ParentKind::ImDraft && row.uploaded_by_user_id != caller.user_id {
            return Err(AppError::NotFound {
                entity: "attachment",
                id,
            });
        }
        // S-CR-01: вышедшему - только файлы снимка на `left_seq` (и убранные правкой позже).
        // D-18: убранный правкой файл сообщения заявки открывает только Администратор.
        let (left_files, edited_out) = if parent.kind == ParentKind::ImMessage {
            let readers = self.readers.clone();
            let who = caller.clone();
            let mid = parent.id;
            tokio::task::spawn_blocking(move || {
                let conn = readers.acquire();
                let edited_out = im_ops::request_message_files_on(&conn, mid)?
                    .is_some_and(|f| !f.file_ids.contains(&id));
                Ok::<_, AppError>((im_left_files_on(&conn, mid, &who)?, edited_out))
            })
            .await
            .map_err(internal)??
        } else {
            (None, false)
        };
        let hidden = match &left_files {
            Some(files) => !files.contains(&id),
            None if row.deleted_at_utc.is_some() => !perms.can_manage_deleted,
            None => edited_out,
        };
        if hidden {
            return Err(AppError::NotFound {
                entity: "attachment",
                id,
            });
        }
        let not_file = AppError::NotFound {
            entity: "attachment_file",
            id,
        };
        match kind {
            ReadKind::File => {
                let path = self.store.blob_path(&row.content_hash)?;
                if !path.is_file() {
                    return Err(not_file);
                }
                Ok(OpenedAttachment {
                    path,
                    mime: row.mime.clone(),
                    original_name: row.original_name.clone(),
                    size: row.size_bytes,
                    inline: is_inline_mime(&row.mime),
                })
            }
            ReadKind::Thumb => {
                if !PHOTO_MIMES.contains(&row.mime.as_str()) {
                    return Err(not_file);
                }
                let path = self.store.thumb_path(&row.content_hash)?;
                let size = std::fs::metadata(&path)
                    .ok()
                    .filter(|m| m.is_file())
                    .map(|m| m.len() as i64)
                    .ok_or(not_file)?;
                Ok(OpenedAttachment {
                    path,
                    mime: "image/jpeg".to_string(),
                    original_name: row.original_name.clone(),
                    size,
                    inline: true,
                })
            }
        }
    }

    /// Фаза 52 (ADM-04, D-06): файл чужой беседы администратору в режиме расследования.
    /// Отдаёт любой файл сообщения чата (включая удалённые сообщения и убранные правкой
    /// файлы), но НЕ стёртое навсегда (строки или сообщения уже нет - `NotFound`).
    /// Доступ даёт только `mode` - состояние, которое вернула проверка режима
    /// (`ImModerationService::require_mode`); здесь повторно проверяются роль Admin и
    /// владелец режима. `authorize_im` и `open_for_read` не ослаблены: сюда попадают
    /// только после их отказа.
    pub async fn open_for_moderation(
        &self,
        caller: &Identity,
        mode: &crate::services::im_moderation_service::ModState,
        id: i64,
        kind: ReadKind,
    ) -> Result<OpenedAttachment, AppError> {
        if caller.role != Role::Admin || caller.user_id != Some(mode.actor_user_id) {
            return Err(AppError::InvestigationOff);
        }
        let readers = self.readers.clone();
        let repo = self.repo.clone();
        let not_found = AppError::NotFound {
            entity: "attachment",
            id,
        };
        let row = tokio::task::spawn_blocking(move || {
            use trackly_infra::repos::SqliteImRepository;
            let conn = readers.acquire();
            let Some(row) = repo.get_by_id_on(&conn, id)? else {
                return Ok(None);
            };
            if row.parent_kind != ParentKind::ImMessage.as_str() {
                return Ok(None);
            }
            let Some(msg) = SqliteImRepository
                .get_message_on(&conn, row.parent_id)?
                .filter(|m| !m.purged)
            else {
                return Ok(None);
            };
            // D-07: расследованию доступны только модерируемые виды бесед.
            let moderated = moderated_conversation_on(&conn, msg.conversation_id)?;
            Ok::<_, AppError>(moderated.map(|_| row))
        })
        .await
        .map_err(internal)??
        .ok_or(not_found)?;
        let not_file = AppError::NotFound {
            entity: "attachment_file",
            id,
        };
        match kind {
            ReadKind::File => {
                let path = self.store.blob_path(&row.content_hash)?;
                if !path.is_file() {
                    return Err(not_file);
                }
                Ok(OpenedAttachment {
                    path,
                    mime: row.mime.clone(),
                    original_name: row.original_name.clone(),
                    size: row.size_bytes,
                    inline: is_inline_mime(&row.mime),
                })
            }
            ReadKind::Thumb => {
                if !PHOTO_MIMES.contains(&row.mime.as_str()) {
                    return Err(not_file);
                }
                let path = self.store.thumb_path(&row.content_hash)?;
                let size = std::fs::metadata(&path)
                    .ok()
                    .filter(|m| m.is_file())
                    .map(|m| m.len() as i64)
                    .ok_or(not_file)?;
                Ok(OpenedAttachment {
                    path,
                    mime: "image/jpeg".to_string(),
                    original_name: row.original_name.clone(),
                    size,
                    inline: true,
                })
            }
        }
    }

    /// Access check before the first body byte is read (D-04).
    pub async fn authorize_attach(
        &self,
        caller: &Identity,
        parent: ParentRef,
    ) -> Result<Perms, AppError> {
        self.authorize(parent, caller, Intent::Attach).await
    }

    /// Everything that can refuse an upload before its body is read (55.4,
    /// T-55.4-11): access, the number of draft files and free disk space.
    /// `expected` is the declared body size, when the transport knows it.
    ///
    /// A user receives at most `MAX_PARALLEL_UPLOADS` files at once; the next
    /// one waits for a slot and is not refused, so sending ten files works.
    pub async fn admit_upload(
        &self,
        caller: &Identity,
        parent: ParentRef,
        expected: Option<u64>,
    ) -> Result<Admission, AppError> {
        self.authorize_attach(caller, parent).await?;
        let slots = {
            let mut map = self.upload_slots.lock().unwrap_or_else(|e| e.into_inner());
            // Users without uploads in progress are forgotten.
            map.retain(|_, s| Arc::strong_count(s) > 1);
            map.entry(caller.user_id)
                .or_insert_with(|| Arc::new(tokio::sync::Semaphore::new(MAX_PARALLEL_UPLOADS)))
                .clone()
        };
        let slot = slots
            .acquire_owned()
            .await
            .map_err(|e| AppError::Internal {
                source_chain: format!("upload slots: {e}"),
            })?;
        if parent.kind == ParentKind::ImDraft {
            let readers = self.readers.clone();
            let user_id = caller.user_id;
            let live = tokio::task::spawn_blocking(move || {
                im_draft_files_on(&readers.acquire(), parent.id, user_id)
            })
            .await
            .map_err(internal)??;
            if live >= IM_DRAFT_MAX_FILES as i64 {
                return Ok(Admission::Rejected(RejectCode::TooMany));
            }
        }
        // The size first: a file over the limit is refused for its size even
        // when the disk is full.
        let limit = self.receive_limit(parent.kind).await?;
        let most = (limit.max(0) as u64).saturating_add(BODY_OVERHEAD);
        if expected.is_some_and(|n| n > most) {
            return Ok(Admission::Rejected(RejectCode::TooLarge));
        }
        let promised = self.promised.clone();
        let root = self.store.root().to_path_buf();
        // An undeclared size may turn out to be the largest allowed one.
        let bytes = expected.unwrap_or(most);
        let space = tokio::task::spawn_blocking(move || {
            promised.reserve(|| disk_space::available(&root), bytes)
        })
        .await
        .map_err(internal)?;
        let Some(space) = space else {
            return Ok(Admission::Rejected(RejectCode::NoSpace));
        };
        Ok(Admission::Accepted(UploadTicket {
            parent,
            limit,
            _slot: slot,
            _space: space,
        }))
    }

    /// True while the disk reserve is intact.
    async fn has_reserve(&self) -> Result<bool, AppError> {
        let root = self.store.root().to_path_buf();
        tokio::task::spawn_blocking(move || disk_space::fits(disk_space::available(&root), 0))
            .await
            .map_err(internal)
    }

    /// Effective upload limit: the setting, never above the hard ceiling.
    pub async fn effective_limit(&self) -> Result<i64, AppError> {
        Ok(self.max_bytes().await?.min(MAX_BYTES_CEILING as i64))
    }

    /// Opens a staging temp file for one incoming file.
    pub fn begin_staging(&self) -> Result<StagedUpload, AppError> {
        let file = self
            .store
            .begin_staging()
            .map_err(|e| AppError::Validation {
                field: "attachments_path".to_string(),
                message: format!("Не удалось начать загрузку вложения: {e}"),
            })?;
        Ok(StagedUpload {
            file,
            count: 0,
            hasher: Sha256::new(),
        })
    }

    /// Validates, stores and registers one staged file. Rejects come back as
    /// `Ok(AttachmentUploadDto { reject_code })`; only `Forbidden`, `NotFound`
    /// and `Internal` are errors. On any reject the staging temp is dropped.
    pub async fn ingest(
        &self,
        caller: &Identity,
        parent: ParentRef,
        raw_name: &str,
        staged: StagedUpload,
    ) -> Result<AttachmentUploadDto, AppError> {
        self.authorize_attach(caller, parent).await?;
        let reject = |c: RejectCode| AttachmentUploadDto {
            attachment: None,
            reject_code: Some(c.as_code().to_string()),
        };
        if staged.count == 0 {
            return Ok(reject(RejectCode::Empty));
        }
        // The declared size may have been missing or false, and other uploads
        // ran meanwhile.
        if !self.has_reserve().await? {
            return Ok(reject(RejectCode::NoSpace));
        }
        let decoded = percent_encoding::percent_decode_str(raw_name)
            .decode_utf8_lossy()
            .into_owned();
        let name = sanitize_file_name(&decoded);

        let _permit = MEDIA_PERMITS
            .acquire()
            .await
            .map_err(|e| AppError::Internal {
                source_chain: format!("media semaphore: {e}"),
            })?;
        let store = self.store.clone();
        let limits = TypeLimits {
            media: parent.kind.accepts_media(),
            general: self.effective_limit().await?,
            video: self.video_limit().await?,
        };
        let prepared = tokio::task::spawn_blocking(move || prepare(&store, staged, name, limits))
            .await
            .map_err(internal)??;
        drop(_permit);

        let (temp, hash, mime, size, name, thumb) = match prepared {
            Prepared::Rejected(code) => return Ok(reject(code)),
            Prepared::Ready {
                temp,
                hash,
                mime,
                size,
                name,
                thumb,
            } => (temp, hash, mime, size, name, thumb),
        };

        // The flush of a large file must not hold the only writer or a media
        // permit (55.4, T-55.4-12).
        let store = self.store.clone();
        let temp = tokio::task::spawn_blocking(move || store.sync_staged(&temp).map(|()| temp))
            .await
            .map_err(internal)??;

        let repo = self.repo.clone();
        let audit_repo = self.audit_repo.clone();
        let store = self.store.clone();
        let now = self.clock.unix_seconds();
        let user_id = caller.user_id;
        let kind_str = parent.kind.as_str();
        let entity = audit_entity(parent.kind);
        let parent_id = parent.id;
        let is_draft = is_im(parent.kind);
        let is_im_draft = parent.kind == ParentKind::ImDraft;
        let who = caller.clone();
        let row = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                // Право писать и лимит файлов черновика (D-02) решаются внутри писателя: пока файл
                // загружался, заявку могли закрыть, а черновики закрытой уже стёрты (BE-WR-02).
                if is_im_draft {
                    let allowed = authorize_im(&tx, parent, &who, Intent::Attach);
                    if allowed.is_err()
                        || im_draft_files_on(&tx, parent_id, user_id)? >= IM_DRAFT_MAX_FILES as i64
                    {
                        // The thumbnail is already there; the staged file goes with `temp`.
                        if repo.count_by_hash_on(&tx, &hash, None)? == 0 {
                            if let Err(e) = store.remove_blob(&hash) {
                                tracing::warn!("refused draft file: thumbnail not removed: {e}");
                            }
                        }
                        return allowed.map(|_| None);
                    }
                }
                let id = repo.insert_on(
                    &tx,
                    &AttachmentNew {
                        parent_kind: kind_str,
                        parent_id,
                        original_name: &name,
                        mime,
                        size_bytes: size,
                        content_hash: &hash,
                        uploaded_by_user_id: user_id,
                        created_at_utc: now,
                        message_id: None,
                    },
                )?;
                // D-14: a draft never reaches the request history.
                if !is_draft {
                    audit_repo.insert(
                        &tx,
                        AuditEntry {
                            entity_type: entity,
                            entity_id: parent_id,
                            action: "custom:attachment_added",
                            user_id,
                            before_json: None,
                            after_json: None,
                            payload_json: Some(
                                serde_json::json!({ "attachment_id": id, "name": name })
                                    .to_string(),
                            ),
                            created_at_utc: now,
                        },
                    )?;
                }
                // D-18: moves only when the blob is absent. If the commit below
                // fails after the rename, the orphan blob is left for the
                // integrity scan (plan 08).
                store.commit_staged(temp, &hash)?;
                let row = repo.get_by_id_on(&tx, id)?.ok_or(AppError::NotFound {
                    entity: "attachment",
                    id,
                })?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(Some(row))
            })
            .await?;
        let Some(row) = row else {
            return Ok(reject(RejectCode::TooMany));
        };

        // Another draft with the same content may have been removed, thumbnail
        // included, after `prepare` had found it. The row keeps it from now on.
        // A photo that gave no thumbnail is not decoded again.
        if thumb {
            let permit = MEDIA_PERMITS
                .acquire()
                .await
                .map_err(|e| AppError::Internal {
                    source_chain: format!("media semaphore: {e}"),
                })?;
            let store = self.store.clone();
            let hash = row.content_hash.clone();
            tokio::task::spawn_blocking(move || {
                let _permit = permit;
                if let Ok(blob) = store.blob_path(&hash) {
                    ensure_thumbnail(&store, &hash, &blob);
                }
            })
            .await
            .map_err(internal)?;
        }

        // D-15/D-25: only after the writer returned Ok.
        if !is_draft {
            self.notify_changed(parent).await;
        }
        Ok(AttachmentUploadDto {
            attachment: Some(self.to_dto(&row)),
            reject_code: None,
        })
    }

    /// Sends `AttachmentsChanged` (D-15/D-25). Called only AFTER the writer
    /// await of a mutation that changed something; the gate test
    /// `attachments_changed_gate` enforces the ordering.
    async fn notify_changed(&self, parent: ParentRef) {
        let (requested_by, participants) = self.parent_for_event(parent).await;
        if let Some(tx) = &self.ws_tx {
            let _ = tx.send(WsEvent::AttachmentsChanged {
                parent_kind: parent.kind.as_str().to_string(),
                parent_id: parent.id,
                requested_by_user_id: requested_by,
                participant_user_ids: participants,
            });
        }
    }

    async fn load_row(&self, id: i64) -> Result<(AttachmentRow, ParentRef), AppError> {
        let readers = self.readers.clone();
        let repo = self.repo.clone();
        let not_found = AppError::NotFound {
            entity: "attachment",
            id,
        };
        let row = tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            repo.get_by_id_on(&conn, id)
        })
        .await
        .map_err(internal)??
        .ok_or(not_found)?;
        let kind = ParentKind::parse(&row.parent_kind).ok_or(AppError::NotFound {
            entity: "attachment",
            id,
        })?;
        let parent = ParentRef {
            kind,
            id: row.parent_id,
        };
        Ok((row, parent))
    }

    /// Soft delete (D-16): the uploader (own file, parent still readable) or
    /// Admin/Manager (any). The file stays on disk (D-18). Idempotent.
    /// A file of a chat draft was never sent, so it is removed for good at once
    /// (55.4, T-55.4-11): otherwise adding and removing files fills the disk.
    pub async fn delete(&self, caller: &Identity, id: i64) -> Result<(), AppError> {
        let (row, parent) = self.load_row(id).await?;
        let perms = self
            .authorize(parent, caller, Intent::Read)
            .await
            .map_err(|e| as_missing_attachment(e, parent, id))?;
        let intent = if perms.can_delete_any {
            Intent::DeleteAny
        } else {
            Intent::DeleteOwn {
                uploaded_by: row.uploaded_by_user_id,
            }
        };
        self.authorize(parent, caller, intent)
            .await
            .map_err(|e| as_missing_attachment(e, parent, id))?;
        if parent.kind == ParentKind::ImDraft {
            return self.drop_draft_file(id).await;
        }
        let repo = self.repo.clone();
        let audit_repo = self.audit_repo.clone();
        let now = self.clock.unix_seconds();
        let user_id = caller.user_id;
        let entity = audit_entity(parent.kind);
        let name = row.original_name.clone();
        let changed = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                let file = live_message_file_on(&tx, parent, id)?;
                if !repo.soft_delete_on(&tx, id, user_id, now)? {
                    return Ok(None);
                }
                let action = "custom:attachment_deleted";
                let changed = if let Some(file) = file {
                    insert_message_audit(&audit_repo, &tx, &file, action, user_id, id, &name, now)?;
                    let feed = im_ops::touch_message_on(&tx, file.message_id, now)?;
                    Changed::message(&file, Some(feed))
                } else {
                    insert_audit(
                        &audit_repo,
                        &tx,
                        entity,
                        parent.id,
                        action,
                        user_id,
                        id,
                        &name,
                        now,
                    )?;
                    Changed::of(parent)
                };
                tx.commit().map_err(map_rusqlite)?;
                Ok(Some(changed))
            })
            .await?;
        if let Some(c) = changed {
            if let Some(feed) = &c.feed {
                self.publisher.changed(feed, user_id);
            }
            self.notify_changed(c.parent).await;
        }
        Ok(())
    }

    /// Removes a draft file with its row. The message may have been sent since
    /// the access check: a row that is no longer a draft is left alone.
    async fn drop_draft_file(&self, id: i64) -> Result<(), AppError> {
        let repo = self.repo.clone();
        let store = self.store.clone();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                let Some(row) = repo
                    .get_by_id_on(&tx, id)?
                    .filter(|r| r.parent_kind == ParentKind::ImDraft.as_str())
                else {
                    return Err(AppError::NotFound {
                        entity: "attachment",
                        id,
                    });
                };
                repo.delete_row_on(&tx, id)?;
                let last = repo.count_by_hash_on(&tx, &row.content_hash, None)? == 0;
                tx.commit().map_err(map_rusqlite)?;
                if last {
                    // On failure the integrity scan removes the orphan later.
                    if let Err(e) = store.remove_blob(&row.content_hash) {
                        tracing::warn!("draft attachment: blob removal failed: {e}");
                    }
                }
                Ok(())
            })
            .await
    }

    /// Restore a soft-deleted attachment (D-17): Admin only, parent must be live. A file
    /// removed by editing its message is refused: the message no longer refers to it.
    pub async fn restore(&self, caller: &Identity, id: i64) -> Result<(), AppError> {
        let (row, parent) = self.load_row(id).await?;
        self.authorize(parent, caller, Intent::ManageDeleted)
            .await
            .map_err(|e| as_missing_attachment(e, parent, id))?;
        let repo = self.repo.clone();
        let audit_repo = self.audit_repo.clone();
        let now = self.clock.unix_seconds();
        let user_id = caller.user_id;
        let entity = audit_entity(parent.kind);
        let name = row.original_name.clone();
        let changed = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                let file = message_file_on(&tx, parent, id)?;
                if file.as_ref().is_some_and(|f| f.removed_by_edit) {
                    return Err(AppError::Validation {
                        field: "attachment".to_string(),
                        message: "Файл убран правкой сообщения, восстановить его нельзя"
                            .to_string(),
                    });
                }
                if !repo.restore_on(&tx, id)? {
                    return Ok(None);
                }
                let action = "custom:attachment_restored";
                let changed = if let Some(file) = file {
                    insert_message_audit(&audit_repo, &tx, &file, action, user_id, id, &name, now)?;
                    let feed = im_ops::touch_message_on(&tx, file.message_id, now)?;
                    Changed::message(&file, Some(feed))
                } else {
                    insert_audit(
                        &audit_repo,
                        &tx,
                        entity,
                        parent.id,
                        action,
                        user_id,
                        id,
                        &name,
                        now,
                    )?;
                    Changed::of(parent)
                };
                tx.commit().map_err(map_rusqlite)?;
                Ok(Some(changed))
            })
            .await?;
        if let Some(c) = changed {
            if let Some(feed) = &c.feed {
                self.publisher.changed(feed, user_id);
            }
            self.notify_changed(c.parent).await;
        }
        Ok(())
    }

    /// Purge a soft-deleted attachment (D-17/D-18): Admin only. The blob and
    /// thumbnail go away only when no other row, including soft-deleted ones,
    /// references the hash; count and removal run inside the single writer
    /// closure, so a concurrent upload of the same bytes is serialized with it.
    pub async fn purge(&self, caller: &Identity, id: i64) -> Result<(), AppError> {
        let (_row, parent) = self.load_row(id).await?;
        self.authorize(parent, caller, Intent::ManageDeleted)
            .await
            .map_err(|e| as_missing_attachment(e, parent, id))?;
        let repo = self.repo.clone();
        let audit_repo = self.audit_repo.clone();
        let store = self.store.clone();
        let now = self.clock.unix_seconds();
        let user_id = caller.user_id;
        let entity = audit_entity(parent.kind);
        let changed = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                let row = repo.get_by_id_on(&tx, id)?.ok_or(AppError::NotFound {
                    entity: "attachment",
                    id,
                })?;
                if row.deleted_at_utc.is_none() {
                    return Err(AppError::Validation {
                        field: "attachment".to_string(),
                        message: "Сначала удалите вложение, затем очистите его".to_string(),
                    });
                }
                let file = message_file_on(&tx, parent, id)?;
                if let Some(file) = file.as_ref().filter(|_| is_im(parent.kind)) {
                    // Без строки вложения старые записи о файле всплыли бы в ленте событий.
                    audit_repo.mark_message_file_on(&tx, id, file.message_id)?;
                }
                repo.delete_row_on(&tx, id)?;
                let last = repo.count_by_hash_on(&tx, &row.content_hash, None)? == 0;
                let (action, name) = ("custom:attachment_purged", &row.original_name);
                let changed = if let Some(file) = file {
                    insert_message_audit(&audit_repo, &tx, &file, action, user_id, id, name, now)?;
                    // Убранного правкой в сообщении уже нет: лента не меняется.
                    let feed = if file.removed_by_edit {
                        None
                    } else {
                        Some(im_ops::touch_message_on(&tx, file.message_id, now)?)
                    };
                    Changed::message(&file, feed)
                } else {
                    insert_audit(
                        &audit_repo,
                        &tx,
                        entity,
                        parent.id,
                        action,
                        user_id,
                        id,
                        name,
                        now,
                    )?;
                    Changed::of(parent)
                };
                tx.commit().map_err(map_rusqlite)?;
                if last {
                    // Row gone and committed; an I/O failure here leaves an
                    // orphan blob for the integrity scan, never a dangling row.
                    if let Err(e) = store.remove_blob(&row.content_hash) {
                        tracing::warn!("attachment purge: blob removal failed: {e}");
                    }
                }
                Ok(changed)
            })
            .await?;
        if let Some(feed) = &changed.feed {
            self.publisher.changed(feed, user_id);
        }
        self.notify_changed(changed.parent).await;
        Ok(())
    }

    /// Attachment events of a parent (D-14) with the current state of each
    /// attachment: `active`, `deleted` or `purged`. The purge record itself is
    /// internal (`im_ops` follows it to copies of the file) and is not listed:
    /// the history already shows the deletion.
    pub async fn history(
        &self,
        caller: &Identity,
        parent: ParentRef,
    ) -> Result<Vec<AttachmentHistoryEventDto>, AppError> {
        self.authorize(parent, caller, Intent::Read).await?;
        let readers = self.readers.clone();
        let entity = audit_entity(parent.kind);
        let parent_id = parent.id;
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            let mut stmt = conn
                .prepare(
                    "SELECT l.action, l.payload_json, l.created_at_utc, u.full_name \
                     FROM audit_log l LEFT JOIN users u ON u.id = l.user_id \
                     WHERE l.entity_type = ?1 AND l.entity_id = ?2 \
                       AND substr(l.action, 1, 18) = 'custom:attachment_' \
                       AND l.action <> 'custom:attachment_purged' \
                     ORDER BY l.created_at_utc, l.id",
                )
                .map_err(map_rusqlite)?;
            let rows = stmt
                .query_map(rusqlite::params![entity, parent_id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, Option<String>>(3)?,
                    ))
                })
                .map_err(map_rusqlite)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_rusqlite)?;
            let mut out = Vec::new();
            for (action, payload, at, user_name) in rows {
                let v: serde_json::Value = payload
                    .and_then(|p| serde_json::from_str(&p).ok())
                    .unwrap_or(serde_json::Value::Null);
                let Some(att_id) = v.get("attachment_id").and_then(|x| x.as_i64()) else {
                    continue;
                };
                let name = v
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string();
                let deleted: Option<Option<i64>> = conn
                    .query_row(
                        "SELECT deleted_at_utc FROM attachments WHERE id = ?1",
                        rusqlite::params![att_id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(map_rusqlite)?;
                let state = match deleted {
                    None => "purged",
                    Some(Some(_)) => "deleted",
                    Some(None) => "active",
                };
                out.push(AttachmentHistoryEventDto {
                    attachment_id: att_id,
                    name,
                    action: action
                        .strip_prefix("custom:attachment_")
                        .unwrap_or(&action)
                        .to_string(),
                    state: state.to_string(),
                    user_name,
                    created_at_utc: at,
                });
            }
            Ok(out)
        })
        .await
        .map_err(internal)?
    }

    /// Author id of a request parent (for `AttachmentsChanged`), `None` for
    /// device/cartridge parents.
    pub async fn requested_by_for_event(&self, parent: ParentRef) -> Option<i64> {
        self.parent_for_event(parent).await.0
    }

    /// Author and participants (D-20) of a request parent for the WS event.
    async fn parent_for_event(&self, parent: ParentRef) -> (Option<i64>, Vec<i64>) {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            load_parent(&conn, parent).unwrap_or_default()
        })
        .await
        .unwrap_or_default()
    }
}

/// Live files of the user's draft in a conversation (D-02).
fn im_draft_files_on(
    conn: &rusqlite::Connection,
    conv: i64,
    user_id: Option<i64>,
) -> Result<i64, AppError> {
    conn.query_row(
        "SELECT COUNT(*) FROM attachments WHERE parent_kind = 'im_draft' \
         AND parent_id = ?1 AND uploaded_by_user_id = ?2 AND deleted_at_utc IS NULL",
        rusqlite::params![conv, user_id],
        |r| r.get(0),
    )
    .map_err(map_rusqlite)
}

/// Audit row of an attachment mutation; payload keeps the name snapshot.
#[allow(clippy::too_many_arguments)]
fn insert_audit(
    audit_repo: &SqliteAuditLogRepository,
    tx: &rusqlite::Transaction<'_>,
    entity: &'static str,
    parent_id: i64,
    action: &'static str,
    user_id: Option<i64>,
    attachment_id: i64,
    name: &str,
    now: i64,
) -> Result<(), AppError> {
    audit_repo.insert(
        tx,
        AuditEntry {
            entity_type: entity,
            entity_id: parent_id,
            action,
            user_id,
            before_json: None,
            after_json: None,
            payload_json: Some(
                serde_json::json!({ "attachment_id": attachment_id, "name": name }).to_string(),
            ),
            created_at_utc: now,
        },
    )
}

/// Аудит файла сообщения пишется на заявку. С `message_id` событие не попадает в ленту и
/// счётчик чата: состояние файла видно в самом сообщении.
#[allow(clippy::too_many_arguments)]
fn insert_message_audit(
    audit_repo: &SqliteAuditLogRepository,
    tx: &rusqlite::Transaction<'_>,
    file: &MessageFile,
    action: &'static str,
    user_id: Option<i64>,
    attachment_id: i64,
    name: &str,
    now: i64,
) -> Result<(), AppError> {
    audit_repo.insert(
        tx,
        AuditEntry {
            entity_type: "request",
            entity_id: file.request_id,
            action,
            user_id,
            before_json: None,
            after_json: None,
            payload_json: Some(
                serde_json::json!({
                    "attachment_id": attachment_id,
                    "name": name,
                    "message_id": file.message_id,
                })
                .to_string(),
            ),
            created_at_utc: now,
        },
    )
}

/// Makes the thumbnail unless it is there. A failure never fails the upload
/// (D-11): the UI then shows the type icon. True when the thumbnail exists.
fn ensure_thumbnail(store: &AttachmentStore, hash: &str, src: &std::path::Path) -> bool {
    let Ok(dest) = store.thumb_path(hash) else {
        return false;
    };
    if dest.is_file() {
        return true;
    }
    if let Some(dir) = dest.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match attachment_media::make_thumbnail(src, &dest) {
        Ok(_) => true,
        Err(e) => {
            tracing::debug!("attachment thumbnail skipped: {e}");
            false
        }
    }
}

/// Blocking stage: sniff, optional HEIC conversion, hash, thumbnail.
fn prepare(
    store: &AttachmentStore,
    staged: StagedUpload,
    name: String,
    limits: TypeLimits,
) -> Result<Prepared, AppError> {
    let io = |e: std::io::Error| AppError::Internal {
        source_chain: format!("attachment staging io: {e}"),
    };
    let received = staged.count as i64;
    let temp = staged.file;
    let mut head = Vec::with_capacity(HEAD_BYTES);
    std::fs::File::open(temp.path())
        .map_err(io)?
        .take(HEAD_BYTES as u64)
        .read_to_end(&mut head)
        .map_err(io)?;
    let full = if head.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        // The whole file goes to memory: the chat receives bodies up to the
        // video limit, an Office file may not be larger than the general one.
        if received > limits.general {
            return Ok(Prepared::Rejected(RejectCode::TooLarge));
        }
        Some(std::fs::read(temp.path()).map_err(io)?)
    } else {
        None
    };
    let sniffed = match attachment_media::sniff(&head, full.as_deref(), &name) {
        Ok(s) => s,
        Err(attachment_media::MediaReject::Empty) => {
            return Ok(Prepared::Rejected(RejectCode::Empty))
        }
        Err(attachment_media::MediaReject::TypeNotAllowed) => {
            return Ok(Prepared::Rejected(RejectCode::TypeNotAllowed))
        }
    };
    let sniffed = if sniffed.mime == "video/mp4" {
        let mut src = std::io::BufReader::new(std::fs::File::open(temp.path()).map_err(io)?);
        attachment_media::refine_mp4(sniffed, &mut src)
    } else {
        sniffed
    };
    use attachment_media::MediaKind;
    if matches!(sniffed.kind, MediaKind::Video | MediaKind::Audio) && !limits.media {
        return Ok(Prepared::Rejected(RejectCode::TypeNotAllowed));
    }
    let limit = if sniffed.kind == MediaKind::Video {
        limits.video
    } else {
        limits.general
    };
    if received > limit {
        return Ok(Prepared::Rejected(RejectCode::TooLarge));
    }
    let (temp, mime, name, hash) = if sniffed.is_heic {
        let bytes = std::fs::read(temp.path()).map_err(io)?;
        let Ok(jpeg) = attachment_media::heic_to_jpeg(&bytes) else {
            return Ok(Prepared::Rejected(RejectCode::HeicFailed));
        };
        drop(bytes);
        let mut out = store.begin_staging().map_err(io)?;
        out.write_all(&jpeg).map_err(io)?;
        let hash = attachment_media::sha256_file(out.path()).map_err(io)?;
        (out, "image/jpeg", with_jpg_ext(&name), hash)
    } else {
        let name = attachment_media::fit_extension(&name, &sniffed);
        let hash = attachment_media::finish_sha256(staged.hasher);
        (temp, sniffed.mime, name, hash)
    };
    let size = std::fs::metadata(temp.path()).map_err(io)?.len() as i64;
    let thumb = PHOTO_MIMES.contains(&mime) && ensure_thumbnail(store, &hash, temp.path());
    Ok(Prepared::Ready {
        temp,
        hash,
        mime,
        size,
        name,
        thumb,
    })
}

/// Live parent row: returns the request author (`None` for other kinds) and
/// the request participants (D-20, empty for other kinds).
/// Missing or soft-deleted parent is `NotFound`.
fn load_parent(
    conn: &rusqlite::Connection,
    parent: ParentRef,
) -> Result<(Option<i64>, Vec<i64>), AppError> {
    let (entity, sql): (&'static str, &str) = match parent.kind {
        ParentKind::Request => (
            "request",
            "SELECT requested_by_user_id FROM requests WHERE id = ?1 AND deleted_at_utc IS NULL",
        ),
        ParentKind::Device => (
            "device",
            "SELECT NULL FROM devices WHERE id = ?1 AND deleted_at_utc IS NULL",
        ),
        ParentKind::Cartridge => (
            "cartridge",
            "SELECT NULL FROM cartridges WHERE id = ?1 AND deleted_at_utc IS NULL",
        ),
        // Чат решается в `authorize_im`, события заявок для него не нужны.
        ParentKind::ImDraft | ParentKind::ImMessage => return Ok((None, Vec::new())),
    };
    let found: Option<Option<i64>> = conn
        .query_row(sql, rusqlite::params![parent.id], |r| r.get(0))
        .optional()
        .map_err(map_rusqlite)?;
    let author = found.ok_or(AppError::NotFound {
        entity,
        id: parent.id,
    })?;
    let participants = if parent.kind == ParentKind::Request {
        trackly_infra::repos::repairs_sqlite::SqliteRepairRepository
            .participant_user_ids(conn, parent.id)?
    } else {
        Vec::new()
    };
    Ok((author, participants))
}

/// Pure decision step of `authorize`.
fn decide(
    parent: ParentRef,
    request_author: Option<i64>,
    participants: &[i64],
    caller: &Identity,
    intent: Intent,
) -> Result<Perms, AppError> {
    // Чат разбирает `authorize_im`; сюда он не попадает.
    if is_im(parent.kind) {
        return Err(AppError::Forbidden);
    }
    let staff = matches!(caller.role, Role::Admin | Role::Manager);
    let admin = matches!(caller.role, Role::Admin);
    let readable = if staff {
        true
    } else {
        match parent.kind {
            // Author or participant (D-20), in any request status (D-02).
            ParentKind::Request => {
                (request_author.is_some() && caller.user_id == request_author)
                    || caller.user_id.is_some_and(|u| participants.contains(&u))
            }
            ParentKind::Device => employee_can_read_device(caller, parent.kind, parent.id),
            // Cartridges are never visible to Employee.
            ParentKind::Cartridge => false,
            ParentKind::ImDraft | ParentKind::ImMessage => false,
        }
    };
    if !readable {
        return Err(AppError::Forbidden);
    }
    // Employee-author may attach to own request only (D-02/D-03).
    let can_attach = staff || parent.kind == ParentKind::Request;
    let perms = Perms {
        can_attach,
        can_delete_any: staff,
        can_manage_deleted: admin,
        readonly: !can_attach,
    };
    let allowed = match intent {
        Intent::Read => true,
        Intent::Attach => perms.can_attach,
        Intent::DeleteAny => perms.can_delete_any,
        Intent::ManageDeleted => perms.can_manage_deleted,
        Intent::DeleteOwn { uploaded_by } => uploaded_by.is_some() && uploaded_by == caller.user_id,
    };
    if allowed {
        Ok(perms)
    } else {
        Err(AppError::Forbidden)
    }
}
