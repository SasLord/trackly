//! Спайк окна «поверх всех» (фаза 53, SC-53-4) — основа фазы 61, без поведения объявлений.
//!
//! Всё включается только переменной окружения [`SPIKE_ENV`]. Путей из сети или из webview,
//! включающих спайк, нет: флаг читается из окружения процесса один раз.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::notify::{Rect, BROWSER_ARGS};
use crate::os_state;

/// Переменная окружения, включающая спайк.
pub const SPIKE_ENV: &str = "TRACKLY_LINK_SPIKE_OVERLAY";
/// Префикс меток окон спайка: `announce-0`, `announce-1`, …
pub const LABEL_PREFIX: &str = "announce-";
/// Аварийный выход: все окна спайка уничтожаются через это время после показа.
pub const AUTO_CLOSE: Duration = Duration::from_secs(60);
/// Задержка пункта «показать через 10 с».
pub const SHOW_DELAY: Duration = Duration::from_secs(10);
/// Сколько ждать уничтожения прежних окон перед созданием новых с теми же метками.
const DESTROY_WAIT_STEP: Duration = Duration::from_millis(50);
const DESTROY_WAIT_STEPS: u32 = 40;

/// Включён только значением ровно «1».
pub fn flag_enabled(value: Option<&str>) -> bool {
    value == Some("1")
}

/// Флаг текущего процесса (читается один раз).
pub fn spike_enabled() -> bool {
    static FLAG: OnceLock<bool> = OnceLock::new();
    *FLAG.get_or_init(|| flag_enabled(std::env::var(SPIKE_ENV).ok().as_deref()))
}

/// Окно спайка по метке.
pub fn is_overlay_label(label: &str) -> bool {
    label.starts_with(LABEL_PREFIX)
}

/// Команду окна спайка принимаем только при включённом флаге и из окна `announce-*`.
pub fn caller_allowed(enabled: bool, label: &str) -> bool {
    enabled && is_overlay_label(label)
}

/// Пункты меню трея.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpikeAction {
    ShowNow,
    ShowDelayed,
    ShowOpaque,
    Remove,
    /// Окна не показываются, пишется только состояние ОС.
    RecordOnly,
}

impl SpikeAction {
    /// Порядок пунктов в меню.
    pub const ALL: [SpikeAction; 5] = [
        SpikeAction::ShowNow,
        SpikeAction::ShowDelayed,
        SpikeAction::ShowOpaque,
        SpikeAction::Remove,
        SpikeAction::RecordOnly,
    ];

    pub fn id(self) -> &'static str {
        match self {
            SpikeAction::ShowNow => "announce_now",
            SpikeAction::ShowDelayed => "announce_delayed",
            SpikeAction::ShowOpaque => "announce_opaque",
            SpikeAction::Remove => "announce_remove",
            SpikeAction::RecordOnly => "announce_record",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            SpikeAction::ShowNow => "Тест: показать сейчас",
            SpikeAction::ShowDelayed => "Тест: показать через 10 с",
            SpikeAction::ShowOpaque => "Тест: непрозрачный фон",
            SpikeAction::Remove => "Тест: убрать окно",
            SpikeAction::RecordOnly => "Тест: только записывать состояние (2 мин)",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }
}

/// Монитор: позиция и размер в физических пикселях.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorInfo {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
}

/// По прямоугольнику на каждый монитор целиком (вместе с панелью задач и строкой меню).
/// Координаты физические, поэтому масштаб монитора на них не влияет.
pub fn cover_rects(monitors: &[MonitorInfo]) -> Vec<Rect> {
    monitors
        .iter()
        .map(|m| Rect {
            x: m.x,
            y: m.y,
            width: m.width,
            height: m.height,
        })
        .collect()
}

/// Адрес страницы: режим «непрозрачный фон» передаётся в query.
pub fn page_url(opaque: bool) -> &'static str {
    if opaque {
        "announce.html?bg=opaque"
    } else {
        "announce.html"
    }
}

