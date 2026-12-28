//! Аватарки пользователей (Phase 55.3): права, порядок записи, чтение.
//!
//! Одна точка решений для браузера, десктопа и Link: транспорт передаёт только
//! `Identity` и данные. Порядок изменения фото:
//!
//! 1. новые файлы пишутся под новым ключом;
//! 2. одна транзакция писателя перепроверяет право (запрет могли включить, пока
//!    файл загружался), меняет строку и пишет аудит;
//! 3. при отказе или ошибке стираются новые файлы, после коммита — прежние (D-18);
//! 4. после коммита уходит `AvatarChanged` (D-16).
//!
//! Шаги 1-4 идут отдельной задачей: разрыв соединения клиента их не обрывает.
//! Порядок держит гейт `tests/avatar_changed_gate.rs`. Ключи фото в журнал
//! приложения и в аудит не пишутся.

use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use rusqlite::{params, Connection, OptionalExtension};
use trackly_core::auth::{authorize, Action, Identity, Role};
use trackly_core::error::AppError;
use trackly_core::primitives::clock::Clock;
use trackly_infra::db::{pools::ReaderPool, writer_worker::WriterHandle};
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::audit_log_sqlite::{AuditEntry, SqliteAuditLogRepository};
use trackly_infra::repos::avatars_sqlite::{AvatarCrop, AvatarRow, SqliteAvatarRepository};

use super::attachment_service::{internal, MEDIA_PERMITS};
use super::avatar_media::{
    prepare_source, render_faces, source_from_stored, AvatarReject, CropParams, InvalidCrop,
    AVATAR_MAX_BYTES,
};
use super::avatar_store::{AvatarKind, AvatarStore};
use crate::dto::avatar::{
    AvatarCropDto, AvatarHeicDto, AvatarItemDto, AvatarNoticeDto, AvatarSaveDto, AvatarSnapshotDto,
};
use crate::dto::printer::WsEvent;

/// Ключ `app_settings` (D-05). Нет строки — менять своё фото можно, запрещает
/// только значение `0`.
pub const SETTING_USER_CHANGE_ALLOWED: &str = "avatars_user_change_allowed";

/// Файлы моложе этого уборка не трогает: их загрузка может ещё идти.
const SWEEP_AGE: Duration = Duration::from_secs(3600);

/// Коды отказа сверх `AvatarReject::code`.
const CHANGES_DISABLED: &str = "changes_disabled";
const USER_GONE: &str = "user_gone";
const SOURCE_MISSING: &str = "source_missing";
const STORAGE: &str = "storage";

/// Чьё фото меняют и можно ли: id цели или код отказа. Чужое фото меняет только
/// Администратор (D-04), своё — любой, если нет запрета, а Администратор всегда
/// (D-05). Без явной цели и без своего id (десктоп без входа) — `Forbidden`.
fn authorize_change(
    caller: &Identity,
    target: Option<i64>,
    allowed: bool,
) -> Result<Result<i64, &'static str>, AppError> {
    let target = target.or(caller.user_id).ok_or(AppError::Forbidden)?;
    if caller.user_id != Some(target) {
        authorize(caller, &Action::ManageUsers)?;
    } else if !allowed && caller.role != Role::Admin {
        return Ok(Err(CHANGES_DISABLED));
    }
    Ok(Ok(target))
}

/// Исходник и кадр: владелец (и при запрете менять) или Администратор (D-07).
fn authorize_source(caller: &Identity, target: Option<i64>) -> Result<i64, AppError> {
    let target = target.or(caller.user_id).ok_or(AppError::Forbidden)?;
    if caller.user_id != Some(target) {
        authorize(caller, &Action::ManageUsers)?;
    }
    Ok(target)
}

/// D-05: можно ли пользователям менять своё фото.
pub(crate) fn change_allowed_on(conn: &Connection) -> Result<bool, AppError> {
    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![SETTING_USER_CHANGE_ALLOWED],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite)?;
    Ok(value.is_none_or(|v| v.trim() != "0"))
}

/// Пользователь есть и не удалён; заблокированный подходит.
fn user_exists_on(conn: &Connection, id: i64) -> Result<bool, AppError> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM users WHERE id = ?1 AND deleted_at_utc IS NULL)",
        params![id],
        |r| r.get(0),
    )
    .map_err(map_rusqlite)
}

