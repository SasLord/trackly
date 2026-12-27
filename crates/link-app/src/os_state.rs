//! Спайк окна «поверх всех» (фаза 53, SC-53-4, D-04): состояние ОС для отложенного показа.
//!
//! Раз в секунду в `spike-overlay.log` (каталог пользовательских данных Link) дописывается
//! строка с фиксированным набором полей: время UTC, состояние ОС, мониторы, фокус окна спайка
//! и число окон `announce-*`. Имя пользователя, имя компьютера, пути и заголовки окон не
//! читаются и не пишутся. Демонстрация экрана не определяется: надёжного способа нет.
//! Всё работает только за флагом [`overlay::spike_enabled`].

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::overlay::{self, MonitorInfo};

/// Имя файла лога.
pub const LOG_FILE: &str = "spike-overlay.log";
/// Период выборки.
pub const SAMPLE_PERIOD: Duration = Duration::from_secs(1);
/// Выборок в одной сессии (120 с).
pub const SESSION_SAMPLES: u32 = 120;

/// Имя значения `QUERY_USER_NOTIFICATION_STATE` (Windows).
pub fn quns_name(value: i32) -> &'static str {
    match value {
        1 => "NOT_PRESENT",
        2 => "BUSY",
        3 => "RUNNING_D3D_FULL_SCREEN",
        4 => "PRESENTATION_MODE",
        5 => "ACCEPTS_NOTIFICATIONS",
        6 => "QUIET_TIME",
        7 => "APP",
        _ => "UNKNOWN",
    }
}

/// Одна выборка: других полей в строке лога нет.
#[derive(Debug, Clone, Copy)]
pub struct Sample<'a> {
    pub time: &'a str,
    pub state: &'a str,
    /// `None` — список мониторов получить не удалось; пустой список — мониторов нет
    /// (например, отключённый сеанс RDS).
    pub monitors: Option<&'a [MonitorInfo]>,
    /// Фокус у одного из окон спайка.
    pub focused: bool,
    pub announce_windows: usize,
}

pub fn format_line(sample: &Sample<'_>) -> String {
    let mut line = format!("time={} state=[{}] monitors=", sample.time, sample.state);
    match sample.monitors {
        Some(list) => {
            let _ = write!(line, "{}", list.len());
            for m in list {
                let _ = write!(
                    line,
                    " [{}x{} at {},{} scale={}]",
                    m.width, m.height, m.x, m.y, m.scale
                );
            }
        }
        None => line.push('?'),
    }
    let focus = if sample.focused { "yes" } else { "no" };
    let _ = write!(line, " focus={focus} announce={}", sample.announce_windows);
    line
}

/// Дописать строку в лог каталога `dir`. Без флага (`enabled == false`) не создаётся ничего.
pub fn append_line(enabled: bool, dir: &Path, line: &str) -> std::io::Result<()> {
    if !enabled {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(LOG_FILE))?;
    writeln!(file, "{line}")
}

/// Номер текущей сессии: новая сессия вытесняет прежнюю, строки не дублируются.
static SESSION: AtomicU64 = AtomicU64::new(0);

/// Начать (или начать заново) 120-секундную сессию выборки.
pub fn start_session(app: &AppHandle) {
    if !overlay::spike_enabled() {
        return;
    }
    let dir = match crate::config::user_config_dir(app) {
        Ok(dir) => dir,
        Err(e) => {
            tracing::warn!("спайк: каталог лога недоступен: {e}");
            return;
        }
    };
    let session = SESSION.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut ticks = tokio::time::interval(SAMPLE_PERIOD);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        for _ in 0..SESSION_SAMPLES {
            ticks.tick().await;
            if SESSION.load(Ordering::SeqCst) != session {
                return;
            }
            let line = sample_line(&app).await;
            if let Err(e) = append_line(true, &dir, &line) {
                tracing::warn!("спайк: лог не записан: {e}");
                return;
            }
        }
    });
}

