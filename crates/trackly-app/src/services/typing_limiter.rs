//! Ограничитель частоты сигналов набора (Phase 55.2-05, T-55.2-13): только память
//! процесса. Время передаётся аргументом, поэтому тесты обходятся без сна.
//!
//! [`TypingLimiter::would_drop`] отсекает лишнее до чтения БД и ничего не
//! запоминает; [`TypingLimiter::admit`] вызывается только после успешной проверки
//! доступа, повторяет проверку под тем же замком и запоминает принятый сигнал.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::dto::im::TypingState;

/// Повтор того же `typing`/`sticker` в одной беседе не чаще этого.
const REPEAT_WINDOW: Duration = Duration::from_secs(1);
/// Окно и потолок принятых не-stop сигналов одного пользователя.
const USER_WINDOW: Duration = Duration::from_secs(1);
const USER_MAX: usize = 10;
/// Столько помнится последнее принятое состояние беседы.
const ENTRY_TTL: Duration = Duration::from_secs(60);

#[derive(Debug, Default)]
struct Inner {
    /// (пользователь, беседа) -> последний принятый сигнал.
    last: HashMap<(i64, i64), (TypingState, Instant)>,
    /// Времена принятых не-stop сигналов пользователя в пределах окна.
    recent: HashMap<i64, Vec<Instant>>,
}

impl Inner {
    fn would_drop(&self, user: i64, conv: i64, state: TypingState, now: Instant) -> bool {
        let last = self.last.get(&(user, conv));
        if state == TypingState::Stop {
            return last.is_some_and(|(s, _)| *s == TypingState::Stop);
        }
        if last.is_some_and(|(s, at)| *s == state && now.duration_since(*at) < REPEAT_WINDOW) {
            return true;
        }
        self.recent.get(&user).is_some_and(|times| {
            times
                .iter()
                .filter(|at| now.duration_since(**at) < USER_WINDOW)
                .count()
                >= USER_MAX
        })
    }

    fn cleanup(&mut self, now: Instant) {
        self.last
            .retain(|_, (_, at)| now.duration_since(*at) < ENTRY_TTL);
        self.recent.retain(|_, times| {
            times.retain(|at| now.duration_since(*at) < USER_WINDOW);
            !times.is_empty()
        });
    }
}

#[derive(Debug, Default)]
pub(crate) struct TypingLimiter {
    inner: Mutex<Inner>,
}

impl TypingLimiter {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Будет ли сигнал отброшен; состояние не меняет.
    pub(crate) fn would_drop(
        &self,
        user: i64,
        conv: i64,
        state: TypingState,
        now: Instant,
    ) -> bool {
        self.lock().would_drop(user, conv, state, now)
    }

    /// Принимает сигнал и запоминает его; `false` - отброшен.
    pub(crate) fn admit(&self, user: i64, conv: i64, state: TypingState, now: Instant) -> bool {
        let mut inner = self.lock();
        inner.cleanup(now);
        if inner.would_drop(user, conv, state, now) {
            return false;
        }
        inner.last.insert((user, conv), (state, now));
        if state != TypingState::Stop {
            inner.recent.entry(user).or_default().push(now);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TypingState::{Sticker, Stop, Typing};

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    #[test]
    fn same_state_repeats_once_per_second_per_conversation() {
        let l = TypingLimiter::default();
        let t = Instant::now();
        assert!(l.admit(1, 7, Typing, t));
        assert!(!l.admit(1, 7, Typing, t + ms(999)));
        assert!(l.admit(1, 8, Typing, t + ms(10)), "другая беседа");
        assert!(l.admit(2, 7, Typing, t + ms(10)), "другой пользователь");
        assert!(l.admit(1, 7, Sticker, t + ms(20)), "другое состояние");
        assert!(l.admit(1, 7, Sticker, t + ms(1020)));
    }

    #[test]
    fn stop_is_dropped_only_after_stop() {
        let l = TypingLimiter::default();
        let t = Instant::now();
        assert!(l.admit(1, 7, Stop, t));
        assert!(!l.admit(1, 7, Stop, t + ms(5000)));
        assert!(l.admit(1, 7, Typing, t + ms(5001)));
        assert!(l.admit(1, 7, Stop, t + ms(5002)));
        assert!(l.admit(1, 7, Typing, t + ms(5003)), "после stop - сразу");
    }

    #[test]
    fn user_cap_covers_all_conversations_but_not_stop() {
        let l = TypingLimiter::default();
        let t = Instant::now();
        for conv in 0..10 {
            assert!(l.admit(1, conv, Typing, t));
        }
        assert!(!l.admit(1, 10, Typing, t + ms(500)));
        assert!(l.admit(1, 0, Stop, t + ms(500)));
        assert!(l.admit(2, 10, Typing, t + ms(500)));
        assert!(l.admit(1, 10, Typing, t + ms(1000)));
    }

    #[test]
    fn would_drop_records_nothing() {
        let l = TypingLimiter::default();
        let t = Instant::now();
        assert!(!l.would_drop(1, 7, Typing, t));
        assert!(!l.would_drop(1, 7, Typing, t));
        assert!(l.admit(1, 7, Typing, t));
        assert!(l.would_drop(1, 7, Typing, t));
    }

    #[test]
    fn stale_entries_are_removed() {
        let l = TypingLimiter::default();
        let t = Instant::now();
        assert!(l.admit(1, 7, Typing, t));
        assert!(l.admit(2, 8, Typing, t + ms(61_000)));
        let inner = l.lock();
        assert_eq!(inner.last.len(), 1);
        assert_eq!(inner.recent.len(), 1);
    }
}
