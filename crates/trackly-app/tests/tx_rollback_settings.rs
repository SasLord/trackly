//! DBT-02 (Phase 53, план 02): многошаговые записи настроек атомарны.
//!
//! Сбой посередине воспроизводится триггером SQLite на ВТОРОМ по порядку
//! записи ключе (приём из `groups_move.rs`): ошибка обязана происходить от
//! триггера, а снимок значений после неё — совпадать со снимком до.
//! Все данные вымышленные.

use std::sync::Arc;

use tower_sessions::Session;
use trackly_app::context::AppCtx;
use trackly_app::dto::reports::BackupConfigPatch;
use trackly_app::http::auth::{build_settings_set_ad, SessionIdentity, SetAdPayload};
use trackly_app::http::settings::{build_settings_set_network, NetworkPatch};
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::tauri_cmds::auth::{
    build_settings_set_ad_tauri, build_settings_set_network_tauri,
};
use trackly_core::auth::Identity;
use trackly_infra::error_conversions::map_rusqlite;

async fn make_test_ctx() -> (AppCtx, tempfile::TempDir) {
    let dir = tempfile::TempDir::new().expect("tempdir");
    let paths =
        trackly_infra::Paths::resolve_for_exe_dir(dir.path().to_path_buf()).expect("resolve paths");
    let config = trackly_infra::AppConfig::default();
    let log_guard = trackly_app::logging::init(&paths, &config)
        .or_else(|_| {
            let (_nb, guard) = tracing_appender::non_blocking(std::io::sink());
            Ok::<_, anyhow::Error>(guard)
        })
        .expect("log guard");
    let ctx = AppCtx::build(paths, config, log_guard)
        .await
        .expect("build ctx");
    (ctx, dir)
}

async fn admin_session(ctx: &AppCtx) -> Session {
    let store = Arc::new(RusqliteSessionStore::new(
        ctx.writer.clone(),
        ctx.readers.clone(),
    ));
    let session = Session::new(None, store, None);
    session
        .insert(
            "identity",
            SessionIdentity {
                user_id: None,
                role: "admin".to_string(),
            },
        )
        .await
        .expect("insert identity");
    session
}

async fn exec_sql(ctx: &AppCtx, sql: &'static str) {
    ctx.writer
        .execute(move |conn| conn.execute_batch(sql).map_err(map_rusqlite))
        .await
        .expect("exec sql");
}

/// Значения ключей `app_settings` в порядке перечисления (None — строки нет).
fn settings(ctx: &AppCtx, keys: &[&str]) -> Vec<Option<String>> {
    let conn = ctx.readers.acquire();
    keys.iter()
        .map(|key| {
            conn.query_row(
                "SELECT value FROM app_settings WHERE key = ?1",
                [key],
                |r| r.get::<_, String>(0),
            )
            .ok()
        })
        .collect()
}

fn some(values: &[&str]) -> Vec<Option<String>> {
    values.iter().map(|v| Some((*v).to_string())).collect()
}

fn assert_from_trigger<T: std::fmt::Debug>(
    res: Result<T, trackly_core::error::AppError>,
    marker: &str,
) {
    let err = res.expect_err("сбой триггера должен вернуть ошибку");
    assert!(
        format!("{err:?}").contains(marker),
        "ошибка должна быть от триггера, а не от иной причины: {err:?}"
    );
}

// ---------------------------------------------------------------------------
// Сеть
// ---------------------------------------------------------------------------

const NETWORK_KEYS: [&str; 3] = ["server_host", "server_port", "server_cert_path"];

fn network_patch(host: &str, port: i64, cert_path: &str) -> NetworkPatch {
    NetworkPatch {
        host: host.to_string(),
        port,
        cert_path: cert_path.to_string(),
    }
}

