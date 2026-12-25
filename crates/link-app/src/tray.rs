//! Трей Link (UI-SPEC §7): модель меню, подсказки, выбор иконки и тонкая обёртка Tauri.
//!
//! Решения (`menu_model`, `tooltip_for`, `icon_kind_for`) чистые и тестируются на macOS.
//! Живое поведение (клик, перезапуск Explorer, AppIndicator) проверяется в плане 20.
//! Серая иконка при `Offline` выставляется вызывающим после задержки ~5 с (D-22):
//! задержку считает ядро, здесь состояние уже «окончательное».

use std::sync::{Arc, Mutex};

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::badge_icons::{self, BadgeState};
use crate::overlay::{self, SpikeAction};
use crate::state::LinkState;

/// Идентификатор значка в трее.
pub const TRAY_ID: &str = "main";
const ID_OPEN: &str = "open";
const ID_ABOUT: &str = "about";
const ID_LOGOUT: &str = "logout";
const ID_QUIT: &str = "quit";

/// Цвет значка: обычный или серый (нет связи / нужно действие сотрудника).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Normal,
    /// Рабочее состояние с непрочитанным: точка без числа (ALR-02).
    Dot,
    Gray,
}

/// Общее оформление трея: число бесед с непрочитанным, направление и значок (D-21, LNK-12).
/// Пишут `link_set_unread`/`link_set_look`, читает `update_tray`.
#[derive(Debug, Clone)]
pub struct TrayLook {
    pub unread: u32,
    pub direction: char,
    pub icon: u8,
    pub state: Option<LinkState>,
    pub last_user: Option<String>,
}

impl Default for TrayLook {
    fn default() -> Self {
        Self {
            unread: 0,
            direction: 'A',
            icon: 3,
            state: None,
            last_user: None,
        }
    }
}

static LOOK: Mutex<TrayLook> = Mutex::new(TrayLook {
    unread: 0,
    direction: 'A',
    icon: 3,
    state: None,
    last_user: None,
});

fn look_lock() -> std::sync::MutexGuard<'static, TrayLook> {
    LOOK.lock().unwrap_or_else(|p| p.into_inner())
}

/// Частичное изменение оформления.
#[derive(Debug, Clone, Default)]
pub struct LookPatch {
    pub unread: Option<u32>,
    pub direction: Option<char>,
    pub icon: Option<u8>,
}

/// Беседа/беседы/бесед по правилам русского склонения.
pub fn plural_conversations(n: u32) -> &'static str {
    let (m10, m100) = (n % 10, n % 100);
    if m10 == 1 && m100 != 11 {
        "беседа"
    } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
        "беседы"
    } else {
        "бесед"
    }
}

/// Пункт меню трея. Пункта про запуск при входе в систему нет (D-17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuItemModel {
    Open,
    Separator,
    /// Неактивная строка состояния.
    Status(String),
    About,
    Logout,
    /// Пункт спайка окна «поверх всех», только за флагом.
    Spike(SpikeAction),
    Quit,
}

/// Подсказка значка по состоянию (UI-SPEC §5.2). `unread` — число бесед с непрочитанным,
/// не сумма сообщений (D-23).
pub fn tooltip_for(state: &LinkState, unread: u32) -> String {
    match state {
        LinkState::Connected { .. } | LinkState::Starting => {
            if unread == 0 {
                "Trackly Link".to_string()
            } else {
                format!(
                    "Trackly Link — {unread} {} с непрочитанным",
                    plural_conversations(unread)
                )
            }
        }
        LinkState::Offline { .. } => "Trackly Link — нет связи".to_string(),
        LinkState::PinMismatch { .. } => "Trackly Link — сертификат сервера изменился".to_string(),
        LinkState::NeedsSetup | LinkState::NeedsLogin { .. } | LinkState::Revoked { .. } => {
            "Trackly Link — требуется вход".to_string()
        }
    }
}

/// Какой иконкой рисовать состояние (UI-SPEC §5.1): точка только в рабочем состоянии.
pub fn icon_kind_for(state: &LinkState, unread: u32) -> IconKind {
    match state {
        LinkState::Connected { .. } | LinkState::Starting => {
            if unread > 0 {
                IconKind::Dot
            } else {
                IconKind::Normal
            }
        }
        _ => IconKind::Gray,
    }
}

