//! Список компьютеров Link с каналом, источником назначения и целевой версией
//! (Phase 45-14, ADM-02; D-12, D-14, D-15, D-17, D-24). Данные вымышленные.

mod im_support;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, Request, StatusCode};
use im_support::{build_ctx, cookie, seed_user};
use serde_json::{json, Value};
use tower::ServiceExt;
use trackly_app::context::AppCtx;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::link_build_service::{Channel, LinkBuildService, SubjectKind};
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

const PUB_A: &str = include_str!("../../link-proto/tests/fixtures/update/pub-a.txt");
const D1: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.1.json");
const D2: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.2.json");
const SIG1: &str = include_str!("../../link-proto/tests/fixtures/update/v0.0.1.json.sig");
const SIG2: &str = include_str!("../../link-proto/tests/fixtures/update/v0.0.2.json.sig");
const EXE1: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.1.exe");
const EXE2: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.2.exe");

const PC1: &str = "cccccccc-cccc-4ccc-8ccc-cccccccccc01";
const PC2: &str = "cccccccc-cccc-4ccc-8ccc-cccccccccc02";
const PC3: &str = "cccccccc-cccc-4ccc-8ccc-cccccccccc03";
const RDS: &str = "cccccccc-cccc-4ccc-8ccc-cccccccccc04";
const MAC: &str = "cccccccc-cccc-4ccc-8ccc-cccccccccc05";
const LNX: &str = "cccccccc-cccc-4ccc-8ccc-cccccccccc06";
const WIN_UPPER: &str = "cccccccc-cccc-4ccc-8ccc-cccccccccc07";

struct Fx {
    ctx: AppCtx,
    app: axum::Router,
    admin_cookie: String,
    manager_cookie: String,
    employee_cookie: String,
    ivanov: i64,
    _dir: tempfile::TempDir,
}

async fn fx() -> Fx {
    let (mut ctx, dir) = build_ctx().await;
    let admin = seed_user(&ctx, "ldc_adm", "Смирнов С.С.", "admin").await;
    let mgr = seed_user(&ctx, "ldc_mgr", "Кузнецов К.К.", "manager").await;
    let emp = seed_user(&ctx, "ldc_emp", "Орлов О.О.", "employee").await;
    let ivanov = seed_user(&ctx, "ldc_ivanov", "Иванов И.И.", "employee").await;
    let admin_cookie = cookie(&ctx, admin, Role::Admin).await;
    let manager_cookie = cookie(&ctx, mgr, Role::Manager).await;
    let employee_cookie = cookie(&ctx, emp, Role::Employee).await;
    let svc = LinkBuildService::for_dir(
        ctx.writer.clone(),
        ctx.readers.clone(),
        ctx.clock.clone(),
        dir.path().join("lb-ldc"),
    )
    .with_keys(vec![PUB_A.trim().to_string()]);
    ctx.link_builds = Arc::new(svc);
    let app = build_router(
        &ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    );
    Fx {
        ctx,
        app,
        admin_cookie,
        manager_cookie,
        employee_cookie,
        ivanov,
        _dir: dir,
    }
}

async fn add_device(ctx: &AppCtx, id: &str, host: &str, os: &str, last_user: Option<i64>) {
    let (id, host, os) = (id.to_string(), host.to_string(), os.to_string());
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO link_devices (device_id, secret_hash, hostname, os, \
                    first_seen_utc, last_user_id) VALUES (?1, x'01', ?2, ?3, 1700000000, ?4)",
                rusqlite::params![id, host, os, last_user],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
}

async fn upload(svc: &LinkBuildService, desc: &[u8], sig: &str, exe: &[u8]) -> i64 {
    use std::io::Write;
    let d = link_proto::update::parse_descriptor(desc).unwrap();
    let mut tmp = svc.begin_staging().unwrap();
    tmp.write_all(exe).unwrap();
    svc.add_build(
        tmp,
        d.size,
        d.sha256,
        desc.to_vec(),
        sig.to_string(),
        "x.exe".into(),
        None,
    )
    .await
    .unwrap()
    .build
    .id
}

