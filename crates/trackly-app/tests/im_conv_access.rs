//! Доступ на путях сообщений (Фаза 55-05, RCH-02): посторонний не отличает чужую беседу
//! от несуществующей, а WS-сигналы получают только имеющие доступ. Имена вымышленные.

use axum::http::StatusCode;
use rusqlite::types::Value as Sql;
use serde_json::{json, Value};
use tokio::sync::broadcast::Receiver;

use trackly_app::context::AppCtx;
use trackly_app::dto::printer::{RequestChatScope, WsEvent};
use trackly_app::services::im_hub::ImSignal;
use trackly_core::auth::{Identity, Role};
use trackly_infra::error_conversions::map_rusqlite;

mod chat_support;
mod im_support;
use chat_support::{add_participant, seed_request};
use im_support::http::post;
use im_support::{
    build_ctx, cookie, count_messages, create_announcement_conversation,
    create_request_conversation, drain, ident, seed_room, seed_user,
};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    manager: i64,
    author: i64,
    participant: i64,
    outsider: i64,
    ck_manager: String,
    ck_author: String,
    ck_participant: String,
    ck_outsider: String,
    request: i64,
    conv: i64,
}

async fn world_with(status: &str) -> World {
    let (ctx, dir) = build_ctx().await;
    let manager = seed_user(&ctx, "ca_manager", "Петров П.П.", "manager").await;
    let author = seed_user(&ctx, "ca_author", "Сидоров С.С.", "employee").await;
    let participant = seed_user(&ctx, "ca_part", "Орлов О.О.", "employee").await;
    let outsider = seed_user(&ctx, "ca_out", "Белов Б.Б.", "employee").await;
    let request = seed_request(&ctx, author, "repair", status).await;
    add_participant(&ctx, request, participant).await;
    let conv = create_request_conversation(&ctx, request, author).await;
    World {
        ck_manager: cookie(&ctx, manager, Role::Manager).await,
        ck_author: cookie(&ctx, author, Role::Employee).await,
        ck_participant: cookie(&ctx, participant, Role::Employee).await,
        ck_outsider: cookie(&ctx, outsider, Role::Employee).await,
        ctx,
        _dir: dir,
        manager,
        author,
        participant,
        outsider,
        request,
        conv,
    }
}

async fn world() -> World {
    world_with("open").await
}

async fn exec(ctx: &AppCtx, sql: &'static str, params: Vec<Sql>) {
    ctx.writer
        .execute(move |conn| {
            conn.execute(sql, rusqlite::params_from_iter(params))
                .map_err(map_rusqlite)
        })
        .await
        .expect("exec");
}

/// Сообщение прямо в БД (в обход сервиса): id строки.
async fn raw_message(ctx: &AppCtx, conv: i64, author: i64) -> i64 {
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE im_conversations SET last_seq = last_seq + 1 WHERE id = ?1",
                [conv],
            )
            .map_err(map_rusqlite)?;
            conn.execute(
                "INSERT INTO im_messages (conversation_id, seq, rev, kind, author_user_id, \
                 body_json, body_text, created_at_utc) \
                 SELECT id, last_seq, last_seq, 'text', ?2, ?3, 'сообщение', 1700000000 \
                 FROM im_conversations WHERE id = ?1",
                rusqlite::params![
                    conv,
                    author,
                    r#"{"v":1,"doc":{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"сообщение"}]}]}}"#
                ],
            )
            .map_err(map_rusqlite)?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("raw message")
}

async fn stray_member(ctx: &AppCtx, conv: i64, user: i64) {
    exec(
        ctx,
        "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc, visible_from_seq) \
         VALUES (?1, ?2, 'member', 1700000000, 0)",
        vec![conv.into(), user.into()],
    )
    .await;
}

async fn send(w: &World, ck: &str, conv: i64, cid: &str, text: &str) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": conv, "clientMsgId": cid, "text": text }),
    )
    .await
}

