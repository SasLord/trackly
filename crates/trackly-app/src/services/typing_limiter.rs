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
/// Свой потолок `stop` в том же окне: ключ устройства задаёт клиент, и без потолка его смена
/// давала бы неограниченную рассылку (T-55.2-13). Отброшенный `stop` заменяет TTL получателя.
const USER_STOP_MAX: usize = 10;
/// Столько помнится последнее принятое состояние беседы.
const ENTRY_TTL: Duration = Duration::from_secs(60);
/// Набор другого устройства ещё жив столько (TTL строки у получателя, D-16): его `stop`
/// не гасит строку, пока соседнее устройство пользователя печатает (IN-01 ревью 55.2).
const DEVICE_LIVE: Duration = Duration::from_secs(6);
/// Устройств одного пользователя в одной беседе помнится не больше; лишнее вытесняет старейшее.
const DEVICES_MAX: usize = 8;

/// Решение по принятому сигналу.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Admit {
    /// Отброшен ограничителем: ничего не запомнено.
    Dropped,
    /// Запомнен, но не рассылается: `stop` устройства, пока другое устройство печатает.
    Silent,
    /// Запомнен и рассылается.
    Publish,
}

/// Устройство -> последний принятый сигнал.
type Devices = HashMap<String, (TypingState, Instant)>;

#[derive(Debug, Default)]
struct Inner {
    /// (пользователь, беседа) -> устройства с последним принятым сигналом.
    last: HashMap<(i64, i64), Devices>,
    /// Времена принятых не-stop сигналов пользователя в пределах окна.
    recent: HashMap<i64, Vec<Instant>>,
    /// То же для `stop`; отдельно, чтобы набор не вытеснял завершающий `stop`.
    recent_stops: HashMap<i64, Vec<Instant>>,
}

/// Достигнут ли потолок пользователя в окне.
fn at_cap(recent: &HashMap<i64, Vec<Instant>>, user: i64, max: usize, now: Instant) -> bool {
    recent.get(&user).is_some_and(|times| {
        times
            .iter()
            .filter(|at| now.duration_since(**at) < USER_WINDOW)
            .count()
            >= max
    })
}

impl Inner {
    fn would_drop(
        &self,
        user: i64,
        conv: i64,
        device: &str,
        state: TypingState,
        now: Instant,
    ) -> bool {
        let last = self.last.get(&(user, conv)).and_then(|d| d.get(device));
        if state == TypingState::Stop {
            return last.is_some_and(|(s, _)| *s == TypingState::Stop)
                || at_cap(&self.recent_stops, user, USER_STOP_MAX, now);
        }
        if last.is_some_and(|(s, at)| *s == state && now.duration_since(*at) < REPEAT_WINDOW) {
            return true;
        }
        at_cap(&self.recent, user, USER_MAX, now)
    }

    fn cleanup(&mut self, now: Instant) {
        self.last.retain(|_, devices| {
            devices.retain(|_, (_, at)| now.duration_since(*at) < ENTRY_TTL);
            !devices.is_empty()
        });
        for recent in [&mut self.recent, &mut self.recent_stops] {
            recent.retain(|_, times| {
                times.retain(|at| now.duration_since(*at) < USER_WINDOW);
                !times.is_empty()
            });
        }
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
        device: &str,
        state: TypingState,
        now: Instant,
    ) -> bool {
        self.lock().would_drop(user, conv, device, state, now)
    }

