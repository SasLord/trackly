//! Значок приложения по выбору в «Настройках» (55.4 D-13, D-14): ярлыки Windows и Dock macOS.
//! Значок окна и кнопки панели задач ставит `tray::apply_look`.
//!
//! Windows: девять значков (направление x форма) вшиты в exe ресурсами (`build.rs`), рядом с
//! exe ничего не пишется. Меняются только ярлыки, которые ведут на этот же exe; ярлык
//! загружается и сохраняется целиком, поэтому его AppUserModelID и параметры остаются.
//! Сбой не мешает работе: он только пишется в журнал.

/// Номер первого ресурса. У основного значка exe номер 32512, а Проводник показывает значок
/// с наименьшим номером, поэтому варианты стоят после него.
pub const FIRST_RESOURCE_ID: u16 = 32601;

/// Направления в порядке номеров ресурсов.
pub const DIRECTIONS: [char; 3] = ['A', 'B', 'V'];

/// Номер ресурса значка: неизвестное направление -> A, форма приводится к 1..=3.
pub fn resource_id(direction: char, shape: u8) -> u16 {
    let d = DIRECTIONS
        .iter()
        .position(|x| *x == direction)
        .unwrap_or_default() as u16;
    FIRST_RESOURCE_ID + d * 3 + u16::from(shape.clamp(1, 3)) - 1
}

/// Нужно ли менять ярлык: он ведёт на наш exe и показывает другой значок.
#[cfg_attr(not(windows), allow(dead_code))]
fn needs_update(target: &str, exe: &str, icon_path: &str, icon_index: i32, want: i32) -> bool {
    let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    same(target, exe) && !(same(icon_path, exe) && icon_index == want)
}

