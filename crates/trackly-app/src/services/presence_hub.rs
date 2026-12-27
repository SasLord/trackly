//! PresenceHub — реестр живых соединений пользователей и вычисление их состояний
//! (Phase 55.2, D-01..D-04, D-12). Только память: хаб не знает про БД, список
//! годных учётных записей (`eligible`) ему передаёт вызывающий.
//!
//! Время везде приходит аргументом; единственное исключение — `Drop` у
//! [`PresenceGuard`], который берёт `Instant::now()`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::dto::im::PresenceState;

/// Пауза после потери последнего соединения до «не в сети» (D-04).
pub const PRESENCE_GRACE: Duration = Duration::from_secs(30);

#[derive(Debug, Default)]
struct UserConns {
    /// conn_id -> признак away.
    conns: HashMap<u64, bool>,
    /// Момент потери последнего соединения и состояние перед ней.
    lost: Option<(Instant, PresenceState)>,
}

#[derive(Debug)]
struct Inner {
    users: HashMap<i64, UserConns>,
    next_conn: u64,
    /// Что уже разослано: `tick` отдаёт только отличия от этого.
    published: HashMap<i64, PresenceState>,
    /// Момент запуска сервера (`mark_started`).
    started: Option<Instant>,
    grace: Duration,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            users: HashMap::new(),
            next_conn: 0,
            published: HashMap::new(),
            started: None,
            grace: PRESENCE_GRACE,
        }
    }
}

impl Inner {
    /// `None` — сказать пока нечего: сервер только что запущен, клиент ещё не подключился.
    fn state_of(&self, now: Instant, user_id: i64) -> Option<PresenceState> {
        let within = |since: Instant| now.saturating_duration_since(since) < self.grace;
        match self.users.get(&user_id) {
            Some(u) if !u.conns.is_empty() => Some(if u.conns.values().all(|away| *away) {
                PresenceState::Away
            } else {
                PresenceState::Online
            }),
            Some(u) => Some(match u.lost {
                Some((at, before)) if within(at) => before,
                _ => PresenceState::Offline,
            }),
            None if self.started.is_some_and(within) => None,
            None => Some(PresenceState::Offline),
        }
    }
}

/// Реестр присутствия.
#[derive(Debug, Default)]
pub struct PresenceHub {
    inner: Mutex<Inner>,
}

/// Одно живое соединение: снимается в `Drop`.
#[derive(Debug)]
pub struct PresenceGuard {
    hub: Arc<PresenceHub>,
    user_id: i64,
    conn_id: u64,
}

impl PresenceGuard {
    /// Соединение в простое (`true`) или снова активно (D-07).
    pub fn set_away(&self, away: bool) {
        let mut g = self.hub.lock();
        if let Some(flag) = g
            .users
            .get_mut(&self.user_id)
            .and_then(|u| u.conns.get_mut(&self.conn_id))
        {
            *flag = away;
        }
    }

    /// Закрытие с заданным моментом; повторное снятие в `Drop` ничего не делает.
    #[cfg(test)]
    fn close_at(self, now: Instant) {
        self.hub.disconnect(self.user_id, self.conn_id, now);
    }
}

impl Drop for PresenceGuard {
    fn drop(&mut self) {
        self.hub
            .disconnect(self.user_id, self.conn_id, Instant::now());
    }
}

impl PresenceHub {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Регистрирует соединение пользователя (активное, пока не сказано иное).
    pub fn connect(self: &Arc<Self>, user_id: i64) -> PresenceGuard {
        let mut g = self.lock();
        g.next_conn += 1;
        let conn_id = g.next_conn;
        let user = g.users.entry(user_id).or_default();
        user.conns.insert(conn_id, false);
        user.lost = None;
        PresenceGuard {
            hub: Arc::clone(self),
            user_id,
            conn_id,
        }
    }

    fn disconnect(&self, user_id: i64, conn_id: u64, now: Instant) {
        let mut g = self.lock();
        let Some(user) = g.users.get_mut(&user_id) else {
            return;
        };
        let Some(away) = user.conns.remove(&conn_id) else {
            return;
        };
        if user.conns.is_empty() {
            let before = if away {
                PresenceState::Away
            } else {
                PresenceState::Online
            };
            user.lost = Some((now, before));
        }
    }

    /// Запуск сервера: забываем отключённых и разосланное, чтобы не мигать серым,
    /// пока клиенты переподключаются.
    pub fn mark_started(&self, now: Instant, grace: Duration) {
        let mut g = self.lock();
        g.started = Some(now);
        g.grace = grace;
        g.users.retain(|_, u| !u.conns.is_empty());
        g.published.clear();
    }

    /// Текущие состояния годных пользователей.
    pub fn snapshot(&self, now: Instant, eligible: &[i64]) -> Vec<(i64, PresenceState)> {
        let g = self.lock();
        eligible
            .iter()
            .filter_map(|&id| g.state_of(now, id).map(|s| (id, s)))
            .collect()
    }

    /// Изменения относительно уже разосланного; `None` — пользователь перестал быть
    /// годным (D-12).
    pub fn tick(&self, now: Instant, eligible: &[i64]) -> Vec<(i64, Option<PresenceState>)> {
        let mut g = self.lock();
        let mut changes = Vec::new();
        for &id in eligible {
            let Some(state) = g.state_of(now, id) else {
                continue;
            };
            if g.published.insert(id, state) != Some(state) {
                changes.push((id, Some(state)));
            }
        }
        let keep: HashSet<i64> = eligible.iter().copied().collect();
        let mut gone: Vec<i64> = g
            .published
            .keys()
            .copied()
            .filter(|id| !keep.contains(id))
            .collect();
        gone.sort_unstable();
        for id in gone {
            g.published.remove(&id);
            changes.push((id, None));
        }
        changes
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
        assert_eq!(
            h.snapshot(t + secs(29), &[1, 2]),
            vec![(1, Online), (2, Away)]
        );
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
