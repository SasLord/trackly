//! Файлы значков совпадают с отрисовкой (55.4 D-15). Если тест красный после правки знака:
//! `cargo run --release -p link-app --example gen_app_icons`.

#[path = "common/app_icons.rs"]
mod set;

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("icons")
}

/// Прозрачные пиксели сравниваются только по альфе: BMP и PNG вправе хранить под ними что угодно.
fn assert_same(name: &str, got: &[u8], want: &[u8]) {
    assert_eq!(got.len(), want.len(), "{name}: размер");
    let diff = got
        .chunks_exact(4)
        .zip(want.chunks_exact(4))
        .filter(|(g, w)| g[3] != w[3] || (w[3] != 0 && g != w))
        .count();
    assert_eq!(diff, 0, "{name}: отличается пикселей {diff}");
}

#[test]
fn png_files_match_the_renderer() {
    for (name, size, want) in set::pngs() {
        let img = image::open(root().join(&name))
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .to_rgba8();
        assert_eq!((img.width(), img.height()), (size, size), "{name}");
        assert_same(&name, img.as_raw(), &want);
    }
}

#[test]
fn ico_files_match_the_renderer() {
    for (name, frames) in set::icos() {
        let f = std::fs::File::open(root().join(&name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let dir = ico::IconDir::read(f).unwrap();
        assert_eq!(dir.entries().len(), frames.len(), "{name}");
        for (entry, (size, want)) in dir.entries().iter().zip(frames) {
            let img = entry.decode().unwrap();
            assert_eq!(img.width(), size, "{name}");
            assert_same(&format!("{name} {size}"), img.rgba_data(), &want);
        }
    }
}

#[test]
fn icns_holds_every_size() {
    let b = std::fs::read(root().join("icon.icns")).unwrap();
    let be = |i: usize| u32::from_be_bytes(b[i..i + 4].try_into().unwrap()) as usize;
    assert_eq!(&b[..4], b"icns");
    assert_eq!(be(4), b.len());
    let mut at = 8;
    for (kind, size) in set::ICNS {
        assert_eq!(&b[at..at + 4], &kind);
        let len = be(at + 4);
        let img = image::load_from_memory(&b[at + 8..at + len]).unwrap();
        assert_eq!(img.width(), size);
        // Большие кадры сверяются размером: рисует их тот же код, что 32 и 128.
        if size <= 128 {
            assert_same("icon.icns", img.to_rgba8().as_raw(), &set::icns_tile(size));
        }
        at += len;
    }
    assert_eq!(at, b.len());
}

/// Прежняя картинка (не из отрисовки) в каталоге не осталась.
#[test]
fn no_icon_files_outside_the_set() {
    let mut known: Vec<String> = set::pngs().into_iter().map(|p| p.0).collect();
    known.extend(set::icos().into_iter().map(|i| i.0));
    known.extend(["icon.icns", "masks/README.md"].map(String::from));
    let mut stack = vec![root()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let rel = p.strip_prefix(root()).unwrap().to_string_lossy();
            let rel = rel.replace('\\', "/");
            assert!(
                rel == ".DS_Store" || known.contains(&rel),
                "{rel}: файла нет в наборе"
            );
        }
    }
}

/// Настоящий `build.rs` с подставным `tauri_build`, который запоминает текст ресурсов.
mod build_script {
    pub mod tauri_build {
        use std::cell::RefCell;
        thread_local!(pub static RC: RefCell<String> = const { RefCell::new(String::new()) });

        pub struct WindowsAttributes;
        impl WindowsAttributes {
            pub fn new() -> Self {
                Self
            }
            pub fn append_rc_content(self, rc: String) -> Self {
                RC.with(|c| c.borrow_mut().push_str(&rc));
                self
            }
        }
        pub struct Attributes;
        impl Attributes {
            pub fn new() -> Self {
                Self
            }
            pub fn windows_attributes(self, _: WindowsAttributes) -> Self {
                self
            }
        }
        pub fn try_build(_: Attributes) -> Result<(), String> {
            Ok(())
        }
    }
    include!("../build.rs");

    pub fn resources() -> String {
        main();
        tauri_build::RC.with(|c| c.borrow().clone())
    }
}

/// D-13, D-14: под номером, который программа ставит ярлыку, в exe лежит значок именно этого
/// направления и этой формы.
#[test]
fn exe_resources_match_the_ids_the_app_asks_for() {
    use link_app::app_icon::{resource_id, DIRECTIONS};
    let rc = build_script::resources();
    let mut got: Vec<(u16, String)> = rc
        .lines()
        .map(|line| {
            let (id, path) = line.split_once(" ICON ").expect(line);
            let path = PathBuf::from(path.trim_matches('"').replace("\\\\", "\\"));
            assert_eq!(path.parent().unwrap(), root().join("app"), "{line}");
            assert!(path.is_file(), "{line}: файла нет");
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (id.parse().expect(line), name)
        })
        .collect();
    got.sort();
    let mut want = Vec::new();
    for d in DIRECTIONS {
        for shape in 1..=3 {
            want.push((resource_id(d, shape), format!("{d}{shape}.ico")));
        }
    }
    want.sort();
    assert_eq!(got, want);
    assert_eq!(want.len(), 9);
}

/// Dock macOS берёт картинку по тому же порядку номеров (D-13).
#[test]
fn dock_tiles_follow_the_same_order() {
    use link_app::app_icon::DIRECTIONS;
    let src = include_str!("../src/app_icon.rs");
    let list = src.split_once("const TILES").expect("TILES").1;
    let list = list.split_once("];\n").expect("конец TILES").0;
    let got: Vec<&str> = list
        .split("tile!(\"")
        .skip(1)
        .map(|t| t.split('"').next().unwrap())
        .collect();
    let want: Vec<String> = DIRECTIONS
        .iter()
        .flat_map(|d| (1..=3).map(move |s| format!("{d}{s}")))
        .collect();
    assert_eq!(got, want);
}

/// D-12: exe, установщик и DMG собираются из нового набора, стандартный знак - форма 3 «Сланец».
#[test]
fn bundle_uses_the_default_icon_of_the_set() {
    assert_eq!(set::DEFAULT, ('A', 3));
    let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    let mut known: Vec<String> = set::pngs().into_iter().map(|p| p.0).collect();
    known.extend(["icon.ico", "icon.icns"].map(String::from));
    let icons: Vec<&str> = conf["bundle"]["icon"]
        .as_array()
        .expect("bundle.icon")
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    for icon in &icons {
        let name = icon.strip_prefix("icons/").expect(icon);
        assert!(known.iter().any(|k| k == name), "{icon}: не из набора");
        assert!(
            !name.starts_with("app/") && !name.starts_with("tray/"),
            "{icon}: не стандартный знак"
        );
    }
    // tauri-build берёт для exe первый .ico списка.
    let ico = icons.iter().find(|i| i.ends_with(".ico"));
    assert_eq!(ico, Some(&"icons/icon.ico"));
    assert!(icons.contains(&"icons/icon.icns"));
    let windows = &conf["bundle"]["windows"];
    assert_eq!(windows["nsis"]["installerIcon"], "icons/icon.ico");
    // Другие картинки установщика вернули бы чужой знак мимо набора.
    for key in ["headerImage", "sidebarImage", "uninstallerIcon", "template"] {
        assert!(windows["nsis"][key].is_null(), "nsis.{key}");
    }
    assert!(windows["iconPath"].is_null() || windows["iconPath"] == "icons/icon.ico");
}

/// Выбор в «Оформлении» доходит до ярлыков и Dock теми же значениями, что до трея (D-13).
#[test]
fn look_command_updates_the_app_icon() {
    let src = include_str!("../src/commands.rs");
    let body = src
        .split_once("pub fn link_set_look(")
        .expect("link_set_look")
        .1;
    let body = body.split_once("\n}\n").unwrap().0;
    let tray = body.find("crate::tray::set_look(").expect("трей");
    let line = "\n    crate::app_icon::sync(&app, direction, icon);\n";
    // Раньше трея: его сбой выходит из команды и не должен отменять ярлыки и Dock (D-14).
    assert!(body.find(line).is_some_and(|at| at < tray), "{body}");
}