/// Есть ли вход (виден ли «Выйти из учётной записи»).
fn has_login(state: &LinkState) -> bool {
    matches!(
        state,
        LinkState::Connected { .. } | LinkState::Offline { .. }
    )
}

/// Строка состояния меню. `last_user` — ФИО последнего вошедшего: в `Offline` состояние
/// имени не несёт, его хранит ядро.
fn status_text(state: &LinkState, last_user: Option<&str>) -> String {
    match state {
        LinkState::Connected { user, .. } => format!("{} · в сети", user.display_name),
        LinkState::Offline { .. } => match last_user {
            Some(name) => format!("{name} · нет связи"),
            None => "Нет связи".to_string(),
        },
        LinkState::PinMismatch { .. } => "Сертификат сервера изменился".to_string(),
        LinkState::Starting => "Запуск…".to_string(),
        LinkState::NeedsSetup | LinkState::NeedsLogin { .. } | LinkState::Revoked { .. } => {
            "Вход не выполнен".to_string()
        }
    }
}

/// Модель меню (UI-SPEC §7.2): Открыть, строка состояния, «О программе», при входе «Выйти из учётной записи», Закрыть.
/// `spike` добавляет перед «Закрыть» пункты теста окна «поверх всех».
pub fn menu_model(state: &LinkState, last_user: Option<&str>, spike: bool) -> Vec<MenuItemModel> {
    let mut items = vec![
        MenuItemModel::Open,
        MenuItemModel::Separator,
        MenuItemModel::Status(status_text(state, last_user)),
        MenuItemModel::Separator,
        MenuItemModel::About,
        MenuItemModel::Separator,
    ];
    if has_login(state) {
        items.push(MenuItemModel::Logout);
        items.push(MenuItemModel::Separator);
    }
    if spike {
        items.extend(SpikeAction::ALL.map(MenuItemModel::Spike));
        items.push(MenuItemModel::Separator);
    }
    items.push(MenuItemModel::Quit);
    items
}

/// Что делают пункты меню. Реализует ядро (план 17).
#[derive(Clone)]
pub struct TrayHandlers {
    pub on_open: Arc<dyn Fn(&AppHandle) + Send + Sync>,
    pub on_about: Arc<dyn Fn(&AppHandle) + Send + Sync>,
    pub on_logout: Arc<dyn Fn(&AppHandle) + Send + Sync>,
    pub on_quit: Arc<dyn Fn(&AppHandle) + Send + Sync>,
}

// Ассеты зашиты в бинарник: Link ничего не ищет рядом с exe (ADR 0005).
const ICO_NORMAL: &[u8] = include_bytes!("../icons/tray/tray-normal.ico");
const ICO_GRAY: &[u8] = include_bytes!("../icons/tray/tray-gray.ico");
const PNG_NORMAL_22: &[u8] = include_bytes!("../icons/tray/tray-normal-22.png");
const PNG_GRAY_22: &[u8] = include_bytes!("../icons/tray/tray-gray-22.png");
const PNG_TEMPLATE: &[u8] = include_bytes!("../icons/tray/tray-template.png");
const PNG_TEMPLATE_GRAY: &[u8] = include_bytes!("../icons/tray/tray-template-gray.png");

fn icon_bytes(kind: IconKind) -> &'static [u8] {
    match (kind, std::env::consts::OS) {
        (IconKind::Normal | IconKind::Dot, "windows") => ICO_NORMAL,
        (IconKind::Gray, "windows") => ICO_GRAY,
        (IconKind::Normal | IconKind::Dot, "macos") => PNG_TEMPLATE,
        (IconKind::Gray, "macos") => PNG_TEMPLATE_GRAY,
        (IconKind::Normal | IconKind::Dot, _) => PNG_NORMAL_22,
        (IconKind::Gray, _) => PNG_GRAY_22,
    }
}

/// Template-значок macOS (чёрный с альфой) система сама перекрашивает под светлую и
/// тёмную строку меню.
const IS_TEMPLATE_ICON: bool = cfg!(target_os = "macos");

fn load_icon(kind: IconKind) -> tauri::Result<Image<'static>> {
    Image::from_bytes(icon_bytes(kind))
}

/// Сторона растра значка: macOS рисует 18 pt на 2x, остальные берут 32 и масштабируют сами.
const RENDER_SIZE: u32 = if cfg!(target_os = "macos") { 36 } else { 32 };