/// Состояние спайка.
#[derive(Debug, Default)]
struct Session {
    /// Номер последней просьбы: отложенный показ с устаревшим номером отменяется.
    request: u64,
    /// Номер набора окон: растёт только при их уничтожении. Автозакрытие привязано к нему,
    /// поэтому другие пункты меню его не отменяют.
    windows: u64,
    /// Автозакрытие текущего набора уже запущено.
    armed: bool,
    rects: Vec<(String, Rect)>,
}

impl Session {
    fn new_request(&mut self) -> u64 {
        self.request += 1;
        self.request
    }

    /// Набор окон уничтожается.
    fn drop_windows(&mut self) {
        self.windows += 1;
        self.armed = false;
        self.rects.clear();
    }

    /// Окно показано: вернуть номер набора, если автозакрытие нужно запустить.
    fn arm(&mut self) -> Option<u64> {
        if self.armed {
            return None;
        }
        self.armed = true;
        Some(self.windows)
    }

    fn rect_of(&self, label: &str) -> Option<Rect> {
        self.rects.iter().find(|(l, _)| l == label).map(|(_, r)| *r)
    }
}

static SESSION: Mutex<Session> = Mutex::new(Session {
    request: 0,
    windows: 0,
    armed: false,
    rects: Vec::new(),
});

fn session() -> MutexGuard<'static, Session> {
    SESSION.lock().unwrap_or_else(|p| p.into_inner())
}

/// Действие меню: обработчик события только ставит async-задачу (создание окна прямо из
/// обработчика на Windows взаимоблокируется).
pub fn run(app: &AppHandle, action: SpikeAction) {
    if !spike_enabled() {
        return;
    }
    os_state::start_session(app);
    let (delay, opaque) = match action {
        SpikeAction::ShowNow => (Duration::ZERO, false),
        SpikeAction::ShowDelayed => (SHOW_DELAY, false),
        SpikeAction::ShowOpaque => (Duration::ZERO, true),
        SpikeAction::Remove => {
            close_all(app);
            return;
        }
        SpikeAction::RecordOnly => return,
    };
    let request = session().new_request();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(delay).await;
        open(app, request, opaque).await;
    });
}

/// Мониторы в физических пикселях. Пустой список возможен (отключённый сеанс RDS).
pub fn monitors(app: &AppHandle) -> tauri::Result<Vec<MonitorInfo>> {
    Ok(app
        .available_monitors()?
        .iter()
        .map(|m| MonitorInfo {
            x: m.position().x,
            y: m.position().y,
            width: m.size().width,
            height: m.size().height,
            scale: m.scale_factor(),
        })
        .collect())
}

/// Заменить прежний набор окон новым: по окну на каждый монитор, все скрыты до [`ready`].
async fn open(app: AppHandle, request: u64, opaque: bool) {
    if session().request != request {
        return;
    }
    session().drop_windows();
    destroy_windows(&app);
    for _ in 0..DESTROY_WAIT_STEPS {
        if !app.webview_windows().keys().any(|l| is_overlay_label(l)) {
            break;
        }
        tokio::time::sleep(DESTROY_WAIT_STEP).await;
    }
    let monitors = match monitors(&app) {
        Ok(list) => list,
        Err(e) => {
            tracing::warn!("спайк: список мониторов недоступен: {e}");
            return;
        }
    };
    for (i, (rect, monitor)) in cover_rects(&monitors)
        .into_iter()
        .zip(&monitors)
        .enumerate()
    {
        let label = format!("{LABEL_PREFIX}{i}");
        {
            let mut s = session();
            if s.request != request {
                return;
            }
            s.rects.push((label.clone(), rect));
        }
        tracing::info!("спайк: {label} {rect:?}, масштаб {}", monitor.scale);
        match build_window(&app, &label, opaque) {
            Ok(window) => {
                place(&window, rect);
                // «Убрать окно» могли нажать, пока окно создавалось.
                if session().request != request {
                    let _ = window.destroy();
                    return;
                }
            }
            Err(e) => tracing::warn!("спайк: окно {label} не создано: {e}"),
        }
    }
}

