//! `LinkBuildService` — сборки Trackly Link, каналы обновления и резолвер цели
//! (Phase 45, UPD-02..UPD-06).
//!
//! Все записи идут через единственного писателя; WS-событие уходит только
//! после успешного коммита. Загруженная сборка принимается лишь с действительной
//! подписью дескриптора по вшитым ключам (D-04): администратор свой ключ
//! добавить не может. Файл сборки хранится блобом по sha256 в каталоге
//! `link-builds` рядом с БД (D-11), имя файла пользователя на диск не попадает.
//!
//! Резолвер (D-14, D-15, D-12): назначение компьютера приоритетнее назначения
//! пользователя (`last_user_id`), иначе стабильный канал; пустой тестовый канал
//! отдаёт стабильную сборку; сравнения «новее/старее» нет, откат = назначение
//! прежней сборки. Наружу идёт только цель без имени канала (UPD-05).

use std::collections::{BTreeSet, HashMap};
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;

use rusqlite::{params, Connection, OptionalExtension};
use tempfile::NamedTempFile;
use thiserror::Error;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use trackly_core::error::AppError;
use trackly_core::primitives::clock::Clock;
use trackly_infra::db::{pools::ReaderPool, writer_worker::WriterHandle};
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::audit_log_sqlite::{AuditEntry, SqliteAuditLogRepository};

use crate::dto::link::{LinkBuildDto, LinkTestMemberDto};
use crate::dto::printer::WsEvent;
use crate::services::attachment_store::AttachmentStore;

/// Одновременных скачиваний сборки (Pitfall 9): сверх лимита HTTP отвечает 503.
const MAX_CONCURRENT_DOWNLOADS: usize = 8;

fn db<T>(r: rusqlite::Result<T>) -> Result<T, AppError> {
    r.map_err(map_rusqlite)
}

fn internal(e: tokio::task::JoinError) -> AppError {
    AppError::Internal {
        source_chain: format!("spawn_blocking: {e}"),
    }
}

fn io_internal(what: &str, e: std::io::Error) -> AppError {
    AppError::Internal {
        source_chain: format!("{what}: {e}"),
    }
}

// ---------------------------------------------------------------------------
// Типы
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Test,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Test => "test",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "stable" => Some(Channel::Stable),
            "test" => Some(Channel::Test),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SubjectKind {
    Device,
    User,
}

impl SubjectKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SubjectKind::Device => "device",
            SubjectKind::User => "user",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "device" => Some(SubjectKind::Device),
            "user" => Some(SubjectKind::User),
            _ => None,
        }
    }
}

/// Чем определён канал устройства.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignSource {
    Device,
    User,
}

/// Состояние каналов: какая сборка назначена каждому.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChannelState {
    pub stable: Option<i64>,
    pub test: Option<i64>,
}

/// Строка сборки (внутренняя, не сериализуется).
#[derive(Clone, Debug)]
pub struct BuildRow {
    pub id: i64,
    pub version: String,
    pub sha256: String,
    pub size: i64,
    pub file_name: String,
    pub descriptor: String,
    pub signature: String,
}

/// Результат резолвера. НЕ реализует `Serialize`: наружу идёт только
/// `UpdateTarget` без канала (UPD-05, T-45-22).
#[derive(Clone, Debug)]
pub struct ResolvedTarget {
    pub build: BuildRow,
    pub channel: Channel,
    /// `None` — назначения нет, канал стабильный по умолчанию.
    pub channel_source: Option<AssignSource>,
}

/// Результат резолвера для строки списка компьютеров (только админский DTO).
#[derive(Clone, Debug)]
pub struct DeviceTargetInfo {
    pub channel: Channel,
    pub source: Option<AssignSource>,
    pub version: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AddBuildOutcome {
    pub build: LinkBuildDto,
    pub created: bool,
    /// Версия уже была загружена с другим содержимым: установщик заменён на месте.
    pub replaced: bool,
    /// Устройства, которым резолвер отдаёт заменённую сборку (им уходит update_hint).
    pub affected_device_ids: Vec<String>,
}

/// Итог записи сборки в задании писателя.
enum Stored {
    Created(i64),
    Same(i64),
    Replaced {
        id: i64,
        /// Прежний sha256, если на его блоб больше не ссылается ни одна сборка.
        affected: Vec<String>,
    },
}

/// Устройства, чей результат резолвера изменило действие.
#[derive(Clone, Debug, Default)]
pub struct AssignOutcome {
    pub affected_device_ids: Vec<String>,
}

#[derive(Debug, Error)]
pub enum BuildError {
    #[error("подпись дескриптора недействительна")]
    BadSignature,
    #[error("дескриптор сборки некорректен")]
    BadDescriptor,
    #[error("версия должна иметь вид X.Y.Z")]
    BadVersion,
    #[error("размер или хэш файла не совпадают с дескриптором")]
    HashMismatch,
    #[error("файл не является исполняемым файлом Windows")]
    NotPe,
    #[error("файл слишком большой")]
    TooLarge,
    #[error("внутренняя ошибка: {0:?}")]
    Internal(AppError),
}

impl From<AppError> for BuildError {
    fn from(e: AppError) -> Self {
        Self::Internal(e)
    }
}

// ---------------------------------------------------------------------------
// Чистые функции
// ---------------------------------------------------------------------------

/// D-14: компьютер приоритетнее пользователя, иначе стабильный.
pub fn resolve_channel(
    device_assignment: Option<Channel>,
    user_assignment: Option<Channel>,
) -> Channel {
    device_assignment
        .or(user_assignment)
        .unwrap_or(Channel::Stable)
}

/// D-15: тестовый канал без сборки отдаёт стабильную сборку. Сравнения версий нет (D-12).
pub fn resolve_build(channel: Channel, state: &ChannelState) -> Option<i64> {
    match channel {
        Channel::Stable => state.stable,
        Channel::Test => state.test.or(state.stable),
    }
}

/// Заголовок PE-файла: первые два байта «MZ».
pub(crate) fn is_pe_header(head: &[u8]) -> bool {
    head.len() >= 2 && &head[..2] == b"MZ"
}

fn version_key(v: &str) -> (u64, u64, u64) {
    let mut it = v.split('.').map(|p| p.parse::<u64>().unwrap_or(u64::MAX));
    (
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
    )
}

// ---------------------------------------------------------------------------
// Чтение состояния
// ---------------------------------------------------------------------------

fn load_state(conn: &Connection) -> Result<ChannelState, AppError> {
    let mut st = ChannelState::default();
    let mut q = db(conn.prepare("SELECT channel, build_id FROM link_channel_state"))?;
    let rows = db(q.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?))
    }))?;
    for row in rows {
        let (ch, id) = db(row)?;
        match Channel::parse(&ch) {
            Some(Channel::Stable) => st.stable = id,
            Some(Channel::Test) => st.test = id,
            None => {}
        }
    }
    Ok(st)
}

