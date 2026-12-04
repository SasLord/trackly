//! Оркестрация автообновления Link (D-06, D-07, D-08, D-09, D-12).
//!
//! Три триггера проверки: старт (со случайной задержкой), WS-сигнал `update_hint` (задержка
//! 0-2 мин, подряд идущие схлопываются) и редкий опрос. Скачанная сборка ставится только в
//! простое. Ничего не показывается сотруднику: ни окон, ни тостов, ни событий webview (D-07).
//! Все зависимости за трейтами, время идёт по tokio, поэтому тесты работают без Windows.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use link_proto::{UpdateTarget, LINK_DEVICE_BANNED};
use tokio::sync::{watch, Notify};
use tokio::task::JoinHandle;
use tokio::time::Instant;

use super::status::{reason_for_download_error, UpdateReasonKind, UpdateStateKind, UpdateStatus};
use super::{install_when_ready, is_idle, BusyGuard, IdleProbe, Installer, UpdateError};
use crate::backoff::Backoff;
use crate::http_client::HttpError;
use crate::runtime::AppControl;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Тайминги оркестрации (D-08). В тестах работают штатные значения на приостановленных часах.
#[derive(Debug, Clone, Copy)]
pub struct UpdateTimings {
    pub startup_min: Duration,
    pub startup_max: Duration,
    pub hint_max: Duration,
    pub poll_interval: Duration,
    pub poll_shift_max: Duration,
    pub idle_recheck: Duration,
    /// Единица паузы после ошибки: `Backoff` даёт 1..30 таких единиц.
    pub retry_unit: Duration,
    /// Пауза после ответа сервера 503 (занят раздачей, D-02), вместо `retry_unit` * backoff.
    pub busy_retry: Duration,
}

impl Default for UpdateTimings {
    fn default() -> Self {
        Self {
            startup_min: Duration::from_secs(30),
            startup_max: Duration::from_secs(120),
            hint_max: Duration::from_secs(2 * 60),
            poll_interval: Duration::from_secs(4 * 3600),
            poll_shift_max: Duration::from_secs(30 * 60),
            idle_recheck: Duration::from_secs(30),
            retry_unit: Duration::from_secs(60),
            busy_retry: Duration::from_secs(30),
        }
    }
}

/// Случайность. Реальная реализация на `uuid::Uuid::new_v4` (новых зависимостей нет).
pub trait Jitter: Send + Sync {
    /// Число в [0, 1].
    fn unit(&self) -> f64;
    fn range(&self, lo: Duration, hi: Duration) -> Duration {
        lo + hi.saturating_sub(lo).mul_f64(self.unit().clamp(0.0, 1.0))
    }
}

pub struct RandomJitter;

impl Jitter for RandomJitter {
    fn unit(&self) -> f64 {
        (uuid::Uuid::new_v4().as_u128() >> 75) as f64 / (1u128 << 53) as f64
    }
}

/// Сервер и файловая система: проверка, загрузка, выбор установщика.
pub trait UpdateSource: Send + Sync {
    fn check<'a>(
        &'a self,
        current: &'a str,
    ) -> BoxFuture<'a, Result<Option<UpdateTarget>, UpdateError>>;
    fn download<'a>(
        &'a self,
        target: &'a UpdateTarget,
    ) -> BoxFuture<'a, Result<PathBuf, UpdateError>>;
    fn installer(&self, target: &UpdateTarget) -> Box<dyn Installer>;
    /// Убрать оставшиеся от прошлых запусков файлы загрузок (IN-05). Вызывается один раз
    /// при старте задачи, пока ничего не скачано.
    fn cleanup_stale(&self) {}
}

/// Реальный источник: `LinkHttp` (тот же клиент и пин) + загрузка по `download_installer`.
pub struct HttpUpdateSource {
    pub http: Arc<crate::http_client::LinkHttp>,
    pub dir: PathBuf,
    pub keys: &'static [&'static str],
}

impl UpdateSource for HttpUpdateSource {
    fn check<'a>(
        &'a self,
        current: &'a str,
    ) -> BoxFuture<'a, Result<Option<UpdateTarget>, UpdateError>> {
        Box::pin(async move { Ok(self.http.check_update(current).await?) })
    }

    fn download<'a>(
        &'a self,
        target: &'a UpdateTarget,
    ) -> BoxFuture<'a, Result<PathBuf, UpdateError>> {
        Box::pin(super::download_installer(
            &self.http, target, &self.dir, self.keys,
        ))
    }

    fn cleanup_stale(&self) {
        super::clean_updates_dir(&self.dir);
    }

    #[cfg(windows)]
    fn installer(&self, target: &UpdateTarget) -> Box<dyn Installer> {
        Box::new(super::install::WindowsInstaller {
            sha256: target.sha256.clone(),
            size: target.size,
        })
    }

    #[cfg(not(windows))]
    fn installer(&self, _target: &UpdateTarget) -> Box<dyn Installer> {
        Box::new(super::install::UnsupportedInstaller)
    }
}