async fn sent_id(w: &World, ck: &str, cid: &str) -> i64 {
    let (st, r) = send(w, ck, w.conv, cid, "текст").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["message"]["id"].as_i64().expect("id")
}

async fn react(w: &World, ck: &str, conv: i64, mid: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_react",
        ck,
        json!({ "conversationId": conv, "messageId": mid, "emoji": "👍", "present": true }),
    )
    .await
}

async fn edit(w: &World, ck: &str, conv: i64, mid: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_edit",
        ck,
        json!({ "conversationId": conv, "messageId": mid, "text": "правка" }),
    )
    .await
}

async fn delete(w: &World, ck: &str, conv: i64, mid: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_delete",
        ck,
        json!({ "conversationId": conv, "messageId": mid }),
    )
    .await
}

async fn history(w: &World, ck: &str, conv: i64) -> (StatusCode, Value) {
    post(&w.ctx, "im_history", ck, json!({ "conversationId": conv })).await
}

async fn forward(w: &World, ck: &str, src: i64, mid: i64, target: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_forward",
        ck,
        json!({
            "sourceConversationId": src,
            "messageId": mid,
            "targets": [{ "conversationId": target, "clientMsgId": "fw-000001" }],
        }),
    )
    .await
}

/// Запросы всех путей сообщений к беседе `conv` и сообщению `mid`.
fn message_requests(conv: i64, mid: i64, room: i64) -> Vec<(&'static str, Value)> {
    vec![
        ("im_history", json!({ "conversationId": conv })),
        (
            "im_message_info",
            json!({ "conversationId": conv, "messageId": mid }),
        ),
        (
            "im_send",
            json!({ "conversationId": conv, "clientMsgId": "o-000001", "text": "чужое" }),
        ),
        (
            "im_edit",
            json!({ "conversationId": conv, "messageId": mid, "text": "чужое" }),
        ),
        (
            "im_delete",
            json!({ "conversationId": conv, "messageId": mid }),
        ),
        (
            "im_react",
            json!({ "conversationId": conv, "messageId": mid, "emoji": "👍", "present": true }),
        ),
        (
            "im_message_pin",
            json!({ "conversationId": conv, "messageId": mid }),
        ),
        (
            "im_forward",
            json!({
                "sourceConversationId": conv,
                "messageId": mid,
                "targets": [{ "conversationId": room, "clientMsgId": "o-000002" }],
            }),
        ),
        (
            "im_mark_read",
            json!({ "conversationId": conv, "upToSeq": 1 }),
        ),
    ]
}