fn load_assignments(
    conn: &Connection,
) -> Result<HashMap<(SubjectKind, String), Channel>, AppError> {
    let mut out = HashMap::new();
    let mut q = db(conn.prepare("SELECT kind, subject_id, channel FROM link_channel_assignments"))?;
    let rows = db(q.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    }))?;
    for row in rows {
        let (k, s, c) = db(row)?;
        if let (Some(k), Some(c)) = (SubjectKind::parse(&k), Channel::parse(&c)) {
            out.insert((k, s), c);
        }
    }
    Ok(out)
}

/// Канал, источник назначения и id сборки.
type Resolution = (Channel, Option<AssignSource>, Option<i64>);

/// Результат резолвера для всех устройств одним проходом: канал, источник, id сборки.
fn snapshot(conn: &Connection) -> Result<HashMap<String, Resolution>, AppError> {
    let state = load_state(conn)?;
    let asg = load_assignments(conn)?;
    let mut q = db(conn.prepare("SELECT device_id, last_user_id FROM link_devices"))?;
    let rows = db(q.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?))
    }))?;
    let mut out = HashMap::new();
    for row in rows {
        let (device_id, last_user) = db(row)?;
        out.insert(
            device_id.clone(),
            resolve_for(&state, &asg, &device_id, last_user),
        );
    }
    Ok(out)
}

fn resolve_for(
    state: &ChannelState,
    asg: &HashMap<(SubjectKind, String), Channel>,
    device_id: &str,
    last_user: Option<i64>,
) -> Resolution {
    let dev = asg
        .get(&(SubjectKind::Device, device_id.to_string()))
        .copied();
    let usr = last_user.and_then(|u| asg.get(&(SubjectKind::User, u.to_string())).copied());
    let channel = resolve_channel(dev, usr);
    let source = if dev.is_some() {
        Some(AssignSource::Device)
    } else if usr.is_some() {
        Some(AssignSource::User)
    } else {
        None
    };
    (channel, source, resolve_build(channel, state))
}

fn affected_between(
    before: &HashMap<String, Resolution>,
    after: &HashMap<String, Resolution>,
) -> Vec<String> {
    let mut set = BTreeSet::new();
    for (id, a) in after {
        match before.get(id) {
            Some(b) if b.2 == a.2 => {}
            _ => {
                set.insert(id.clone());
            }
        }
    }
    set.into_iter().collect()
}

fn build_row(conn: &Connection, id: i64) -> Result<Option<BuildRow>, AppError> {
    db(conn
        .query_row(
            "SELECT id, version, sha256, size, file_name, descriptor, signature \
               FROM link_builds WHERE id = ?1",
            [id],
            |r| {
                Ok(BuildRow {
                    id: r.get(0)?,
                    version: r.get(1)?,
                    sha256: r.get(2)?,
                    size: r.get(3)?,
                    file_name: r.get(4)?,
                    descriptor: r.get(5)?,
                    signature: r.get(6)?,
                })
            },
        )
        .optional())
}

