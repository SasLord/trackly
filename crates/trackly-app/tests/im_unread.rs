//! Серверные счётчики и имена в сводках IM (Phase 48-03; CHT-07/CHT-08, D-05/D-07).
//! Имена вымышленные.

mod im_support;
use im_support::{
    build_ctx, create_conversation, ident, remove_member, seed_room, seed_user, system_messages,
};
use trackly_app::context::AppCtx;
use trackly_app::dto::im::{ImConversationDto, ImCursorDto, ImSyncRequestDto};
use trackly_core::auth::Role;
use trackly_infra::repos::im_ops;

async fn say(ctx: &AppCtx, who: i64, conv: i64, tag: &str) {
    ctx.im
        .send(
            &ident(who, Role::Employee),
            conv,
            &format!("c{who}-{conv}-{tag}"),
            &format!("сообщение {tag}"),
        )
        .await
        .unwrap();
}

async fn summary(ctx: &AppCtx, who: i64, conv: i64) -> ImConversationDto {
    ctx.im
        .list(&ident(who, Role::Employee))
        .await
        .unwrap()
        .conversations
        .into_iter()
        .find(|c| c.id == conv)
        .expect("беседа в списке")
}

async fn advance(ctx: &AppCtx, conv: i64, who: i64, up_to: i64) {
    ctx.writer
        .execute(move |conn| im_ops::advance_read_on(conn, conv, who, up_to, 1_700_000_100))
        .await
        .unwrap();
}

async fn hide(ctx: &AppCtx, conv: i64, who: i64) {
    ctx.writer
        .execute(move |conn| im_ops::hide_on(conn, conv, who, 1_700_000_200))
        .await
        .unwrap();
}

struct Room {
    ctx: AppCtx,
    _d: tempfile::TempDir,
    a: i64,
    b: i64,
    c: i64,
    conv: i64,
}