/// Upsert идёт через `BEFORE INSERT` и при существующей строке, поэтому
/// одного триггера на вставку достаточно для обоих случаев.
const FAIL_PORT: &str = "CREATE TRIGGER fail_port BEFORE INSERT ON app_settings \
     WHEN NEW.key = 'server_port' BEGIN SELECT RAISE(ABORT, 'boom-port'); END;";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn network_tauri_saves_all_keys() {
    let (ctx, _dir) = make_test_ctx().await;
    build_settings_set_network_tauri(&ctx, network_patch("192.0.2.10", 8443, "a.pem"))
        .await
        .expect("save");
    assert_eq!(
        settings(&ctx, &NETWORK_KEYS),
        some(&["192.0.2.10", "8443", "a.pem"])
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn network_http_saves_all_keys() {
    let (ctx, _dir) = make_test_ctx().await;
    let session = admin_session(&ctx).await;
    build_settings_set_network(&ctx, &session, network_patch("192.0.2.11", 9443, "b.pem"))
        .await
        .expect("save");
    assert_eq!(
        settings(&ctx, &NETWORK_KEYS),
        some(&["192.0.2.11", "9443", "b.pem"])
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn network_tauri_failure_on_second_key_rolls_back_first() {
    let (ctx, _dir) = make_test_ctx().await;
    build_settings_set_network_tauri(&ctx, network_patch("192.0.2.10", 8443, "a.pem"))
        .await
        .expect("seed");
    let before = settings(&ctx, &NETWORK_KEYS);
    exec_sql(&ctx, FAIL_PORT).await;

    let res =
        build_settings_set_network_tauri(&ctx, network_patch("192.0.2.20", 9000, "c.pem")).await;
    assert_from_trigger(res, "boom-port");
    assert_eq!(settings(&ctx, &NETWORK_KEYS), before);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn network_http_failure_on_second_key_rolls_back_first() {
    let (ctx, _dir) = make_test_ctx().await;
    let session = admin_session(&ctx).await;
    build_settings_set_network(&ctx, &session, network_patch("192.0.2.11", 9443, "b.pem"))
        .await
        .expect("seed");
    let before = settings(&ctx, &NETWORK_KEYS);
    exec_sql(
        &ctx,
        "CREATE TRIGGER fail_port BEFORE INSERT ON app_settings \
         WHEN NEW.key = 'server_port' BEGIN SELECT RAISE(ABORT, 'boom-http-port'); END;",
    )
    .await;

    let res =
        build_settings_set_network(&ctx, &session, network_patch("192.0.2.21", 9001, "d.pem"))
            .await;
    assert_from_trigger(res, "boom-http-port");
    assert_eq!(settings(&ctx, &NETWORK_KEYS), before);
}

// ---------------------------------------------------------------------------
// Настройки AD
// ---------------------------------------------------------------------------

const AD_KEYS: [&str; 3] = ["ad_enabled", "ad_auto_accept", "ad_sso_enabled"];

fn ad_payload(enabled: bool, auto_accept: bool, sso_enabled: bool) -> SetAdPayload {
    SetAdPayload {
        enabled,
        auto_accept,
        sso_enabled,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ad_both_transports_save_all_keys() {
    let (ctx, _dir) = make_test_ctx().await;
    build_settings_set_ad_tauri(&ctx, ad_payload(true, false, true))
        .await
        .expect("save tauri");
    assert_eq!(settings(&ctx, &AD_KEYS), some(&["1", "0", "1"]));

    let session = admin_session(&ctx).await;
    build_settings_set_ad(&ctx, &session, ad_payload(false, true, false))
        .await
        .expect("save http");
    assert_eq!(settings(&ctx, &AD_KEYS), some(&["0", "1", "0"]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ad_tauri_failure_on_second_key_rolls_back_first() {
    let (ctx, _dir) = make_test_ctx().await;
    build_settings_set_ad_tauri(&ctx, ad_payload(false, false, false))
        .await
        .expect("seed");
    let before = settings(&ctx, &AD_KEYS);
    exec_sql(
        &ctx,
        "CREATE TRIGGER fail_ad BEFORE INSERT ON app_settings \
         WHEN NEW.key = 'ad_auto_accept' BEGIN SELECT RAISE(ABORT, 'boom-ad'); END;",
    )
    .await;

    let res = build_settings_set_ad_tauri(&ctx, ad_payload(true, true, true)).await;
    assert_from_trigger(res, "boom-ad");
    assert_eq!(settings(&ctx, &AD_KEYS), before);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ad_http_failure_on_third_key_rolls_back_first_two() {
    let (ctx, _dir) = make_test_ctx().await;
    let session = admin_session(&ctx).await;
    build_settings_set_ad(&ctx, &session, ad_payload(false, false, false))
        .await
        .expect("seed");
    let before = settings(&ctx, &AD_KEYS);
    exec_sql(
        &ctx,
        "CREATE TRIGGER fail_sso BEFORE INSERT ON app_settings \
         WHEN NEW.key = 'ad_sso_enabled' BEGIN SELECT RAISE(ABORT, 'boom-sso'); END;",
    )
    .await;

    let res = build_settings_set_ad(&ctx, &session, ad_payload(true, true, true)).await;
    assert_from_trigger(res, "boom-sso");
    assert_eq!(settings(&ctx, &AD_KEYS), before);
}

// ---------------------------------------------------------------------------
// Настройки бэкапа
// ---------------------------------------------------------------------------

const BACKUP_KEYS: [&str; 3] = ["backup_folder", "backup_schedule", "backup_retention"];

fn backup_patch(folder: &str, schedule: &str, retention: i64) -> BackupConfigPatch {
    BackupConfigPatch {
        backup_folder: Some(folder.to_string()),
        schedule: Some(schedule.to_string()),
        retention: Some(retention),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn backup_config_saves_all_keys() {
    let (ctx, _dir) = make_test_ctx().await;
    ctx.backup
        .set_config(
            &Identity::trusted_admin(),
            backup_patch("backups-a", "daily", 5),
        )
        .await
        .expect("save");
    assert_eq!(
        settings(&ctx, &BACKUP_KEYS),
        some(&["backups-a", "daily", "5"])
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn backup_config_failure_on_second_key_rolls_back_first() {
    let (ctx, _dir) = make_test_ctx().await;
    let admin = Identity::trusted_admin();
    ctx.backup
        .set_config(&admin, backup_patch("backups-a", "daily", 5))
        .await
        .expect("seed");
    let before = settings(&ctx, &BACKUP_KEYS);
    exec_sql(
        &ctx,
        "CREATE TRIGGER fail_schedule BEFORE INSERT ON app_settings \
         WHEN NEW.key = 'backup_schedule' BEGIN SELECT RAISE(ABORT, 'boom-backup'); END;",
    )
    .await;

    let res = ctx
        .backup
        .set_config(&admin, backup_patch("backups-b", "weekly", 9))
        .await;
    assert_from_trigger(res, "boom-backup");
    assert_eq!(settings(&ctx, &BACKUP_KEYS), before);
}

// ---------------------------------------------------------------------------
// Миграция реквизитов из org.json
// ---------------------------------------------------------------------------

fn write_org_files(dir: &std::path::Path) {
    std::fs::write(
        dir.join("org.json"),
        r#"{"name":"Организация-заглушка","inn":"","kpp":"","address":"Адрес-заглушка","logo_path":"logo.png"}"#,
    )
    .expect("write org.json");
    std::fs::write(dir.join("logo.png"), [0x89, b'P', b'N', b'G']).expect("write logo");
}

/// (org_name, address, есть ли логотип)
fn org_row(ctx: &AppCtx) -> (String, String, bool) {
    let conn = ctx.readers.acquire();
    conn.query_row(
        "SELECT org_name, COALESCE(address, ''), logo_blob IS NOT NULL \
         FROM org_settings WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .expect("org row")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn org_migration_saves_fields_and_logo_then_renames() {
    let (ctx, dir) = make_test_ctx().await;
    write_org_files(dir.path());

    ctx.org_db.migrate_from_org_json().await;

    assert_eq!(
        org_row(&ctx),
        (
            "Организация-заглушка".to_string(),
            "Адрес-заглушка".to_string(),
            true
        )
    );
    assert!(!dir.path().join("org.json").exists());
    assert!(dir.path().join("org.json.migrated").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn org_migration_failure_on_second_update_rolls_back_first() {
    let (ctx, dir) = make_test_ctx().await;
    write_org_files(dir.path());
    let before = org_row(&ctx);
    exec_sql(
        &ctx,
        "CREATE TRIGGER fail_logo BEFORE UPDATE OF logo_blob ON org_settings \
         BEGIN SELECT RAISE(ABORT, 'boom-logo'); END;",
    )
    .await;

    // Метод ничего не возвращает (ошибка уходит в warn-лог), поэтому проверяется
    // только состояние: строка БД и непереименованный файл.
    ctx.org_db.migrate_from_org_json().await;

    assert_eq!(org_row(&ctx), before);
    assert!(dir.path().join("org.json").exists());
    assert!(!dir.path().join("org.json.migrated").exists());

    // Проба невакуумности: без триггера та же фикстура мигрирует.
    exec_sql(&ctx, "DROP TRIGGER fail_logo;").await;
    ctx.org_db.migrate_from_org_json().await;
    assert!(org_row(&ctx).2, "без триггера логотип записывается");
    assert!(dir.path().join("org.json.migrated").exists());
}
