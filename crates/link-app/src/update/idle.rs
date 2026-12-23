//! Определение простоя (D-06): установка разрешена, только если окно скрыто, нет состояния,
//! в котором установка мешает сотруднику (мастер настройки, расхождение отпечатка, отзыв),
//! и нет занятости. `NeedsLogin` установку НЕ блокирует: устройство без входа сотрудника
//! иначе не обновилось бы никогда, включая сборку, чинящую вход (WR-02) (точка расширения для чата, Фаза 51).
//! D-03: окно входа, которое Link открыл сам, при видимом окне тоже простой, пока сотрудник
//! ничего не вводит (аренда активности формы [`FormActivity`] с TTL не жива).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::runtime::{Runtime, MAIN_WINDOW};
use crate::state::LinkState;

/// Счётчик «занятости»: пока есть живые токены, обновлять нельзя.
#[derive(Clone, Default)]
pub struct BusyGuard(Arc<AtomicUsize>);

/// RAII-токен занятости: счётчик снижается в `Drop`.
pub struct BusyToken(Arc<AtomicUsize>);

impl BusyGuard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn acquire(&self) -> BusyToken {
        self.0.fetch_add(1, Ordering::SeqCst);
        BusyToken(self.0.clone())
    }

    pub fn count(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

impl Drop for BusyToken {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// TTL аренды активности формы: зависший webview не блокирует обновления навсегда.
pub const FORM_ACTIVITY_TTL: Duration = Duration::from_secs(120);

/// Аренда активности формы входа: webview сообщает, что сотрудник вводит данные.
#[derive(Default)]
pub struct FormActivity(Mutex<Option<Instant>>);

impl FormActivity {
    pub fn new() -> Self {
        Self::default()
    }

    /// `active = true` продлевает аренду от `now`; `false` сбрасывает сразу.
    pub fn report(&self, active: bool, now: Instant) {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        *g = if active { Some(now) } else { None };
    }

    pub fn is_active(&self, now: Instant) -> bool {
        let g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        match *g {
            Some(t) => now.saturating_duration_since(t) < FORM_ACTIVITY_TTL,
            None => false,
        }
    }
}

/// Окно входа не тронуто: состояние `NeedsLogin` и форма не активна (D-03).
pub fn login_window_untouched(state: &LinkState, form_active: bool) -> bool {
    matches!(state, LinkState::NeedsLogin { .. }) && !form_active
}

pub trait IdleProbe: Send + Sync {
    fn window_hidden(&self) -> bool;
    /// Видимое окно входа без ввода (D-03) считается простоем.
    fn login_window_untouched(&self) -> bool {
        false
    }
    /// Состояние, в котором установка мешает сотруднику (см. [`state_blocks_install`]).
    fn blocks_install(&self) -> bool;
}

/// Блокирует ли состояние установку при скрытом окне. Ждущий входа (`NeedsLogin`) не блокирует:
/// окно скрыто, ввода в процессе нет. Мастер настройки и решения по отпечатку/отзыву блокируют.
pub fn state_blocks_install(state: &LinkState) -> bool {
    matches!(
        state,
        LinkState::NeedsSetup | LinkState::PinMismatch { .. } | LinkState::Revoked { .. }
    )
}

/// Простой: окно скрыто И состояние не блокирует установку И нет занятости.
pub fn is_idle(probe: &dyn IdleProbe, busy: &BusyGuard) -> bool {
    (probe.window_hidden() || probe.login_window_untouched())
        && !probe.blocks_install()
        && busy.count() == 0
}

/// Реальная проба поверх Tauri: окно `main` не видимо или свёрнуто.
pub struct TauriIdleProbe(pub AppHandle);

impl IdleProbe for TauriIdleProbe {
    fn window_hidden(&self) -> bool {
        match self.0.get_webview_window(MAIN_WINDOW) {
            Some(w) => !w.is_visible().unwrap_or(true) || w.is_minimized().unwrap_or(false),
            None => true,
        }
    }

    fn login_window_untouched(&self) -> bool {
        let Some(rt) = self.0.try_state::<Runtime>() else {
            return false;
        };
        // Нет FormActivity в managed state: считаем форму активной (безопасная сторона).
        let form_active = self
            .0
            .try_state::<FormActivity>()
            .map(|f| f.is_active(Instant::now()))
            .unwrap_or(true);
        login_window_untouched(&rt.sink.current().state, form_active)
    }

    fn blocks_install(&self) -> bool {
        self.0
            .try_state::<Runtime>()
            .map(|rt| state_blocks_install(&rt.sink.current().state))
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{LinkUserView, LoginMethod};

    struct P(bool, LinkState, bool);
    impl IdleProbe for P {
        fn window_hidden(&self) -> bool {
            self.0
        }
        fn login_window_untouched(&self) -> bool {
            login_window_untouched(&self.1, self.2)
        }
        fn blocks_install(&self) -> bool {
            state_blocks_install(&self.1)
        }
    }

    fn states() -> Vec<(&'static str, LinkState, bool)> {
        // (имя, состояние, ожидается ли «блокирует установку»)
        vec![
            ("Starting", LinkState::Starting, false),
            ("NeedsSetup", LinkState::NeedsSetup, true),
            (
                "PinMismatch",
                LinkState::PinMismatch {
                    server: "s".into(),
                    expected: "a".into(),
                    got: "b".into(),
                },
                true,
            ),
            (
                "NeedsLogin",
                LinkState::NeedsLogin {
                    reason: None,
                    can_retry_sso: false,
                    after_logout: false,
                    server: "s".into(),
                },
                false,
            ),
            ("Revoked", LinkState::Revoked { server: "s".into() }, true),
            (
                "Connected",
                LinkState::Connected {
                    user: LinkUserView {
                        id: 1,
                        display_name: "Иванов И.И.".into(),
                        login: "ivanov".into(),
                        can_moderate: false,
                    },
                    method: LoginMethod::Password,
                    server: "s".into(),
                },
                false,
            ),
            ("Offline", LinkState::Offline { server: "s".into() }, false),
        ]
    }

    /// Таблица истинности: каждое состояние x видимость окна (WR-02).
    #[test]
    fn is_idle_truth_table() {
        let busy = BusyGuard::new();
        for (name, st, blocks) in states() {
            for hidden in [true, false] {
                for form in [true, false] {
                    let untouched = name == "NeedsLogin" && !form;
                    let expected = (hidden || untouched) && !blocks;
                    assert_eq!(
                        is_idle(&P(hidden, st.clone(), form), &busy),
                        expected,
                        "{name}, окно скрыто = {hidden}, форма активна = {form}"
                    );
                }
            }
        }
    }

    #[test]
    fn needs_login_with_hidden_window_is_idle() {
        let (_, st, _) = states().into_iter().find(|s| s.0 == "NeedsLogin").unwrap();
        assert!(is_idle(&P(true, st, false), &BusyGuard::new()));
    }

    #[test]
    fn busy_blocks_every_state() {
        let busy = BusyGuard::new();
        let _t = busy.acquire();
        for (name, st, _) in states() {
            assert!(!is_idle(&P(true, st, false), &busy), "{name}");
        }
    }

    fn needs_login() -> LinkState {
        states()
            .into_iter()
            .find(|s| s.0 == "NeedsLogin")
            .unwrap()
            .1
    }

    #[test]
    fn login_window_untouched_rule() {
        assert!(login_window_untouched(&needs_login(), false));
        assert!(!login_window_untouched(&needs_login(), true));
        for (name, st, _) in states() {
            if name != "NeedsLogin" {
                for form in [true, false] {
                    assert!(!login_window_untouched(&st, form), "{name}");
                }
            }
        }
    }

    #[test]
    fn visible_empty_login_window_is_idle_but_typing_blocks() {
        let busy = BusyGuard::new();
        assert!(is_idle(&P(false, needs_login(), false), &busy));
        assert!(!is_idle(&P(false, needs_login(), true), &busy));
    }

    #[test]
    fn form_activity_ttl() {
        let f = FormActivity::new();
        let t0 = Instant::now();
        assert!(!f.is_active(t0));
        f.report(true, t0);
        assert!(f.is_active(t0 + Duration::from_secs(119)));
        assert!(!f.is_active(t0 + Duration::from_secs(121)));
        f.report(true, t0 + Duration::from_secs(100));
        assert!(f.is_active(t0 + Duration::from_secs(200)));
        f.report(false, t0 + Duration::from_secs(101));
        assert!(!f.is_active(t0 + Duration::from_secs(102)));
    }
}
