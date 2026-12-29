//! Расследование чатов заявок на маршрутах (Фаза 56-39, RCH-06; D-21..D-25): вне режима
//! Администратор работает с заявкой как все и лишнего не видит, в режиме читает удалённое и
//! удалённые заявки, а каждое открытие попадает в журнал. Имена и тексты вымышленные.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

use trackly_app::dto::chat_moderation::{
    ModConversationOpenRequestDto, ModLogListRequestDto, ModRequestsListRequestDto,
    ModeSetRequestDto,
};
use trackly_app::services::attachment_service::ParentRef;
use trackly_app::services::im_moderation_service::ModKey;
use trackly_app::tauri_cmds::chat_moderation as cm;
use trackly_app::tauri_cmds::users::resolve_tauri_identity;
use trackly_core::auth::Role;
use trackly_core::domain::attachments::ParentKind;
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;

mod attachments_support;
mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::{audit, ident, soft_delete_request, upload};
use im_support::http::{app, post};
use request_chat_support::{delete, edit, sent, world, Person, World};

/// Текст удалённого сообщения; одним словом, чтобы его нашёл поиск.
const SECRET: &str = "квитанция";
/// Прежний текст исправленного сообщения.
const OLD: &str = "черновая формулировка";

async fn ok(w: &World, name: &str, p: &Person, body: Value) -> Value {
    let (st, r) = post(&w.ctx, name, &p.ck, body).await;
    assert_eq!(st, StatusCode::OK, "{name}, {}: {r}", p.name);
    r
}

async fn mode(w: &World, on: bool) {
    let r = ok(w, "chatmod_mode_set", &w.admin, json!({ "enabled": on })).await;
    assert_eq!(r["active"], on, "{r}");
}

fn conv(w: &World) -> Value {
    json!({ "conversationId": w.conv })
}

fn at(w: &World, mid: i64) -> Value {
    json!({ "conversationId": w.conv, "messageId": mid })
}

fn by_number(w: &World) -> Value {
    json!({ "query": w.request.to_string() })
}

/// Все записи журнала модерации; с `action` - только такие.
fn log_count(w: &World, action: &str) -> i64 {
    let sql = "SELECT COUNT(*) FROM im_moderation_log WHERE ?1 = '' OR action = ?1";
    let conn = w.ctx.readers.acquire();
    conn.query_row(sql, [action], |r| r.get(0)).expect("журнал")
}

/// Сообщение ленты по id.
fn message(r: &Value, mid: i64) -> Value {
    let list = r["messages"].as_array().expect("messages");
    let found = list.iter().find(|m| m["id"] == mid);
    found.unwrap_or_else(|| panic!("нет {mid}: {r}")).clone()
}

/// Сообщение автора заявки с картинкой: `(сообщение, файл)`.
async fn sent_with_file(w: &World, text: &str) -> (i64, i64) {
    let parent = ParentRef {
        kind: ParentKind::ImDraft,
        id: w.conv,
    };
    let who = ident(w.author.id, Role::Employee);
    let png = attachments_support::tiny_png();
    let up = upload(&w.ctx, &who, parent, "фото.png", &png).await;
    let file = up.expect("загрузка").attachment.expect("принят").id;
    let doc = json!({ "v": 1, "doc": { "type": "doc", "content": [
        { "type": "image", "attrs": { "attachmentId": file } },
        { "type": "paragraph", "content": [{ "type": "text", "text": text }] },
    ]}});
    let body = json!({ "conversationId": w.conv, "clientMsgId": "mr-file1",
                       "doc": doc.to_string() });
    let r = ok(w, "im_send", &w.author, body).await;
    (r["message"]["id"].as_i64().expect("id"), file)
}

async fn file(w: &World, p: &Person, id: i64, what: &str) -> StatusCode {
    let req = Request::builder()
        .uri(format!("/api/v1/attachments/{id}/{what}"))
        .header("cookie", &p.ck)
        .body(Body::empty())
        .unwrap();
    app(&w.ctx).oneshot(req).await.unwrap().status()
}

async fn delete_by_author(w: &World, mid: i64) {
    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
}

