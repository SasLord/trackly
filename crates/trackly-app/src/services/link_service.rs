//! `LinkService` — коды-приглашения, устройства, входы и отзыв Trackly Link
//! (Phase 44, LNK-07).
//!
//! Все записи идут через единственного писателя; побочные эффекты (разрыв WS
//! через [`LinkHub`]) выполняются только после успешного коммита. Секреты в БД
//! хранятся лишь как SHA-256 (D-10); сам секрет возвращается ровно один раз.

use std::sync::Arc;

use argon2::password_hash::rand_core::{OsRng, RngCore};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use trackly_core::error::AppError;
use trackly_core::primitives::clock::Clock;
use trackly_infra::db::{pools::ReaderPool, writer_worker::WriterHandle};
use trackly_infra::error_conversions::map_rusqlite;

use crate::dto::link::{
    BannedDeviceDto, InviteRowDto, LinkDeviceRowDto, LinkLoginRowDto, UserLinkStatusDto,
    INVITE_TTL_HOURS,
};
use crate::dto::printer::WsEvent;
use crate::server::link_hub::LinkHub;

/// Не чаще раза в это число секунд обновляем `last_seen_utc` при проверке устройства.
const LAST_SEEN_THROTTLE_SECS: i64 = 60;
const MAX_FIELD_LEN: usize = 200;

fn db<T>(r: rusqlite::Result<T>) -> Result<T, AppError> {
    r.map_err(map_rusqlite)
}

/// Отзыв входов пользователя на чужой транзакции (DBT-02): блокировка,
/// удаление и отклонение заявки отзывают входы атомарно с переходом.
/// Возвращает число отозванных входов и запрещённые устройства.
pub(crate) fn revoke_user_logins_on(
    tx: &Connection,
    user_id: i64,
    admin_id: i64,
    ban_devices: bool,
    now: i64,
) -> Result<(usize, Vec<String>), AppError> {
    let devices: Vec<String> = {
        let mut st = db(tx.prepare(
            "SELECT DISTINCT device_id FROM link_logins \
              WHERE user_id = ?1 AND revoked_at_utc IS NULL",
        ))?;
        let rows = db(st.query_map([user_id], |r| r.get(0)))?;
        db(rows.collect::<rusqlite::Result<Vec<String>>>())?
    };
    let n = db(tx.execute(
        "UPDATE link_logins SET revoked_at_utc = ?1, revoked_by_user_id = ?2 \
         WHERE user_id = ?3 AND revoked_at_utc IS NULL",
        params![now, admin_id, user_id],
    ))?;
    if ban_devices {
        for d in &devices {
            db(tx.execute(
                "UPDATE link_devices SET revoked_at_utc = ?1, \
                 revoked_by_user_id = ?2 \
                 WHERE device_id = ?3 AND revoked_at_utc IS NULL",
                params![now, admin_id, d],
            ))?;
        }
    }
    Ok((n, if ban_devices { devices } else { Vec::new() }))
}

fn internal(e: tokio::task::JoinError) -> AppError {
    AppError::Internal {
        source_chain: format!("spawn_blocking: {e}"),
    }
}

fn random_32() -> [u8; 32] {
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    b
}

fn sha(s: &str) -> Vec<u8> {
    Sha256::digest(s.as_bytes()).to_vec()
}

/// Сравнение без раннего выхода (T-44-19).
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn clip(s: &str) -> String {
    s.chars().take(MAX_FIELD_LEN).collect()
}

// ---------------------------------------------------------------------------
// Ошибки
// ---------------------------------------------------------------------------

/// Исход погашения кода.
#[derive(Debug)]
pub enum EnrollError {
    InviteInvalid,
    InviteExpired,
    InviteUsed,
    InviteRevoked,
    /// device_id уже зарегистрирован; существующее устройство не перезаписывается.
    DeviceExists,
    Internal(AppError),
}

impl From<AppError> for EnrollError {
    fn from(e: AppError) -> Self {
        Self::Internal(e)
    }
}

impl EnrollError {
    /// Преобразование в доменную ошибку без деталей наружу.
    pub fn into_app(self) -> AppError {
        let e = self;
        let msg = match e {
            EnrollError::Internal(a) => return a,
            EnrollError::InviteInvalid => "код не распознан",
            EnrollError::InviteExpired => "срок действия кода истёк",
            EnrollError::InviteUsed => "код уже использован",
            EnrollError::InviteRevoked => "код отозван",
            EnrollError::DeviceExists => "устройство уже зарегистрировано",
        };
        AppError::Validation {
            field: "invite".into(),
            message: msg.into(),
        }
    }
}

#[derive(Debug)]
pub enum DeviceError {
    Unknown,
    BadSecret,
    Banned,
    Internal(AppError),
}

impl From<AppError> for DeviceError {
    fn from(e: AppError) -> Self {
        Self::Internal(e)
    }
}

impl DeviceError {
    /// Преобразование в доменную ошибку без деталей наружу.
    pub fn into_app(self) -> AppError {
        let e = self;
        match e {
            DeviceError::Internal(a) => a,
            DeviceError::Unknown | DeviceError::BadSecret => AppError::Unauthorized,
            DeviceError::Banned => AppError::Forbidden,
        }
    }
}

#[derive(Debug)]
pub enum ResumeError {
    Invalid,
    Revoked,
    DeviceBanned,
    UserInactive,
    Internal(AppError),
}

impl From<AppError> for ResumeError {
    fn from(e: AppError) -> Self {
        Self::Internal(e)
    }
}

impl ResumeError {
    /// Преобразование в доменную ошибку без деталей наружу.
    pub fn into_app(self) -> AppError {
        let e = self;
        match e {
            ResumeError::Internal(a) => a,
            ResumeError::Invalid | ResumeError::Revoked => AppError::Unauthorized,
            ResumeError::DeviceBanned | ResumeError::UserInactive => AppError::Forbidden,
        }
    }
}

