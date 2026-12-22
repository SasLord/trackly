//! Десктопный путь модерации чата (Фаза 52-18, ADM-03..06; D-02, D-17): ключ
//! `ModKey::Desktop`, подпись канала «Администратор (десктоп)», отказ без `user_id`,
//! изоляция от браузерной сессии, рестарт. Хелперы `build_chatmod_*` - ровно то, что
//! зовут Tauri-команды. Данные вымышленные.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use time::OffsetDateTime;

use trackly_app::context::AppCtx;
use trackly_app::dto::chat_moderation::{
    MessageRefDto, ModConversationsListRequestDto, ModLogListRequestDto, ModLogRowDto,
    ModeSetRequestDto,
};
use trackly_app::services::im_moderation_service::{ImModerationService, ModKey};
use trackly_app::tauri_cmds::chat_moderation as cm;
use trackly_app::tauri_cmds::users::resolve_tauri_identity;
use trackly_core::auth::{Identity, Role};
use trackly_core::error::AppError;
use trackly_core::primitives::clock::Clock;

mod chatmod_support;
mod im_support;
use chatmod_support::*;
use im_support::http::post;
use im_support::{build_ctx, cookie, seed_room, seed_user};

const DESKTOP_LABEL: &str = "Администратор (десктоп)";

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

struct TestClock(AtomicI64);

impl Clock for TestClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(self.0.load(Ordering::SeqCst)).unwrap()
    }
}

async fn log_rows_dto(ctx: &AppCtx, who: &Identity) -> Vec<ModLogRowDto> {
    cm::build_chatmod_log_list(ctx, who, ModLogListRequestDto::default())
        .await
        .expect("log_list")
        .rows
}

async fn desktop_mode_set(ctx: &AppCtx, who: &Identity, enabled: bool) -> Value {
    let st = cm::build_chatmod_mode_set(ctx, who, ModKey::Desktop, ModeSetRequestDto { enabled })
        .await
        .expect("mode_set");
    serde_json::to_value(st).unwrap()
}

