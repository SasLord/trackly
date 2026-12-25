//! Курсорная синхронизация IM (Phase 43-04, DLV-01, D-06). Имена вымышленные.

mod im_support;
use im_support::{build_ctx, ident, seed_user, table_doc};
use rusqlite::params;
use trackly_app::context::AppCtx;
use trackly_app::dto::im::{ImCursorDto, ImSyncRequestDto};
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

fn req(cursors: &[(i64, i64)]) -> ImSyncRequestDto {
    ImSyncRequestDto {
        cursors: cursors
            .iter()
            .map(|(c, r)| ImCursorDto {
                conversation_id: *c,
                rev: *r,
            })
            .collect(),
        limit: None,
        conversation_ids: None,
    }
}

async fn say(ctx: &AppCtx, who: i64, conv: i64, n: usize) {
    for i in 0..n {
        ctx.im
            .send(
                &ident(who, Role::Employee),
                conv,
                &format!("c{who}-{conv}-{i}-{}", rand_tag()),
                &format!("сообщение {i}"),
            )
            .await
            .unwrap();
    }
}

fn rand_tag() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    N.fetch_add(1, Ordering::Relaxed)
}

#[tokio::test]
async fn no_cursor_gives_summary_and_last_page() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a1", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b1", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "dialog", None, &[b])
        .await
        .unwrap();
    say(&ctx, a, conv, 3).await;
    let r = ctx
        .im
        .sync(&ident(b, Role::Employee), &req(&[]))
        .await
        .unwrap();
    assert_eq!(r.conversations.len(), 1);
    let c = &r.conversations[0];
    assert!(!c.reload && !c.conversation.read_only);
    assert_eq!(c.conversation.last_seq, 3);
    let seqs: Vec<i64> = c.messages.iter().map(|m| m.seq).collect();
    assert_eq!(seqs, vec![1, 2, 3]);
}

#[tokio::test]
async fn lagging_cursor_gets_delta_and_current_cursor_is_empty() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a2", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b2", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "dialog", None, &[b])
        .await
        .unwrap();
    say(&ctx, a, conv, 5).await;
    let me = ident(b, Role::Employee);
    let r = ctx.im.sync(&me, &req(&[(conv, 2)])).await.unwrap();
    let seqs: Vec<i64> = r.conversations[0].messages.iter().map(|m| m.rev).collect();
    assert_eq!(seqs, vec![3, 4, 5]);
    assert!(!r.conversations[0].reload);
    let r = ctx.im.sync(&me, &req(&[(conv, 5)])).await.unwrap();
    // WR-01 (намеренное изменение): сводка диалога отдаётся и при курсоре == last_seq,
    // чтобы клиент узнал о read-only без новых сообщений; сообщений в ней нет.
    assert_eq!(r.conversations.len(), 1, "сводка диалога отдаётся всегда");
    assert!(r.conversations[0].messages.is_empty());
    assert!(!r.conversations[0].reload);
    assert_eq!(r.conversations[0].conversation.last_seq, 5);
}

#[tokio::test]
async fn dialog_summary_reflects_peer_disable_and_return_at_current_cursor() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a7", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b7", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "dialog", None, &[b])
        .await
        .unwrap();
    say(&ctx, a, conv, 2).await;
    let me = ident(a, Role::Employee);
    let set = |v: i64| {
        let ctx = &ctx;
        async move {
            ctx.writer
                .execute(move |conn| {
                    conn.execute(
                        "UPDATE users SET is_active = ?2 WHERE id = ?1",
                        params![b, v],
                    )
                    .map_err(map_rusqlite)?;
                    Ok(())
                })
                .await
                .unwrap();
        }
    };
    set(0).await;
    let r = ctx.im.sync(&me, &req(&[(conv, 2)])).await.unwrap();
    let c = &r.conversations[0];
    assert!(c.conversation.read_only);
    assert_eq!(
        c.conversation.read_only_reason.as_deref(),
        Some("peer_disabled")
    );
    assert!(c.messages.is_empty() && !c.reload);
    assert_eq!(c.conversation.last_seq, 2, "seq диалога не растёт");
    set(1).await;
    let r = ctx.im.sync(&me, &req(&[(conv, 2)])).await.unwrap();
    let c = &r.conversations[0];
    assert!(!c.conversation.read_only);
    assert!(c.conversation.read_only_reason.is_none());
}

