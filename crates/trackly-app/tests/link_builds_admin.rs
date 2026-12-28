//! Админ-API сборок Link (Phase 45-12, UPD-03/04/06, ADM-01, DST-02): 401/403,
//! загрузка кадром, подпись, откат, состав тестового канала, адресные сигналы,
//! скачивание установщика, закрепление компьютера (D-24).
//! Имена вымышленные; подписи — одноразовые фикстуры `link-proto`.
//! spa_fallback отдаёт index.html с 200 на любой отсутствующий /api/-маршрут,
//! поэтому тесты проверяют Content-Type и тело, а не только статус.

mod im_support;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, HeaderMap, Request, StatusCode};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use im_support::{build_ctx, cookie, seed_user};
use serde_json::{json, Value};
use tower::ServiceExt;
use trackly_app::context::AppCtx;
use trackly_app::http::build_router;
use trackly_app::server::link_hub::LinkSignal;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::link_build_service::{AssignSource, Channel, LinkBuildService};
use trackly_app::services::link_service::DeviceMeta;
use trackly_core::auth::Role;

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
const SIG2_FOREIGN: &str =
    include_str!("../../link-proto/tests/fixtures/update/v0.0.2.foreign.json.sig");
const EXE1: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.1.exe");
const EXE2: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.2.exe");

const DEV1: &str = "dddddddd-dddd-4ddd-8ddd-eeeeeeeeeee1";
const DEV2: &str = "dddddddd-dddd-4ddd-8ddd-eeeeeeeeeee2";

struct Fx {
    ctx: AppCtx,
    dir: tempfile::TempDir,
    app: axum::Router,
    admin_cookie: String,
    manager_cookie: String,
    employee_cookie: String,
    ivanov: i64,
}

async fn fx() -> Fx {
    let (mut ctx, dir) = build_ctx().await;
    let admin = seed_user(&ctx, "lba_adm", "Смирнов С.С.", "admin").await;
    let mgr = seed_user(&ctx, "lba_mgr", "Кузнецов К.К.", "manager").await;
    let emp = seed_user(&ctx, "lba_emp", "Орлов О.О.", "employee").await;
    let ivanov = seed_user(&ctx, "lba_ivanov", "Иванов И.И.", "employee").await;
    let admin_cookie = cookie(&ctx, admin, Role::Admin).await;
    let manager_cookie = cookie(&ctx, mgr, Role::Manager).await;
    let employee_cookie = cookie(&ctx, emp, Role::Employee).await;
    let svc = LinkBuildService::for_dir(
        ctx.writer.clone(),
        ctx.readers.clone(),
        ctx.clock.clone(),
        dir.path().join("lb-adm"),
    )
    .with_keys(vec![PUB_A.trim().to_string(), PUB_C.trim().to_string()]);
    ctx.link_builds = Arc::new(svc);
    for (dev, host) in [(DEV1, "PC-EXAMPLE-01"), (DEV2, "PC-EXAMPLE-02")] {
        enroll(&ctx, admin, dev, host).await;
    }
    let app = build_router(
        &ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    );
    Fx {
        ctx,
        dir,
        app,
        admin_cookie,
        manager_cookie,
        employee_cookie,
        ivanov,
    }
}

async fn enroll(ctx: &AppCtx, admin: i64, dev: &str, host: &str) {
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
        .unwrap();
}

fn frame(desc: &[u8], sig: &str, exe: &[u8]) -> Vec<u8> {
    let mut b = (desc.len() as u32).to_be_bytes().to_vec();
    b.extend_from_slice(desc);
    b.extend_from_slice(&(sig.trim().len() as u32).to_be_bytes());
    b.extend_from_slice(sig.trim().as_bytes());
    b.extend_from_slice(exe);
    b
}

struct Resp {
    status: StatusCode,
    headers: HeaderMap,
    bytes: Vec<u8>,
}

