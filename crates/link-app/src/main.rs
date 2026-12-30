#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Trackly Link: каркас окна без сети, входа, трея и чата (Фаза 42).

use serde::Serialize;
use tauri::Manager;

/// Данные служебной строки окна (D-16).
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct LinkInfo {
    pub version: String,
    pub webview: Option<String>,
    pub install_path: String,
    pub computer: String,
}

/// Чистая сборка `LinkInfo`: каталог установки — родитель exe.
pub fn build_link_info(
    version: &str,
    webview: Option<String>,
    exe: Option<std::path::PathBuf>,
    computer: Option<String>,
) -> LinkInfo {
    let install_path = exe
        .as_deref()
        .and_then(|p| p.parent())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    LinkInfo {
        version: version.to_string(),
        webview,
        install_path,
        computer: computer.unwrap_or_default(),
    }
}

#[tauri::command]
fn link_info(app: tauri::AppHandle) -> LinkInfo {
    build_link_info(
        &app.package_info().version.to_string(),
        tauri::webview_version().ok(),
        std::env::current_exe().ok(),
        std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .ok(),
    )
}

/// Ссылки на команды: `generate_handler!` не принимает макросы-обёртки, список сверяется
/// с `link_commands.json` тестом `commands_contract`.
fn main() {
    use link_app::autostart::{ensure_enabled, AutoLaunchBackend};
    use link_app::runtime::{show_and_focus, tray_handlers, Runtime, MAIN_WINDOW};
    use link_app::state::LinkState;
    use link_app::tray::build_tray;
    use link_app::window_policy::{
        apply_close_policy, default_probe, detect_tray, set_taskbar_presence,
    };
    use tauri_plugin_window_state::StateFlags;

    let app = tauri::Builder::default()
        // Единственный экземпляр на сеанс пользователя (D-19, без Global\ у мьютекса плагина):
        // второй запуск показывает окно первого.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_and_focus(app);
        }))
        // Всё состояние окна, кроме видимости: ею управляет только решение автомата (D-18).
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::all() - StateFlags::VISIBLE)
                // Окна спайка `announce-*` не запоминаются и не восстанавливаются.
                .with_filter(|label| !link_app::overlay::is_overlay_label(label))
                .build(),
        )
        // Диалог «Сохранить как» для link_save_file (вызывается только из Rust).
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("trackly-att", |ctx, request, responder| {
            link_app::att_protocol::handle(ctx.app_handle().clone(), request, responder)
        })
        // R-WR-01: каждая команда сверяется с меткой окна до вызова.
        .invoke_handler(link_app::commands::guard_invoke(tauri::generate_handler![
            link_info,
            link_app::commands::link_get_state,
            link_app::commands::link_submit_invite,
            link_app::commands::link_login,
            link_app::commands::link_retry_sso,
            link_app::commands::link_logout,
            link_app::commands::link_reset_enrollment,
            link_app::commands::link_recheck_pin,
            link_app::commands::link_retry_now,
            link_app::commands::link_form_activity,
            link_app::commands::link_quit,
            link_app::commands::link_get_prefs,
            link_app::commands::link_reveal_path,
            link_app::commands::link_open_url,
            link_app::commands::link_api,
            link_app::commands::link_upload,
            link_app::commands::link_avatar_upload,
            link_app::commands::link_save_file,
            link_app::commands::link_notify_state,
            link_app::commands::link_notify_resize,
            link_app::commands::link_notify_action,
            link_app::commands::link_notify_hide,
            link_app::commands::link_notify_ready,
            link_app::commands::link_set_unread,
            link_app::commands::link_play_sound,
            link_app::commands::link_set_look,
            link_app::commands::link_system_notify,
            link_app::commands::link_announce_ready,
            link_app::commands::link_announce_close
        ]))
        .setup(|app| {
            // macOS: без значка в Dock, Link живёт в трее (D-20).
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let handle = app.handle().clone();
            let mut tray_available = detect_tray(&*default_probe());
            if tray_available {
                if let Err(e) = build_tray(&handle, &LinkState::Starting, None, tray_handlers()) {
                    tracing::warn!("трей не создан, окно обычное: {e}");
                    tray_available = false;
                }
            }

            // D-29: стартовое окно скрыто; с треем кнопки нет, без трея она есть всегда.
            if let Some(w) = app.get_webview_window(MAIN_WINDOW) {
                let _ = set_taskbar_presence(&w, tray_available, false);
            }

            // D-17: автозапуск восстанавливается при каждом старте, пункта отключения нет.
            match AutoLaunchBackend::for_current_exe() {
                Ok(backend) => {
                    let outcome = ensure_enabled(&backend);
                    tracing::info!("автозапуск: {outcome:?}");
                }
                Err(e) => tracing::warn!("автозапуск недоступен: {e}"),
            }

            // Аренда активности формы входа должна быть в managed state до запуска чекера (D-03).
            app.manage(link_app::update::FormActivity::new());
            let runtime = Runtime::start(&handle, tray_available)?;
            app.manage(runtime);

            // Без трея окно единственная точка доступа: показываем всегда (D-20).
            if !tray_available {
                show_and_focus(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Окна спайка: крестик и Alt+F4 ничего не делают, их убирает только `destroy`.
            if link_app::overlay::is_overlay_label(window.label()) {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                }
                return;
            }
            // U-WR-06: фокус главного окна — событием в link-ui (показ из трея, «Открыть»).
            if window.label() == MAIN_WINDOW {
                if let tauri::WindowEvent::Focused(focused) = event {
                    link_app::runtime::emit_main_focus(window.app_handle(), *focused);
                }
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let tray_available = window
                    .app_handle()
                    .try_state::<Runtime>()
                    .map(|rt| rt.meta.tray_available)
                    .unwrap_or(true);
                if let Some(w) = window.app_handle().get_webview_window(window.label()) {
                    let _ = apply_close_policy(&w, api, tray_available);
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("ошибка запуска Trackly Link");

    app.run(|_app, event| {
        // Явный выход (`app.exit(0)` из «Закрыть» и link_quit) несёт код и проходит;
        // неявный (закрылось последнее окно) блокируется: Link живёт в трее.
        if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
            if code.is_none() {
                api.prevent_exit();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn info_with_all_fields() {
        let i = build_link_info(
            "0.1.0",
            Some("123.0".into()),
            Some(PathBuf::from("/opt/link/trackly-link")),
            Some("PC-01".into()),
        );
        assert_eq!(i.computer, "PC-01");
        assert_eq!(i.version, "0.1.0");
        assert_eq!(i.webview.as_deref(), Some("123.0"));
        assert_eq!(i.install_path, "/opt/link");
    }

    #[test]
    fn info_without_optionals() {
        let i = build_link_info("0.1.0", None, None, None);
        assert_eq!(i.webview, None);
        assert_eq!(i.install_path, "");
        assert_eq!(i.computer, "");
    }
}