#[tokio::test]
async fn room_at_current_cursor_is_still_omitted() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a8", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b8", "Петров П.П.", "employee").await;
    let conv = im_support::seed_room(&ctx, a, "Отдел", &[b]).await;
    let last: i64 = ctx
        .writer
        .execute(move |conn| {
            conn.query_row(
                "SELECT last_seq FROM im_conversations WHERE id = ?1",
                [conv],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)
        })
        .await
        .unwrap();
    let r = ctx
        .im
        .sync(&ident(b, Role::Employee), &req(&[(conv, last)]))
        .await
        .unwrap();
    assert!(r.conversations.is_empty(), "комнаты ведут себя как раньше");
}

#[tokio::test]
async fn too_many_changes_forces_reload() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a3", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b3", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "dialog", None, &[b])
        .await
        .unwrap();
    say(&ctx, a, conv, 205).await;
    let r = ctx
        .im
        .sync(&ident(b, Role::Employee), &req(&[(conv, 0)]))
        .await
        .unwrap();
    let c = &r.conversations[0];
    assert!(c.reload);
    assert!(c.messages.len() <= 50, "последняя страница, не вся история");
    assert_eq!(c.messages.last().unwrap().seq, 205);
}

#[tokio::test]
async fn foreign_conversation_is_not_disclosed() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a4", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b4", "Петров П.П.", "employee").await;
    let x = seed_user(&ctx, "is_x4", "Кузнецов К.К.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "dialog", None, &[b])
        .await
        .unwrap();
    say(&ctx, a, conv, 2).await;
    let r = ctx
        .im
        .sync(&ident(x, Role::Employee), &req(&[(conv, 0)]))
        .await
        .unwrap();
    assert!(r.conversations.is_empty());
    let r = ctx
        .im
        .sync(&ident(x, Role::Admin), &req(&[(conv, 0)]))
        .await
        .unwrap();
    assert!(r.conversations.is_empty());
}

async fn tamper(ctx: &AppCtx, conv: i64, seq: i64, rev: i64, text: &str) {
    let text = text.to_string();
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE im_messages SET rev = ?3, body_text = ?4 \
                 WHERE conversation_id = ?1 AND seq = ?2",
                params![conv, seq, rev, text],
            )
            .map_err(map_rusqlite)?;
            // Настоящая правка двигает и счётчик беседы.
            conn.execute(
                "UPDATE im_conversations SET last_seq = MAX(last_seq, ?2) WHERE id = ?1",
                params![conv, rev],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn removed_member_gets_frozen_history_once() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a5", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b5", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "room", Some("Отдел"), &[b])
        .await
        .unwrap();
    say(&ctx, a, conv, 3).await;
    im_support::remove_member(&ctx, conv, b).await.unwrap();
    let me = ident(b, Role::Employee);

    let before = ctx.im.sync(&me, &req(&[])).await.unwrap();
    let seqs = |r: &trackly_app::dto::im::ImSyncResponseDto| -> Vec<i64> {
        r.conversations[0].messages.iter().map(|m| m.seq).collect()
    };
    assert_eq!(seqs(&before), vec![1, 2, 3]);
    let c = &before.conversations[0];
    assert!(c.conversation.read_only && c.reload);
    assert_eq!(c.conversation.left_seq, Some(3));
    assert_eq!(c.conversation.last_seq, 3);

    // Остальные пишут дальше; неизменённая история не пропадает и не меняется.
    say(&ctx, a, conv, 4).await;
    let after = ctx.im.sync(&me, &req(&[])).await.unwrap();
    assert_eq!(seqs(&after), vec![1, 2, 3]);
    assert_eq!(after.conversations[0].conversation.last_seq, 3);
    // WR-01: отстающий курсор даёт дельту окна (rev > 1), а не перезагрузку.
    let with_old_cursor = ctx.im.sync(&me, &req(&[(conv, 1)])).await.unwrap();
    assert_eq!(seqs(&with_old_cursor), vec![2, 3]);
    assert!(!with_old_cursor.conversations[0].reload);

    // Курсор применён (left_seq): CR-01 — вместо пропуска беседы приходит
    // read-only сводка без сообщений и без reload.
    let done = ctx.im.sync(&me, &req(&[(conv, 3)])).await.unwrap();
    assert_eq!(done.conversations.len(), 1);
    assert!(done.conversations[0].messages.is_empty());
    assert!(done.conversations[0].conversation.read_only && !done.conversations[0].reload);
}

