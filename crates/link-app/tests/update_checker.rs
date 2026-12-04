//! Оркестрация автообновления (план 45-13): триггеры, ожидание простоя, остановка при запрете.
//! Время приостановлено (tokio test-util), фейки вместо сети, установщика и окна.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use link_app::http_client::HttpError;
use link_app::runtime::AppControl;
use link_app::update::checker::BoxFuture;
use link_app::update::{
    BusyGuard, IdleProbe, Installer, Jitter, UpdateChecker, UpdateError, UpdateReasonKind,
    UpdateSource, UpdateStateKind, UpdateStatus, UpdateTimings,
};
use link_proto::UpdateTarget;
use tokio::sync::Notify;

const CURRENT: &str = "1.0.0";

fn target(version: &str) -> UpdateTarget {
    UpdateTarget {
        version: version.into(),
        sha256: format!("{version:0<64}"),
        size: 10,
        descriptor: "{}".into(),
        signature: "sig".into(),
    }
}

#[derive(Default)]
struct FakeSource {
    checks: Mutex<VecDeque<Result<Option<UpdateTarget>, UpdateError>>>,
    downloads: Mutex<VecDeque<Result<PathBuf, UpdateError>>>,
    check_calls: AtomicUsize,
    download_calls: AtomicUsize,
    installs: Arc<AtomicUsize>,
    cleanups: AtomicUsize,
    fail_install: Arc<AtomicBool>,
}

impl FakeSource {
    fn script_check(&self, r: Result<Option<UpdateTarget>, UpdateError>) {
        self.checks.lock().unwrap().push_back(r);
    }
    fn script_download(&self, r: Result<PathBuf, UpdateError>) {
        self.downloads.lock().unwrap().push_back(r);
    }
    fn checks(&self) -> usize {
        self.check_calls.load(Ordering::SeqCst)
    }
    fn downloads(&self) -> usize {
        self.download_calls.load(Ordering::SeqCst)
    }
    fn installs(&self) -> usize {
        self.installs.load(Ordering::SeqCst)
    }
}

struct FakeInstaller(Arc<AtomicUsize>, Arc<AtomicBool>);

impl Installer for FakeInstaller {
    fn launch(&self, _installer: &Path) -> Result<(), UpdateError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        if self.1.load(Ordering::SeqCst) {
            return Err(UpdateError::Http(HttpError::Network));
        }
        Ok(())
    }
}

impl UpdateSource for FakeSource {
    fn check<'a>(
        &'a self,
        current: &'a str,
    ) -> BoxFuture<'a, Result<Option<UpdateTarget>, UpdateError>> {
        assert_eq!(current, CURRENT);
        self.check_calls.fetch_add(1, Ordering::SeqCst);
        let r = self.checks.lock().unwrap().pop_front().unwrap_or(Ok(None));
        Box::pin(async move { r })
    }

    fn download<'a>(
        &'a self,
        _target: &'a UpdateTarget,
    ) -> BoxFuture<'a, Result<PathBuf, UpdateError>> {
        self.download_calls.fetch_add(1, Ordering::SeqCst);
        let r = self
            .downloads
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Ok(PathBuf::from("x.exe")));
        Box::pin(async move { r })
    }

    fn installer(&self, _target: &UpdateTarget) -> Box<dyn Installer> {
        Box::new(FakeInstaller(
            self.installs.clone(),
            self.fail_install.clone(),
        ))
    }

    fn cleanup_stale(&self) {
        self.cleanups.fetch_add(1, Ordering::SeqCst);
    }
}

struct FakeProbe {
    hidden: AtomicBool,
    action: AtomicBool,
}

impl IdleProbe for FakeProbe {
    fn window_hidden(&self) -> bool {
        self.hidden.load(Ordering::SeqCst)
    }
    fn blocks_install(&self) -> bool {
        self.action.load(Ordering::SeqCst)
    }
}

/// Единственная точка воздействия на приложение — выход; окон и тостов в трейте нет (D-07).
#[derive(Default)]
struct FakeControl(Mutex<Vec<i32>>);

impl AppControl for FakeControl {
    fn exit(&self, code: i32) {
        self.0.lock().unwrap().push(code);
    }
}