fn build_window(app: &AppHandle, label: &str, opaque: bool) -> tauri::Result<WebviewWindow> {
    let url = WebviewUrl::App(PathBuf::from(page_url(opaque)));
    let b = WebviewWindowBuilder::new(app, label, url)
        .title("Trackly Link — тест")
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .shadow(false)
        // Фокус не запрашиваем, но окно остаётся фокусируемым: кнопка должна нажиматься.
        .focused(false)
        .accept_first_mouse(true)
        // Те же аргументы, что у остальных окон: иначе WebView2 не откроет тот же профиль.
        .additional_browser_args(BROWSER_ARGS);
    #[cfg(any(windows, target_os = "macos"))]
    let b = b.transparent(!opaque);
    b.build()
}

/// Растянуть на монитор. Второй проход нужен после переезда на монитор с другим DPI:
/// система пересчитывает размер при смене масштаба.
fn place(window: &WebviewWindow, rect: Rect) {
    for _ in 0..2 {
        let _ = window.set_position(PhysicalPosition::new(rect.x, rect.y));
        let _ = window.set_size(PhysicalSize::new(rect.width, rect.height));
    }
}

/// Страница окна готова: поставить на место, показать и запустить автозакрытие.
pub fn ready(window: &WebviewWindow) {
    let Some(rect) = session().rect_of(window.label()) else {
        return;
    };
    place(window, rect);
    if window.show().is_err() {
        return;
    }
    // После этого не вызывать `set_always_on_top` и `set_visible_on_all_workspaces`:
    // они перезапишут уровень и поведение окна.
    #[cfg(target_os = "macos")]
    raise_above_system(window);
    place(window, rect);
    let Some(generation) = session().arm() else {
        return;
    };
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(AUTO_CLOSE).await;
        if session().windows == generation {
            close_all(&app);
        }
    });
}

/// macOS без плагинов и приватных API (D-05): уровень выше строки меню и присутствие на всех
/// рабочих столах, в том числе рядом с чужим полноэкранным окном. Достаточно ли этого,
/// решает живая проверка.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn raise_above_system(window: &WebviewWindow) {
    use objc2_app_kit::{NSStatusWindowLevel, NSWindow, NSWindowCollectionBehavior};

    let target = window.clone();
    let queued = window.run_on_main_thread(move || {
        let Ok(ptr) = target.ns_window() else {
            tracing::warn!("спайк: NSWindow недоступен");
            return;
        };
        // SAFETY: замыкание выполняется на главном потоке; `target` держит окно, а указатель
        // из `ns_window` при живом окне ссылается на его NSWindow. Null отсеивается `as_ref`.
        let Some(ns) = (unsafe { ptr.cast::<NSWindow>().as_ref() }) else {
            return;
        };
        ns.setLevel(NSStatusWindowLevel + 1);
        ns.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary,
        );
    });
    if let Err(e) = queued {
        tracing::warn!("спайк: уровень окна не задан: {e}");
    }
}

/// `destroy`, а не `close`: запрос закрытия у окон спайка отменяется обработчиком в `main.rs`.
fn destroy_windows(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if is_overlay_label(&label) {
            let _ = window.destroy();
        }
    }
}

