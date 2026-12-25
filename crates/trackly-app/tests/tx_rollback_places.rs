//! DBT-02 (Phase 53, план 06): изменение места и его запись аудита атомарны.
//!
//! Сбой вставки в `audit_log` воспроизводится триггером SQLite `RAISE(ABORT)`;
//! снимок мест и аудита после ошибки обязан совпадать со снимком до неё.
//! Все названия вымышленные.

mod entities_support;

use entities_support::fixture::{admin, make_test_ctx};
use trackly_app::context::AppCtx;
use trackly_app::dto::place::PlaceDto;
use trackly_core::domain::places::{PlaceKind, PlaceNew};
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;

fn new_place(name: &str, parent_id: Option<i64>) -> PlaceNew {
    PlaceNew {
        parent_id,
        kind: PlaceKind::Building,
        name: name.to_string(),
        level: None,
        is_storage: false,
        sort_order: None,
        notes: None,
    }
}

async fn seed(ctx: &AppCtx, name: &str) -> PlaceDto {
    ctx.places
        .create(&admin(), new_place(name, None))
        .await
        .expect("seed place")
}

async fn break_audit(ctx: &AppCtx) {
    ctx.writer
        .execute(|conn| {
            conn.execute_batch(
                "CREATE TRIGGER fail_audit BEFORE INSERT ON audit_log \
                 BEGIN SELECT RAISE(ABORT, 'boom_audit'); END",
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("create trigger");
}

fn rows(ctx: &AppCtx, sql: &str) -> Vec<String> {
    let conn = ctx.readers.acquire();
    let mut st = conn.prepare(sql).expect("prepare");
    let out = st
        .query_map([], |r| r.get::<_, String>(0))
        .expect("query")
        .collect::<Result<Vec<_>, _>>()
        .expect("rows");
    out
}

fn snapshot(ctx: &AppCtx) -> Vec<Vec<String>> {
    [
        "SELECT quote(id)||'|'||quote(parent_id)||'|'||quote(name)||'|'|| \
         quote(path_variant_override)||'|'||quote(archived_at_utc)||'|'||quote(version) \
         FROM places ORDER BY id",
        "SELECT quote(entity_type)||'|'||quote(entity_id)||'|'||quote(action) \
         FROM audit_log ORDER BY id",
    ]
    .iter()
    .map(|sql| rows(ctx, sql))
    .collect()
}

fn assert_rolled_back<T: std::fmt::Debug>(
    ctx: &AppCtx,
    before: &[Vec<String>],
    res: Result<T, AppError>,
) {
    let err = res.expect_err("сбой аудита должен вернуть ошибку");
    assert!(
        format!("{err:?}").contains("boom_audit"),
        "ошибка должна происходить от триггера: {err:?}"
    );
    assert_eq!(
        snapshot(ctx),
        before,
        "изменение места пережило сбой аудита"
    );
}

#[tokio::test]
async fn tx_rollback_place_create() {
    let (ctx, _dir) = make_test_ctx().await;
    break_audit(&ctx).await;
    let before = snapshot(&ctx);
    let res = ctx
        .places
        .create(&admin(), new_place("Корпус А", None))
        .await;
    assert_rolled_back(&ctx, &before, res);
}

#[tokio::test]
async fn tx_rollback_place_rename() {
    let (ctx, _dir) = make_test_ctx().await;
    let p = seed(&ctx, "Корпус А").await;
    break_audit(&ctx).await;
    let before = snapshot(&ctx);
    let res = ctx
        .places
        .rename(&admin(), p.id, "Корпус Б".into(), p.version)
        .await;
    assert_rolled_back(&ctx, &before, res);
}

#[tokio::test]
async fn tx_rollback_place_set_path_variant() {
    let (ctx, _dir) = make_test_ctx().await;
    let p = seed(&ctx, "Корпус А").await;
    break_audit(&ctx).await;
    let before = snapshot(&ctx);
    let res = ctx
        .places
        .set_path_variant(&admin(), p.id, Some("last".into()), p.version)
        .await;
    assert_rolled_back(&ctx, &before, res);
}

#[tokio::test]
async fn tx_rollback_place_move_node() {
    let (ctx, _dir) = make_test_ctx().await;
    let parent = seed(&ctx, "Корпус А").await;
    let child = seed(&ctx, "Корпус Б").await;
    break_audit(&ctx).await;
    let before = snapshot(&ctx);
    let res = ctx
        .places
        .move_node(&admin(), child.id, Some(parent.id), child.version)
        .await;
    assert_rolled_back(&ctx, &before, res);
}

#[tokio::test]
async fn tx_rollback_place_archive() {
    let (ctx, _dir) = make_test_ctx().await;
    let p = seed(&ctx, "Корпус А").await;
    break_audit(&ctx).await;
    let before = snapshot(&ctx);
    let res = ctx.places.archive(&admin(), p.id, p.version).await;
    assert_rolled_back(&ctx, &before, res);
}

#[tokio::test]
async fn tx_rollback_place_unarchive() {
    let (ctx, _dir) = make_test_ctx().await;
    let p = seed(&ctx, "Корпус А").await;
    ctx.places
        .archive(&admin(), p.id, p.version)
        .await
        .expect("archive");
    break_audit(&ctx).await;
    let before = snapshot(&ctx);
    let res = ctx.places.unarchive(&admin(), p.id, p.version + 1).await;
    assert_rolled_back(&ctx, &before, res);
}

#[tokio::test]
async fn tx_rollback_place_delete_hard() {
    let (ctx, _dir) = make_test_ctx().await;
    let p = seed(&ctx, "Корпус А").await;
    break_audit(&ctx).await;
    let before = snapshot(&ctx);
    let res = ctx.places.delete_hard(&admin(), p.id, p.version).await;
    assert_rolled_back(&ctx, &before, res);
}

/// Без триггера те же операции проходят и пишут аудит: фикстура не вакуумна.
#[tokio::test]
async fn tx_rollback_place_happy_path_writes_audit() {
    let (ctx, _dir) = make_test_ctx().await;
    let a = seed(&ctx, "Корпус А").await;
    let b = seed(&ctx, "Корпус Б").await;
    let who = admin();
    let b = ctx
        .places
        .rename(&who, b.id, "Корпус В".into(), b.version)
        .await
        .expect("rename");
    let b = ctx
        .places
        .set_path_variant(&who, b.id, Some("last".into()), b.version)
        .await
        .expect("variant");
    let b = ctx
        .places
        .move_node(&who, b.id, Some(a.id), b.version)
        .await
        .expect("move");
    ctx.places
        .archive(&who, b.id, b.version)
        .await
        .expect("archive");
    ctx.places
        .unarchive(&who, b.id, b.version + 1)
        .await
        .expect("unarchive");
    ctx.places
        .delete_hard(&who, b.id, b.version + 2)
        .await
        .expect("delete");
    let actions = rows(
        &ctx,
        "SELECT action FROM audit_log WHERE entity_type = 'place' ORDER BY id",
    );
    assert_eq!(
        actions,
        [
            "create",
            "create",
            "rename",
            "set_path_variant",
            "move",
            "archive",
            "unarchive",
            "delete"
        ]
    );
}