/// Фиксированная случайность: середина диапазона.
struct MidJitter;

impl Jitter for MidJitter {
    fn unit(&self) -> f64 {
        0.5
    }
}

struct Rig {
    source: Arc<FakeSource>,
    probe: Arc<FakeProbe>,
    busy: BusyGuard,
    control: Arc<FakeControl>,
    hint: Arc<Notify>,
    now: Arc<Notify>,
    status: Arc<tokio::sync::watch::Sender<UpdateStatus>>,
    task: tokio::task::JoinHandle<()>,
}

/// Крайний случай: максимальная задержка диапазона.
struct MaxJitter;

impl Jitter for MaxJitter {
    fn unit(&self) -> f64 {
        1.0
    }
}

fn start(source: FakeSource, window_hidden: bool) -> Rig {
    start_with(source, window_hidden, Arc::new(MidJitter))
}

fn start_with(source: FakeSource, window_hidden: bool, jitter: Arc<dyn Jitter>) -> Rig {
    let source = Arc::new(source);
    let probe = Arc::new(FakeProbe {
        hidden: AtomicBool::new(window_hidden),
        action: AtomicBool::new(false),
    });
    let busy = BusyGuard::new();
    let control = Arc::new(FakeControl::default());
    let hint = Arc::new(Notify::new());
    let now = Arc::new(Notify::new());
    let status = Arc::new(tokio::sync::watch::channel(UpdateStatus::default()).0);
    let checker = UpdateChecker {
        source: source.clone(),
        probe: probe.clone(),
        busy: busy.clone(),
        control: control.clone(),
        jitter,
        hint: hint.clone(),
        now: now.clone(),
        current_version: CURRENT.into(),
        timings: UpdateTimings::default(),
        status: status.clone(),
    };
    let task = tokio::spawn(checker.run());
    Rig {
        source,
        probe,
        busy,
        control,
        hint,
        now,
        status,
        task,
    }
}

async fn adv(d: Duration) {
    tokio::task::yield_now().await;
    tokio::time::advance(d).await;
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
}

fn secs(s: u64) -> Duration {
    Duration::from_secs(s)
}

#[tokio::test(start_paused = true)]
async fn startup_check_runs_after_jitter_not_before() {
    let r = start(FakeSource::default(), true);
    adv(secs(29)).await;
    assert_eq!(r.source.checks(), 0, "раньше минимальной задержки нельзя");
    adv(secs(60)).await;
    assert_eq!(r.source.checks(), 1);
    r.task.abort();
}

#[tokio::test(start_paused = true)]
async fn hint_checks_after_jitter_and_collapses() {
    let r = start(FakeSource::default(), true);
    adv(secs(80)).await;
    assert_eq!(r.source.checks(), 1);
    r.hint.notify_one();
    adv(secs(1)).await;
    r.hint.notify_one();
    adv(secs(1)).await;
    r.hint.notify_one();
    adv(secs(30)).await;
    assert_eq!(r.source.checks(), 1, "задержка 0-2 мин ещё не вышла");
    adv(secs(40)).await;
    assert_eq!(
        r.source.checks(),
        2,
        "три сигнала подряд дают одну проверку"
    );
    adv(secs(900)).await;
    assert_eq!(r.source.checks(), 2);
    r.task.abort();
}

#[tokio::test(start_paused = true)]
async fn poll_runs_after_interval_plus_shift() {
    let r = start(FakeSource::default(), true);
    adv(secs(80)).await;
    assert_eq!(r.source.checks(), 1);
    adv(secs(4 * 3600)).await;
    assert_eq!(r.source.checks(), 1, "интервал со сдвигом ещё не вышел");
    adv(secs(20 * 60)).await;
    assert_eq!(r.source.checks(), 2);
    r.task.abort();
}

