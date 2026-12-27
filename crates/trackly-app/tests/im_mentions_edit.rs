//! Упоминание, добавленное правкой уже прочитанного сообщения (R-WR-04, Phase 52-38, D-18):
//! счётчик unread_mention_count, поле mentionUnseen, маршрут im_mentions_seen, удаление
//! сообщения, чужие строки. Имена вымышленные.

mod im_support;
use im_support::{build_ctx, ident, seed_room, seed_user};
use trackly_app::context::AppCtx;
use trackly_app::dto::im::{
    ImConversationDto, ImDeleteRequestDto, ImEditRequestDto, ImHistoryRequestDto,
    ImMentionsSeenRequestDto, ImMessageDto, ImMessagePinRequestDto, ImReactRequestDto,
    ImSendRequestDto,
};
use trackly_core::auth::Role;
use trackly_core::error::AppError;

struct W {
    ctx: AppCtx,
    _d: tempfile::TempDir,
    a: i64, // Иванов, автор правки
    b: i64, // Петров, упоминаемый
    c: i64, // Сидорова, не упомянута
    conv: i64,
}

async fn world() -> W {
    let (ctx, d) = build_ctx().await;
    let a = seed_user(&ctx, "me_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "me_b", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "me_c", "Сидорова А.В.", "employee").await;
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

fn doc(text: &str, mention: Option<(i64, &str)>) -> String {
    let m = match mention {
        Some((id, label)) => format!(
            r#",{{"type":"mention","attrs":{{"kind":"user","userId":{id},"label":"{label}"}}}}"#
        ),
        None => String::new(),
    };
    format!(
        r#"{{"v":1,"doc":{{"type":"doc","content":[{{"type":"paragraph","content":[{{"type":"text","text":"{text}"}}{m}]}}]}}}}"#
    )
}

async fn send(w: &W, tag: &str) -> ImMessageDto {
    w.ctx
        .im
        .send_request(
            &ident(w.a, Role::Employee),
            &ImSendRequestDto {
                conversation_id: w.conv,
                client_msg_id: format!("me-{tag}"),
                text: None,
                doc: Some(doc("текст", None)),
                reply_to_id: None,
            },
        )
        .await
        .unwrap()
        .message
}

async fn edit(w: &W, id: i64, text: &str, mention: Option<(i64, &str)>) {
    w.ctx
        .im
        .edit(
            &ident(w.a, Role::Employee),
            &ImEditRequestDto {
                tables_supported: false,
                conversation_id: w.conv,
                message_id: id,
                text: None,
                doc: Some(doc(text, mention)),
            },
        )
        .await
        .unwrap();
}

async fn read_all(w: &W, who: i64) {
    let seq = im_support::last_seq(&w.ctx, w.conv).await;
    w.ctx
        .im
        .mark_read(&ident(who, Role::Employee), w.conv, seq)
        .await
        .unwrap();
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

async fn unseen(w: &W, who: i64, id: i64) -> Option<bool> {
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
        .into_iter()
        .find(|m| m.id == id)
        .map(|m| m.mention_unseen)
}

async fn seen_call(w: &W, who: i64) -> Result<(), AppError> {
    w.ctx
        .im
        .mentions_seen(
            &ident(who, Role::Employee),
            &ImMentionsSeenRequestDto {
                conversation_id: w.conv,
            },
        )
        .await
}

#[tokio::test]
async fn edit_adds_mention_to_read_message_counts_once_and_only_once() {
    let w = world().await;
    let m = send(&w, "1").await;
    read_all(&w, w.b).await;
    read_all(&w, w.c).await;
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 0);
    assert_eq!(unseen(&w, w.b, m.id).await, Some(false));

    edit(&w, m.id, "правка", Some((w.b, "Петров П.П."))).await;
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 1);
    assert_eq!(unseen(&w, w.b, m.id).await, Some(true));
    // Не упомянутая и автор правки.
    assert_eq!(summary(&w, w.c).await.unread_mention_count, 0);
    assert_eq!(unseen(&w, w.c, m.id).await, Some(false));
    assert_eq!(summary(&w, w.a).await.unread_mention_count, 0);
    assert_eq!(unseen(&w, w.a, m.id).await, Some(false));

    // Повторная правка с теми же упоминаниями - счётчик не растёт.
    edit(&w, m.id, "ещё правка", Some((w.b, "Петров П.П."))).await;
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 1);

    // Реакция и закреп счётчик не увеличивают.
    w.ctx
        .im
        .react(
            &ident(w.c, Role::Employee),
            &ImReactRequestDto {
                conversation_id: w.conv,
                message_id: m.id,
                emoji: "👍".into(),
                present: true,
            },
        )
        .await
        .unwrap();
    w.ctx
        .im
        .message_pin(
            &ident(w.a, Role::Employee),
            &ImMessagePinRequestDto {
                conversation_id: w.conv,
                message_id: Some(m.id),
            },
        )
        .await
        .unwrap();
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 1);
}