// ---- Доступ ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn list_and_open_need_admin_and_mode() {
    let w = world().await;
    sent(&w.ctx, &w.author.ck, w.conv, "mr-0001", SECRET).await;
    let calls = [
        ("chatmod_requests_list", by_number(&w)),
        ("chatmod_conversation_open", conv(&w)),
        ("chatmod_history", conv(&w)),
    ];
    for (name, body) in &calls {
        let (st, r) = post(&w.ctx, name, &w.admin.ck, body.clone()).await;
        assert_eq!(st, StatusCode::CONFLICT, "{name}: {r}");
        assert_eq!(r["code"], "INVESTIGATION_OFF", "{name}: {r}");
    }
    // Режим Администратора другим ролям ничего не открывает.
    for on in [false, true] {
        if on {
            mode(&w, true).await;
        }
        let logged = log_count(&w, "");
        for p in [&w.manager, &w.author, &w.participant, &w.outsider] {
            for (name, body) in &calls {
                let (st, r) = post(&w.ctx, name, &p.ck, body.clone()).await;
                assert_eq!(st, StatusCode::FORBIDDEN, "{name}, {}: {r}", p.name);
                assert!(!r.to_string().contains(SECRET), "{name}, {}", p.name);
            }
        }
        assert_eq!(log_count(&w, ""), logged, "отказ в журнал не пишется");
    }
    w.ctx.shutdown.cancel();
}

// ---- Вне режима ----

/// D-21: обычная работа Администратора с чужой заявкой журнал модерации не пополняет.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn normal_admin_work_leaves_no_log() {
    let w = world().await;
    let (mid, id) = sent_with_file(&w, SECRET).await;
    let a = &w.admin;
    let request = json!({ "requestId": w.request });
    for (name, body) in [
        ("request_chat_open", request.clone()),
        ("request_chat_events", request.clone()),
        ("request_chat_people", request),
        ("request_chat_unread", json!({})),
        ("request_chat_search", json!({ "query": SECRET })),
        ("im_history", conv(&w)),
        ("im_sync", json!({ "conversationIds": [w.conv] })),
        (
            "im_mark_read",
            json!({ "conversationId": w.conv, "upToSeq": 1 }),
        ),
        ("im_message_info", at(&w, mid)),
        ("im_message_pin", at(&w, mid)),
        (
            "attachments_list",
            json!({ "parentKind": "request", "parentId": w.request }),
        ),
        ("attachments_delete", json!({ "id": id })),
        ("attachments_restore", json!({ "id": id })),
    ] {
        ok(&w, name, a, body).await;
    }
    assert_eq!(file(&w, a, id, "file").await, StatusCode::OK);
    let own = sent(&w.ctx, &a.ck, w.conv, "mr-0002", "ответ").await;
    let (st, r) = edit(&w.ctx, &a.ck, w.conv, own, "ответ исправлен").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = delete(&w.ctx, &a.ck, w.conv, own).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(log_count(&w, ""), 0, "обычная работа не журналируется");

    // Счётчик живой: та же переписка через расследование записи оставляет.
    mode(&w, true).await;
    ok(&w, "chatmod_conversation_open", a, conv(&w)).await;
    assert_eq!(log_count(&w, "conv_open"), 1);
    w.ctx.shutdown.cancel();
}

/// Ответы четырёх обычных маршрутов, где мог бы оказаться текст сообщения.
async fn four_routes(w: &World, p: &Person) -> Vec<(&'static str, Value)> {
    let mut out = Vec::new();
    for (name, body) in [
        ("request_chat_open", json!({ "requestId": w.request })),
        ("im_history", conv(w)),
        ("im_sync", json!({ "conversationIds": [w.conv] })),
        ("request_chat_search", json!({ "query": SECRET })),
    ] {
        out.push((name, ok(w, name, p, body).await));
    }
    out
}

/// Удалённый текст не отдаёт ни один обычный маршрут, даже когда режим включён. Сообщение
/// закреплено и процитировано: текст мог бы утечь и через плашку, и через цитату.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deleted_text_hidden_outside_mode() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "mr-0001", SECRET).await;
    let reply = json!({ "conversationId": w.conv, "clientMsgId": "mr-0002",
                        "text": "ответ", "replyToId": mid });
    let reply = ok(&w, "im_send", &w.participant, reply).await["message"]["id"].clone();
    ok(&w, "im_message_pin", &w.manager, at(&w, mid)).await;
    // Пока сообщение живо, текст есть на каждом из четырёх: проверка ниже не пустая.
    for (name, r) in four_routes(&w, &w.admin).await {
        assert!(r.to_string().contains(SECRET), "{name}: {r}");
    }
    delete_by_author(&w, mid).await;

    for on in [false, true] {
        if on {
            mode(&w, true).await;
        }
        for p in [&w.admin, &w.system, &w.manager, &w.author] {
            for (name, r) in four_routes(&w, p).await {
                assert!(!r.to_string().contains(SECRET), "{name}, {}: {r}", p.name);
            }
            // Само сообщение в ленте осталось, но пустое.
            let r = ok(&w, "im_history", p, conv(&w)).await;
            let m = message(&r, mid);
            assert_eq!(m["deleted"], true, "{m}");
            assert_eq!(m["bodyText"], "", "{m}");
            message(&r, reply.as_i64().expect("id"));
        }
    }
    let r = ok(&w, "chatmod_history", &w.admin, conv(&w)).await;
    assert_eq!(
        message(&r, mid)["bodyText"],
        SECRET,
        "в расследовании виден"
    );
    w.ctx.shutdown.cancel();
}

