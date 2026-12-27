//! Единый вычислитель «только чтение» и права на запись (Phase 47-08, CHT-12, D-05, D-10, D-11).
//! Состояния «архив» и «отключён» создаются прямыми UPDATE: каскад отключения проверяет
//! план 47-07, здесь изолируется вычислитель. Имена вымышленные.

mod im_support;
use im_support::{build_ctx, count_messages, ident, seed_room, seed_user};
use serde_json::json;
use trackly_app::context::AppCtx;
use trackly_app::dto::im::{ImSendRequestDto, ImSyncRequestDto};
use trackly_core::auth::Role;
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;

fn req(conv: i64, id: &str, text: &str) -> ImSendRequestDto {
    ImSendRequestDto {
        conversation_id: conv,
        client_msg_id: id.to_string(),
        text: Some(text.to_string()),
        doc: None,
        reply_to_id: None,
    }
}

fn doc_req(conv: i64, id: &str, content: serde_json::Value) -> ImSendRequestDto {
    let raw =
        json!({"v":1,"doc":{"type":"doc","content":[{"type":"paragraph","content":content}]}})
            .to_string();
    ImSendRequestDto {
        conversation_id: conv,
        client_msg_id: id.to_string(),
        text: None,
        doc: Some(raw),
        reply_to_id: None,
    }
}

fn mention_user(uid: i64) -> serde_json::Value {
    json!([{"type":"mention","attrs":{"kind":"user","userId":uid,"label":"Иванов И.И."}}])
}

fn mention_all() -> serde_json::Value {
    json!([{"type":"mention","attrs":{"kind":"all","label":"все"}}])
}

async fn exec(ctx: &AppCtx, sql: &'static str, id: i64) {
    ctx.writer
        .execute(move |conn| {
            conn.execute(sql, [id]).map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
}

async fn reason_of(ctx: &AppCtx, who: i64, role: Role, conv: i64) -> (bool, Option<String>) {
    let l = ctx.im.list(&ident(who, role)).await.unwrap();
    let c = l.conversations.iter().find(|c| c.id == conv).unwrap();
    (c.read_only, c.read_only_reason.clone())
}

#[tokio::test]
async fn archived_room_rejects_send_and_lists_reason() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ro_a1", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "ro_b1", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, a, "Архивная", &[b]).await;
    ctx.im
        .send_request(&ident(a, Role::Employee), &req(conv, "ok1", "до архива"))
        .await
        .unwrap();
    exec(
        &ctx,
        "UPDATE im_conversations SET archived_at_utc = 1700000100 WHERE id = ?1",
        conv,
    )
    .await;
    let n = count_messages(&ctx, conv).await;
    let r = ctx
        .im
        .send_request(&ident(a, Role::Employee), &req(conv, "no1", "после"))
        .await;
    assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
    assert_eq!(count_messages(&ctx, conv).await, n);
    let (ro, why) = reason_of(&ctx, a, Role::Employee, conv).await;
    assert!(ro);
    assert_eq!(why.as_deref(), Some("archived"));
    let c = ctx
        .im
        .list(&ident(a, Role::Employee))
        .await
        .unwrap()
        .conversations
        .into_iter()
        .find(|c| c.id == conv)
        .unwrap();
    assert!(c.archived);
}

#[tokio::test]
async fn dialog_with_disabled_peer_is_read_only_both_ways_and_recovers() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ro_a2", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "ro_b2", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "dialog", None, &[b])
        .await
        .unwrap();
    exec(&ctx, "UPDATE users SET is_active = 0 WHERE id = ?1", b).await;
    for (i, who) in [a, b].into_iter().enumerate() {
        let r = ctx
            .im
            .send_request(
                &ident(who, Role::Employee),
                &req(conv, &format!("d{i}"), "т"),
            )
            .await;
        // Активный `a` пишет собеседнику-отключённому: 403 (CHT-12, D-10).
        // Отключённый `b` как ВЫЗЫВАЮЩИЙ: 401, сессия отозвана (CR-01, 47-12).
        if who == a {
            assert!(matches!(r, Err(AppError::Forbidden)), "{who}: {r:?}");
        } else {
            assert!(matches!(r, Err(AppError::Unauthorized)), "{who}: {r:?}");
        }
    }
    let (ro, why) = reason_of(&ctx, a, Role::Employee, conv).await;
    assert!(ro);
    assert_eq!(why.as_deref(), Some("peer_disabled"));

    // Признак вычисляется, а не хранится (D-10): после включения запись снова открыта.
    exec(&ctx, "UPDATE users SET is_active = 1 WHERE id = ?1", b).await;
    ctx.im
        .send_request(&ident(a, Role::Employee), &req(conv, "d-back", "снова"))
        .await
        .unwrap();
    let (ro, why) = reason_of(&ctx, a, Role::Employee, conv).await;
    assert!(!ro && why.is_none());
}

