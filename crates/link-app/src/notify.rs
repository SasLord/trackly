//! Своё уведомление Link (ALR-01, ALR-06): отдельное окно без рамки в углу рабочей области.
//!
//! Решения (`place`, `window_height`, `should_show`, `valid_action_kind`) чистые и
//! проверяются на macOS. Нативная часть (создание окна, показ без фокуса) тонкая.
//! Журнала нет намеренно: тексты уведомлений в журнал не попадают.

use serde_json::Value;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
};
use tauri::{WebviewWindowBuilder, Wry};

use crate::runtime::{show_and_focus, MAIN_WINDOW};

/// Метка окна уведомления.
pub const LABEL: &str = "notify";
/// Ширина окна: 360 карточка + 2 x 16 прозрачных поля (UI-SPEC §4.2).
pub const WIDTH_LOGICAL: f64 = 392.0;
/// Прозрачное поле вокруг стопки.
pub const PAD_LOGICAL: f64 = 16.0;
/// Высота плашки «Ещё N».
pub const MORE_BADGE_LOGICAL: f64 = 32.0;
/// Сколько карточек показывается одновременно.
pub const MAX_CARDS: usize = 3;
/// Аргументы WebView2: свои значения заменяют штатные, поэтому штатные повторены.
pub const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,IntensiveWakeUpThrottling --autoplay-policy=no-user-gesture-required";

/// Прямоугольник в физических пикселях.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

fn sane(v: f64, fallback: f64) -> f64 {
    if v.is_finite() && v > 0.0 {
        v
    } else {
        fallback
    }
}

/// Левый верхний угол окна: правый нижний угол окна = правый нижний угол рабочей области.
/// Поля 16 px входят в прозрачную часть окна, отступа нет.
pub fn place(work: Rect, scale: f64, w_logical: f64, h_logical: f64) -> (i32, i32) {
    let scale = sane(scale, 1.0);
    let w = (w_logical.max(0.0) * scale).round();
    let h = (h_logical.max(0.0) * scale).round();
    let w = if w.is_finite() { w } else { 0.0 };
    let h = if h.is_finite() { h } else { 0.0 };
    let right = work.x as i64 + work.width as i64;
    let bottom = work.y as i64 + work.height as i64;
    ((right - w as i64) as i32, (bottom - h as i64) as i32)
}

/// Высота окна: показанные карточки (не более трёх) + зазоры + плашка «Ещё N» + поля.
/// Пустая стопка даёт 0.
pub fn window_height(card_heights: &[f64], gap: f64) -> f64 {
    if card_heights.is_empty() {
        return 0.0;
    }
    let gap = if gap.is_finite() && gap > 0.0 {
        gap
    } else {
        0.0
    };
    let shown: Vec<f64> = card_heights
        .iter()
        .take(MAX_CARDS)
        .map(|h| if h.is_finite() && *h > 0.0 { *h } else { 0.0 })
        .collect();
    let mut total: f64 = shown.iter().sum::<f64>() + gap * (shown.len() as f64 - 1.0);
    if card_heights.len() > MAX_CARDS {
        total += gap + MORE_BADGE_LOGICAL;
    }
    total + 2.0 * PAD_LOGICAL
}

/// Потолок высоты окна, логические px (R-WR-03): три карточки с двухстрочным текстом
/// (по ~200 px с запасом), зазоры, плашка «Ещё N» и поля — меньше 720.
pub const MAX_HEIGHT_LOGICAL: f64 = 720.0;

/// Высота от страницы -> безопасная высота окна (R-WR-03). Нечисловое и неположительное
/// значение отвергается (`None`); прочее ограничено потолком и высотой рабочей области.
pub fn clamp_height(h_logical: f64, work_height_logical: f64) -> Option<f64> {
    if !h_logical.is_finite() || h_logical <= 0.0 {
        return None;
    }
    let work = sane(work_height_logical, MAX_HEIGHT_LOGICAL);
    Some(h_logical.min(MAX_HEIGHT_LOGICAL).min(work).max(1.0))
}

/// Окно показывается, только когда в стопке что-то есть.
pub fn should_show(count: u32) -> bool {
    count > 0
}

