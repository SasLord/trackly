//! «Отошёл» в Link (D-05, D-06): нет ввода на компьютере или экран заблокирован.
//!
//! Наружу выходит только признак да/нет: ни время простоя, ни сведения о вводе и программах
//! на сервер не передаются.
//!
//! - Windows: `GetLastInputInfo` (ввод своего сеанса), блокировка — отказ `OpenInputDesktop`
//!   (отказывает и на запросе UAC: кратковременный «отошёл»).
//! - macOS: `CGEventSourceSecondsSinceLastEventType`, блокировка — словарь сеанса.
//! - Прочие ОС: простой не определяется, пользователь всегда «в сети».

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

/// Порог простоя (D-06), без настройки.
pub const IDLE_AWAY: Duration = Duration::from_secs(300);
/// Боевой период опроса ОС.
pub const ACTIVITY_PERIOD: Duration = Duration::from_secs(5);

/// Решение о пороге: блокировка действует сразу, простой — с [`IDLE_AWAY`].
pub fn is_away(idle: Duration, locked: bool) -> bool {
    locked || idle >= IDLE_AWAY
}

/// «Отошёл» по состоянию ОС прямо сейчас.
#[cfg(any(windows, target_os = "macos"))]
pub fn system_away() -> bool {
    // Блокировку не удалось прочитать (нет графического сеанса) — считаем, что её нет.
    let locked = crate::os_state::screen_locked().unwrap_or(false);
    is_away(platform::idle(), locked)
}

/// Простой на этой ОС не определяется: всегда «в сети».
#[cfg(not(any(windows, target_os = "macos")))]
pub fn system_away() -> bool {
    false
}

/// Простой по 32-битным отсчётам миллисекунд: счётчик переполняется, а отметка ввода не
/// обязана расти. Разница больше половины диапазона — отметка «из будущего», простоя нет.
#[cfg(any(windows, test))]
fn idle_from_ticks(now: u32, last_input: u32) -> Duration {
    let delta = now.wrapping_sub(last_input);
    if delta > u32::MAX / 2 {
        Duration::ZERO
    } else {
        Duration::from_millis(u64::from(delta))
    }
}

#[cfg(windows)]
mod platform {
    use std::time::Duration;

    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    pub(super) fn idle() -> Duration {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: структура локальна, `cbSize` задан.
        if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
            return Duration::ZERO;
        }
        // SAFETY: функция без указателей.
        super::idle_from_ticks(unsafe { GetTickCount() }, info.dwTime)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::time::Duration;

    /// `kCGEventSourceStateCombinedSessionState`.
    const COMBINED_SESSION: i32 = 0;
    /// `kCGAnyInputEventType`.
    const ANY_INPUT: u32 = u32::MAX;

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
    }

    pub(super) fn idle() -> Duration {
        // SAFETY: аргументы и результат по значению.
        let secs = unsafe { CGEventSourceSecondsSinceLastEventType(COMBINED_SESSION, ANY_INPUT) };
        Duration::try_from_secs_f64(secs).unwrap_or(Duration::ZERO)
    }
}

/// Опрашивать `source` раз в `period`; получатель видит только смену значения.
/// Задача кончается, когда получателей не осталось. Нужен контекст tokio.
pub fn spawn_activity_watch(
    source: Arc<dyn Fn() -> bool + Send + Sync>,
    period: Duration,
) -> watch::Receiver<bool> {
    let (tx, rx) = watch::channel(source());
    tokio::spawn(async move {
        loop {
            tokio::select! {
                () = tx.closed() => break,
                () = tokio::time::sleep(period) => {}
            }
            let away = source();
            tx.send_if_modified(|current| std::mem::replace(current, away) != away);
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    #[test]
    fn away_starts_at_five_minutes() {
        assert!(!is_away(Duration::from_secs(299), false));
        assert!(is_away(Duration::from_secs(300), false));
    }

    #[test]
    fn locked_screen_is_away_at_once() {
        assert!(is_away(Duration::ZERO, true));
    }

    #[test]
    fn ticks_survive_wraparound_and_future_marks() {
        assert_eq!(idle_from_ticks(5_000, 2_000), Duration::from_secs(3));
        assert_eq!(
            idle_from_ticks(1_000, u32::MAX - 999),
            Duration::from_secs(2)
        );
        assert_eq!(idle_from_ticks(1_000, 2_000), Duration::ZERO);
    }

    /// Дымовая проверка FFI: вызов не падает и не зависит от состояния экрана.
    #[test]
    fn system_probe_does_not_crash() {
        for _ in 0..3 {
            let _ = system_away();
        }
    }

    #[tokio::test(start_paused = true)]
    async fn watch_reports_only_changes() {
        let flag = Arc::new(AtomicBool::new(false));
        let source = flag.clone();
        let mut rx = spawn_activity_watch(
            Arc::new(move || source.load(Ordering::SeqCst)),
            ACTIVITY_PERIOD,
        );
        assert!(!*rx.borrow_and_update());
        tokio::time::sleep(ACTIVITY_PERIOD * 3).await;
        assert!(!rx.has_changed().expect("задача жива"));
        flag.store(true, Ordering::SeqCst);
        tokio::time::sleep(ACTIVITY_PERIOD).await;
        assert!(rx.has_changed().expect("задача жива"));
        assert!(*rx.borrow_and_update());
    }
}