// ---------------------------------------------------------------------------
// Типы
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct InviteIssued {
    pub id: i64,
    /// Строка `TL1.…`; показывается один раз.
    pub code: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InviteRow {
    pub id: i64,
    /// `active` | `used` | `expired` | `revoked`.
    pub status: &'static str,
    pub created_by_user_id: i64,
    pub created_at_utc: i64,
    pub expires_at_utc: i64,
    pub used_at_utc: Option<i64>,
    pub used_by_device_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct DeviceMeta {
    pub device_id: String,
    pub hostname: String,
    pub os: String,
    pub arch: String,
    pub client_version: String,
    pub ip: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginMethod {
    Sso,
    Password,
}

impl LoginMethod {
    fn as_str(self) -> &'static str {
        match self {
            Self::Sso => "sso",
            Self::Password => "password",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LoginIssued {
    pub login_id: i64,
    /// Только для password; показывается один раз.
    pub device_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginRow {
    pub login_id: i64,
    pub user_id: i64,
    pub device_id: String,
    pub method: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveLoginRow {
    pub login_id: i64,
    pub user_id: i64,
    pub user_login: Option<String>,
    pub full_name: Option<String>,
    pub device_id: String,
    pub hostname: Option<String>,
    pub method: String,
    pub created_at_utc: i64,
    pub last_used_utc: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BannedDeviceRow {
    pub device_id: String,
    pub hostname: Option<String>,
    pub revoked_at_utc: i64,
    pub revoked_by_user_id: Option<i64>,
}

// ---------------------------------------------------------------------------
// Сервис
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct LinkService {
    writer: Arc<WriterHandle>,
    readers: Arc<ReaderPool>,
    clock: Arc<dyn Clock + Send + Sync>,
    hub: Arc<LinkHub>,
    ws_tx: Option<Arc<tokio::sync::broadcast::Sender<WsEvent>>>,
    /// Коалесцер событий устройств (D-12): идёт окно ожидания.
    device_event_pending: Arc<std::sync::atomic::AtomicBool>,
}

/// Окно сжатия событий, инициированных устройствами (D-12).
pub const DEVICE_EVENT_WINDOW: std::time::Duration = std::time::Duration::from_millis(1500);

/// Итог массового удаления компьютеров.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeleteDevicesOutcome {
    pub deleted: usize,
    pub skipped_online: usize,
}

/// Записи старше этого срока (использованные/истёкшие/отозванные коды) в списке
/// не показываются (UI-SPEC §8.3).
const INVITE_LIST_RETENTION_SECS: i64 = 30 * 24 * 3600;

/// Коды недоступности пункта «Обновить сейчас» (единая формула D-07).
pub const UPDATE_NOW_BLOCK_BANNED: &str = "banned";
pub const UPDATE_NOW_BLOCK_UNSUPPORTED_OS: &str = "unsupported_os";
pub const UPDATE_NOW_BLOCK_NO_BUILD: &str = "no_build";
pub const UPDATE_NOW_BLOCK_UP_TO_DATE: &str = "up_to_date";
pub const UPDATE_NOW_BLOCK_PENDING: &str = "pending";

/// Обновления доставляются только на Windows (общий предикат списка и действия).
pub fn is_windows_os(os: &str) -> bool {
    os.eq_ignore_ascii_case("windows")
}

/// Причина, по которой «Обновить сейчас» недоступно; `None` — можно.
/// Приоритет: запрет, ОС, нет сборки, уже актуально, запрос уже ждёт ответа.
pub fn update_now_block(row: &LinkDeviceRowDto) -> Option<&'static str> {
    if row.banned {
        return Some(UPDATE_NOW_BLOCK_BANNED);
    }
    if !is_windows_os(&row.os) {
        return Some(UPDATE_NOW_BLOCK_UNSUPPORTED_OS);
    }
    let Some(target) = row.target_version.as_deref() else {
        return Some(UPDATE_NOW_BLOCK_NO_BUILD);
    };
    if row.client_version == target {
        return Some(UPDATE_NOW_BLOCK_UP_TO_DATE);
    }
    if row.update_now_pending && !row.online {
        return Some(UPDATE_NOW_BLOCK_PENDING);
    }
    None
}

/// D-17: помечает старые дубли по имени компьютера (без учёта регистра).
/// Новейшая запись группы — максимум (first_seen_at, device_id); пустое имя
/// никогда не stale. Автоматически ничего не удаляется.
fn mark_stale(rows: &mut [LinkDeviceRowDto]) {
    use std::collections::HashMap;
    let mut newest: HashMap<String, (i64, String)> = HashMap::new();
    for r in rows.iter() {
        let key = r.hostname.trim().to_lowercase();
        if key.is_empty() {
            continue;
        }
        let cand = (r.first_seen_at, r.device_id.clone());
        match newest.get(&key) {
            Some(cur) if *cur >= cand => {}
            _ => {
                newest.insert(key, cand);
            }
        }
    }
    for r in rows.iter_mut() {
        let key = r.hostname.trim().to_lowercase();
        if key.is_empty() {
            continue;
        }
        if let Some((_, id)) = newest.get(&key) {
            r.stale = *id != r.device_id;
        }
    }
}

/// Срок кода из допустимого набора часов в секундах; иначе `Validation`.
pub fn ttl_hours_to_secs(hours: i32) -> Result<i64, AppError> {
    if INVITE_TTL_HOURS.contains(&hours) {
        Ok(i64::from(hours) * 3600)
    } else {
        Err(AppError::Validation {
            field: "ttlHours".into(),
            message: "срок действия кода: 1 час, 24 часа или 7 суток".into(),
        })
    }
}

fn invite_status(now: i64, expires: i64, used: Option<i64>, revoked: Option<i64>) -> &'static str {
    if revoked.is_some() {
        "revoked"
    } else if used.is_some() {
        "used"
    } else if expires <= now {
        "expired"
    } else {
        "active"
    }
}

impl LinkService {
    pub fn new(
        writer: Arc<WriterHandle>,
        readers: Arc<ReaderPool>,
        clock: Arc<dyn Clock + Send + Sync>,
        hub: Arc<LinkHub>,
    ) -> Self {
        Self {
            writer,
            readers,
            clock,
            hub,
            ws_tx: None,
            device_event_pending: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    /// Подключить общий канал WS: изменения входов/кодов/запретов уходят админам.
    pub fn with_ws_tx(mut self, ws_tx: Arc<tokio::sync::broadcast::Sender<WsEvent>>) -> Self {
        self.ws_tx = Some(ws_tx);
        self
    }

    /// `WsEvent::LinkChanged` (без полезной нагрузки, виден только Admin).
    /// Вызывать ТОЛЬКО после успешного `.await?` записи и вне замыкания писателя.
    fn broadcast_link_changed(&self, op: &'static str) {
        let Some(tx) = &self.ws_tx else {
            return;
        };
        tracing::debug!(op, "link_changed");
        let _ = tx.send(WsEvent::LinkChanged {});
    }

    /// D-12: событие от устройства (присутствие, версия, состояние) сжимается
    /// в один `LinkChanged` за окно `DEVICE_EVENT_WINDOW`.
    pub fn notify_device_change(&self) {
        use std::sync::atomic::Ordering;
        let Some(tx) = self.ws_tx.clone() else {
            return;
        };
        if self
            .device_event_pending
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let pending = self.device_event_pending.clone();
        tokio::spawn(async move {
            tokio::time::sleep(DEVICE_EVENT_WINDOW).await;
            pending.store(false, Ordering::Release);
            let _ = tx.send(WsEvent::LinkChanged {});
        });
    }

    async fn set_hidden(&self, device_id: &str, hide: bool) -> Result<bool, AppError> {
        let now = self.clock.unix_seconds();
        let did = device_id.to_string();
        self.writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                let exists: Option<i64> = db(tx
                    .query_row(
                        "SELECT 1 FROM link_devices WHERE device_id = ?1",
                        [&did],
                        |r| r.get(0),
                    )
                    .optional())?;
                if exists.is_none() {
                    return Err(AppError::NotFound {
                        entity: "link_device",
                        id: 0,
                    });
                }
                let changed = if hide {
                    db(tx.execute(
                        "UPDATE link_devices SET hidden_at_utc = ?1 \
                         WHERE device_id = ?2 AND hidden_at_utc IS NULL",
                        params![now, did],
                    ))?
                } else {
                    db(tx.execute(
                        "UPDATE link_devices SET hidden_at_utc = NULL \
                         WHERE device_id = ?1 AND hidden_at_utc IS NOT NULL",
                        params![did],
                    ))?
                };
                db(tx.commit())?;
                Ok(changed > 0)
            })
            .await
    }

    /// D-16: скрыть компьютер из списка (обратимо). Повтор событий не даёт.
    pub async fn hide_device(&self, device_id: &str) -> Result<(), AppError> {
        if self.set_hidden(device_id, true).await? {
            self.broadcast_link_changed("hide_device");
        }
        Ok(())
    }

    /// D-16: вернуть скрытый компьютер в список.
    pub async fn show_device(&self, device_id: &str) -> Result<(), AppError> {
        if self.set_hidden(device_id, false).await? {
            self.broadcast_link_changed("show_device");
        }
        Ok(())
    }

    /// D-16: устройство открыло канал: снимает скрытие; `true`, если ждёт
    /// запрос «Обновить сейчас». События не шлёт (вызывающий — notify_device_change).
    pub async fn device_channel_opened(&self, device_id: &str) -> Result<bool, AppError> {
        let did = device_id.to_string();
        self.writer
            .execute(move |conn| {
                db(conn.execute(
                    "UPDATE link_devices SET hidden_at_utc = NULL \
                     WHERE device_id = ?1 AND hidden_at_utc IS NOT NULL",
                    [&did],
                ))?;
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

    /// D-16: стереть записи устройств с их входами и назначениями. Подключённые
    /// сейчас пропускаются; после коммита соединения закрываются.
    pub async fn delete_devices(&self, ids: &[String]) -> Result<DeleteDevicesOutcome, AppError> {
        let mut skipped_online = 0usize;
        let mut targets: Vec<String> = Vec::new();
        for id in ids {
            if targets.contains(id) {
                continue;
            }
            if self.hub.is_online(id) {
                skipped_online += 1;
            } else {
                targets.push(id.clone());
            }
        }
        let deleted_ids = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                let mut done = Vec::new();
                for id in targets {
                    let n = db(tx.execute("DELETE FROM link_devices WHERE device_id = ?1", [&id]))?;
                    if n == 0 {
                        continue;
                    }
                    db(tx.execute("DELETE FROM link_logins WHERE device_id = ?1", [&id]))?;
                    db(tx.execute(
                        "DELETE FROM link_channel_assignments \
                         WHERE kind = 'device' AND subject_id = ?1",
                        [&id],
                    ))?;
                    done.push(id);
                }
                db(tx.commit())?;
                Ok(done)
            })
            .await?;
        for id in &deleted_ids {
            self.hub.revoke_device(id);
        }
        if !deleted_ids.is_empty() {
            self.broadcast_link_changed("delete_devices");
        }
        Ok(DeleteDevicesOutcome {
            deleted: deleted_ids.len(),
            skipped_online,
        })
    }

    async fn read<T, F>(&self, f: F) -> Result<T, AppError>
    where
        T: Send + 'static,
        F: FnOnce(&rusqlite::Connection) -> Result<T, AppError> + Send + 'static,
    {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            f(&conn)
        })
        .await
        .map_err(internal)?
    }

    // ----- коды-приглашения ------------------------------------------------

    pub async fn create_invite(
        &self,
        host: &str,
        port: u16,
        spki: [u8; 32],
        ttl_secs: i64,
        admin_id: i64,
    ) -> Result<InviteIssued, AppError> {
        if ttl_secs <= 0 {
            return Err(AppError::Validation {
                field: "ttl".into(),
                message: "срок действия кода должен быть положительным".into(),
            });
        }
        let now = self.clock.unix_seconds();
        let exp = now + ttl_secs;
        let mut secret = [0u8; 16];
        OsRng.fill_bytes(&mut secret);
        let code = link_proto::InviteCode {
            host: host.to_string(),
            port,
            spki,
            secret,
            exp_unix: exp,
        }
        .encode()
        .map_err(|_| AppError::Validation {
            field: "host".into(),
            message: "некорректный адрес сервера".into(),
        })?;
        let hash = link_proto::secret_hash(&secret).to_vec();
        let id = self
            .writer
            .execute(move |conn| {
                db(conn.execute(
                    "INSERT INTO link_invites (code_hash, created_by_user_id, created_at_utc, \
                     expires_at_utc) VALUES (?1, ?2, ?3, ?4)",
                    params![hash, admin_id, now, exp],
                ))?;
                Ok(conn.last_insert_rowid())
            })
            .await?;
        self.broadcast_link_changed("create_invite");
        Ok(InviteIssued {
            id,
            code,
            expires_at: exp,
        })
    }

    pub async fn list_invites(&self) -> Result<Vec<InviteRow>, AppError> {
        let now = self.clock.unix_seconds();
        self.read(move |conn| {
            let mut st = db(conn.prepare(
                "SELECT id, created_by_user_id, created_at_utc, expires_at_utc, used_at_utc, \
                 used_by_device_id, revoked_at_utc FROM link_invites ORDER BY id DESC",
            ))?;
            let rows = db(st.query_map([], |r| {
                let expires: i64 = r.get(3)?;
                let used: Option<i64> = r.get(4)?;
                let revoked: Option<i64> = r.get(6)?;
                Ok(InviteRow {
                    id: r.get(0)?,
                    status: invite_status(now, expires, used, revoked),
                    created_by_user_id: r.get(1)?,
                    created_at_utc: r.get(2)?,
                    expires_at_utc: expires,
                    used_at_utc: used,
                    used_by_device_id: r.get(5)?,
                })
            }))?;
            db(rows.collect::<rusqlite::Result<Vec<_>>>())
        })
        .await
    }

    pub async fn revoke_invite(&self, id: i64, admin_id: i64) -> Result<(), AppError> {
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let n = db(conn.execute(
                    "UPDATE link_invites SET revoked_at_utc = ?1, revoked_by_user_id = ?2 \
                     WHERE id = ?3 AND used_at_utc IS NULL AND revoked_at_utc IS NULL",
                    params![now, admin_id, id],
                ))?;
                if n == 1 {
                    return Ok(());
                }
                let exists: Option<i64> = db(conn
                    .query_row("SELECT id FROM link_invites WHERE id = ?1", [id], |r| {
                        r.get(0)
                    })
                    .optional())?;
                match exists {
                    None => Err(AppError::NotFound {
                        entity: "link_invite",
                        id,
                    }),
                    Some(_) => Err(AppError::Conflict {
                        reason: "код уже использован или отозван".into(),
                    }),
                }
            })
            .await?;
        self.broadcast_link_changed("revoke_invite");
        Ok(())
    }

    // ----- устройства ------------------------------------------------------

    /// Погашение кода (D-03/D-04). Возвращает `device_secret` — один раз.
    pub async fn enroll(&self, secret_b64: &str, meta: DeviceMeta) -> Result<String, EnrollError> {
        let raw = URL_SAFE_NO_PAD
            .decode(secret_b64.trim())
            .map_err(|_| EnrollError::InviteInvalid)?;
        let secret: [u8; 16] = raw
            .try_into()
            .map_err(|_: Vec<u8>| EnrollError::InviteInvalid)?;
        if meta.device_id.trim().is_empty() || meta.device_id.chars().count() > 64 {
            return Err(EnrollError::Internal(AppError::Validation {
                field: "deviceId".into(),
                message: "некорректный идентификатор устройства".into(),
            }));
        }
        let code_hash = link_proto::secret_hash(&secret).to_vec();
        let device_secret = URL_SAFE_NO_PAD.encode(random_32());
        let secret_hash = sha(&device_secret);
        let now = self.clock.unix_seconds();

        let out = self
            .writer
            .execute(move |conn| {
                // Один транзакционный блок на единственном писателе: погашение
                // и создание устройства атомарны (T-44-16).
                let tx = db(conn.transaction())?;
                let inv: Option<(i64, i64, Option<i64>, Option<i64>)> = db(tx
                    .query_row(
                        "SELECT id, expires_at_utc, used_at_utc, revoked_at_utc \
                           FROM link_invites WHERE code_hash = ?1",
                        [&code_hash],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                    )
                    .optional())?;
                let Some((id, expires, used, revoked)) = inv else {
                    return Ok(Err(EnrollError::InviteInvalid));
                };
                match invite_status(now, expires, used, revoked) {
                    "revoked" => return Ok(Err(EnrollError::InviteRevoked)),
                    "used" => return Ok(Err(EnrollError::InviteUsed)),
                    "expired" => return Ok(Err(EnrollError::InviteExpired)),
                    _ => {}
                }
                let exists: Option<String> = db(tx
                    .query_row(
                        "SELECT device_id FROM link_devices WHERE device_id = ?1",
                        [&meta.device_id],
                        |r| r.get(0),
                    )
                    .optional())?;
                if exists.is_some() {
                    return Ok(Err(EnrollError::DeviceExists));
                }
                let n = db(tx.execute(
                    "UPDATE link_invites SET used_at_utc = ?1, used_by_device_id = ?2 \
                     WHERE id = ?3 AND used_at_utc IS NULL AND revoked_at_utc IS NULL \
                       AND expires_at_utc > ?1",
                    params![now, meta.device_id, id],
                ))?;
                if n != 1 {
                    return Ok(Err(EnrollError::InviteUsed));
                }
                db(tx.execute(
                    "INSERT INTO link_devices (device_id, secret_hash, hostname, os, arch, \
                     client_version, enrolled_via_invite_id, first_seen_utc, last_seen_utc, \
                     last_ip) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)",
                    params![
                        meta.device_id,
                        secret_hash,
                        clip(&meta.hostname),
                        clip(&meta.os),
                        clip(&meta.arch),
                        clip(&meta.client_version),
                        id,
                        now,
                        meta.ip
                    ],
                ))?;
                db(tx.commit())?;
                Ok(Ok(()))
            })
            .await?;
        out?;
        self.broadcast_link_changed("enroll");
        Ok(device_secret)
    }

    pub async fn verify_device(&self, device_id: &str, secret: &str) -> Result<(), DeviceError> {
        self.verify_device_from(device_id, secret, None).await
    }

    /// Проверка устройства по заголовкам; `last_seen`/`last_ip` обновляются
    /// не чаще раза в минуту, чтобы не нагружать писателя.
    pub async fn verify_device_from(
        &self,
        device_id: &str,
        secret: &str,
        ip: Option<&str>,
    ) -> Result<(), DeviceError> {
        let did = device_id.to_string();
        let presented = sha(secret);
        let ip_owned = ip.map(str::to_string);
        let now = self.clock.unix_seconds();
        let row = {
            let did = did.clone();
            self.read(move |conn| {
                db(conn
                    .query_row(
                        "SELECT secret_hash, revoked_at_utc, last_seen_utc, last_ip \
                           FROM link_devices WHERE device_id = ?1",
                        [&did],
                        |r| {
                            Ok((
                                r.get::<_, Vec<u8>>(0)?,
                                r.get::<_, Option<i64>>(1)?,
                                r.get::<_, Option<i64>>(2)?,
                                r.get::<_, Option<String>>(3)?,
                            ))
                        },
                    )
                    .optional())
            })
            .await?
        };
        let Some((stored, revoked, last_seen, last_ip)) = row else {
            return Err(DeviceError::Unknown);
        };
        if !ct_eq(&stored, &presented) {
            return Err(DeviceError::BadSecret);
        }
        if revoked.is_some() {
            return Err(DeviceError::Banned);
        }
        let stale = last_seen.is_none_or(|t| now - t >= LAST_SEEN_THROTTLE_SECS);
        let ip_changed = ip_owned.is_some() && ip_owned != last_ip;
        if stale || ip_changed {
            self.writer
                .execute(move |conn| {
                    db(conn.execute(
                        "UPDATE link_devices SET last_seen_utc = ?1, \
                         last_ip = COALESCE(?2, last_ip) WHERE device_id = ?3",
                        params![now, ip_owned, did],
                    ))?;
                    Ok(())
                })
                .await?;
        }
        Ok(())
    }

    /// W-3: у устройства есть действующие входы, и все их владельцы отключены или
    /// удалены. Устройство без действующих входов владельца не имеет — не блокируется.
    pub async fn device_owner_blocked(&self, device_id: &str) -> Result<bool, AppError> {
        let did = device_id.to_string();
        self.read(move |conn| {
            let (active, live): (i64, i64) = db(conn.query_row(
                "SELECT COUNT(*), \
                        COALESCE(SUM(u.id IS NOT NULL AND u.is_active = 1 \
                                     AND u.deleted_at_utc IS NULL), 0) \
                   FROM link_logins l LEFT JOIN users u ON u.id = l.user_id \
                  WHERE l.device_id = ?1 AND l.revoked_at_utc IS NULL",
                [&did],
                |r| Ok((r.get(0)?, r.get(1)?)),
            ))?;
            Ok(active > 0 && live == 0)
        })
        .await
    }

    pub async fn allow_device(&self, device_id: &str) -> Result<(), AppError> {
        let did = device_id.to_string();
        self.writer
            .execute(move |conn| {
                let n = db(conn.execute(
                    "UPDATE link_devices SET revoked_at_utc = NULL, revoked_by_user_id = NULL \
                     WHERE device_id = ?1",
                    [&did],
                ))?;
                if n == 0 {
                    return Err(AppError::NotFound {
                        entity: "link_device",
                        id: 0,
                    });
                }
                Ok(())
            })
            .await?;
        self.broadcast_link_changed("allow_device");
        Ok(())
    }

    pub async fn list_banned_devices(&self) -> Result<Vec<BannedDeviceRow>, AppError> {
        self.read(|conn| {
            let mut st = db(conn.prepare(
                "SELECT device_id, hostname, revoked_at_utc, revoked_by_user_id \
                   FROM link_devices WHERE revoked_at_utc IS NOT NULL \
                  ORDER BY revoked_at_utc DESC",
            ))?;
            let rows = db(st.query_map([], |r| {
                Ok(BannedDeviceRow {
                    device_id: r.get(0)?,
                    hostname: r.get(1)?,
                    revoked_at_utc: r.get(2)?,
                    revoked_by_user_id: r.get(3)?,
                })
            }))?;
            db(rows.collect::<rusqlite::Result<Vec<_>>>())
        })
        .await
    }

    // ----- входы -----------------------------------------------------------

    pub async fn record_login(
        &self,
        device_id: &str,
        user_id: i64,
        method: LoginMethod,
    ) -> Result<LoginIssued, AppError> {
        let did = device_id.to_string();
        let now = self.clock.unix_seconds();
        let token = (method == LoginMethod::Password).then(|| URL_SAFE_NO_PAD.encode(random_32()));
        let token_hash = token.as_deref().map(sha);
        let login_id = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                db(tx.execute(
                    "INSERT INTO link_logins (device_id, user_id, method, token_hash, \
                     created_at_utc, last_used_utc) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                    params![did, user_id, method.as_str(), token_hash, now],
                ))?;
                let id = tx.last_insert_rowid();
                db(tx.execute(
                    "UPDATE link_devices SET last_user_id = ?1 WHERE device_id = ?2",
                    params![user_id, did],
                ))?;
                db(tx.commit())?;
                Ok(id)
            })
            .await?;
        self.broadcast_link_changed("record_login");
        Ok(LoginIssued {
            login_id,
            device_token: token,
        })
    }

    pub async fn resume_by_token(
        &self,
        device_token: &str,
        device_id: &str,
    ) -> Result<LoginRow, ResumeError> {
        let th = sha(device_token);
        let did = device_id.to_string();
        let now = self.clock.unix_seconds();
        let out = self
            .writer
            .execute(move |conn| {
                type Raw = (i64, i64, String, String, Option<i64>);
                let row: Option<Raw> = db(conn
                    .query_row(
                        "SELECT id, user_id, device_id, method, revoked_at_utc \
                           FROM link_logins WHERE token_hash = ?1",
                        [&th],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                    )
                    .optional())?;
                let Some((login_id, user_id, dev, method, revoked)) = row else {
                    return Ok(Err(ResumeError::Invalid));
                };
                if dev != did {
                    return Ok(Err(ResumeError::Invalid));
                }
                if revoked.is_some() {
                    return Ok(Err(ResumeError::Revoked));
                }
                let banned: Option<Option<i64>> = db(conn
                    .query_row(
                        "SELECT revoked_at_utc FROM link_devices WHERE device_id = ?1",
                        [&dev],
                        |r| r.get(0),
                    )
                    .optional())?;
                let banned = banned.flatten();
                if banned.is_some() {
                    return Ok(Err(ResumeError::DeviceBanned));
                }
                if !user_active(conn, user_id)? {
                    return Ok(Err(ResumeError::UserInactive));
                }
                db(conn.execute(
                    "UPDATE link_logins SET last_used_utc = ?1 WHERE id = ?2",
                    params![now, login_id],
                ))?;
                Ok(Ok(LoginRow {
                    login_id,
                    user_id,
                    device_id: dev,
                    method,
                }))
            })
            .await?;
        out
    }

    /// Обычный «Выйти» (D-11): отзыв входа без запрета устройства.
    pub async fn logout(&self, login_id: i64) -> Result<(), AppError> {
        let now = self.clock.unix_seconds();
        let device = self
            .writer
            .execute(move |conn| {
                let dev: Option<String> = db(conn
                    .query_row(
                        "SELECT device_id FROM link_logins WHERE id = ?1",
                        [login_id],
                        |r| r.get(0),
                    )
                    .optional())?;
                db(conn.execute(
                    "UPDATE link_logins SET revoked_at_utc = ?1 \
                     WHERE id = ?2 AND revoked_at_utc IS NULL",
                    params![now, login_id],
                ))?;
                Ok(dev)
            })
            .await?;
        if let Some(d) = device {
            self.hub.revoke_device(&d);
        }
        self.broadcast_link_changed("logout");
        Ok(())
    }

    /// D-13: отзыв входа + запрет устройства.
    pub async fn revoke_login(&self, login_id: i64, admin_id: i64) -> Result<(), AppError> {
        let now = self.clock.unix_seconds();
        let device = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                let dev: Option<String> = db(tx
                    .query_row(
                        "SELECT device_id FROM link_logins WHERE id = ?1",
                        [login_id],
                        |r| r.get(0),
                    )
                    .optional())?;
                let Some(dev) = dev else {
                    return Err(AppError::NotFound {
                        entity: "link_login",
                        id: login_id,
                    });
                };
                db(tx.execute(
                    "UPDATE link_logins SET revoked_at_utc = ?1, revoked_by_user_id = ?2 \
                     WHERE id = ?3 AND revoked_at_utc IS NULL",
                    params![now, admin_id, login_id],
                ))?;
                db(tx.execute(
                    "UPDATE link_devices SET revoked_at_utc = ?1, revoked_by_user_id = ?2 \
                     WHERE device_id = ?3 AND revoked_at_utc IS NULL",
                    params![now, admin_id, dev],
                ))?;
                db(tx.commit())?;
                Ok(dev)
            })
            .await?;
        self.hub.revoke_device(&device);
        self.broadcast_link_changed("revoke_login");
        Ok(())
    }

    /// G-3 / D-13: запрет компьютера без привязки к входу (без входов, офлайн,
    /// из использованного кода). Идемпотентен: дата первого запрета не затирается.
    pub async fn ban_device(&self, device_id: &str, admin_id: i64) -> Result<(), AppError> {
        let now = self.clock.unix_seconds();
        let did = device_id.to_string();
        let device = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                let exists: Option<i64> = db(tx
                    .query_row(
                        "SELECT 1 FROM link_devices WHERE device_id = ?1",
                        [&did],
                        |r| r.get(0),
                    )
                    .optional())?;
                if exists.is_none() {
                    return Err(AppError::NotFound {
                        entity: "link_device",
                        id: 0,
                    });
                }
                db(tx.execute(
                    "UPDATE link_devices SET revoked_at_utc = ?1, revoked_by_user_id = ?2 \
                     WHERE device_id = ?3 AND revoked_at_utc IS NULL",
                    params![now, admin_id, did],
                ))?;
                db(tx.execute(
                    "UPDATE link_logins SET revoked_at_utc = ?1, revoked_by_user_id = ?2 \
                     WHERE device_id = ?3 AND revoked_at_utc IS NULL",
                    params![now, admin_id, did],
                ))?;
                db(tx.commit())?;
                Ok(did)
            })
            .await?;
        self.hub.revoke_device(&device);
        self.broadcast_link_changed("ban_device");
        Ok(())
    }

    /// G-3: реестр всех компьютеров (в т.ч. запрещённых и без входов).
    /// Запрещённые не выше активных, затем по last_seen убыв.
    pub async fn list_device_dtos(&self) -> Result<Vec<LinkDeviceRowDto>, AppError> {
        self.read(|conn| {
            let mut st = db(conn.prepare(
                "SELECT d.device_id, d.hostname, d.os, d.arch, d.client_version, u.full_name, \
                        d.first_seen_utc, d.last_seen_utc, d.enrolled_via_invite_id, \
                        EXISTS(SELECT 1 FROM link_logins l WHERE l.device_id = d.device_id \
                                AND l.revoked_at_utc IS NULL), \
                        d.revoked_at_utc, d.hidden_at_utc, d.update_state, d.update_reason, \
                        d.update_build, d.update_state_at_utc, d.last_check_utc, \
                        d.update_now_at_utc \
                   FROM link_devices d LEFT JOIN users u ON u.id = d.last_user_id \
                  ORDER BY (d.revoked_at_utc IS NOT NULL), \
                           COALESCE(d.last_seen_utc, d.first_seen_utc) DESC, d.device_id",
            ))?;
            let rows = db(st.query_map([], |r| {
                let revoked: Option<i64> = r.get(10)?;
                let hidden: Option<i64> = r.get(11)?;
                let now_at: Option<i64> = r.get(17)?;
                Ok(LinkDeviceRowDto {
                    device_id: r.get(0)?,
                    hostname: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    os: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    arch: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    client_version: r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                    last_user_full_name: r.get(5)?,
                    first_seen_at: r.get(6)?,
                    last_seen_at: r.get(7)?,
                    enrolled_via_invite_id: r.get(8)?,
                    has_active_login: r.get(9)?,
                    banned: revoked.is_some(),
                    revoked_at: revoked,
                    channel: None,
                    channel_source: None,
                    target_version: None,
                    online: false,
                    update_state: r.get(12)?,
                    update_reason: r.get(13)?,
                    update_build: r.get(14)?,
                    update_state_at: r.get(15)?,
                    last_check_at: r.get(16)?,
                    update_now_pending: now_at.is_some(),
                    update_now_block: None,
                    hidden: hidden.is_some(),
                    stale: false,
                })
            }))?;
            let mut rows = db(rows.collect::<rusqlite::Result<Vec<_>>>())?;
            mark_stale(&mut rows);
            Ok(rows)
        })
        .await
    }

    /// D-12: все входы пользователя. `ban_devices=false` — блокировка
    /// пользователя (устройства остаются доступными другим).
    pub async fn revoke_user_logins(
        &self,
        user_id: i64,
        admin_id: i64,
        ban_devices: bool,
    ) -> Result<usize, AppError> {
        let now = self.clock.unix_seconds();
        let (count, devices) = self
            .writer
            .execute(move |conn| {
                let tx = db(conn.transaction())?;
                let out = revoke_user_logins_on(&tx, user_id, admin_id, ban_devices, now)?;
                db(tx.commit())?;
                Ok(out)
            })
            .await?;
        self.apply_user_revoke_effects(user_id, &devices);
        Ok(count)
    }

    /// Побочные эффекты отзыва входов пользователя. Вызывать ТОЛЬКО после
    /// успешного коммита транзакции с [`revoke_user_logins_on`]; `devices` —
    /// то, что вернул помощник.
    pub fn apply_user_revoke_effects(&self, user_id: i64, devices: &[String]) {
        self.hub.revoke_user(user_id);
        for d in devices {
            self.hub.revoke_device(d);
        }
        self.broadcast_link_changed("revoke_user_logins");
    }

    pub async fn list_active_logins(&self) -> Result<Vec<ActiveLoginRow>, AppError> {
        self.read(|conn| {
            let mut st = db(conn.prepare(
                "SELECT l.id, l.user_id, u.login, u.full_name, l.device_id, d.hostname, \
                        l.method, l.created_at_utc, l.last_used_utc \
                   FROM link_logins l \
                   LEFT JOIN users u ON u.id = l.user_id \
                   LEFT JOIN link_devices d ON d.device_id = l.device_id \
                  WHERE l.revoked_at_utc IS NULL ORDER BY l.id DESC",
            ))?;
            let rows = db(st.query_map([], |r| {
                Ok(ActiveLoginRow {
                    login_id: r.get(0)?,
                    user_id: r.get(1)?,
                    user_login: r.get(2)?,
                    full_name: r.get(3)?,
                    device_id: r.get(4)?,
                    hostname: r.get(5)?,
                    method: r.get(6)?,
                    created_at_utc: r.get(7)?,
                    last_used_utc: r.get(8)?,
                })
            }))?;
            db(rows.collect::<rusqlite::Result<Vec<_>>>())
        })
        .await
    }

    /// D-12: активные входы для таблицы админки (новые сверху).
    pub async fn list_login_dtos(&self) -> Result<Vec<LinkLoginRowDto>, AppError> {
        let mut rows = self.list_active_logins().await?;
        rows.sort_by(|a, b| b.created_at_utc.cmp(&a.created_at_utc));
        Ok(rows
            .into_iter()
            .map(|r| {
                let login = r.user_login.unwrap_or_default();
                LinkLoginRowDto {
                    login_id: r.login_id,
                    user_id: r.user_id,
                    full_name: r.full_name.unwrap_or_else(|| login.clone()),
                    login,
                    hostname: r.hostname.unwrap_or_default(),
                    method: r.method,
                    created_at: r.created_at_utc,
                }
            })
            .collect())
    }

    /// D-13: запрещённые компьютеры с последним пользователем.
    pub async fn list_banned_dtos(&self) -> Result<Vec<BannedDeviceDto>, AppError> {
        self.read(|conn| {
            let mut st = db(conn.prepare(
                "SELECT d.device_id, d.hostname, u.full_name, d.revoked_at_utc \
                   FROM link_devices d LEFT JOIN users u ON u.id = d.last_user_id \
                  WHERE d.revoked_at_utc IS NOT NULL ORDER BY d.revoked_at_utc DESC, d.device_id",
            ))?;
            let rows = db(st.query_map([], |r| {
                Ok(BannedDeviceDto {
                    device_id: r.get(0)?,
                    hostname: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    last_user_full_name: r.get(2)?,
                    revoked_at: r.get(3)?,
                })
            }))?;
            db(rows.collect::<rusqlite::Result<Vec<_>>>())
        })
        .await
    }

    /// Коды для таблицы админки; использованные/истёкшие/отозванные старше 30 дней скрыты.
    pub async fn list_invite_dtos(&self) -> Result<Vec<InviteRowDto>, AppError> {
        let now = self.clock.unix_seconds();
        self.read(move |conn| {
            let mut st = db(conn.prepare(
                "SELECT i.id, i.created_at_utc, u.full_name, i.expires_at_utc, i.used_at_utc, \
                        i.revoked_at_utc, d.hostname, i.used_by_device_id \
                   FROM link_invites i \
                   LEFT JOIN users u ON u.id = i.created_by_user_id \
                   LEFT JOIN link_devices d ON d.device_id = i.used_by_device_id \
                  ORDER BY i.id DESC",
            ))?;
            let rows = db(st.query_map([], |r| {
                let expires: i64 = r.get(3)?;
                let used: Option<i64> = r.get(4)?;
                let revoked: Option<i64> = r.get(5)?;
                Ok((
                    InviteRowDto {
                        id: r.get(0)?,
                        created_at: r.get(1)?,
                        created_by_full_name: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                        expires_at: expires,
                        status: invite_status(now, expires, used, revoked).to_string(),
                        used_by_hostname: r.get(6)?,
                        used_by_device_id: r.get(7)?,
                    },
                    used,
                    revoked,
                ))
            }))?;
            let all = db(rows.collect::<rusqlite::Result<Vec<_>>>())?;
            Ok(all
                .into_iter()
                .filter(|(dto, used, revoked)| {
                    if dto.status == "active" {
                        return true;
                    }
                    // Момент, с которого код перестал быть активным.
                    let ended = match dto.status.as_str() {
                        "used" => used.unwrap_or(dto.expires_at),
                        "revoked" => revoked.unwrap_or(dto.expires_at),
                        _ => dto.expires_at,
                    };
                    now - ended <= INVITE_LIST_RETENTION_SECS
                })
                .map(|(dto, _, _)| dto)
                .collect())
        })
        .await
    }

    /// Счётчик активных входов пользователя для карточки.
    pub async fn user_link_status(&self, user_id: i64) -> Result<UserLinkStatusDto, AppError> {
        Ok(UserLinkStatusDto {
            active_logins: self.count_active_logins(user_id).await?,
        })
    }

    pub async fn count_active_logins(&self, user_id: i64) -> Result<i64, AppError> {
        self.read(move |conn| {
            db(conn.query_row(
                "SELECT COUNT(*) FROM link_logins WHERE user_id = ?1 AND revoked_at_utc IS NULL",
                [user_id],
                |r| r.get(0),
            ))
        })
        .await
    }

    /// Вход жив: не отозван, устройство не запрещено, пользователь активен.
    /// Ошибка чтения возвращается как `Err` — вызывающий не должен разлогинивать
    /// по ошибке БД.
    pub async fn is_login_valid(&self, login_id: i64) -> Result<bool, AppError> {
        self.read(move |conn| {
            let row: Option<(i64, Option<i64>, Option<i64>)> = db(conn
                .query_row(
                    "SELECT l.user_id, l.revoked_at_utc, d.revoked_at_utc \
                       FROM link_logins l \
                       LEFT JOIN link_devices d ON d.device_id = l.device_id \
                      WHERE l.id = ?1",
                    [login_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional())?;
            let Some((user_id, login_revoked, device_revoked)) = row else {
                return Ok(false);
            };
            if login_revoked.is_some() || device_revoked.is_some() {
                return Ok(false);
            }
            user_active(conn, user_id)
        })
        .await
    }
}

fn user_active(conn: &rusqlite::Connection, user_id: i64) -> Result<bool, AppError> {
    let row: Option<(i64, Option<i64>)> = db(conn
        .query_row(
            "SELECT is_active, deleted_at_utc FROM users WHERE id = ?1",
            [user_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional())?;
    Ok(matches!(row, Some((a, None)) if a != 0))
}
