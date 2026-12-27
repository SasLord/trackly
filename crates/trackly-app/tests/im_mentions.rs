//! Серверные признаки внимания: упоминание, @все, ответ, добавление в комнату,
//! правка, удаление, счётчик и lastRev (Phase 51-08; ALR-02/05/06/11, D-04..D-06, D-13, D-30).
//! Имена вымышленные.

mod im_support;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use im_support::{
    build_ctx, cookie, count_messages, drain, ident, seed_everyone, seed_room, seed_user,
};
use serde_json::{json, Value};
use tower::ServiceExt;
use trackly_app::context::AppCtx;
use trackly_app::dto::im::{
    ImConversationDto, ImEditRequestDto, ImHistoryRequestDto, ImMessageDto, ImReactRequestDto,
    ImSendRequestDto,
};
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::im_hub::ImSignal;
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

// ---------------------------------------------------------------------------
// 55.1-15 (G2): упоминание отсутствующего принимается, не доставляется и
// запоминается.
// ---------------------------------------------------------------------------

/// Адресаты из `table` (`im_mentions` или `im_mention_absent`) по возрастанию id.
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

async fn listed(w: &W, who: i64) -> bool {
    w.ctx
        .im
        .list(&ident(who, Role::Employee))
        .await
        .unwrap()
        .conversations
        .iter()
        .any(|c| c.id == w.conv)
}

#[tokio::test]
async fn t12_absent_mention_is_accepted_remembered_and_not_delivered() {
    let w = world().await;
    let never = seed_user(&w.ctx, "mn_n", "Козлов К.К.", "employee").await;
    let author = ident(w.a, Role::Employee);
    // B вышел сам, C исключён, never не состоял.
    w.ctx
        .im
        .leave(&ident(w.b, Role::Employee), w.conv)
        .await
        .unwrap();
    w.ctx.im.member_remove(&author, w.conv, w.c).await.unwrap();
    let mut rx = w.ctx.im_hub.subscribe(never);
    let m = send_doc(
        &w,
        w.a,
        Role::Employee,
        "1",
        &[
            user_node(w.b, "x"),
            user_node(w.c, "x"),
            user_node(never, "x"),
        ],
        None,
    )
    .await
    .expect("сообщение уходит");
    // Подпись по-прежнему из users.
    assert!(m.body_text.contains("Козлов К.К."), "{}", m.body_text);
    assert!(targets(&w, "im_mentions", m.id).await.is_empty());
    assert_eq!(
        targets(&w, "im_mention_absent", m.id).await,
        vec![w.b, w.c, never]
    );
    // T-55.1-33: ни сигнала, ни доступа.
    assert_eq!(drain(&mut rx), Vec::<ImSignal>::new());
    assert!(!listed(&w, never).await);
    let denied = w
        .ctx
        .im
        .history(
            &ident(never, Role::Employee),
            &ImHistoryRequestDto {
                conversation_id: w.conv,
                ..Default::default()
            },
        )
        .await;
    assert!(
        matches!(denied, Err(AppError::NotFound { .. })),
        "{denied:?}"
    );
    // После возвращения повода нет.
    w.ctx
        .im
        .members_add(&author, w.conv, &[w.b, w.c, never])
        .await
        .unwrap();
    for who in [w.b, w.c, never] {
        assert_eq!(seen(&w, who, m.id).await.attention, None);
    }
    for who in [w.b, w.c] {
        // Единственный возможный повод - системная строка о добавлении, не упоминание.
        assert!(history(&w, who)
            .await
            .iter()
            .all(|x| x.attention.as_deref() != Some("mention")));
    }
    assert_eq!(targets(&w, "im_mentions", m.id).await, Vec::<i64>::new());
}

#[tokio::test]
async fn t13_mixed_mention_splits_and_replay_keeps_the_mark() {
    let w = world().await;
    w.ctx
        .im
        .member_remove(&ident(w.a, Role::Employee), w.conv, w.c)
        .await
        .unwrap();
    let nodes = [user_node(w.b, "x"), user_node(w.c, "x")];
    let m = send_doc(&w, w.a, Role::Employee, "1", &nodes, None)
        .await
        .unwrap();
    assert_eq!(
        seen(&w, w.b, m.id).await.attention.as_deref(),
        Some("mention")
    );
    assert_eq!(targets(&w, "im_mentions", m.id).await, vec![w.b]);
    assert_eq!(targets(&w, "im_mention_absent", m.id).await, vec![w.c]);
    // Повтор после возвращения адресата пометку не пересчитывает.
    w.ctx
        .im
        .members_add(&ident(w.a, Role::Employee), w.conv, &[w.c])
        .await
        .unwrap();
    let again = send_doc(&w, w.a, Role::Employee, "1", &nodes, None)
        .await
        .unwrap();
    assert_eq!(again.id, m.id);
    assert_eq!(targets(&w, "im_mentions", m.id).await, vec![w.b]);
    assert_eq!(targets(&w, "im_mention_absent", m.id).await, vec![w.c]);
    // Удаление сообщения чистит пометку.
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
    assert!(targets(&w, "im_mention_absent", m.id).await.is_empty());
}