pub struct UpdateChecker {
    pub source: Arc<dyn UpdateSource>,
    pub probe: Arc<dyn IdleProbe>,
    pub busy: BusyGuard,
    pub control: Arc<dyn AppControl>,
    pub jitter: Arc<dyn Jitter>,
    pub hint: Arc<Notify>,
    /// Сигнал «обновить сейчас» (D-05): проверка без случайной задержки, установка по-прежнему только в простое.
    pub now: Arc<Notify>,
    pub current_version: String,
    pub timings: UpdateTimings,
    /// Последнее состояние обновления для канала устройства (D-09).
    pub status: Arc<watch::Sender<UpdateStatus>>,
}

struct Pending {
    target: UpdateTarget,
    path: PathBuf,
    /// Назначение подтверждено сервером после последнего `update_hint` (WR-03). Пока `false`,
    /// сборку не ставим: канал мог быть откачен.
    confirmed: bool,
}

/// Отбросить скачанную сборку вместе с файлом (она больше не назначена).
fn discard(pending: &mut Option<Pending>) {
    if let Some(p) = pending.take() {
        let _ = std::fs::remove_file(&p.path);
    }
}

/// Сервер ответил 503: занят массовой раздачей.
fn is_busy(e: &UpdateError) -> bool {
    matches!(e, UpdateError::Http(HttpError::Server(503)))
}

fn same_target(a: &UpdateTarget, b: &UpdateTarget) -> bool {
    a.sha256 == b.sha256 && a.version == b.version
}

/// Устройство запрещено или не зарегистрировано: опрашивать дальше нет смысла.
fn is_fatal(e: &UpdateError) -> bool {
    matches!(
        e,
        UpdateError::Http(HttpError::Api { status, code, .. })
            if *status == 401 || code.as_deref() == Some(LINK_DEVICE_BANNED)
    )
}

/// Ожидание до `at`; без срока не завершается.
async fn sleep_opt(at: Option<Instant>) {
    match at {
        Some(t) => tokio::time::sleep_until(t).await,
        None => std::future::pending().await,
    }
}

impl UpdateChecker {
    /// Обновить статус; приёмники будят только при реальном изменении.
    fn publish(&self, s: UpdateStatus) {
        self.status.send_if_modified(|cur| {
            if *cur == s {
                false
            } else {
                *cur = s;
                true
            }
        });
    }

    fn busy_delay(&self) -> Duration {
        self.timings.busy_retry
            + self
                .jitter
                .range(Duration::ZERO, self.timings.busy_retry / 2)
    }

    fn poll_delay(&self) -> Duration {
        self.timings.poll_interval
            + self
                .jitter
                .range(Duration::ZERO, self.timings.poll_shift_max)
    }

