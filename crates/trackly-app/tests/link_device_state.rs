//! Отчёт клиента, отметка «обновить сразу», взаимоисключение назначений
//! (Phase 45.1-07). Данные вымышленные.

mod im_support;
use im_support::build_ctx;
use trackly_app::context::AppCtx;
use trackly_app::services::link_build_service::{LinkBuildService, SubjectKind};
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;

const PC1: &str = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeee01";
const PC2: &str = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeee02";

async fn fx() -> (AppCtx, LinkBuildService, tempfile::TempDir) {
    let (ctx, dir) = build_ctx().await;
    let svc = LinkBuildService::for_dir(
        ctx.writer.clone(),
        ctx.readers.clone(),
        ctx.clock.clone(),
        dir.path().join("lb-state"),
    );
    for (id, host) in [(PC1, "PC-EXAMPLE-01"), (PC2, "PC-EXAMPLE-02")] {
        let (id, host) = (id.to_string(), host.to_string());
        ctx.writer
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO link_devices (device_id, secret_hash, hostname, \
                        first_seen_utc) VALUES (?1, x'01', ?2, 1700000000)",
                    rusqlite::params![id, host],
                )
                .map_err(map_rusqlite)?;
                Ok(())
            })
            .await
            .unwrap();
    }
    (ctx, svc, dir)
}

type Row = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
);

