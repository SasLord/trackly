//! Серверные признаки внимания: упоминание, @все, ответ, добавление в комнату,
//! правка, удаление, счётчик и lastRev (Phase 51-08; ALR-02/05/06/11, D-04..D-06, D-13, D-30).
//! Имена вымышленные.

mod im_support;
use im_support::{build_ctx, ident, seed_room, seed_user};
use trackly_app::context::AppCtx;
use trackly_app::dto::im::{
    ImConversationDto, ImEditRequestDto, ImHistoryRequestDto, ImMessageDto, ImReactRequestDto,
    ImSendRequestDto,
};
use trackly_core::auth::Role;
use trackly_core::error::AppError;

struct W {
    ctx: AppCtx,
    _d: tempfile::TempDir,
    a: i64, // Иванов, Автор комнаты
    b: i64, // Петров
    c: i64, // Сидорова
    conv: i64,
}

async fn world() -> W {
    let (ctx, d) = build_ctx().await;
    let a = seed_user(&ctx, "mn_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "mn_b", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "mn_c", "Сидорова А.В.", "employee").await;
    let conv = seed_room(&ctx, a, "Комната", &[b, c]).await;
    W {
        ctx,
        _d: d,
        a,
        b,
        c,
        conv,
    }
}

fn user_node(id: i64, label: &str) -> String {
    format!(r#"{{"type":"mention","attrs":{{"kind":"user","userId":{id},"label":"{label}"}}}}"#)
}

const ALL_NODE: &str = r#"{"type":"mention","attrs":{"kind":"all","label":"все"}}"#;

fn doc_with(nodes: &[String]) -> String {
    let mut inner = nodes.join(r#",{"type":"text","text":" "},"#);
    if inner.is_empty() {
        inner = r#"{"type":"text","text":"текст"}"#.to_string();
    }
    format!(
        r#"{{"v":1,"doc":{{"type":"doc","content":[{{"type":"paragraph","content":[{inner}]}}]}}}}"#
    )
}

async fn send_doc(
    w: &W,
    who: i64,
    role: Role,
    tag: &str,
    nodes: &[String],
    reply_to: Option<i64>,
) -> Result<ImMessageDto, AppError> {
    w.ctx
        .im
        .send_request(
            &ident(who, role),
            &ImSendRequestDto {
                conversation_id: w.conv,
                client_msg_id: format!("m{who}-{tag}"),
                text: None,
                doc: Some(doc_with(nodes)),
                reply_to_id: reply_to,
            },
        )
        .await
        .map(|o| o.message)
}

async fn history(w: &W, who: i64) -> Vec<ImMessageDto> {
    w.ctx
        .im
        .history(
            &ident(who, Role::Employee),
            &ImHistoryRequestDto {
                conversation_id: w.conv,
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .messages
}

async fn seen(w: &W, who: i64, id: i64) -> ImMessageDto {
    history(w, who)
        .await
        .into_iter()
        .find(|m| m.id == id)
        .expect("сообщение видно")
}

async fn summary(w: &W, who: i64) -> ImConversationDto {
    w.ctx
        .im
        .list(&ident(who, Role::Employee))
        .await
        .unwrap()
        .conversations
        .into_iter()
        .find(|c| c.id == w.conv)
        .expect("беседа в списке")
}

#[tokio::test]
async fn t01_mention_reaches_only_the_mentioned_reader() {
    let w = world().await;
    let m = send_doc(
        &w,
        w.a,
        Role::Employee,
        "1",
        &[user_node(w.b, "Петров П.П.")],
        None,
    )
    .await
    .unwrap();
    let for_b = seen(&w, w.b, m.id).await;
    assert_eq!(for_b.attention.as_deref(), Some("mention"));
    assert_eq!(for_b.attention_rev, Some(m.rev));
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 1);
    assert_eq!(seen(&w, w.c, m.id).await.attention, None);
    assert_eq!(seen(&w, w.a, m.id).await.attention, None);
    assert_eq!(summary(&w, w.c).await.unread_mention_count, 0);
    assert_eq!(summary(&w, w.a).await.unread_mention_count, 0);
}

#[tokio::test]
async fn t02_all_reaches_everyone_but_author_and_needs_rights() {
    let w = world().await;
    let m = send_doc(&w, w.a, Role::Employee, "1", &[ALL_NODE.to_string()], None)
        .await
        .unwrap();
    assert_eq!(seen(&w, w.b, m.id).await.attention.as_deref(), Some("all"));
    assert_eq!(seen(&w, w.c, m.id).await.attention.as_deref(), Some("all"));
    assert_eq!(seen(&w, w.a, m.id).await.attention, None);
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 1);
    let denied = send_doc(&w, w.b, Role::Employee, "2", &[ALL_NODE.to_string()], None).await;
    assert!(matches!(denied, Err(AppError::Forbidden)));
}

#[tokio::test]
async fn t03_reply_to_my_message_counts_without_mention_rows() {
    let w = world().await;
    let mine = send_doc(&w, w.b, Role::Employee, "1", &[], None)
        .await
        .unwrap();
    let reply = send_doc(&w, w.a, Role::Employee, "2", &[], Some(mine.id))
        .await
        .unwrap();
    let for_b = seen(&w, w.b, reply.id).await;
    assert_eq!(for_b.attention.as_deref(), Some("reply"));
    assert_eq!(for_b.attention_rev, Some(reply.seq));
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 1);
    assert_eq!(seen(&w, w.c, reply.id).await.attention, None);
}

#[tokio::test]
async fn t04_priority_mention_over_reply_over_all() {
    let w = world().await;
    let mine = send_doc(&w, w.b, Role::Employee, "1", &[], None)
        .await
        .unwrap();
    let m = send_doc(
        &w,
        w.a,
        Role::Employee,
        "2",
        &[ALL_NODE.to_string(), user_node(w.b, "Петров П.П.")],
        Some(mine.id),
    )
    .await
    .unwrap();
    assert_eq!(
        seen(&w, w.b, m.id).await.attention.as_deref(),
        Some("mention")
    );
    let m2 = send_doc(
        &w,
        w.a,
        Role::Employee,
        "3",
        &[ALL_NODE.to_string()],
        Some(mine.id),
    )
    .await
    .unwrap();
    assert_eq!(
        seen(&w, w.b, m2.id).await.attention.as_deref(),
        Some("reply")
    );
    assert_eq!(seen(&w, w.c, m2.id).await.attention.as_deref(), Some("all"));
    // Каждое сообщение считается один раз.
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 2);
}

#[tokio::test]
async fn t05_edit_adds_new_mention_with_new_rev_and_removes_old() {
    let w = world().await;
    let m = send_doc(
        &w,
        w.a,
        Role::Employee,
        "1",
        &[user_node(w.b, "Петров П.П.")],
        None,
    )
    .await
    .unwrap();
    let old_rev = m.rev;
    let edit = |nodes: Vec<String>| ImEditRequestDto {
        tables_supported: false,
        conversation_id: w.conv,
        message_id: m.id,
        text: None,
        doc: Some(doc_with(&nodes)),
    };
    let edited = w
        .ctx
        .im
        .edit(
            &ident(w.a, Role::Employee),
            &edit(vec![
                user_node(w.b, "Петров П.П."),
                user_node(w.c, "Сидорова А.В."),
            ]),
        )
        .await
        .unwrap();
    assert!(edited.rev > old_rev);
    let for_c = seen(&w, w.c, m.id).await;
    assert_eq!(for_c.attention.as_deref(), Some("mention"));
    assert_eq!(for_c.attention_rev, Some(edited.rev));
    // Прежнее упоминание Петрова сохраняет прежнюю ревизию.
    assert_eq!(seen(&w, w.b, m.id).await.attention_rev, Some(old_rev));
    // Правка сняла упоминание Сидоровой.
    w.ctx
        .im
        .edit(
            &ident(w.a, Role::Employee),
            &edit(vec![user_node(w.b, "Петров П.П.")]),
        )
        .await
        .unwrap();
    assert_eq!(seen(&w, w.c, m.id).await.attention, None);
    assert_eq!(summary(&w, w.c).await.unread_mention_count, 0);
}

#[tokio::test]
async fn t06_delete_clears_mentions_and_counter() {
    let w = world().await;
    let m = send_doc(
        &w,
        w.a,
        Role::Employee,
        "1",
        &[user_node(w.b, "Петров П.П.")],
        None,
    )
    .await
    .unwrap();
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 1);
    w.ctx
        .im
        .delete(
            &ident(w.a, Role::Employee),
            &trackly_app::dto::im::ImDeleteRequestDto {
                conversation_id: w.conv,
                message_id: m.id,
            },
        )
        .await
        .unwrap();
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 0);
    assert_eq!(seen(&w, w.b, m.id).await.attention, None);
    let left: i64 = w
        .ctx
        .writer
        .execute(move |conn| {
            Ok(conn
                .query_row(
                    "SELECT COUNT(*) FROM im_mentions WHERE message_id = ?1",
                    [m.id],
                    |r| r.get(0),
                )
                .unwrap())
        })
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn t07_mark_read_zeroes_counter_but_keeps_message_attention() {
    let w = world().await;
    let m = send_doc(
        &w,
        w.a,
        Role::Employee,
        "1",
        &[user_node(w.b, "Петров П.П.")],
        None,
    )
    .await
    .unwrap();
    w.ctx
        .im
        .mark_read(&ident(w.b, Role::Employee), w.conv, m.seq)
        .await
        .unwrap();
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 0);
    assert_eq!(
        seen(&w, w.b, m.id).await.attention.as_deref(),
        Some("mention")
    );
}

