//! Политика окна Link: что делать при закрытии и нужен ли значок на панели задач.
//!
//! Решения чистые и тестируются на macOS. Реальный трей и панель задач проверяются живьём
//! (план 20). LNK-04: закрытие прячет окно в трей; D-20: без системного трея окно остаётся
//! на панели задач и сворачивается, чтобы Link не потерялся.

use tauri::{AppHandle, Emitter as _, WebviewWindow};

/// Что делает крестик окна.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    /// Спрятать окно в трей (LNK-04).
    Hide,
    /// Свернуть на панель задач (трея нет, D-20).
    Minimize,
}

/// Событие главному окну без полезной нагрузки: окно ушло в трей или свёрнуто крестиком
/// (D-25). Webview стирает загруженные чужие тексты; режим расследования не выключается.
pub const HIDDEN_EVENT: &str = "link-window-hidden";

/// Сообщить главному окну, что его убрали с глаз ([`HIDDEN_EVENT`]).
pub fn emit_window_hidden(app: &AppHandle) {
    let _ = app.emit_to(crate::runtime::MAIN_WINDOW, HIDDEN_EVENT, ());
}

/// Решение по закрытию окна.
pub fn close_action(tray_available: bool) -> CloseAction {
    if tray_available {
        CloseAction::Hide
    } else {
        CloseAction::Minimize
    }
}

/// D-29: есть ли кнопка окна на панели задач. Без трея она есть всегда (D-20); с треем
/// только пока окно открыто (видимо или свёрнуто), после «закрытия» в трей её нет.
pub fn taskbar_button_visible(tray_available: bool, window_open: bool) -> bool {
    !tray_available || window_open
}

/// Прятать ли окно с панели задач (обратное к `taskbar_button_visible`).
pub fn skip_taskbar(tray_available: bool, window_open: bool) -> bool {
    !taskbar_button_visible(tray_available, window_open)
}

/// D-24: рисовать ли цветную точку-наложение на кнопке панели задач. Только Windows,
/// только в рабочем состоянии с непрочитанным и только если кнопка существует.
pub fn overlay_wanted(
    state: &crate::state::LinkState,
    unread: u32,
    button_visible: bool,
    is_windows: bool,
) -> bool {
    is_windows
        && button_visible
        && crate::tray::icon_kind_for(state, unread) == crate::tray::IconKind::Dot
}

/// Сейчас ли у окна есть кнопка на панели задач (для повторного наложения overlay).
static BUTTON_VISIBLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Текущее присутствие кнопки панели задач.
pub fn button_visible_now() -> bool {
    BUTTON_VISIBLE.load(std::sync::atomic::Ordering::Relaxed)
}

/// D-19: повторный запуск всегда показывает окно уже работающего экземпляра.
pub fn should_show_window_on_second_launch() -> bool {
    true
}

/// Ошибка опроса шины сообщений (D-Bus недоступна и т.п.).
#[derive(Debug, thiserror::Error)]
#[error("не удалось опросить шину: {0}")]
pub struct ProbeError(pub String);

/// Проба наличия системного трея (Linux: `org.kde.StatusNotifierWatcher`).
pub trait TrayProbe {
    fn status_notifier_watcher_present(&self) -> Result<bool, ProbeError>;
}

/// Есть ли системный трей. Windows и macOS: всегда да, без пробы. Linux: результат пробы;
/// ошибка шины трактуется как «трея нет» (Pitfall 5), паники нет.
#[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
pub fn detect_tray(probe: &dyn TrayProbe) -> bool {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        true
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        match probe.status_notifier_watcher_present() {
            Ok(present) => present,
            Err(err) => {
                tracing::warn!("проба трея не удалась, считаем что трея нет: {err}");
                false
            }
        }
    }
}

/// Проба через сессионную шину D-Bus: `NameHasOwner("org.kde.StatusNotifierWatcher")`.
#[cfg(target_os = "linux")]
pub struct LinuxDbusProbe;

#[cfg(target_os = "linux")]
impl TrayProbe for LinuxDbusProbe {
    fn status_notifier_watcher_present(&self) -> Result<bool, ProbeError> {
        let conn = zbus::blocking::Connection::session().map_err(|e| ProbeError(e.to_string()))?;
        let proxy =
            zbus::blocking::fdo::DBusProxy::new(&conn).map_err(|e| ProbeError(e.to_string()))?;
        let name = zbus::names::BusName::try_from("org.kde.StatusNotifierWatcher")
            .map_err(|e| ProbeError(e.to_string()))?;
        proxy
            .name_has_owner(name)
            .map_err(|e| ProbeError(e.to_string()))
    }
}

/// Проба для платформ без D-Bus-пробы: на Windows и macOS не вызывается.
#[cfg(not(target_os = "linux"))]
pub struct NoProbe;

#[cfg(not(target_os = "linux"))]
impl TrayProbe for NoProbe {
    fn status_notifier_watcher_present(&self) -> Result<bool, ProbeError> {
        Ok(true)
    }
}

/// Проба по умолчанию для текущей платформы.
pub fn default_probe() -> Box<dyn TrayProbe> {
    #[cfg(target_os = "linux")]
    {
        Box::new(LinuxDbusProbe)
    }
    #[cfg(not(target_os = "linux"))]
    {
        Box::new(NoProbe)
    }
}