#[tokio::test]
async fn edit_after_leaving_is_not_delivered() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a6", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b6", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "room", Some("Отдел"), &[b])
        .await
        .unwrap();
    say(&ctx, a, conv, 3).await;
    im_support::remove_member(&ctx, conv, b).await.unwrap();
    let me = ident(b, Role::Employee);

    let r = ctx.im.sync(&me, &req(&[])).await.unwrap();
    assert!(r.conversations[0].messages.iter().any(|m| m.seq == 2));

    // Правка сообщения 2 после выхода: rev поднимается выше left_seq.
    tamper(&ctx, conv, 2, 10, "правка после выхода").await;
    let r = ctx.im.sync(&me, &req(&[])).await.unwrap();
    let seqs: Vec<i64> = r.conversations[0].messages.iter().map(|m| m.seq).collect();
    assert_eq!(seqs, vec![1, 2, 3], "D-13: сообщение остаётся в окне");
    assert!(r.conversations[0]
        .messages
        .iter()
        .all(|m| m.body_text != "правка после выхода"));
    // Снимка нет: вместо нового текста надгробие.
    let m2 = &r.conversations[0].messages[1];
    assert_eq!(m2.body_json, r#"{"v":1,"doc":{"type":"doc","content":[]}}"#);
    assert_eq!(m2.body_text, "");
    // Остальные участники правку видят.
    let other = ctx
        .im
        .sync(&ident(a, Role::Employee), &req(&[(conv, 3)]))
        .await
        .unwrap();
    assert_eq!(
        other.conversations[0].messages[0].body_text,
        "правка после выхода"
    );
}

/// CR-01: дочитавший беседу и затем исключённый получает read-only сводку
/// на каждый sync (messages пуст, reload=false), а не пропуск беседы.
#[tokio::test]
async fn caught_up_then_removed_gets_read_only_summary() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a7", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b7", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "room", Some("Отдел"), &[b])
        .await
        .unwrap();
    say(&ctx, a, conv, 3).await;
    im_support::remove_member(&ctx, conv, b).await.unwrap();
    let me = ident(b, Role::Employee);

    for _ in 0..2 {
        let r = ctx.im.sync(&me, &req(&[(conv, 3)])).await.unwrap();
        assert_eq!(r.conversations.len(), 1);
        let c = &r.conversations[0];
        assert!(c.conversation.read_only);
        assert_eq!(c.conversation.left_seq, Some(3));
        assert_eq!(c.conversation.last_seq, 3);
        assert!(c.messages.is_empty());
        assert!(!c.reload);
    }

    // D-05: новые сообщения других участников исключённому не отдаются.
    say(&ctx, a, conv, 2).await;
    let r = ctx.im.sync(&me, &req(&[(conv, 3)])).await.unwrap();
    let c = &r.conversations[0];
    assert!(c.messages.is_empty() && !c.reload);
    assert_eq!(c.conversation.last_seq, 3);
}