impl Resp {
    fn json(&self) -> Value {
        let ct = self.headers[header::CONTENT_TYPE].to_str().unwrap();
        assert!(ct.starts_with("application/json"), "не JSON: {ct}");
        serde_json::from_slice(&self.bytes).unwrap()
    }
}

async fn send(
    app: &axum::Router,
    uri: &str,
    cookie: Option<&str>,
    content_type: &str,
    body: Vec<u8>,
) -> Resp {
    let mut b = Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, content_type);
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    let mut req = b.body(Body::from(body)).unwrap();
    req.extensions_mut().insert(ConnectInfo::<SocketAddr>(
        "192.0.2.55:4000".parse().unwrap(),
    ));
    let res = app.clone().oneshot(req).await.unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 22)
        .await
        .unwrap()
        .to_vec();
    Resp {
        status,
        headers,
        bytes,
    }
}

async fn call(f: &Fx, name: &str, body: Value) -> Resp {
    send(
        &f.app,
        &format!("/api/v1/{name}"),
        Some(&f.admin_cookie),
        "application/json",
        body.to_string().into_bytes(),
    )
    .await
}

async fn upload(f: &Fx, body: Vec<u8>) -> Resp {
    send(
        &f.app,
        "/api/v1/link_builds_upload",
        Some(&f.admin_cookie),
        "application/octet-stream",
        body,
    )
    .await
}

async fn upload_ok(f: &Fx, d: &[u8], s: &str, e: &[u8]) -> i64 {
    let r = upload(f, frame(d, s, e)).await;
    assert_eq!(r.status, StatusCode::OK);
    r.json()["build"]["id"].as_i64().unwrap()
}

fn file_count(dir: &std::path::Path) -> usize {
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            n += if p.is_dir() { file_count(&p) } else { 1 };
        }
    }
    n
}

// ---------------------------------------------------------------------------

#[tokio::test]
async fn every_route_requires_session_and_admin_role() {
    let f = fx().await;
    let json_routes: [(&str, Value); 7] = [
        ("link_builds_list", json!({})),
        (
            "link_builds_assign",
            json!({"channel": "stable", "buildId": null}),
        ),
        ("link_builds_delete", json!({"buildId": 1})),
        ("link_builds_test_members", json!({})),
        (
            "link_builds_member_add",
            json!({"kind": "device", "subjectId": DEV1}),
        ),
        (
            "link_builds_member_remove",
            json!({"kind": "device", "subjectId": DEV1}),
        ),
        (
            "link_builds_device_pin",
            json!({"deviceId": DEV1, "pinned": true}),
        ),
    ];
    let mut all: Vec<(&str, String, Vec<u8>)> = json_routes
        .iter()
        .map(|(n, b)| {
            (
                *n,
                "application/json".to_string(),
                b.to_string().into_bytes(),
            )
        })
        .collect();
    all.push((
        "link_builds_upload",
        "application/octet-stream".into(),
        frame(D1, SIG1, EXE1),
    ));
    all.push((
        "link_builds_download",
        "application/json".into(),
        b"{}".to_vec(),
    ));
    assert_eq!(all.len(), 9);
    for (name, ct, body) in &all {
        let uri = format!("/api/v1/{name}");
        let r = send(&f.app, &uri, None, ct, body.clone()).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{name} без сессии");
        for c in [&f.manager_cookie, &f.employee_cookie] {
            let r = send(&f.app, &uri, Some(c), ct, body.clone()).await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{name} не-admin");
        }
    }
    // Ничего не создано отказами.
    assert!(f.ctx.link_builds.list_builds().await.unwrap().is_empty());
}

#[tokio::test]
async fn valid_upload_is_created_once_and_listed() {
    let f = fx().await;
    let r = upload(&f, frame(D2, SIG2, EXE2)).await;
    assert_eq!(r.status, StatusCode::OK);
    let j = r.json();
    assert_eq!(j["build"]["version"], "0.0.2");
    assert_eq!(j["created"], true);
    let r = upload(&f, frame(D2, SIG2, EXE2)).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["created"], false, "повтор идемпотентен");
    let list = call(&f, "link_builds_list", json!({})).await;
    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.json().as_array().unwrap().len(), 1);
}