/// stable = 0.0.1, test = 0.0.2.
async fn two_builds(f: &Fx) -> (i64, i64) {
    let s = &f.ctx.link_builds;
    let b1 = upload(s, D1, SIG1, EXE1).await;
    let b2 = upload(s, D2, SIG2, EXE2).await;
    s.assign_channel(Channel::Stable, Some(b1), None)
        .await
        .unwrap();
    s.assign_channel(Channel::Test, Some(b2), None)
        .await
        .unwrap();
    (b1, b2)
}

async fn list(f: &Fx, cookie: Option<&str>) -> (StatusCode, Vec<u8>) {
    let mut b = Request::builder()
        .method("POST")
        .uri("/api/v1/link_devices_all")
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    let mut req = b.body(Body::from(json!({}).to_string())).unwrap();
    req.extensions_mut().insert(ConnectInfo::<SocketAddr>(
        "192.0.2.55:4000".parse().unwrap(),
    ));
    let res = f.app.clone().oneshot(req).await.unwrap();
    let st = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 22)
        .await
        .unwrap()
        .to_vec();
    (st, bytes)
}

async fn row(f: &Fx, id: &str) -> Value {
    let (st, bytes) = list(f, Some(&f.admin_cookie)).await;
    assert_eq!(st, StatusCode::OK);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    v.as_array()
        .unwrap()
        .iter()
        .find(|r| r["deviceId"] == id)
        .unwrap_or_else(|| panic!("нет строки {id}"))
        .clone()
}

fn triple(r: &Value) -> (Value, Value, Value) {
    (
        r["channel"].clone(),
        r["channelSource"].clone(),
        r["targetVersion"].clone(),
    )
}

#[tokio::test]
async fn device_member_and_default_rows() {
    let f = fx().await;
    two_builds(&f).await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", "windows", None).await;
    add_device(&f.ctx, PC2, "PC-EXAMPLE-02", "windows", None).await;
    f.ctx
        .link_builds
        .member_add(SubjectKind::Device, PC1, None)
        .await
        .unwrap();
    assert_eq!(
        triple(&row(&f, PC1).await),
        (json!("test"), json!("device"), json!("0.0.2"))
    );
    assert_eq!(
        triple(&row(&f, PC2).await),
        (json!("stable"), Value::Null, json!("0.0.1"))
    );
}

#[tokio::test]
async fn user_member_and_device_pin_priority() {
    let f = fx().await;
    two_builds(&f).await;
    add_device(&f.ctx, PC3, "PC-EXAMPLE-03", "windows", Some(f.ivanov)).await;
    add_device(&f.ctx, RDS, "RDS-EXAMPLE-01", "windows", Some(f.ivanov)).await;
    f.ctx
        .link_builds
        .member_add(SubjectKind::User, &f.ivanov.to_string(), None)
        .await
        .unwrap();
    f.ctx
        .link_builds
        .device_pin_stable(RDS, None)
        .await
        .unwrap();
    assert_eq!(
        triple(&row(&f, PC3).await),
        (json!("test"), json!("user"), json!("0.0.2"))
    );
    // D-24 / D-14: компьютер приоритетнее пользователя.
    assert_eq!(
        triple(&row(&f, RDS).await),
        (json!("stable"), json!("device"), json!("0.0.1"))
    );
}

#[tokio::test]
async fn test_without_build_falls_back_to_stable() {
    let f = fx().await;
    two_builds(&f).await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", "windows", None).await;
    f.ctx
        .link_builds
        .member_add(SubjectKind::Device, PC1, None)
        .await
        .unwrap();
    f.ctx
        .link_builds
        .assign_channel(Channel::Test, None, None)
        .await
        .unwrap();
    assert_eq!(
        triple(&row(&f, PC1).await),
        (json!("test"), json!("device"), json!("0.0.1"))
    );
}

#[tokio::test]
async fn non_windows_has_no_channel_fields_and_os_case_is_ignored() {
    let f = fx().await;
    two_builds(&f).await;
    add_device(&f.ctx, MAC, "MAC-EXAMPLE-01", "darwin", None).await;
    add_device(&f.ctx, LNX, "LNX-EXAMPLE-01", "linux", None).await;
    add_device(&f.ctx, WIN_UPPER, "PC-EXAMPLE-07", "Windows", None).await;
    for id in [MAC, LNX] {
        assert_eq!(
            triple(&row(&f, id).await),
            (Value::Null, Value::Null, Value::Null),
            "{id}"
        );
    }
    assert_eq!(
        triple(&row(&f, WIN_UPPER).await),
        (json!("stable"), Value::Null, json!("0.0.1"))
    );
}