    /// Принимает сигнал устройства и запоминает его. `stop` не рассылается, пока другое
    /// устройство того же пользователя в этой беседе печатает (IN-01).
    pub(crate) fn admit(
        &self,
        user: i64,
        conv: i64,
        device: &str,
        state: TypingState,
        now: Instant,
    ) -> Admit {
        let mut inner = self.lock();
        inner.cleanup(now);
        if inner.would_drop(user, conv, device, state, now) {
            return Admit::Dropped;
        }
        let devices = inner.last.entry((user, conv)).or_default();
        if !devices.contains_key(device) && devices.len() >= DEVICES_MAX {
            if let Some(oldest) = devices
                .iter()
                .min_by_key(|(_, (_, at))| *at)
                .map(|(k, _)| k.clone())
            {
                devices.remove(&oldest);
            }
        }
        devices.insert(device.to_owned(), (state, now));
        let other_live = devices.iter().any(|(k, (s, at))| {
            k != device && *s != TypingState::Stop && now.duration_since(*at) < DEVICE_LIVE
        });
        if state != TypingState::Stop {
            inner.recent.entry(user).or_default().push(now);
            return Admit::Publish;
        }
        inner.recent_stops.entry(user).or_default().push(now);
        if other_live {
            Admit::Silent
        } else {
            Admit::Publish
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TypingState::{Sticker, Stop, Typing};

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    impl TypingLimiter {
        /// Принят и рассылается.
        fn ok(&self, user: i64, conv: i64, device: &str, state: TypingState, now: Instant) -> bool {
            self.admit(user, conv, device, state, now) == Admit::Publish
        }
    }

    /// IN-01: `stop` одного устройства не гасит строку, пока другое устройство того же
    /// пользователя печатает; последний `stop` рассылается.
    #[test]
    fn stop_of_one_device_is_silent_while_another_types() {
        let l = TypingLimiter::default();
        let t = Instant::now();
        assert!(l.ok(1, 7, "link", Typing, t));
        assert!(
            l.ok(1, 7, "tab", Typing, t + ms(100)),
            "второе устройство не повтор"
        );
        assert_eq!(l.admit(1, 7, "tab", Stop, t + ms(200)), Admit::Silent);
        assert!(l.ok(1, 7, "link", Stop, t + ms(300)), "последний stop");
        // Другое устройство замолчало без stop: его набор живёт 6 с, дальше stop рассылается.
        assert!(l.ok(1, 8, "link", Typing, t));
        assert_eq!(l.admit(1, 8, "tab", Stop, t + ms(5999)), Admit::Silent);
        assert!(l.ok(1, 8, "tab", Typing, t + ms(6000)));
        assert!(l.ok(1, 8, "tab", Stop, t + ms(6001)), "набор link устарел");
        // Устройства другого пользователя и другой беседы не мешают.
        assert!(l.ok(2, 9, "a", Typing, t));
        assert!(l.ok(3, 9, "b", Stop, t + ms(10)));
        assert!(l.ok(2, 10, "b", Stop, t + ms(10)));
    }

    #[test]
    fn devices_per_conversation_are_bounded() {
        let l = TypingLimiter::default();
        let t = Instant::now();
        for i in 0..(DEVICES_MAX as u64 + 5) {
            let _ = l.admit(1, 7, &format!("d{i}"), Stop, t + ms(i));
        }
        assert_eq!(l.lock().last[&(1, 7)].len(), DEVICES_MAX);
        assert!(
            !l.lock().last[&(1, 7)].contains_key("d0"),
            "вытесняется старейшее"
        );
    }

    #[test]
    fn same_state_repeats_once_per_second_per_conversation() {
        let l = TypingLimiter::default();
        let t = Instant::now();
        assert!(l.ok(1, 7, "", Typing, t));
        assert!(!l.ok(1, 7, "", Typing, t + ms(999)));
        assert!(l.ok(1, 8, "", Typing, t + ms(10)), "другая беседа");
        assert!(l.ok(2, 7, "", Typing, t + ms(10)), "другой пользователь");
        assert!(l.ok(1, 7, "", Sticker, t + ms(20)), "другое состояние");
        assert!(l.ok(1, 7, "", Sticker, t + ms(1020)));
    }

    #[test]
    fn stop_is_dropped_only_after_stop() {
        let l = TypingLimiter::default();
        let t = Instant::now();
        assert!(l.ok(1, 7, "", Stop, t));
        assert!(!l.ok(1, 7, "", Stop, t + ms(5000)));
        assert!(l.ok(1, 7, "", Typing, t + ms(5001)));
        assert!(l.ok(1, 7, "", Stop, t + ms(5002)));
        assert!(l.ok(1, 7, "", Typing, t + ms(5003)), "после stop - сразу");
    }

    #[test]
    fn user_cap_covers_all_conversations_but_not_stop() {
        let l = TypingLimiter::default();
        let t = Instant::now();
        for conv in 0..10 {
            assert!(l.ok(1, conv, "", Typing, t));
        }
        assert!(!l.ok(1, 10, "", Typing, t + ms(500)));
        assert!(l.ok(1, 0, "", Stop, t + ms(500)));
        assert!(l.ok(2, 10, "", Typing, t + ms(500)));
        assert!(l.ok(1, 10, "", Typing, t + ms(1000)));
    }

    /// T-55.2-13: смена ключа устройства не обходит потолок ни для `stop`, ни для набора.
    #[test]
    fn rotating_device_does_not_bypass_user_cap() {
        let l = TypingLimiter::default();
        let t = Instant::now();
        let burst = |state, conv, at| {
            (0..200)
                .filter(|i| l.ok(1, conv, &format!("d{i}"), state, at))
                .count()
        };
        assert_eq!(burst(Stop, 7, t), USER_STOP_MAX);
        assert!(
            l.would_drop(1, 8, "new", Stop, t),
            "отсекается до чтения БД, в любой беседе"
        );
        assert_eq!(burst(Typing, 9, t), USER_MAX, "потолки раздельные");
        assert!(l.ok(2, 7, "d0", Stop, t), "другой пользователь");
        assert!(l.ok(1, 8, "new", Stop, t + ms(1000)), "окно прошло");
    }

    #[test]
    fn would_drop_records_nothing() {
        let l = TypingLimiter::default();
        let t = Instant::now();
        assert!(!l.would_drop(1, 7, "", Typing, t));
        assert!(!l.would_drop(1, 7, "", Typing, t));
        assert!(l.ok(1, 7, "", Typing, t));
        assert!(l.would_drop(1, 7, "", Typing, t));
    }

    #[test]
    fn stale_entries_are_removed() {
        let l = TypingLimiter::default();
        let t = Instant::now();
        assert!(l.ok(1, 7, "", Typing, t));
        assert!(l.ok(2, 8, "", Typing, t + ms(61_000)));
        let inner = l.lock();
        assert_eq!(inner.last.len(), 1);
        assert_eq!(inner.recent.len(), 1);
    }
}