/// Единственная точка выставления кнопки панели задач (D-29): кнопка есть, пока окно
/// открыто. После пересоздания кнопки overlay накладывается заново (Pitfall 6).
pub fn set_taskbar_presence(
    window: &WebviewWindow,
    tray_available: bool,
    open: bool,
) -> tauri::Result<()> {
    use tauri::Manager as _;
    window.set_skip_taskbar(skip_taskbar(tray_available, open))?;
    BUTTON_VISIBLE.store(
        taskbar_button_visible(tray_available, open),
        std::sync::atomic::Ordering::Relaxed,
    );
    crate::tray::apply_overlay(window.app_handle());
    Ok(())
}

/// Обработчик закрытия: отменить закрытие и спрятать/свернуть окно (LNK-04, D-20).
/// Единственный выход из Link: пункт «Закрыть» меню трея. Вызов подключает план 17.
pub fn apply_close_policy(
    window: &WebviewWindow,
    api: &tauri::CloseRequestApi,
    tray_available: bool,
) -> tauri::Result<()> {
    use tauri::Manager as _;
    api.prevent_close();
    emit_window_hidden(window.app_handle());
    match close_action(tray_available) {
        CloseAction::Hide => {
            window.hide()?;
            // Скрытие в трей не обязано дать Focused(false): сообщаем явно (U-WR-06).
            crate::runtime::emit_main_focus(window.app_handle(), false);
            set_taskbar_presence(window, tray_available, false)
        }
        CloseAction::Minimize => window.minimize(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeProbe(Result<bool, &'static str>);
    impl TrayProbe for FakeProbe {
        fn status_notifier_watcher_present(&self) -> Result<bool, ProbeError> {
            self.0.map_err(|e| ProbeError(e.to_string()))
        }
    }

    #[test]
    fn close_action_hide_with_tray_minimize_without() {
        assert_eq!(close_action(true), CloseAction::Hide);
        assert_eq!(close_action(false), CloseAction::Minimize);
    }

    #[test]
    fn taskbar_button_table() {
        // (трей, окно открыто) -> кнопка
        let rows = [
            (true, true, true),
            (true, false, false),
            (false, true, true),
            (false, false, true),
        ];
        for (tray, open, want) in rows {
            assert_eq!(taskbar_button_visible(tray, open), want, "{tray} {open}");
            assert_eq!(skip_taskbar(tray, open), !want);
        }
    }

    #[test]
    fn overlay_wanted_table() {
        use crate::state::{LinkState, LinkUserView, LoginMethod};
        let connected = LinkState::Connected {
            user: LinkUserView {
                id: 1,
                display_name: "Иванов И.И.".into(),
                login: "ivanov".into(),
                can_moderate: false,
            },
            method: LoginMethod::Sso,
            server: "srv".into(),
        };
        let offline = LinkState::Offline {
            server: "srv".into(),
        };
        for state in [&connected, &LinkState::Starting, &offline] {
            let working = !matches!(state, LinkState::Offline { .. });
            for unread in [0u32, 3] {
                for button in [false, true] {
                    for win in [false, true] {
                        let want = working && unread > 0 && button && win;
                        assert_eq!(overlay_wanted(state, unread, button, win), want);
                    }
                }
            }
        }
    }

    #[test]
    fn detect_tray_follows_probe_on_linux_and_is_true_elsewhere() {
        let yes = detect_tray(&FakeProbe(Ok(true)));
        let no = detect_tray(&FakeProbe(Ok(false)));
        assert!(yes);
        if cfg!(target_os = "linux") {
            assert!(!no);
        } else {
            assert!(no, "Windows и macOS: трей всегда есть");
        }
    }

    #[test]
    fn probe_error_means_no_tray_on_linux_without_panic() {
        let got = detect_tray(&FakeProbe(Err("нет шины")));
        if cfg!(target_os = "linux") {
            assert!(!got);
        } else {
            assert!(got);
        }
    }

    /// Тело функции из исходника: от её объявления до первой закрывающей скобки в колонке 0.
    fn body_of(src: &'static str, name: &str) -> &'static str {
        let from = src.split_once(name).expect("функция не найдена").1;
        from.split_once("\n}\n").expect("конец функции не найден").0
    }

    /// D-25: уход в трей (крестик и левый клик по значку) и сворачивание по крестику
    /// сообщаются webview. Окно Tauri в тесте не создать, поэтому проверяется исходник.
    #[test]
    fn hiding_the_main_window_notifies_the_webview() {
        assert_eq!(HIDDEN_EVENT, "link-window-hidden");
        let close = body_of(
            include_str!("window_policy.rs"),
            "pub fn apply_close_policy(",
        );
        let emit = close.find("emit_window_hidden(").expect("крестик молчит");
        let branch = close.find("match close_action").expect("нет ветвления");
        assert!(
            emit < branch,
            "событие обязано уходить и при Hide, и при Minimize"
        );

        let toggle = body_of(include_str!("tray.rs"), "pub fn toggle_main_window(");
        let hide_branch = toggle.split_once("} else {").expect("нет ветки показа").0;
        assert!(hide_branch.contains("window.hide()"));
        assert!(
            hide_branch.contains("emit_window_hidden("),
            "клик по значку молчит"
        );
    }

    #[test]
    fn second_launch_always_shows_window() {
        assert!(should_show_window_on_second_launch());
    }
}