#[tokio::test]
async fn t14_unknown_user_is_rejected_without_a_message() {
    let w = world().await;
    let before = count_messages(&w.ctx, w.conv).await;
    let r = send_doc(
        &w,
        w.a,
        Role::Employee,
        "1",
        &[user_node(w.b, "x"), user_node(999_999, "x")],
        None,
    )
    .await;
    match r {
        Err(AppError::Validation { field, message }) => {
            assert_eq!(field, "doc");
            assert_eq!(message, "упомянут неизвестный пользователь");
        }
        other => panic!("ожидалась ошибка проверки: {other:?}"),
    }
    assert_eq!(count_messages(&w.ctx, w.conv).await, before);
}

#[tokio::test]
async fn t15_dialog_mention_of_outsider_is_accepted_and_not_delivered() {
    let w = world().await;
    let dialog = w
        .ctx
        .im
        .open_dialog(&ident(w.a, Role::Employee), w.b)
        .await
        .unwrap()
        .id;
    let m = w
        .ctx
        .im
        .send_request(
            &ident(w.a, Role::Employee),
            &ImSendRequestDto {
                conversation_id: dialog,
                client_msg_id: "dlg-1".into(),
                text: None,
                doc: Some(doc_with(&[user_node(w.c, "x"), user_node(w.b, "x")])),
                reply_to_id: None,
            },
        )
        .await
        .unwrap()
        .message;
    assert_eq!(targets(&w, "im_mentions", m.id).await, vec![w.b]);
    assert_eq!(targets(&w, "im_mention_absent", m.id).await, vec![w.c]);
    let outsider = w
        .ctx
        .im
        .list(&ident(w.c, Role::Employee))
        .await
        .unwrap()
        .conversations;
    assert!(outsider.iter().all(|c| c.id != dialog));
}

// ---------------------------------------------------------------------------
// G2: пометка об отсутствующих у отправителя и «Скрыть» (маршруты HTTP).
// ---------------------------------------------------------------------------

/// Ответ маршрута. Всё, кроме 401, обязано быть JSON: иначе это spa_fallback.
async fn post(ctx: &AppCtx, name: &str, ck: &str, body: Value) -> (StatusCode, Value) {
    let app = build_router(
        ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    );
    let req = Request::builder()
        .method("POST")
        .uri(format!("/api/v1/{name}"))
        .header("content-type", "application/json")
        .header("cookie", ck)
        .body(Body::from(body.to_string()))
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    let st = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap();
    let v = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| panic!("{name}: ожидался JSON, статус {st}"));
    (st, v)
}