/// Уничтожить все окна `announce-*` и отменить отложенный показ.
pub fn close_all(app: &AppHandle) {
    {
        let mut s = session();
        s.new_request();
        s.drop_windows();
    }
    destroy_windows(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_is_off_unless_exactly_one() {
        assert!(flag_enabled(Some("1")));
        for v in [
            None,
            Some(""),
            Some("0"),
            Some("true"),
            Some(" 1"),
            Some("11"),
        ] {
            assert!(!flag_enabled(v), "{v:?}");
        }
    }

    #[test]
    fn caller_needs_flag_and_prefix() {
        assert!(caller_allowed(true, "announce-0"));
        assert!(!caller_allowed(false, "announce-0"));
        for label in ["main", "notify", "", "announce", "xannounce-0"] {
            assert!(!caller_allowed(true, label), "{label}");
        }
    }

    #[test]
    fn action_ids_round_trip() {
        for a in SpikeAction::ALL {
            assert_eq!(SpikeAction::from_id(a.id()), Some(a));
        }
        assert_eq!(SpikeAction::from_id("quit"), None);
    }

    fn monitor(x: i32, y: i32, width: u32, height: u32, scale: f64) -> MonitorInfo {
        MonitorInfo {
            x,
            y,
            width,
            height,
            scale,
        }
    }

    #[test]
    fn covers_every_monitor_entirely() {
        let list = [
            monitor(0, 0, 1920, 1080, 1.0),
            monitor(-2560, -360, 2560, 1440, 1.5),
            monitor(1920, 0, 3840, 2160, 2.0),
        ];
        let rect = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        assert_eq!(
            cover_rects(&list),
            vec![
                rect(0, 0, 1920, 1080),
                rect(-2560, -360, 2560, 1440),
                rect(1920, 0, 3840, 2160),
            ]
        );
        assert!(cover_rects(&[]).is_empty());
    }

    #[test]
    fn auto_close_is_armed_once_per_window_set() {
        assert_eq!(AUTO_CLOSE, Duration::from_secs(60));
        let mut s = Session::default();
        let first = s.arm().expect("первый показ запускает таймер");
        assert_eq!(s.arm(), None, "второе окно того же набора");
        s.new_request();
        assert_eq!(s.windows, first, "новая просьба не отменяет автозакрытие");
        s.drop_windows();
        assert_ne!(s.windows, first, "старый таймер не трогает новые окна");
        assert!(s.arm().is_some());
    }

    #[test]
    fn opaque_mode_goes_in_query() {
        assert_eq!(page_url(false), "announce.html");
        assert_eq!(page_url(true), "announce.html?bg=opaque");
    }

    /// Ветка `announce-*` в `on_window_event` отменяет закрытие и выходит раньше,
    /// чем закрытие дойдёт до политики главного окна (прятать в трей).
    fn overlay_branch_precedes_policy(src: &str) -> bool {
        let Some(start) = src.find(".on_window_event(") else {
            return false;
        };
        let body = &src[start..];
        let pos = |needle: &str| body.find(needle);
        match (
            pos("is_overlay_label(window.label())"),
            pos("api.prevent_close();"),
            pos("return;"),
            pos("apply_close_policy(&w"),
        ) {
            (Some(branch), Some(prevent), Some(ret), Some(policy)) => {
                branch < prevent && prevent < ret && ret < policy
            }
            _ => false,
        }
    }

    #[test]
    fn close_of_overlay_window_never_reaches_close_policy() {
        let src = include_str!("main.rs");
        assert!(overlay_branch_precedes_policy(src));

        // Мутация-перестановка: ветка после политики обязана краснить проверку.
        let start = src
            .find("            if link_app::overlay::")
            .expect("ветка");
        let end = start + src[start..].find("\n            }\n").expect("конец ветки") + 15;
        let branch = &src[start..end];
        let without = src.replacen(branch, "", 1);
        let after = "apply_close_policy(&w, api, tray_available);";
        let mutated = without.replacen(after, &format!("{after}\n{branch}"), 1);
        assert_ne!(mutated, src);
        assert!(mutated.contains(branch));
        assert!(!overlay_branch_precedes_policy(&mutated));
    }

    #[test]
    fn window_state_skips_overlay_windows() {
        let src = include_str!("main.rs");
        let start = src
            .find("tauri_plugin_window_state::Builder")
            .expect("плагин window-state");
        let builder = &src[start..start + src[start..].find(".build(),").expect("build")];
        assert!(builder.contains(".with_filter("), "{builder}");
        assert!(builder.contains("!link_app::overlay::is_overlay_label(label)"));
    }
}