/// Белый список действий карточки (T-51-09-04).
pub fn valid_action_kind(kind: &str) -> bool {
    matches!(kind, "open" | "read" | "close" | "more")
}

/// Рабочая область монитора, где трей (иначе основного).
fn work_rect(app: &AppHandle) -> Option<(Rect, f64)> {
    let tray_pt = app
        .tray_by_id(crate::tray::TRAY_ID)
        .and_then(|t| t.rect().ok().flatten())
        .map(|r| {
            let p = r.position.to_physical::<f64>(1.0);
            let s = r.size.to_physical::<f64>(1.0);
            (p.x + s.width / 2.0, p.y + s.height / 2.0)
        });
    let monitor = tray_pt
        .and_then(|(x, y)| app.monitor_from_point(x, y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let wa = monitor.work_area();
    Some((
        Rect {
            x: wa.position.x,
            y: wa.position.y,
            width: wa.size.width,
            height: wa.size.height,
        },
        monitor.scale_factor(),
    ))
}

/// Лениво создаёт окно; потом оно только прячется (прогрев WebView2).
/// Окно создаётся скрытым и показывается только из [`resize`], когда страница
/// подтвердила готовность (`link_notify_ready`) и сообщила высоту содержимого.
pub fn ensure_window(app: &AppHandle) -> Option<WebviewWindow<Wry>> {
    if let Some(w) = app.get_webview_window(LABEL) {
        return Some(w);
    }
    let b = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("notify.html".into()))
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false)
        .resizable(false)
        .visible(false)
        .shadow(false)
        // macOS: окно без фокуса иначе глотает первый щелчок как активацию приложения —
        // «Прочитано»/«Закрыть» не срабатывали, а стопка уезжала тостом в главное окно.
        .accept_first_mouse(true)
        .inner_size(WIDTH_LOGICAL, 100.0)
        .additional_browser_args(BROWSER_ARGS);
    #[cfg(any(windows, target_os = "macos"))]
    let b = b.transparent(true);
    b.build().ok()
}

/// Рукопожатие окна уведомления (R-CR-01/U-CR-03).
///
/// Tauri не буферизует события для ещё не подписавшейся страницы, поэтому Rust хранит
/// последнее состояние стопки и шлёт событие только после `ready`. Страница забирает
/// накопленное состояние ответом на `link_notify_ready`. Показ — только из `on_resize`:
/// окно появляется, когда у него есть содержимое и известна высота (позиция ставится
/// до показа), и никогда не висит пустым прозрачным прямоугольником поверх всех окон.
#[derive(Debug, Default)]
pub struct Gate {
    ready: bool,
    want_visible: bool,
    latest: Option<Value>,
}

impl Gate {
    /// Новое состояние. `fresh_window` — окно только что создано (страница ещё не готова).
    /// Возвращает `true`, если событие можно слать сразу.
    pub fn on_state(&mut self, payload: Value, count: u32, fresh_window: bool) -> bool {
        if fresh_window {
            self.ready = false;
        }
        self.want_visible = should_show(count);
        self.latest = Some(payload);
        self.ready
    }

    /// Страница подписалась: отдаёт последнее состояние (или `null`).
    pub fn on_ready(&mut self) -> Value {
        self.ready = true;
        self.latest.clone().unwrap_or(Value::Null)
    }

    /// Страница сообщила высоту: показывать ли окно.
    pub fn may_show(&self) -> bool {
        self.ready && self.want_visible
    }

    /// Окно спрятано по просьбе страницы.
    pub fn on_hide(&mut self) {
        self.want_visible = false;
    }
}

static GATE: std::sync::Mutex<Gate> = std::sync::Mutex::new(Gate {
    ready: false,
    want_visible: false,
    latest: None,
});

fn gate() -> std::sync::MutexGuard<'static, Gate> {
    GATE.lock().unwrap_or_else(|p| p.into_inner())
}

