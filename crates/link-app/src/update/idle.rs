//! Определение простоя (D-06): установка разрешена, только если окно скрыто, нет состояния,
//! требующего действия сотрудника, и нет занятости (точка расширения для чата, Фаза 51).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use tauri::{AppHandle, Manager};

use crate::runtime::{needs_employee_action, Runtime, MAIN_WINDOW};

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
    fn needs_employee_action(&self) -> bool;
}

/// Простой: окно скрыто И нет состояния, требующего действия, И нет занятости.
pub fn is_idle(probe: &dyn IdleProbe, busy: &BusyGuard) -> bool {
    probe.window_hidden() && !probe.needs_employee_action() && busy.count() == 0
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

    fn needs_employee_action(&self) -> bool {
        self.0
            .try_state::<Runtime>()
            .map(|rt| needs_employee_action(&rt.sink.current().state))
            .unwrap_or(false)
    }
}
