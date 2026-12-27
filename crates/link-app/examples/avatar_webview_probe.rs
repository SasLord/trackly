//! Проба фазы 55.3: рисует ли webview Link выбранный файл и ответ схемы `trackly-att` на
//! canvas под настоящей CSP из `tauri.conf.json`, и работает ли там окно кадрирования.
//!
//! Запуск — `pnpm --dir link-ui probe:avatar` (нужен экран). Это пример, а не бинарник:
//! в установщик не попадает. Аргументы: `<каталог страницы> <каталог данных webview>
//! [--mutate]`. Код выхода: 0 — проверки прошли, 1 — нет, 2 — страница не ответила.

use std::borrow::Cow;
use std::io::Cursor;
use std::path::PathBuf;
use std::time::Duration;

use image::codecs::{
    jpeg::JpegEncoder,
    png::PngEncoder,
    webp::{WebPDecoder, WebPEncoder},
};
use image::{DynamicImage, ImageDecoder, ImageEncoder, Rgba, RgbaImage};
use link_app::att_protocol::{build_response, parse_uri, status_response, Fetched, APP_ORIGINS};
use serde::{Deserialize, Serialize};
use tauri::http::{header, StatusCode};
use tauri::utils::assets::{AssetKey, AssetsIter, CspHash};
use tauri::{State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const TIMEOUT: Duration = Duration::from_secs(60);
const DEV_ORIGIN: &str = "http://localhost:1421";
/// Проверки, без которых отчёт неполон, то есть красный.
const REQUIRED: [&str; 16] = [
    "W1", "W2", "W3", "W4", "W5", "W6a", "W6b", "W6c", "W6d", "W7", "W8", "W9", "W10", "W11",
    "W12", "W13",
];

/// Собранная страница пробы вместо встроенного интерфейса Link.
struct DirAssets(PathBuf);

impl tauri::Assets<tauri::Wry> for DirAssets {
    fn get(&self, key: &AssetKey) -> Option<Cow<'_, [u8]>> {
        std::fs::read(self.0.join(key.as_ref().trim_start_matches('/')))
            .ok()
            .map(Cow::Owned)
    }
    fn iter(&self) -> Box<AssetsIter<'_>> {
        Box::new(std::iter::empty())
    }
    fn csp_hashes(&self, _: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        Box::new(std::iter::empty())
    }
}

#[derive(Clone, Serialize)]
struct Sample {
    id: i64,
    label: String,
    mime: &'static str,
    orientation: u16,
    #[serde(skip)]
    bytes: Vec<u8>,
}

