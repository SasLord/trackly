//! Комната «для всех» по маршрутам (55.1-04; ROOM-02, ROOM-04; D-08..D-11).
//! Имена вымышленные.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

use trackly_app::context::AppCtx;
use trackly_app::dto::auth::UserPatch;
use trackly_app::services::attachment_service::{Intent, ParentRef};
use trackly_app::services::im_hub::ImSignal;
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::ParentKind;
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;

mod attachments_support;
mod im_support;
use im_support::http::{app, post, set_joined};
use im_support::{
    build_ctx, cookie, count_messages, create_conversation, create_request_conversation, drain,
    ident, seed_everyone, seed_room, seed_user, system_messages,
};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    a: i64,
    b: i64,
    c: i64,
    ck_a: String,
    ck_b: String,
    conv: i64,
}

/// A - Автор комнаты «для всех», B и C - сотрудники.
async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "ev_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "ev_b", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "ev_c", "Сидорова А.В.", "employee").await;
    let conv = seed_everyone(&ctx, a, "Общая комната").await;
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ck_b: cookie(&ctx, b, Role::Employee).await,
        ctx,
        _dir: dir,
        a,
        b,
        c,
        conv,
    }
}

/// Системная учётная запись уже заведена миграциями, вторую создать нельзя.
async fn system_id(w: &World) -> i64 {
    w.ctx
        .readers
        .acquire()
        .query_row("SELECT id FROM users WHERE is_system = 1", [], |r| r.get(0))
        .expect("системная запись")
}

async fn ok(w: &World, name: &str, ck: &str, body: Value) -> Value {
    let (st, r) = post(&w.ctx, name, ck, body).await;
    assert_eq!(st, StatusCode::OK, "{name}: {r}");
    r
}

async fn send(w: &World, ck: &str, cid: &str, text: &str) -> Value {
    let body = json!({ "conversationId": w.conv, "clientMsgId": cid, "text": text });
    ok(w, "im_send", ck, body).await["message"].clone()
}

async fn send_doc(w: &World, ck: &str, cid: &str, node: Value, reply_to: Option<i64>) -> Value {
    let doc = json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "paragraph", "content": [node]}]}})
    .to_string();
    let body = json!({
        "conversationId": w.conv, "clientMsgId": cid, "doc": doc, "replyToId": reply_to
    });
    ok(w, "im_send", ck, body).await["message"].clone()
}

/// Сводка комнаты в `im_list` вызывающего.
async fn summary(w: &World, ck: &str) -> Option<Value> {
    ok(w, "im_list", ck, json!({})).await["conversations"]
        .as_array()
        .expect("conversations")
        .iter()
        .find(|c| c["id"] == json!(w.conv))
        .cloned()
}

async fn sql(w: &World, text: &'static str, id: i64) {
    w.ctx
        .writer
        .execute(move |conn| conn.execute(text, [id]).map_err(map_rusqlite))
        .await
        .expect("sql");
}

async fn block(w: &World, id: i64) {
    sql(w, "UPDATE users SET is_active = 0 WHERE id = ?1", id).await;
}

async fn exit_room(w: &World, id: i64) {
    let conv = w.conv;
    w.ctx
        .writer
        .execute(move |conn| {
            let n = conn
                .execute(
                    "UPDATE im_members SET hidden_at_utc = 1700000100 \
                     WHERE conversation_id = ?1 AND user_id = ?2",
                    [conv, id],
                )
                .map_err(map_rusqlite)?;
            assert_eq!(n, 1, "у вышедшего есть строка состояния");
            Ok(())
        })
        .await
        .expect("exit");
}

async fn found(w: &World, ck: &str, query: &str) -> bool {
    ok(w, "im_search", ck, json!({ "query": query })).await["items"]
        .as_array()
        .expect("items")
        .iter()
        .any(|i| i["conversationId"] == json!(w.conv))
}

