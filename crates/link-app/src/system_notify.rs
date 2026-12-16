//! Системное уведомление Windows для вида «Уведомления системы» (ALR-01, ALR-06).
//!
//! Образец: `trackly-app/tauri_cmds/system_notify.rs`. AUMID выбирается по виду запуска:
//! установленная NSIS-сборка (рядом с exe лежит деинсталлятор) использует identifier
//! приложения из конфигурации, портативная и dev-сборки - POWERSHELL_APP_ID (регистрации не
//! требует). Перед показом читается `ToastNotifier::Setting()` (только чтение): ошибка пробы
//! даёт откат на POWERSHELL_APP_ID, запрет политикой или пользователем даёт `Suppressed`
//! и ничего не показывается (UI-SPEC §4.6). Щелчок по тосту показывает и фокусирует главное
//! окно и шлёт ему `link-system-notify-click` с ключом карточки.
//! Портативность: ни реестра, ни ярлыков, ни каталогов данных. Журнал без текста и путей (D-11).

/// Событие webview главного окна: пользователь щёлкнул по системному тосту.
pub const CLICK_EVENT: &str = "link-system-notify-click";

/// Предел длины заголовка и тела в символах.
pub const MAX_TEXT_CHARS: usize = 256;

/// Предел длины ключа карточки.
pub const MAX_KEY_CHARS: usize = 64;

#[cfg_attr(not(windows), allow(dead_code))]
const NSIS_UNINSTALLER: &str = "uninstall.exe";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Shown,
    Suppressed,
    Unsupported,
    Failed,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Shown => "shown",
            Outcome::Suppressed => "suppressed",
            Outcome::Unsupported => "unsupported",
            Outcome::Failed => "failed",
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastAppIdChoice {
    Identifier,
    PowershellFallback,
}

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastRunKind {
    Dev,
    Installed,
    Portable,
}

/// Результат пробы `Setting()`; `Unknown` - ошибка пробы (AUMID неизвестен оболочке).
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeKind {
    Enabled,
    Disabled,
    Unknown,
}

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeDecision {
    Show,
    FallbackToPowershell,
    Suppress,
}