#[tokio::test]
async fn mentions_seen_clears_only_callers_rows_and_membership_is_required() {
    let w = world().await;
    let m = send(&w, "1").await;
    read_all(&w, w.b).await;
    read_all(&w, w.c).await;
    edit(&w, m.id, "правка", Some((w.b, "Петров П.П."))).await;
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 1);

    // Чужой вызов (участник без своих строк) чужие строки не трогает.
    seen_call(&w, w.c).await.unwrap();
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 1);
    assert_eq!(unseen(&w, w.b, m.id).await, Some(true));

    // Не участник беседы - отказ, строки целы.
    let outsider = seed_user(&w.ctx, "me_o", "Кузнецов К.К.", "employee").await;
    assert!(seen_call(&w, outsider).await.is_err());
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 1);

    // Свой вызов обнуляет счётчик и признак.
    seen_call(&w, w.b).await.unwrap();
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 0);
    assert_eq!(unseen(&w, w.b, m.id).await, Some(false));
    // Повторный вызов безвреден.
    seen_call(&w, w.b).await.unwrap();
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 0);
}

#[tokio::test]
async fn deleting_the_message_drops_the_pending_mention() {
    let w = world().await;
    let m = send(&w, "1").await;
    read_all(&w, w.b).await;
    edit(&w, m.id, "правка", Some((w.b, "Петров П.П."))).await;
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 1);
    w.ctx
        .im
        .delete(
            &ident(w.a, Role::Employee),
            &ImDeleteRequestDto {
                conversation_id: w.conv,
                message_id: m.id,
            },
        )
        .await
        .unwrap();
    assert_eq!(summary(&w, w.b).await.unread_mention_count, 0);
    assert_ne!(unseen(&w, w.b, m.id).await, Some(true));
    let left: i64 = w
        .ctx
        .writer
        .execute(move |conn| {
            Ok(conn
                .query_row(
                    "SELECT COUNT(*) FROM im_mention_unread WHERE message_id = ?1",
                    [m.id],
                    |r| r.get(0),
                )
                .unwrap())
        })
        .await
        .unwrap();
    assert_eq!(left, 0);
}

// ---------------------------------------------------------------------------
// 55.1-15 (G2): правка и упоминание отсутствующего.
// ---------------------------------------------------------------------------

/// Адресаты сообщения из `table` по возрастанию id.
async fn targets(w: &W, table: &'static str, message_id: i64) -> Vec<i64> {
    w.ctx
        .writer
        .execute(move |conn| {
            let mut st = conn
                .prepare(&format!(
                    "SELECT user_id FROM {table} WHERE message_id = ?1 ORDER BY user_id"
                ))
                .unwrap();
            let v = st
                .query_map([message_id], |r| r.get(0))
                .unwrap()
                .collect::<Result<Vec<i64>, _>>()
                .unwrap();
            Ok(v)
        })
        .await
        .unwrap()
}

async fn attention(w: &W, who: i64, id: i64) -> Option<String> {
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
        .into_iter()
        .find(|m| m.id == id)
        .and_then(|m| m.attention)
}

async fn remove(w: &W, who: i64) {
    w.ctx
        .im
        .member_remove(&ident(w.a, Role::Employee), w.conv, who)
        .await
        .unwrap();
}

async fn add_back(w: &W, who: i64) {
    w.ctx
        .im
        .members_add(&ident(w.a, Role::Employee), w.conv, &[who])
        .await
        .unwrap();
}

#[tokio::test]
async fn edit_adds_and_removes_absent_mention() {
    let w = world().await;
    let m = send(&w, "1").await;
    read_all(&w, w.b).await;
    remove(&w, w.b).await;

    edit(&w, m.id, "правка", Some((w.b, "x"))).await;
    assert!(targets(&w, "im_mentions", m.id).await.is_empty());
    assert!(targets(&w, "im_mention_unread", m.id).await.is_empty());
    assert_eq!(targets(&w, "im_mention_absent", m.id).await, vec![w.b]);

    edit(&w, m.id, "без упоминания", None).await;
    assert!(targets(&w, "im_mention_absent", m.id).await.is_empty());

    edit(&w, m.id, "снова", Some((w.b, "x"))).await;
    add_back(&w, w.b).await;
    assert_eq!(unseen(&w, w.b, m.id).await, Some(false));
    assert!(targets(&w, "im_mentions", m.id).await.is_empty());
}

#[tokio::test]
async fn edit_keeps_mention_delivered_before_exit() {
    let w = world().await;
    let m = send(&w, "1").await;
    edit(&w, m.id, "правка", Some((w.b, "x"))).await;
    assert_eq!(targets(&w, "im_mentions", m.id).await, vec![w.b]);
    remove(&w, w.b).await;

    edit(&w, m.id, "правка после выхода", Some((w.b, "x"))).await;
    assert_eq!(targets(&w, "im_mentions", m.id).await, vec![w.b]);
    assert!(targets(&w, "im_mention_absent", m.id).await.is_empty());
    // Счётчик после повторного добавления обнуляет курсор; повод на сообщении остаётся.
    add_back(&w, w.b).await;
    assert_eq!(attention(&w, w.b, m.id).await.as_deref(), Some("mention"));
}