fn names(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = v
        .as_array()
        .expect("массив")
        .iter()
        .map(|x| x["fullName"].as_str().expect("fullName").to_string())
        .collect();
    out.sort();
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_newcomer_sees_history_with_zero_unread_then_one() {
    let w = world().await;
    for (i, t) in ["первое", "второе", "третье"].iter().enumerate() {
        send(&w, &w.ck_a, &format!("ev-000{i}"), t).await;
    }
    let new = seed_user(&w.ctx, "ev_new", "Кузнецов К.К.", "employee").await;
    let ck = cookie(&w.ctx, new, Role::Employee).await;

    let conv = summary(&w, &ck).await.expect("комната в списке новичка");
    assert_eq!(conv["kind"], json!("everyone"));
    assert_eq!(conv["unreadCount"], json!(0), "{conv}");
    let h = ok(&w, "im_history", &ck, json!({ "conversationId": w.conv })).await;
    for t in ["первое", "второе", "третье"] {
        assert!(h.to_string().contains(t), "история без {t}: {h}");
    }
    let sync = ok(&w, "im_sync", &ck, json!({ "cursors": [] })).await;
    assert!(sync.to_string().contains("третье"), "{sync}");
    assert!(found(&w, &ck, "второе").await, "поиск новичка");

    send(&w, &w.ck_a, "ev-0009", "четвёртое").await;
    let conv = summary(&w, &ck).await.expect("комната");
    assert_eq!(conv["unreadCount"], json!(1), "{conv}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_blocked_user_is_closed_everywhere_and_returns_with_state() {
    let w = world().await;
    let who = ident(w.a, Role::Employee);
    let svc = &w.ctx.attachments;
    let draft = ParentRef {
        kind: ParentKind::ImDraft,
        id: w.conv,
    };
    svc.authorize_attach(&who, draft).await.expect("authorize");
    let limit = svc.effective_limit().await.expect("limit");
    let mut staged = svc.begin_staging().expect("staging");
    let bytes = attachments_support::png_sized(8, 9);
    assert!(staged.write_chunk(&bytes, limit).is_ok(), "chunk");
    let file = svc
        .ingest(&who, draft, "фото.png", staged)
        .await
        .expect("ingest")
        .attachment
        .expect("принят")
        .id;
    let msg = send_doc(
        &w,
        &w.ck_a,
        "ev-0101",
        json!({"type": "text", "text": "квитанция"}),
        None,
    )
    .await;
    let image = json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "image", "attrs": {"attachmentId": file}}]}})
    .to_string();
    let with_file = ok(
        &w,
        "im_send",
        &w.ck_a,
        json!({ "conversationId": w.conv, "clientMsgId": "ev-0102", "doc": image }),
    )
    .await["message"]["id"]
        .as_i64()
        .unwrap();
    let parent = ParentRef {
        kind: ParentKind::ImMessage,
        id: with_file,
    };
    let b = ident(w.b, Role::Employee);
    ok(
        &w,
        "im_mute",
        &w.ck_b,
        json!({ "conversationId": w.conv, "muted": true }),
    )
    .await;
    svc.authorize(parent, &b, Intent::Read)
        .await
        .expect("до блокировки");

    block(&w, w.b).await;
    let calls = [
        ("im_history", json!({ "conversationId": w.conv })),
        (
            "im_send",
            json!({ "conversationId": w.conv, "clientMsgId": "ev-0103", "text": "нет" }),
        ),
        ("im_search", json!({ "query": "квитанция" })),
        (
            "im_message_info",
            json!({ "conversationId": w.conv, "messageId": msg["id"] }),
        ),
    ];
    for (name, body) in calls {
        // Сеанс отключённого отозван раньше вычислителя доступа: 401, а не 404.
        let (st, r) = post(&w.ctx, name, &w.ck_b, body).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "{name}: {r}");
    }
    assert!(
        svc.authorize(parent, &b, Intent::Read).await.is_err(),
        "вложение открыто заблокированному"
    );

    sql(&w, "UPDATE users SET is_active = 1 WHERE id = ?1", w.b).await;
    // Повторный вход: тестовая cookie не несёт поколения сеанса (V064).
    sql(&w, "UPDATE users SET session_epoch = 0 WHERE id = ?1", w.b).await;
    let ck = cookie(&w.ctx, w.b, Role::Employee).await;
    let conv = summary(&w, &ck).await.expect("снова в списке");
    assert_eq!(conv["muted"], json!(true), "{conv}");
    let h = ok(&w, "im_history", &ck, json!({ "conversationId": w.conv })).await;
    assert!(h.to_string().contains("квитанция"), "{h}");
    assert!(found(&w, &ck, "квитанция").await);
    svc.authorize(parent, &b, Intent::Read)
        .await
        .expect("после разблокировки");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_system_account_gets_not_found() {
    let w = world().await;
    let system = system_id(&w).await;
    let ck = cookie(&w.ctx, system, Role::Admin).await;
    let (st, r) = post(
        &w.ctx,
        "im_history",
        &ck,
        json!({ "conversationId": w.conv }),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
}

async fn message_in(w: &World, conv: i64, ck: &str, cid: &str, text: &str) -> i64 {
    let body = json!({ "conversationId": conv, "clientMsgId": cid, "text": text });
    ok(w, "im_send", ck, body).await["message"]["id"]
        .as_i64()
        .expect("id")
}

async fn react_in(w: &World, conv: i64, ck: &str, mid: i64) {
    let body = json!({ "conversationId": conv, "messageId": mid, "emoji": "👍", "present": true });
    ok(w, "im_react", ck, body).await;
}

/// Какие из бесед названы в `items`/`conversations` ответа.
fn conversation_ids(v: &Value, key: &str, id_key: &str) -> Vec<i64> {
    let mut out: Vec<i64> = v[key]
        .as_array()
        .expect(key)
        .iter()
        .map(|x| x[id_key].as_i64().expect(id_key))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// G3 (D-03): строка `im_members` системной записи, оставшаяся с обычной комнаты,
/// не даёт ей ничего после «Открыть для всех».
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_system_member_sees_nothing_after_open() {
    let w = world().await;
    let sys = system_id(&w).await;
    let ck_sys = cookie(&w.ctx, sys, Role::Admin).await;
    let admin = seed_user(&w.ctx, "ev_adm", "Админов А.А.", "admin").await;
    let ck_admin = cookie(&w.ctx, admin, Role::Admin).await;
    let room = create_conversation(&w.ctx, sys, "room", Some("Служебная"), &[w.b])
        .await
        .expect("комната");
    let plain = create_conversation(&w.ctx, sys, "room", Some("Рабочая"), &[w.b])
        .await
        .expect("обычная комната");
    let dialog = create_conversation(&w.ctx, sys, "dialog", None, &[w.b])
        .await
        .expect("диалог");

    let own = message_in(&w, room, &ck_sys, "ev-g301", "заявление служебное").await;
    let own_plain = message_in(&w, plain, &ck_sys, "ev-g302", "заявление рабочее").await;
    message_in(&w, dialog, &w.ck_b, "ev-g303", "заявление личное").await;
    // Реакция до открытия: только так у системной записи остаётся непрочитанная строка.
    react_in(&w, room, &w.ck_b, own).await;
    ok(
        &w,
        "chatmod_room_open_to_all",
        &ck_admin,
        json!({ "conversationId": room }),
    )
    .await;
    message_in(&w, room, &w.ck_b, "ev-g304", "квитанция после открытия").await;
    react_in(&w, plain, &w.ck_b, own_plain).await;
    assert_eq!(
        one(
            &w,
            "SELECT COUNT(*) FROM im_members WHERE conversation_id = ?1 \
             AND left_at_utc IS NULL AND user_id IN (SELECT id FROM users WHERE is_system = 1)",
            room
        ),
        1,
        "предусловие: строка системной записи на месте"
    );
    assert_eq!(
        one(
            &w,
            "SELECT COUNT(*) FROM im_reaction_unread WHERE conversation_id = ?1 \
             AND owner_user_id IN (SELECT id FROM users WHERE is_system = 1)",
            room
        ),
        1,
        "предусловие: непрочитанная реакция системной записи на месте"
    );

    let (st, r) = post(
        &w.ctx,
        "im_history",
        &ck_sys,
        json!({ "conversationId": room }),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{r}");

    let list = ok(&w, "im_list", &ck_sys, json!({})).await;
    assert_eq!(
        conversation_ids(&list, "conversations", "id"),
        vec![plain, dialog],
        "{list}"
    );
    assert!(!list.to_string().contains("квитанция"), "{list}");
    for cursors in [json!([]), json!([{ "conversationId": room, "rev": 0 }])] {
        let sync = ok(&w, "im_sync", &ck_sys, json!({ "cursors": cursors })).await;
        assert!(!sync.to_string().contains("квитанция"), "{sync}");
        assert!(!sync.to_string().contains("служебное"), "{sync}");
        assert!(sync.to_string().contains("рабочее"), "контроль: {sync}");
    }
    for query in ["квитанция", "служебное"] {
        let hits = ok(&w, "im_search", &ck_sys, json!({ "query": query })).await;
        assert_eq!(hits["items"], json!([]), "{query}");
    }
    // Короткий запрос идёт отдельным SQL (скан окна), а не индексом.
    let short = ok(&w, "im_search", &ck_sys, json!({ "query": "за" })).await;
    assert_eq!(
        conversation_ids(&short, "items", "conversationId"),
        vec![plain, dialog],
        "{short}"
    );
    let long = ok(&w, "im_search", &ck_sys, json!({ "query": "заявление" })).await;
    assert_eq!(
        conversation_ids(&long, "items", "conversationId"),
        vec![plain, dialog],
        "{long}"
    );
    let reactions = ok(&w, "im_reactions_unread", &ck_sys, json!({})).await;
    assert_eq!(
        conversation_ids(&reactions, "items", "conversationId"),
        vec![plain],
        "{reactions}"
    );

    // Контроль: годный участник открытой комнаты видит её везде.
    assert_eq!(
        summary_of(&w, &w.ck_b, room).await["kind"],
        json!("everyone")
    );
    let sync = ok(&w, "im_sync", &w.ck_b, json!({ "cursors": [] })).await;
    assert!(sync.to_string().contains("квитанция"), "{sync}");
    let hits = ok(&w, "im_search", &w.ck_b, json!({ "query": "квитанция" })).await;
    assert_eq!(
        conversation_ids(&hits, "items", "conversationId"),
        vec![room],
        "{hits}"
    );
}

/// Загрузка файла в черновик и отправка его сообщением: (id вложения, id сообщения).
async fn send_file(w: &World, conv: i64, author: i64, ck: &str, cid: &str) -> (i64, i64) {
    let who = ident(author, Role::Employee);
    let svc = &w.ctx.attachments;
    let draft = ParentRef {
        kind: ParentKind::ImDraft,
        id: conv,
    };
    svc.authorize_attach(&who, draft).await.expect("authorize");
    let limit = svc.effective_limit().await.expect("limit");
    let mut staged = svc.begin_staging().expect("staging");
    let bytes = attachments_support::png_sized(8, 9);
    assert!(staged.write_chunk(&bytes, limit).is_ok(), "chunk");
    let file = svc
        .ingest(&who, draft, "фото.png", staged)
        .await
        .expect("ingest")
        .attachment
        .expect("принят")
        .id;
    let image = json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "image", "attrs": {"attachmentId": file}}]}})
    .to_string();
    let body = json!({ "conversationId": conv, "clientMsgId": cid, "doc": image });
    let msg = ok(w, "im_send", ck, body).await["message"]["id"]
        .as_i64()
        .expect("id");
    (file, msg)
}

async fn file_status(w: &World, ck: &str, file: i64) -> StatusCode {
    let req = Request::builder()
        .uri(format!("/api/v1/attachments/{file}/file"))
        .header("cookie", ck)
        .body(Body::empty())
        .expect("request");
    app(&w.ctx).oneshot(req).await.expect("http").status()
}

