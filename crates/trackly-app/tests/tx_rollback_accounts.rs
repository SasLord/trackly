//! DBT-02 (Phase 53, план 04): переходы прав, статусов и входов Link атомарны.
//!
//! Сбой воспроизводится триггером SQLite `RAISE(ABORT)`; снимок после ошибки
//! обязан совпадать со снимком до неё. Все данные вымышленные.

mod im_support;

use std::sync::Arc;

use im_support::{build_ctx, ident, seed_user};
use rusqlite::params;
use trackly_app::context::AppCtx;
use trackly_app::dto::auth::UserPatch;
use trackly_app::dto::printer::WsEvent;
use trackly_app::dto::request::RequestTransitionPayload;
use trackly_app::services::{seed_supervisor_tasks, AuthService};
use trackly_core::auth::{Identity, Role};
use trackly_core::error::AppError;
use trackly_core::ports::ad_directory::AdDirectory;
use trackly_infra::ad::directory_mock::{DirectoryFixture, MockAdDirectory};
use trackly_infra::ad::mock::MockAdClient;
use trackly_infra::clock_impl::SystemClock;
use trackly_infra::error_conversions::map_rusqlite;

async fn exec_sql(ctx: &AppCtx, sql: &'static str) {
    ctx.writer
        .execute(move |conn| conn.execute_batch(sql).map_err(map_rusqlite))
        .await
        .expect("exec sql");
}

/// Строки запроса с одной текстовой колонкой.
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

/// Всё, что операции этого файла могут изменить в БД.
fn snapshot(ctx: &AppCtx) -> Vec<Vec<String>> {
    [
        "SELECT quote(id)||'|'||quote(full_name)||'|'||quote(role)||'|'||quote(is_active)||'|'|| \
         quote(deleted_at_utc)||'|'||quote(version) FROM users ORDER BY id",
        "SELECT quote(id)||'|'||quote(status)||'|'||quote(version) FROM requests ORDER BY id",
        "SELECT quote(id)||'|'||quote(revoked_at_utc)||'|'||quote(revoked_by_user_id) \
         FROM link_logins ORDER BY id",
        "SELECT quote(entity_type)||'|'||quote(entity_id)||'|'||quote(action) \
         FROM audit_log ORDER BY id",
    ]
    .iter()
    .map(|sql| rows(ctx, sql))
    .collect()
}

fn assert_from_trigger<T: std::fmt::Debug>(res: Result<T, AppError>, marker: &str) {
    let err = res.expect_err("сбой триггера должен вернуть ошибку");
    assert!(
        format!("{err:?}").contains(marker),
        "ошибка должна происходить от триггера {marker}: {err:?}"
    );
}

async fn seed_login(ctx: &AppCtx, user_id: i64) {
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO link_logins (device_id, user_id, method, created_at_utc) \
                 VALUES ('dev-tx-1', ?1, 'sso', 1700000000)",
                params![user_id],
            )
            .map(|_| ())
            .map_err(map_rusqlite)
        })
        .await
        .expect("seed login");
}

const FAIL_REVOKE: &str =
    "CREATE TRIGGER fail_revoke BEFORE UPDATE OF revoked_at_utc ON link_logins \
     BEGIN SELECT RAISE(ABORT, 'boom_revoke'); END";

fn active_logins(ctx: &AppCtx) -> usize {
    rows(
        ctx,
        "SELECT quote(id) FROM link_logins WHERE revoked_at_utc IS NULL",
    )
    .len()
}

fn link_events(rx: &mut tokio::sync::broadcast::Receiver<WsEvent>) -> usize {
    let mut n = 0;
    while let Ok(ev) = rx.try_recv() {
        if matches!(ev, WsEvent::LinkChanged {}) {
            n += 1;
        }
    }
    n
}

/// Администратор, сотрудник с одним входом Link.
async fn seed_pair(ctx: &AppCtx) -> (i64, i64) {
    let adm = seed_user(ctx, "tx_adm", "Смирнов С.С.", "admin").await;
    let uid = seed_user(ctx, "tx_emp", "Иванов И.И.", "employee").await;
    seed_login(ctx, uid).await;
    (adm, uid)
}

fn block_patch() -> UserPatch {
    UserPatch {
        full_name: None,
        role: None,
        email: None,
        is_active: Some(false),
        password: None,
    }
}