    /// Главный цикл. Возвращает управление, если установщик запущен (приложение выходит)
    /// либо устройство запрещено; иначе работает, пока задачу не отменят.
    pub async fn run(self) {
        let t = self.timings;
        self.source.cleanup_stale();
        let mut next_check = Instant::now() + self.jitter.range(t.startup_min, t.startup_max);
        let mut hint_at: Option<Instant> = None;
        let mut pending: Option<Pending> = None;
        let mut backoff = Backoff::new();
        // Пауза перед следующей перепроверкой перед установкой после сетевой ошибки.
        let mut recheck_after: Option<Instant> = None;

        loop {
            let check_at = hint_at.map_or(next_check, |h| h.min(next_check));
            let idle_at = pending.as_ref().map(|_| Instant::now() + t.idle_recheck);
            tokio::select! {
                () = self.hint.notified() => {
                    // Подряд идущие сигналы схлопываются в одну проверку.
                    // Назначение могло измениться: до новой проверки эту сборку не ставим (WR-03).
                    if let Some(p) = pending.as_mut() {
                        p.confirmed = false;
                    }
                    if hint_at.is_none() {
                        hint_at = Some(Instant::now() + self.jitter.range(Duration::ZERO, t.hint_max));
                    }
                }
                () = self.now.notified() => {
                    // D-05: без джиттера; сборку считаем неподтверждённой до ответа сервера (WR-03).
                    if let Some(p) = pending.as_mut() {
                        p.confirmed = false;
                    }
                    hint_at = Some(Instant::now());
                }
                () = tokio::time::sleep_until(check_at) => {
                    hint_at = None;
                    match self.check_once(&mut pending).await {
                        Ok(()) => {
                            backoff.reset();
                            next_check = Instant::now() + self.poll_delay();
                        }
                        Err(e) if is_fatal(&e) => {
                            tracing::warn!("проверка обновлений остановлена до следующего запуска: {e}");
                            return;
                        }
                        Err(e) => {
                            tracing::warn!("проверка обновлений не удалась: {e}");
                            if is_busy(&e) {
                                next_check = Instant::now() + self.busy_delay();
                            } else {
                                let wait = backoff.next_delay(self.jitter.unit()).as_secs_f64();
                                next_check = Instant::now() + t.retry_unit.mul_f64(wait);
                            }
                        }
                    }
                }
                () = sleep_opt(idle_at) => {
                    let ready = pending.as_ref().is_some_and(|p| p.confirmed)
                        && recheck_after.is_none_or(|t| Instant::now() >= t)
                        && is_idle(&*self.probe, &self.busy);
                    if ready {
                        // Перед самой установкой сверяемся с сервером: за часы ожидания канал
                        // могли откатить (WR-03). Ошибка сети: вслепую не ставим, повторим позже.
                        match self.source.check(&self.current_version).await {
                            Err(e) if is_fatal(&e) => {
                                tracing::warn!("проверка обновлений остановлена до следующего запуска: {e}");
                                return;
                            }
                            Err(e) => {
                                tracing::warn!("перепроверка перед установкой не удалась: {e}");
                                recheck_after = Some(Instant::now()
                                    + if is_busy(&e) { self.busy_delay() } else { t.retry_unit });
                                continue;
                            }
                            Ok(Some(cur))
                                if cur.version != self.current_version
                                    && pending.as_ref().is_some_and(|p| same_target(&p.target, &cur)) => {}
                            Ok(_) => {
                                // Назначение изменилось или снято: старую сборку не ставим.
                                discard(&mut pending);
                                next_check = Instant::now();
                                continue;
                            }
                        }
                        recheck_after = None;
                        // Проба и занятость могли измениться за время запроса.
                        if !is_idle(&*self.probe, &self.busy) {
                            continue;
                        }
                        let Some(p) = pending.as_ref() else { continue };
                        let installer = self.source.installer(&p.target);
                        let build = p.target.version.clone();
                        self.publish(UpdateStatus::with_state(UpdateStateKind::Installing, &build));
                        match install_when_ready(&*installer, &p.path, &*self.control).await {
                            Ok(()) => return,
                            Err(UpdateError::Unsupported) => return,
                            Err(e) => {
                                tracing::warn!("установка обновления не удалась: {e}");
                                self.publish(UpdateStatus::error(UpdateReasonKind::Install, &build));
                                pending = None;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Одна проверка: цель назначена и отличается от установленной (D-12) -> скачать.
    async fn check_once(&self, pending: &mut Option<Pending>) -> Result<(), UpdateError> {
        let Some(target) = self.source.check(&self.current_version).await? else {
            discard(pending);
            self.publish(UpdateStatus::default());
            return Ok(());
        };
        if target.version == self.current_version {
            discard(pending);
            self.publish(UpdateStatus::default());
            return Ok(());
        }
        if let Some(p) = pending.as_mut() {
            if same_target(&p.target, &target) {
                p.confirmed = true;
                return Ok(());
            }
        }
        // Цель сменилась: прежняя сборка уже не назначена. Её файл удалит успешная загрузка
        // новой (`download_installer`), а при неудаче pending не должен указывать на него.
        *pending = None;
        self.publish(UpdateStatus::with_state(
            UpdateStateKind::Downloading,
            &target.version,
        ));
        let path = match self.source.download(&target).await {
            Ok(p) => p,
            Err(e) => {
                self.publish(UpdateStatus::error(
                    reason_for_download_error(&e),
                    &target.version,
                ));
                return Err(e);
            }
        };
        self.publish(UpdateStatus::with_state(
            UpdateStateKind::Downloaded,
            &target.version,
        ));
        *pending = Some(Pending {
            target,
            path,
            confirmed: true,
        });
        Ok(())
    }
}

/// Запуск проверки обновлений только на Windows (D-09); иначе `None`.
pub fn spawn_if_supported(checker: UpdateChecker) -> Option<JoinHandle<()>> {
    if cfg!(not(windows)) {
        return None;
    }
    Some(tokio::spawn(checker.run()))
}