fn build_dtos(conn: &Connection, only_id: Option<i64>) -> Result<Vec<LinkBuildDto>, AppError> {
    let state = load_state(conn)?;
    let mut st = db(conn.prepare(
        "SELECT b.id, b.version, b.sha256, b.size, b.file_name, b.uploaded_at_utc, u.full_name \
           FROM link_builds b LEFT JOIN users u ON u.id = b.uploaded_by_user_id \
          WHERE (?1 IS NULL OR b.id = ?1)",
    ))?;
    let rows = db(st.query_map([only_id], |r| {
        let id: i64 = r.get(0)?;
        Ok(LinkBuildDto {
            id,
            version: r.get(1)?,
            sha256: r.get(2)?,
            size: r.get(3)?,
            file_name: r.get(4)?,
            uploaded_at: r.get(5)?,
            uploaded_by_name: r.get(6)?,
            is_stable: state.stable == Some(id),
            is_test: state.test == Some(id),
        })
    }))?;
    let mut v = db(rows.collect::<rusqlite::Result<Vec<_>>>())?;
    v.sort_by(|a, b| version_key(&b.version).cmp(&version_key(&a.version)));
    Ok(v)
}

fn ensure_device(conn: &Connection, device_id: &str) -> Result<(), AppError> {
    let ok: Option<i64> = db(conn
        .query_row(
            "SELECT 1 FROM link_devices WHERE device_id = ?1",
            [device_id],
            |r| r.get(0),
        )
        .optional())?;
    if ok.is_none() {
        return Err(AppError::NotFound {
            entity: "link_device",
            id: 0,
        });
    }
    Ok(())
}

/// Каноническая форма идентификатора участника: пользователь — десятичное
/// число без ведущих нулей и знака (так его ищет резолвер: `u.to_string()`),
/// компьютер — строка без пробелов по краям.
fn canonical_subject_id(kind: SubjectKind, subject_id: &str) -> Result<String, AppError> {
    match kind {
        SubjectKind::Device => Ok(subject_id.trim().to_string()),
        SubjectKind::User => {
            let uid: i64 = subject_id
                .trim()
                .parse()
                .map_err(|_| AppError::Validation {
                    field: "subjectId".into(),
                    message: "некорректный идентификатор пользователя".into(),
                })?;
            Ok(uid.to_string())
        }
    }
}

/// Проверяет существование участника и возвращает его КАНОНИЧЕСКИЙ id: именно
/// его нужно писать в назначения и удалять оттуда.
fn ensure_subject(
    conn: &Connection,
    kind: SubjectKind,
    subject_id: &str,
) -> Result<String, AppError> {
    let canon = canonical_subject_id(kind, subject_id)?;
    match kind {
        SubjectKind::Device => ensure_device(conn, &canon)?,
        SubjectKind::User => {
            let uid: i64 = canon.parse().unwrap_or_default();
            let ok: Option<i64> = db(conn
                .query_row("SELECT 1 FROM users WHERE id = ?1", [uid], |r| r.get(0))
                .optional())?;
            if ok.is_none() {
                return Err(AppError::NotFound {
                    entity: "user",
                    id: uid,
                });
            }
        }
    }
    Ok(canon)
}

// ---------------------------------------------------------------------------
// Сервис
// ---------------------------------------------------------------------------

pub struct LinkBuildService {
    writer: Arc<WriterHandle>,
    readers: Arc<ReaderPool>,
    clock: Arc<dyn Clock + Send + Sync>,
    store: Arc<AttachmentStore>,
    keys: Vec<String>,
    downloads: Arc<Semaphore>,
    ws_tx: Option<Arc<tokio::sync::broadcast::Sender<WsEvent>>>,
}

impl LinkBuildService {
    pub fn new(
        writer: Arc<WriterHandle>,
        readers: Arc<ReaderPool>,
        clock: Arc<dyn Clock + Send + Sync>,
        store: Arc<AttachmentStore>,
        keys: Vec<String>,
    ) -> Self {
        Self {
            writer,
            readers,
            clock,
            store,
            keys,
            downloads: Arc::new(Semaphore::new(MAX_CONCURRENT_DOWNLOADS)),
            ws_tx: None,
        }
    }

    /// Хранилище в каталоге `root`, ключи — вшитый список (D-04).
    pub fn for_dir(
        writer: Arc<WriterHandle>,
        readers: Arc<ReaderPool>,
        clock: Arc<dyn Clock + Send + Sync>,
        root: PathBuf,
    ) -> Self {
        let keys = link_proto::update::UPDATE_PUBLIC_KEYS
            .iter()
            .map(|k| (*k).to_string())
            .collect();
        Self::new(
            writer,
            readers,
            clock,
            Arc::new(AttachmentStore::new_for_link_builds(root)),
            keys,
        )
    }

    /// Подмена списка ключей (только для тестов).
    pub fn with_keys(mut self, keys: Vec<String>) -> Self {
        self.keys = keys;
        self
    }

    pub fn with_ws_tx(mut self, ws_tx: Arc<tokio::sync::broadcast::Sender<WsEvent>>) -> Self {
        self.ws_tx = Some(ws_tx);
        self
    }

    /// `WsEvent::LinkChanged`; только после успешного коммита и вне замыкания писателя.
    fn broadcast_link_changed(&self, op: &'static str) {
        let Some(tx) = &self.ws_tx else {
            return;
        };
        tracing::debug!(op, "link_changed");
        let _ = tx.send(WsEvent::LinkChanged {});
    }