#[tokio::test(start_paused = true)]
async fn same_version_no_download_older_version_is_installed() {
    let s = FakeSource::default();
    s.script_check(Ok(Some(target(CURRENT))));
    let r = start(s, true);
    adv(secs(80)).await;
    assert_eq!(r.source.checks(), 1);
    assert_eq!(r.source.downloads(), 0, "версия та же: не скачиваем");
    assert_eq!(r.source.installs(), 0);
    r.task.abort();

    // D-12: назначенная версия СТАРШЕ установленной, всё равно ставим.
    let s = FakeSource::default();
    s.script_check(Ok(Some(target("0.9.0"))));
    s.script_check(Ok(Some(target("0.9.0")))); // перепроверка перед установкой
    let r = start(s, true);
    adv(secs(80)).await;
    assert_eq!(r.source.downloads(), 1);
    adv(secs(31)).await;
    assert_eq!(r.source.installs(), 1);
    assert_eq!(
        *r.control.0.lock().unwrap(),
        vec![0],
        "выход только после запуска"
    );
    assert!(
        r.task.is_finished(),
        "после запуска установщика задача завершается"
    );
}

#[tokio::test(start_paused = true)]
async fn install_waits_for_idle_exactly_once() {
    let s = FakeSource::default();
    s.script_check(Ok(Some(target("2.0.0"))));
    s.script_check(Ok(Some(target("2.0.0")))); // перепроверка перед установкой
    let r = start(s, false);
    adv(secs(80)).await;
    assert_eq!(r.source.downloads(), 1);
    adv(secs(600)).await;
    assert_eq!(r.source.installs(), 0, "окно видимо: не ставим");
    assert!(r.control.0.lock().unwrap().is_empty());

    // Окно скрыто, но сотрудник должен что-то сделать: тоже не простой.
    r.probe.hidden.store(true, Ordering::SeqCst);
    r.probe.action.store(true, Ordering::SeqCst);
    adv(secs(120)).await;
    assert_eq!(r.source.installs(), 0);

    // Занятость блокирует.
    r.probe.action.store(false, Ordering::SeqCst);
    let token = r.busy.acquire();
    adv(secs(120)).await;
    assert_eq!(r.source.installs(), 0);

    drop(token);
    adv(secs(31)).await;
    assert_eq!(r.source.installs(), 1);
    adv(secs(600)).await;
    assert_eq!(r.source.installs(), 1, "ровно один раз");
}

#[tokio::test(start_paused = true)]
async fn download_error_retries_by_backoff_without_install() {
    let s = FakeSource::default();
    s.script_check(Ok(Some(target("2.0.0"))));
    s.script_check(Ok(Some(target("2.0.0"))));
    s.script_check(Ok(Some(target("2.0.0")))); // перепроверка перед установкой
    s.script_download(Err(UpdateError::Http(HttpError::Network)));
    let r = start(s, true);
    adv(secs(80)).await;
    assert_eq!(r.source.downloads(), 1);
    assert_eq!(r.source.installs(), 0);
    assert_eq!(r.source.checks(), 1);
    adv(secs(30)).await;
    assert_eq!(r.source.checks(), 1, "повтор не раньше паузы");
    adv(secs(40)).await;
    assert_eq!(r.source.checks(), 2, "повтор после паузы");
    assert_eq!(r.source.downloads(), 2);
    adv(secs(31)).await;
    assert_eq!(r.source.installs(), 1);
}

#[tokio::test(start_paused = true)]
async fn banned_device_stops_the_task() {
    let s = FakeSource::default();
    s.script_check(Err(UpdateError::Http(HttpError::Api {
        status: 403,
        code: Some(link_proto::LINK_DEVICE_BANNED.into()),
        message: None,
    })));
    let r = start(s, true);
    adv(secs(80)).await;
    assert_eq!(r.source.checks(), 1);
    assert!(r.task.is_finished());
    r.hint.notify_one();
    adv(secs(5 * 3600)).await;
    assert_eq!(r.source.checks(), 1, "дальше не опрашиваем");
}

#[tokio::test(start_paused = true)]
async fn unauthorized_stops_the_task() {
    let s = FakeSource::default();
    s.script_check(Err(UpdateError::Http(HttpError::Api {
        status: 401,
        code: None,
        message: None,
    })));
    let r = start(s, true);
    adv(secs(80)).await;
    assert!(r.task.is_finished());
}