/// Два последних компонента `target` + (`debug` | `release`) - запуск из сборки разработчика.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn classify_run(exe_dir: &std::path::Path, has_uninstaller: bool) -> ToastRunKind {
    let comps: Vec<_> = exe_dir.components().collect();
    if comps.len() >= 2 {
        let last = comps[comps.len() - 1].as_os_str();
        let prev = comps[comps.len() - 2].as_os_str();
        if prev == "target" && (last == "debug" || last == "release") {
            return ToastRunKind::Dev;
        }
    }
    if has_uninstaller {
        ToastRunKind::Installed
    } else {
        ToastRunKind::Portable
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn aumid_for(kind: ToastRunKind) -> ToastAppIdChoice {
    match kind {
        ToastRunKind::Dev | ToastRunKind::Portable => ToastAppIdChoice::PowershellFallback,
        ToastRunKind::Installed => ToastAppIdChoice::Identifier,
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn probe_decision(choice: ToastAppIdChoice, probe: ProbeKind) -> ProbeDecision {
    match (choice, probe) {
        (_, ProbeKind::Enabled) => ProbeDecision::Show,
        // Запрет пользователя или политики уважается: ни смены AUMID, ни обходного пути.
        (_, ProbeKind::Disabled) => ProbeDecision::Suppress,
        (ToastAppIdChoice::Identifier, ProbeKind::Unknown) => ProbeDecision::FallbackToPowershell,
        (ToastAppIdChoice::PowershellFallback, ProbeKind::Unknown) => ProbeDecision::Show,
    }
}

/// Усечение по символам (не по байтам): суррогаты и кириллица целы.
pub fn truncate(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Ключ карточки: только `[A-Za-z0-9:_-]` и не длиннее 64; иначе пустая строка (T-51-13-01).
pub fn sanitize_key(key: &str) -> String {
    let ok = key.chars().count() <= MAX_KEY_CHARS
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '-'));
    if ok {
        key.to_string()
    } else {
        String::new()
    }
}

#[cfg(windows)]
fn probe(app_id: &str) -> (ProbeKind, String) {
    use windows::UI::Notifications::{NotificationSetting, ToastNotificationManager};
    let res =
        ToastNotificationManager::CreateToastNotifierWithId(&windows::core::HSTRING::from(app_id))
            .and_then(|n| n.Setting());
    match res {
        Ok(s) if s == NotificationSetting::Enabled => (ProbeKind::Enabled, format!("{s:?}")),
        Ok(s) => (ProbeKind::Disabled, format!("{s:?}")),
        Err(e) => (ProbeKind::Unknown, format!("{:?}", e.code())),
    }
}

/// Показать системный тост; щелчок возвращается в главное окно. Текст в журнал не пишется.
#[cfg(windows)]
pub async fn show_toast(
    app: &tauri::AppHandle,
    title: String,
    body: String,
    key: String,
) -> Outcome {
    use tauri::Emitter;

    let exe_dir = match tauri::utils::platform::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
    {
        Some(d) => d,
        None => {
            tracing::warn!("system_notify: failed");
            return Outcome::Failed;
        }
    };
    let has_uninstaller = exe_dir.join(NSIS_UNINSTALLER).is_file();
    let kind = classify_run(&exe_dir, has_uninstaller);
    let mut choice = aumid_for(kind);
    let powershell_id = tauri_winrt_notification::Toast::POWERSHELL_APP_ID;
    let id_of = |c: ToastAppIdChoice| match c {
        ToastAppIdChoice::Identifier => app.config().identifier.clone(),
        ToastAppIdChoice::PowershellFallback => powershell_id.to_string(),
    };
    let mut aumid = id_of(choice);
    let mut decision = probe_decision(choice, probe(&aumid).0);
    if decision == ProbeDecision::FallbackToPowershell {
        choice = ToastAppIdChoice::PowershellFallback;
        aumid = id_of(choice);
        decision = probe_decision(choice, probe(&aumid).0);
    }
    if decision == ProbeDecision::Suppress {
        tracing::info!("system_notify: suppressed");
        return Outcome::Suppressed;
    }
    let app_clone = app.clone();
    let res = tauri::async_runtime::spawn(async move {
        tauri_winrt_notification::Toast::new(&aumid)
            .title(&title)
            .text1("")
            .text2(&body)
            .sound(None)
            .duration(tauri_winrt_notification::Duration::Short)
            .on_activated(move |_action| {
                crate::runtime::show_and_focus(&app_clone);
                let _ = app_clone.emit_to(crate::runtime::MAIN_WINDOW, CLICK_EVENT, key.clone());
                Ok(())
            })
            .show()
    })
    .await;
    match res {
        Ok(Ok(())) => {
            tracing::info!("system_notify: shown");
            Outcome::Shown
        }
        _ => {
            tracing::warn!("system_notify: failed");
            Outcome::Failed
        }
    }
}

#[cfg(not(windows))]
pub async fn show_toast(
    _app: &tauri::AppHandle,
    _title: String,
    _body: String,
    _key: String,
) -> Outcome {
    Outcome::Unsupported
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn p(parts: &[&str]) -> PathBuf {
        PathBuf::from_iter(parts.iter())
    }

    #[test]
    fn classify_run_kinds() {
        assert_eq!(
            classify_run(&p(&["a", "target", "debug"]), false),
            ToastRunKind::Dev
        );
        assert_eq!(
            classify_run(&p(&["a", "target", "release"]), true),
            ToastRunKind::Dev
        );
        assert_eq!(
            classify_run(&p(&["Programs", "Link"]), true),
            ToastRunKind::Installed
        );
        assert_eq!(
            classify_run(&p(&["Programs", "Link"]), false),
            ToastRunKind::Portable
        );
        assert_eq!(
            classify_run(&p(&["a", "target", "debug", "deps"]), false),
            ToastRunKind::Portable
        );
    }

    #[test]
    fn aumid_choice() {
        assert_eq!(
            aumid_for(ToastRunKind::Dev),
            ToastAppIdChoice::PowershellFallback
        );
        assert_eq!(
            aumid_for(ToastRunKind::Installed),
            ToastAppIdChoice::Identifier
        );
        assert_eq!(
            aumid_for(ToastRunKind::Portable),
            ToastAppIdChoice::PowershellFallback
        );
    }

    #[test]
    fn probe_table() {
        use ProbeDecision as D;
        use ProbeKind as K;
        use ToastAppIdChoice as C;
        assert_eq!(probe_decision(C::Identifier, K::Enabled), D::Show);
        assert_eq!(probe_decision(C::Identifier, K::Disabled), D::Suppress);
        assert_eq!(
            probe_decision(C::Identifier, K::Unknown),
            D::FallbackToPowershell
        );
        assert_eq!(probe_decision(C::PowershellFallback, K::Enabled), D::Show);
        assert_eq!(probe_decision(C::PowershellFallback, K::Unknown), D::Show);
        assert_eq!(
            probe_decision(C::PowershellFallback, K::Disabled),
            D::Suppress
        );
    }

    #[test]
    fn truncate_by_chars() {
        assert_eq!(truncate("абвгд", 3), "абв");
        assert_eq!(truncate("a😀b", 2), "a😀");
        assert_eq!(truncate("ab", 10), "ab");
        assert_eq!(
            truncate(&"я".repeat(300), MAX_TEXT_CHARS).chars().count(),
            256
        );
    }

    #[test]
    fn key_filter() {
        assert_eq!(sanitize_key("conv:12_a-B"), "conv:12_a-B");
        assert_eq!(sanitize_key("a b"), "");
        assert_eq!(sanitize_key("<x>"), "");
        assert_eq!(sanitize_key("ключ"), "");
        assert_eq!(sanitize_key(&"a".repeat(64)).len(), 64);
        assert_eq!(sanitize_key(&"a".repeat(65)), "");
    }

    #[test]
    fn outcome_strings() {
        assert_eq!(Outcome::Shown.as_str(), "shown");
        assert_eq!(Outcome::Suppressed.as_str(), "suppressed");
        assert_eq!(Outcome::Unsupported.as_str(), "unsupported");
        assert_eq!(Outcome::Failed.as_str(), "failed");
    }
}