/// WR-01: отстающий курсор исключённого даёт дельту в окне, без reload.
#[tokio::test]
async fn removed_member_lagging_cursor_gets_windowed_delta() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a8", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b8", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "room", Some("Отдел"), &[b])
        .await
        .unwrap();
    say(&ctx, a, conv, 5).await;
    im_support::remove_member(&ctx, conv, b).await.unwrap();
    say(&ctx, a, conv, 3).await;
    let me = ident(b, Role::Employee);

    let r = ctx.im.sync(&me, &req(&[(conv, 2)])).await.unwrap();
    let c = &r.conversations[0];
    assert!(c.conversation.read_only && !c.reload);
    let revs: Vec<i64> = c.messages.iter().map(|m| m.rev).collect();
    assert_eq!(revs, vec![3, 4, 5]);
    assert!(c.messages.iter().all(|m| m.seq <= 5));
}

/// WR-01: превышение порога у исключённого — последняя страница окна, reload.
#[tokio::test]
async fn removed_member_over_threshold_reloads_within_window() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a9", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b9", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "room", Some("Отдел"), &[b])
        .await
        .unwrap();
    say(&ctx, a, conv, 205).await;
    im_support::remove_member(&ctx, conv, b).await.unwrap();
    say(&ctx, a, conv, 2).await;
    let me = ident(b, Role::Employee);

    let r = ctx.im.sync(&me, &req(&[(conv, 0)])).await.unwrap();
    let c = &r.conversations[0];
    assert!(c.reload && c.conversation.read_only);
    assert!(c.messages.len() <= 50);
    assert_eq!(c.messages.last().unwrap().seq, 205);
}

/// Правка после выхода с записью снимка (как будет делать Фаза 50).
async fn edit_with_snapshot(ctx: &AppCtx, conv: i64, seq: i64, rev: i64, text: &str) {
    let text = text.to_string();
    ctx.writer
        .execute(move |conn| {
            let id: i64 = conn
                .query_row(
                    "SELECT id FROM im_messages WHERE conversation_id = ?1 AND seq = ?2",
                    params![conv, seq],
                    |r| r.get(0),
                )
                .map_err(map_rusqlite)?;
            trackly_infra::repos::SqliteImRepository.snapshot_message_revision_on(
                conn,
                id,
                1_700_000_000,
            )?;
            conn.execute(
                "UPDATE im_messages SET rev = ?2, body_text = ?3, body_json = ?3 WHERE id = ?1",
                params![id, rev, text],
            )
            .map_err(map_rusqlite)?;
            conn.execute(
                "UPDATE im_conversations SET last_seq = MAX(last_seq, ?2) WHERE id = ?1",
                params![conv, rev],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
}

/// D-13: правка после выхода (дважды) не меняет то, что видит исключённый.
#[tokio::test]
async fn removed_member_sees_snapshot_after_repeated_edits() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a10", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b10", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "room", Some("Отдел"), &[b])
        .await
        .unwrap();
    say(&ctx, a, conv, 3).await;
    im_support::remove_member(&ctx, conv, b).await.unwrap();
    edit_with_snapshot(&ctx, conv, 2, 10, "новый-текст-1").await;
    edit_with_snapshot(&ctx, conv, 2, 11, "новый-текст-2").await;
    let me = ident(b, Role::Employee);
    let r = ctx.im.sync(&me, &req(&[])).await.unwrap();
    let m2 = r.conversations[0]
        .messages
        .iter()
        .find(|m| m.seq == 2)
        .unwrap();
    assert_eq!(m2.body_text, "сообщение 1");
    assert!(m2.rev <= 3);
    assert!(r.conversations[0]
        .messages
        .iter()
        .all(|m| !m.body_text.contains("новый-текст") && !m.body_json.contains("новый-текст")));
    // Дельта с отстающим курсором: сообщение 2 (эффективный rev 2) не повторяется.
    let d = ctx.im.sync(&me, &req(&[(conv, 2)])).await.unwrap();
    let dseqs: Vec<i64> = d.conversations[0].messages.iter().map(|m| m.seq).collect();
    assert_eq!(dseqs, vec![3]);
}

/// D-13: превью в im_list у исключённого не показывает правку после выхода.
#[tokio::test]
async fn removed_member_list_preview_shows_pre_edit_text() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a11", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b11", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "room", Some("Отдел"), &[b])
        .await
        .unwrap();
    say(&ctx, a, conv, 2).await;
    im_support::remove_member(&ctx, conv, b).await.unwrap();
    edit_with_snapshot(&ctx, conv, 2, 10, "тайная правка").await;
    let l = ctx.im.list(&ident(b, Role::Employee)).await.unwrap();
    let last = l.conversations[0].last_message.as_ref().unwrap();
    assert_eq!(last.body_text, "сообщение 1");
    // Остальные видят правку.
    let l = ctx.im.list(&ident(a, Role::Employee)).await.unwrap();
    assert_eq!(
        l.conversations[0].last_message.as_ref().unwrap().body_text,
        "тайная правка"
    );
}