/// Пересборка той же версии через HTTP: `replaced`, id прежний, назначение
/// канала живо, файл заменён, устройствам с этой сборкой уходит update_hint.
#[tokio::test]
async fn reupload_of_same_version_replaces_installer() {
    let f = fx().await;
    let b2 = upload_ok(&f, D2, SIG2, EXE2).await;
    call(
        &f,
        "link_builds_assign",
        json!({"channel":"stable","buildId":b2}),
    )
    .await;
    let mut r1 = f.ctx.link_hub.register(DEV1, 1);
    let mut r2 = f.ctx.link_hub.register(DEV2, 2);
    let root = f.dir.path().join("lb-adm");
    assert_eq!(file_count(&root), 1);

    let r = upload(&f, frame(D2R, SIG2R, EXE2R)).await;
    assert_eq!(r.status, StatusCode::OK);
    let j = r.json();
    assert_eq!(j["created"], false);
    assert_eq!(j["replaced"], true);
    assert_eq!(j["build"]["id"].as_i64().unwrap(), b2);
    assert_eq!(j["build"]["isStable"], true, "назначение канала сохранено");
    let new_sha = link_proto::update::parse_descriptor(D2R).unwrap().sha256;
    assert_eq!(j["build"]["sha256"], new_sha.as_str());
    assert_eq!(r1.signals.try_recv(), Ok(LinkSignal::UpdateHint));
    assert_eq!(r2.signals.try_recv(), Ok(LinkSignal::UpdateHint));
    assert_eq!(file_count(&root), 1, "прежний установщик удалён");

    // скачивание администратором отдаёт новый файл
    let r = call(&f, "link_builds_download", json!({})).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.bytes, EXE2R);

    // список: одна сборка 0.0.2
    let r = call(&f, "link_builds_list", json!({})).await;
    let list = r.json();
    assert_eq!(list.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn foreign_signature_is_rejected_with_exact_text_and_nothing_stored() {
    let f = fx().await;
    let r = upload(&f, frame(D2, SIG2_FOREIGN, EXE2)).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let j = r.json();
    assert!(
        j.to_string().contains("Подпись сборки недействительна"),
        "{j}"
    );
    assert!(f.ctx.link_builds.list_builds().await.unwrap().is_empty());
    assert_eq!(
        file_count(&f.dir.path().join("lb-adm")),
        0,
        "блоб не создан"
    );
}

#[tokio::test]
async fn installer_of_other_version_is_rejected() {
    let f = fx().await;
    let r = upload(&f, frame(D2, SIG2, EXE1)).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(
        r.json().to_string().contains("не соответствует описанию"),
        "{}",
        r.json()
    );
    assert!(f.ctx.link_builds.list_builds().await.unwrap().is_empty());
}

#[tokio::test]
async fn broken_frames_are_rejected_without_panic() {
    let f = fx().await;
    // длина дескриптора больше лимита
    let mut huge = (64u32 * 1024).to_be_bytes().to_vec();
    huge.extend_from_slice(b"xx");
    assert_eq!(upload(&f, huge).await.status, StatusCode::BAD_REQUEST);
    // обрезанный кадр
    let full = frame(D1, SIG1, EXE1);
    let r = upload(&f, full[..D1.len() / 2].to_vec()).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(r.json().get("message").is_some());
    // пустое тело
    assert_eq!(upload(&f, vec![]).await.status, StatusCode::BAD_REQUEST);
    // кадр без установщика
    let r = upload(&f, frame(D1, SIG1, b"")).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(f.ctx.link_builds.list_builds().await.unwrap().is_empty());
}

#[tokio::test]
async fn assign_rollback_and_test_members() {
    let f = fx().await;
    let b1 = upload_ok(&f, D1, SIG1, EXE1).await;
    let b2 = upload_ok(&f, D2, SIG2, EXE2).await;
    let r = call(
        &f,
        "link_builds_assign",
        json!({"channel":"stable","buildId":b2}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    // откат на более старую (D-12)
    let r = call(
        &f,
        "link_builds_assign",
        json!({"channel":"stable","buildId":b1}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let list = call(&f, "link_builds_list", json!({})).await.json();
    let stable: Vec<&Value> = list
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["isStable"] == true)
        .collect();
    assert_eq!(stable.len(), 1);
    assert_eq!(stable[0]["version"], "0.0.1");
    // неизвестный канал
    let r = call(
        &f,
        "link_builds_assign",
        json!({"channel":"beta","buildId":b1}),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    let add_dev = json!({"kind":"device","subjectId":DEV1});
    let add_user = json!({"kind":"user","subjectId":f.ivanov.to_string()});
    for body in [&add_dev, &add_user, &add_dev] {
        let r = call(&f, "link_builds_member_add", body.clone()).await;
        assert_eq!(r.status, StatusCode::OK);
    }
    let m = call(&f, "link_builds_test_members", json!({})).await.json();
    let names: Vec<String> = m
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["displayName"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(names.len(), 2, "повторное add идемпотентно: {names:?}");
    assert!(names.contains(&"PC-EXAMPLE-01".to_string()));
    assert!(names.contains(&"Иванов И.И.".to_string()));
    let r = call(&f, "link_builds_member_remove", add_user.clone()).await;
    assert_eq!(r.status, StatusCode::OK);
    let m = call(&f, "link_builds_test_members", json!({})).await.json();
    assert_eq!(m.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn assign_and_membership_hint_only_affected_devices() {
    let f = fx().await;
    let b1 = upload_ok(&f, D1, SIG1, EXE1).await;
    let b2 = upload_ok(&f, D2, SIG2, EXE2).await;
    call(
        &f,
        "link_builds_assign",
        json!({"channel":"stable","buildId":b1}),
    )
    .await;
    let mut r1 = f.ctx.link_hub.register(DEV1, 1);
    let mut r2 = f.ctx.link_hub.register(DEV2, 2);

    // тестовый канал без участников: никого не затрагивает
    call(
        &f,
        "link_builds_assign",
        json!({"channel":"test","buildId":b2}),
    )
    .await;
    assert!(r1.signals.try_recv().is_err());
    assert!(r2.signals.try_recv().is_err());

    // включение DEV1 в тест: сигнал только ему
    let r = call(
        &f,
        "link_builds_member_add",
        json!({"kind":"device","subjectId":DEV1}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r1.signals.try_recv(), Ok(LinkSignal::UpdateHint));
    assert!(
        r2.signals.try_recv().is_err(),
        "расходящийся компьютер молчит"
    );

    // смена тестовой сборки: снова только DEV1
    call(
        &f,
        "link_builds_assign",
        json!({"channel":"test","buildId":b1}),
    )
    .await;
    assert_eq!(r1.signals.try_recv(), Ok(LinkSignal::UpdateHint));
    assert!(r2.signals.try_recv().is_err());
    // и обратно, чтобы удаление из состава снова меняло сборку DEV1
    call(
        &f,
        "link_builds_assign",
        json!({"channel":"test","buildId":b2}),
    )
    .await;
    assert_eq!(r1.signals.try_recv(), Ok(LinkSignal::UpdateHint));

    // удаление из состава
    call(
        &f,
        "link_builds_member_remove",
        json!({"kind":"device","subjectId":DEV1}),
    )
    .await;
    assert_eq!(r1.signals.try_recv(), Ok(LinkSignal::UpdateHint));
    assert!(r2.signals.try_recv().is_err());
}

#[tokio::test]
async fn download_serves_stable_or_chosen_build() {
    let f = fx().await;
    // стабильная не назначена -> 404 (не index.html)
    let r = call(&f, "link_builds_download", json!({})).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert!(r.json().get("message").is_some() || r.json().get("code").is_some());

    let b1 = upload_ok(&f, D1, SIG1, EXE1).await;
    let b2 = upload_ok(&f, D2, SIG2, EXE2).await;
    call(
        &f,
        "link_builds_assign",
        json!({"channel":"stable","buildId":b2}),
    )
    .await;
    let r = call(&f, "link_builds_download", json!({})).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        r.headers[header::CONTENT_TYPE].to_str().unwrap(),
        "application/octet-stream"
    );
    assert_eq!(r.bytes, EXE2);
    let cd = r.headers[header::CONTENT_DISPOSITION].to_str().unwrap();
    assert!(cd.starts_with("attachment"), "{cd}");
    assert!(cd.contains(".exe"), "{cd}");
    assert_eq!(r.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(r.headers[header::CACHE_CONTROL], "private, no-store");
    // по id
    let r = call(&f, "link_builds_download", json!({"buildId": b1})).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.bytes, EXE1);
    // несуществующая
    let r = call(&f, "link_builds_download", json!({"buildId": 9999})).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn device_pin_overrides_user_assignment_and_hints_device() {
    let f = fx().await;
    let b1 = upload_ok(&f, D1, SIG1, EXE1).await;
    let b2 = upload_ok(&f, D2, SIG2, EXE2).await;
    call(
        &f,
        "link_builds_assign",
        json!({"channel":"stable","buildId":b1}),
    )
    .await;
    call(
        &f,
        "link_builds_assign",
        json!({"channel":"test","buildId":b2}),
    )
    .await;
    // последний пользователь компьютера — Иванов И.И., он в тестовом составе
    f.ctx
        .writer
        .execute({
            let uid = f.ivanov;
            move |conn| {
                conn.execute(
                    "UPDATE link_devices SET last_user_id = ?1 WHERE device_id = ?2",
                    rusqlite::params![uid, DEV1],
                )
                .map_err(trackly_infra::error_conversions::map_rusqlite)?;
                Ok(())
            }
        })
        .await
        .unwrap();
    call(
        &f,
        "link_builds_member_add",
        json!({"kind":"user","subjectId":f.ivanov.to_string()}),
    )
    .await;
    let t = f
        .ctx
        .link_builds
        .resolve_target(DEV1)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (t.channel, t.channel_source),
        (Channel::Test, Some(AssignSource::User))
    );

    let mut reg1 = f.ctx.link_hub.register(DEV1, 1);
    let mut reg2 = f.ctx.link_hub.register(DEV2, 2);
    let r = call(
        &f,
        "link_builds_device_pin",
        json!({"deviceId": DEV1, "pinned": true}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let t = f
        .ctx
        .link_builds
        .resolve_target(DEV1)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (t.channel, t.channel_source),
        (Channel::Stable, Some(AssignSource::Device))
    );
    assert_eq!(reg1.signals.try_recv(), Ok(LinkSignal::UpdateHint));
    assert!(reg2.signals.try_recv().is_err());

    let r = call(
        &f,
        "link_builds_device_pin",
        json!({"deviceId": DEV1, "pinned": false}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let t = f
        .ctx
        .link_builds
        .resolve_target(DEV1)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (t.channel, t.channel_source),
        (Channel::Test, Some(AssignSource::User))
    );
    assert_eq!(reg1.signals.try_recv(), Ok(LinkSignal::UpdateHint));
    assert!(reg2.signals.try_recv().is_err());

    // несуществующий компьютер: ошибка JSON, без паники и без index.html
    let r = call(
        &f,
        "link_builds_device_pin",
        json!({"deviceId": "no-such-device", "pinned": true}),
    )
    .await;
    assert!(
        r.status == StatusCode::NOT_FOUND || r.status == StatusCode::BAD_REQUEST,
        "{:?}",
        r.status
    );
    let _ = r.json();
}

/// 55.4 D-09..D-11: назначенная каналу сборка не удаляется, снятая удаляется вместе с файлом,
/// ту же версию можно загрузить снова.
#[tokio::test]
async fn delete_only_unassigned_build_with_its_file() {
    let f = fx().await;
    let b1 = upload_ok(&f, D1, SIG1, EXE1).await;
    let b2 = upload_ok(&f, D2, SIG2, EXE2).await;
    let root = f.dir.path().join("lb-adm");
    assert_eq!(file_count(&root), 2);
    let del = |id: i64| call(&f, "link_builds_delete", json!({ "buildId": id }));
    let assign = |ch: &'static str, id: Option<i64>| {
        call(
            &f,
            "link_builds_assign",
            json!({ "channel": ch, "buildId": id }),
        )
    };
    for (ch, word) in [("stable", "стабильному"), ("test", "тестовому")] {
        assign(ch, Some(b1)).await;
        let r = del(b1).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{ch}");
        assert!(r.json().to_string().contains(word), "{}", r.json());
        assign(ch, None).await;
    }
    assert_eq!(file_count(&root), 2, "отказ ничего не удаляет");

    assign("stable", Some(b2)).await;
    assert_eq!(del(b1).await.status, StatusCode::OK);
    assert_eq!(file_count(&root), 1, "файл удалён вместе со строкой");
    let list = call(&f, "link_builds_list", json!({})).await.json();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["version"], "0.0.2");
    assert_eq!(list[0]["isStable"], true);
    assert_eq!(del(b1).await.status, StatusCode::NOT_FOUND);

    let again = upload_ok(&f, D1, SIG1, EXE1).await;
    assert_eq!(file_count(&root), 2);
    // Удаляется сборка с НАИБОЛЬШИМ номером: только так видно, что SQLite не выдаст его снова
    // (устройства помнят сборку по номеру).
    assert!(again > b2);
    assert_eq!(del(again).await.status, StatusCode::OK);
    let third = upload_ok(&f, D1, SIG1, EXE1).await;
    assert!(third > again, "номер удалённой сборки не переиспользуется");
    assert_eq!(file_count(&root), 2);

    // T-55.4-23: кто и что удалил, осталось в журнале; отказы записей не оставили.
    let rows: Vec<(i64, Option<i64>, String)> = {
        let conn = f.ctx.readers.acquire();
        let mut st = conn
            .prepare(
                "SELECT entity_id, user_id, before_json FROM audit_log \
                 WHERE entity_type = 'link_build' AND action = 'delete' ORDER BY id",
            )
            .unwrap();
        let rows = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap();
        rows.map(Result::unwrap).collect()
    };
    assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), [b1, again]);
    for (_, user, before) in rows {
        let v: serde_json::Value = serde_json::from_str(&before).unwrap();
        assert!(user.is_some());
        assert_eq!(v["version"], "0.0.1");
        assert_eq!(v["sha256"].as_str().unwrap().len(), 64);
        assert_eq!(v["uploaded_by_user_id"].as_i64(), user);
    }
}

/// Два ряда с одним содержимым: файл живёт, пока на него ссылается хоть один.
#[tokio::test]
async fn delete_keeps_file_shared_with_another_build() {
    let f = fx().await;
    let b1 = upload_ok(&f, D1, SIG1, EXE1).await;
    let copy = f
        .ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO link_builds (version, sha256, size, file_name, descriptor, \
                    signature, uploaded_at_utc) \
                 SELECT '9.9.9', sha256, size, file_name, descriptor, signature, 1 \
                   FROM link_builds WHERE id = ?1",
                [b1],
            )
            .expect("copy row");
            Ok(conn.last_insert_rowid())
        })
        .await
        .unwrap();
    let root = f.dir.path().join("lb-adm");
    for (id, left) in [(b1, 1), (copy, 0)] {
        let r = call(&f, "link_builds_delete", json!({ "buildId": id })).await;
        assert_eq!(r.status, StatusCode::OK);
        assert_eq!(file_count(&root), left);
    }
}