// ---- В режиме ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn investigation_shows_everything_with_one_record() {
    let w = world().await;
    audit(
        &w.ctx,
        w.request,
        "custom:accept",
        Some(w.manager.id),
        None,
        1_700_000_100,
    )
    .await;
    let gone = sent(&w.ctx, &w.author.ck, w.conv, "mr-0001", SECRET).await;
    let edited = sent(&w.ctx, &w.author.ck, w.conv, "mr-0002", OLD).await;
    let (st, r) = edit(&w.ctx, &w.author.ck, w.conv, edited, "чистовик").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    delete_by_author(&w, gone).await;
    mode(&w, true).await;
    let a = &w.admin;
    let title = format!("Заявка №{}", w.request);

    let r = ok(&w, "chatmod_requests_list", a, by_number(&w)).await;
    assert_eq!(r["migrated"], true, "{r}");
    let rows = r["rows"].as_array().expect("rows");
    let row = rows.iter().find(|x| x["requestId"] == w.request);
    let row = row.expect("заявка в списке");
    assert_eq!(row["conversationId"], w.conv, "{row}");
    assert_eq!(row["requestDeleted"], false, "{row}");
    assert_eq!(row["participantNames"][0], w.author.name, "{row}");
    // Участник находится по ФИО, текст сообщений списком не ищется и не отдаётся.
    let by_name = json!({ "query": w.participant.name });
    let r = ok(&w, "chatmod_requests_list", a, by_name).await;
    assert_eq!(r["rows"][0]["requestId"], w.request, "{r}");
    let by_text = json!({ "query": "чистовик" });
    let r = ok(&w, "chatmod_requests_list", a, by_text).await;
    assert_eq!((r["total"].as_i64(), &r["rows"]), (Some(0), &json!([])));
    assert_eq!(log_count(&w, "conv_open"), 0, "список журнал не пишет");

    let r = ok(&w, "chatmod_conversation_open", a, conv(&w)).await;
    assert_eq!(log_count(&w, "conv_open"), 1, "ровно одна запись");
    assert_eq!(r["conversation"]["title"], title, "{r}");
    assert_eq!(r["request"]["id"], w.request, "{r}");
    assert_eq!(r["request"]["deleted"], false, "{r}");
    let m = message(&r, gone);
    assert_eq!(
        (&m["deleted"], &m["bodyText"]),
        (&json!(true), &json!(SECRET))
    );
    // События те же, что в самой заявке, и среди них есть принятие.
    let request = json!({ "requestId": w.request });
    let normal = ok(&w, "request_chat_events", &w.manager, request).await;
    assert!(!normal["events"].as_array().expect("events").is_empty());
    assert_eq!(r["events"], normal["events"]);

    let r = ok(&w, "chatmod_revisions", a, at(&w, edited)).await;
    let versions = r["revisions"].as_array().expect("revisions");
    assert_eq!(versions.len(), 2, "{r}");
    assert!(versions.iter().any(|v| v["bodyText"] == OLD), "{r}");
    ok(&w, "chatmod_history", a, conv(&w)).await;
    assert_eq!(log_count(&w, "conv_open"), 1, "дочитывание записей не даёт");

    let log = ok(&w, "chatmod_log_list", a, json!({})).await;
    let rows = log["rows"].as_array().expect("rows");
    let opened = rows.iter().find(|x| x["action"] == "conv_open");
    let opened = opened.expect("запись об открытии");
    assert_eq!(opened["conversationTitle"], title, "{opened}");
    assert_eq!(opened["requestId"], w.request, "{opened}");
    assert_eq!(opened["actorUserId"], w.admin.id, "{opened}");
    for text in [SECRET, OLD] {
        assert!(!log.to_string().contains(text), "текста в журнале нет");
    }
    w.ctx.shutdown.cancel();
}