#[tokio::test(start_paused = true)]
async fn nothing_to_update_means_no_download_no_exit() {
    let r = start(FakeSource::default(), true);
    adv(secs(80)).await;
    adv(secs(10 * 3600)).await;
    assert_eq!(r.source.downloads(), 0);
    assert_eq!(r.source.installs(), 0);
    assert!(
        r.control.0.lock().unwrap().is_empty(),
        "D-07: приложение не трогаем"
    );
    r.task.abort();
}

#[tokio::test(start_paused = true)]
async fn cleanup_runs_once_at_start() {
    let r = start(FakeSource::default(), true);
    adv(secs(1)).await;
    assert_eq!(r.source.cleanups.load(Ordering::SeqCst), 1);
    adv(secs(5 * 3600)).await;
    assert_eq!(r.source.cleanups.load(Ordering::SeqCst), 1);
    r.task.abort();
}

/// WR-03: сборку скачали, канал откатили, простой наступил позже: отозванная НЕ ставится.
#[tokio::test(start_paused = true)]
async fn rolled_back_target_is_not_installed_after_idle() {
    let s = FakeSource::default();
    s.script_check(Ok(Some(target("2.0.0")))); // стартовая проверка: скачали
    s.script_check(Ok(None)); // перепроверка в простое: назначение снято
    let r = start(s, false);
    adv(secs(80)).await;
    assert_eq!(r.source.downloads(), 1);
    r.probe.hidden.store(true, Ordering::SeqCst);
    adv(secs(31)).await;
    assert_eq!(r.source.installs(), 0, "отозванная сборка не ставится");
    assert!(r.control.0.lock().unwrap().is_empty());
    adv(secs(600)).await;
    assert_eq!(r.source.installs(), 0);
    r.task.abort();
}

/// WR-03: канал переназначили на другую сборку: старая не ставится, скачивается новая.
#[tokio::test(start_paused = true)]
async fn retargeted_build_replaces_pending_before_install() {
    let s = FakeSource::default();
    s.script_check(Ok(Some(target("2.0.0"))));
    s.script_check(Ok(Some(target("1.5.0")))); // перепроверка: цель другая
    s.script_check(Ok(Some(target("1.5.0")))); // немедленная проверка со скачиванием
    s.script_check(Ok(Some(target("1.5.0")))); // перепроверка новой цели
    let r = start(s, false);
    adv(secs(80)).await;
    r.probe.hidden.store(true, Ordering::SeqCst);
    adv(secs(31)).await;
    assert_eq!(r.source.downloads(), 2, "новая цель скачана");
    adv(secs(31)).await;
    assert_eq!(r.source.installs(), 1);
}

/// WR-03: ошибка сети на перепроверке: вслепую не ставим, повторяем позже.
#[tokio::test(start_paused = true)]
async fn network_error_on_recheck_blocks_install_then_retries() {
    let s = FakeSource::default();
    s.script_check(Ok(Some(target("2.0.0"))));
    s.script_check(Err(UpdateError::Http(HttpError::Network)));
    s.script_check(Ok(Some(target("2.0.0")))); // повтор перепроверки
    let r = start(s, false);
    adv(secs(80)).await;
    r.probe.hidden.store(true, Ordering::SeqCst);
    adv(secs(31)).await;
    assert_eq!(r.source.checks(), 2);
    assert_eq!(r.source.installs(), 0, "без подтверждения не ставим");
    adv(secs(61)).await;
    assert_eq!(r.source.checks(), 3, "повтор перепроверки после паузы");
    assert_eq!(r.source.installs(), 1);
}

/// WR-03: hint делает сборку неподтверждённой: пока проверка не прошла, не ставим.
#[tokio::test(start_paused = true)]
async fn hint_makes_pending_unconfirmed_until_next_check() {
    let s = FakeSource::default();
    s.script_check(Ok(Some(target("2.0.0"))));
    s.script_check(Ok(None)); // проверка по hint: назначение снято
    let r = start(s, false);
    adv(secs(80)).await;
    assert_eq!(r.source.downloads(), 1);
    r.hint.notify_one();
    adv(secs(1)).await;
    r.probe.hidden.store(true, Ordering::SeqCst);
    adv(secs(30)).await;
    assert_eq!(r.source.installs(), 0, "до проверки по hint не ставим");
    adv(secs(700)).await;
    assert_eq!(r.source.checks(), 2);
    assert_eq!(r.source.installs(), 0, "назначение снято: не ставим");
    r.task.abort();
}