#[tokio::test]
async fn tx_rollback_block_user_keeps_everything() {
    let (ctx, _d) = build_ctx().await;
    let (adm, uid) = seed_pair(&ctx).await;
    exec_sql(&ctx, FAIL_REVOKE).await;
    let before = snapshot(&ctx);
    let reg = ctx.link_hub.register("dev-tx-1", uid);
    let mut rx = ctx.ws_broadcast.subscribe();

    let res = ctx
        .auth
        .update_user(uid, 1, block_patch(), &ident(adm, Role::Admin))
        .await;

    assert_from_trigger(res, "boom_revoke");
    assert_eq!(snapshot(&ctx), before);
    assert!(!reg.token.is_cancelled(), "хаб не должен разрывать вход");
    assert_eq!(link_events(&mut rx), 0);
}

#[tokio::test]
async fn block_user_revokes_logins_and_hub() {
    let (ctx, _d) = build_ctx().await;
    let (adm, uid) = seed_pair(&ctx).await;
    let reg = ctx.link_hub.register("dev-tx-1", uid);
    let mut rx = ctx.ws_broadcast.subscribe();

    let dto = ctx
        .auth
        .update_user(uid, 1, block_patch(), &ident(adm, Role::Admin))
        .await
        .expect("block");

    assert!(!dto.is_active);
    assert_eq!(active_logins(&ctx), 0);
    assert!(reg.token.is_cancelled());
    assert_eq!(link_events(&mut rx), 1);
}

#[tokio::test]
async fn tx_rollback_delete_user_keeps_everything() {
    let (ctx, _d) = build_ctx().await;
    let (adm, uid) = seed_pair(&ctx).await;
    exec_sql(&ctx, FAIL_REVOKE).await;
    let before = snapshot(&ctx);
    let reg = ctx.link_hub.register("dev-tx-1", uid);
    let mut rx = ctx.ws_broadcast.subscribe();

    let res = ctx.auth.delete_user(uid, 1, &ident(adm, Role::Admin)).await;

    assert_from_trigger(res, "boom_revoke");
    assert_eq!(snapshot(&ctx), before);
    assert!(!reg.token.is_cancelled());
    assert_eq!(link_events(&mut rx), 0);
}

#[tokio::test]
async fn delete_user_revokes_logins_and_hub() {
    let (ctx, _d) = build_ctx().await;
    let (adm, uid) = seed_pair(&ctx).await;
    let reg = ctx.link_hub.register("dev-tx-1", uid);

    ctx.auth
        .delete_user(uid, 1, &ident(adm, Role::Admin))
        .await
        .expect("delete");

    assert_eq!(active_logins(&ctx), 0);
    assert!(reg.token.is_cancelled());
}

/// Принятая авторегистрацией AD-заявка: активный пользователь + открытая заявка.
async fn seed_register_request(ctx: &AppCtx, user_id: i64) -> i64 {
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO requests (request_type, status, requested_by_user_id, description, \
                 ad_subtype, created_at_utc, updated_at_utc, version) \
                 VALUES ('ad_register', 'open', ?1, 'Иванов И.И.', 'register', \
                 1700000000, 1700000000, 1)",
                params![user_id],
            )
            .map_err(map_rusqlite)?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("seed request")
}

fn reject(request_id: i64) -> RequestTransitionPayload {
    RequestTransitionPayload::Reject {
        request_id,
        version: 1,
        notes: None,
    }
}

#[tokio::test]
async fn tx_rollback_reject_ad_register_keeps_everything() {
    let (ctx, _d) = build_ctx().await;
    let (adm, uid) = seed_pair(&ctx).await;
    let request_id = seed_register_request(&ctx, uid).await;
    exec_sql(&ctx, FAIL_REVOKE).await;
    let before = snapshot(&ctx);
    let reg = ctx.link_hub.register("dev-tx-1", uid);
    let mut rx = ctx.ws_broadcast.subscribe();

    let res = ctx
        .requests
        .transition(reject(request_id), &ident(adm, Role::Admin))
        .await;

    assert_from_trigger(res, "boom_revoke");
    assert_eq!(snapshot(&ctx), before);
    assert!(!reg.token.is_cancelled());
    assert_eq!(link_events(&mut rx), 0);
}

#[tokio::test]
async fn reject_ad_register_revokes_logins_and_hub() {
    let (ctx, _d) = build_ctx().await;
    let (adm, uid) = seed_pair(&ctx).await;
    let request_id = seed_register_request(&ctx, uid).await;
    let reg = ctx.link_hub.register("dev-tx-1", uid);

    ctx.requests
        .transition(reject(request_id), &ident(adm, Role::Admin))
        .await
        .expect("reject");

    assert_eq!(active_logins(&ctx), 0);
    assert!(reg.token.is_cancelled());
}

const OLD_NAME: &str = "Иванов И.И.";
const NEW_NAME: &str = "Иванов Иван Петрович";