/// RGBA значка по оформлению. Непрозрачных пикселей нет — сбой рендера, тогда запасной ассет.
fn render_rgba(look: &TrayLook, kind: IconKind) -> Vec<u8> {
    let (glyph, dot) = badge_icons::direction_colors(look.direction);
    let badge = match kind {
        IconKind::Normal => BadgeState::Normal,
        IconKind::Dot => BadgeState::Dot(dot),
        IconKind::Gray => BadgeState::Gray,
    };
    if IS_TEMPLATE_ICON {
        badge_icons::render_template(look.icon, badge, RENDER_SIZE)
    } else {
        badge_icons::render(look.icon, glyph, badge, RENDER_SIZE)
    }
}

fn look_icon(look: &TrayLook, kind: IconKind) -> tauri::Result<Image<'static>> {
    let rgba = render_rgba(look, kind);
    if rgba.chunks_exact(4).any(|p| p[3] != 0) {
        Ok(Image::new_owned(rgba, RENDER_SIZE, RENDER_SIZE))
    } else {
        load_icon(kind)
    }
}

fn build_menu(
    app: &AppHandle,
    state: &LinkState,
    last_user: Option<&str>,
) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    for item in menu_model(state, last_user, overlay::spike_enabled()) {
        match item {
            MenuItemModel::Spike(action) => menu.append(&MenuItem::with_id(
                app,
                action.id(),
                action.title(),
                true,
                None::<&str>,
            )?)?,
            MenuItemModel::Open => menu.append(&MenuItem::with_id(
                app,
                ID_OPEN,
                "Открыть Link",
                true,
                None::<&str>,
            )?)?,
            MenuItemModel::Separator => menu.append(&PredefinedMenuItem::separator(app)?)?,
            MenuItemModel::Status(text) => menu.append(&MenuItem::with_id(
                app,
                "status",
                text,
                false,
                None::<&str>,
            )?)?,
            MenuItemModel::About => menu.append(&MenuItem::with_id(
                app,
                ID_ABOUT,
                "О программе",
                true,
                None::<&str>,
            )?)?,
            MenuItemModel::Logout => menu.append(&MenuItem::with_id(
                app,
                ID_LOGOUT,
                "Выйти из учётной записи",
                true,
                None::<&str>,
            )?)?,
            MenuItemModel::Quit => menu.append(&MenuItem::with_id(
                app,
                ID_QUIT,
                "Закрыть",
                true,
                None::<&str>,
            )?)?,
        }
    }
    Ok(menu)
}