/// Привести значок приложения к выбору. Вызывается только из `link_set_look`.
pub fn sync(app: &tauri::AppHandle, direction: char, shape: u8) {
    #[cfg(windows)]
    {
        let _ = app;
        win::schedule(resource_id(direction, shape));
    }
    #[cfg(target_os = "macos")]
    {
        let _ = app.run_on_main_thread(move || mac::set_dock_icon(direction, shape));
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = (app, direction, shape);
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    macro_rules! tile {
        ($n:literal) => {
            include_bytes!(concat!("../icons/app/mac/", $n, ".png")).as_slice()
        };
    }
    const TILES: [&[u8]; 9] = [
        tile!("A1"),
        tile!("A2"),
        tile!("A3"),
        tile!("B1"),
        tile!("B2"),
        tile!("B3"),
        tile!("V1"),
        tile!("V2"),
        tile!("V3"),
    ];

    #[allow(unsafe_code)]
    pub fn set_dock_icon(direction: char, shape: u8) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let i = usize::from(super::resource_id(direction, shape) - super::FIRST_RESOURCE_ID);
        let data = NSData::with_bytes(TILES[i]);
        let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else {
            tracing::warn!("значок Dock не разобран");
            return;
        };
        let app = NSApplication::sharedApplication(mtm);
        // SAFETY: главный поток (mtm), изображение живо до конца вызова, AppKit его удерживает.
        unsafe { app.setApplicationIconImage(Some(&image)) };
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod win {
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    use windows::core::{Interface, GUID, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READWRITE,
    };
    use windows::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_RoamingAppData, IShellLinkW, SHChangeNotify,
        SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT, SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM,
        SHCNF_IDLIST, SHCNF_PATHW,
    };

    /// Пока сервер не отдал настройки, оформление бывает исходным: ждём последнего значения.
    const SETTLE: Duration = Duration::from_secs(2);
    static GENERATION: AtomicU64 = AtomicU64::new(0);

    pub fn schedule(id: u16) {
        let mine = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        let spawned = std::thread::Builder::new()
            .name("link-shortcuts".into())
            .spawn(move || {
                std::thread::sleep(SETTLE);
                if GENERATION.load(Ordering::SeqCst) == mine {
                    run(i32::from(id));
                }
            });
        if let Err(e) = spawned {
            tracing::warn!("значок ярлыков Link: поток не запущен: {e}");
        }
    }

    fn run(id: i32) {
        let exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!("значок ярлыков Link: путь exe неизвестен: {e}");
                return;
            }
        };
        // SAFETY: COM инициализируется и освобождается в этом же потоке; все объекты COM
        // живут внутри update_all и освобождены до CoUninitialize.
        unsafe {
            if let Err(e) = CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() {
                tracing::warn!("значок ярлыков Link: COM недоступен: {e}");
                return;
            }
            update_all(&exe, id);
            CoUninitialize();
        }
    }

    fn update_all(exe: &Path, id: i32) {
        let mut changed = 0;
        for lnk in shortcuts() {
            match update(&lnk, exe, -id) {
                Ok(true) => changed += 1,
                Ok(false) => {}
                Err(e) => tracing::warn!("значок ярлыка Link не изменён: {e}"),
            }
        }
        if changed > 0 {
            tracing::info!(changed, "значок ярлыков Link обновлён");
            // SAFETY: событие без параметров, указатели не передаются.
            unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
        }
    }

    /// Папка пользователя: с учётом перенаправления (OneDrive, терминальный сервер).
    fn known(id: &GUID) -> Option<PathBuf> {
        // SAFETY: возвращённую строку освобождаем сами, как требует SHGetKnownFolderPath.
        unsafe {
            let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            s.map(PathBuf::from)
        }
    }

    /// Ярлыки рабочего стола, меню «Пуск» (и папок первого уровня) и закреплённые.
    fn shortcuts() -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = known(&FOLDERID_Desktop).into_iter().collect();
        if let Some(programs) = known(&FOLDERID_Programs) {
            if let Ok(rd) = std::fs::read_dir(&programs) {
                dirs.extend(rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
            }
            dirs.push(programs);
        }
        if let Some(roaming) = known(&FOLDERID_RoamingAppData) {
            let pinned = roaming.join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned");
            dirs.push(pinned.join("TaskBar"));
            dirs.push(pinned.join("StartMenu"));
        }
        dirs.iter()
            .filter_map(|d| std::fs::read_dir(d).ok())
            .flat_map(|rd| rd.flatten().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")))
            .collect()
    }

    fn wide(p: &Path) -> Vec<u16> {
        p.as_os_str().encode_wide().chain(Some(0)).collect()
    }

    fn text(buf: &[u16]) -> String {
        let n = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..n])
    }

    fn update(lnk: &Path, exe: &Path, index: i32) -> windows::core::Result<bool> {
        let (lnk, exe_w) = (wide(lnk), wide(exe));
        // SAFETY: буферы с завершающим нулём живут до конца функции, COM инициализирован в run.
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let file: IPersistFile = link.cast()?;
            file.Load(PCWSTR(lnk.as_ptr()), STGM_READWRITE)?;
            let mut buf = [0u16; 1024];
            link.GetPath(&mut buf, std::ptr::null_mut(), 0)?;
            let target = text(&buf);
            let mut buf = [0u16; 1024];
            let mut current = 0i32;
            link.GetIconLocation(&mut buf, &mut current)?;
            let exe = exe.to_string_lossy();
            if !super::needs_update(&target, &exe, &text(&buf), current, index) {
                return Ok(false);
            }
            link.SetIconLocation(PCWSTR(exe_w.as_ptr()), index)?;
            file.Save(PCWSTR::null(), true)?;
            SHChangeNotify(
                SHCNE_UPDATEITEM,
                SHCNF_PATHW,
                Some(lnk.as_ptr().cast()),
                None,
            );
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_ids_are_distinct_and_after_the_main_icon() {
        let mut ids: Vec<u16> = DIRECTIONS
            .iter()
            .flat_map(|d| (1..=3).map(|s| resource_id(*d, s)))
            .collect();
        assert_eq!(ids, (32601..=32609).collect::<Vec<u16>>());
        ids.dedup();
        assert_eq!(ids.len(), 9);
        const { assert!(FIRST_RESOURCE_ID > 32512) };
        assert_eq!(resource_id('x', 0), resource_id('A', 1));
        assert_eq!(resource_id('V', 9), resource_id('V', 3));
    }

    /// Чужие ярлыки не трогаются, свой с нужным значком не переписывается.
    #[test]
    fn only_own_shortcut_with_another_icon_is_updated() {
        let exe = r"C:\Apps\Trackly Link\trackly-link.exe";
        let up = r"c:\apps\trackly link\TRACKLY-LINK.EXE";
        assert!(needs_update(up, exe, "", 0, -32603));
        assert!(needs_update(exe, exe, up, -32601, -32603));
        assert!(!needs_update(exe, exe, up, -32603, -32603));
        assert!(!needs_update(r"C:\Apps\other.exe", exe, "", 0, -32603));
        assert!(!needs_update("", exe, "", 0, -32603));
    }
}