#[tokio::test]
async fn t08_added_notice_only_for_added_user() {
    let w = world().await;
    let d = seed_user(&w.ctx, "mn_d", "Козлов К.К.", "employee").await;
    w.ctx
        .im
        .members_add(&ident(w.a, Role::Employee), w.conv, &[d])
        .await
        .unwrap();
    let sys_for = |who: i64| {
        let w = &w;
        async move {
            history(w, who)
                .await
                .into_iter()
                .filter(|m| m.kind == "system" && m.attention.is_some())
                .collect::<Vec<_>>()
        }
    };
    let for_d = sys_for(d).await;
    assert_eq!(for_d.len(), 1);
    assert_eq!(for_d[0].attention.as_deref(), Some("added"));
    assert_eq!(for_d[0].attention_rev, Some(for_d[0].seq));
    // Добавивший и прочие участники повода не имеют; создание комнаты - повод для b и c.
    assert!(sys_for(w.a).await.is_empty());
    let for_b = sys_for(w.b).await;
    assert!(for_b
        .iter()
        .all(|m| m.attention.as_deref() == Some("added")));
    assert_eq!(for_b.len(), 1);
}

#[tokio::test]
async fn t09_last_rev_tracks_max_rev_in_window() {
    let w = world().await;
    let before = summary(&w, w.b).await.last_rev;
    let m = send_doc(&w, w.a, Role::Employee, "1", &[], None)
        .await
        .unwrap();
    let after_send = summary(&w, w.b).await.last_rev;
    assert_eq!(after_send, m.rev);
    assert!(after_send > before);
    w.ctx
        .im
        .edit(
            &ident(w.a, Role::Employee),
            &ImEditRequestDto {
                tables_supported: false,
                conversation_id: w.conv,
                message_id: m.id,
                text: Some("правка".into()),
                doc: None,
            },
        )
        .await
        .unwrap();
    let after_edit = summary(&w, w.b).await.last_rev;
    assert!(after_edit > after_send);
    w.ctx
        .im
        .react(
            &ident(w.b, Role::Employee),
            &ImReactRequestDto {
                conversation_id: w.conv,
                message_id: m.id,
                emoji: "👍".into(),
                present: true,
            },
        )
        .await
        .unwrap();
    assert!(summary(&w, w.b).await.last_rev > after_edit);
}

#[tokio::test]
async fn t10_muted_conversation_still_counts_mentions() {
    let w = world().await;
    w.ctx
        .im
        .mute(&ident(w.b, Role::Employee), w.conv, true)
        .await
        .unwrap();
    send_doc(
        &w,
        w.a,
        Role::Employee,
        "1",
        &[user_node(w.b, "Петров П.П.")],
        None,
    )
    .await
    .unwrap();
    let s = summary(&w, w.b).await;
    assert!(s.muted);
    assert_eq!(s.unread_mention_count, 1);
}

#[tokio::test]
async fn t11_legacy_message_without_mention_rows_has_no_mention_attention() {
    let w = world().await;
    let m = send_doc(
        &w,
        w.a,
        Role::Employee,
        "1",
        &[user_node(w.b, "Петров П.П.")],
        None,
    )
    .await
    .unwrap();
    // Имитация сообщения, созданного до V069: строк im_mentions нет, backfill не делается.
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute("DELETE FROM im_mentions WHERE message_id = ?1", [m.id])
                .unwrap();
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(seen(&w, w.b, m.id).await.attention, None);
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 0);
}