/// D-23: удалённой заявки вне расследования нет ни на одном маршруте, включая файлы.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deleted_request_only_in_mode() {
    let w = world().await;
    let (mid, id) = sent_with_file(&w, SECRET).await;
    let a = &w.admin;
    for what in ["file", "thumb"] {
        assert_eq!(file(&w, a, id, what).await, StatusCode::OK, "{what}: живая");
    }
    soft_delete_request(&w.ctx, w.request).await;
    let request = json!({ "requestId": w.request });
    let parent = json!({ "parentKind": "request", "parentId": w.request });
    let calls = [
        ("request_chat_open", request.clone()),
        ("request_chat_events", request.clone()),
        ("request_chat_people", request),
        (
            "request_chat_events_read",
            json!({ "requestId": w.request, "upToAuditId": 1 }),
        ),
        (
            "request_chat_mute",
            json!({ "requestId": w.request, "muted": true }),
        ),
        ("im_history", conv(&w)),
        ("im_message_info", at(&w, mid)),
        (
            "im_mark_read",
            json!({ "conversationId": w.conv, "upToSeq": 1 }),
        ),
        ("im_message_pin", at(&w, mid)),
        (
            "im_react",
            json!({ "conversationId": w.conv, "messageId": mid, "emoji": "👍", "present": true }),
        ),
        (
            "im_send",
            json!({ "conversationId": w.conv, "clientMsgId": "mr-0002", "text": "ответ" }),
        ),
        ("attachments_list", parent.clone()),
        ("attachments_history", parent),
        ("attachments_delete", json!({ "id": id })),
    ];
    // Сам по себе режим обычные маршруты не открывает: только расследование и файлы.
    for on in [false, true] {
        if on {
            mode(&w, true).await;
        }
        for p in [&w.admin, &w.manager, &w.author] {
            for (name, body) in &calls {
                let (st, r) = post(&w.ctx, name, &p.ck, body.clone()).await;
                assert_eq!(st, StatusCode::NOT_FOUND, "{name}, {}: {r}", p.name);
            }
            let r = ok(&w, "im_sync", p, json!({ "conversationIds": [w.conv] })).await;
            assert_eq!(r["conversations"], json!([]), "{}", p.name);
            let r = ok(&w, "request_chat_search", p, json!({ "query": SECRET })).await;
            assert_eq!(r["items"], json!([]), "{}", p.name);
            let want = if on && p.id == w.admin.id {
                StatusCode::OK
            } else {
                StatusCode::NOT_FOUND
            };
            for what in ["file", "thumb"] {
                let got = file(&w, p, id, what).await;
                assert_eq!(got, want, "{what}, {}, режим {on}", p.name);
            }
        }
    }

    let r = ok(&w, "chatmod_requests_list", a, by_number(&w)).await;
    assert_eq!(r["rows"][0]["requestId"], w.request, "{r}");
    assert_eq!(r["rows"][0]["requestDeleted"], true, "{r}");
    let r = ok(&w, "chatmod_conversation_open", a, conv(&w)).await;
    assert_eq!(r["request"]["deleted"], true, "{r}");
    assert_eq!(message(&r, mid)["attachments"][0]["id"], id, "{r}");
    assert_eq!(log_count(&w, "conv_open"), 1);

    mode(&w, false).await;
    assert_eq!(file(&w, a, id, "file").await, StatusCode::NOT_FOUND);
    w.ctx.shutdown.cancel();
}

/// Все таблицы прочтения разом.
fn reads(w: &World) -> String {
    let conn = w.ctx.readers.acquire();
    let mut out = String::new();
    for table in [
        "im_members",
        "im_reader_state",
        "im_read_advances",
        "im_message_reads",
    ] {
        let mut st = conn
            .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2, 3"))
            .unwrap_or_else(|e| panic!("{table}: {e}"));
        let columns = st.column_count();
        let mut rows = st.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            for i in 0..columns {
                out += &format!("{:?},", row.get_ref(i).unwrap());
            }
            out += &format!(" {table}\n");
        }
    }
    out
}