#[tokio::test]
async fn no_stable_build_gives_no_target_version() {
    let f = fx().await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", "windows", None).await;
    assert_eq!(
        triple(&row(&f, PC1).await),
        (json!("stable"), Value::Null, Value::Null)
    );
}

#[tokio::test]
async fn list_requires_admin() {
    let f = fx().await;
    let (st, _) = list(&f, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    for c in [&f.manager_cookie, &f.employee_cookie] {
        let (st, _) = list(&f, Some(c)).await;
        assert_eq!(st, StatusCode::FORBIDDEN);
    }
}

// --- Plan 45.1-10: действия администратора -----------------------------------

async fn act(f: &Fx, route: &str, cookie: Option<&str>, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder()
        .method("POST")
        .uri(format!("/api/v1/{route}"))
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    let mut req = b.body(Body::from(body.to_string())).unwrap();
    req.extensions_mut().insert(ConnectInfo::<SocketAddr>(
        "192.0.2.55:4000".parse().unwrap(),
    ));
    let res = f.app.clone().oneshot(req).await.unwrap();
    let st = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 22)
        .await
        .unwrap();
    let v = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (st, v)
}

async fn as_admin(f: &Fx, route: &str, body: Value) -> (StatusCode, Value) {
    act(f, route, Some(&f.admin_cookie), body).await
}