/// D-11: вернувшийся видит всю историю, включая время отсутствия; непрочитанные
/// считаются только после возврата.
#[tokio::test]
async fn returned_member_sees_full_history_and_unread_starts_at_return() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_a12", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_b12", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "room", Some("Отдел"), &[b])
        .await
        .unwrap();
    say(&ctx, a, conv, 2).await;
    im_support::remove_member(&ctx, conv, b).await.unwrap();
    say(&ctx, a, conv, 3).await; // время отсутствия: seq 3..5
    let owner = ident(a, Role::Employee);
    ctx.im.members_add(&owner, conv, &[b]).await.unwrap();
    let me = ident(b, Role::Employee);

    let r = ctx.im.sync(&me, &req(&[])).await.unwrap();
    let c = &r.conversations[0];
    let seqs: Vec<i64> = c.messages.iter().map(|m| m.seq).collect();
    let all_seqs: Vec<i64> = (1..=c.conversation.last_seq).filter(|s| *s <= 5).collect();
    assert!(all_seqs.iter().all(|s| seqs.contains(s)), "{seqs:?}");
    assert!(!c.conversation.read_only);
    assert_eq!(c.conversation.left_seq, None);
    assert_eq!(c.conversation.last_read_seq, c.conversation.last_seq);

    // Новое сообщение после возврата приходит дельтой и растит last_seq.
    let before = c.conversation.last_seq;
    say(&ctx, a, conv, 1).await;
    let d = ctx.im.sync(&me, &req(&[(conv, before)])).await.unwrap();
    assert_eq!(d.conversations[0].conversation.last_seq, before + 1);
    assert_eq!(d.conversations[0].messages.len(), 1);
    assert!(!d.conversations[0].reload);
}

#[tokio::test]
async fn sync_summary_shows_table_cells_and_delta_keeps_body_text() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "is_at", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "is_bt", "Петров П.П.", "employee").await;
    let conv = im_support::create_conversation(&ctx, a, "dialog", None, &[b])
        .await
        .unwrap();
    let cookie = im_support::cookie(&ctx, a, Role::Employee).await;
    let (st, r) = im_support::http::post(
        &ctx,
        "im_send",
        &cookie,
        serde_json::json!({ "conversationId": conv, "clientMsgId": "is-t001",
                            "doc": table_doc(&[&["Картридж", "CE285A"]]) }),
    )
    .await;
    assert!(st.is_success(), "{r}");
    let r = ctx
        .im
        .sync(&ident(b, Role::Employee), &req(&[]))
        .await
        .unwrap();
    let c = &r.conversations[0];
    let last = c.conversation.last_message.as_ref().expect("превью");
    assert_eq!(last.body_text, "Картридж · CE285A");
    assert_eq!(c.messages[0].body_text, "Картридж\tCE285A");
}