/// WR-03: цель сменилась, загрузка новой упала: pending на старую не остаётся.
#[tokio::test(start_paused = true)]
async fn failed_download_of_new_target_clears_pending() {
    let s = FakeSource::default();
    s.script_check(Ok(Some(target("2.0.0"))));
    s.script_check(Ok(Some(target("3.0.0"))));
    s.script_download(Ok(PathBuf::from("a.exe")));
    s.script_download(Err(UpdateError::Http(HttpError::Network)));
    let r = start(s, false);
    adv(secs(80)).await;
    r.hint.notify_one();
    adv(secs(700)).await;
    assert_eq!(r.source.downloads(), 2);
    r.probe.hidden.store(true, Ordering::SeqCst);
    adv(secs(40)).await;
    assert_eq!(r.source.installs(), 0, "старая сборка не должна ставиться");
    r.task.abort();
}

#[cfg(not(windows))]
#[tokio::test]
async fn spawn_if_supported_is_none_off_windows() {
    let checker = UpdateChecker {
        source: Arc::new(FakeSource::default()),
        probe: Arc::new(FakeProbe {
            hidden: AtomicBool::new(true),
            action: AtomicBool::new(false),
        }),
        busy: BusyGuard::new(),
        control: Arc::new(FakeControl::default()),
        jitter: Arc::new(MidJitter),
        hint: Arc::new(Notify::new()),
        now: Arc::new(Notify::new()),
        current_version: CURRENT.into(),
        timings: UpdateTimings::default(),
        status: Arc::new(tokio::sync::watch::channel(UpdateStatus::default()).0),
    };
    assert!(link_app::update::spawn_if_supported(checker).is_none());
}

/// D-04: страховка значений по умолчанию; D-02: разброс после hint 0-2 мин.
#[test]
fn default_timings_are_pinned() {
    let t = UpdateTimings::default();
    assert_eq!(t.hint_max, secs(120));
    assert_eq!(t.poll_interval, secs(4 * 3600));
    assert_eq!(t.idle_recheck, secs(30));
}

/// D-02: даже при максимальном джиттере hint срабатывает ровно через 2 минуты.
#[tokio::test(start_paused = true)]
async fn hint_with_max_jitter_fires_at_two_minutes() {
    let r = start_with(FakeSource::default(), true, Arc::new(MaxJitter));
    adv(secs(700)).await;
    let base = r.source.checks();
    r.hint.notify_one();
    adv(secs(119)).await;
    assert_eq!(r.source.checks(), base, "ещё нет 2 минут");
    adv(secs(2)).await;
    assert_eq!(r.source.checks(), base + 1);
    r.task.abort();
}

/// D-05: now запускает проверку сразу, даже при максимальном джиттере.
#[tokio::test(start_paused = true)]
async fn now_checks_immediately_without_jitter() {
    let r = start_with(FakeSource::default(), true, Arc::new(MaxJitter));
    adv(secs(700)).await;
    let base = r.source.checks();
    r.now.notify_one();
    adv(secs(1)).await;
    assert_eq!(r.source.checks(), base + 1);
    r.task.abort();
}

/// D-05/WR-03: now делает скачанную сборку неподтверждённой, а проверка подтверждает её
/// той же целью; установка только в простое, двойного скачивания нет.
#[tokio::test(start_paused = true)]
async fn now_unconfirms_then_reconfirms_without_second_download() {
    let s = FakeSource::default();
    s.script_check(Ok(Some(target("2.0.0"))));
    s.script_check(Ok(Some(target("2.0.0")))); // проверка по now
    s.script_check(Ok(Some(target("2.0.0")))); // перепроверка перед установкой
    let r = start(s, false);
    adv(secs(80)).await;
    assert_eq!(r.source.downloads(), 1);
    r.now.notify_one();
    adv(secs(1)).await;
    assert_eq!(r.source.checks(), 2);
    assert_eq!(r.source.downloads(), 1, "та же цель не скачивается дважды");
    assert_eq!(
        r.source.installs(),
        0,
        "окно не скрыто: принудительной установки нет"
    );
    r.probe.hidden.store(true, Ordering::SeqCst);
    adv(secs(31)).await;
    assert_eq!(r.source.installs(), 1);
}