    async fn read<T, F>(&self, f: F) -> Result<T, AppError>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T, AppError> + Send + 'static,
    {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            f(&conn)
        })
        .await
        .map_err(internal)?
    }

    /// Временный файл для загрузки (на той же ФС, что и каталог сборок).
    pub fn begin_staging(&self) -> std::io::Result<NamedTempFile> {
        self.store.begin_staging()
    }

    /// Путь блоба сборки; формируется только из проверенного sha256.
    pub fn blob_path_for(&self, build: &BuildRow) -> Result<PathBuf, AppError> {
        self.store.blob_path(&build.sha256)
    }

    /// Слот скачивания; `None` — HTTP отвечает 503 + Retry-After (Pitfall 9).
    pub fn try_acquire_download(&self) -> Option<OwnedSemaphorePermit> {
        self.downloads.clone().try_acquire_owned().ok()
    }

    // ----- загрузка --------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub async fn add_build(
        &self,
        staged: NamedTempFile,
        size: u64,
        sha256: String,
        descriptor: Vec<u8>,
        signature: String,
        file_name_hint: String,
        uploaded_by: Option<i64>,
    ) -> Result<AddBuildOutcome, BuildError> {
        // (1) подпись дескриптора по вшитым ключам (D-04)
        let key_refs: Vec<&str> = self.keys.iter().map(String::as_str).collect();
        if link_proto::update::verify_descriptor(&key_refs, &descriptor, &signature).is_err() {
            return Err(BuildError::BadSignature);
        }
        // (2) разбор дескриптора и версия X.Y.Z (D-13)
        let desc = link_proto::update::parse_descriptor(&descriptor)
            .map_err(|_| BuildError::BadDescriptor)?;
        if !link_proto::update::is_valid_version(&desc.version) {
            return Err(BuildError::BadVersion);
        }
        // (3) размер и хэш
        if size > link_proto::update::MAX_INSTALLER_BYTES {
            return Err(BuildError::TooLarge);
        }
        if size != desc.size || sha256 != desc.sha256 {
            return Err(BuildError::HashMismatch);
        }
        // (4) фактический размер файла и заголовок PE
        let flush = self.store.clone();
        let staged = tokio::task::spawn_blocking(move || -> Result<NamedTempFile, BuildError> {
            let meta = staged
                .as_file()
                .metadata()
                .map_err(|e| BuildError::Internal(io_internal("staged metadata", e)))?;
            if meta.len() != size {
                return Err(BuildError::HashMismatch);
            }
            let mut head = [0u8; 2];
            let mut f = staged
                .reopen()
                .map_err(|e| BuildError::Internal(io_internal("staged reopen", e)))?;
            let n = f
                .read(&mut head)
                .map_err(|e| BuildError::Internal(io_internal("staged read", e)))?;
            if !is_pe_header(&head[..n]) {
                return Err(BuildError::NotPe);
            }
            // Сброс на диск до писателя (55.4, T-55.4-12): внутри - только переименование.
            flush.sync_staged(&staged).map_err(BuildError::Internal)?;
            Ok(staged)
        })
        .await
        .map_err(|e| BuildError::Internal(internal(e)))??;

        // (5)+(6) идемпотентность или замена (та же версия, другой sha), запись блоба
        // и строки в одном задании писателя
        let now = self.clock.unix_seconds();
        let store = self.store.clone();
        let version = desc.version.clone();
        let sha = desc.sha256.clone();
        let file_name = std::path::Path::new(&desc.file)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| file_name_hint.clone());
        let descriptor_text =
            String::from_utf8(descriptor).map_err(|_| BuildError::BadDescriptor)?;
        let stored = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                let existing: Option<(i64, String)> = db(tx
                    .query_row(
                        "SELECT id, sha256 FROM link_builds WHERE version = ?1",
                        [&version],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional())?;
                if let Some((id, old_sha)) = existing {
                    // Та же версия и тот же sha: блоб мог пропасть с диска (перенос БД
                    // без каталога, ручная чистка) — повторная загрузка его
                    // восстанавливает; при живом файле commit_staged ничего не меняет.
                    store.commit_staged(staged, &sha)?;
                    if old_sha == sha {
                        return Ok(Stored::Same(id));
                    }
                    // Та же версия, другое содержимое: пересборка под тем же номером.
                    // Установщик заменяется на месте, id сохраняется — назначения
                    // каналов и закрепления компьютеров продолжают указывать на сборку.
                    db(tx.execute(
                        "UPDATE link_builds SET sha256 = ?1, size = ?2, file_name = ?3, \
                            descriptor = ?4, signature = ?5, uploaded_at_utc = ?6, \
                            uploaded_by_user_id = ?7 \
                          WHERE id = ?8",
                        params![
                            sha,
                            size as i64,
                            file_name,
                            descriptor_text,
                            signature.trim(),
                            now,
                            uploaded_by,
                            id
                        ],
                    ))?;
                    let still_used: i64 = db(tx.query_row(
                        "SELECT COUNT(*) FROM link_builds WHERE sha256 = ?1",
                        [&old_sha],
                        |r| r.get(0),
                    ))?;
                    let mut affected: Vec<String> = snapshot(&tx)?
                        .into_iter()
                        .filter(|(_, r)| r.2 == Some(id))
                        .map(|(d, _)| d)
                        .collect();
                    affected.sort();
                    db(tx.commit())?;
                    if still_used == 0 {
                        // Прежний установщик не хранится. Удаляем в том же задании писателя
                        // после коммита (как `delete_build`): одновременная загрузка прежнего
                        // файла не останется без блоба, а неудача оставит лишь лишний файл.
                        if let Err(e) = store.remove_blob(&old_sha) {
                            tracing::warn!("прежний установщик Link не удалён: {e:?}");
                        }
                    }
                    return Ok(Stored::Replaced { id, affected });
                }
                store.commit_staged(staged, &sha)?;
                db(tx.execute(
                    "INSERT INTO link_builds (version, sha256, size, file_name, descriptor, \
                        signature, uploaded_at_utc, uploaded_by_user_id) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        version,
                        sha,
                        size as i64,
                        file_name,
                        descriptor_text,
                        signature.trim(),
                        now,
                        uploaded_by
                    ],
                ))?;
                let id = tx.last_insert_rowid();
                db(tx.commit())?;
                Ok(Stored::Created(id))
            })
            .await?;
        let (id, created, replaced, affected_device_ids) = match stored {
            Stored::Created(id) => (id, true, false, Vec::new()),
            Stored::Same(id) => (id, false, false, Vec::new()),
            Stored::Replaced { id, affected } => (id, false, true, affected),
        };
        if created {
            self.broadcast_link_changed("build_upload");
        } else if replaced {
            self.broadcast_link_changed("build_replace");
        }
        let build = self
            .read(move |conn| Ok(build_dtos(conn, Some(id))?.into_iter().next()))
            .await?
            .ok_or(BuildError::Internal(AppError::NotFound {
                entity: "link_build",
                id,
            }))?;
        Ok(AddBuildOutcome {
            build,
            created,
            replaced,
            affected_device_ids,
        })
    }

    /// Удаление ненужной сборки (55.4 D-09, D-10): только пока она не назначена ни одному
    /// каналу, проверка и удаление в одной транзакции. Возвращает версию удалённой.
    ///
    /// Файл убирается в том же задании писателя сразу после коммита: одновременная загрузка
    /// такого же установщика встаёт в очередь и не останется без файла.
    /// Кто и какую сборку удалил, остаётся в журнале (T-55.4-23).
    pub async fn delete_build(&self, id: i64, actor: Option<i64>) -> Result<String, AppError> {
        let store = self.store.clone();
        let now = self.clock.unix_seconds();
        let version = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                let build = build_row(&tx, id)?.ok_or(AppError::NotFound {
                    entity: "link_build",
                    id,
                })?;
                let state = load_state(&tx)?;
                let channel = if state.stable == Some(id) {
                    Some("стабильному")
                } else if state.test == Some(id) {
                    Some("тестовому")
                } else {
                    None
                };
                if let Some(channel) = channel {
                    return Err(AppError::Validation {
                        field: "buildId".to_string(),
                        message: format!(
                            "Сборка {} назначена {channel} каналу. Сначала назначьте ему другую.",
                            build.version
                        ),
                    });
                }
                let (uploaded_by, uploaded_at): (Option<i64>, i64) = db(tx.query_row(
                    "SELECT uploaded_by_user_id, uploaded_at_utc FROM link_builds WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                ))?;
                SqliteAuditLogRepository.insert(
                    &tx,
                    AuditEntry {
                        entity_type: "link_build",
                        entity_id: id,
                        action: "delete",
                        user_id: actor,
                        before_json: Some(
                            serde_json::json!({
                                "version": build.version,
                                "sha256": build.sha256,
                                "uploaded_by_user_id": uploaded_by,
                                "uploaded_at_utc": uploaded_at,
                            })
                            .to_string(),
                        ),
                        after_json: None,
                        payload_json: None,
                        created_at_utc: now,
                    },
                )?;
                db(tx.execute("DELETE FROM link_builds WHERE id = ?1", [id]))?;
                let still_used: i64 = db(tx.query_row(
                    "SELECT COUNT(*) FROM link_builds WHERE sha256 = ?1",
                    [&build.sha256],
                    |r| r.get(0),
                ))?;
                db(tx.commit())?;
                if still_used == 0 {
                    // Неудача оставляет лишь осиротевший файл, а не битую запись.
                    if let Err(e) = store.remove_blob(&build.sha256) {
                        tracing::warn!("установщик удалённой сборки Link не удалён: {e:?}");
                    }
                }
                Ok(build.version)
            })
            .await?;
        self.broadcast_link_changed("build_delete");
        Ok(version)
    }

    /// Сборка для скачивания администратором (D-18): по id, а при `None` текущая
    /// стабильная. `None` в ответе — сборки нет.
    pub async fn build_for_download(
        &self,
        build_id: Option<i64>,
    ) -> Result<Option<BuildRow>, AppError> {
        self.read(move |conn| {
            let id = match build_id {
                Some(id) => id,
                None => match load_state(conn)?.stable {
                    Some(id) => id,
                    None => return Ok(None),
                },
            };
            build_row(conn, id)
        })
        .await
    }

    pub async fn list_builds(&self) -> Result<Vec<LinkBuildDto>, AppError> {
        self.read(|conn| build_dtos(conn, None)).await
    }

    // ----- каналы ----------------------------------------------------------

    /// Назначает сборку каналу (или снимает при `None`). Откат (D-12) — назначение
    /// любой сборки, в том числе более старой, без дополнительных условий.
    pub async fn assign_channel(
        &self,
        channel: Channel,
        build_id: Option<i64>,
        caller: Option<i64>,
    ) -> Result<AssignOutcome, AppError> {
        let now = self.clock.unix_seconds();
        let out = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                if let Some(id) = build_id {
                    if build_row(&tx, id)?.is_none() {
                        return Err(AppError::NotFound {
                            entity: "link_build",
                            id,
                        });
                    }
                }
                let before = snapshot(&tx)?;
                db(tx.execute(
                    "UPDATE link_channel_state SET build_id = ?1, assigned_at_utc = ?2, \
                        assigned_by_user_id = ?3 WHERE channel = ?4",
                    params![build_id, now, caller, channel.as_str()],
                ))?;
                let after = snapshot(&tx)?;
                db(tx.commit())?;
                Ok(AssignOutcome {
                    affected_device_ids: affected_between(&before, &after),
                })
            })
            .await?;
        self.broadcast_link_changed("assign_channel");
        Ok(out)
    }

    // ----- состав тестового канала -----------------------------------------

    pub async fn members_list(&self) -> Result<Vec<LinkTestMemberDto>, AppError> {
        self.read(|conn| {
            let mut st = db(conn.prepare(
                "SELECT a.kind, a.subject_id, a.added_at_utc, \
                        CASE a.kind WHEN 'user' THEN u.full_name ELSE d.hostname END, \
                        CASE a.kind WHEN 'user' THEN u.login ELSE lu.full_name END \
                   FROM link_channel_assignments a \
                   LEFT JOIN users u ON a.kind = 'user' AND CAST(u.id AS TEXT) = a.subject_id \
                   LEFT JOIN link_devices d ON a.kind = 'device' AND d.device_id = a.subject_id \
                   LEFT JOIN users lu ON lu.id = d.last_user_id \
                  WHERE a.channel = 'test' \
                  ORDER BY a.kind, a.added_at_utc, a.subject_id",
            ))?;
            let rows = db(st.query_map([], |r| {
                let subject_id: String = r.get(1)?;
                Ok(LinkTestMemberDto {
                    kind: r.get(0)?,
                    display_name: r
                        .get::<_, Option<String>>(3)?
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| subject_id.clone()),
                    subject_id,
                    secondary: r.get(4)?,
                    added_at: r.get(2)?,
                })
            }))?;
            db(rows.collect::<rusqlite::Result<Vec<_>>>())
        })
        .await
    }

    pub async fn member_add(
        &self,
        kind: SubjectKind,
        subject_id: &str,
        caller: Option<i64>,
    ) -> Result<AssignOutcome, AppError> {
        let now = self.clock.unix_seconds();
        let sid = subject_id.to_string();
        let out = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                let sid = ensure_subject(&tx, kind, &sid)?;
                let before = snapshot(&tx)?;
                // Идемпотентно: у уже тестового участника дата добавления не меняется;
                // закреплённый за стабильным компьютер переводится в тест.
                db(tx.execute(
                    "INSERT INTO link_channel_assignments \
                        (kind, subject_id, channel, added_at_utc, added_by_user_id) \
                     VALUES (?1, ?2, 'test', ?3, ?4) \
                     ON CONFLICT (kind, subject_id) DO UPDATE SET channel = 'test', \
                        added_at_utc = excluded.added_at_utc, \
                        added_by_user_id = excluded.added_by_user_id \
                      WHERE link_channel_assignments.channel <> 'test'",
                    params![kind.as_str(), sid, now, caller],
                ))?;
                let after = snapshot(&tx)?;
                db(tx.commit())?;
                Ok(AssignOutcome {
                    affected_device_ids: affected_between(&before, &after),
                })
            })
            .await?;
        self.broadcast_link_changed("member_add");
        Ok(out)
    }

    pub async fn member_remove(
        &self,
        kind: SubjectKind,
        subject_id: &str,
    ) -> Result<AssignOutcome, AppError> {
        let sid = canonical_subject_id(kind, subject_id)
            .unwrap_or_else(|_| subject_id.trim().to_string());
        let out = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                let before = snapshot(&tx)?;
                db(tx.execute(
                    "DELETE FROM link_channel_assignments \
                      WHERE kind = ?1 AND subject_id = ?2 AND channel = 'test'",
                    params![kind.as_str(), sid],
                ))?;
                let after = snapshot(&tx)?;
                db(tx.commit())?;
                Ok(AssignOutcome {
                    affected_device_ids: affected_between(&before, &after),
                })
            })
            .await?;
        self.broadcast_link_changed("member_remove");
        Ok(out)
    }

    /// D-24: закрепить компьютер за стабильным каналом. Заменяет его тестовое
    /// членство (одно назначение на компьютер). Повтор идемпотентен.
    pub async fn device_pin_stable(
        &self,
        device_id: &str,
        caller: Option<i64>,
    ) -> Result<AssignOutcome, AppError> {
        let now = self.clock.unix_seconds();
        let did = device_id.to_string();
        let out = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                ensure_device(&tx, &did)?;
                let before = snapshot(&tx)?;
                db(tx.execute(
                    "INSERT INTO link_channel_assignments \
                        (kind, subject_id, channel, added_at_utc, added_by_user_id) \
                     VALUES ('device', ?1, 'stable', ?2, ?3) \
                     ON CONFLICT (kind, subject_id) DO UPDATE SET channel = 'stable', \
                        added_at_utc = excluded.added_at_utc, \
                        added_by_user_id = excluded.added_by_user_id \
                      WHERE link_channel_assignments.channel <> 'stable'",
                    params![did, now, caller],
                ))?;
                let after = snapshot(&tx)?;
                db(tx.commit())?;
                Ok(AssignOutcome {
                    affected_device_ids: affected_between(&before, &after),
                })
            })
            .await?;
        self.broadcast_link_changed("device_pin_stable");
        Ok(out)
    }

    /// Снять закрепление; тестовое членство не затрагивается. Повтор идемпотентен.
    pub async fn device_unpin_stable(&self, device_id: &str) -> Result<AssignOutcome, AppError> {
        let did = device_id.to_string();
        let out = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                let before = snapshot(&tx)?;
                db(tx.execute(
                    "DELETE FROM link_channel_assignments \
                      WHERE kind = 'device' AND subject_id = ?1 AND channel = 'stable'",
                    params![did],
                ))?;
                let after = snapshot(&tx)?;
                db(tx.commit())?;
                Ok(AssignOutcome {
                    affected_device_ids: affected_between(&before, &after),
                })
            })
            .await?;
        self.broadcast_link_changed("device_unpin_stable");
        Ok(out)
    }

    // ----- резолвер --------------------------------------------------------

    /// Назначенная устройству сборка. `None` — стабильная сборка ещё не назначена.
    pub async fn resolve_target(
        &self,
        device_id: &str,
    ) -> Result<Option<ResolvedTarget>, AppError> {
        let did = device_id.to_string();
        self.read(move |conn| {
            let state = load_state(conn)?;
            let asg = load_assignments(conn)?;
            let last_user: Option<i64> = db(conn
                .query_row(
                    "SELECT last_user_id FROM link_devices WHERE device_id = ?1",
                    [&did],
                    |r| r.get(0),
                )
                .optional())?
            .flatten();
            let (channel, source, build_id) = resolve_for(&state, &asg, &did, last_user);
            let Some(id) = build_id else {
                return Ok(None);
            };
            Ok(build_row(conn, id)?.map(|build| ResolvedTarget {
                build,
                channel,
                channel_source: source,
            }))
        })
        .await
    }

    /// Резолвер для списка компьютеров одним проходом: device_id -> (канал, id сборки).
    pub async fn resolve_many(
        &self,
        device_ids: &[String],
    ) -> Result<HashMap<String, (Channel, Option<i64>)>, AppError> {
        let ids: Vec<String> = device_ids.to_vec();
        self.read(move |conn| {
            let snap = snapshot(conn)?;
            Ok(ids
                .into_iter()
                .filter_map(|id| snap.get(&id).map(|s| (id, (s.0, s.2))))
                .collect())
        })
        .await
    }

    /// Канал, источник и целевая версия всех устройств одним проходом (без N+1).
    pub async fn resolve_many_info(&self) -> Result<HashMap<String, DeviceTargetInfo>, AppError> {
        self.read(|conn| {
            let snap = snapshot(conn)?;
            let mut versions: HashMap<i64, String> = HashMap::new();
            let mut st = db(conn.prepare("SELECT id, version FROM link_builds"))?;
            let rows = db(st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))))?;
            for row in rows {
                let (id, v) = db(row)?;
                versions.insert(id, v);
            }
            Ok(snap
                .into_iter()
                .map(|(id, (channel, source, build))| {
                    (
                        id,
                        DeviceTargetInfo {
                            channel,
                            source,
                            version: build.and_then(|b| versions.get(&b).cloned()),
                        },
                    )
                })
                .collect())
        })
        .await
    }

    /// Версия, о которой сообщил клиент при проверке; мусор игнорируется без ошибки.
    pub async fn record_check(
        &self,
        device_id: &str,
        current_version: &str,
    ) -> Result<(), AppError> {
        if !link_proto::update::is_valid_version(current_version) {
            return Ok(());
        }
        let did = device_id.to_string();
        let ver = current_version.to_string();
        let now = self.clock.unix_seconds();
        let changed = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                let changed = db(tx.execute(
                    "UPDATE link_devices SET client_version = ?1 \
                      WHERE device_id = ?2 AND (client_version IS NULL OR client_version <> ?1)",
                    params![ver, did],
                ))?;
                // Время последней проверки пишется всегда; события от одного
                // только времени нет.
                db(tx.execute(
                    "UPDATE link_devices SET last_check_utc = ?1 WHERE device_id = ?2",
                    params![now, did],
                ))?;
                db(tx.commit())?;
                Ok(changed)
            })
            .await?;
        if changed > 0 {
            self.broadcast_link_changed("record_check");
        }
        Ok(())
    }

    /// D-09/D-10: принять отчёт клиента о состоянии обновления. `device_id`
    /// берётся из проверки заголовков, а не из кадра. Пишет только при
    /// изменении; событие не шлёт (сжимает вызывающий). `Ok(false)` — ничего
    /// не изменилось или устройства нет.
    pub async fn record_client_state(
        &self,
        device_id: &str,
        version: &str,
        state: Option<&str>,
        reason: Option<&str>,
        build: Option<&str>,
    ) -> Result<bool, AppError> {
        use link_proto::update::{is_valid_update_reason, is_valid_update_state, is_valid_version};
        let bad = |field: &str, message: &str| AppError::Validation {
            field: field.into(),
            message: message.into(),
        };
        if !is_valid_version(version) {
            return Err(bad("version", "некорректная версия"));
        }
        if let Some(st) = state {
            if !is_valid_update_state(st) {
                return Err(bad("state", "недопустимое состояние обновления"));
            }
        }
        if let Some(r) = reason {
            if state != Some("error") || !is_valid_update_reason(r) {
                return Err(bad("reason", "недопустимая причина ошибки"));
            }
        }
        if let Some(b) = build {
            if !is_valid_version(b) {
                return Err(bad("build", "некорректный номер сборки"));
            }
        }
        // Без состояния отчёт очищает состояние, причину и сборку.
        let (state, reason, build) = match state {
            Some(_) => (state, reason, build),
            None => (None, None, None),
        };
        let now = self.clock.unix_seconds();
        let (did, ver) = (device_id.to_string(), version.to_string());
        let (state, reason, build) = (
            state.map(str::to_string),
            reason.map(str::to_string),
            build.map(str::to_string),
        );
        let changed = self
            .writer
            .execute(move |conn| {
                db(conn.execute(
                    "UPDATE link_devices SET \
                        update_state_at_utc = CASE \
                            WHEN ?3 IS NULL THEN NULL \
                            WHEN update_state IS NOT ?3 OR update_reason IS NOT ?4 \
                                 OR update_build IS NOT ?5 THEN ?6 \
                            ELSE update_state_at_utc END, \
                        client_version = ?2, update_state = ?3, \
                        update_reason = ?4, update_build = ?5 \
                      WHERE device_id = ?1 AND (client_version IS NOT ?2 \
                        OR update_state IS NOT ?3 OR update_reason IS NOT ?4 \
                        OR update_build IS NOT ?5)",
                    params![did, ver, state, reason, build, now],
                ))
            })
            .await?;
        Ok(changed > 0)
    }

    /// D-06: поставить отметку «обновить сразу» существующим устройствам.
    pub async fn mark_update_now(&self, device_ids: &[String]) -> Result<usize, AppError> {
        let now = self.clock.unix_seconds();
        let ids = device_ids.to_vec();
        let n = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                let mut total = 0usize;
                for id in &ids {
                    total += db(tx.execute(
                        "UPDATE link_devices SET update_now_at_utc = ?1 WHERE device_id = ?2",
                        params![now, id],
                    ))?;
                }
                db(tx.commit())?;
                Ok(total)
            })
            .await?;
        if n > 0 {
            self.broadcast_link_changed("mark_update_now");
        }
        Ok(n)
    }

    /// Снять отметку (устройство получило кадр). Событие сжимает вызывающий.
    pub async fn clear_update_now(&self, device_id: &str) -> Result<bool, AppError> {
        let did = device_id.to_string();
        let changed = self
            .writer
            .execute(move |conn| {
                db(conn.execute(
                    "UPDATE link_devices SET update_now_at_utc = NULL \
                      WHERE device_id = ?1 AND update_now_at_utc IS NOT NULL",
                    [&did],
                ))
            })
            .await?;
        Ok(changed > 0)
    }

    /// Прочитать отметку без побочных эффектов.
    pub async fn has_update_now_mark(&self, device_id: &str) -> Result<bool, AppError> {
        let did = device_id.to_string();
        self.read(move |conn| {
            let at: Option<Option<i64>> = db(conn
                .query_row(
                    "SELECT update_now_at_utc FROM link_devices WHERE device_id = ?1",
                    [&did],
                    |r| r.get(0),
                )
                .optional())?;
            Ok(at.flatten().is_some())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pe_header() {
        assert!(is_pe_header(b"MZ\x90\x00"));
        assert!(is_pe_header(b"MZ"));
        assert!(!is_pe_header(b"PK\x03\x04"));
        assert!(!is_pe_header(b""));
        assert!(!is_pe_header(b"M"));
    }

    #[test]
    fn channel_priority() {
        use Channel::{Stable, Test};
        assert_eq!(resolve_channel(None, None), Stable);
        assert_eq!(resolve_channel(None, Some(Test)), Test);
        assert_eq!(resolve_channel(Some(Test), Some(Stable)), Test);
        assert_eq!(resolve_channel(Some(Stable), Some(Test)), Stable);
    }

    #[test]
    fn empty_test_channel_falls_back_to_stable() {
        let st = ChannelState {
            stable: Some(1),
            test: None,
        };
        assert_eq!(resolve_build(Channel::Test, &st), Some(1));
        let st = ChannelState {
            stable: Some(1),
            test: Some(2),
        };
        assert_eq!(resolve_build(Channel::Test, &st), Some(2));
        assert_eq!(resolve_build(Channel::Stable, &st), Some(1));
        assert_eq!(
            resolve_build(Channel::Stable, &ChannelState::default()),
            None
        );
    }

    #[test]
    fn version_sort_is_numeric() {
        assert!(version_key("1.10.0") > version_key("1.9.0"));
    }
}
