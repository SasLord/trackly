//! PresenceHub — реестр живых соединений пользователей и вычисление их состояний
//! (Phase 55.2, D-01..D-04, D-12). Только память: хаб не знает про БД, список
//! годных учётных записей (`eligible`) ему передаёт вызывающий.
//!
//! Время везде приходит аргументом; единственное исключение — `Drop` у
//! [`PresenceGuard`], который берёт `Instant::now()`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::dto::im::PresenceState;

/// Пауза после потери последнего соединения до «не в сети» (D-04).
pub const PRESENCE_GRACE: Duration = Duration::from_secs(30);

/// Реестр присутствия.
#[derive(Debug, Default)]
pub struct PresenceHub;

/// Одно живое соединение: снимается в `Drop`.
#[derive(Debug)]
pub struct PresenceGuard;

impl PresenceGuard {
    pub fn set_away(&self, _away: bool) {}

    #[cfg(test)]
    fn close_at(self, _now: Instant) {}
}

impl PresenceHub {
    pub fn new() -> Self {
        Self
    }
    pub fn connect(self: &Arc<Self>, _user_id: i64) -> PresenceGuard {
        PresenceGuard
    }
    pub fn mark_started(&self, _now: Instant, _grace: Duration) {}
    pub fn snapshot(&self, _now: Instant, _eligible: &[i64]) -> Vec<(i64, PresenceState)> {
        Vec::new()
    }
    pub fn tick(&self, _now: Instant, _eligible: &[i64]) -> Vec<(i64, Option<PresenceState>)> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PresenceState::{Away, Offline, Online};

    fn hub() -> Arc<PresenceHub> {
        Arc::new(PresenceHub::new())
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn best_connection_wins() {
        let h = hub();
        let t = Instant::now();
        let _active = h.connect(1);
        let away = h.connect(1);
        away.set_away(true);
        assert_eq!(h.snapshot(t, &[1]), vec![(1, Online)]);
    }

    #[test]
    fn all_away_is_away_and_back() {
        let h = hub();
        let t = Instant::now();
        let a = h.connect(1);
        let b = h.connect(1);
        a.set_away(true);
        b.set_away(true);
        assert_eq!(h.snapshot(t, &[1]), vec![(1, Away)]);
        a.set_away(false);
        assert_eq!(h.snapshot(t, &[1]), vec![(1, Online)]);
    }

    #[test]
    fn offline_only_after_grace() {
        let h = hub();
        let t = Instant::now();
        let a = h.connect(1);
        let b = h.connect(2);
        b.set_away(true);
        a.close_at(t);
        b.close_at(t);
        assert_eq!(h.snapshot(t + secs(29), &[1, 2]), vec![(1, Online), (2, Away)]);
        assert_eq!(
            h.snapshot(t + secs(30), &[1, 2]),
            vec![(1, Offline), (2, Offline)]
        );
    }

    #[test]
    fn drop_keeps_state_during_grace() {
        let h = hub();
        let a = h.connect(1);
        drop(a);
        let now = Instant::now();
        assert_eq!(h.snapshot(now, &[1]), vec![(1, Online)]);
        assert_eq!(h.snapshot(now + PRESENCE_GRACE, &[1]), vec![(1, Offline)]);
    }

    #[test]
    fn reconnect_within_grace_gives_no_change() {
        let h = hub();
        let t = Instant::now();
        let a = h.connect(1);
        assert_eq!(h.tick(t, &[1]), vec![(1, Some(Online))]);
        a.close_at(t);
        assert!(h.tick(t + secs(10), &[1]).is_empty());
        let _b = h.connect(1);
        assert!(h.tick(t + secs(11), &[1]).is_empty());
        assert!(h.tick(t + secs(60), &[1]).is_empty());
    }

    #[test]
    fn ineligible_gives_single_null_then_silence() {
        let h = hub();
        let t = Instant::now();
        let _a = h.connect(1);
        let _never_published = h.connect(2);
        assert_eq!(h.tick(t, &[1]), vec![(1, Some(Online))]);
        assert_eq!(h.tick(t, &[]), vec![(1, None)]);
        assert!(h.tick(t, &[]).is_empty());
        assert!(h.snapshot(t, &[]).is_empty());
    }

    #[test]
    fn never_connected_is_hidden_until_grace_after_start() {
        let h = hub();
        let t = Instant::now();
        h.mark_started(t, secs(30));
        assert!(h.snapshot(t + secs(29), &[1]).is_empty());
        assert!(h.tick(t + secs(29), &[1]).is_empty());
        assert_eq!(h.tick(t + secs(30), &[1]), vec![(1, Some(Offline))]);
    }

    #[test]
    fn without_start_never_connected_is_offline() {
        let h = hub();
        assert_eq!(h.snapshot(Instant::now(), &[1]), vec![(1, Offline)]);
    }

    #[test]
    fn restart_forgets_disconnected_users() {
        let h = hub();
        let t = Instant::now();
        let a = h.connect(1);
        let _b = h.connect(2);
        h.tick(t, &[1, 2]);
        a.close_at(t);
        h.mark_started(t + secs(600), secs(30));
        assert_eq!(h.tick(t + secs(600), &[1, 2]), vec![(2, Some(Online))]);
        assert_eq!(h.tick(t + secs(630), &[1, 2]), vec![(1, Some(Offline))]);
    }

    #[test]
    fn repeated_tick_without_changes_is_empty() {
        let h = hub();
        let t = Instant::now();
        let a = h.connect(1);
        assert_eq!(
            h.tick(t, &[1, 2]),
            vec![(1, Some(Online)), (2, Some(Offline))]
        );
        assert!(h.tick(t, &[1, 2]).is_empty());
        a.set_away(true);
        assert_eq!(h.tick(t, &[1, 2]), vec![(1, Some(Away))]);
        assert!(h.tick(t, &[1, 2]).is_empty());
    }
}