/// D-05/WR-03: now, после которого цель снята, сборку не ставит.
#[tokio::test(start_paused = true)]
async fn now_with_revoked_target_never_installs() {
    let s = FakeSource::default();
    s.script_check(Ok(Some(target("2.0.0"))));
    s.script_check(Ok(None));
    let r = start(s, false);
    adv(secs(80)).await;
    r.now.notify_one();
    adv(secs(1)).await;
    r.probe.hidden.store(true, Ordering::SeqCst);
    adv(secs(61)).await;
    assert_eq!(r.source.installs(), 0);
    r.task.abort();
}

/// Open Question 3: ошибка установки сбрасывает pending; повтор ждёт обычного опроса.
#[tokio::test(start_paused = true)]
async fn install_failure_clears_pending_and_waits_for_poll() {
    let s = FakeSource::default();
    s.fail_install.store(true, Ordering::SeqCst);
    s.script_check(Ok(Some(target("2.0.0"))));
    s.script_check(Ok(Some(target("2.0.0"))));
    s.script_check(Ok(Some(target("2.0.0"))));
    let r = start(s, true);
    adv(secs(100)).await;
    adv(secs(31)).await;
    assert_eq!(r.source.installs(), 1, "попытка установки была");
    adv(secs(600)).await;
    assert_eq!(r.source.installs(), 1, "повторов до опроса нет");
    assert_eq!(r.source.downloads(), 1);
    r.source.fail_install.store(false, Ordering::SeqCst);
    adv(secs(5 * 3600)).await;
    assert_eq!(
        r.source.downloads(),
        2,
        "повторное скачивание на очередном опросе"
    );
    r.task.abort();
}

fn st(r: &Rig) -> UpdateStatus {
    r.status.borrow().clone()
}

fn err_st(reason: UpdateReasonKind, build: &str) -> UpdateStatus {
    UpdateStatus::error(reason, build)
}

/// D-09: успешное скачивание даёт downloaded с номером сборки.
#[tokio::test(start_paused = true)]
async fn status_downloaded_after_successful_download() {
    let s = FakeSource::default();
    s.script_check(Ok(Some(target("2.0.0"))));
    let r = start(s, false);
    assert_eq!(st(&r), UpdateStatus::default());
    adv(secs(80)).await;
    assert_eq!(
        st(&r),
        UpdateStatus::with_state(UpdateStateKind::Downloaded, "2.0.0")
    );
    r.task.abort();
}

/// Источник, чьё скачивание ждёт сигнала: виден промежуточный downloading.
struct GatedSource {
    gate: Arc<Notify>,
}

impl UpdateSource for GatedSource {
    fn check<'a>(
        &'a self,
        _c: &'a str,
    ) -> BoxFuture<'a, Result<Option<UpdateTarget>, UpdateError>> {
        Box::pin(async { Ok(Some(target("2.0.0"))) })
    }
    fn download<'a>(&'a self, _t: &'a UpdateTarget) -> BoxFuture<'a, Result<PathBuf, UpdateError>> {
        let g = self.gate.clone();
        Box::pin(async move {
            g.notified().await;
            Ok(PathBuf::from("x.exe"))
        })
    }
    fn installer(&self, _t: &UpdateTarget) -> Box<dyn Installer> {
        Box::new(FakeInstaller(
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicBool::new(false)),
        ))
    }
}

#[tokio::test(start_paused = true)]
async fn status_downloading_visible_during_download() {
    let gate = Arc::new(Notify::new());
    let status = Arc::new(tokio::sync::watch::channel(UpdateStatus::default()).0);
    let checker = UpdateChecker {
        source: Arc::new(GatedSource { gate: gate.clone() }),
        probe: Arc::new(FakeProbe {
            hidden: AtomicBool::new(false),
            action: AtomicBool::new(false),
        }),
        busy: BusyGuard::new(),
        control: Arc::new(FakeControl::default()),
        jitter: Arc::new(MidJitter),
        hint: Arc::new(Notify::new()),
        now: Arc::new(Notify::new()),
        current_version: CURRENT.into(),
        timings: UpdateTimings::default(),
        status: status.clone(),
    };
    let task = tokio::spawn(checker.run());
    adv(secs(80)).await;
    assert_eq!(
        *status.borrow(),
        UpdateStatus::with_state(UpdateStateKind::Downloading, "2.0.0")
    );
    gate.notify_one();
    adv(secs(1)).await;
    assert_eq!(
        *status.borrow(),
        UpdateStatus::with_state(UpdateStateKind::Downloaded, "2.0.0")
    );
    task.abort();
}