async fn answers(
    w: &World,
    ck: &str,
    requests: &[(&'static str, Value)],
) -> Vec<(&'static str, StatusCode, Value)> {
    let mut out = Vec::new();
    for (name, body) in requests {
        let (st, r) = post(&w.ctx, name, ck, body.clone()).await;
        out.push((*name, st, r));
    }
    out
}

/// Ответ по чужой беседе обязан совпасть с ответом после удаления её строки.
async fn assert_same_as_missing(w: &World, ck: &str, user: i64, conv: i64) {
    let mid = raw_message(&w.ctx, conv, user).await;
    let room = seed_room(&w.ctx, user, "Своя", &[w.manager]).await;
    // Подброшенная строка участника не открывает доступа.
    stray_member(&w.ctx, conv, user).await;
    let requests = message_requests(conv, mid, room);
    let foreign = answers(w, ck, &requests).await;
    let before = count_messages(&w.ctx, conv).await;
    assert_eq!(before, 1, "чужая беседа не изменилась");
    exec(
        &w.ctx,
        "DELETE FROM im_conversations WHERE id = ?1",
        vec![conv.into()],
    )
    .await;
    let missing = answers(w, ck, &requests).await;
    assert_eq!(foreign, missing);
    for (name, st, r) in &foreign {
        assert_eq!(*st, StatusCode::NOT_FOUND, "{name}: {r}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn outsider_request_conversation_equals_missing() {
    let w = world().await;
    assert_same_as_missing(&w, &w.ck_outsider, w.outsider, w.conv).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn announcement_equals_missing_for_anyone() {
    let w = world().await;
    let ann = create_announcement_conversation(&w.ctx, w.manager).await;
    assert_same_as_missing(&w, &w.ck_outsider, w.outsider, ann).await;
    let admin = seed_user(&w.ctx, "ca_admin", "Иванов И.И.", "admin").await;
    let ck = cookie(&w.ctx, admin, Role::Admin).await;
    let ann = create_announcement_conversation(&w.ctx, admin).await;
    assert_same_as_missing(&w, &ck, admin, ann).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn outsider_sync_and_forward_target_reveal_nothing() {
    let w = world().await;
    raw_message(&w.ctx, w.conv, w.author).await;
    let room = seed_room(&w.ctx, w.outsider, "Своя", &[w.manager]).await;
    let (st, r) = send(&w, &w.ck_outsider, room, "r-000001", "своё").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let mid = r["message"]["id"].as_i64().unwrap();
    let (st, r) = post(
        &w.ctx,
        "im_sync",
        &w.ck_outsider,
        json!({ "cursors": [{ "conversationId": w.conv, "rev": 0 }], "conversationIds": [w.conv] }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["conversations"], json!([]), "{r}");

    let foreign = forward(&w, &w.ck_outsider, room, mid, w.conv).await;
    assert_eq!(foreign.0, StatusCode::OK, "{}", foreign.1);
    assert_eq!(foreign.1["results"][0]["error"], json!("Беседа не найдена"));
    assert_eq!(count_messages(&w.ctx, w.conv).await, 1);
    exec(
        &w.ctx,
        "DELETE FROM im_conversations WHERE id = ?1",
        vec![w.conv.into()],
    )
    .await;
    let missing = forward(&w, &w.ck_outsider, room, mid, w.conv).await;
    assert_eq!(foreign, missing);
}

/// Слушатель сигналов заявки (Фаза 56): `WsEvent`, видимые этому пользователю. Канал
/// `ImHub` для заявки обязан молчать, это проверяет каждый [`Ear::heard`].
struct Ear {
    who: Identity,
    hub: Receiver<ImSignal>,
    ws: Receiver<WsEvent>,
}

impl Ear {
    fn new(ctx: &AppCtx, id: i64, role: Role) -> Self {
        Self {
            who: ident(id, role),
            hub: ctx.im_hub.subscribe(id),
            ws: ctx.ws_broadcast.subscribe(),
        }
    }

    fn heard(&mut self) -> Vec<WsEvent> {
        assert_eq!(drain(&mut self.hub), vec![], "заявка сигналит в ImHub");
        std::iter::from_fn(|| self.ws.try_recv().ok())
            .filter(|e| e.is_visible_to(&self.who))
            .collect()
    }
}

struct Ears {
    manager: Ear,
    author: Ear,
    participant: Ear,
    outsider: Ear,
}

fn listen(w: &World) -> Ears {
    Ears {
        manager: Ear::new(&w.ctx, w.manager, Role::Manager),
        author: Ear::new(&w.ctx, w.author, Role::Employee),
        participant: Ear::new(&w.ctx, w.participant, Role::Employee),
        outsider: Ear::new(&w.ctx, w.outsider, Role::Employee),
    }
}

fn changed(events: &[WsEvent], conv: i64) -> bool {
    events.iter().any(
        |e| matches!(e, WsEvent::RequestChatChanged { conversation_id, .. } if *conversation_id == conv),
    )
}

fn reaction_scope(events: &[WsEvent]) -> bool {
    events.iter().any(|e| {
        matches!(
            e,
            WsEvent::RequestChatState {
                scope: RequestChatScope::Reaction,
                ..
            }
        )
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn author_without_membership_reads_and_writes() {
    let w = world().await;
    stray_member(&w.ctx, w.conv, w.outsider).await;
    let mut ears = listen(&w);
    let mid = sent_id(&w, &w.ck_author, "a-000001").await;
    assert!(changed(&ears.author.heard(), w.conv));
    assert!(changed(&ears.manager.heard(), w.conv));
    assert!(changed(&ears.participant.heard(), w.conv));
    assert!(ears.outsider.heard().is_empty(), "постороннему ни одного");

    let (st, r) = history(&w, &w.ck_author, w.conv).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["messages"][0]["id"], json!(mid));
    let (st, r) = edit(&w, &w.ck_author, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = react(&w, &w.ck_author, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = post(
        &w.ctx,
        "im_mark_read",
        &w.ck_author,
        json!({ "conversationId": w.conv, "upToSeq": 1 }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = delete(&w, &w.ck_author, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert!(ears.outsider.heard().is_empty(), "постороннему ни одного");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn removed_participant_loses_access_and_signals() {
    let w = world().await;
    let mine = sent_id(&w, &w.ck_participant, "p-000001").await;
    let authors = sent_id(&w, &w.ck_author, "a-000002").await;
    let mut ears = listen(&w);
    exec(
        &w.ctx,
        "DELETE FROM request_participants WHERE request_id = ?1 AND user_id = ?2",
        vec![w.request.into(), w.participant.into()],
    )
    .await;
    let (st, r) = send(&w, &w.ck_participant, w.conv, "p-000002", "ещё").await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{r}");

    let (st, r) = react(&w, &w.ck_manager, w.conv, mine).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let got = ears.participant.heard();
    assert!(got.is_empty(), "снятому ни одного сигнала: {got:?}");
    assert!(changed(&ears.author.heard(), w.conv));

    let (st, r) = react(&w, &w.ck_manager, w.conv, authors).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert!(reaction_scope(&ears.author.heard()), "владельцу - reaction");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn closed_request_is_read_only() {
    let w = world().await;
    let mid = sent_id(&w, &w.ck_author, "a-000003").await;
    exec(
        &w.ctx,
        "UPDATE requests SET status = 'completed' WHERE id = ?1",
        vec![w.request.into()],
    )
    .await;
    let (st, r) = history(&w, &w.ck_author, w.conv).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    for (name, (st, r)) in [
        (
            "send",
            send(&w, &w.ck_author, w.conv, "a-000004", "ещё").await,
        ),
        ("edit", edit(&w, &w.ck_author, w.conv, mid).await),
        ("delete", delete(&w, &w.ck_author, w.conv, mid).await),
        ("react", react(&w, &w.ck_author, w.conv, mid).await),
    ] {
        assert_eq!(st, StatusCode::FORBIDDEN, "{name}: {r}");
    }
    // Повтор уже сохранённой отправки отвечает оригиналом (D-11).
    let (st, r) = send(&w, &w.ck_author, w.conv, "a-000003", "текст").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["replay"], json!(true));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn request_kind_policy_applies_to_insiders() {
    let w = world().await;
    let mid = sent_id(&w, &w.ck_author, "a-000005").await;
    let room = seed_room(&w.ctx, w.author, "Общая", &[w.manager]).await;

    // D-15 ф.56: из заявки пересылают, в заявку нет.
    let before = count_messages(&w.ctx, room).await;
    let (st, r) = forward(&w, &w.ck_author, w.conv, mid, room).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["results"][0]["ok"], json!(true), "{r}");
    assert_eq!(count_messages(&w.ctx, room).await, before + 1);

    let (st, r) = send(&w, &w.ck_author, room, "r-000002", "из комнаты").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let from_room = r["message"]["id"].as_i64().unwrap();
    let (st, r) = forward(&w, &w.ck_author, room, from_room, w.conv).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(
        r["results"][0]["error"],
        json!("В эту беседу нельзя писать")
    );
    assert_eq!(count_messages(&w.ctx, w.conv).await, 1);

    let (st, r) = post(
        &w.ctx,
        "im_message_pin",
        &w.ck_author,
        json!({ "conversationId": w.conv, "messageId": mid }),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{r}");

    let doc = format!(
        r#"{{"v":1,"doc":{{"type":"doc","content":[{{"type":"paragraph","content":[{{"type":"mention","attrs":{{"kind":"user","userId":{},"label":"Белов Б.Б."}}}}]}}]}}}}"#,
        w.outsider
    );
    // Подброшенная строка участника не делает упоминание постороннего допустимым.
    stray_member(&w.ctx, w.conv, w.outsider).await;
    for (name, body) in [
        (
            "im_send",
            json!({ "conversationId": w.conv, "clientMsgId": "a-000006", "doc": doc }),
        ),
        (
            "im_edit",
            json!({ "conversationId": w.conv, "messageId": mid, "doc": doc }),
        ),
    ] {
        let (st, r) = post(&w.ctx, name, &w.ck_author, body).await;
        assert_eq!(r["details"]["field"], json!("doc"), "{name} {st}: {r}");
    }

    let (st, r) = post(
        &w.ctx,
        "im_message_info",
        &w.ck_author,
        json!({ "conversationId": w.conv, "messageId": mid }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["readers"], json!([]), "{r}");
    // Не читал участник; Менеджеры, не занимавшиеся заявкой, не числятся (D-07 ф.56).
    let unread = r["unread"].as_array().expect("unread");
    assert_eq!(unread.len(), 1, "{r}");
    assert_eq!(unread[0]["userId"], json!(w.participant), "{r}");
}

// ---- Фаза 55-06: личное состояние и черновики ----

/// Запросы путей личного состояния к беседе `conv` и сообщению `mid`.
fn state_requests(conv: i64, mid: i64) -> Vec<(&'static str, Value)> {
    vec![
        ("im_pin", json!({ "conversationId": conv, "pinned": true })),
        ("im_pin", json!({ "conversationId": conv, "pinned": false })),
        ("im_mute", json!({ "conversationId": conv, "muted": true })),
        ("im_hide", json!({ "conversationId": conv })),
        (
            "im_draft_put",
            json!({ "conversationId": conv, "body": "чужое" }),
        ),
        (
            "im_reactions_seen",
            json!({ "conversationId": conv, "messageIds": [mid] }),
        ),
        ("im_mentions_seen", json!({ "conversationId": conv })),
    ]
}

/// Как [`assert_same_as_missing`], но для произвольных запросов и с подброшенной
/// строкой участника.
async fn assert_requests_same_as_missing(
    w: &World,
    ck: &str,
    user: i64,
    conv: i64,
    requests: &[(&'static str, Value)],
    entity: &str,
) {
    stray_member(&w.ctx, conv, user).await;
    let foreign = answers(w, ck, requests).await;
    exec(
        &w.ctx,
        "DELETE FROM im_conversations WHERE id = ?1",
        vec![conv.into()],
    )
    .await;
    let missing = answers(w, ck, requests).await;
    assert_eq!(foreign, missing);
    for (name, st, r) in &foreign {
        assert_eq!(*st, StatusCode::NOT_FOUND, "{name}: {r}");
        assert_eq!(r["details"]["entity"], json!(entity), "{name}: {r}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn state_paths_equal_missing_for_outsider() {
    let w = world().await;
    let mid = raw_message(&w.ctx, w.conv, w.author).await;
    let requests = state_requests(w.conv, mid);
    assert_requests_same_as_missing(
        &w,
        &w.ck_outsider,
        w.outsider,
        w.conv,
        &requests,
        "im_conversation",
    )
    .await;
    let ann = create_announcement_conversation(&w.ctx, w.manager).await;
    let mid = raw_message(&w.ctx, ann, w.manager).await;
    let requests = state_requests(ann, mid);
    assert_requests_same_as_missing(
        &w,
        &w.ck_outsider,
        w.outsider,
        ann,
        &requests,
        "im_conversation",
    )
    .await;
}

async fn call(w: &World, name: &str, ck: &str, body: Value) -> (StatusCode, Value) {
    post(&w.ctx, name, ck, body).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn request_insider_personal_state() {
    let w = world().await;
    let mid = sent_id(&w, &w.ck_participant, "s-000001").await;
    sent_id(&w, &w.ck_author, "s-000002").await;
    let conv = w.conv;

    let (st, r) = call(
        &w,
        "im_mute",
        &w.ck_participant,
        json!({ "conversationId": conv, "muted": true }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = call(
        &w,
        "im_mark_read",
        &w.ck_participant,
        json!({ "conversationId": conv, "upToSeq": 2 }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["muted"], json!(true), "{r}");
    assert_eq!(r["lastReadSeq"], json!(2), "{r}");
    assert_eq!(r["readOnly"], json!(false), "{r}");

    for (name, body) in [
        ("im_pin", json!({ "conversationId": conv, "pinned": true })),
        ("im_pin", json!({ "conversationId": conv, "pinned": false })),
        ("im_hide", json!({ "conversationId": conv })),
    ] {
        let (st, r) = call(&w, name, &w.ck_participant, body).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{name}: {r}");
    }
    for (name, body) in [
        (
            "im_reactions_seen",
            json!({ "conversationId": conv, "messageIds": [mid] }),
        ),
        ("im_mentions_seen", json!({ "conversationId": conv })),
    ] {
        let (st, r) = call(&w, name, &w.ck_participant, body).await;
        assert_eq!(st, StatusCode::OK, "{name}: {r}");
    }
    // D-01: личное состояние не делает участником комнаты.
    let members: i64 = w
        .ctx
        .readers
        .acquire()
        .query_row(
            "SELECT COUNT(*) FROM im_members WHERE conversation_id = ?1",
            [conv],
            |r| r.get(0),
        )
        .expect("count");
    assert_eq!(members, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn request_drafts_follow_write_right() {
    let w = world().await;
    let put = json!({ "conversationId": w.conv, "body": "заготовка" });
    let (st, r) = call(&w, "im_draft_put", &w.ck_author, put.clone()).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    // Черновик сохранён, но в общем списке его нет: отдаёт `request_chat_open` (56-10).
    let stored: String = w
        .ctx
        .readers
        .acquire()
        .query_row(
            "SELECT body FROM im_drafts WHERE conversation_id = ?1 AND user_id = ?2",
            [w.conv, w.author],
            |r| r.get(0),
        )
        .expect("черновик");
    assert_eq!(stored, "заготовка");
    let (st, r) = call(&w, "im_draft_list", &w.ck_author, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["drafts"], json!([]), "{r}");

    exec(
        &w.ctx,
        "UPDATE requests SET status = 'completed' WHERE id = ?1",
        vec![w.request.into()],
    )
    .await;
    let (st, r) = call(&w, "im_draft_put", &w.ck_author, put).await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{r}");
    let (st, r) = call(&w, "im_draft_list", &w.ck_author, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["drafts"], json!([]), "{r}");
    let (st, r) = call(
        &w,
        "im_mark_read",
        &w.ck_author,
        json!({ "conversationId": w.conv, "upToSeq": 1 }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["readOnly"], json!(true), "{r}");
}

/// Списки не выдают беседу заявки ни постороннему с подброшенной строкой
/// участника, ни имеющему доступ (допущение A1).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn request_conversation_is_not_listed() {
    let w = world().await;
    let (st, r) = send(&w, &w.ck_participant, w.conv, "l-000001", "квитанция").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let mid = r["message"]["id"].as_i64().expect("id");
    let (st, r) = react(&w, &w.ck_manager, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = call(
        &w,
        "im_draft_put",
        &w.ck_participant,
        json!({ "conversationId": w.conv, "body": "заготовка" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let paths = [
        ("im_list", "conversations", json!({})),
        ("im_search", "items", json!({ "query": "квитанция" })),
    ];
    for ck in [&w.ck_participant, &w.ck_author, &w.ck_manager] {
        for (name, key, body) in &paths {
            let (st, r) = call(&w, name, ck, body.clone()).await;
            assert_eq!(st, StatusCode::OK, "{name}: {r}");
            assert_eq!(r[*key], json!([]), "{name}: {r}");
        }
    }

    exec(
        &w.ctx,
        "DELETE FROM request_participants WHERE request_id = ?1 AND user_id = ?2",
        vec![w.request.into(), w.participant.into()],
    )
    .await;
    stray_member(&w.ctx, w.conv, w.participant).await;
    for (name, key, body) in paths.iter().cloned().chain([
        ("im_reactions_unread", "items", json!({})),
        ("im_draft_list", "drafts", json!({})),
    ]) {
        let (st, r) = call(&w, name, &w.ck_participant, body).await;
        assert_eq!(st, StatusCode::OK, "{name}: {r}");
        assert_eq!(r[key], json!([]), "{name}: {r}");
    }
}

// ---- Фаза 55-06: состав, выход, Автор ----

fn roster_requests(conv: i64, target: i64) -> Vec<(&'static str, Value)> {
    vec![
        (
            "im_members_add",
            json!({ "conversationId": conv, "userIds": [target] }),
        ),
        (
            "im_member_remove",
            json!({ "conversationId": conv, "userId": target }),
        ),
        ("im_leave", json!({ "conversationId": conv })),
        (
            "im_transfer_author",
            json!({ "conversationId": conv, "userId": target }),
        ),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn roster_paths_equal_missing_for_outsider() {
    let w = world().await;
    let ann = create_announcement_conversation(&w.ctx, w.manager).await;
    for conv in [w.conv, ann] {
        // Каждому набору - своя копия строки: сравнение удаляет беседу.
        let requests = roster_requests(conv, w.author);
        let list = [("im_members_list", json!({ "conversationId": conv }))];
        stray_member(&w.ctx, conv, w.outsider).await;
        let foreign_list = answers(&w, &w.ck_outsider, &list).await;
        assert_eq!(foreign_list[0].1, StatusCode::NOT_FOUND, "{foreign_list:?}");
        assert_eq!(
            foreign_list[0].2["details"]["entity"],
            json!("im_conversation")
        );
        exec(
            &w.ctx,
            "DELETE FROM im_members WHERE conversation_id = ?1",
            vec![conv.into()],
        )
        .await;
        assert_requests_same_as_missing(
            &w,
            &w.ck_outsider,
            w.outsider,
            conv,
            &requests,
            "conversation",
        )
        .await;
        assert_eq!(answers(&w, &w.ck_outsider, &list).await, foreign_list);
    }
}

fn roster_snapshot(w: &World) -> (i64, i64) {
    w.ctx
        .readers
        .acquire()
        .query_row(
            "SELECT last_seq, (SELECT COUNT(*) FROM im_members WHERE conversation_id = c.id) \
             FROM im_conversations c WHERE id = ?1",
            [w.conv],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("snapshot")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn request_insider_gets_room_operations_refused() {
    let w = world().await;
    sent_id(&w, &w.ck_author, "m-000001").await;
    let before = roster_snapshot(&w);
    let mut requests = roster_requests(w.conv, w.participant);
    requests.push(("im_members_list", json!({ "conversationId": w.conv })));
    for ck in [&w.ck_author, &w.ck_participant, &w.ck_manager] {
        for (name, st, r) in answers(&w, ck, &requests).await {
            assert!(st.is_client_error(), "{name} {st}: {r}");
            assert_ne!(st, StatusCode::NOT_FOUND, "{name}: {r}");
            assert_eq!(
                r["details"]["field"],
                json!("conversationId"),
                "{name}: {r}"
            );
        }
    }
    assert_eq!(roster_snapshot(&w), before);
}