#[tokio::test]
async fn sync_reports_read_only_for_disabled_peer_dialog() {
    // Изменение peer_disabled не растит last_seq, поэтому sync его не доставит
    // сам по себе: источник правды для клиента — im_list. Но когда беседа
    // попадает в ответ sync (курсора нет), read_only считается тем же вычислителем.
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ro_a3", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "ro_b3", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "dialog", None, &[b])
        .await
        .unwrap();
    ctx.im
        .send_request(&ident(a, Role::Employee), &req(conv, "s1", "привет"))
        .await
        .unwrap();
    exec(&ctx, "UPDATE users SET is_active = 0 WHERE id = ?1", b).await;
    let out = ctx
        .im
        .sync(&ident(a, Role::Employee), &ImSyncRequestDto::default())
        .await
        .unwrap();
    let c = out
        .conversations
        .iter()
        .find(|c| c.conversation.id == conv)
        .unwrap();
    assert!(c.conversation.read_only);
    assert_eq!(
        c.conversation.read_only_reason.as_deref(),
        Some("peer_disabled")
    );
}

#[tokio::test]
async fn left_member_cannot_send_reason_left() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ro_a4", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "ro_b4", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, a, "Выход", &[b]).await;
    ctx.im.leave(&ident(b, Role::Employee), conv).await.unwrap();
    let r = ctx
        .im
        .send_request(&ident(b, Role::Employee), &req(conv, "l1", "т"))
        .await;
    assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
    let (ro, why) = reason_of(&ctx, b, Role::Employee, conv).await;
    assert!(ro);
    assert_eq!(why.as_deref(), Some("left"));
}

#[tokio::test]
async fn replay_survives_archive_but_new_send_is_forbidden() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ro_a5", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "ro_b5", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, a, "Повтор", &[b]).await;
    let first = ctx
        .im
        .send_request(&ident(b, Role::Employee), &req(conv, "rp1", "один"))
        .await
        .unwrap();
    exec(
        &ctx,
        "UPDATE im_conversations SET archived_at_utc = 1700000100 WHERE id = ?1",
        conv,
    )
    .await;
    let again = ctx
        .im
        .send_request(&ident(b, Role::Employee), &req(conv, "rp1", "один"))
        .await
        .unwrap();
    assert!(again.replay);
    assert_eq!(again.message.id, first.message.id);
    let r = ctx
        .im
        .send_request(&ident(b, Role::Employee), &req(conv, "rp2", "два"))
        .await;
    assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
}

#[tokio::test]
async fn mention_all_only_author_or_admin() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ro_a6", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "ro_b6", "Петров П.П.", "employee").await;
    let adm = seed_user(&ctx, "ro_adm6", "Смирнов С.С.", "admin").await;
    let conv = seed_room(&ctx, a, "Все", &[b, adm]).await;
    let n = count_messages(&ctx, conv).await;
    let r = ctx
        .im
        .send_request(
            &ident(b, Role::Employee),
            &doc_req(conv, "ma1", mention_all()),
        )
        .await;
    assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
    assert_eq!(count_messages(&ctx, conv).await, n);
    ctx.im
        .send_request(
            &ident(a, Role::Employee),
            &doc_req(conv, "ma2", mention_all()),
        )
        .await
        .expect("Автор");
    ctx.im
        .send_request(
            &ident(adm, Role::Admin),
            &doc_req(conv, "ma3", mention_all()),
        )
        .await
        .expect("администратор-участник");
}

#[tokio::test]
async fn mention_of_outsider_is_accepted_but_unknown_user_is_not() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ro_a7", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "ro_b7", "Петров П.П.", "employee").await;
    let out = seed_user(&ctx, "ro_o7", "Сидорова А.А.", "employee").await;
    let conv = seed_room(&ctx, a, "Упоминания", &[b]).await;
    ctx.im
        .send_request(
            &ident(a, Role::Employee),
            &doc_req(conv, "mu1", mention_user(b)),
        )
        .await
        .unwrap();
    let n = count_messages(&ctx, conv).await;
    let r = ctx
        .im
        .send_request(
            &ident(a, Role::Employee),
            &doc_req(conv, "mu2", mention_user(out)),
        )
        .await;
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(count_messages(&ctx, conv).await, n + 1);
    let r = ctx
        .im
        .send_request(
            &ident(a, Role::Employee),
            &doc_req(conv, "mu3", mention_user(999_999)),
        )
        .await;
    assert!(matches!(r, Err(AppError::Validation { .. })), "{r:?}");
    assert_eq!(count_messages(&ctx, conv).await, n + 1);
}

#[tokio::test]
async fn reply_to_must_be_in_same_conversation_window() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ro_a8", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "ro_b8", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, a, "Ответы", &[b]).await;
    let other = seed_room(&ctx, a, "Чужая", &[]).await;
    let mine = ctx
        .im
        .send_request(&ident(a, Role::Employee), &req(conv, "r0", "исходное"))
        .await
        .unwrap();
    let foreign = ctx
        .im
        .send_request(&ident(a, Role::Employee), &req(other, "r1", "в другой"))
        .await
        .unwrap();

    let mut ok = req(conv, "r2", "ответ");
    ok.reply_to_id = Some(mine.message.id);
    let out = ctx
        .im
        .send_request(&ident(b, Role::Employee), &ok)
        .await
        .unwrap();
    assert_eq!(out.message.reply_to_id, Some(mine.message.id));

    for (id, target) in [("r3", foreign.message.id), ("r4", 999_999)] {
        let mut bad = req(conv, id, "ответ");
        bad.reply_to_id = Some(target);
        let r = ctx.im.send_request(&ident(b, Role::Employee), &bad).await;
        assert!(matches!(r, Err(AppError::Validation { .. })), "{id}: {r:?}");
    }
}
