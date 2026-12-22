//! Парность журнала режима расследования и закрытие режима жизнью сеанса
//! (Фаза 52-40, ADM-04; D-01, D-02, D-06). Router-level, настоящий AppCtx; имена вымышленные.
//! Таймаут проверяется на подменяемых часах: реального часа тест не ждёт.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use axum::http::StatusCode;
use serde_json::{json, Value};
use time::OffsetDateTime;
use tower_sessions::session::Id;
use tower_sessions::{Session, SessionStore};

use trackly_app::context::AppCtx;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::im_moderation_service::ImModerationService;
use trackly_core::auth::Role;
use trackly_core::primitives::clock::Clock;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, seed_user};

struct TestClock(AtomicI64);

impl Clock for TestClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(self.0.load(Ordering::SeqCst)).unwrap()
    }
}

const T0: i64 = 1_800_000_000;

struct Env {
    ctx: AppCtx,
    dir: tempfile::TempDir,
    clock: Arc<TestClock>,
    admin_id: i64,
    admin_cookie: String,
}

/// Окружение с подменяемыми часами (срок 3600 с, как в бою).
async fn env() -> Env {
    let (ctx, dir) = build_ctx().await;
    let clock = Arc::new(TestClock(AtomicI64::new(T0)));
    let svc = Arc::new(ImModerationService::new_with_clock(
        ctx.writer.clone(),
        ctx.readers.clone(),
        ctx.chatmod.store.clone(),
        clock.clone(),
        3600,
    ));
    let ctx = ctx.with_chatmod(svc);
    let admin_id = seed_user(&ctx, "pairing_admin", "Иванов И.И.", "admin").await;
    let admin_cookie = cookie(&ctx, admin_id, Role::Admin).await;
    Env {
        ctx,
        dir,
        clock,
        admin_id,
        admin_cookie,
    }
}

async fn set_mode(env: &Env, cookie: &str, enabled: bool) -> Value {
    let (st, body) = post(
        &env.ctx,
        "chatmod_mode_set",
        cookie,
        json!({ "enabled": enabled }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    body
}

async fn mode_active(env: &Env, cookie: &str) -> bool {
    let (_, v) = post(&env.ctx, "chatmod_mode_get", cookie, json!({})).await;
    v["active"] == json!(true)
}

/// Журнал режима: (действие, mode_id, at_utc, причина) в порядке записи.
async fn journal(ctx: &AppCtx) -> Vec<(String, String, i64, Option<String>)> {
    ctx.writer
        .execute(|conn| {
            let mut st = conn
                .prepare(
                    "SELECT action, mode_id, at_utc, detail_json FROM im_moderation_log \
                     WHERE action IN ('mode_on','mode_off') ORDER BY id",
                )
                .map_err(map_rusqlite)?;
            let rows = st
                .query_map([], |r| {
                    let detail: Option<String> = r.get(3)?;
                    let reason = detail
                        .and_then(|d| serde_json::from_str::<Value>(&d).ok())
                        .and_then(|v| v["reason"].as_str().map(str::to_string));
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, reason))
                })
                .map_err(map_rusqlite)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_rusqlite)?;
            Ok(rows)
        })
        .await
        .unwrap()
}