async fn state(ctx: &AppCtx, id: &str) -> Row {
    let id = id.to_string();
    ctx.writer
        .execute(move |conn| {
            conn.query_row(
                "SELECT client_version, update_state, update_reason, update_build, \
                        update_state_at_utc, last_check_utc \
                   FROM link_devices WHERE device_id = ?1",
                [&id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .map_err(map_rusqlite)
        })
        .await
        .unwrap()
}

async fn channel_of(ctx: &AppCtx, id: &str) -> Option<String> {
    let id = id.to_string();
    ctx.writer
        .execute(move |conn| {
            use rusqlite::OptionalExtension;
            conn.query_row(
                "SELECT channel FROM link_channel_assignments \
                  WHERE kind = 'device' AND subject_id = ?1",
                [&id],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_rusqlite)
        })
        .await
        .unwrap()
}

fn is_validation<T: std::fmt::Debug>(r: Result<T, AppError>) -> bool {
    matches!(r, Err(AppError::Validation { .. }))
}

#[tokio::test]
async fn report_written_once_and_server_stamps_time() {
    let (ctx, svc, _d) = fx().await;
    let r = svc
        .record_client_state(PC1, "0.0.1", Some("downloaded"), None, Some("0.0.2"))
        .await;
    assert!(r.unwrap());
    let (v, st, rs, b, at, _) = state(&ctx, PC1).await;
    assert_eq!(v.as_deref(), Some("0.0.1"));
    assert_eq!(st.as_deref(), Some("downloaded"));
    assert_eq!(rs, None);
    assert_eq!(b.as_deref(), Some("0.0.2"));
    assert!(at.is_some());
    let again = svc
        .record_client_state(PC1, "0.0.1", Some("downloaded"), None, Some("0.0.2"))
        .await;
    assert!(!again.unwrap());
}

#[tokio::test]
async fn error_state_keeps_reason_and_reason_without_error_rejected() {
    let (ctx, svc, _d) = fx().await;
    assert!(svc
        .record_client_state(
            PC1,
            "0.0.1",
            Some("error"),
            Some("signature"),
            Some("0.0.2")
        )
        .await
        .unwrap());
    assert_eq!(state(&ctx, PC1).await.2.as_deref(), Some("signature"));
    assert!(is_validation(
        svc.record_client_state(PC2, "0.0.1", Some("downloading"), Some("download"), None)
            .await
    ));
    assert!(is_validation(
        svc.record_client_state(PC2, "0.0.1", None, Some("download"), None)
            .await
    ));
}

#[tokio::test]
async fn none_state_clears_but_updates_version() {
    let (ctx, svc, _d) = fx().await;
    svc.record_client_state(PC1, "0.0.1", Some("installing"), None, Some("0.0.2"))
        .await
        .unwrap();
    assert!(svc
        .record_client_state(PC1, "0.0.2", None, None, None)
        .await
        .unwrap());
    let (v, st, rs, b, at, _) = state(&ctx, PC1).await;
    assert_eq!(v.as_deref(), Some("0.0.2"));
    assert_eq!((st, rs, b, at), (None, None, None, None));
}

#[tokio::test]
async fn invalid_input_rejected_and_db_unchanged() {
    let (ctx, svc, _d) = fx().await;
    let before = state(&ctx, PC1).await;
    assert!(is_validation(
        svc.record_client_state(PC1, "bad version!", Some("downloaded"), None, None)
            .await
    ));
    assert!(is_validation(
        svc.record_client_state(PC1, "0.0.1", Some("hacked"), None, None)
            .await
    ));
    assert!(is_validation(
        svc.record_client_state(PC1, "0.0.1", Some("error"), Some("boom"), None)
            .await
    ));
    assert!(is_validation(
        svc.record_client_state(PC1, "0.0.1", Some("downloaded"), None, Some("x y"))
            .await
    ));
    assert_eq!(state(&ctx, PC1).await, before);
}

#[tokio::test]
async fn version_only_and_state_only_changes_count() {
    let (ctx, svc, _d) = fx().await;
    svc.record_client_state(PC1, "0.0.1", Some("downloading"), None, Some("0.0.2"))
        .await
        .unwrap();
    assert!(svc
        .record_client_state(PC1, "0.0.3", Some("downloading"), None, Some("0.0.2"))
        .await
        .unwrap());
    // Время состояния при смене одной версии не двигается; подменим его и убедимся.
    let id = PC1.to_string();
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE link_devices SET update_state_at_utc = 1 WHERE device_id = ?1",
                [&id],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
    assert!(svc
        .record_client_state(PC1, "0.0.3", Some("installing"), None, Some("0.0.2"))
        .await
        .unwrap());
    let (_, st, _, _, at, _) = state(&ctx, PC1).await;
    assert_eq!(st.as_deref(), Some("installing"));
    assert!(at.unwrap() > 1);
}

#[tokio::test]
async fn unknown_device_is_ok_false() {
    let (_ctx, svc, _d) = fx().await;
    assert!(!svc
        .record_client_state("nope", "0.0.1", Some("downloaded"), None, None)
        .await
        .unwrap());
}

#[tokio::test]
async fn record_check_writes_last_check_always() {
    let (ctx, svc, _d) = fx().await;
    svc.record_check(PC1, "0.0.1").await.unwrap();
    let first = state(&ctx, PC1).await;
    assert_eq!(first.0.as_deref(), Some("0.0.1"));
    assert!(first.5.is_some());
    // Та же версия: last_check_utc всё равно обновляется.
    let id = PC1.to_string();
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE link_devices SET last_check_utc = 1 WHERE device_id = ?1",
                [&id],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
    svc.record_check(PC1, "0.0.1").await.unwrap();
    assert!(state(&ctx, PC1).await.5.unwrap() > 1);
}

#[tokio::test]
async fn update_now_mark_lifecycle() {
    let (_ctx, svc, _d) = fx().await;
    let ids = vec![PC1.to_string(), PC2.to_string(), "nope".to_string()];
    assert_eq!(svc.mark_update_now(&ids).await.unwrap(), 2);
    assert_eq!(svc.mark_update_now(&ids).await.unwrap(), 2);
    assert!(svc.has_update_now_mark(PC1).await.unwrap());
    assert!(svc.clear_update_now(PC1).await.unwrap());
    assert!(!svc.clear_update_now(PC1).await.unwrap());
    assert!(!svc.has_update_now_mark(PC1).await.unwrap());
    assert!(svc.has_update_now_mark(PC2).await.unwrap());
}

#[tokio::test]
async fn pin_and_test_membership_are_mutually_exclusive() {
    let (ctx, svc, _d) = fx().await;
    svc.device_pin_stable(PC1, None).await.unwrap();
    assert_eq!(channel_of(&ctx, PC1).await.as_deref(), Some("stable"));
    svc.member_add(SubjectKind::Device, PC1, None)
        .await
        .unwrap();
    assert_eq!(channel_of(&ctx, PC1).await.as_deref(), Some("test"));
    svc.device_pin_stable(PC1, None).await.unwrap();
    assert_eq!(channel_of(&ctx, PC1).await.as_deref(), Some("stable"));
}
