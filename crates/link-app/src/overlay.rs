//! Спайк окна «поверх всех» (фаза 53, SC-53-4) — основа фазы 61, без поведения объявлений.
//!
//! Всё включается только переменной окружения [`SPIKE_ENV`]. Путей из сети или из webview,
//! включающих спайк, нет: флаг читается из окружения процесса один раз.

use std::sync::OnceLock;

use tauri::{AppHandle, WebviewWindow};

/// Переменная окружения, включающая спайк.
pub const SPIKE_ENV: &str = "TRACKLY_LINK_SPIKE_OVERLAY";
/// Префикс меток окон спайка: `announce-0`, `announce-1`, …
pub const LABEL_PREFIX: &str = "announce-";

/// Включён только значением ровно «1».
pub fn flag_enabled(value: Option<&str>) -> bool {
    value == Some("1")
}

/// Флаг текущего процесса (читается один раз).
pub fn spike_enabled() -> bool {
    static FLAG: OnceLock<bool> = OnceLock::new();
    *FLAG.get_or_init(|| flag_enabled(std::env::var(SPIKE_ENV).ok().as_deref()))
}

/// Окно спайка по метке.
pub fn is_overlay_label(label: &str) -> bool {
    label.starts_with(LABEL_PREFIX)
}

/// Команду окна спайка принимаем только при включённом флаге и из окна `announce-*`.
pub fn caller_allowed(enabled: bool, label: &str) -> bool {
    enabled && is_overlay_label(label)
}

/// Пункты меню трея.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpikeAction {
    ShowNow,
    ShowDelayed,
    ShowOpaque,
    Remove,
}

impl SpikeAction {
    /// Порядок пунктов в меню.
    pub const ALL: [SpikeAction; 4] = [
        SpikeAction::ShowNow,
        SpikeAction::ShowDelayed,
        SpikeAction::ShowOpaque,
        SpikeAction::Remove,
    ];

    pub fn id(self) -> &'static str {
        match self {
            SpikeAction::ShowNow => "announce_now",
            SpikeAction::ShowDelayed => "announce_delayed",
            SpikeAction::ShowOpaque => "announce_opaque",
            SpikeAction::Remove => "announce_remove",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            SpikeAction::ShowNow => "Тест: показать сейчас",
            SpikeAction::ShowDelayed => "Тест: показать через 10 с",
            SpikeAction::ShowOpaque => "Тест: непрозрачный фон",
            SpikeAction::Remove => "Тест: убрать окно",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }
}

/// Действие меню: обработчик события только ставит async-задачу (создание окна прямо из
/// обработчика на Windows взаимоблокируется).
pub fn run(_app: &AppHandle, _action: SpikeAction) {}

/// Страница окна готова к показу.
pub fn ready(_window: &WebviewWindow) {}

/// Уничтожить все окна `announce-*`.
pub fn close_all(_app: &AppHandle) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_is_off_unless_exactly_one() {
        assert!(flag_enabled(Some("1")));
        for v in [
            None,
            Some(""),
            Some("0"),
            Some("true"),
            Some(" 1"),
            Some("11"),
        ] {
            assert!(!flag_enabled(v), "{v:?}");
        }
    }

    #[test]
    fn caller_needs_flag_and_prefix() {
        assert!(caller_allowed(true, "announce-0"));
        assert!(!caller_allowed(false, "announce-0"));
        for label in ["main", "notify", "", "announce", "xannounce-0"] {
            assert!(!caller_allowed(true, label), "{label}");
        }
    }

    #[test]
    fn action_ids_round_trip() {
        for a in SpikeAction::ALL {
            assert_eq!(SpikeAction::from_id(a.id()), Some(a));
        }
        assert_eq!(SpikeAction::from_id("quit"), None);
    }
}
