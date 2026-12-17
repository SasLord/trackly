//! Изоляция каналов обновления Link через HTTP (Phase 45-09, UPD-05/06, D-12/D-14).
//! Имена вымышленные; подписи — одноразовые фикстуры `link-proto`.

mod im_support;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, HeaderMap, Request, StatusCode};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use im_support::{build_ctx, seed_user};
use tower::ServiceExt;
use trackly_app::context::AppCtx;
use trackly_app::dto::auth::UserNew;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::link_build_service::{Channel, LinkBuildService, SubjectKind};
use trackly_app::services::link_service::DeviceMeta;
use trackly_core::auth::Identity;

const PUB_A: &str = include_str!("../../link-proto/tests/fixtures/update/pub-a.txt");
const PUB_C: &str = include_str!("../../link-proto/tests/fixtures/update/pub-c.txt");
/// Пересборка 0.0.2 под тем же номером: другое содержимое, подпись ключом C.
const D2R: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.2.rebuild.json");
const SIG2R: &str = include_str!("../../link-proto/tests/fixtures/update/v0.0.2.rebuild.json.sig");
const EXE2R: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.2.rebuild.exe");
const D1: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.1.json");
const D2: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.2.json");
const SIG1: &str = include_str!("../../link-proto/tests/fixtures/update/v0.0.1.json.sig");
const SIG2: &str = include_str!("../../link-proto/tests/fixtures/update/v0.0.2.json.sig");
const EXE1: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.1.exe");
const EXE2: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.2.exe");

const PASSWORD: &str = "Пароль-Тест-123";
const DEV_TEST: &str = "dddddddd-dddd-4ddd-8ddd-ddddddddddd1";
const DEV_STABLE: &str = "dddddddd-dddd-4ddd-8ddd-ddddddddddd2";
const DEV_BANNED: &str = "dddddddd-dddd-4ddd-8ddd-ddddddddddd3";

struct Fx {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    app: axum::Router,
    secret_test: String,
    secret_stable: String,
    secret_banned: String,
    b1: i64,
    b2: i64,
    sha1: String,
    sha2: String,
    admin: i64,
}

async fn enroll(ctx: &AppCtx, admin: i64, dev: &str, host: &str) -> String {
    let issued = ctx
        .link
        .create_invite("trackly.example.test", 8443, [7u8; 32], 3600, admin)
        .await
        .unwrap();
    let decoded = link_proto::InviteCode::decode(&issued.code).unwrap();
    ctx.link
        .enroll(
            &URL_SAFE_NO_PAD.encode(decoded.secret),
            DeviceMeta {
                device_id: dev.into(),
                hostname: host.into(),
                os: "windows".into(),
                arch: "x86_64".into(),
                client_version: "0.0.0".into(),
                ip: None,
            },
        )
        .await
        .unwrap()
}

async fn upload(svc: &LinkBuildService, desc: &[u8], sig: &str, exe: &[u8]) -> (i64, String) {
    use std::io::Write;
    let d = link_proto::update::parse_descriptor(desc).unwrap();
    let mut tmp = svc.begin_staging().unwrap();
    tmp.write_all(exe).unwrap();
    let out = svc
        .add_build(
            tmp,
            d.size,
            d.sha256.clone(),
            desc.to_vec(),
            sig.to_string(),
            "x.exe".into(),
            None,
        )
        .await
        .unwrap();
    (out.build.id, d.sha256)
}