async fn sample_line(app: &AppHandle) -> String {
    let time = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    let state = platform::describe(app).await;
    let monitors = overlay::monitors(app).ok();
    let windows: Vec<_> = app
        .webview_windows()
        .into_iter()
        .filter(|(label, _)| overlay::is_overlay_label(label))
        .map(|(_, window)| window)
        .collect();
    format_line(&Sample {
        time: &time,
        state: &state,
        monitors: monitors.as_deref(),
        focused: windows.iter().any(|w| w.is_focused().unwrap_or(false)),
        announce_windows: windows.len(),
    })
}

#[cfg(any(windows, target_os = "macos"))]
pub(crate) use platform::screen_locked;

#[cfg(windows)]
mod platform {
    use tauri::AppHandle;
    use windows::Win32::System::StationsAndDesktops::{
        CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS,
    };
    use windows::Win32::UI::Shell::SHQueryUserNotificationState;

    /// Рабочий стол ввода чужой: экран блокировки или запрос UAC.
    pub(crate) fn screen_locked() -> Option<bool> {
        // SAFETY: полученный дескриптор сразу закрывается и никуда не передаётся.
        unsafe {
            match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
                Ok(handle) => {
                    let _ = CloseDesktop(handle);
                    Some(false)
                }
                Err(_) => Some(true),
            }
        }
    }

    /// `input_desktop=denied` — см. [`screen_locked`].
    pub(super) async fn describe(_app: &AppHandle) -> String {
        // SAFETY: функция без входных указателей, результат возвращается по значению.
        let quns = match unsafe { SHQueryUserNotificationState() } {
            Ok(state) => format!("{}({})", super::quns_name(state.0), state.0),
            Err(e) => format!("error({:#010x})", e.code().0),
        };
        let desktop = if screen_locked() == Some(true) {
            "denied"
        } else {
            "ok"
        };
        format!("quns={quns} input_desktop={desktop}")
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::{c_char, c_void, CStr};
    use std::time::Duration;

    use objc2_app_kit::{NSApp, NSApplicationPresentationOptions};
    use tauri::AppHandle;

    type CfRef = *const c_void;

    const UTF8: u32 = 0x0800_0100;
    const CF_NUMBER_INT: isize = 9;
    /// Недокументированный ключ: при разблокированном экране его в словаре нет.
    const LOCKED_KEY: &CStr = c"CGSSessionScreenIsLocked";

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGSessionCopyCurrentDictionary() -> CfRef;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFStringCreateWithCString(alloc: CfRef, text: *const c_char, encoding: u32) -> CfRef;
        fn CFDictionaryGetValue(dict: CfRef, key: CfRef) -> CfRef;
        fn CFGetTypeID(value: CfRef) -> usize;
        fn CFBooleanGetTypeID() -> usize;
        fn CFBooleanGetValue(value: CfRef) -> u8;
        fn CFNumberGetTypeID() -> usize;
        fn CFNumberGetValue(value: CfRef, kind: isize, out: *mut c_void) -> u8;
        fn CFRelease(value: CfRef);
    }

    /// `None` — графического сеанса нет или значение незнакомого типа. Из словаря сеанса
    /// читается только признак блокировки (там же лежит имя пользователя, оно не берётся).
    pub(crate) fn screen_locked() -> Option<bool> {
        // SAFETY: словарь и строка проверяются на null и освобождаются ровно один раз;
        // значение принадлежит словарю и читается до его освобождения, тип проверяется.
        unsafe {
            let dict = CGSessionCopyCurrentDictionary();
            if dict.is_null() {
                return None;
            }
            let key = CFStringCreateWithCString(std::ptr::null(), LOCKED_KEY.as_ptr(), UTF8);
            if key.is_null() {
                CFRelease(dict);
                return None;
            }
            let value = CFDictionaryGetValue(dict, key);
            let locked = if value.is_null() {
                Some(false)
            } else if CFGetTypeID(value) == CFBooleanGetTypeID() {
                Some(CFBooleanGetValue(value) != 0)
            } else if CFGetTypeID(value) == CFNumberGetTypeID() {
                let mut number: i32 = 0;
                let out = std::ptr::from_mut(&mut number).cast::<c_void>();
                (CFNumberGetValue(value, CF_NUMBER_INT, out) != 0).then_some(number != 0)
            } else {
                None
            };
            CFRelease(key);
            CFRelease(dict);
            locked
        }
    }

    /// Действующие в системе параметры показа (их задаёт активное приложение). AppKit
    /// читается только на главном потоке.
    async fn presentation(app: &AppHandle) -> Option<NSApplicationPresentationOptions> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            if let Some(mtm) = objc2::MainThreadMarker::new() {
                let _ = tx.send(NSApp(mtm).currentSystemPresentationOptions());
            }
        })
        .ok()?;
        tokio::time::timeout(Duration::from_millis(500), rx)
            .await
            .ok()?
            .ok()
    }

    pub(super) async fn describe(app: &AppHandle) -> String {
        let locked = match screen_locked() {
            Some(true) => "yes",
            Some(false) => "no",
            None => "unknown",
        };
        let presentation = match presentation(app).await {
            Some(options) => {
                let full = options.contains(NSApplicationPresentationOptions::FullScreen);
                format!(
                    "presentation={:#x} fullscreen={}",
                    options.0,
                    if full { "yes" } else { "no" }
                )
            }
            None => "presentation=unknown fullscreen=unknown".to_string(),
        };
        format!("screen_locked={locked} {presentation}")
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    use tauri::AppHandle;

    pub(super) async fn describe(_app: &AppHandle) -> String {
        "not_detected".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quns_names_cover_documented_values() {
        let names = [
            (1, "NOT_PRESENT"),
            (2, "BUSY"),
            (3, "RUNNING_D3D_FULL_SCREEN"),
            (4, "PRESENTATION_MODE"),
            (5, "ACCEPTS_NOTIFICATIONS"),
            (6, "QUIET_TIME"),
            (7, "APP"),
        ];
        for (value, name) in names {
            assert_eq!(quns_name(value), name);
        }
        for value in [-1, 0, 8, i32::MAX] {
            assert_eq!(quns_name(value), "UNKNOWN");
        }
    }

    #[test]
    fn line_has_only_the_fixed_fields() {
        let monitors = [
            MonitorInfo {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                scale: 1.0,
            },
            MonitorInfo {
                x: -2560,
                y: -360,
                width: 2560,
                height: 1440,
                scale: 1.5,
            },
        ];
        let line = format_line(&Sample {
            time: "2026-01-02T03:04:05Z",
            state: "quns=BUSY(2) input_desktop=ok",
            monitors: Some(&monitors),
            focused: true,
            announce_windows: 2,
        });
        assert_eq!(
            line,
            "time=2026-01-02T03:04:05Z state=[quns=BUSY(2) input_desktop=ok] monitors=2 \
             [1920x1080 at 0,0 scale=1] [2560x1440 at -2560,-360 scale=1.5] focus=yes announce=2"
        );
    }

    #[test]
    fn line_without_monitors() {
        let sample = |monitors| Sample {
            time: "t",
            state: "not_detected",
            monitors,
            focused: false,
            announce_windows: 0,
        };
        assert_eq!(
            format_line(&sample(Some(&[]))),
            "time=t state=[not_detected] monitors=0 focus=no announce=0"
        );
        assert_eq!(
            format_line(&sample(None)),
            "time=t state=[not_detected] monitors=? focus=no announce=0"
        );
    }

    #[test]
    fn nothing_is_written_without_flag() {
        let dir = tempfile::tempdir().expect("временный каталог");
        let target = dir.path().join("link");
        append_line(false, &target, "x").expect("без флага");
        assert!(!target.exists());
        append_line(true, &target, "first").expect("запись");
        append_line(true, &target, "second").expect("дозапись");
        let text = std::fs::read_to_string(target.join(LOG_FILE)).expect("лог");
        assert_eq!(text, "first\nsecond\n");
    }

    /// Дымовая проверка FFI: вызов не падает и не зависит от состояния экрана.
    #[cfg(target_os = "macos")]
    #[test]
    fn screen_lock_probe_does_not_crash() {
        for _ in 0..3 {
            let _ = platform::screen_locked();
        }
    }
}
