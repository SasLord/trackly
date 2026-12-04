//! Обновление Link на моке сервера с настоящим SPKI-пином (D-04, D-06, D-10). Ключи фикстур
//! одноразовые; боевой UPDATE_PUBLIC_KEYS не используется. Имена вымышленные.

mod common;

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use common::{bytes_response, ident, json, pin_of, spawn, Handler, MockSrv};
use link_app::http_client::{DeviceCreds, HttpError, LinkHttp};
use link_app::runtime::AppControl;
use link_app::update::{
    clean_updates_dir, download_installer, install_when_ready, is_idle, BusyGuard, IdleProbe,
    Installer, UpdateError,
};
use link_proto::{
    parse_descriptor, UpdateTarget, VerifyError, PATH_UPDATE_CHECK, PATH_UPDATE_DOWNLOAD,
};

const FIX: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../link-proto/tests/fixtures/update"
);
const PUB_A: &str = include_str!("../../link-proto/tests/fixtures/update/pub-a.txt");
const D2: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.2.json");
const SIG2: &str = include_str!("../../link-proto/tests/fixtures/update/v0.0.2.json.sig");
const SIG2_FOREIGN: &str =
    include_str!("../../link-proto/tests/fixtures/update/v0.0.2.foreign.json.sig");
const EXE1: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.1.exe");
const EXE2: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.2.exe");

fn target(sig: &str) -> UpdateTarget {
    let d = parse_descriptor(D2).unwrap();
    UpdateTarget {
        version: d.version,
        sha256: d.sha256,
        size: d.size,
        descriptor: String::from_utf8(D2.to_vec()).unwrap(),
        signature: sig.to_string(),
    }
}

fn http(port: u16, pin: [u8; 32]) -> LinkHttp {
    LinkHttp::new(
        "127.0.0.1",
        port,
        pin,
        Some(DeviceCreds {
            device_id: "dev-1".into(),
            secret: "fake-secret".into(),
        }),
    )
    .unwrap()
}

fn download_count(s: &MockSrv) -> usize {
    s.log
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.path.starts_with(PATH_UPDATE_DOWNLOAD))
        .count()
}

fn serving(status: u16, body: Vec<u8>) -> Handler {
    Arc::new(move |r| {
        if r.path.starts_with(PATH_UPDATE_DOWNLOAD) {
            bytes_response(status, "application/octet-stream", body.clone())
        } else {
            json(404, "{}")
        }
    })
}