async fn fx() -> Fx {
    let (mut ctx, dir) = build_ctx().await;
    let admin = seed_user(&ctx, "rd_adm", "Смирнов С.С.", "admin").await;
    ctx.auth
        .create_user(
            UserNew {
                login: "ivanov".into(),
                full_name: "Иванов И.И.".into(),
                password: PASSWORD.into(),
                role: "employee".into(),
                email: None,
            },
            &Identity::trusted_admin(),
        )
        .await
        .unwrap();
    // Подменяем сервис сборок: с ключом фикстуры вместо боевого (пустого) списка.
    let svc = LinkBuildService::for_dir(
        ctx.writer.clone(),
        ctx.readers.clone(),
        ctx.clock.clone(),
        dir.path().join("lb-iso"),
    )
    .with_keys(vec![PUB_A.trim().to_string(), PUB_C.trim().to_string()]);
    let (b1, sha1) = upload(&svc, D1, SIG1, EXE1).await;
    let (b2, sha2) = upload(&svc, D2, SIG2, EXE2).await;
    ctx.link_builds = Arc::new(svc);
    let secret_test = enroll(&ctx, admin, DEV_TEST, "PC-EXAMPLE-01").await;
    let secret_stable = enroll(&ctx, admin, DEV_STABLE, "PC-EXAMPLE-02").await;
    let secret_banned = enroll(&ctx, admin, DEV_BANNED, "PC-EXAMPLE-03").await;
    ctx.link_builds
        .assign_channel(Channel::Stable, Some(b1), None)
        .await
        .unwrap();
    ctx.link_builds
        .assign_channel(Channel::Test, Some(b2), None)
        .await
        .unwrap();
    ctx.link_builds
        .member_add(SubjectKind::Device, DEV_TEST, None)
        .await
        .unwrap();
    let app = build_router(
        &ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    );
    Fx {
        ctx,
        _dir: dir,
        app,
        secret_test,
        secret_stable,
        secret_banned,
        b1,
        b2,
        sha1,
        sha2,
        admin,
    }
}

async fn raw(
    app: &axum::Router,
    method: &str,
    uri: &str,
    dev: &str,
    secret: &str,
    body: Option<serde_json::Value>,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut b = Request::builder()
        .method(method)
        .uri(uri)
        .header("x-link-device", dev)
        .header("x-link-secret", secret);
    if body.is_some() {
        b = b.header(header::CONTENT_TYPE, "application/json");
    }
    let mut req = b
        .body(Body::from(body.map(|v| v.to_string()).unwrap_or_default()))
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo::<std::net::SocketAddr>(
            "192.0.2.77:4000".parse().unwrap(),
        ));
    let res = app.clone().oneshot(req).await.unwrap();
    let (st, headers) = (res.status(), res.headers().clone());
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 22)
        .await
        .unwrap()
        .to_vec();
    (st, headers, bytes)
}

async fn check(f: &Fx, dev: &str, secret: &str, cur: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
    raw(
        &f.app,
        "POST",
        "/api/v1/link_update_check",
        dev,
        secret,
        Some(serde_json::json!({ "currentVersion": cur })),
    )
    .await
}

fn version_of(body: &[u8]) -> String {
    let v: serde_json::Value = serde_json::from_slice(body).unwrap();
    v["version"].as_str().unwrap().to_string()
}

fn download_uri(sha: &str) -> String {
    format!("/api/v1/link_update_download?sha256={sha}")
}

#[tokio::test]
async fn check_returns_different_builds_per_channel() {
    let f = fx().await;
    let (st, _, body) = check(&f, DEV_STABLE, &f.secret_stable, "0.0.0").await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(version_of(&body), "0.0.1");
    let (st, _, body) = check(&f, DEV_TEST, &f.secret_test, "0.0.0").await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(version_of(&body), "0.0.2");
}

#[tokio::test]
async fn stable_response_never_mentions_channel_or_other_build() {
    let f = fx().await;
    let (st, headers, body) = check(&f, DEV_STABLE, &f.secret_stable, "0.0.0").await;
    assert_eq!(st, StatusCode::OK);
    let mut hay = String::from_utf8(body).unwrap().to_lowercase();
    for (k, v) in &headers {
        hay.push_str(&k.as_str().to_lowercase());
        hay.push_str(&String::from_utf8_lossy(v.as_bytes()).to_lowercase());
    }
    for bad in ["channel", "канал", "test", "0.0.2", &f.sha2.to_lowercase()] {
        assert!(!hay.contains(bad), "утечка подстроки {bad:?}: {hay}");
    }
}