/// Журнал режима: (действие, причина) в порядке записи.
async fn mode_journal(ctx: &AppCtx) -> Vec<(String, Option<String>)> {
    use trackly_infra::error_conversions::map_rusqlite;
    ctx.writer
        .execute(|conn| {
            let mut st = conn
                .prepare(
                    "SELECT action, detail_json FROM im_moderation_log \
                     WHERE action IN ('mode_on','mode_off') ORDER BY id",
                )
                .map_err(map_rusqlite)?;
            let rows = st
                .query_map([], |r| {
                    let detail: Option<String> = r.get(1)?;
                    let reason = detail
                        .and_then(|d| serde_json::from_str::<Value>(&d).ok())
                        .and_then(|v| v["reason"].as_str().map(str::to_string));
                    Ok((r.get(0)?, reason))
                })
                .map_err(map_rusqlite)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_rusqlite)?;
            Ok(rows)
        })
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_desktop_mode_is_isolated_from_browser_session_and_signed_by_channel() {
    timed!(async {
        let w = world().await;
        // Блокировка десктопа выключена: действует системный «Администратор».
        let who = resolve_tauri_identity(&w.ctx).await.unwrap();
        assert!(who.user_id.is_some());
        assert_ne!(who.user_id, Some(w.admin));

        let st = desktop_mode_set(&w.ctx, &who, true).await;
        assert_eq!(st["active"], json!(true), "{st}");
        assert_eq!(st["via"], json!("desktop"), "{st}");

        // Браузерная сессия настоящего администратора режима не видит...
        let (_, b) = post(&w.ctx, "chatmod_mode_get", &w.ck_admin, json!({})).await;
        assert_eq!(b["active"], json!(false), "{b}");
        // ...а включённый в браузере режим не появляется у десктопа и обратно.
        mode_on(&w).await;
        let st = cm::build_chatmod_mode_set(
            &w.ctx,
            &who,
            ModKey::Desktop,
            ModeSetRequestDto { enabled: false },
        )
        .await
        .unwrap();
        assert!(!st.active);
        let (_, b) = post(&w.ctx, "chatmod_mode_get", &w.ck_admin, json!({})).await;
        assert_eq!(b["active"], json!(true), "{b}");

        // Подпись канала: у записи десктопа - «Администратор (десктоп)».
        let rows = log_rows_dto(&w.ctx, &who).await;
        let on_desktop = rows
            .iter()
            .find(|r| r.action == "mode_on" && r.via == "desktop")
            .expect("mode_on десктопа");
        assert_eq!(on_desktop.actor_label, DESKTOP_LABEL);
        let on_browser = rows
            .iter()
            .find(|r| r.action == "mode_on" && r.via == "browser")
            .expect("mode_on браузера");
        assert_ne!(on_browser.actor_label, DESKTOP_LABEL);
        w.ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_desktop_signature_by_channel_when_lock_on_and_single_real_admin() {
    timed!(async {
        let w = world().await;
        let real = Identity {
            user_id: Some(w.admin),
            role: Role::Admin,
        };
        // Блокировка ON и ровно один настоящий администратор: десктоп действует от него.
        w.ctx
            .auth
            .set_desktop_lock_enabled(true, &real)
            .await
            .unwrap();
        let who = resolve_tauri_identity(&w.ctx).await.unwrap();
        assert_eq!(who.user_id, Some(w.admin), "identity - единственный админ");

        desktop_mode_set(&w.ctx, &who, true).await;
        // Тот же человек включает режим и в браузере: подпись зависит от канала, не от лица.
        mode_on(&w).await;

        let rows = log_rows_dto(&w.ctx, &who).await;
        let d = rows
            .iter()
            .find(|r| r.action == "mode_on" && r.via == "desktop")
            .expect("mode_on десктопа");
        let b = rows
            .iter()
            .find(|r| r.action == "mode_on" && r.via == "browser")
            .expect("mode_on браузера");
        assert_eq!(d.actor_user_id, w.admin);
        assert_eq!(b.actor_user_id, w.admin);
        assert_eq!(d.actor_label, DESKTOP_LABEL);
        assert_eq!(b.actor_label, "Иванов И.И.");
        w.ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_desktop_identity_without_user_id_is_forbidden() {
    timed!(async {
        let w = world().await;
        let anon = Identity {
            user_id: None,
            role: Role::Admin,
        };
        let r = cm::build_chatmod_mode_get(&w.ctx, &anon, ModKey::Desktop).await;
        assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
        let r = cm::build_chatmod_mode_set(
            &w.ctx,
            &anon,
            ModKey::Desktop,
            ModeSetRequestDto { enabled: true },
        )
        .await;
        assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
        let r = cm::build_chatmod_log_list(&w.ctx, &anon, ModLogListRequestDto::default()).await;
        assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
        assert!(mode_journal(&w.ctx).await.is_empty());
        w.ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_desktop_reads_foreign_conversation_and_deletes_foreign_message() {
    timed!(async {
        let w = world().await;
        let who = resolve_tauri_identity(&w.ctx).await.unwrap();
        let m = send(
            &w,
            &w.ck_author,
            w.conv,
            "d-0001",
            "рабочее сообщение",
            None,
        )
        .await;
        let mid = m["id"].as_i64().unwrap();
        let msg = |id| MessageRefDto {
            conversation_id: w.conv,
            message_id: id,
        };

        // Без режима десктопа чтение чужой беседы закрыто.
        let r = cm::build_chatmod_message_info(&w.ctx, &who, ModKey::Desktop, msg(mid)).await;
        assert!(matches!(r, Err(AppError::InvestigationOff)), "{r:?}");

        desktop_mode_set(&w.ctx, &who, true).await;
        let info = cm::build_chatmod_message_info(&w.ctx, &who, ModKey::Desktop, msg(mid))
            .await
            .expect("message_info");
        assert_eq!(info.message_id, mid);

        // Удаление чужого сообщения тем же сервисом, канал desktop.
        cm::build_chatmod_message_delete(&w.ctx, &who, ModKey::Desktop, msg(mid))
            .await
            .expect("message_delete");
        let by = sql_i64(
            &w,
            "SELECT deleted_by_user_id FROM im_messages WHERE id = ?1",
            vec![mid],
        )
        .await;
        assert_eq!(Some(by), who.user_id);
        let rows = log_rows(&w, "message_delete").await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].2, "desktop");
        w.ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_desktop_mode_closed_with_restart_on_new_process() {
    timed!(async {
        let w = world().await;
        let who = resolve_tauri_identity(&w.ctx).await.unwrap();
        desktop_mode_set(&w.ctx, &who, true).await;
        assert_eq!(mode_journal(&w.ctx).await.len(), 1);

        // «Перезапуск»: новый AppCtx на той же БД. Режим десктопа живёт до закрытия приложения.
        let paths = trackly_infra::Paths::resolve_for_exe_dir(w._dir.path().to_path_buf()).unwrap();
        let (_nb, guard) = tracing_appender::non_blocking(std::io::sink());
        let ctx2 = AppCtx::build(paths, trackly_infra::AppConfig::default(), guard)
            .await
            .unwrap();
        let journal = mode_journal(&ctx2).await;
        assert_eq!(journal.len(), 2, "{journal:?}");
        assert_eq!(journal[1].0, "mode_off");
        assert_eq!(journal[1].1.as_deref(), Some("restart"), "{journal:?}");
        let who2 = resolve_tauri_identity(&ctx2).await.unwrap();
        let st = cm::build_chatmod_mode_get(&ctx2, &who2, ModKey::Desktop)
            .await
            .unwrap();
        assert!(!st.active);
        ctx2.shutdown.cancel();
        w.ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_desktop_conversations_list_needs_mode_and_does_not_touch_or_log() {
    timed!(async {
        const T0: i64 = 1_800_000_000;
        let (ctx, _dir) = build_ctx().await;
        let clock = Arc::new(TestClock(AtomicI64::new(T0)));
        let svc = Arc::new(ImModerationService::new_with_clock(
            ctx.writer.clone(),
            ctx.readers.clone(),
            ctx.chatmod.store.clone(),
            clock.clone(),
            3600,
        ));
        let ctx = ctx.with_chatmod(svc);
        let admin = seed_user(&ctx, "dk_admin", "Иванов И.И.", "admin").await;
        let author = seed_user(&ctx, "dk_author", "Петров П.П.", "employee").await;
        let peer = seed_user(&ctx, "dk_peer", "Сидорова А.В.", "employee").await;
        seed_room(&ctx, author, "Отдел снабжения", &[peer]).await;
        let _ = cookie(&ctx, admin, Role::Admin).await;
        let who = resolve_tauri_identity(&ctx).await.unwrap();

        let req = || ModConversationsListRequestDto::default();
        let r = cm::build_chatmod_conversations_list(&ctx, &who, ModKey::Desktop, req()).await;
        assert!(matches!(r, Err(AppError::InvestigationOff)), "{r:?}");

        desktop_mode_set(&ctx, &who, true).await;
        let log_before = log_rows_dto(&ctx, &who).await.len();
        let exp_before = cm::build_chatmod_mode_get(&ctx, &who, ModKey::Desktop)
            .await
            .unwrap()
            .expires_at_utc;

        clock.0.store(T0 + 100, Ordering::SeqCst);
        let list = cm::build_chatmod_conversations_list(&ctx, &who, ModKey::Desktop, req())
            .await
            .expect("список в режиме");
        assert!(list.total >= 1, "{list:?}");

        let exp_after = cm::build_chatmod_mode_get(&ctx, &who, ModKey::Desktop)
            .await
            .unwrap()
            .expires_at_utc;
        assert_eq!(exp_before, exp_after, "список не продлевает срок");
        assert_eq!(
            log_rows_dto(&ctx, &who).await.len(),
            log_before,
            "и не пишет журнал"
        );
        ctx.shutdown.cancel();
    })
}

/// Раздел «Чат» в десктопе остаётся скрытым (CHT-11): команды модерации не входят в набор
/// сотрудника (фикстура гейта check-chat-section / check-employee-api), десктоп-команды
/// модерации сотрудниками не вызываются.
#[test]
fn chatmod_desktop_commands_stay_out_of_employee_set_cht11() {
    let fixture = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ui/scripts/fixtures/employee-allowed-commands.json"),
    )
    .expect("фикстура набора сотрудника");
    assert!(
        !fixture.contains("chatmod_"),
        "chatmod_* не должны попадать в набор команд сотрудника"
    );
}
