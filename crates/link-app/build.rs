// Номера и порядок значков одни для ресурсов exe и для кода, который их выбирает (IN-07).
include!("src/icon_ids.rs");

/// Значки приложения по выбору пользователя.
fn variant_icons_rc() -> String {
    let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default())
        .join("icons")
        .join("app");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed=src/icon_ids.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let mut rc = String::new();
    for d in DIRECTIONS {
        for shape in 1..=SHAPES {
            let id = resource_id(d, shape);
            let path = dir.join(format!("{d}{shape}.ico"));
            let path = path.display().to_string().replace('\\', "\\\\");
            rc.push_str(&format!("{id} ICON \"{path}\"\n"));
        }
    }
    rc
}

fn main() {
    // tauri_build вкладывает манифест Common Controls 6 только в бинарники пакета. Примеру
    // (avatar_webview_probe) он тоже нужен: без него процесс на Windows падает при загрузке
    // с 0xc0000139 (STATUS_ENTRYPOINT_NOT_FOUND).
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-examples=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-examples=/MANIFESTDEPENDENCY:type='win32' \
             name='Microsoft.Windows.Common-Controls' version='6.0.0.0' \
             processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
    let windows = tauri_build::WindowsAttributes::new().append_rc_content(variant_icons_rc());
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("tauri-build");
}