async fn set_client_version(ctx: &AppCtx, id: &str, ver: &str) {
    let (id, ver) = (id.to_string(), ver.to_string());
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE link_devices SET client_version = ?2 WHERE device_id = ?1",
                rusqlite::params![id, ver],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn list_shows_presence_and_block_reason() {
    let f = fx().await;
    two_builds(&f).await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", "windows", None).await;
    add_device(&f.ctx, PC2, "PC-EXAMPLE-02", "windows", None).await;
    add_device(&f.ctx, MAC, "MAC-EXAMPLE-01", "macos", None).await;
    set_client_version(&f.ctx, PC2, "0.0.1").await;
    let _reg = f.ctx.link_hub.register_device(PC1);
    let r1 = row(&f, PC1).await;
    assert_eq!(r1["online"], true);
    assert_eq!(r1["updateNowBlock"], Value::Null);
    let r2 = row(&f, PC2).await;
    assert_eq!(r2["online"], false);
    assert_eq!(r2["updateNowBlock"], "up_to_date");
    assert_eq!(row(&f, MAC).await["updateNowBlock"], "unsupported_os");
}

#[tokio::test]
async fn update_now_online_delivers_signal_and_marks() {
    let f = fx().await;
    two_builds(&f).await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", "windows", None).await;
    let mut reg = f.ctx.link_hub.register_device(PC1);
    let (st, v) = as_admin(&f, "link_devices_update_now", json!({ "deviceId": PC1 })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["delivered"], true);
    assert_eq!(
        reg.signals.try_recv().unwrap(),
        trackly_app::server::link_hub::LinkSignal::UpdateNow
    );
    assert_eq!(row(&f, PC1).await["updateNowPending"], true);
}

#[tokio::test]
async fn update_now_offline_marks_and_second_call_is_refused() {
    let f = fx().await;
    two_builds(&f).await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", "windows", None).await;
    let (st, v) = as_admin(&f, "link_devices_update_now", json!({ "deviceId": PC1 })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["delivered"], false);
    let r = row(&f, PC1).await;
    assert_eq!(r["updateNowPending"], true);
    assert_eq!(r["online"], false);
    assert_eq!(r["updateNowBlock"], "pending");
    let (st, _) = as_admin(&f, "link_devices_update_now", json!({ "deviceId": PC1 })).await;
    assert_ne!(st, StatusCode::OK);
}

#[tokio::test]
async fn update_now_refused_for_every_block_reason_without_side_effects() {
    let f = fx().await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", "windows", None).await;
    // Сборки нет: no_build.
    let mut reg = f.ctx.link_hub.register_device(PC1);
    let (st, _) = as_admin(&f, "link_devices_update_now", json!({ "deviceId": PC1 })).await;
    assert_ne!(st, StatusCode::OK, "no_build");
    two_builds(&f).await;
    add_device(&f.ctx, PC2, "PC-EXAMPLE-02", "windows", None).await;
    set_client_version(&f.ctx, PC2, "0.0.1").await;
    add_device(&f.ctx, MAC, "MAC-EXAMPLE-01", "macos", None).await;
    add_device(&f.ctx, LNX, "LNX-EXAMPLE-01", "linux", None).await;
    f.ctx.link.ban_device(PC1, 0).await.unwrap();
    for id in [PC1, PC2, MAC, LNX] {
        let (st, _) = as_admin(&f, "link_devices_update_now", json!({ "deviceId": id })).await;
        assert_ne!(st, StatusCode::OK, "{id}");
        assert_eq!(row(&f, id).await["updateNowPending"], false, "{id}");
    }
    assert!(reg.signals.try_recv().is_err(), "сигнал не должен уходить");
    let (st, _) = as_admin(
        &f,
        "link_devices_update_now",
        json!({ "deviceId": "нет-такого" }),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn update_lagging_counts_signaled_queued_skipped() {
    let f = fx().await;
    two_builds(&f).await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", "windows", None).await;
    add_device(&f.ctx, PC2, "PC-EXAMPLE-02", "windows", None).await;
    add_device(&f.ctx, PC3, "PC-EXAMPLE-03", "windows", None).await;
    set_client_version(&f.ctx, PC3, "0.0.1").await;
    let mut reg = f.ctx.link_hub.register_device(PC1);
    let (st, v) = as_admin(
        &f,
        "link_devices_update_lagging",
        json!({ "deviceIds": [PC1, PC2, PC3, "нет-такого"] }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (
            v["signaled"].clone(),
            v["queued"].clone(),
            v["skipped"].clone()
        ),
        (json!(1), json!(1), json!(2))
    );
    assert_eq!(
        reg.signals.try_recv().unwrap(),
        trackly_app::server::link_hub::LinkSignal::UpdateHint
    );
    assert!(reg.signals.try_recv().is_err());
    assert_eq!(row(&f, PC1).await["updateNowPending"], false);
    assert_eq!(row(&f, PC2).await["updateNowPending"], true);
}

#[tokio::test]
async fn hide_show_and_delete_skip_online() {
    let f = fx().await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", "windows", None).await;
    add_device(&f.ctx, PC2, "PC-EXAMPLE-02", "windows", None).await;
    let (st, _) = as_admin(&f, "link_devices_hide", json!({ "deviceId": PC1 })).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(row(&f, PC1).await["hidden"], true);
    let (st, _) = as_admin(&f, "link_devices_show", json!({ "deviceId": PC1 })).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(row(&f, PC1).await["hidden"], false);
    let _reg = f.ctx.link_hub.register_device(PC2);
    let (st, v) = as_admin(
        &f,
        "link_devices_delete",
        json!({ "deviceIds": [PC1, PC2] }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["deleted"].clone(), v["skippedOnline"].clone()),
        (json!(1), json!(1))
    );
    let (_, bytes) = list(&f, Some(&f.admin_cookie)).await;
    let rows: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn new_actions_require_admin() {
    let f = fx().await;
    for (route, body) in [
        ("link_devices_update_now", json!({ "deviceId": "x" })),
        ("link_devices_update_lagging", json!({ "deviceIds": ["x"] })),
        ("link_devices_hide", json!({ "deviceId": "x" })),
        ("link_devices_show", json!({ "deviceId": "x" })),
        ("link_devices_delete", json!({ "deviceIds": ["x"] })),
    ] {
        let (st, _) = act(&f, route, None, body.clone()).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "{route}");
        for c in [&f.manager_cookie, &f.employee_cookie] {
            let (st, _) = act(&f, route, Some(c), body.clone()).await;
            assert_eq!(st, StatusCode::FORBIDDEN, "{route}");
        }
    }
}