/// Показать окно, если скрыто; скрыть, если видно и в фокусе (левый клик, UI-SPEC §7.2).
pub fn toggle_main_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let visible = window.is_visible().unwrap_or(false);
    let focused = window.is_focused().unwrap_or(false);
    let minimized = window.is_minimized().unwrap_or(false);
    let tray_available = app
        .try_state::<crate::runtime::Runtime>()
        .map(|rt| rt.meta.tray_available)
        .unwrap_or(true);
    if visible && focused && !minimized {
        let _ = window.hide();
        let _ = crate::window_policy::set_taskbar_presence(&window, tray_available, false);
        // Скрытие в трей не обязано дать Focused(false): сообщаем явно (U-WR-06).
        crate::runtime::emit_main_focus(app, false);
        crate::window_policy::emit_window_hidden(app);
    } else {
        let _ = crate::window_policy::set_taskbar_presence(&window, tray_available, true);
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Собрать значок трея. Ошибка (Linux без AppIndicator) возвращается вызывающему,
/// он трактует её как «трея нет»; паники нет (Pitfall 5).
pub fn build_tray(
    app: &AppHandle,
    state: &LinkState,
    last_user: Option<&str>,
    handlers: TrayHandlers,
) -> tauri::Result<TrayIcon> {
    let menu = build_menu(app, state, last_user)?;
    let on_open = handlers.on_open.clone();
    let look = {
        let mut g = look_lock();
        g.state = Some(state.clone());
        g.last_user = last_user.map(str::to_string);
        g.clone()
    };
    let builder = TrayIconBuilder::with_id(TRAY_ID)
        .icon(look_icon(&look, icon_kind_for(state, look.unread))?)
        .tooltip(tooltip_for(state, look.unread))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            ID_OPEN => (on_open)(app),
            ID_ABOUT => (handlers.on_about)(app),
            ID_LOGOUT => (handlers.on_logout)(app),
            ID_QUIT => (handlers.on_quit)(app),
            id => {
                if let Some(action) = SpikeAction::from_id(id) {
                    overlay::run(app, action);
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            // На Linux события клика нет: остаётся только меню.
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
        });
    builder.icon_as_template(IS_TEMPLATE_ICON).build(app)
}

/// D-24: наложить (или снять) цветную точку на кнопке панели задач. Только Windows;
/// «без мигания»: одно и то же наложение повторно не рисуется заново системой при тех же данных.
pub fn apply_overlay(app: &AppHandle) {
    let look = look_lock().clone();
    let Some(state) = look.state.as_ref() else {
        return;
    };
    let want = crate::window_policy::overlay_wanted(
        state,
        look.unread,
        crate::window_policy::button_visible_now(),
        cfg!(windows),
    );
    #[cfg(windows)]
    if let Some(window) = app.get_webview_window("main") {
        let image = if want {
            let (_, dot) = badge_icons::direction_colors(look.direction);
            Some(Image::new_owned(badge_icons::overlay_dot(dot, 16), 16, 16))
        } else {
            None
        };
        let _ = window.set_overlay_icon(image);
    }
    #[cfg(not(windows))]
    let _ = (app, want);
}

/// Применить оформление к значку и подсказке (меню не трогает).
fn apply_look(app: &AppHandle, look: &TrayLook, state: &LinkState) -> tauri::Result<()> {
    // LNK-12: значок окна и кнопки панели задач — выбранная форма в цвете направления.
    if let Some(window) = app.get_webview_window("main") {
        let (glyph, _) = badge_icons::direction_colors(look.direction);
        let rgba = badge_icons::render(look.icon, glyph, BadgeState::Normal, 32);
        if rgba.chunks_exact(4).any(|p| p[3] != 0) {
            let _ = window.set_icon(Image::new_owned(rgba, 32, 32));
        }
    }
    apply_overlay(app);
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return Ok(());
    };
    // macOS: `set_icon` сбрасывает признак template, и значок становится чёрным на тёмной
    // строке меню. Ставим значок и признак атомарно (на Windows/Linux — обычный set_icon).
    tray.set_icon_with_as_template(
        Some(look_icon(look, icon_kind_for(state, look.unread))?),
        IS_TEMPLATE_ICON,
    )?;
    tray.set_tooltip(Some(tooltip_for(state, look.unread)))?;
    Ok(())
}

/// Обновить значок, подсказку и меню под новое состояние. Перезапуск Explorer
/// (TaskbarCreated) обрабатывает сам tray-icon.
pub fn update_tray(
    app: &AppHandle,
    state: &LinkState,
    last_user: Option<&str>,
) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        // Трея нет, но кнопка панели задач есть: overlay всё равно обновляем.
        look_lock().state = Some(state.clone());
        apply_overlay(app);
        return Ok(());
    };
    let look = {
        let mut g = look_lock();
        g.state = Some(state.clone());
        g.last_user = last_user.map(str::to_string);
        g.clone()
    };
    apply_look(app, &look, state)?;
    tray.set_menu(Some(build_menu(app, state, last_user)?))?;
    Ok(())
}