async fn download_error_status(e: UpdateError) -> UpdateStatus {
    let s = FakeSource::default();
    s.script_check(Ok(Some(target("2.0.0"))));
    s.script_download(Err(e));
    let r = start(s, false);
    adv(secs(80)).await;
    let out = st(&r);
    r.task.abort();
    out
}

#[tokio::test(start_paused = true)]
async fn status_error_reasons_map_by_error_kind() {
    use link_proto::VerifyError;
    let d = UpdateReasonKind::Download;
    let sg = UpdateReasonKind::Signature;
    assert_eq!(
        download_error_status(UpdateError::Http(HttpError::Network)).await,
        err_st(d, "2.0.0")
    );
    assert_eq!(
        download_error_status(UpdateError::SizeExceeded).await,
        err_st(d, "2.0.0")
    );
    assert_eq!(
        download_error_status(UpdateError::Io("x".into())).await,
        err_st(d, "2.0.0")
    );
    assert_eq!(
        download_error_status(UpdateError::HashMismatch).await,
        err_st(sg, "2.0.0")
    );
    let v: VerifyError = VerifyError::BadSignature;
    assert_eq!(
        download_error_status(UpdateError::Verify(v)).await,
        err_st(sg, "2.0.0")
    );
}

#[tokio::test(start_paused = true)]
async fn status_installing_then_install_error() {
    let s = FakeSource::default();
    s.fail_install.store(true, Ordering::SeqCst);
    s.script_check(Ok(Some(target("2.0.0"))));
    s.script_check(Ok(Some(target("2.0.0"))));
    let r = start(s, true);
    adv(secs(80)).await;
    adv(secs(40)).await;
    assert_eq!(r.source.installs(), 1);
    assert_eq!(st(&r), err_st(UpdateReasonKind::Install, "2.0.0"));
    r.task.abort();
}

#[tokio::test(start_paused = true)]
async fn status_resets_when_assignment_removed() {
    let s = FakeSource::default();
    s.script_check(Ok(Some(target("2.0.0"))));
    let r = start(s, false);
    adv(secs(80)).await;
    assert_eq!(st(&r).state, Some(UpdateStateKind::Downloaded));
    r.hint.notify_one();
    adv(secs(130)).await;
    assert_eq!(st(&r), UpdateStatus::default());
    r.task.abort();
}

/// D-02: 503 ждёт около 30 с, а не 60-секундную единицу backoff.
#[tokio::test(start_paused = true)]
async fn busy_503_retries_after_about_thirty_seconds() {
    let s = FakeSource::default();
    s.script_check(Err(UpdateError::Http(HttpError::Server(503))));
    let r = start(s, true);
    adv(secs(80)).await;
    assert_eq!(r.source.checks(), 1);
    // 30 с + джиттер до 15 с (середина = 7,5 с): к 38 с повтор уже был.
    adv(secs(40)).await;
    assert_eq!(r.source.checks(), 2, "повтор после 503 около 30 с");
    r.task.abort();
}

/// Прочая сетевая ошибка идёт прежним backoff: за 40 с повтора нет.
#[tokio::test(start_paused = true)]
async fn other_error_keeps_backoff() {
    let s = FakeSource::default();
    s.script_check(Err(UpdateError::Http(HttpError::Network)));
    let r = start(s, true);
    adv(secs(80)).await;
    assert_eq!(r.source.checks(), 1);
    adv(secs(40)).await;
    assert_eq!(r.source.checks(), 1, "backoff длиннее busy_retry");
    r.task.abort();
}

#[test]
fn busy_retry_default_is_thirty_seconds() {
    assert_eq!(UpdateTimings::default().busy_retry, secs(30));
}