/// G4: вложения комнаты «для всех» для системной записи - «нет беседы», а не 403.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_system_account_attachments_are_not_found() {
    let w = world().await;
    let svc = &w.ctx.attachments;
    let sys = system_id(&w).await;
    let ck_sys = cookie(&w.ctx, sys, Role::Admin).await;
    let admin = seed_user(&w.ctx, "ev_adm", "Админов А.А.", "admin").await;
    let ck_admin = cookie(&w.ctx, admin, Role::Admin).await;
    // Комната, где у системной записи осталась своя строка участника.
    let with_row = create_conversation(&w.ctx, sys, "room", Some("Служебная"), &[w.a])
        .await
        .expect("комната");
    ok(
        &w,
        "chatmod_room_open_to_all",
        &ck_admin,
        json!({ "conversationId": with_row }),
    )
    .await;

    let who = ident(sys, Role::Admin);
    for (i, conv) in [w.conv, with_row].into_iter().enumerate() {
        let (file, msg) = send_file(&w, conv, w.a, &w.ck_a, &format!("ev-g40{i}")).await;
        let draft = ParentRef {
            kind: ParentKind::ImDraft,
            id: conv,
        };
        for intent in [Intent::Read, Intent::Attach] {
            let err = svc
                .authorize(draft, &who, intent)
                .await
                .expect_err("черновик закрыт");
            assert!(
                matches!(
                    &err,
                    AppError::NotFound {
                        entity: "conversation",
                        ..
                    }
                ),
                "{intent:?}: {err:?}"
            );
        }
        let message = ParentRef {
            kind: ParentKind::ImMessage,
            id: msg,
        };
        let err = svc
            .authorize(message, &who, Intent::Read)
            .await
            .expect_err("сообщение закрыто");
        assert!(
            matches!(
                &err,
                AppError::NotFound {
                    entity: "message",
                    ..
                }
            ),
            "{err:?}"
        );
        assert_eq!(file_status(&w, &ck_sys, file).await, StatusCode::NOT_FOUND);
        assert_eq!(file_status(&w, &w.ck_b, file).await, StatusCode::OK);
    }

    // Контроль: посторонний обычной комнаты и диалога по-прежнему получает 403.
    let room = seed_room(&w.ctx, w.a, "Обычная", &[w.b]).await;
    let dialog = create_conversation(&w.ctx, w.a, "dialog", None, &[w.b])
        .await
        .expect("диалог");
    let outsider = ident(w.c, Role::Employee);
    for conv in [room, dialog] {
        let draft = ParentRef {
            kind: ParentKind::ImDraft,
            id: conv,
        };
        let err = svc
            .authorize(draft, &outsider, Intent::Read)
            .await
            .expect_err("посторонний");
        assert!(matches!(err, AppError::Forbidden), "{err:?}");
    }
    // Контроль: вышедший из комнаты «для всех» на черновике по-прежнему получает 403.
    exit_room(&w, w.b).await;
    let draft = ParentRef {
        kind: ParentKind::ImDraft,
        id: w.conv,
    };
    let err = svc
        .authorize(draft, &ident(w.b, Role::Employee), Intent::Read)
        .await
        .expect_err("вышедший");
    assert!(matches!(err, AppError::Forbidden), "{err:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_mute_is_broken_by_all_mention_and_reply() {
    let w = world().await;
    let mine = send(&w, &w.ck_b, "ev-0201", "мой вопрос").await;
    ok(
        &w,
        "im_mute",
        &w.ck_b,
        json!({ "conversationId": w.conv, "muted": true }),
    )
    .await;
    let text = |t: &str| json!({"type": "text", "text": t});
    let all = json!({"type": "mention", "attrs": {"kind": "all", "label": "все"}});
    let user = json!({"type": "mention",
        "attrs": {"kind": "user", "userId": w.b, "label": "Петров П.П."}});
    for (i, (node, reply, want)) in [
        (all, None, 1),
        (user, None, 2),
        (text("ответ"), mine["id"].as_i64(), 3),
    ]
    .into_iter()
    .enumerate()
    {
        send_doc(&w, &w.ck_a, &format!("ev-021{i}"), node, reply).await;
        let conv = summary(&w, &w.ck_b).await.expect("комната");
        assert_eq!(conv["muted"], json!(true), "{conv}");
        assert_eq!(conv["unreadMentionCount"], json!(want), "{conv}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_message_info_lists_only_users_with_access() {
    let w = world().await;
    let blocked = seed_user(&w.ctx, "ev_blk", "Волков В.В.", "employee").await;
    let exited = seed_user(&w.ctx, "ev_out", "Орлов О.О.", "employee").await;
    let m = send(&w, &w.ck_a, "ev-0301", "сводка").await;
    let ck_exited = cookie(&w.ctx, exited, Role::Employee).await;
    ok(
        &w,
        "im_mark_read",
        &ck_exited,
        json!({ "conversationId": w.conv, "upToSeq": m["seq"] }),
    )
    .await;
    ok(
        &w,
        "im_mark_read",
        &w.ck_b,
        json!({ "conversationId": w.conv, "upToSeq": m["seq"] }),
    )
    .await;
    block(&w, blocked).await;
    exit_room(&w, exited).await;

    let info = ok(
        &w,
        "im_message_info",
        &w.ck_a,
        json!({ "conversationId": w.conv, "messageId": m["id"] }),
    )
    .await;
    assert_eq!(names(&info["readers"]), vec!["Петров П.П."], "{info}");
    assert_eq!(names(&info["unread"]), vec!["Сидорова А.В."], "{info}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_is_listed_in_investigation_and_rooms_with_eligible_count() {
    let w = world().await;
    let admin = seed_user(&w.ctx, "ev_adm", "Зайцев З.З.", "admin").await;
    let blocked = seed_user(&w.ctx, "ev_blk", "Волков В.В.", "employee").await;
    block(&w, blocked).await;
    exit_room(&w, w.c).await;
    send(&w, &w.ck_a, "ev-0401", "сводка").await;
    let ck = cookie(&w.ctx, admin, Role::Admin).await;
    ok(&w, "chatmod_mode_set", &ck, json!({ "enabled": true })).await;
    // A, B, C (вышедший сохраняет доступ) и Администратор.
    let eligible = json!(4);

    let list = ok(&w, "chatmod_conversations_list", &ck, json!({})).await;
    let row = list["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == json!(w.conv))
        .unwrap_or_else(|| panic!("нет в расследовании: {list}"));
    assert_eq!(row["kind"], json!("everyone"));
    assert_eq!(row["memberCount"], eligible, "{row}");
    assert_eq!(row["participants"], json!([]), "{row}");
    assert_eq!(row["restCount"], json!(0), "{row}");

    let open = ok(
        &w,
        "chatmod_conversation_open",
        &ck,
        json!({ "conversationId": w.conv }),
    )
    .await;
    let people = open["participants"].as_array().unwrap();
    assert_eq!(people.len(), 4, "заблокированный и системный: {open}");
    for p in people {
        assert_eq!(p["active"], json!(p["userId"] != json!(w.c)), "{p}");
    }

    let rooms = ok(&w, "chatmod_rooms_list", &ck, json!({})).await;
    let room = rooms["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["conversationId"] == json!(w.conv))
        .unwrap_or_else(|| panic!("нет в комнатах: {rooms}"));
    assert_eq!(room["kind"], json!("everyone"));
    assert_eq!(room["activeMembers"], eligible, "{room}");
    assert_eq!(room["authorName"], json!("Иванов И.И."));
}

// ---------------------------------------------------------------------------
// 55.1-05: создание по маршруту, число участников и обзор вышедших (ROOM-01).
// ---------------------------------------------------------------------------

async fn create(w: &World, ck: &str, title: &str) -> Value {
    let body = json!({ "title": title, "everyone": true });
    ok(w, "im_room_create", ck, body).await
}

async fn overview(w: &World, ck: &str, query: Option<&str>) -> Value {
    let body = match query {
        Some(q) => json!({ "query": q }),
        None => json!({}),
    };
    ok(w, "im_everyone_overview", ck, body).await
}

fn left_ids(v: &Value) -> Vec<i64> {
    v["left"]
        .as_array()
        .expect("left")
        .iter()
        .map(|x| x["conversationId"].as_i64().expect("conversationId"))
        .collect()
}

/// Отметка выхода из произвольной комнаты «для всех» прямо в строке.
async fn exit_conv(w: &World, conv: i64, id: i64) {
    w.ctx
        .writer
        .execute(move |conn| {
            let n = conn
                .execute(
                    "UPDATE im_members SET hidden_at_utc = 1700000100 \
                     WHERE conversation_id = ?1 AND user_id = ?2",
                    [conv, id],
                )
                .map_err(map_rusqlite)?;
            assert_eq!(n, 1, "у вышедшего есть строка состояния");
            Ok(())
        })
        .await
        .expect("exit");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_room_is_created_by_any_role_with_eligible_count() {
    let w = world().await;
    let admin = seed_user(&w.ctx, "ev_adm", "Зайцев З.З.", "admin").await;
    let manager = seed_user(&w.ctx, "ev_mgr", "Орлов О.О.", "manager").await;
    let blocked = seed_user(&w.ctx, "ev_blk", "Волков В.В.", "employee").await;
    block(&w, blocked).await;
    let ck_admin = cookie(&w.ctx, admin, Role::Admin).await;
    let ck_manager = cookie(&w.ctx, manager, Role::Manager).await;
    // A, B, C, Администратор и Менеджер; вызывающий входит в число.
    for ck in [&ck_admin, &ck_manager, &w.ck_b] {
        let conv = create(&w, ck, "Новости").await;
        assert_eq!(conv["kind"], json!("everyone"), "{conv}");
        assert_eq!(conv["memberCount"], json!(5), "{conv}");
        assert_eq!(conv["memberNames"], json!([]), "{conv}");
        assert_eq!(conv["myRole"], json!("creator"), "{conv}");
    }
    let listed = ok(&w, "im_list", &w.ck_a, json!({})).await;
    let rows = listed["conversations"].as_array().expect("conversations");
    assert_eq!(rows.len(), 4, "{listed}");
    for r in rows {
        assert_eq!(r["memberCount"], json!(5), "{r}");
    }
    let sync = ok(&w, "im_sync", &w.ck_a, json!({ "cursors": [] })).await;
    for r in sync["conversations"].as_array().expect("conversations") {
        assert_eq!(r["conversation"]["memberCount"], json!(5), "{r}");
    }
    assert_eq!(overview(&w, &ck_admin, None).await["memberCount"], json!(5));

    let room = ok(
        &w,
        "im_room_create",
        &w.ck_a,
        json!({ "title": "Обычная", "memberUserIds": [w.b] }),
    )
    .await;
    assert_eq!(room["kind"], json!("room"), "{room}");
    assert_eq!(room["memberCount"], Value::Null, "{room}");
}

/// WR-02: обзор говорит клиенту, входит ли вызывающий во «всех». Системная запись
/// десктопа - нет, и сервер отвергает ей создание и «Открыть для всех».
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_overview_tells_whether_the_caller_is_eligible() {
    let w = world().await;
    let sys = system_id(&w).await;
    let ck_sys = cookie(&w.ctx, sys, Role::Admin).await;
    let admin = seed_user(&w.ctx, "ev_adm2", "Зайцев З.З.", "admin").await;
    let ck_admin = cookie(&w.ctx, admin, Role::Admin).await;
    assert_eq!(overview(&w, &w.ck_b, None).await["eligible"], json!(true));
    assert_eq!(overview(&w, &ck_admin, None).await["eligible"], json!(true));
    let sys_view = overview(&w, &ck_sys, None).await;
    assert_eq!(sys_view["eligible"], json!(false), "{sys_view}");

    let (st, r) = post(
        &w.ctx,
        "im_room_create",
        &ck_sys,
        json!({ "title": "Новости", "everyone": true }),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
    let room = create_conversation(&w.ctx, sys, "room", Some("Служебная"), &[w.b])
        .await
        .expect("комната");
    let (st, r) = open_to_all(&w, &ck_sys, room).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_room_create_refuses_member_ids_and_bad_titles() {
    let w = world().await;
    let body = json!({ "title": "Новости", "everyone": true, "memberUserIds": [w.b] });
    let (st, r) = post(&w.ctx, "im_room_create", &w.ck_a, body).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
    assert_eq!(r["details"]["field"], json!("memberUserIds"), "{r}");

    let long = "я".repeat(81);
    for (title, message) in [
        ("   ", "Укажите название комнаты"),
        ("\u{3164}", "Название должно содержать видимые символы"),
        (long.as_str(), "Название не длиннее 80 знаков"),
    ] {
        let body = json!({ "title": title, "everyone": true });
        let (st, r) = post(&w.ctx, "im_room_create", &w.ck_a, body).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
        assert_eq!(r["details"]["field"], json!("title"), "{r}");
        assert_eq!(r["details"]["message"], json!(message), "{r}");
    }
    let listed = ok(&w, "im_list", &w.ck_a, json!({})).await;
    assert_eq!(listed["conversations"].as_array().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_overview_lists_only_own_exited_rooms_by_activity() {
    let w = world().await;
    let second = seed_everyone(&w.ctx, w.a, "Ёлочный базар").await;
    let archived = seed_everyone(&w.ctx, w.a, "Архивная").await;
    let stays = seed_everyone(&w.ctx, w.a, "Остаюсь").await;
    send(&w, &w.ck_a, "ev-0501", "свежее в первой").await;
    sql(
        &w,
        "UPDATE im_messages SET created_at_utc = 4000000000 WHERE conversation_id = ?1",
        w.conv,
    )
    .await;
    for conv in [w.conv, second, archived] {
        exit_conv(&w, conv, w.b).await;
    }
    exit_conv(&w, stays, w.c).await;
    sql(
        &w,
        "UPDATE im_conversations SET archived_at_utc = 1700000200 WHERE id = ?1",
        archived,
    )
    .await;

    let all = overview(&w, &w.ck_b, None).await;
    assert_eq!(all["memberCount"], json!(3), "{all}");
    assert_eq!(left_ids(&all), vec![w.conv, second], "{all}");
    assert_eq!(all["left"][0]["title"], json!("Общая комната"), "{all}");
    assert_eq!(
        all["left"][0]["lastActivityAtUtc"],
        json!(4_000_000_000_i64),
        "{all}"
    );
    let found = overview(&w, &w.ck_b, Some("  ЕЛОЧН ")).await;
    assert_eq!(left_ids(&found), vec![second], "{found}");
    let none = overview(&w, &w.ck_b, Some("остаюсь")).await;
    assert_eq!(left_ids(&none), Vec::<i64>::new(), "{none}");
    let other = overview(&w, &w.ck_a, None).await;
    assert_eq!(left_ids(&other), Vec::<i64>::new(), "{other}");
}

// ---------------------------------------------------------------------------
// 55.1-06: выход и возврат (D-05, D-17).
// ---------------------------------------------------------------------------

/// Личное состояние строки: курсор, выход по `hidden`, `left_at`.
async fn state(w: &World, conv: i64, id: i64) -> (i64, bool, bool) {
    w.ctx
        .readers
        .acquire()
        .query_row(
            "SELECT last_read_seq, hidden_at_utc IS NOT NULL, left_at_utc IS NOT NULL \
             FROM im_members WHERE conversation_id = ?1 AND user_id = ?2",
            [conv, id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .expect("строка участника")
}

async fn count(w: &World, text: &str, conv: i64, id: i64) -> i64 {
    w.ctx
        .readers
        .acquire()
        .query_row(text, [conv, id], |r| r.get(0))
        .expect("count")
}

const PINS: &str = "SELECT COUNT(*) FROM im_pins WHERE conversation_id = ?1 AND user_id = ?2";
const DRAFTS: &str = "SELECT COUNT(*) FROM im_drafts WHERE conversation_id = ?1 AND user_id = ?2";
const MENTION_ROWS: &str =
    "SELECT COUNT(*) FROM im_mention_unread WHERE conversation_id = ?1 AND user_id = ?2";

fn list_signal(conv: i64) -> ImSignal {
    ImSignal::StateChanged {
        conversation_id: Some(conv),
        scope: "list".to_string(),
    }
}

fn mention_of(id: i64) -> Value {
    json!({"type": "mention", "attrs": {"kind": "user", "userId": id, "label": "кто-то"}})
}

async fn leave(w: &World, ck: &str) -> Value {
    ok(w, "im_leave", ck, json!({ "conversationId": w.conv })).await
}

async fn come_back(w: &World, ck: &str) -> Value {
    ok(w, "im_room_return", ck, json!({ "conversationId": w.conv })).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_exit_removes_room_and_silences_it() {
    let w = world().await;
    let m = send(&w, &w.ck_a, "ev-0601", "до выхода").await;
    let cid = json!({ "conversationId": w.conv });
    ok(
        &w,
        "im_pin",
        &w.ck_b,
        json!({ "conversationId": w.conv, "pinned": true }),
    )
    .await;
    ok(
        &w,
        "im_draft_put",
        &w.ck_b,
        json!({ "conversationId": w.conv, "body": "черновик" }),
    )
    .await;
    assert_eq!(count(&w, PINS, w.conv, w.b).await, 1);
    assert_eq!(count(&w, DRAFTS, w.conv, w.b).await, 1);
    let lines = system_messages(&w.ctx, w.conv).await;
    // Второй сеанс вышедшего.
    let mut second = w.ctx.im_hub.subscribe(w.b);

    let conv = leave(&w, &w.ck_b).await;
    assert_eq!(conv["readOnlyReason"], json!("left"), "{conv}");
    assert!(
        drain(&mut second).contains(&list_signal(w.conv)),
        "вышедшему не ушёл сигнал списка"
    );
    assert!(summary(&w, &w.ck_b).await.is_none());
    let sync = ok(&w, "im_sync", &w.ck_b, json!({ "cursors": [] })).await;
    assert_eq!(sync["conversations"], json!([]), "{sync}");
    assert!(!found(&w, &w.ck_b, "выхода").await);
    assert_eq!(count(&w, PINS, w.conv, w.b).await, 0);
    assert_eq!(count(&w, DRAFTS, w.conv, w.b).await, 0);
    assert!(!state(&w, w.conv, w.b).await.2, "left_at_utc не ставится");
    assert_eq!(system_messages(&w.ctx, w.conv).await, lines);

    for (name, body) in [
        (
            "im_send",
            json!({ "conversationId": w.conv, "clientMsgId": "ev-0602", "text": "нет" }),
        ),
        (
            "im_react",
            json!({ "conversationId": w.conv, "messageId": m["id"], "emoji": "👍", "present": true }),
        ),
    ] {
        let (st, r) = post(&w.ctx, name, &w.ck_b, body).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{name}: {r}");
    }
    // Упоминание вышедшего принимается, но повода ему не заводит.
    send_doc(&w, &w.ck_a, "ev-0603", mention_of(w.b), None).await;
    assert_eq!(drain(&mut second), Vec::<ImSignal>::new());
    assert_eq!(count(&w, MENTION_ROWS, w.conv, w.b).await, 0);

    let (st, r) = post(&w.ctx, "im_leave", &w.ck_b, cid).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
}

/// WR-04: вышедший не закрепляет комнату «для всех» (невидимая беседа заняла бы место
/// из PINS_MAX); открепить можно, после возврата закрепление снова работает.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_exited_member_cannot_pin_until_return() {
    let w = world().await;
    leave(&w, &w.ck_b).await;
    let pin_body = json!({ "conversationId": w.conv, "pinned": true });
    let (st, r) = post(&w.ctx, "im_pin", &w.ck_b, pin_body.clone()).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
    assert!(
        r.to_string().contains("Вы вышли из этой комнаты"),
        "ожидался JSON с отказом: {r}"
    );
    assert_eq!(count(&w, PINS, w.conv, w.b).await, 0);
    let unpin = json!({ "conversationId": w.conv, "pinned": false });
    assert_eq!(
        ok(&w, "im_pin", &w.ck_b, unpin).await["pinnedCount"],
        json!(0)
    );

    come_back(&w, &w.ck_b).await;
    assert_eq!(
        ok(&w, "im_pin", &w.ck_b, pin_body).await["pinnedCount"],
        json!(1)
    );
    assert_eq!(count(&w, PINS, w.conv, w.b).await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_return_restores_history_with_zero_counters() {
    let w = world().await;
    let mine = send(&w, &w.ck_b, "ev-0701", "мой вопрос").await;
    ok(
        &w,
        "im_react",
        &w.ck_a,
        json!({ "conversationId": w.conv, "messageId": mine["id"], "emoji": "👍", "present": true }),
    )
    .await;
    send_doc(&w, &w.ck_a, "ev-0702", mention_of(w.b), None).await;
    ok(
        &w,
        "im_mute",
        &w.ck_b,
        json!({ "conversationId": w.conv, "muted": true }),
    )
    .await;
    let before = summary(&w, &w.ck_b).await.expect("комната");
    assert_eq!(before["unreadReactionCount"], json!(1), "{before}");
    assert_eq!(before["unreadMentionCount"], json!(1), "{before}");

    leave(&w, &w.ck_b).await;
    send(&w, &w.ck_a, "ev-0703", "пока вас не было").await;
    send_doc(&w, &w.ck_a, "ev-0704", mention_of(w.b), mine["id"].as_i64()).await;
    let mut second = w.ctx.im_hub.subscribe(w.b);

    let back = come_back(&w, &w.ck_b).await;
    assert!(drain(&mut second).contains(&list_signal(w.conv)));
    let listed = summary(&w, &w.ck_b).await.expect("снова в списке");
    for conv in [&back, &listed] {
        for field in ["unreadCount", "unreadMentionCount", "unreadReactionCount"] {
            assert_eq!(conv[field], json!(0), "{field}: {conv}");
        }
        assert_eq!(conv["muted"], json!(true), "{conv}");
        assert_eq!(conv["readOnlyReason"], Value::Null, "{conv}");
    }
    let h = ok(
        &w,
        "im_history",
        &w.ck_b,
        json!({ "conversationId": w.conv }),
    )
    .await;
    for t in ["мой вопрос", "пока вас не было"] {
        assert!(h.to_string().contains(t), "история без {t}: {h}");
    }
    send(&w, &w.ck_b, "ev-0705", "вернулся").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_return_of_present_member_changes_nothing() {
    let w = world().await;
    send(&w, &w.ck_a, "ev-0801", "непрочитанное").await;
    let before = state(&w, w.conv, w.b).await;
    let mut rx = w.ctx.im_hub.subscribe(w.b);
    let conv = come_back(&w, &w.ck_b).await;
    assert_eq!(conv["unreadCount"], json!(1), "{conv}");
    assert_eq!(state(&w, w.conv, w.b).await, before);
    assert_eq!(drain(&mut rx), Vec::<ImSignal>::new());
}

/// Пары (userId, left) из `im_members_list`, по возрастанию userId.
async fn left_flags(w: &World, ck: &str, conv: i64) -> Vec<(i64, bool)> {
    let body = json!({ "conversationId": conv });
    let mut out: Vec<(i64, bool)> = ok(w, "im_members_list", ck, body)
        .await
        .as_array()
        .expect("members")
        .iter()
        .map(|m| {
            (
                m["userId"].as_i64().expect("userId"),
                m["left"].as_bool().expect("left"),
            )
        })
        .collect();
    out.sort_unstable();
    out
}

fn changed_of(signals: Vec<ImSignal>, conv: i64) -> usize {
    signals
        .iter()
        .filter(
            |s| matches!(s, ImSignal::Changed { conversation_id, .. } if *conversation_id == conv),
        )
        .count()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_exit_and_return_are_visible_to_others() {
    let w = world().await;
    // У B должна быть строка состояния, чтобы выйти.
    send(&w, &w.ck_b, "ev-0901", "привет").await;
    leave(&w, &w.ck_b).await;
    let flags = left_flags(&w, &w.ck_a, w.conv).await;
    assert!(flags.contains(&(w.b, true)), "{flags:?}");
    assert!(
        flags.iter().all(|(id, left)| *left == (*id == w.b)),
        "{flags:?}"
    );

    let mut others = w.ctx.im_hub.subscribe(w.a);
    let mut own = w.ctx.im_hub.subscribe(w.b);
    come_back(&w, &w.ck_b).await;
    assert_eq!(changed_of(drain(&mut others), w.conv), 1);
    let own = drain(&mut own);
    assert!(own.contains(&list_signal(w.conv)), "{own:?}");
    assert_eq!(changed_of(own, w.conv), 0);
    assert!(left_flags(&w, &w.ck_a, w.conv)
        .await
        .iter()
        .all(|(_, left)| !left));

    // Повторный возврат не выходившего молчит и для остальных.
    let mut others = w.ctx.im_hub.subscribe(w.a);
    come_back(&w, &w.ck_b).await;
    assert_eq!(drain(&mut others), Vec::<ImSignal>::new());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn room_member_who_hid_the_room_is_not_left() {
    let w = world().await;
    let room = seed_room(&w.ctx, w.a, "Обычная", &[w.b]).await;
    // Через API действующий участник комнату не прячет: строка выставляется напрямую.
    let b = w.b;
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE im_members SET hidden_at_utc = 1700000100 \
                 WHERE conversation_id = ?1 AND user_id = ?2",
                [room, b],
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("hidden");
    let flags = left_flags(&w, &w.ck_a, room).await;
    assert!(flags.contains(&(w.b, false)), "{flags:?}");
    assert!(flags.iter().all(|(_, left)| !left), "{flags:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_return_refuses_other_kinds_and_keeps_rows() {
    let w = world().await;
    let room = seed_room(&w.ctx, w.a, "Обычная", &[w.b, w.c]).await;
    ok(
        &w,
        "im_member_remove",
        &w.ck_a,
        json!({ "conversationId": room, "userId": w.b }),
    )
    .await;
    let dialog = ok(&w, "im_open_dialog", &w.ck_b, json!({ "peerUserId": w.a })).await["id"]
        .as_i64()
        .expect("dialog");
    let request = create_request_conversation(&w.ctx, 999_999, w.a).await;
    let removed = state(&w, room, w.b).await;
    let dialog_state = state(&w, dialog, w.b).await;
    for conv in [room, dialog, request, 999_999] {
        let (st, r) = post(
            &w.ctx,
            "im_room_return",
            &w.ck_b,
            json!({ "conversationId": conv }),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{conv}: {r}");
    }
    assert_eq!(
        state(&w, room, w.b).await,
        removed,
        "исключённый вернул себя"
    );
    assert_eq!(state(&w, dialog, w.b).await, dialog_state);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_blocked_exited_user_stays_exited() {
    let w = world().await;
    leave(&w, &w.ck_b).await;
    send(&w, &w.ck_a, "ev-0901", "после выхода").await;
    let before = state(&w, w.conv, w.b).await;
    block(&w, w.b).await;
    let (st, r) = post(
        &w.ctx,
        "im_room_return",
        &w.ck_b,
        json!({ "conversationId": w.conv }),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED, "{r}");
    assert_eq!(state(&w, w.conv, w.b).await, before);
    sql(&w, "UPDATE users SET is_active = 1 WHERE id = ?1", w.b).await;
    assert_eq!(state(&w, w.conv, w.b).await, before);
}

/// 55.1-15 (G2): вышедший - отсутствующий; годный без строки личного состояния -
/// присутствующий. Негодные учётные записи отсутствующими не бывают (WR-01, тест ниже).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_absent_mentions_are_remembered_and_not_delivered() {
    let w = world().await;
    leave(&w, &w.ck_b).await;
    sql(&w, "DELETE FROM im_members WHERE user_id = ?1", w.c).await;
    let content: Vec<Value> = [w.b, w.c].iter().map(|id| mention_of(*id)).collect();
    let doc = json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "paragraph", "content": content}]}})
    .to_string();
    let body = json!({ "conversationId": w.conv, "clientMsgId": "ev-1101", "doc": doc });
    let mid = ok(&w, "im_send", &w.ck_a, body).await["message"]["id"]
        .as_i64()
        .expect("id");

    assert_eq!(targets(&w, "im_mention_absent", mid), vec![w.b]);
    assert_eq!(targets(&w, "im_mentions", mid), vec![w.c]);

    come_back(&w, &w.ck_b).await;
    let back = summary(&w, &w.ck_b).await.expect("комната");
    assert_eq!(back["unreadMentionCount"], json!(0), "{back}");
    assert_eq!(count(&w, MENTION_ROWS, w.conv, w.b).await, 0);
}

fn targets(w: &World, table: &str, message_id: i64) -> Vec<i64> {
    let conn = w.ctx.readers.acquire();
    let mut st = conn
        .prepare(&format!(
            "SELECT user_id FROM {table} WHERE message_id = ?1 ORDER BY user_id"
        ))
        .expect("prepare");
    st.query_map([message_id], |r| r.get(0))
        .expect("query")
        .collect::<Result<Vec<i64>, _>>()
        .expect("rows")
}

/// WR-01: упоминание удалённой, отключённой и системной учётной записи отвечает так
/// же, как несуществующий id: тот же статус, тот же JSON, без сообщения и пометки, без
/// ФИО в ответе. И в комнате «для всех», и в обычной комнате.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mention_of_ineligible_account_is_answered_like_a_missing_id() {
    let w = world().await;
    let room = seed_room(&w.ctx, w.a, "Обычная", &[w.b]).await;
    let deleted = seed_user(&w.ctx, "ev_del", "Козлов К.К.", "employee").await;
    sql(
        &w,
        "UPDATE users SET deleted_at_utc = 1700000000 WHERE id = ?1",
        deleted,
    )
    .await;
    let disabled = seed_user(&w.ctx, "ev_off", "Орлов О.О.", "employee").await;
    block(&w, disabled).await;
    let system = system_id(&w).await;
    let system_name: String = w
        .ctx
        .readers
        .acquire()
        .query_row("SELECT full_name FROM users WHERE id = ?1", [system], |r| {
            r.get(0)
        })
        .expect("ФИО системной");

    for conv in [w.conv, room] {
        let before = count_messages(&w.ctx, conv).await;
        let mut answers = Vec::new();
        for (i, id) in [999_999, deleted, disabled, system].iter().enumerate() {
            let doc = json!({"v": 1, "doc": {"type": "doc", "content": [
                {"type": "paragraph", "content": [mention_of(w.b), mention_of(*id)]}]}})
            .to_string();
            let body = json!({
                "conversationId": conv, "clientMsgId": format!("wr01-{conv}-{i}"), "doc": doc
            });
            let (st, r) = post(&w.ctx, "im_send", &w.ck_a, body).await;
            assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
            let text = r.to_string();
            for name in ["Козлов К.К.", "Орлов О.О.", system_name.as_str()] {
                assert!(!text.contains(name), "ФИО в ответе: {text}");
            }
            answers.push(r);
        }
        assert!(
            answers.iter().all(|a| *a == answers[0]),
            "ответы различаются: {answers:?}"
        );
        assert!(
            answers[0]
                .to_string()
                .contains("упомянут неизвестный пользователь"),
            "{}",
            answers[0]
        );
        assert_eq!(
            count_messages(&w.ctx, conv).await,
            before,
            "сообщение не создано"
        );
        let notices = ok(
            &w,
            "im_mention_notices",
            &w.ck_a,
            json!({ "conversationId": conv }),
        )
        .await;
        assert_eq!(notices["notices"], json!([]), "{notices}");
    }
}

// ---------------------------------------------------------------------------
// 55.1-06: преемник Автора и ручная передача (D-07, D-18).
// ---------------------------------------------------------------------------

/// Действующий держатель роли Автора в строках комнаты.
fn author_of(w: &World) -> i64 {
    w.ctx
        .readers
        .acquire()
        .query_row(
            "SELECT user_id FROM im_members WHERE conversation_id = ?1 \
             AND role = 'creator' AND left_at_utc IS NULL",
            [w.conv],
            |r| r.get(0),
        )
        .expect("автор")
}

async fn has_event(w: &World, code: &str) -> bool {
    let n: i64 = w
        .ctx
        .readers
        .acquire()
        .query_row(
            "SELECT COUNT(*) FROM im_messages WHERE conversation_id = ?1 AND kind = 'system' \
             AND body_json LIKE '%\"' || ?2 || '\"%'",
            rusqlite::params![w.conv, code],
            |r| r.get(0),
        )
        .expect("count");
    n > 0
}

async fn read_all(w: &World, ck: &str) {
    let m = send(w, &w.ck_a, "ev-read", "открыть").await;
    ok(
        w,
        "im_mark_read",
        ck,
        json!({ "conversationId": w.conv, "upToSeq": m["seq"] }),
    )
    .await;
}

/// id тех, кого `im_members_list` помечает преемником.
async fn successors(w: &World, ck: &str) -> Vec<i64> {
    ok(
        w,
        "im_members_list",
        ck,
        json!({ "conversationId": w.conv }),
    )
    .await
    .as_array()
    .expect("members")
    .iter()
    .filter(|m| m["isSuccessor"] == json!(true))
    .map(|m| m["userId"].as_i64().expect("userId"))
    .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_author_exit_prefers_the_one_who_opened_the_room() {
    let w = world().await;
    let ck_c = cookie(&w.ctx, w.c, Role::Employee).await;
    set_joined(&w.ctx, w.conv, w.b, 1000).await;
    set_joined(&w.ctx, w.conv, w.c, 2000).await;
    // Пока комнату не открывал никто - минимум по дате входа.
    assert_eq!(successors(&w, &w.ck_a).await, vec![w.b]);
    read_all(&w, &ck_c).await;
    assert_eq!(successors(&w, &w.ck_a).await, vec![w.c]);
    assert_eq!(
        successors(&w, &w.ck_b).await,
        Vec::<i64>::new(),
        "не Автору"
    );

    leave(&w, &w.ck_a).await;
    assert_eq!(author_of(&w), w.c);
    assert!(has_event(&w, "author_auto").await);
    assert!(!has_event(&w, "member_left").await);

    let back = come_back(&w, &w.ck_a).await;
    assert_eq!(back["myRole"], json!("member"), "{back}");
    assert_eq!(author_of(&w), w.c);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_successor_tie_break_skips_exited_and_ineligible() {
    let w = world().await;
    let d = seed_user(&w.ctx, "ev_d", "Орлов О.О.", "employee").await;
    let e = seed_user(&w.ctx, "ev_e", "Волков В.В.", "employee").await;
    for id in [w.b, w.c, d, e] {
        set_joined(&w.ctx, w.conv, id, 1000).await;
    }
    set_joined(&w.ctx, w.conv, w.b, 10).await;
    set_joined(&w.ctx, w.conv, w.c, 20).await;
    exit_room(&w, w.b).await;
    block(&w, w.c).await;
    // Равные даты входа: минимум по user_id.
    assert_eq!(successors(&w, &w.ck_a).await, vec![d.min(e)]);
    leave(&w, &w.ck_a).await;
    assert_eq!(author_of(&w), d.min(e));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_author_without_candidates_keeps_the_role() {
    let w = world().await;
    exit_room(&w, w.b).await;
    exit_room(&w, w.c).await;
    assert_eq!(successors(&w, &w.ck_a).await, Vec::<i64>::new());
    leave(&w, &w.ck_a).await;
    assert_eq!(author_of(&w), w.a);
    assert!(!has_event(&w, "author_auto").await);
    let back = come_back(&w, &w.ck_a).await;
    assert_eq!(back["myRole"], json!("creator"), "{back}");
}

/// Строка комнаты в `chatmod_rooms_list` администратора.
async fn mod_room(w: &World, ck: &str) -> Value {
    let rooms = ok(w, "chatmod_rooms_list", ck, json!({})).await;
    rooms["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|r| r["conversationId"] == json!(w.conv))
        .cloned()
        .unwrap_or_else(|| panic!("нет в комнатах: {rooms}"))
}

/// WR-05: роль без преемника остаётся за вышедшим или заблокированным Автором (план 06),
/// но модерация видит комнату без действующего Автора; после возврата - снова с Автором.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_exited_or_blocked_author_is_no_author_for_moderation() {
    let w = world().await;
    let admin = seed_user(&w.ctx, "ev_adm5", "Зайцев З.З.", "admin").await;
    let ck = cookie(&w.ctx, admin, Role::Admin).await;
    exit_room(&w, w.b).await;
    exit_room(&w, w.c).await;
    exit_room(&w, admin).await;
    assert_eq!(mod_room(&w, &ck).await["noAuthor"], json!(false));

    leave(&w, &w.ck_a).await;
    assert_eq!(author_of(&w), w.a, "роль остаётся за вышедшим");
    let room = mod_room(&w, &ck).await;
    assert_eq!(room["noAuthor"], json!(true), "{room}");
    assert_eq!(room["authorName"], Value::Null, "{room}");

    come_back(&w, &w.ck_a).await;
    let room = mod_room(&w, &ck).await;
    assert_eq!(room["noAuthor"], json!(false), "{room}");
    assert_eq!(room["authorName"], json!("Иванов И.И."), "{room}");

    block(&w, w.a).await;
    assert_eq!(author_of(&w), w.a);
    let room = mod_room(&w, &ck).await;
    assert_eq!(room["noAuthor"], json!(true), "{room}");
    assert_eq!(room["authorName"], Value::Null, "{room}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_disabled_or_deleted_author_hands_the_role_without_freezing() {
    for delete in [false, true] {
        let w = world().await;
        set_joined(&w.ctx, w.conv, w.b, 1000).await;
        set_joined(&w.ctx, w.conv, w.c, 2000).await;
        let version = w.ctx.auth.get_user_by_id(w.a).await.expect("user").version;
        let admin = Identity {
            user_id: None,
            role: Role::Admin,
        };
        let mut rx = w.ctx.im_hub.subscribe(w.c);
        if delete {
            w.ctx
                .auth
                .delete_user(w.a, version, &admin)
                .await
                .expect("delete");
        } else {
            let patch = UserPatch {
                full_name: None,
                role: None,
                email: None,
                is_active: Some(false),
                password: None,
            };
            w.ctx
                .auth
                .update_user(w.a, version, patch, &admin)
                .await
                .expect("disable");
        }
        assert_eq!(author_of(&w), w.b, "delete={delete}");
        assert!(!state(&w, w.conv, w.a).await.2, "left_at_utc не ставится");
        assert!(has_event(&w, "author_auto").await);
        assert!(!has_event(&w, "member_disabled").await);
        assert!(
            drain(&mut rx).iter().any(|s| matches!(
                s,
                ImSignal::Changed { conversation_id, .. } if *conversation_id == w.conv
            )),
            "остальные не узнали о смене состава"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_transfer_refuses_exited_and_blocked() {
    let w = world().await;
    exit_room(&w, w.b).await;
    block(&w, w.c).await;
    for (id, want) in [(w.b, StatusCode::NOT_FOUND), (w.c, StatusCode::BAD_REQUEST)] {
        let (st, r) = post(
            &w.ctx,
            "im_transfer_author",
            &w.ck_a,
            json!({ "conversationId": w.conv, "userId": id }),
        )
        .await;
        assert_eq!(st, want, "{r}");
    }
    assert_eq!(author_of(&w), w.a);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_admin_assignment_returns_the_exited_without_member_line() {
    let w = world().await;
    let admin = seed_user(&w.ctx, "ev_adm", "Зайцев З.З.", "admin").await;
    let ck = cookie(&w.ctx, admin, Role::Admin).await;
    ok(&w, "chatmod_mode_set", &ck, json!({ "enabled": true })).await;
    leave(&w, &w.ck_b).await;
    send(&w, &w.ck_a, "ev-1001", "без него").await;
    ok(
        &w,
        "chatmod_author_assign",
        &ck,
        json!({ "conversationId": w.conv, "authorUserId": w.b }),
    )
    .await;
    assert_eq!(author_of(&w), w.b);
    assert!(!state(&w, w.conv, w.b).await.1, "отметка выхода снята");
    assert!(!has_event(&w, "member_added").await);
    let conv = summary(&w, &w.ck_b).await.expect("снова в списке");
    assert_eq!(conv["unreadCount"], json!(0), "{conv}");
}

// ---------------------------------------------------------------------------
// 55.1-07: «Открыть для всех» (D-04, D-08, D-19).
// ---------------------------------------------------------------------------

const NOTICE_ROWS: &str =
    "SELECT COUNT(*) FROM im_added_notice WHERE conversation_id = ?1 AND user_id = ?2";
const REACTION_ROWS: &str =
    "SELECT COUNT(*) FROM im_reaction_unread WHERE conversation_id = ?1 AND owner_user_id = ?2";

async fn open_to_all(w: &World, ck: &str, conv: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_room_open_to_all",
        ck,
        json!({ "conversationId": conv }),
    )
    .await
}

fn one(w: &World, text: &str, conv: i64) -> i64 {
    w.ctx
        .readers
        .acquire()
        .query_row(text, [conv], |r| r.get(0))
        .expect("значение")
}

fn role_of(w: &World, conv: i64, id: i64) -> (String, bool, i64) {
    w.ctx
        .readers
        .acquire()
        .query_row(
            "SELECT role, muted, visible_from_seq FROM im_members \
             WHERE conversation_id = ?1 AND user_id = ?2",
            [conv, id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .expect("строка участника")
}

async fn send_to(w: &World, conv: i64, ck: &str, cid: &str, text: &str) {
    let body = json!({ "conversationId": conv, "clientMsgId": cid, "text": text });
    ok(w, "im_send", ck, body).await;
}

async fn summary_of(w: &World, ck: &str, conv: i64) -> Value {
    ok(w, "im_list", ck, json!({})).await["conversations"]
        .as_array()
        .expect("conversations")
        .iter()
        .find(|c| c["id"] == json!(conv))
        .cloned()
        .expect("комната в списке")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_open_gives_history_without_notice_or_unread() {
    let w = world().await;
    let d = seed_user(&w.ctx, "ev_d", "Кузнецов К.К.", "employee").await;
    let e = seed_user(&w.ctx, "ev_e", "Орлова О.О.", "employee").await;
    let g = seed_user(&w.ctx, "ev_g", "Фёдоров Ф.Ф.", "employee").await;
    let room = seed_room(&w.ctx, w.a, "Проектная", &[w.c]).await;
    ok(
        &w,
        "im_members_add",
        &w.ck_a,
        json!({ "conversationId": room, "userIds": [d, e, g] }),
    )
    .await;
    assert_eq!(count(&w, NOTICE_ROWS, room, d).await, 1);
    send_to(&w, room, &w.ck_a, "op-01", "первое").await;
    let ck_c = cookie(&w.ctx, w.c, Role::Employee).await;
    ok(
        &w,
        "im_mute",
        &ck_c,
        json!({ "conversationId": room, "muted": true }),
    )
    .await;
    ok(
        &w,
        "im_member_remove",
        &w.ck_a,
        json!({ "conversationId": room, "userId": d }),
    )
    .await;
    let ck_e = cookie(&w.ctx, e, Role::Employee).await;
    ok(&w, "im_leave", &ck_e, json!({ "conversationId": room })).await;
    ok(&w, "im_hide", &ck_e, json!({ "conversationId": room })).await;
    let version = w.ctx.auth.get_user_by_id(g).await.expect("user").version;
    let admin = Identity {
        user_id: None,
        role: Role::Admin,
    };
    let patch = UserPatch {
        full_name: None,
        role: None,
        email: None,
        is_active: Some(false),
        password: None,
    };
    w.ctx
        .auth
        .update_user(g, version, patch, &admin)
        .await
        .expect("disable");
    send_to(&w, room, &w.ck_a, "op-02", "после исключения").await;
    // Поводы, оставшиеся у бывшего участника.
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO im_mention_unread (conversation_id, user_id, message_id, rev) \
                 VALUES (?1, ?2, 900001, 1)",
                [room, d],
            )
            .map_err(map_rusqlite)?;
            conn.execute(
                "INSERT INTO im_reaction_unread (message_id, owner_user_id, conversation_id, \
                 seq, reactor_user_id, emoji, created_at_utc) VALUES (900001, ?2, ?1, 1, 1, '+', 1)",
                [room, d],
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("поводы");
    let c_before = (state(&w, room, w.c).await, role_of(&w, room, w.c));
    let mut rx = w.ctx.im_hub.subscribe(w.b);

    let (st, dto) = open_to_all(&w, &w.ck_a, room).await;
    assert_eq!(st, StatusCode::OK, "{dto}");
    assert_eq!(dto["kind"], json!("everyone"), "{dto}");
    assert!(
        drain(&mut rx).iter().any(|s| matches!(
            s,
            ImSignal::Changed { conversation_id, .. } if *conversation_id == room
        )),
        "получившему доступ не ушёл сигнал"
    );
    let last = one(
        &w,
        "SELECT last_seq FROM im_conversations WHERE id = ?1",
        room,
    );
    assert_eq!(
        system_messages(&w.ctx, room)
            .await
            .iter()
            .filter(|(kind, text)| kind == "system" && text.contains("для всех"))
            .count(),
        1
    );
    assert_eq!(
        one(
            &w,
            "SELECT COUNT(*) FROM im_messages WHERE conversation_id = ?1 \
             AND body_json LIKE '%room_opened_to_all%'",
            room
        ),
        1
    );

    // Действующие участники не тронуты.
    assert_eq!(
        (state(&w, room, w.c).await, role_of(&w, room, w.c)),
        c_before
    );
    assert_eq!(role_of(&w, room, w.a).0, "creator");

    // Бывшие и новые: окно снято, курсор на конце, поводов нет.
    for id in [w.b, d, e, g] {
        assert_eq!(state(&w, room, id).await, (last, false, false), "{id}");
        let (role, _, from) = role_of(&w, room, id);
        assert_eq!((role.as_str(), from), ("member", 0), "{id}");
        for text in [NOTICE_ROWS, MENTION_ROWS, REACTION_ROWS] {
            assert_eq!(count(&w, text, room, id).await, 0, "{id}: {text}");
        }
        let left_seq = w
            .ctx
            .readers
            .acquire()
            .query_row(
                "SELECT left_seq IS NULL FROM im_members \
                 WHERE conversation_id = ?1 AND user_id = ?2",
                [room, id],
                |r| r.get::<_, bool>(0),
            )
            .expect("left_seq");
        assert!(left_seq, "{id}: left_seq не сброшен");
    }
    for id in [w.b, d, e] {
        let ck = cookie(&w.ctx, id, Role::Employee).await;
        let conv = summary_of(&w, &ck, room).await;
        for key in ["unreadCount", "unreadMentionCount", "unreadReactionCount"] {
            assert_eq!(conv[key], json!(0), "{id}: {conv}");
        }
        assert_eq!(conv["readOnlyReason"], Value::Null, "{id}: {conv}");
        let h = ok(&w, "im_history", &ck, json!({ "conversationId": room })).await;
        for text in ["первое", "после исключения"] {
            assert!(h.to_string().contains(text), "{id}: {h}");
        }
        assert!(!h.to_string().contains("\"added\""), "{id}: {h}");
    }

    send_to(&w, room, &w.ck_a, "op-03", "уже для всех").await;
    let ck_d = cookie(&w.ctx, d, Role::Employee).await;
    assert_eq!(summary_of(&w, &ck_d, room).await["unreadCount"], json!(1));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_open_is_allowed_to_author_and_admin_member_only() {
    let w = world().await;
    let admin = seed_user(&w.ctx, "ev_adm", "Админов А.А.", "admin").await;
    let ck_admin = cookie(&w.ctx, admin, Role::Admin).await;
    let outsider = seed_user(&w.ctx, "ev_out", "Орлова О.О.", "admin").await;
    let ck_out = cookie(&w.ctx, outsider, Role::Admin).await;
    let ck_c = cookie(&w.ctx, w.c, Role::Employee).await;
    let room = seed_room(&w.ctx, w.a, "Обычная", &[w.b, w.c, admin]).await;
    ok(
        &w,
        "im_member_remove",
        &w.ck_a,
        json!({ "conversationId": room, "userId": w.c }),
    )
    .await;
    let dialog = ok(&w, "im_open_dialog", &w.ck_b, json!({ "peerUserId": w.a })).await["id"]
        .as_i64()
        .expect("dialog");
    let archived = seed_room(&w.ctx, w.a, "Архивная", &[w.b]).await;
    sql(
        &w,
        "UPDATE im_conversations SET archived_at_utc = 1700000000 WHERE id = ?1",
        archived,
    )
    .await;

    for (ck, conv, want) in [
        (&w.ck_b, room, StatusCode::FORBIDDEN),
        (&ck_c, room, StatusCode::FORBIDDEN),
        (&ck_out, room, StatusCode::NOT_FOUND),
        (&w.ck_a, 999_999, StatusCode::NOT_FOUND),
        (&w.ck_a, dialog, StatusCode::BAD_REQUEST),
        (&w.ck_a, archived, StatusCode::CONFLICT),
        (&w.ck_a, w.conv, StatusCode::CONFLICT),
    ] {
        let (st, r) = open_to_all(&w, ck, conv).await;
        assert_eq!(st, want, "{conv}: {r}");
    }
    assert_eq!(
        one(
            &w,
            "SELECT COUNT(*) FROM im_conversations WHERE id = ?1 AND kind = 'room'",
            room
        ),
        1,
        "отказ изменил вид"
    );
    let (st, r) = open_to_all(&w, &ck_admin, room).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["kind"], json!("everyone"), "{r}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_open_from_moderation_needs_no_membership_and_is_journaled() {
    let w = world().await;
    let admin = seed_user(&w.ctx, "ev_adm", "Админов А.А.", "admin").await;
    let ck_admin = cookie(&w.ctx, admin, Role::Admin).await;
    let manager = seed_user(&w.ctx, "ev_mgr", "Менеджеров М.М.", "manager").await;
    let ck_mgr = cookie(&w.ctx, manager, Role::Manager).await;
    let room = seed_room(&w.ctx, w.a, "Обычная", &[w.b]).await;
    let body = json!({ "conversationId": room });
    for ck in [&ck_mgr, &w.ck_a] {
        let (st, r) = post(&w.ctx, "chatmod_room_open_to_all", ck, body.clone()).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{r}");
    }
    let r = ok(&w, "chatmod_room_open_to_all", &ck_admin, body.clone()).await;
    assert_eq!(r["changed"], json!(true), "{r}");
    assert_eq!(
        one(
            &w,
            "SELECT COUNT(*) FROM im_moderation_log \
             WHERE action = 'room_open_to_all' AND conversation_id = ?1",
            room
        ),
        1
    );
    assert_eq!(
        summary_of(&w, &ck_mgr, room).await["kind"],
        json!("everyone")
    );
    assert_eq!(role_of(&w, room, w.a).0, "creator");
    let (st, r) = post(&w.ctx, "chatmod_room_open_to_all", &ck_admin, body).await;
    assert_eq!(st, StatusCode::CONFLICT, "{r}");
}

/// WR-03: системная запись-участник после «Открыть для всех» (из чата и из модерации)
/// получает сигнал списка: комната у неё в кэше, а в получателях эффекта её уже нет.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_open_signals_the_list_to_dropped_system_member() {
    let w = world().await;
    let sys = system_id(&w).await;
    let admin = seed_user(&w.ctx, "ev_adm3", "Админов А.А.", "admin").await;
    let ck_admin = cookie(&w.ctx, admin, Role::Admin).await;
    for via_moderation in [false, true] {
        let room = create_conversation(&w.ctx, sys, "room", Some("Служебная"), &[w.b, admin])
            .await
            .expect("комната");
        let mut sys_rx = w.ctx.im_hub.subscribe(sys);
        let mut b_rx = w.ctx.im_hub.subscribe(w.b);
        let body = json!({ "conversationId": room });
        let route = if via_moderation {
            "chatmod_room_open_to_all"
        } else {
            "im_room_open_to_all"
        };
        ok(&w, route, &ck_admin, body).await;
        assert!(
            drain(&mut sys_rx).contains(&list_signal(room)),
            "{route}: системная запись не узнала, что комнаты больше нет"
        );
        assert!(
            !drain(&mut b_rx).contains(&list_signal(room)),
            "{route}: годному участнику сигнал списка не нужен"
        );
    }
}

/// D-03: системная учётная запись во «всех» не входит и роль Автора не держит.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_open_hands_the_role_from_the_system_author() {
    let w = world().await;
    let admin = seed_user(&w.ctx, "ev_adm", "Админов А.А.", "admin").await;
    let ck_admin = cookie(&w.ctx, admin, Role::Admin).await;
    let sys = system_id(&w).await;
    // Десктоп создаёт комнаты под системной записью; серверный посев её не принимает.
    let room = create_conversation(&w.ctx, sys, "room", Some("Служебная"), &[w.b])
        .await
        .expect("комната");
    ok(
        &w,
        "chatmod_room_open_to_all",
        &ck_admin,
        json!({ "conversationId": room }),
    )
    .await;
    assert_eq!(role_of(&w, room, sys).0, "member");
    assert_eq!(role_of(&w, room, w.b).0, "creator");
}