fn forced_admin_service(ctx: &AppCtx) -> AuthService {
    let mut directory = MockAdDirectory::default_fixtures();
    directory.users.insert(
        "us100".to_string(),
        DirectoryFixture {
            display_name: NEW_NAME,
            role: Some(Role::Manager),
        },
    );
    let directory: Arc<dyn AdDirectory + Send + Sync> = Arc::new(directory);
    let (ws_tx, _) = tokio::sync::broadcast::channel(16);
    AuthService::new(
        ctx.writer.clone(),
        ctx.readers.clone(),
        Arc::new(SystemClock),
        Arc::new(MockAdClient::default_fixtures()),
        Arc::new(ws_tx),
        directory,
    )
    .with_admin_logins(vec!["us100".to_string()])
}

/// Три ветки принудительного админа, где роль и ФИО меняются вместе.
async fn force_admin_case(role: &'static str, is_active: bool, open_request: bool) {
    let (ctx, _d) = build_ctx().await;
    let uid = seed_user(&ctx, "us100", OLD_NAME, role).await;
    if !is_active {
        exec_sql(&ctx, "UPDATE users SET is_active = 0 WHERE login = 'us100'").await;
    }
    if open_request {
        seed_register_request(&ctx, uid).await;
    }
    let svc = forced_admin_service(&ctx);
    svc.set_ad_enabled(true, &Identity::trusted_admin())
        .await
        .expect("enable AD");

    exec_sql(
        &ctx,
        "CREATE TRIGGER fail_name BEFORE UPDATE OF full_name ON users \
         BEGIN SELECT RAISE(ABORT, 'boom_name'); END",
    )
    .await;
    let before = snapshot(&ctx);
    assert_from_trigger(svc.sso_login("us100", "us100").await, "boom_name");
    assert_eq!(snapshot(&ctx), before);

    exec_sql(&ctx, "DROP TRIGGER fail_name").await;
    let dto = svc.sso_login("us100", "us100").await.expect("login");
    assert_eq!((dto.role.as_str(), dto.is_active), ("admin", true));
    assert_eq!(dto.full_name, NEW_NAME);
}

#[tokio::test]
async fn tx_rollback_force_admin_escalate() {
    force_admin_case("employee", true, false).await;
}

#[tokio::test]
async fn tx_rollback_force_admin_activate_pending() {
    force_admin_case("employee", false, true).await;
}

#[tokio::test]
async fn tx_rollback_force_admin_revive_blocked() {
    force_admin_case("employee", false, false).await;
}

#[tokio::test]
async fn tx_rollback_record_check_keeps_version() {
    let (ctx, _d) = build_ctx().await;
    exec_sql(
        &ctx,
        "INSERT INTO link_devices (device_id, secret_hash, client_version, first_seen_utc) \
         VALUES ('dev-tx-2', x'00', '0.0.1', 1700000000); \
         CREATE TRIGGER fail_check BEFORE UPDATE OF last_check_utc ON link_devices \
         BEGIN SELECT RAISE(ABORT, 'boom_check'); END",
    )
    .await;
    let mut rx = ctx.ws_broadcast.subscribe();

    let res = ctx.link_builds.record_check("dev-tx-2", "0.0.2").await;

    assert_from_trigger(res, "boom_check");
    assert_eq!(
        rows(
            &ctx,
            "SELECT client_version||'|'||quote(last_check_utc) FROM link_devices"
        ),
        vec!["0.0.1|NULL".to_string()]
    );
    assert_eq!(link_events(&mut rx), 0);
}

#[tokio::test]
async fn tx_rollback_seed_supervisor_tasks_is_all_or_nothing() {
    let (ctx, _d) = build_ctx().await;
    exec_sql(
        &ctx,
        "DELETE FROM scheduled_tasks; \
         CREATE TRIGGER fail_seed BEFORE INSERT ON scheduled_tasks \
         WHEN NEW.name = 'log_retention' \
         BEGIN SELECT RAISE(ABORT, 'boom_seed'); END",
    )
    .await;

    let res = seed_supervisor_tasks(&ctx.writer, 1_700_000_000).await;

    assert_from_trigger(res, "boom_seed");
    assert!(rows(&ctx, "SELECT name FROM scheduled_tasks").is_empty());

    exec_sql(&ctx, "DROP TRIGGER fail_seed").await;
    seed_supervisor_tasks(&ctx.writer, 1_700_000_000)
        .await
        .expect("seed");
    assert_eq!(rows(&ctx, "SELECT name FROM scheduled_tasks").len(), 2);
}