/// D-20: владельцу сообщают только о чужом действии; своё снимает прежнее.
fn notice_for(caller: &Identity, target: i64, what: &'static str) -> Option<&'static str> {
    (caller.user_id != Some(target)).then_some(what)
}

fn audit_entry(
    action: &'static str,
    target: i64,
    caller: &Identity,
    now: i64,
) -> AuditEntry<'static> {
    AuditEntry {
        entity_type: "user",
        entity_id: target,
        action,
        user_id: caller.user_id,
        before_json: None,
        after_json: None,
        payload_json: None,
        created_at_utc: now,
    }
}

fn rejected(code: &str) -> AvatarSaveDto {
    AvatarSaveDto {
        reject_code: Some(code.to_string()),
        rev: None,
        version: None,
    }
}

fn invalid_crop(_: InvalidCrop) -> AppError {
    AppError::Validation {
        field: "crop".to_string(),
        message: "Кадр выходит за границы фото или слишком мал".to_string(),
    }
}

/// Тяжёлая работа с картинкой под общим с вложениями пределом. Разрешение
/// держит сама работа: отмена запроса не пускает лишнее декодирование.
async fn heavy<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, AppError> {
    let permit = MEDIA_PERMITS
        .acquire()
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("media semaphore: {e}"),
        })?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        f()
    })
    .await
    .map_err(internal)
}

/// Доводит начатое до конца, даже если ждущий запрос отменён.
async fn detached<T: Send + 'static>(
    f: impl Future<Output = Result<T, AppError>> + Send + 'static,
) -> Result<T, AppError> {
    tokio::spawn(f).await.map_err(internal)?
}

/// Готовые к записи файлы и кадр.
struct Photo {
    source: Vec<u8>,
    large: Vec<u8>,
    small: Vec<u8>,
    crop: CropParams,
}

/// Application service for avatars. `Arc` fields keep `Clone` O(1).
#[derive(Clone)]
pub struct AvatarService {
    writer: Arc<WriterHandle>,
    readers: Arc<ReaderPool>,
    clock: Arc<dyn Clock + Send + Sync>,
    store: Arc<AvatarStore>,
    repo: SqliteAvatarRepository,
    audit_repo: SqliteAuditLogRepository,
    ws_tx: Arc<tokio::sync::broadcast::Sender<WsEvent>>,
}

impl AvatarService {
    pub fn new(
        writer: Arc<WriterHandle>,
        readers: Arc<ReaderPool>,
        clock: Arc<dyn Clock + Send + Sync>,
        store: Arc<AvatarStore>,
        ws_tx: Arc<tokio::sync::broadcast::Sender<WsEvent>>,
    ) -> Self {
        Self {
            writer,
            readers,
            clock,
            store,
            repo: SqliteAvatarRepository,
            audit_repo: SqliteAuditLogRepository,
            ws_tx,
        }
    }

    pub fn store(&self) -> &Arc<AvatarStore> {
        &self.store
    }