/// Ставит окно в угол (низ закреплён) для текущей высоты.
pub fn reposition(app: &AppHandle, win: &WebviewWindow<Wry>, h_logical: f64) {
    let Some((work, scale)) = work_rect(app) else {
        return;
    };
    let scale = sane(scale, 1.0);
    let Some(h_logical) = clamp_height(h_logical, work.height as f64 / scale) else {
        return;
    };
    let (x, y) = place(work, scale, WIDTH_LOGICAL, h_logical);
    let _ = win.set_size(PhysicalSize::new(
        (WIDTH_LOGICAL * scale).round() as u32,
        (h_logical * scale).round() as u32,
    ));
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

/// Показ без перехвата ввода: `show()` и никакого перевода фокуса.
pub fn show_without_focus(win: &WebviewWindow<Wry>) {
    let _ = win.show();
}

/// Новое состояние стопки: запомнить, передать готовой странице, спрятать при пустой стопке.
/// Показ — только после высоты от страницы ([`resize`]).
pub fn apply_state(app: &AppHandle, payload: Value, count: u32) {
    let existing = app.get_webview_window(LABEL);
    if existing.is_none() && !should_show(count) {
        // Окна нет и показывать нечего: только запомнить, окно не создавать.
        gate().on_state(payload, count, false);
        return;
    }
    let fresh = existing.is_none();
    let Some(win) = existing.or_else(|| ensure_window(app)) else {
        return;
    };
    if !should_show(count) {
        let _ = win.hide();
    }
    // Событие шлётся под замком: порядок с ответом на `ready` сохраняется.
    let mut g = gate();
    if g.on_state(payload.clone(), count, fresh) {
        let _ = app.emit_to(LABEL, "link-notify-state", payload);
    }
}

/// Страница окна подписалась на события: вернуть ей последнее состояние.
pub fn ready() -> Value {
    gate().on_ready()
}

/// Окно само сообщает высоту; низ закреплён, стопка растёт вверх.
/// Окно показывается здесь, уже на месте и нужного размера.
pub fn resize(app: &AppHandle, height: f64) {
    if !height.is_finite() || height <= 0.0 {
        return;
    }
    if let Some(win) = app.get_webview_window(LABEL) {
        reposition(app, &win, height);
        if gate().may_show() {
            show_without_focus(&win);
        }
    }
}

pub fn hide(app: &AppHandle) {
    gate().on_hide();
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.hide();
    }
}