async fn notices(ctx: &AppCtx, ck: &str, conv: i64) -> Value {
    let (st, v) = post(
        ctx,
        "im_mention_notices",
        ck,
        json!({ "conversationId": conv }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    v["notices"].clone()
}

async fn hide(ctx: &AppCtx, ck: &str, conv: i64, message_id: i64) -> StatusCode {
    post(
        ctx,
        "im_mention_notice_hide",
        ck,
        json!({ "conversationId": conv, "messageId": message_id }),
    )
    .await
    .0
}

fn notice_signal(conv: i64) -> ImSignal {
    ImSignal::StateChanged {
        conversation_id: Some(conv),
        scope: "mention_notice".to_string(),
    }
}

/// B вышел, C исключён; автор A упомянул обоих.
async fn absent_pair(w: &W) -> i64 {
    w.ctx
        .im
        .leave(&ident(w.b, Role::Employee), w.conv)
        .await
        .unwrap();
    w.ctx
        .im
        .member_remove(&ident(w.a, Role::Employee), w.conv, w.c)
        .await
        .unwrap();
    send_doc(
        w,
        w.a,
        Role::Employee,
        "abs",
        &[user_node(w.c, "x"), user_node(w.b, "x")],
        None,
    )
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn mention_notice_is_visible_to_the_author_only() {
    let w = world().await;
    let admin = seed_user(&w.ctx, "mn_adm", "Орлов О.О.", "admin").await;
    let other = seed_user(&w.ctx, "mn_o", "Зайцев З.З.", "employee").await;
    w.ctx
        .im
        .members_add(&ident(w.a, Role::Employee), w.conv, &[admin, other])
        .await
        .unwrap();
    let id = absent_pair(&w).await;
    let a = cookie(&w.ctx, w.a, Role::Employee).await;
    assert_eq!(
        notices(&w.ctx, &a, w.conv).await,
        json!([{ "messageId": id, "fullNames": ["Петров П.П.", "Сидорова А.В."] }])
    );
    for ck in [
        cookie(&w.ctx, other, Role::Employee).await,
        cookie(&w.ctx, admin, Role::Admin).await,
    ] {
        assert_eq!(notices(&w.ctx, &ck, w.conv).await, json!([]));
    }
    // Вышедший отправитель - пустой список.
    w.ctx
        .im
        .leave(&ident(w.a, Role::Employee), w.conv)
        .await
        .unwrap();
    assert_eq!(notices(&w.ctx, &a, w.conv).await, json!([]));
}

#[tokio::test]
async fn mention_notice_refuses_outsider_and_system_account() {
    let w = world().await;
    let stranger = seed_user(&w.ctx, "mn_s", "Козлов К.К.", "employee").await;
    let id = absent_pair(&w).await;
    let ck = cookie(&w.ctx, stranger, Role::Employee).await;
    let body = json!({ "conversationId": w.conv });
    let (st, v) = post(&w.ctx, "im_mention_notices", &ck, body).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{v}");
    assert_eq!(hide(&w.ctx, &ck, w.conv, id).await, StatusCode::NOT_FOUND);

    let room = seed_everyone(&w.ctx, w.a, "Общая").await;
    let system: i64 = w
        .ctx
        .readers
        .acquire()
        .query_row("SELECT id FROM users WHERE is_system = 1", [], |r| r.get(0))
        .expect("системная запись");
    let ck = cookie(&w.ctx, system, Role::Admin).await;
    let (st, v) = post(
        &w.ctx,
        "im_mention_notices",
        &ck,
        json!({ "conversationId": room }),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{v}");
}

#[tokio::test]
async fn mention_notice_hide_reaches_every_session_of_the_author_only() {
    let w = world().await;
    let id = absent_pair(&w).await;
    let first = cookie(&w.ctx, w.a, Role::Employee).await;
    let second = cookie(&w.ctx, w.a, Role::Employee).await;
    w.ctx
        .im
        .members_add(&ident(w.a, Role::Employee), w.conv, &[w.b])
        .await
        .unwrap();
    let mut mine = w.ctx.im_hub.subscribe(w.a);
    let mut theirs = w.ctx.im_hub.subscribe(w.b);
    assert_eq!(hide(&w.ctx, &first, w.conv, id).await, StatusCode::OK);
    assert_eq!(notices(&w.ctx, &second, w.conv).await, json!([]));
    assert_eq!(drain(&mut mine), vec![notice_signal(w.conv)]);
    assert_eq!(drain(&mut theirs), Vec::<ImSignal>::new());
    // Повтор - успех без сигнала.
    assert_eq!(hide(&w.ctx, &first, w.conv, id).await, StatusCode::OK);
    assert_eq!(drain(&mut mine), Vec::<ImSignal>::new());
}

#[tokio::test]
async fn mention_notice_hide_rejects_foreign_message_and_conversation() {
    let w = world().await;
    let id = absent_pair(&w).await;
    w.ctx
        .im
        .members_add(&ident(w.a, Role::Employee), w.conv, &[w.b])
        .await
        .unwrap();
    let b = cookie(&w.ctx, w.b, Role::Employee).await;
    assert_eq!(hide(&w.ctx, &b, w.conv, id).await, StatusCode::NOT_FOUND);
    let other = seed_room(&w.ctx, w.a, "Другая", &[w.b]).await;
    let a = cookie(&w.ctx, w.a, Role::Employee).await;
    assert_eq!(hide(&w.ctx, &a, other, id).await, StatusCode::NOT_FOUND);
    assert_eq!(notices(&w.ctx, &a, other).await, json!([]));
    assert_eq!(notices(&w.ctx, &a, w.conv).await[0]["messageId"], json!(id));
}

#[tokio::test]
async fn mention_notice_returns_after_a_new_absent_user_and_skips_deleted() {
    let w = world().await;
    let id = absent_pair(&w).await;
    let a = cookie(&w.ctx, w.a, Role::Employee).await;
    assert_eq!(hide(&w.ctx, &a, w.conv, id).await, StatusCode::OK);
    let never = seed_user(&w.ctx, "mn_n", "Козлов К.К.", "employee").await;
    let nodes = [
        user_node(w.b, "x"),
        user_node(w.c, "x"),
        user_node(never, "x"),
    ];
    w.ctx
        .im
        .edit(
            &ident(w.a, Role::Employee),
            &ImEditRequestDto {
                conversation_id: w.conv,
                message_id: id,
                text: None,
                doc: Some(doc_with(&nodes)),
                tables_supported: true,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        notices(&w.ctx, &a, w.conv).await[0]["fullNames"],
        json!(["Козлов К.К.", "Петров П.П.", "Сидорова А.В."])
    );
    w.ctx
        .im
        .delete(
            &ident(w.a, Role::Employee),
            &trackly_app::dto::im::ImDeleteRequestDto {
                conversation_id: w.conv,
                message_id: id,
            },
        )
        .await
        .unwrap();
    assert_eq!(notices(&w.ctx, &a, w.conv).await, json!([]));
}
