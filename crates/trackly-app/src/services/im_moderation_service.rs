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
use trackly_core::error::AppError;
use trackly_core::primitives::clock::Clock;
use trackly_infra::db::{pools::ReaderPool, writer_worker::WriterHandle};
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::im_moderation_sqlite::{NewModLogEntry, SqliteImModerationRepository};
use trackly_infra::repos::im_ops;

use super::attachment_store::AttachmentStore;

/// Срок бездействия режима, секунды (D-01). Единственный источник срока в продакшене.
pub const MODE_IDLE_SECS: i64 = 3600;

/// Ключ режима: сеанс браузера или десктоп (D-02).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ModKey {
    Session(String),
    Desktop,
}

impl ModKey {
    /// Канал, которым действует владелец ключа.
    pub fn via(&self) -> Via {
        match self {
            ModKey::Session(_) => Via::Browser,
            ModKey::Desktop => Via::Desktop,
        }
    }
}

/// Канал действия в журнале.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Browser,
    Desktop,
}

impl Via {
    pub fn as_str(self) -> &'static str {
        match self {
            Via::Browser => "browser",
            Via::Desktop => "desktop",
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
}

impl ModeOffReason {
    pub fn as_str(self) -> &'static str {
        match self {
            ModeOffReason::Button => "button",
            ModeOffReason::Timeout => "timeout",
            ModeOffReason::Logout => "logout",
            ModeOffReason::NoAdminRights => "no_admin_rights",
            ModeOffReason::Restart => "restart",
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

pub struct ImModerationService {
    pub writer: Arc<WriterHandle>,
    pub readers: Arc<ReaderPool>,
    /// Хранилище вложений: стирание файлов (план 07) идёт через него.
    pub store: Arc<AttachmentStore>,
    pub clock: Arc<dyn Clock + Send + Sync>,
    pub registry: Arc<ModerationRegistry>,
    repo: SqliteImModerationRepository,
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
        }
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
