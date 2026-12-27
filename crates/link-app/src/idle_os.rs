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
pub fn is_away(_idle: Duration, _locked: bool) -> bool {
    false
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