/// Действие карточки уходит главному окну; open/more открывают его.
pub fn forward_action(app: &AppHandle, kind: &str, key: &str) -> bool {
    if !valid_action_kind(kind) {
        return false;
    }
    let _ = app.emit_to(
        MAIN_WINDOW,
        "link-notify-action",
        serde_json::json!({ "kind": kind, "key": key }),
    );
    if matches!(kind, "open" | "more") {
        show_and_focus(app);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: i32, y: i32, w: u32, h: u32) -> Rect {
        Rect {
            x,
            y,
            width: w,
            height: h,
        }
    }

    #[test]
    fn place_table() {
        // (work, scale, h_logical, ожидаемый (x, y))
        let cases: &[(Rect, f64, f64, (i32, i32))] = &[
            // панель снизу, 100%
            (r(0, 0, 1920, 1040), 1.0, 100.0, (1528, 940)),
            // панель сверху
            (r(0, 40, 1920, 1040), 1.0, 100.0, (1528, 980)),
            // панель слева
            (r(48, 0, 1872, 1080), 1.0, 100.0, (1528, 980)),
            // панель справа
            (r(0, 0, 1872, 1080), 1.0, 100.0, (1480, 980)),
            // 150%
            (r(0, 0, 2880, 1560), 1.5, 100.0, (2292, 1410)),
            // 200%
            (r(0, 0, 3840, 2080), 2.0, 100.0, (3056, 1880)),
            // второй монитор слева (отрицательный x)
            (r(-1920, 0, 1920, 1040), 1.0, 100.0, (-392, 940)),
            // высота 0
            (r(0, 0, 1920, 1040), 1.0, 0.0, (1528, 1040)),
        ];
        for (work, scale, h, want) in cases {
            assert_eq!(
                place(*work, *scale, WIDTH_LOGICAL, *h),
                *want,
                "{work:?} {scale}"
            );
        }
    }

    #[test]
    fn place_bad_input_does_not_panic() {
        let w = r(0, 0, 1920, 1040);
        let _ = place(w, f64::NAN, WIDTH_LOGICAL, 100.0);
        let _ = place(w, 0.0, WIDTH_LOGICAL, 100.0);
        let _ = place(w, -2.0, WIDTH_LOGICAL, 100.0);
        let _ = place(w, 1.0, f64::NAN, f64::INFINITY);
        assert_eq!(place(w, f64::NAN, WIDTH_LOGICAL, 100.0), (1528, 940));
    }

    #[test]
    fn window_height_table() {
        assert_eq!(window_height(&[], 8.0), 0.0);
        assert_eq!(window_height(&[80.0], 8.0), 80.0 + 32.0);
        assert_eq!(window_height(&[80.0, 80.0], 8.0), 160.0 + 8.0 + 32.0);
        assert_eq!(window_height(&[80.0; 3], 8.0), 240.0 + 16.0 + 32.0);
        // четвёртая карточка не растит окно, добавляется плашка «Ещё N»
        assert_eq!(
            window_height(&[80.0; 5], 8.0),
            240.0 + 16.0 + 8.0 + MORE_BADGE_LOGICAL + 32.0
        );
        assert!(window_height(&[f64::NAN], 8.0).is_finite());
    }

    #[test]
    fn show_rule_and_actions() {
        assert!(!should_show(0));
        assert!(should_show(1));
        for k in ["open", "read", "close", "more"] {
            assert!(valid_action_kind(k));
        }
        assert!(!valid_action_kind("exec"));
        assert!(!valid_action_kind(""));
    }

    #[test]
    fn gate_buffers_until_ready_and_shows_only_after_resize() {
        let mut g = Gate::default();
        // Свежее окно: страница не подписана — событие не шлётся, показа нет.
        assert!(!g.on_state(serde_json::json!({"items": [1]}), 1, true));
        assert!(!g.may_show());
        // Пока страница грузится, пришло ещё одно состояние: хранится последнее.
        assert!(!g.on_state(serde_json::json!({"items": [1, 2]}), 2, false));
        assert_eq!(g.on_ready(), serde_json::json!({"items": [1, 2]}));
        // После ready показ разрешён (из resize), следующие состояния шлются сразу.
        assert!(g.may_show());
        assert!(g.on_state(serde_json::json!({"items": []}), 0, false));
        assert!(!g.may_show());
        assert!(g.on_state(serde_json::json!({"items": [3]}), 1, false));
        assert!(g.may_show());
        g.on_hide();
        assert!(!g.may_show());
        // Окно пересоздано: снова ждём ready.
        assert!(!g.on_state(serde_json::json!({"items": [4]}), 1, true));
        assert!(!g.may_show());
    }

    #[test]
    fn gate_ready_without_state_is_null() {
        let mut g = Gate::default();
        assert_eq!(g.on_ready(), Value::Null);
        assert!(!g.may_show());
    }

    #[test]
    fn clamp_height_table() {
        assert_eq!(clamp_height(100.0, 1040.0), Some(100.0));
        assert_eq!(clamp_height(1e12, 1040.0), Some(MAX_HEIGHT_LOGICAL));
        assert_eq!(clamp_height(f64::MAX, 1040.0), Some(MAX_HEIGHT_LOGICAL));
        // маленькая рабочая область ограничивает сильнее потолка
        assert_eq!(clamp_height(700.0, 500.0), Some(500.0));
        assert_eq!(clamp_height(0.5, 1040.0), Some(1.0));
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -5.0] {
            assert_eq!(clamp_height(bad, 1040.0), None, "{bad}");
        }
        // нечисловая рабочая область -> только потолок
        assert_eq!(clamp_height(5000.0, f64::NAN), Some(MAX_HEIGHT_LOGICAL));
        // окно с потолочной высотой целиком на экране
        let work = r(0, 0, 1920, 1040);
        let h = clamp_height(1e9, 1040.0).unwrap();
        let (_, y) = place(work, 1.0, WIDTH_LOGICAL, h);
        assert!(y >= 0, "{y}");
    }
}