struct Probe {
    samples: Vec<Sample>,
    mutate: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Setup {
    mutate: bool,
    jpeg: Vec<Sample>,
    transparent: Sample,
    webp: Vec<Sample>,
    webp_odd: Vec<Sample>,
    png: Sample,
}

#[derive(Deserialize)]
struct Check {
    id: String,
    ok: bool,
    detail: String,
}

/// 240x160: четверти красная, зелёная, синяя, жёлтая (по строкам).
fn quarters(transparent_corner: bool) -> DynamicImage {
    let (w, h) = (240, 160);
    DynamicImage::ImageRgba8(RgbaImage::from_fn(w, h, |x, y| {
        Rgba(match (x < w / 2, y < h / 2) {
            (true, true) if transparent_corner => [0, 0, 0, 0],
            (true, true) => [220, 30, 30, 255],
            (false, true) => [30, 170, 30, 255],
            (true, false) => [30, 30, 220, 255],
            (false, false) => [230, 220, 30, 255],
        })
    }))
}

/// Блок TIFF с единственным тегом Orientation, старший байт первым.
fn exif(orientation: u16) -> Vec<u8> {
    let mut t = b"MM\0\x2A\0\0\0\x08".to_vec();
    t.extend(1u16.to_be_bytes());
    t.extend(0x0112u16.to_be_bytes());
    t.extend(3u16.to_be_bytes());
    t.extend(1u32.to_be_bytes());
    t.extend(orientation.to_be_bytes());
    t.extend([0; 6]);
    t
}

/// То же, младший байт первым.
fn exif_le(orientation: u16) -> Vec<u8> {
    let mut t = b"II\x2A\0\x08\0\0\0".to_vec();
    t.extend(1u16.to_le_bytes());
    t.extend(0x0112u16.to_le_bytes());
    t.extend(3u16.to_le_bytes());
    t.extend(1u32.to_le_bytes());
    t.extend(orientation.to_le_bytes());
    t.extend([0; 6]);
    t
}

/// Необычные блоки EXIF: разбор на странице обязан дать то же, что крейт `image`.
fn odd_exif() -> Vec<(&'static str, Vec<u8>)> {
    let patched = |at: usize, value: u8| {
        let mut t = exif(6);
        t[at] = value;
        t
    };
    vec![
        ("prefix", [b"Exif\0\0".as_slice(), &exif(6)].concat()),
        ("orientation-0", exif(0)),
        ("orientation-9", exif(9)),
        ("orientation-262", exif(262)),
        ("count-2", patched(17, 2)),
        ("format-long", patched(13, 4)),
        ("ifd-outside", patched(4, 0xFF)),
        ("many-entries", patched(8, 0xFF)),
        ("cut-value", exif(6)[..19].to_vec()),
        ("cut-header", exif(6)[..6].to_vec()),
        ("bad-magic", patched(0, b'X')),
    ]
}

/// WebP с данным блоком EXIF и ориентация, которую в нём видит сервер.
fn webp(img: &DynamicImage, exif: Vec<u8>) -> (Vec<u8>, u16) {
    let mut buf = Cursor::new(Vec::new());
    let mut encoder = WebPEncoder::new_lossless(&mut buf);
    encoder.set_exif_metadata(exif).expect("WebP EXIF");
    img.write_with_encoder(encoder).expect("encode sample");
    let bytes = buf.into_inner();
    let seen = WebPDecoder::new(Cursor::new(&bytes))
        .and_then(|mut d| d.orientation())
        .expect("read WebP orientation");
    (bytes, seen.to_exif().into())
}

fn encode<E: ImageEncoder>(mut encoder: E, img: &DynamicImage, orientation: Option<u16>) {
    if let Some(o) = orientation {
        encoder
            .set_exif_metadata(exif(o))
            .expect("encoder supports EXIF");
    }
    img.write_with_encoder(encoder).expect("encode sample");
}

fn samples() -> Vec<Sample> {
    let img = quarters(false);
    let mut out = Vec::new();
    let mut push = |label: String, mime, orientation, bytes: Vec<u8>| {
        out.push(Sample {
            id: out.len() as i64 + 1,
            label,
            mime,
            orientation,
            bytes,
        });
    };
    for o in 1..=8 {
        let mut buf = Cursor::new(Vec::new());
        encode(JpegEncoder::new_with_quality(&mut buf, 95), &img, Some(o));
        push(format!("exif-{o}.jpg"), "image/jpeg", o, buf.into_inner());
    }
    let mut buf = Cursor::new(Vec::new());
    encode(PngEncoder::new(&mut buf), &quarters(true), None);
    push("transparent.png".into(), "image/png", 1, buf.into_inner());
    let mut buf = Cursor::new(Vec::new());
    encode(PngEncoder::new(&mut buf), &img, Some(6));
    push("exif-6.png".into(), "image/png", 6, buf.into_inner());
    for o in 1..=8 {
        let (bytes, seen) = webp(&img, if o % 2 == 0 { exif_le(o) } else { exif(o) });
        assert_eq!(seen, o, "image crate reads the WebP orientation");
        push(format!("exif-{o}.webp"), "image/webp", o, bytes);
    }
    for (name, block) in odd_exif() {
        let (bytes, seen) = webp(&img, block);
        push(format!("{name}.webp"), "image/webp", seen, bytes);
    }
    out
}

#[tauri::command]
fn probe_setup(probe: State<'_, Probe>) -> Setup {
    let s = &probe.samples;
    Setup {
        mutate: probe.mutate,
        jpeg: s[..8].to_vec(),
        transparent: s[8].clone(),
        png: s[9].clone(),
        webp: s[10..18].to_vec(),
        webp_odd: s[18..].to_vec(),
    }
}

#[tauri::command]
fn probe_bytes(id: i64, probe: State<'_, Probe>) -> Result<tauri::ipc::Response, String> {
    let s = probe.samples.iter().find(|s| s.id == id);
    s.map(|s| tauri::ipc::Response::new(s.bytes.clone()))
        .ok_or_else(|| "no such sample".into())
}

#[tauri::command]
fn probe_report(window: WebviewWindow, checks: Vec<Check>, user_agent: String) {
    println!("webview: {user_agent}");
    let url = window.url().expect("window url");
    let origin = format!("{}://{}", url.scheme(), url.host_str().unwrap_or_default());
    let origin_ok = APP_ORIGINS.contains(&origin.as_str()) && url.port().is_none();
    println!("[W0] {} origin {origin}", mark(origin_ok));
    for c in &checks {
        println!("[{}] {} {}", c.id, mark(c.ok), c.detail);
    }
    let complete = REQUIRED
        .iter()
        .all(|id| checks.iter().any(|c| c.id == *id && c.ok));
    let failed = checks.iter().any(|c| !c.ok);
    std::process::exit(i32::from(!(origin_ok && complete && !failed)));
}

fn mark(ok: bool) -> &'static str {
    if ok {
        "ok"
    } else {
        "FAIL"
    }
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let page = PathBuf::from(args.next().expect("page directory"));
    let data = PathBuf::from(args.next().expect("webview data directory"));
    let mutate = args.any(|a| a == "--mutate");

