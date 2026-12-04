//! Определение простоя (D-06): установка разрешена, только если окно скрыто, нет состояния,
//! в котором установка мешает сотруднику (мастер настройки, расхождение отпечатка, отзыв),
//! и нет занятости. `NeedsLogin` установку НЕ блокирует: устройство без входа сотрудника
//! иначе не обновилось бы никогда, включая сборку, чинящую вход (WR-02) (точка расширения для чата, Фаза 51).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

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

pub trait IdleProbe: Send + Sync {
    fn window_hidden(&self) -> bool;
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
    probe.window_hidden() && !probe.blocks_install() && busy.count() == 0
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

    struct P(bool, LinkState);
    impl IdleProbe for P {
        fn window_hidden(&self) -> bool {
            self.0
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
                        display_name: "Иванов И.И.".into(),
                        login: "ivanov".into(),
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
                let expected = hidden && !blocks;
                assert_eq!(
                    is_idle(&P(hidden, st.clone()), &busy),
                    expected,
                    "{name}, окно скрыто = {hidden}"
                );
            }
        }
    }

    #[test]
    fn needs_login_with_hidden_window_is_idle() {
        let (_, st, _) = states().into_iter().find(|s| s.0 == "NeedsLogin").unwrap();
        assert!(is_idle(&P(true, st), &BusyGuard::new()));
    }

    #[test]
    fn busy_blocks_every_state() {
        let busy = BusyGuard::new();
        let _t = busy.acquire();
        for (name, st, _) in states() {
            assert!(!is_idle(&P(true, st), &busy), "{name}");
        }
    }
}