fn dir_names(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn fixtures_dir_exists() {
    assert!(Path::new(FIX).join("pub-a.txt").exists());
}

#[tokio::test]
async fn a_check_update_none_some_and_device_headers() {
    let id = ident("srv.example.local");
    let t = target(SIG2);
    let body = serde_json::to_string(&t).unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    let h: Handler = Arc::new(move |r| {
        if r.path == PATH_UPDATE_CHECK {
            if c.fetch_add(1, Ordering::SeqCst) == 0 {
                bytes_response(204, "application/json", Vec::new())
            } else {
                json(200, &body)
            }
        } else {
            json(404, "{}")
        }
    });
    let s = spawn(&id, h).await;
    let c = http(s.port, pin_of(&id));
    assert!(c.check_update("0.0.1").await.unwrap().is_none());
    let got = c.check_update("0.0.1").await.unwrap().unwrap();
    assert_eq!(got.version, "0.0.2");
    let req = s.last(PATH_UPDATE_CHECK).unwrap();
    assert!(req.head.contains("x-link-device"));
    assert!(req.head.contains("x-link-secret"));
    assert!(req.body.contains("0.0.1"));
}

#[tokio::test]
async fn b_download_success_leaves_only_final_file() {
    let id = ident("srv.example.local");
    let s = spawn(&id, serving(200, EXE2.to_vec())).await;
    let tmp = tempfile::tempdir().unwrap();
    let t = target(SIG2);
    let p = download_installer(&http(s.port, pin_of(&id)), &t, tmp.path(), &[PUB_A])
        .await
        .unwrap();
    assert_eq!(
        p.file_name().unwrap().to_string_lossy(),
        format!("{}.exe", t.sha256)
    );
    assert_eq!(std::fs::read(&p).unwrap(), EXE2);
    assert_eq!(dir_names(tmp.path()).len(), 1);
    let q = s.last(&format!("{PATH_UPDATE_DOWNLOAD}?sha256={}", t.sha256));
    assert!(q.is_some());
}

#[tokio::test]
async fn c_wrong_pin_is_pin_mismatch_and_no_file() {
    let served = ident("srv.example.local");
    let other = ident("impostor.example.local");
    let s = spawn(&served, serving(200, EXE2.to_vec())).await;
    let tmp = tempfile::tempdir().unwrap();
    let r = download_installer(
        &http(s.port, pin_of(&other)),
        &target(SIG2),
        tmp.path(),
        &[PUB_A],
    )
    .await;
    assert!(matches!(
        r,
        Err(UpdateError::Http(HttpError::PinMismatch { .. }))
    ));
    assert!(dir_names(tmp.path()).iter().all(|n| !n.ends_with(".exe")));
}

#[tokio::test]
async fn d_foreign_signature_rejected_before_network() {
    let id = ident("srv.example.local");
    let s = spawn(&id, serving(200, EXE2.to_vec())).await;
    let tmp = tempfile::tempdir().unwrap();
    let r = download_installer(
        &http(s.port, pin_of(&id)),
        &target(SIG2_FOREIGN),
        tmp.path(),
        &[PUB_A],
    )
    .await;
    assert!(matches!(
        r,
        Err(UpdateError::Verify(VerifyError::BadSignature))
    ));
    assert_eq!(download_count(&s), 0);
}

#[tokio::test]
async fn e_body_with_wrong_hash_is_rejected_and_removed() {
    let id = ident("srv.example.local");
    // v0.0.1.exe того же размера, но другое содержимое.
    assert_eq!(EXE1.len(), EXE2.len());
    let s = spawn(&id, serving(200, EXE1.to_vec())).await;
    let tmp = tempfile::tempdir().unwrap();
    let r = download_installer(
        &http(s.port, pin_of(&id)),
        &target(SIG2),
        tmp.path(),
        &[PUB_A],
    )
    .await;
    assert_eq!(r, Err(UpdateError::HashMismatch));
    assert!(dir_names(tmp.path()).is_empty());
}

#[tokio::test]
async fn f_oversize_body_aborts_and_removes_part() {
    let id = ident("srv.example.local");
    let s = spawn(&id, serving(200, vec![7u8; 4096])).await;
    let tmp = tempfile::tempdir().unwrap();
    let r = download_installer(
        &http(s.port, pin_of(&id)),
        &target(SIG2),
        tmp.path(),
        &[PUB_A],
    )
    .await;
    assert_eq!(r, Err(UpdateError::SizeExceeded));
    assert!(dir_names(tmp.path()).is_empty());
}

#[tokio::test]
async fn g_404_is_api_and_503_is_server() {
    let id = ident("srv.example.local");
    let tmp = tempfile::tempdir().unwrap();
    for (status, expect) in [
        (
            404u16,
            HttpError::Api {
                status: 404,
                code: None,
                message: None,
            },
        ),
        (503, HttpError::Server(503)),
    ] {
        let s = spawn(&id, serving(status, b"{}".to_vec())).await;
        let r = download_installer(
            &http(s.port, pin_of(&id)),
            &target(SIG2),
            tmp.path(),
            &[PUB_A],
        )
        .await;
        assert_eq!(r, Err(UpdateError::Http(expect)));
        assert!(dir_names(tmp.path()).is_empty());
    }
}

#[tokio::test]
async fn h_already_downloaded_valid_file_skips_network() {
    let id = ident("srv.example.local");
    let s = spawn(&id, serving(200, EXE2.to_vec())).await;
    let tmp = tempfile::tempdir().unwrap();
    let c = http(s.port, pin_of(&id));
    let t = target(SIG2);
    let first = download_installer(&c, &t, tmp.path(), &[PUB_A])
        .await
        .unwrap();
    assert_eq!(download_count(&s), 1);
    let second = download_installer(&c, &t, tmp.path(), &[PUB_A])
        .await
        .unwrap();
    assert_eq!(first, second);
    assert_eq!(download_count(&s), 1);
}

struct FakeProbe {
    hidden: bool,
    action: bool,
}

impl IdleProbe for FakeProbe {
    fn window_hidden(&self) -> bool {
        self.hidden
    }
    fn blocks_install(&self) -> bool {
        self.action
    }
}

#[test]
fn i_is_idle_truth_table_and_token_drop() {
    let busy = BusyGuard::new();
    for hidden in [false, true] {
        for action in [false, true] {
            let p = FakeProbe { hidden, action };
            assert_eq!(is_idle(&p, &busy), hidden && !action, "{hidden}/{action}");
        }
    }
    let p = FakeProbe {
        hidden: true,
        action: false,
    };
    assert!(is_idle(&p, &busy));
    let tok = busy.acquire();
    assert_eq!(busy.count(), 1);
    assert!(!is_idle(&p, &busy));
    drop(tok);
    assert_eq!(busy.count(), 0);
    assert!(is_idle(&p, &busy));
}

struct FakeInstaller(bool);

impl Installer for FakeInstaller {
    fn launch(&self, _: &Path) -> Result<(), UpdateError> {
        if self.0 {
            Ok(())
        } else {
            Err(UpdateError::Unsupported)
        }
    }
}

#[derive(Default)]
struct FakeControl(std::sync::Mutex<Vec<i32>>);

impl AppControl for FakeControl {
    fn exit(&self, code: i32) {
        self.0.lock().unwrap().push(code);
    }
}

#[tokio::test]
async fn k_install_exits_once_on_success_and_never_on_error() {
    let ctl = FakeControl::default();
    install_when_ready(&FakeInstaller(true), Path::new("x.exe"), &ctl)
        .await
        .unwrap();
    assert_eq!(*ctl.0.lock().unwrap(), vec![0]);

    let ctl = FakeControl::default();
    let r = install_when_ready(&FakeInstaller(false), Path::new("x.exe"), &ctl).await;
    assert_eq!(r, Err(UpdateError::Unsupported));
    assert!(ctl.0.lock().unwrap().is_empty());
}

#[cfg(not(windows))]
#[test]
fn k_non_windows_installer_is_unsupported() {
    use link_app::update::install::UnsupportedInstaller;
    assert_eq!(
        UnsupportedInstaller.launch(Path::new("x.exe")),
        Err(UpdateError::Unsupported)
    );
}

/// WR-03: смена цели A->B не удаляет файл A, пока B не скачана; после успеха остаётся только B.
#[tokio::test]
async fn l_old_installer_survives_until_new_one_is_downloaded() {
    let id = ident("srv.example.local");
    let tmp = tempfile::tempdir().unwrap();
    let old = tmp.path().join(format!("{}.exe", "a".repeat(64)));
    std::fs::write(&old, b"old").unwrap();

    // Загрузка B падает (404): файл A на месте.
    let s = spawn(&id, serving(404, Vec::new())).await;
    let t = target(SIG2);
    let r = download_installer(&http(s.port, pin_of(&id)), &t, tmp.path(), &[PUB_A]).await;
    assert!(r.is_err());
    assert!(old.exists(), "файл A не удаляется до успешной загрузки B");

    // Загрузка B проходит: остаётся только B.
    let s = spawn(&id, serving(200, EXE2.to_vec())).await;
    let p = download_installer(&http(s.port, pin_of(&id)), &t, tmp.path(), &[PUB_A])
        .await
        .unwrap();
    assert!(!old.exists());
    assert_eq!(dir_names(tmp.path()).len(), 1);
    assert!(p.exists());
}

/// IN-05: очистка каталога при старте убирает установщик и недокачанное, чужое не трогает.
#[test]
fn m_clean_updates_dir_removes_installers_and_parts_only() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("aa.exe"), b"x").unwrap();
    std::fs::write(tmp.path().join("bb.part"), b"x").unwrap();
    std::fs::write(tmp.path().join("keep.txt"), b"x").unwrap();
    clean_updates_dir(tmp.path());
    assert_eq!(dir_names(tmp.path()), vec!["keep.txt".to_string()]);
    clean_updates_dir(&tmp.path().join("missing")); // нет каталога: не падает
}
