/// Значки приложения по выбору пользователя: номера те же, что в `src/app_icon.rs`.
fn variant_icons_rc() -> String {
    let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default())
        .join("icons")
        .join("app");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut rc = String::new();
    let mut id = 32601;
    for d in ['A', 'B', 'V'] {
        for shape in 1..=3 {
            let path = dir.join(format!("{d}{shape}.ico"));
            let path = path.display().to_string().replace('\\', "\\\\");
            rc.push_str(&format!("{id} ICON \"{path}\"\n"));
            id += 1;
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