    let mut context: tauri::Context<tauri::Wry> = tauri::generate_context!();
    assert!(
        !tauri::is_dev(),
        "run with --features tauri/custom-protocol, otherwise the window opens {DEV_ORIGIN}"
    );
    context.set_assets(Box::new(DirAssets(page)));
    // Окно Link из конфига не создаётся, но его аргументы WebView2 нужны и пробе.
    let windows = std::mem::take(&mut context.config_mut().app.windows);
    let browser_args = windows
        .iter()
        .find_map(|w| w.additional_browser_args.clone());

    let probe = Probe {
        samples: samples(),
        mutate,
    };
    let served = probe.samples.clone();

    tauri::Builder::default()
        .manage(probe)
        .register_uri_scheme_protocol("trackly-att", move |_ctx, request| {
            let origin = request
                .headers()
                .get(header::ORIGIN)
                .and_then(|v| v.to_str().ok());
            let sample = parse_uri(request.uri().path())
                .ok()
                .and_then(|(id, _)| served.iter().find(|s| s.id == id));
            match sample {
                Some(s) => build_response(
                    &Fetched {
                        status: 200,
                        mime: s.mime.into(),
                        content_range: None,
                        name: Some(s.label.clone()),
                        inline: true,
                        bytes: s.bytes.clone(),
                    },
                    false,
                    origin,
                ),
                None => status_response(StatusCode::NOT_FOUND, origin),
            }
        })
        .invoke_handler(tauri::generate_handler![
            probe_setup,
            probe_bytes,
            probe_report
        ])
        .setup(move |app| {
            let mut window =
                WebviewWindowBuilder::new(app, "probe", WebviewUrl::App("index.html".into()))
                    .title("avatar webview probe")
                    .inner_size(720.0, 500.0);
            // WKWebView каталог данных не принимает, там временность даёт приватный режим.
            window = if cfg!(target_os = "macos") {
                window.incognito(true)
            } else {
                window.data_directory(data)
            };
            if let Some(a) = &browser_args {
                window = window.additional_browser_args(a);
            }
            window.build()?;
            std::thread::spawn(|| {
                std::thread::sleep(TIMEOUT);
                eprintln!("probe: no report from the page in {TIMEOUT:?}");
                std::process::exit(2);
            });
            Ok(())
        })
        .run(context)
        .expect("run probe");
}