#[tokio::test]
async fn download_only_own_build() {
    let f = fx().await;
    let s = &f.secret_stable;
    let (st, _, _) = raw(&f.app, "GET", &download_uri(&f.sha2), DEV_STABLE, s, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "чужая (тестовая) сборка");
    let (st, headers, bytes) =
        raw(&f.app, "GET", &download_uri(&f.sha1), DEV_STABLE, s, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bytes, EXE1);
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert!(!headers[header::CONTENT_DISPOSITION]
        .to_str()
        .unwrap()
        .contains("0.0"));
    let (st, _, _) = raw(
        &f.app,
        "GET",
        "/api/v1/link_update_download",
        DEV_STABLE,
        s,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "без параметра");
    let (st, _, _) = raw(
        &f.app,
        "GET",
        &download_uri("zz-мусор"),
        DEV_STABLE,
        s,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "мусор");
    // Тестовое устройство, напротив, получает свою (0.0.2) и не получает стабильную.
    let t = &f.secret_test;
    let (st, _, bytes) = raw(&f.app, "GET", &download_uri(&f.sha2), DEV_TEST, t, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bytes, EXE2);
    let (st, _, _) = raw(&f.app, "GET", &download_uri(&f.sha1), DEV_TEST, t, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn equal_version_and_no_assignment_give_no_content() {
    let f = fx().await;
    let (st, _, body) = check(&f, DEV_STABLE, &f.secret_stable, "0.0.1").await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    assert!(body.is_empty());
    f.ctx
        .link_builds
        .assign_channel(Channel::Stable, None, None)
        .await
        .unwrap();
    let (st, _, _) = check(&f, DEV_STABLE, &f.secret_stable, "0.0.0").await;
    assert_eq!(st, StatusCode::NO_CONTENT, "stable не назначен");
}

#[tokio::test]
async fn rollback_returns_older_build() {
    let f = fx().await;
    f.ctx
        .link_builds
        .assign_channel(Channel::Stable, Some(f.b2), None)
        .await
        .unwrap();
    let (_, _, body) = check(&f, DEV_STABLE, &f.secret_stable, "0.0.1").await;
    assert_eq!(version_of(&body), "0.0.2");
    f.ctx
        .link_builds
        .assign_channel(Channel::Stable, Some(f.b1), None)
        .await
        .unwrap();
    let (st, _, body) = check(&f, DEV_STABLE, &f.secret_stable, "0.0.2").await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        version_of(&body),
        "0.0.1",
        "D-12: откат отдаёт более старую"
    );
}

#[tokio::test]
async fn banned_unknown_and_version_recorded() {
    let f = fx().await;
    // Запрет настоящим отзывом входа (как в link_device_status).
    let (st, _, _) = raw(
        &f.app,
        "POST",
        "/api/v1/link_auth_login",
        DEV_BANNED,
        &f.secret_banned,
        Some(serde_json::json!({ "login": "ivanov", "password": PASSWORD })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let id = f.ctx.link.list_active_logins().await.unwrap()[0].login_id;
    f.ctx.link.revoke_login(id, f.admin).await.unwrap();

    let (st, _, body) = check(&f, DEV_BANNED, &f.secret_banned, "0.0.0").await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert!(String::from_utf8_lossy(&body).contains(link_proto::LINK_DEVICE_BANNED));
    let (st, _, _) = raw(
        &f.app,
        "GET",
        &download_uri(&f.sha1),
        DEV_BANNED,
        &f.secret_banned,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _, _) = check(&f, DEV_STABLE, "неверный-секрет", "0.0.0").await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _, _) = check(&f, "неизвестное", "x", "0.0.0").await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let (st, _, _) = check(&f, DEV_STABLE, &f.secret_stable, "0.0.1").await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let v: Option<String> = f
        .ctx
        .writer
        .execute(|conn| {
            conn.query_row(
                "SELECT client_version FROM link_devices WHERE device_id = ?1",
                [DEV_STABLE],
                |r| r.get(0),
            )
            .map_err(trackly_infra::error_conversions::map_rusqlite)
        })
        .await
        .unwrap();
    assert_eq!(v.as_deref(), Some("0.0.1"));
}

async fn download_response(f: &Fx) -> axum::response::Response {
    let mut req = Request::builder()
        .method("GET")
        .uri(download_uri(&f.sha1))
        .header("x-link-device", DEV_STABLE)
        .header("x-link-secret", &f.secret_stable)
        .body(Body::empty())
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo::<std::net::SocketAddr>(
            "192.0.2.77:4000".parse().unwrap(),
        ));
    f.app.clone().oneshot(req).await.unwrap()
}

/// WR-01: разрешение семафора держится, пока жив поток тела ответа, а не только
/// до построения заголовков. Через настоящий роутер.
#[tokio::test]
async fn download_permit_lives_until_body_is_released() {
    let f = fx().await;
    // 8 = лимит одновременных скачиваний; тела НЕ читаем и не дропаем.
    let mut held = Vec::new();
    for _ in 0..8 {
        let res = download_response(&f).await;
        assert_eq!(res.status(), StatusCode::OK);
        held.push(res);
    }
    let res = download_response(&f).await;
    assert_eq!(
        res.status(),
        StatusCode::SERVICE_UNAVAILABLE,
        "9-й при 8 незавершённых"
    );
    assert_eq!(res.headers()[header::RETRY_AFTER], "30");
    // Дочитали одно тело до конца и отбросили — освободилось одно разрешение.
    let first = held.pop().unwrap();
    let bytes = axum::body::to_bytes(first.into_body(), 1 << 22)
        .await
        .unwrap();
    assert_eq!(bytes.as_ref(), EXE1);
    let res = download_response(&f).await;
    assert_eq!(
        res.status(),
        StatusCode::OK,
        "после дочитывания разрешение свободно"
    );
    // Дроп недочитанных тел тоже освобождает разрешения.
    held.push(res);
    drop(held);
    let res = download_response(&f).await;
    assert_eq!(
        res.status(),
        StatusCode::OK,
        "после дропа тел разрешения свободны"
    );
}

/// WR-05 через роутер: пропавший блоб даёт 404 на скачивании, повторная загрузка
/// той же сборки возвращает 200.
#[tokio::test]
async fn reupload_restores_download_after_blob_loss() {
    let f = fx().await;
    let s = &f.secret_stable;
    let blob = f
        ._dir
        .path()
        .join("lb-iso")
        .join(&f.sha1[..2])
        .join(&f.sha1);
    std::fs::remove_file(&blob).unwrap();
    let (st, _, _) = raw(&f.app, "GET", &download_uri(&f.sha1), DEV_STABLE, s, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "блоб потерян");
    let svc = f.ctx.link_builds.clone();
    let (b, sha) = upload(&svc, D1, SIG1, EXE1).await;
    assert_eq!((b, sha.as_str()), (f.b1, f.sha1.as_str()));
    let (st, _, bytes) = raw(&f.app, "GET", &download_uri(&f.sha1), DEV_STABLE, s, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bytes, EXE1);
}

/// Пересборка 0.0.2 под тем же номером: клиент на прежней версии получает новый
/// sha256, прежний установщик больше не скачивается. Клиент, уже стоящий на 0.0.2,
/// по протоколу (сравнение только версии, D-12) получает 204 — его переустанавливают
/// вручную.
#[tokio::test]
async fn replaced_build_is_offered_with_new_sha_and_old_blob_is_gone() {
    let f = fx().await;
    let t = &f.secret_test;
    let new_sha = link_proto::update::parse_descriptor(D2R).unwrap().sha256;
    let (st, _, body) = check(&f, DEV_TEST, t, "0.0.1").await;
    assert_eq!(st, StatusCode::OK);
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["sha256"], f.sha2.as_str());

    let svc = f.ctx.link_builds.clone();
    let (b, sha) = upload(&svc, D2R, SIG2R, EXE2R).await;
    assert_eq!((b, sha.as_str()), (f.b2, new_sha.as_str()));

    let (st, _, body) = check(&f, DEV_TEST, t, "0.0.1").await;
    assert_eq!(st, StatusCode::OK);
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["version"], "0.0.2");
    assert_eq!(v["sha256"], new_sha.as_str());
    assert_eq!(v["descriptor"].as_str().unwrap().as_bytes(), D2R);
    assert_eq!(v["signature"], SIG2R.trim());
    // ответ проходит клиентскую проверку подписи и согласованности
    let target: link_proto::UpdateTarget = serde_json::from_slice(&body).unwrap();
    let keys = [PUB_A.trim(), PUB_C.trim()];
    link_proto::update::verify_descriptor(&keys, target.descriptor.as_bytes(), &target.signature)
        .unwrap();

    let (st, _, _) = raw(&f.app, "GET", &download_uri(&f.sha2), DEV_TEST, t, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "прежний установщик не отдаётся");
    let (st, _, bytes) = raw(&f.app, "GET", &download_uri(&new_sha), DEV_TEST, t, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bytes, EXE2R);

    let (st, _, _) = check(&f, DEV_TEST, t, "0.0.2").await;
    assert_eq!(
        st,
        StatusCode::NO_CONTENT,
        "равная версия: сравнение только по версии"
    );
}