async fn room() -> Room {
    let (ctx, d) = build_ctx().await;
    let a = seed_user(&ctx, "un_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "un_b", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "un_c", "Сидоров С.С.", "employee").await;
    let conv = seed_room(&ctx, a, "Комната", &[b, c]).await;
    Room {
        ctx,
        _d: d,
        a,
        b,
        c,
        conv,
    }
}

#[tokio::test]
async fn unread_counts_foreign_text_only() {
    let r = room().await;
    say(&r.ctx, r.a, r.conv, "1").await;
    say(&r.ctx, r.b, r.conv, "2").await;
    say(&r.ctx, r.c, r.conv, "3").await;
    // Системная строка при создании комнаты не считается; свои тоже.
    assert!(!system_messages(&r.ctx, r.conv).await.is_empty());
    assert_eq!(summary(&r.ctx, r.c, r.conv).await.unread_count, 2);
    assert_eq!(summary(&r.ctx, r.a, r.conv).await.unread_count, 2);
}

#[tokio::test]
async fn unread_drops_after_read_advance() {
    let r = room().await;
    say(&r.ctx, r.a, r.conv, "1").await;
    say(&r.ctx, r.a, r.conv, "2").await;
    assert_eq!(summary(&r.ctx, r.b, r.conv).await.unread_count, 2);
    let last = summary(&r.ctx, r.b, r.conv).await.last_seq;
    advance(&r.ctx, r.conv, r.b, last - 1).await;
    assert_eq!(summary(&r.ctx, r.b, r.conv).await.unread_count, 1);
    advance(&r.ctx, r.conv, r.b, last).await;
    assert_eq!(summary(&r.ctx, r.b, r.conv).await.unread_count, 0);
}

#[tokio::test]
async fn unread_is_zero_for_left_member() {
    let r = room().await;
    say(&r.ctx, r.a, r.conv, "1").await;
    remove_member(&r.ctx, r.conv, r.b).await.unwrap();
    assert_eq!(summary(&r.ctx, r.b, r.conv).await.unread_count, 0);
}

#[tokio::test]
async fn hidden_conversation_is_absent_from_list_and_sync() {
    let r = room().await;
    say(&r.ctx, r.a, r.conv, "1").await;
    remove_member(&r.ctx, r.conv, r.b).await.unwrap();
    hide(&r.ctx, r.conv, r.b).await;
    let who = ident(r.b, Role::Employee);
    assert!(r.ctx.im.list(&who).await.unwrap().conversations.is_empty());
    let none = r
        .ctx
        .im
        .sync(&who, &ImSyncRequestDto::default())
        .await
        .unwrap();
    assert!(none.conversations.is_empty());
    let with = r
        .ctx
        .im
        .sync(
            &who,
            &ImSyncRequestDto {
                cursors: vec![ImCursorDto {
                    conversation_id: r.conv,
                    rev: 0,
                }],
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert!(with.conversations.is_empty());
}

#[tokio::test]
async fn dialog_exposes_peer_last_read_and_room_does_not() {
    let r = room().await;
    let dlg = create_conversation(&r.ctx, r.a, "dialog", None, &[r.b])
        .await
        .unwrap();
    say(&r.ctx, r.a, dlg, "1").await;
    let seq = summary(&r.ctx, r.a, dlg).await.last_seq;
    assert_eq!(summary(&r.ctx, r.a, dlg).await.peer_last_read_seq, Some(0));
    advance(&r.ctx, dlg, r.b, seq).await;
    let d = summary(&r.ctx, r.a, dlg).await;
    assert_eq!(d.peer_last_read_seq, Some(seq));
    assert!(d.member_names.is_empty());
    assert_eq!(summary(&r.ctx, r.a, r.conv).await.peer_last_read_seq, None);
}

#[tokio::test]
async fn room_member_names_are_current_members_only() {
    let r = room().await;
    let before = summary(&r.ctx, r.a, r.conv).await.member_names;
    assert_eq!(before, vec!["Иванов И.И.", "Петров П.П.", "Сидоров С.С."]);
    remove_member(&r.ctx, r.conv, r.c).await.unwrap();
    let after = summary(&r.ctx, r.a, r.conv).await.member_names;
    assert_eq!(after, vec!["Иванов И.И.", "Петров П.П."]);
}

#[tokio::test]
async fn author_full_name_on_text_and_preview_not_on_system() {
    let r = room().await;
    say(&r.ctx, r.b, r.conv, "1").await;
    let resp = r
        .ctx
        .im
        .sync(&ident(r.a, Role::Employee), &ImSyncRequestDto::default())
        .await
        .unwrap();
    let conv = &resp.conversations[0];
    let text = conv.messages.iter().find(|m| m.kind == "text").unwrap();
    assert_eq!(text.author_full_name.as_deref(), Some("Петров П.П."));
    for m in conv.messages.iter().filter(|m| m.kind != "text") {
        assert_eq!(m.author_full_name, None);
    }
    let last = conv.conversation.last_message.as_ref().unwrap();
    assert_eq!(last.author_full_name.as_deref(), Some("Петров П.П."));
    // Ответ send тоже несёт имя автора.
    let out = r
        .ctx
        .im
        .send(&ident(r.a, Role::Employee), r.conv, "own-1", "моё")
        .await
        .unwrap();
    assert_eq!(out.message.author_full_name.as_deref(), Some("Иванов И.И."));
}

#[tokio::test]
async fn sync_conversation_ids_filters_uncursored_only() {
    let r = room().await;
    let other = seed_room(&r.ctx, r.a, "Другая", &[r.b]).await;
    say(&r.ctx, r.a, r.conv, "1").await;
    say(&r.ctx, r.a, other, "1").await;
    let who = ident(r.b, Role::Employee);
    let all = r
        .ctx
        .im
        .sync(&who, &ImSyncRequestDto::default())
        .await
        .unwrap();
    assert_eq!(all.conversations.len(), 2, "без поля поведение прежнее");
    let only = r
        .ctx
        .im
        .sync(
            &who,
            &ImSyncRequestDto {
                conversation_ids: Some(vec![other]),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(only.conversations.len(), 1);
    assert_eq!(only.conversations[0].conversation.id, other);
    assert!(!only.conversations[0].messages.is_empty());
}

#[tokio::test]
async fn sync_conversation_ids_ignores_foreign_conversation() {
    let r = room().await;
    let foreign = seed_room(&r.ctx, r.a, "Чужая", &[r.c]).await;
    let resp = r
        .ctx
        .im
        .sync(
            &ident(r.b, Role::Employee),
            &ImSyncRequestDto {
                conversation_ids: Some(vec![foreign]),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert!(resp.conversations.is_empty());
}

#[tokio::test]
async fn sync_conversation_ids_does_not_drop_cursored() {
    let r = room().await;
    say(&r.ctx, r.a, r.conv, "1").await;
    let resp = r
        .ctx
        .im
        .sync(
            &ident(r.b, Role::Employee),
            &ImSyncRequestDto {
                cursors: vec![ImCursorDto {
                    conversation_id: r.conv,
                    rev: 0,
                }],
                conversation_ids: Some(vec![]),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(resp.conversations.len(), 1);
}

#[tokio::test]
async fn unread_mention_count_is_in_summary_and_not_in_plain_unread() {
    let r = room().await;
    // Ответ на моё сообщение: обычный непрочитанный плюс «обращение».
    let mine = r
        .ctx
        .im
        .send(&ident(r.b, Role::Employee), r.conv, "um-1", "вопрос")
        .await
        .unwrap()
        .message;
    r.ctx
        .im
        .send_request(
            &ident(r.a, Role::Employee),
            &trackly_app::dto::im::ImSendRequestDto {
                conversation_id: r.conv,
                client_msg_id: "um-2".into(),
                text: Some("ответ".into()),
                doc: None,
                reply_to_id: Some(mine.id),
            },
        )
        .await
        .unwrap();
    say(&r.ctx, r.a, r.conv, "plain").await;
    let s = summary(&r.ctx, r.b, r.conv).await;
    assert_eq!(s.unread_count, 2);
    assert_eq!(s.unread_mention_count, 1);
    assert_eq!(summary(&r.ctx, r.c, r.conv).await.unread_mention_count, 0);
}
