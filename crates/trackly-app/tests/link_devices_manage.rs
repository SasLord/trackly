//! Реестр компьютеров Link: состояние, stale, формула «Обновить сейчас»,
//! скрытие/удаление, коалесцер (Phase 45.1-06). Данные вымышленные.

mod im_support;
use im_support::build_ctx;
use trackly_app::context::AppCtx;
use trackly_app::dto::link::LinkDeviceRowDto;
use trackly_app::services::link_service::{
    update_now_block, UPDATE_NOW_BLOCK_BANNED, UPDATE_NOW_BLOCK_NO_BUILD, UPDATE_NOW_BLOCK_PENDING,
    UPDATE_NOW_BLOCK_UNSUPPORTED_OS, UPDATE_NOW_BLOCK_UP_TO_DATE,
};
use trackly_infra::error_conversions::map_rusqlite;

const PC1: &str = "dddddddd-dddd-4ddd-8ddd-dddddddddd01";
const PC2: &str = "dddddddd-dddd-4ddd-8ddd-dddddddddd02";
const PC3: &str = "dddddddd-dddd-4ddd-8ddd-dddddddddd03";

async fn add(ctx: &AppCtx, id: &str, host: &str, os: &str, first_seen: i64) {
    let (id, host, os) = (id.to_string(), host.to_string(), os.to_string());
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO link_devices (device_id, secret_hash, hostname, os, \
                    first_seen_utc) VALUES (?1, x'01', ?2, ?3, ?4)",
                rusqlite::params![id, host, os, first_seen],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
}

async fn row(ctx: &AppCtx, id: &str) -> LinkDeviceRowDto {
    ctx.link
        .list_device_dtos()
        .await
        .unwrap()
        .into_iter()
        .find(|r| r.device_id == id)
        .unwrap()
}

#[tokio::test]
async fn list_returns_update_state_columns() {
    let (ctx, _d) = build_ctx().await;
    add(&ctx, PC1, "PC-EXAMPLE-01", "windows", 100).await;
    let id = PC1.to_string();
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE link_devices SET hidden_at_utc = 5, update_state = 'failed', \
                 update_reason = 'download', update_build = '0.0.2', \
                 update_state_at_utc = 7, last_check_utc = 9, update_now_at_utc = 11 \
                 WHERE device_id = ?1",
                [&id],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
    let r = row(&ctx, PC1).await;
    assert!(r.hidden);
    assert_eq!(r.update_state.as_deref(), Some("failed"));
    assert_eq!(r.update_reason.as_deref(), Some("download"));
    assert_eq!(r.update_build.as_deref(), Some("0.0.2"));
    assert_eq!(r.update_state_at, Some(7));
    assert_eq!(r.last_check_at, Some(9));
    assert!(r.update_now_pending);
    assert!(!r.online);
}

#[tokio::test]
async fn stale_is_case_insensitive_and_older_is_marked() {
    let (ctx, _d) = build_ctx().await;
    add(&ctx, PC1, "PC-EXAMPLE-02", "windows", 100).await;
    add(&ctx, PC2, "pc-example-02", "windows", 200).await;
    let (a, b) = (row(&ctx, PC1).await, row(&ctx, PC2).await);
    assert!(a.stale);
    assert!(!b.stale);
}

#[tokio::test]
async fn empty_hostname_is_never_stale() {
    let (ctx, _d) = build_ctx().await;
    add(&ctx, PC1, "", "windows", 100).await;
    add(&ctx, PC2, "  ", "windows", 200).await;
    assert!(!row(&ctx, PC1).await.stale);
    assert!(!row(&ctx, PC2).await.stale);
}

#[tokio::test]
async fn equal_first_seen_marks_smaller_device_id() {
    let (ctx, _d) = build_ctx().await;
    add(&ctx, PC1, "PC-EXAMPLE-03", "windows", 100).await;
    add(&ctx, PC2, "PC-EXAMPLE-03", "windows", 100).await;
    assert!(row(&ctx, PC1).await.stale);
    assert!(!row(&ctx, PC2).await.stale);
    add(&ctx, PC3, "PC-EXAMPLE-99", "windows", 100).await;
    assert!(!row(&ctx, PC3).await.stale);
}

fn base() -> LinkDeviceRowDto {
    LinkDeviceRowDto {
        device_id: PC1.into(),
        hostname: "PC-EXAMPLE-01".into(),
        os: "windows".into(),
        arch: "x86_64".into(),
        client_version: "0.0.1".into(),
        last_user_full_name: None,
        first_seen_at: 1,
        last_seen_at: None,
        enrolled_via_invite_id: None,
        has_active_login: false,
        banned: false,
        revoked_at: None,
        channel: Some("stable".into()),
        channel_source: None,
        target_version: Some("0.0.2".into()),
        online: true,
        update_state: None,
        update_reason: None,
        update_build: None,
        update_state_at: None,
        last_check_at: None,
        update_now_pending: false,
        update_now_block: None,
        hidden: false,
        stale: false,
    }
}

#[test]
fn update_now_block_codes_and_priority() {
    assert_eq!(update_now_block(&base()), None);

    let mut r = base();
    r.banned = true;
    r.os = "macos".into();
    assert_eq!(update_now_block(&r), Some(UPDATE_NOW_BLOCK_BANNED));

    let mut r = base();
    r.os = "linux".into();
    assert_eq!(update_now_block(&r), Some(UPDATE_NOW_BLOCK_UNSUPPORTED_OS));

    let mut r = base();
    r.target_version = None;
    assert_eq!(update_now_block(&r), Some(UPDATE_NOW_BLOCK_NO_BUILD));

    let mut r = base();
    r.client_version = "0.0.2".into();
    assert_eq!(update_now_block(&r), Some(UPDATE_NOW_BLOCK_UP_TO_DATE));

    let mut r = base();
    r.update_now_pending = true;
    r.online = false;
    assert_eq!(update_now_block(&r), Some(UPDATE_NOW_BLOCK_PENDING));
    r.online = true;
    assert_eq!(update_now_block(&r), None);
}