/// Просмотр в расследовании не двигает прочтение, не даёт ✓✓ и не виден в «Информации».
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn investigation_does_not_mark_read() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "mr-0001", SECRET).await;
    let seen = || async {
        let sync = json!({ "conversationIds": [w.conv] });
        let author = ok(&w, "im_sync", &w.author, sync).await;
        let info = ok(&w, "im_message_info", &w.author, at(&w, mid)).await;
        let unread = ok(&w, "request_chat_unread", &w.admin, json!({})).await;
        let ticks = author["conversations"][0]["conversation"]["peerLastReadSeq"].clone();
        (ticks, info["readers"].clone(), unread["items"].clone())
    };
    let before = seen().await;
    assert_eq!((&before.0, &before.1), (&Value::Null, &json!([])));
    assert_eq!(before.2[0]["count"], 1, "у Администратора непрочитанное");
    let state = reads(&w);

    mode(&w, true).await;
    for (name, body) in [
        ("chatmod_requests_list", by_number(&w)),
        ("chatmod_conversation_open", conv(&w)),
        ("chatmod_history", conv(&w)),
        ("chatmod_message_info", at(&w, mid)),
        ("chatmod_revisions", at(&w, mid)),
    ] {
        ok(&w, name, &w.admin, body).await;
    }
    assert_eq!(reads(&w), state, "прочтения не тронуты");
    assert_eq!(seen().await, before);

    // Обычное прочтение тем же человеком проверка замечает.
    let up_to = json!({ "conversationId": w.conv, "upToSeq": 1 });
    ok(&w, "im_mark_read", &w.admin, up_to).await;
    assert_ne!(reads(&w), state);
    assert_eq!(seen().await.0, 1, "✓✓ даёт обычное прочтение");
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn before_migration_the_list_says_so() {
    let w = world().await;
    mode(&w, true).await;
    let r = ok(&w, "chatmod_requests_list", &w.admin, json!({})).await;
    assert_eq!((&r["migrated"], &r["total"]), (&json!(true), &json!(1)));
    w.ctx
        .writer
        .execute(|conn| {
            let sql = "DELETE FROM app_settings WHERE key = 'request_chat_im_migrated'";
            conn.execute(sql, []).map_err(map_rusqlite)
        })
        .await
        .expect("признак снят");
    let r = ok(&w, "chatmod_requests_list", &w.admin, json!({})).await;
    assert_eq!(r, json!({ "migrated": false, "rows": [], "total": 0 }));
    w.ctx.shutdown.cancel();
}

// ---- Десктоп ----

/// Те же правила у команд Trackly: личность десктопа, ключ `ModKey::Desktop`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn desktop_follows_the_same_rules() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "mr-0001", SECRET).await;
    delete_by_author(&w, mid).await;
    soft_delete_request(&w.ctx, w.request).await;
    let who = resolve_tauri_identity(&w.ctx).await.expect("identity");
    assert_eq!(who.user_id, Some(w.system.id));
    let key = || ModKey::Desktop;
    let find = || ModRequestsListRequestDto {
        query: Some(w.request.to_string()),
        ..Default::default()
    };
    let target = || ModConversationOpenRequestDto {
        conversation_id: w.conv,
    };

    // Режим браузера десктопу не помогает.
    mode(&w, true).await;
    let logged = log_count(&w, "");
    let r = cm::build_chatmod_requests_list(&w.ctx, &who, key(), find()).await;
    assert!(matches!(r, Err(AppError::InvestigationOff)), "{r:?}");
    let r = cm::build_chatmod_conversation_open(&w.ctx, &who, key(), target()).await;
    assert!(matches!(r, Err(AppError::InvestigationOff)), "{r:?}");
    let manager = ident(w.manager.id, Role::Manager);
    let r = cm::build_chatmod_requests_list(&w.ctx, &manager, key(), find()).await;
    assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
    assert_eq!(log_count(&w, ""), logged);

    let on = ModeSetRequestDto { enabled: true };
    let st = cm::build_chatmod_mode_set(&w.ctx, &who, key(), on).await;
    assert!(st.expect("режим").active);
    let list = cm::build_chatmod_requests_list(&w.ctx, &who, key(), find()).await;
    let list = list.expect("список");
    assert_eq!((list.migrated, list.total), (true, 1));
    let row = &list.rows[0];
    assert_eq!((row.request_id, row.request_deleted), (w.request, true));
    let open = cm::build_chatmod_conversation_open(&w.ctx, &who, key(), target()).await;
    let open = open.expect("открытие");
    let m = open.messages.iter().find(|m| m.id == mid);
    assert_eq!(m.expect("сообщение").body_text, SECRET);
    assert!(open.request.expect("заявка").deleted);

    let all = ModLogListRequestDto::default();
    let log = cm::build_chatmod_log_list(&w.ctx, &who, all).await;
    let rows = log.expect("журнал").rows;
    let opened: Vec<_> = rows.iter().filter(|r| r.action == "conv_open").collect();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].via, "desktop");
    assert_eq!(opened[0].actor_label, "Администратор (десктоп)");
    assert_eq!(opened[0].request_id, Some(w.request));
    w.ctx.shutdown.cancel();
}
