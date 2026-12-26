//! CR-01, эшелон 2 (Phase 47-12, D-10): каждый caller-метод ImService
//! отказывает отключённому/удалённому вызывающему при ПРЯМОМ вызове сервиса.
//! Имена вымышленные.

mod im_support;
use im_support::{build_ctx, count_messages, ident, seed_room, seed_user};
use trackly_app::context::AppCtx;
use trackly_app::dto::auth::UserPatch;
use trackly_app::dto::im::{ImSendRequestDto, ImSyncRequestDto};
use trackly_core::auth::{Identity, Role};
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;

fn admin() -> Identity {
    Identity {
        user_id: None,
        role: Role::Admin,
    }
}

async fn disable(ctx: &AppCtx, id: i64) {
    let v = ctx.auth.get_user_by_id(id).await.unwrap().version;
    ctx.auth
        .update_user(
            id,
            v,
            UserPatch {
                full_name: None,
                role: None,
                email: None,
                is_active: Some(false),
                password: None,
            },
            &admin(),
        )
        .await
        .expect("disable");
}

async fn soft_delete(ctx: &AppCtx, id: i64) {
    let v = ctx.auth.get_user_by_id(id).await.unwrap().version;
    ctx.auth.delete_user(id, v, &admin()).await.expect("delete");
}

/// (сообщения, участники, закрепления, беседы): должно совпасть до и после отказа.
async fn snapshot(ctx: &AppCtx) -> (i64, i64, i64, i64) {
    ctx.writer
        .execute(|conn| {
            let q = |sql: &str| -> Result<i64, AppError> {
                conn.query_row(sql, [], |r| r.get(0)).map_err(map_rusqlite)
            };
            Ok((
                q("SELECT COUNT(*) FROM im_messages")?,
                q("SELECT COUNT(*) FROM im_members")?,
                q("SELECT COUNT(*) FROM im_pins")?,
                q("SELECT COUNT(*) FROM im_conversations")?,
            ))
        })
        .await
        .unwrap()
}

fn is_unauth<T>(r: Result<T, AppError>) -> bool {
    matches!(r, Err(AppError::Unauthorized))
}

/// Прогоняет все 13 caller-методов от имени `who`; возвращает имена не отказавших.
async fn run_all(ctx: &AppCtx, who: &Identity, conv: i64, other: i64) -> Vec<&'static str> {
    let mut bad = Vec::new();
    macro_rules! chk {
        ($name:expr, $e:expr) => {
            if !is_unauth($e.await.map(|_| ())) {
                bad.push($name);
            }
        };
    }
    chk!("send", ctx.im.send(who, conv, "c-1", "текст"));
    chk!(
        "send_request",
        ctx.im.send_request(
            who,
            &ImSendRequestDto {
                conversation_id: conv,
                client_msg_id: "c-2".into(),
                text: Some("текст".into()),
                doc: None,
                reply_to_id: None,
            },
        )
    );
    chk!("people_search", ctx.im.people_search(who, "", None));
    chk!("open_dialog", ctx.im.open_dialog(who, other));
    chk!(
        "room_create",
        ctx.im.room_create(who, "Комната", &[other], false)
    );
    chk!("members_add", ctx.im.members_add(who, conv, &[other]));
    chk!("member_remove", ctx.im.member_remove(who, conv, other));
    chk!("leave", ctx.im.leave(who, conv));
    chk!("transfer_author", ctx.im.transfer_author(who, conv, other));
    chk!("members_list", ctx.im.members_list(who, conv));
    chk!("pin", ctx.im.pin(who, conv, true));
    chk!("list", ctx.im.list(who));
    chk!(
        "sync",
        ctx.im.sync(
            who,
            &ImSyncRequestDto {
                cursors: vec![],
                limit: None,
                conversation_ids: None,
            },
        )
    );
    bad
}

#[tokio::test]
async fn disabled_caller_is_unauthorized_everywhere_and_changes_nothing() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ivanov", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "petrov", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, a, "Комната", &[b]).await;
    disable(&ctx, a).await;
    let before = snapshot(&ctx).await;
    let bad = run_all(&ctx, &ident(a, Role::Employee), conv, b).await;
    assert!(bad.is_empty(), "не отказали: {bad:?}");
    assert_eq!(before, snapshot(&ctx).await);
}

#[tokio::test]
async fn deleted_caller_is_unauthorized_everywhere_and_changes_nothing() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ivanov", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "petrov", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, a, "Комната", &[b]).await;
    soft_delete(&ctx, a).await;
    let before = snapshot(&ctx).await;
    let bad = run_all(&ctx, &ident(a, Role::Employee), conv, b).await;
    assert!(bad.is_empty(), "не отказали: {bad:?}");
    assert_eq!(before, snapshot(&ctx).await);
}

#[tokio::test]
async fn active_caller_writes_to_dialog_with_disabled_peer_is_forbidden() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ivanov", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "petrov", "Петров П.П.", "employee").await;
    let dlg = ctx
        .im
        .open_dialog(&ident(a, Role::Employee), b)
        .await
        .unwrap();
    disable(&ctx, b).await;
    let before = count_messages(&ctx, dlg.id).await;
    let r = ctx
        .im
        .send(&ident(a, Role::Employee), dlg.id, "c-1", "привет")
        .await;
    assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
    assert_eq!(before, count_messages(&ctx, dlg.id).await);
}

#[tokio::test]
async fn in04_open_existing_dialog_with_disabled_peer_returns_it_read_only() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ivanov", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "petrov", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "sidorova", "Сидорова А.В.", "employee").await;
    let who = ident(a, Role::Employee);
    let dlg = ctx.im.open_dialog(&who, b).await.unwrap();
    disable(&ctx, b).await;
    disable(&ctx, c).await;
    let again = ctx.im.open_dialog(&who, b).await.expect("existing dialog");
    assert_eq!(again.id, dlg.id);
    assert!(again.read_only);
    assert_eq!(again.read_only_reason.as_deref(), Some("peer_disabled"));
    let r = ctx.im.open_dialog(&who, c).await;
    assert!(matches!(r, Err(AppError::NotFound { .. })), "{r:?}");
}