/// Журнал парный: у каждого mode_on не больше одного mode_off с тем же mode_id.
fn assert_paired(rows: &[(String, String, i64, Option<String>)], expect_pairs: usize) {
    let ons: Vec<_> = rows.iter().filter(|r| r.0 == "mode_on").collect();
    let offs: Vec<_> = rows.iter().filter(|r| r.0 == "mode_off").collect();
    assert_eq!(ons.len(), expect_pairs, "{rows:?}");
    assert_eq!(offs.len(), expect_pairs, "{rows:?}");
    for on in &ons {
        assert_eq!(
            offs.iter().filter(|o| o.1 == on.1).count(),
            1,
            "ровно один mode_off на mode_id {}: {rows:?}",
            on.1
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_pairing_timeout_boundary_3599_active_3600_off_at_last_seen_plus_3600() {
    let env = env().await;
    set_mode(&env, &env.admin_cookie, true).await;
    // 3599 с: режим активен, чистильщик ничего не закрывает.
    env.clock.0.store(T0 + 3599, Ordering::SeqCst);
    assert_eq!(env.ctx.chatmod.sweep(T0 + 3599).await.unwrap(), 0);
    assert!(mode_active(&env, &env.admin_cookie).await);
    // 3600 с: закрыт записью timeout временем last_seen + 3600.
    env.clock.0.store(T0 + 3600, Ordering::SeqCst);
    assert_eq!(env.ctx.chatmod.sweep(T0 + 3600).await.unwrap(), 1);
    assert!(!mode_active(&env, &env.admin_cookie).await);
    let rows = journal(&env.ctx).await;
    assert_paired(&rows, 1);
    let off = rows.iter().find(|r| r.0 == "mode_off").unwrap();
    assert_eq!(off.3.as_deref(), Some("timeout"));
    assert_eq!(off.2, T0 + 3600, "at_utc = last_seen + 3600");
    // Повторный проход ничего не пишет.
    assert_eq!(env.ctx.chatmod.sweep(T0 + 7200).await.unwrap(), 0);
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_pairing_logout_closes_mode_once() {
    let env = env().await;
    let c = env.admin_cookie.clone();
    set_mode(&env, &c, true).await;
    let (st, _) = post(&env.ctx, "auth_logout", &c, json!({})).await;
    assert_eq!(st, StatusCode::OK);
    let rows = journal(&env.ctx).await;
    assert_paired(&rows, 1);
    assert_eq!(rows[1].3.as_deref(), Some("logout"), "{rows:?}");
    // Повторный выход и чистильщик не дописывают второй mode_off.
    post(&env.ctx, "auth_logout", &c, json!({})).await;
    env.ctx.chatmod.sweep(T0 + 100_000).await.unwrap();
    assert_paired(&journal(&env.ctx).await, 1);
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_pairing_role_loss_closes_mode() {
    let env = env().await;
    let c = env.admin_cookie.clone();
    set_mode(&env, &c, true).await;
    let id = env.admin_id;
    env.ctx
        .writer
        .execute(move |conn| {
            conn.execute("UPDATE users SET role = 'employee' WHERE id = ?1", [id])
                .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
    // Любой запрос с этой cookie проходит через refresh_session_role.
    post(&env.ctx, "auth_status", &c, json!({})).await;
    let rows = journal(&env.ctx).await;
    assert_paired(&rows, 1);
    assert_eq!(rows[1].3.as_deref(), Some("no_admin_rights"), "{rows:?}");
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_pairing_disabled_account_closes_mode() {
    let env = env().await;
    let c = env.admin_cookie.clone();
    set_mode(&env, &c, true).await;
    let id = env.admin_id;
    env.ctx
        .writer
        .execute(move |conn| {
            conn.execute("UPDATE users SET is_active = 0 WHERE id = ?1", [id])
                .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
    post(&env.ctx, "auth_status", &c, json!({})).await;
    let rows = journal(&env.ctx).await;
    assert_paired(&rows, 1);
    assert_eq!(rows[1].3.as_deref(), Some("no_admin_rights"), "{rows:?}");
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_pairing_relogin_into_same_session_closes_previous_mode() {
    let env = env().await;
    let c = env.admin_cookie.clone();
    set_mode(&env, &c, true).await;
    let id: Id = c.strip_prefix("id=").unwrap().parse().expect("session id");
    let store = Arc::new(RusqliteSessionStore::new(
        env.ctx.writer.clone(),
        env.ctx.readers.clone(),
    ));
    let session = Session::new(Some(id), store, None);
    let user = env.ctx.auth.get_user_by_id(env.admin_id).await.unwrap();
    trackly_app::http::auth::establish_session(
        &env.ctx,
        &session,
        &user,
        tower_sessions::Expiry::OnSessionEnd,
        None,
    )
    .await
    .expect("establish_session");
    let rows = journal(&env.ctx).await;
    assert_paired(&rows, 1);
    assert_eq!(rows[1].3.as_deref(), Some("logout"), "{rows:?}");
    assert_ne!(session.id(), Some(id), "после входа идентификатор новый");
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_pairing_restart_gets_mode_off_restart_and_desktop_too() {
    let env = env().await;
    set_mode(&env, &env.admin_cookie, true).await;
    // Десктопный ключ тоже живёт только до закрытия приложения (D-02).
    let desktop = env
        .ctx
        .chatmod
        .mode_enable(
            &trackly_core::auth::Identity {
                user_id: Some(env.admin_id),
                role: Role::Admin,
            },
            trackly_app::services::im_moderation_service::ModKey::Desktop,
        )
        .await
        .unwrap();
    assert!(!desktop.mode_id.is_empty());
    assert_eq!(journal(&env.ctx).await.len(), 2);

    // «Перезапуск»: новый AppCtx на той же БД; режимов первого процесса в его реестре нет.
    let paths = trackly_infra::Paths::resolve_for_exe_dir(env.dir.path().to_path_buf()).unwrap();
    let (_nb, guard) = tracing_appender::non_blocking(std::io::sink());
    let ctx2 = AppCtx::build(paths, trackly_infra::AppConfig::default(), guard)
        .await
        .unwrap();
    let rows = journal(&ctx2).await;
    assert_paired(&rows, 2);
    for off in rows.iter().filter(|r| r.0 == "mode_off") {
        assert_eq!(off.3.as_deref(), Some("restart"), "{rows:?}");
    }
    // Повторный запуск уже ничего не дописывает.
    assert_eq!(ctx2.chatmod.restore_unpaired().await.unwrap(), 0);
    assert_paired(&journal(&ctx2).await, 2);
    ctx2.shutdown.cancel();
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_pairing_mode_is_never_written_into_session_data() {
    let env = env().await;
    let c = env.admin_cookie.clone();
    set_mode(&env, &c, true).await;
    post(&env.ctx, "chatmod_mode_get", &c, json!({})).await;
    let id: Id = c.strip_prefix("id=").unwrap().parse().unwrap();
    let store = RusqliteSessionStore::new(env.ctx.writer.clone(), env.ctx.readers.clone());
    let rec = store.load(&id).await.unwrap().expect("запись сеанса");
    let keys: Vec<_> = rec.data.keys().cloned().collect();
    assert!(
        keys.iter().all(|k| !k.to_lowercase().contains("mod")),
        "T-52-40-04: режим только в памяти, в сеансе: {keys:?}"
    );
    env.ctx.shutdown.cancel();
}