    async fn read<T: Send + 'static>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, AppError> + Send + 'static,
    ) -> Result<T, AppError> {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || f(&readers.acquire()))
            .await
            .map_err(internal)?
    }

    async fn row(&self, user_id: i64) -> Result<Option<AvatarRow>, AppError> {
        let repo = self.repo.clone();
        self.read(move |conn| repo.get_on(conn, user_id)).await
    }

    /// Версии всех фото, в том числе стёртых и у заблокированных и удалённых
    /// пользователей (D-17).
    pub async fn snapshot(&self, caller: &Identity) -> Result<AvatarSnapshotDto, AppError> {
        let repo = self.repo.clone();
        let (rows, allowed) = self
            .read(move |conn| Ok((repo.list_on(conn)?, change_allowed_on(conn)?)))
            .await?;
        Ok(AvatarSnapshotDto {
            items: rows
                .into_iter()
                .map(|(user_id, rev, version)| AvatarItemDto {
                    user_id,
                    rev,
                    version,
                })
                .collect(),
            can_change: matches!(authorize_change(caller, None, allowed), Ok(Ok(_))),
            heic_supported: cfg!(feature = "heic"),
            max_bytes: AVATAR_MAX_BYTES as i64,
        })
    }

    /// Право менять фото: id цели или код отказа. Транспорт зовёт это ДО приёма
    /// тела; `save` проверяет право только в транзакции, после декодирования.
    pub async fn begin_change(
        &self,
        caller: &Identity,
        target: Option<i64>,
    ) -> Result<Result<i64, &'static str>, AppError> {
        let caller = caller.clone();
        self.read(
            move |conn| match authorize_change(&caller, target, change_allowed_on(conn)?)? {
                Ok(id) if !user_exists_on(conn, id)? => Ok(Err(USER_GONE)),
                verdict => Ok(verdict),
            },
        )
        .await
    }

    /// Ставит новое фото. `view` — размеры фото, которое видел пользователь.
    pub async fn save(
        &self,
        caller: &Identity,
        target: Option<i64>,
        bytes: Vec<u8>,
        view: Option<(u32, u32)>,
        crop: CropParams,
    ) -> Result<AvatarSaveDto, AppError> {
        let photo = heavy(move || {
            let source = match prepare_source(&bytes, view) {
                Ok(s) => s,
                Err(reject) => return Ok(Err(reject)),
            };
            let faces = render_faces(&source, &crop).map_err(invalid_crop)?;
            Ok::<_, AppError>(Ok(Photo {
                source: source.jpeg,
                large: faces.large,
                small: faces.small,
                crop,
            }))
        })
        .await??;
        match photo {
            Ok(photo) => self.store_photo(caller, target, photo, None).await,
            Err(reject) => Ok(rejected(reject.code())),
        }
    }

    /// Кадр стоящего фото для окна «Изменить». Доступен и при запрете.
    pub async fn crop_get(
        &self,
        caller: &Identity,
        target: Option<i64>,
    ) -> Result<AvatarCropDto, AppError> {
        let target = authorize_source(caller, target)?;
        let found = self.row(target).await?.and_then(|r| {
            Some(AvatarCropDto {
                reject_code: None,
                version: Some(r.file_key?),
                cx: r.crop_cx?,
                cy: r.crop_cy?,
                size: r.crop_size?,
                rotation: r.rotation,
            })
        });
        Ok(found.unwrap_or(AvatarCropDto {
            reject_code: Some(SOURCE_MISSING.to_string()),
            version: None,
            cx: 0.0,
            cy: 0.0,
            size: 0.0,
            rotation: 0,
        }))
    }

    /// Меняет кадр стоящего фото без повторной загрузки (D-07). `version` — фото,
    /// которое правит пользователь: если оно уже другое, `source_missing`.
    pub async fn crop_set(
        &self,
        caller: &Identity,
        target: Option<i64>,
        version: String,
        crop: CropParams,
    ) -> Result<AvatarSaveDto, AppError> {
        let target = match self.begin_change(caller, target).await? {
            Ok(id) => id,
            Err(code) => return Ok(rejected(code)),
        };
        let current = self.row(target).await?.and_then(|r| r.file_key);
        if current.as_deref() != Some(version.as_str()) {
            return Ok(rejected(SOURCE_MISSING));
        }
        let path = self.store.path(&version, AvatarKind::Source)?;
        let photo = heavy(move || {
            let jpeg = match std::fs::read(path) {
                Ok(b) => b,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Err(SOURCE_MISSING)),
                Err(e) => {
                    tracing::warn!(error = %e, "не удалось прочитать исходник аватарки");
                    return Ok(Err(STORAGE));
                }
            };
            let Ok(source) = source_from_stored(&jpeg) else {
                tracing::warn!("исходник аватарки повреждён");
                return Ok(Err(SOURCE_MISSING));
            };
            let faces = render_faces(&source, &crop).map_err(invalid_crop)?;
            Ok::<_, AppError>(Ok(Photo {
                source: source.jpeg,
                large: faces.large,
                small: faces.small,
                crop,
            }))
        })
        .await??;
        match photo {
            Ok(photo) => {
                self.store_photo(caller, Some(target), photo, Some(version))
                    .await
            }
            Err(code) => Ok(rejected(code)),
        }
    }

    /// Общий конец `save` и `crop_set`: файлы, транзакция, стирание, событие.
    /// `expected` — ключ, который обязан стоять к моменту записи.
    async fn store_photo(
        &self,
        caller: &Identity,
        target: Option<i64>,
        photo: Photo,
        expected: Option<String>,
    ) -> Result<AvatarSaveDto, AppError> {
        let svc = self.clone();
        let caller = caller.clone();
        detached(async move {
            let key = uuid::Uuid::new_v4().simple().to_string();
            let crop = AvatarCrop {
                cx: photo.crop.cx,
                cy: photo.crop.cy,
                size: photo.crop.size,
                rotation: photo.crop.rotation,
            };
            let store = svc.store.clone();
            let new_key = key.clone();
            let written = tokio::task::spawn_blocking(move || {
                store.write(&new_key, &photo.source, &photo.large, &photo.small)
            })
            .await
            .map_err(internal)?;
            if let Err(e) = written {
                // Путь временного файла в тексте ошибки содержит ключ.
                let error = e.to_string().replace(&key, "<ключ>");
                tracing::warn!(%error, "не удалось записать файлы аватарки");
                return Ok(rejected(STORAGE));
            }

            let repo = svc.repo.clone();
            let audit_repo = svc.audit_repo.clone();
            let now = svc.clock.unix_seconds();
            let new_key = key.clone();
            let outcome = svc
                .writer
                .execute(move |conn| {
                    let tx = conn.transaction().map_err(map_rusqlite)?;
                    let target = match authorize_change(&caller, target, change_allowed_on(&tx)?)? {
                        Ok(id) if user_exists_on(&tx, id)? => id,
                        Ok(_) => return Ok(Err(USER_GONE)),
                        Err(code) => return Ok(Err(code)),
                    };
                    let previous = repo.get_on(&tx, target)?.and_then(|r| r.file_key);
                    if expected.is_some() && expected != previous {
                        return Ok(Err(SOURCE_MISSING));
                    }
                    let notice = notice_for(&caller, target, "changed");
                    let rev = repo.set_photo_on(&tx, target, &new_key, &crop, notice, now)?;
                    audit_repo.insert(
                        &tx,
                        audit_entry("custom:avatar_changed", target, &caller, now),
                    )?;
                    tx.commit().map_err(map_rusqlite)?;
                    Ok(Ok((target, rev, previous)))
                })
                .await;
            let (target, rev, previous) = match outcome {
                Ok(Ok(saved)) => saved,
                Ok(Err(code)) => {
                    svc.erase_files(key).await;
                    return Ok(rejected(code));
                }
                Err(e) => {
                    svc.erase_files(key).await;
                    return Err(e);
                }
            };
            if let Some(previous) = previous {
                svc.erase_files(previous).await;
            }
            svc.notify_changed(target, rev, Some(key.clone()));
            Ok(AvatarSaveDto {
                reject_code: None,
                rev: Some(rev),
                version: Some(key),
            })
        })
        .await
    }

    /// Удаляет фото. Удалять нечего — успех без нового `rev`, события и
    /// уведомления.
    pub async fn delete(
        &self,
        caller: &Identity,
        target: Option<i64>,
    ) -> Result<AvatarSaveDto, AppError> {
        let svc = self.clone();
        let caller = caller.clone();
        detached(async move {
            let repo = svc.repo.clone();
            let audit_repo = svc.audit_repo.clone();
            let now = svc.clock.unix_seconds();
            let outcome = svc
                .writer
                .execute(move |conn| {
                    let tx = conn.transaction().map_err(map_rusqlite)?;
                    let target = match authorize_change(&caller, target, change_allowed_on(&tx)?)? {
                        Ok(id) if user_exists_on(&tx, id)? => id,
                        Ok(_) => return Ok(Err(USER_GONE)),
                        Err(code) => return Ok(Err(code)),
                    };
                    let row = repo.get_on(&tx, target)?;
                    let rev = row.as_ref().map(|r| r.rev);
                    let Some(previous) = row.and_then(|r| r.file_key) else {
                        return Ok(Ok((target, rev, None)));
                    };
                    let notice = notice_for(&caller, target, "deleted");
                    let rev = repo.clear_photo_on(&tx, target, notice, now)?;
                    audit_repo.insert(
                        &tx,
                        audit_entry("custom:avatar_deleted", target, &caller, now),
                    )?;
                    tx.commit().map_err(map_rusqlite)?;
                    Ok(Ok((target, Some(rev), Some(previous))))
                })
                .await?;
            let (target, rev, previous) = match outcome {
                Ok(done) => done,
                Err(code) => return Ok(rejected(code)),
            };
            if let (Some(rev), Some(previous)) = (rev, previous) {
                svc.erase_files(previous).await;
                svc.notify_changed(target, rev, None);
            }
            Ok(AvatarSaveDto {
                reject_code: None,
                rev,
                version: None,
            })
        })
        .await
    }

    /// Забирает уведомление о действии Администратора (D-20, D-21): второй вызов
    /// с любого устройства получит `None`. Запрет D-05 его не закрывает.
    pub async fn notice_take(&self, caller: &Identity) -> Result<AvatarNoticeDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Ok(AvatarNoticeDto { kind: None });
        };
        let repo = self.repo.clone();
        let kind = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                let kind = repo.take_notice_on(&tx, user_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(kind)
            })
            .await?;
        Ok(AvatarNoticeDto { kind })
    }

    /// Право на перевод HEIC: код отказа до приёма тела. Администратор готовит и
    /// чужое фото, в том числе без своего id.
    pub async fn begin_heic(
        &self,
        caller: &Identity,
    ) -> Result<Result<(), &'static str>, AppError> {
        if caller.role == Role::Admin {
            return Ok(Ok(()));
        }
        Ok(self.begin_change(caller, None).await?.map(|_| ()))
    }

    /// Переводит HEIC в JPEG для окна кадрирования; на сервере ничего не остаётся.
    pub async fn heic_convert(
        &self,
        caller: &Identity,
        bytes: Vec<u8>,
    ) -> Result<AvatarHeicDto, AppError> {
        let reject = |code: &str| AvatarHeicDto {
            reject_code: Some(code.to_string()),
            jpeg_base64: None,
        };
        if let Err(code) = self.begin_heic(caller).await? {
            return Ok(reject(code));
        }
        let converted = heavy(move || {
            let source = prepare_source(&bytes, None)?;
            Ok::<_, AvatarReject>(base64::engine::general_purpose::STANDARD.encode(source.jpeg))
        })
        .await?;
        Ok(match converted {
            Ok(jpeg) => AvatarHeicDto {
                reject_code: None,
                jpeg_base64: Some(jpeg),
            },
            Err(e) => reject(e.code()),
        })
    }

    /// Путь картинки для отдачи. Копии видны любому вошедшему, исходник — только
    /// владельцу и Администратору (D-07). Ключ прежнего фото — `NotFound`.
    pub async fn open_for_read(
        &self,
        caller: &Identity,
        user_id: i64,
        key: &str,
        kind: AvatarKind,
    ) -> Result<PathBuf, AppError> {
        if kind == AvatarKind::Source {
            authorize_source(caller, Some(user_id))?;
        }
        let not_found = || AppError::NotFound {
            entity: "avatar",
            id: user_id,
        };
        let current = self.row(user_id).await?.and_then(|r| r.file_key);
        if current.as_deref() != Some(key) {
            return Err(not_found());
        }
        let path = self.store.path(key, kind)?;
        match tokio::fs::metadata(&path).await {
            Ok(m) if m.is_file() => Ok(path),
            _ => Err(not_found()),
        }
    }

    /// Уборка при старте и раз в час: файлы без строки в БД старше [`SWEEP_AGE`]. Если ключи
    /// живых фото не прочитались, не удаляется ничего. Строки без файлов остаются.
    pub async fn sweep_orphans(&self) -> Result<usize, AppError> {
        let repo = self.repo.clone();
        let live = self.read(move |conn| repo.live_keys_on(conn)).await?;
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || {
            store.ensure_dirs()?;
            store
                .sweep(&live, SWEEP_AGE)
                .map_err(|e| AppError::Internal {
                    source_chain: format!("avatars sweep: {e}"),
                })
        })
        .await
        .map_err(internal)?
    }

    /// Стирает файлы фото. Неудачу добирает уборка сирот.
    async fn erase_files(&self, key: String) {
        let store = self.store.clone();
        match tokio::task::spawn_blocking(move || store.remove(&key)).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => tracing::warn!(error = %e, "не удалось стереть файлы аватарки"),
            Err(e) => tracing::warn!(error = %e, "стирание файлов аватарки прервано"),
        }
    }

    /// Единственное место отправки `AvatarChanged`; только после коммита.
    fn notify_changed(&self, user_id: i64, rev: i64, version: Option<String>) {
        let _ = self.ws_tx.send(WsEvent::AvatarChanged {
            user_id,
            rev,
            version,
        });
    }
}