/// Изменить число бесед, направление или значок и перерисовать трей без смены меню.
/// Перерисовка только при реальном изменении (T-51-11-02).
pub fn set_look(app: &AppHandle, patch: LookPatch) -> tauri::Result<()> {
    let (look, changed) = {
        let mut g = look_lock();
        let before = (g.unread, g.direction, g.icon);
        if let Some(u) = patch.unread {
            g.unread = u;
        }
        if let Some(d) = patch.direction {
            g.direction = d;
        }
        if let Some(i) = patch.icon {
            g.icon = i;
        }
        (g.clone(), before != (g.unread, g.direction, g.icon))
    };
    if !changed {
        return Ok(());
    }
    match &look.state {
        Some(state) => apply_look(app, &look, state),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{LinkUserView, LoginMethod};

    const NAME: &str = "Иванов И.И.";

    fn connected() -> LinkState {
        LinkState::Connected {
            user: LinkUserView {
                id: 1,
                display_name: NAME.into(),
                login: "ivanov".into(),
                can_moderate: false,
            },
            method: LoginMethod::Sso,
            server: "srv".into(),
        }
    }
    fn offline() -> LinkState {
        LinkState::Offline {
            server: "srv".into(),
        }
    }
    fn needs_login() -> LinkState {
        LinkState::NeedsLogin {
            reason: None,
            can_retry_sso: false,
            after_logout: false,
            server: "srv".into(),
        }
    }
    fn pin_mismatch() -> LinkState {
        LinkState::PinMismatch {
            server: "srv".into(),
            expected: "a".into(),
            got: "b".into(),
        }
    }

    #[test]
    fn connected_menu_matches_ui_spec() {
        use MenuItemModel::*;
        assert_eq!(
            menu_model(&connected(), None, false),
            vec![
                Open,
                Separator,
                Status(format!("{NAME} · в сети")),
                Separator,
                About,
                Separator,
                Logout,
                Separator,
                Quit
            ]
        );
    }

    #[test]
    fn spike_items_only_behind_flag() {
        let states = [
            connected(),
            offline(),
            needs_login(),
            pin_mismatch(),
            LinkState::Starting,
            LinkState::NeedsSetup,
            LinkState::Revoked {
                server: "srv".into(),
            },
        ];
        for s in states {
            let off = menu_model(&s, Some(NAME), false);
            assert!(!off.iter().any(|i| matches!(i, MenuItemModel::Spike(_))));

            let mut on = menu_model(&s, Some(NAME), true);
            assert_eq!(on.pop(), Some(MenuItemModel::Quit));
            assert_eq!(on.pop(), Some(MenuItemModel::Separator));
            let tail = on.split_off(on.len() - 5);
            assert_eq!(
                tail,
                SpikeAction::ALL.map(MenuItemModel::Spike).to_vec(),
                "пять пунктов перед «Закрыть»"
            );
            assert_eq!(
                tail.last(),
                Some(&MenuItemModel::Spike(SpikeAction::RecordOnly))
            );
            assert_eq!(
                SpikeAction::RecordOnly.title(),
                "Тест: только записывать состояние (2 мин)"
            );
            on.push(MenuItemModel::Quit);
            assert_eq!(on, off, "остальное меню не меняется");
        }
    }

    #[test]
    fn status_line_per_state() {
        let status = |s: &LinkState, u: Option<&str>| {
            menu_model(s, u, false)
                .into_iter()
                .find_map(|i| match i {
                    MenuItemModel::Status(t) => Some(t),
                    _ => None,
                })
                .unwrap()
        };
        assert_eq!(
            status(&offline(), Some(NAME)),
            format!("{NAME} · нет связи")
        );
        for s in [
            needs_login(),
            LinkState::NeedsSetup,
            LinkState::Revoked {
                server: "srv".into(),
            },
        ] {
            assert_eq!(status(&s, None), "Вход не выполнен");
            assert!(!menu_model(&s, None, false).contains(&MenuItemModel::Logout));
        }
        assert_eq!(
            status(&pin_mismatch(), None),
            "Сертификат сервера изменился"
        );
        assert!(!menu_model(&pin_mismatch(), None, false).contains(&MenuItemModel::Logout));
        assert!(menu_model(&offline(), Some(NAME), false).contains(&MenuItemModel::Logout));
    }

    #[test]
    fn tooltips_follow_ui_spec() {
        assert_eq!(tooltip_for(&offline(), 0), "Trackly Link — нет связи");
        assert_eq!(tooltip_for(&connected(), 0), "Trackly Link");
        assert_eq!(tooltip_for(&LinkState::Starting, 0), "Trackly Link");
        assert_eq!(
            tooltip_for(&needs_login(), 0),
            "Trackly Link — требуется вход"
        );
        assert_eq!(
            tooltip_for(&LinkState::NeedsSetup, 0),
            "Trackly Link — требуется вход"
        );
        assert_eq!(
            tooltip_for(&pin_mismatch(), 0),
            "Trackly Link — сертификат сервера изменился"
        );
        // Серые состояния не показывают число.
        assert_eq!(tooltip_for(&offline(), 4), "Trackly Link — нет связи");
    }

    #[test]
    fn tooltip_counts_conversations_with_declension() {
        let table = [
            (1, "беседа"),
            (2, "беседы"),
            (5, "бесед"),
            (11, "бесед"),
            (21, "беседа"),
            (22, "беседы"),
            (25, "бесед"),
            (111, "бесед"),
        ];
        for (n, word) in table {
            assert_eq!(
                tooltip_for(&connected(), n),
                format!("Trackly Link — {n} {word} с непрочитанным"),
                "n={n}"
            );
        }
    }

    #[test]
    fn icon_kind_table() {
        assert_eq!(icon_kind_for(&connected(), 0), IconKind::Normal);
        assert_eq!(icon_kind_for(&LinkState::Starting, 0), IconKind::Normal);
        assert_eq!(icon_kind_for(&connected(), 3), IconKind::Dot);
        assert_eq!(icon_kind_for(&LinkState::Starting, 1), IconKind::Dot);
        for s in [
            offline(),
            needs_login(),
            LinkState::NeedsSetup,
            pin_mismatch(),
        ] {
            assert_eq!(icon_kind_for(&s, 0), IconKind::Gray);
            assert_eq!(icon_kind_for(&s, 7), IconKind::Gray);
        }
    }

    #[test]
    fn rendered_icon_follows_look() {
        let look = TrayLook {
            direction: 'B',
            icon: 1,
            ..TrayLook::default()
        };
        let other = TrayLook {
            direction: 'V',
            icon: 2,
            ..TrayLook::default()
        };
        assert_ne!(
            render_rgba(&look, IconKind::Normal),
            render_rgba(&other, IconKind::Normal)
        );
        assert_ne!(
            render_rgba(&look, IconKind::Normal),
            render_rgba(&look, IconKind::Dot)
        );
        assert!(look_icon(&look, IconKind::Dot).is_ok());
    }

    #[test]
    fn about_sits_between_status_and_exit_block_in_every_state() {
        use MenuItemModel::*;
        for s in [connected(), offline(), needs_login(), pin_mismatch()] {
            let m = menu_model(&s, Some(NAME), false);
            let a = m.iter().position(|i| *i == About).expect("About");
            assert!(matches!(m[a - 2], Status(_)));
            assert_eq!(m[a - 1], Separator);
            assert_eq!(m[a + 1], Separator);
            assert_eq!(*m.last().unwrap(), Quit);
            assert_eq!(m.iter().filter(|i| **i == About).count(), 1);
        }
    }

    #[test]
    fn no_autostart_item_in_any_menu() {
        // D-17: в модели нет варианта автозапуска, а тексты не содержат слова.
        for s in [connected(), offline(), needs_login(), pin_mismatch()] {
            for item in menu_model(&s, Some(NAME), false) {
                if let MenuItemModel::Status(t) = item {
                    assert!(!t.to_lowercase().contains("автозапуск"));
                }
            }
        }
    }

    fn png_size(b: &[u8]) -> (u32, u32) {
        assert_eq!(&b[..8], b"\x89PNG\r\n\x1a\n", "не PNG");
        (
            u32::from_be_bytes(b[16..20].try_into().unwrap()),
            u32::from_be_bytes(b[20..24].try_into().unwrap()),
        )
    }

    fn ico_sizes(b: &[u8]) -> Vec<u32> {
        assert_eq!(&b[..4], [0, 0, 1, 0], "не ICO");
        let n = u16::from_le_bytes([b[4], b[5]]) as usize;
        (0..n)
            .map(|i| {
                let w = b[6 + 16 * i];
                if w == 0 {
                    256
                } else {
                    u32::from(w)
                }
            })
            .collect()
    }

    #[test]
    fn icon_assets_are_valid() {
        for ico in [ICO_NORMAL, ICO_GRAY] {
            let sizes = ico_sizes(ico);
            for want in [16, 20, 24, 32] {
                assert!(sizes.contains(&want), "в ICO нет кадра {want}: {sizes:?}");
            }
        }
        assert_eq!(png_size(PNG_NORMAL_22), (22, 22));
        assert_eq!(png_size(PNG_GRAY_22), (22, 22));
        assert_eq!(png_size(PNG_TEMPLATE), (36, 36));
        assert_eq!(png_size(PNG_TEMPLATE_GRAY), (36, 36));
    }

    #[test]
    fn icons_decode_with_tauri() {
        // image-png / image-ico: Tauri должен принять ассеты на этой платформе.
        assert!(load_icon(IconKind::Normal).is_ok());
        assert!(load_icon(IconKind::Gray).is_ok());
        // ICO используется только на Windows, но должен читаться везде.
        assert!(Image::from_bytes(ICO_NORMAL).is_ok());
        assert!(Image::from_bytes(ICO_GRAY).is_ok());
    }
}
