//! Файлы сообщений заявки и блок «Вложения» (Фаза 56-13, D-18, D-19): шесть состояний файла,
//! каждое видно в четырёх местах - список, список удалённых, лента, прямая ссылка.
//! Имена вымышленные.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use rusqlite::params;
use serde_json::{json, Value};
use tower::ServiceExt;

use trackly_app::dto::attachment::AttachmentListDto;
use trackly_app::services::attachment_service::ParentRef;
use trackly_core::auth::Role;
use trackly_core::domain::attachments::ParentKind;
use trackly_infra::error_conversions::map_rusqlite;

mod attachments_support;
mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::{ident, soft_delete_request, upload};
use im_support::http::{app, post};
use im_support::seed_room;
use request_chat_support::{delete, set_status, world, Person, World};

/// Успешный вызов; возвращает ответ.
async fn ok(w: &World, cmd: &str, ck: &str, body: Value) -> Value {
    let (st, r) = post(&w.ctx, cmd, ck, body).await;
    assert_eq!(st, StatusCode::OK, "{cmd}: {r}");
    r
}

/// Картинка в черновике автора заявки; `n` делает содержимое разным.
async fn draft_file(w: &World, n: u32) -> i64 {
    let parent = ParentRef {
        kind: ParentKind::ImDraft,
        id: w.conv,
    };
    let who = ident(w.author.id, Role::Employee);
    let png = attachments_support::png_sized(8 + n, 9);
    let up = upload(&w.ctx, &who, parent, &format!("фото{n}.png"), &png)
        .await
        .expect("загрузка");
    up.attachment.expect("принят").id
}

fn doc(ids: &[i64], text: &str) -> String {
    let mut nodes: Vec<Value> = ids
        .iter()
        .map(|i| json!({"type": "image", "attrs": {"attachmentId": i}}))
        .collect();
    if !text.is_empty() {
        nodes.push(json!({"type": "paragraph", "content": [{"type": "text", "text": text}]}));
    }
    json!({"v": 1, "doc": {"type": "doc", "content": nodes}}).to_string()
}

/// Сообщение автора заявки с файлами.
async fn send_files(w: &World, ids: &[i64], text: &str) -> i64 {
    let body = json!({ "conversationId": w.conv, "clientMsgId": format!("cf-{}", ids[0]),
                       "doc": doc(ids, text) });
    let r = ok(w, "im_send", &w.author.ck, body).await;
    r["message"]["id"].as_i64().expect("id сообщения")
}

async fn edit_files(w: &World, mid: i64, ids: &[i64], text: &str) -> Value {
    let body = json!({ "conversationId": w.conv, "messageId": mid, "doc": doc(ids, text) });
    ok(w, "im_edit", &w.author.ck, body).await
}

async fn change(w: &World, op: &str, p: &Person, id: i64) -> StatusCode {
    let (st, _) = post(&w.ctx, op, &p.ck, json!({ "id": id })).await;
    st
}

async fn list(w: &World, p: &Person) -> AttachmentListDto {
    let body = json!({ "parentKind": "request", "parentId": w.request });
    let r = ok(w, "attachments_list", &p.ck, body).await;
    serde_json::from_value(r).expect("список вложений")
}

/// Файлы сообщения в ленте: `(id, удалён)`; `None` - сообщения в истории нет.
async fn feed(w: &World, p: &Person, mid: i64) -> Option<Vec<(i64, bool)>> {
    let r = ok(w, "im_history", &p.ck, json!({ "conversationId": w.conv })).await;
    let messages = r["messages"].as_array().expect("messages");
    let m = messages.iter().find(|m| m["id"] == mid)?;
    let files = m["attachments"].as_array().expect("attachments");
    let pair = |a: &Value| (a["id"].as_i64().unwrap(), a["deleted"].as_bool().unwrap());
    Some(files.iter().map(pair).collect())
}

async fn link(w: &World, p: &Person, id: i64) -> StatusCode {
    let req = Request::builder()
        .uri(format!("/api/v1/attachments/{id}/file"))
        .header("cookie", &p.ck)
        .body(Body::empty())
        .unwrap();
    app(&w.ctx).oneshot(req).await.unwrap().status()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    /// Во «Вложениях».
    Shown,
    /// Только у Администратора в списке удалённых.
    Removed,
    Nowhere,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Feed {
    File,
    Tile,
    Absent,
    /// Нет и самого сообщения: стёрто навсегда.
    NoMessage,
}

/// Четыре места одного состояния.
async fn assert_state(w: &World, what: &str, mid: i64, id: i64, place: Place, in_feed: Feed) {
    // 1. Список «Вложения»: одинаков для всех с доступом, файл помечен «из чата».
    for p in [&w.author, &w.participant, &w.manager, &w.admin] {
        let l = list(w, p).await;
        let found = l.items.iter().find(|a| a.id == id);
        assert_eq!(
            found.is_some(),
            place == Place::Shown,
            "{what}: «Вложения» глазами {}",
            p.name
        );
        assert!(found.is_none_or(|a| a.from_message), "{what}: облачко");
    }
    // 2. Список удалённых: только у Администратора.
    let removed = list(w, &w.admin).await.deleted;
    assert_eq!(
        removed.iter().any(|a| a.id == id),
        place == Place::Removed,
        "{what}: список удалённых"
    );
    for p in [&w.author, &w.manager] {
        assert!(
            list(w, p).await.deleted.is_empty(),
            "{what}: удалённые видны {}",
            p.name
        );
    }
    // 3. Содержимое сообщения в ленте.
    for p in [&w.author, &w.manager, &w.admin] {
        let got = match feed(w, p, mid).await {
            None => Feed::NoMessage,
            Some(files) => match files.into_iter().find(|(a, _)| *a == id) {
                Some((_, false)) => Feed::File,
                Some((_, true)) => Feed::Tile,
                None => Feed::Absent,
            },
        };
        assert_eq!(got, in_feed, "{what}: лента глазами {}", p.name);
    }
    // 4. Прямая ссылка: удалённый файл открывает только Администратор.
    let code = |open: bool| {
        if open {
            StatusCode::OK
        } else {
            StatusCode::NOT_FOUND
        }
    };
    for (p, open) in [
        (&w.author, place == Place::Shown),
        (&w.manager, place == Place::Shown),
        (&w.admin, place != Place::Nowhere),
        (&w.outsider, false),
    ] {
        assert_eq!(
            link(w, p, id).await,
            code(open),
            "{what}: ссылка у {}",
            p.name
        );
    }
}

fn rev(w: &World, mid: i64) -> i64 {
    w.ctx
        .readers
        .acquire()
        .query_row("SELECT rev FROM im_messages WHERE id = ?1", [mid], |r| {
            r.get(0)
        })
        .expect("rev")
}

/// Записать, кто удалил строку файла: у старых строк `deleted_by_user_id` мог быть NULL.
async fn set_deleted_by(w: &World, id: i64, user: Option<i64>) {
    let n = w
        .ctx
        .writer
        .execute(move |c| {
            c.execute(
                "UPDATE attachments SET deleted_by_user_id = ?2 \
                 WHERE id = ?1 AND deleted_at_utc IS NOT NULL",
                params![id, user],
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("deleted_by");
    assert_eq!(n, 1, "строка файла удалена");
}

// ---- Шесть состояний ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn live_file_is_everywhere() {
    let w = world().await;
    let id = draft_file(&w, 1).await;
    assert!(list(&w, &w.author).await.items.is_empty(), "черновик");
    let mid = send_files(&w, &[id], "с файлом").await;
    assert_state(&w, "живой", mid, id, Place::Shown, Feed::File).await;
    assert_eq!(link(&w, &w.system, id).await, StatusCode::OK);

    // Обычный файл заявки стоит рядом и облачка не имеет.
    let parent = ParentRef {
        kind: ParentKind::Request,
        id: w.request,
    };
    let who = ident(w.manager.id, Role::Manager);
    let own = upload(
        &w.ctx,
        &who,
        parent,
        "акт.png",
        &attachments_support::tiny_png(),
    )
    .await
    .expect("загрузка")
    .attachment
    .expect("принят");
    let l = list(&w, &w.author).await;
    let marks: Vec<_> = l.items.iter().map(|a| (a.id, a.from_message)).collect();
    assert_eq!(marks, [(id, true), (own.id, false)]);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deleted_message_then_one_file_deleted_keeps_other() {
    let w = world().await;
    let (a, b) = (draft_file(&w, 1).await, draft_file(&w, 2).await);
    let mid = send_files(&w, &[a, b], "два файла").await;
    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let before = rev(&w, mid);
    assert_eq!(
        change(&w, "attachments_delete", &w.manager, a).await,
        StatusCode::OK
    );
    assert!(rev(&w, mid) > before, "rev удалённого сообщения поднят");
    let what = "сообщение удалено, один файл удалён";
    assert_state(&w, what, mid, a, Place::Removed, Feed::Absent).await;
    assert_state(&w, what, mid, b, Place::Shown, Feed::Absent).await;

    // Второй подъём rev опять пишет пустой снимок: состав всё равно берётся из живого.
    assert_eq!(
        change(&w, "attachments_restore", &w.admin, a).await,
        StatusCode::OK
    );
    for id in [a, b] {
        assert_state(&w, "восстановлен", mid, id, Place::Shown, Feed::Absent).await;
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn message_deleted_by_author_keeps_the_file() {
    let w = world().await;
    let id = draft_file(&w, 1).await;
    let mid = send_files(&w, &[id], "с файлом").await;
    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_state(&w, "удалил автор", mid, id, Place::Shown, Feed::Absent).await;
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn message_deleted_by_admin_keeps_the_file_until_purge() {
    let w = world().await;
    let id = draft_file(&w, 1).await;
    let mid = send_files(&w, &[id], "с файлом").await;
    let target = json!({ "conversationId": w.conv, "messageId": mid });
    let mode = |on: bool| json!({ "enabled": on });
    ok(&w, "chatmod_mode_set", &w.admin.ck, mode(true)).await;
    ok(&w, "chatmod_message_delete", &w.admin.ck, target.clone()).await;
    ok(&w, "chatmod_mode_set", &w.admin.ck, mode(false)).await;
    let what = "удалил Администратор";
    assert_state(&w, what, mid, id, Place::Shown, Feed::Absent).await;

    ok(&w, "chatmod_mode_set", &w.admin.ck, mode(true)).await;
    ok(&w, "chatmod_message_purge", &w.admin.ck, target).await;
    let what = "«Удалить навсегда»";
    assert_state(&w, what, mid, id, Place::Nowhere, Feed::NoMessage).await;
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn file_deleted_from_attachments_and_restored() {
    let w = world().await;
    let id = draft_file(&w, 1).await;
    let mid = send_files(&w, &[id], "с файлом").await;
    // Права как у обычного вложения заявки: свой файл или персонал.
    assert_eq!(
        change(&w, "attachments_delete", &w.participant, id).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        change(&w, "attachments_delete", &w.outsider, id).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        change(&w, "attachments_delete", &w.author, id).await,
        StatusCode::OK
    );
    assert_state(&w, "удалён файл", mid, id, Place::Removed, Feed::Tile).await;
    let gone = list(&w, &w.admin).await.deleted.remove(0);
    assert_eq!(gone.deleted_by_id, Some(w.author.id));

    // У старых удалений автор не записан: файл в документе есть, значит удалён отдельно.
    set_deleted_by(&w, id, None).await;
    assert_state(&w, "автор неизвестен", mid, id, Place::Removed, Feed::Tile).await;

    assert_eq!(
        change(&w, "attachments_restore", &w.manager, id).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        change(&w, "attachments_restore", &w.admin, id).await,
        StatusCode::OK
    );
    assert_state(&w, "восстановлен", mid, id, Place::Shown, Feed::File).await;

    // Стёрт навсегда из списка удалённых: плитка в сообщении остаётся.
    change(&w, "attachments_delete", &w.admin, id).await;
    assert_eq!(
        change(&w, "attachments_purge", &w.manager, id).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        change(&w, "attachments_purge", &w.admin, id).await,
        StatusCode::OK
    );
    assert_state(&w, "файл стёрт", mid, id, Place::Nowhere, Feed::Tile).await;
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn file_removed_by_edit_is_nowhere_and_not_restorable() {
    let w = world().await;
    let (a, b) = (draft_file(&w, 1).await, draft_file(&w, 2).await);
    let mid = send_files(&w, &[a, b], "два файла").await;
    edit_files(&w, mid, &[b], "один файл").await;
    // Кто удалил, на решение не влияет: важна только ссылка из документа.
    for by in [None, Some(w.author.id)] {
        set_deleted_by(&w, a, by).await;
        let what = format!("убран правкой, deleted_by {by:?}");
        assert_state(&w, &what, mid, a, Place::Nowhere, Feed::Absent).await;
        assert_state(&w, &what, mid, b, Place::Shown, Feed::File).await;
        for op in ["attachments_restore", "attachments_purge"] {
            let st = change(&w, op, &w.admin, a).await;
            assert_eq!(st, StatusCode::NOT_FOUND, "{what}: {op}");
        }
    }
    // Удаление сообщения после правки убранный файл не возвращает.
    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let what = "правка, затем удаление";
    assert_state(&w, what, mid, a, Place::Nowhere, Feed::Absent).await;
    assert_state(&w, what, mid, b, Place::Shown, Feed::Absent).await;
    w.ctx.shutdown.cancel();
}

// ---- Прямая ссылка у удалённой заявки ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn removed_request_hides_files_outside_the_mode() {
    let w = world().await;
    let (a, b) = (draft_file(&w, 1).await, draft_file(&w, 2).await);
    let mid = send_files(&w, &[a, b], "два файла").await;
    change(&w, "attachments_delete", &w.admin, b).await;
    soft_delete_request(&w.ctx, w.request).await;
    let people = [&w.author, &w.manager, &w.admin, &w.system, &w.outsider];
    for id in [a, b] {
        for p in people {
            assert_eq!(link(&w, p, id).await, StatusCode::NOT_FOUND, "{}", p.name);
        }
    }
    let (st, _) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    for op in [
        "attachments_delete",
        "attachments_restore",
        "attachments_purge",
    ] {
        for id in [a, b] {
            let st = change(&w, op, &w.admin, id).await;
            assert_eq!(st, StatusCode::NOT_FOUND, "{op}");
        }
    }
    let on = json!({ "enabled": true });
    ok(&w, "chatmod_mode_set", &w.admin.ck, on).await;
    assert_eq!(link(&w, &w.admin, a).await, StatusCode::OK, "в режиме");
    assert_eq!(link(&w, &w.manager, a).await, StatusCode::NOT_FOUND);
    w.ctx.shutdown.cancel();
}

// ---- Синхронизация, события, счётчик ----

/// Клиент с прежним курсором получает сообщение с новым состоянием файла; «изменено»,
/// текст и непрочитанное прежние.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn file_change_reaches_sync_without_edited_mark_or_unread() {
    let w = world().await;
    let id = draft_file(&w, 1).await;
    let mid = send_files(&w, &[id], "с файлом").await;
    let unread = || async {
        let r = ok(&w, "request_chat_unread", &w.participant.ck, json!({})).await;
        r["items"].clone()
    };
    let events = || async {
        let body = json!({ "requestId": w.request });
        let r = ok(&w, "request_chat_events", &w.participant.ck, body).await;
        r["events"].clone()
    };
    let (unread_before, events_before) = (unread().await, events().await);
    assert_eq!(unread_before[0]["count"], 1, "{unread_before}");

    for (op, deleted, name) in [
        ("attachments_delete", true, "фото1.png"),
        ("attachments_restore", false, "фото1.png"),
        ("attachments_delete", true, "фото1.png"),
        ("attachments_purge", true, ""),
    ] {
        let cursor = rev(&w, mid);
        assert_eq!(change(&w, op, &w.admin, id).await, StatusCode::OK, "{op}");
        let body = json!({ "cursors": [{ "conversationId": w.conv, "rev": cursor }],
                           "conversationIds": [w.conv] });
        let r = ok(&w, "im_sync", &w.participant.ck, body).await;
        let got = r["conversations"][0]["messages"]
            .as_array()
            .unwrap_or_else(|| panic!("{op}: {r}"));
        assert_eq!(got.len(), 1, "{op}: {r}");
        assert_eq!(got[0]["id"], mid, "{op}");
        assert_eq!(got[0]["editedAtUtc"], Value::Null, "{op}: «изменено»");
        assert_eq!(got[0]["bodyText"], "\nс файлом", "{op}");
        assert_eq!(got[0]["attachments"][0]["deleted"], deleted, "{op}");
        assert_eq!(got[0]["attachments"][0]["name"], name, "{op}");
        assert_eq!(unread().await, unread_before, "{op}: счётчик");
        assert_eq!(events().await, events_before, "{op}: лента событий");
    }

    // Записи есть, на заявке и с маркером сообщения.
    let rows: Vec<(String, i64)> = {
        let conn = w.ctx.readers.acquire();
        let mut st = conn
            .prepare(
                "SELECT action, json_extract(payload_json, '$.message_id') FROM audit_log \
                 WHERE entity_type = 'request' AND entity_id = ?1 \
                   AND action LIKE 'custom:attachment_%' ORDER BY id",
            )
            .unwrap();
        let rows = st
            .query_map([w.request], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        rows.collect::<Result<_, _>>().unwrap()
    };
    let want = ["deleted", "restored", "deleted", "purged"]
        .map(|a| (format!("custom:attachment_{a}"), mid));
    assert_eq!(rows, want);
    w.ctx.shutdown.cancel();
}

/// Ленту и блок «Вложения» известили обоих, повторное удаление молчит.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn file_change_signals_feed_and_attachments() {
    let w = world().await;
    let id = draft_file(&w, 1).await;
    send_files(&w, &[id], "с файлом").await;
    let mut rx = w.ctx.ws_broadcast.subscribe();
    let mut take = || -> Vec<Value> {
        std::iter::from_fn(|| rx.try_recv().ok())
            .map(|e| serde_json::to_value(e).unwrap())
            .collect()
    };
    for op in [
        "attachments_delete",
        "attachments_restore",
        "attachments_delete",
        "attachments_purge",
    ] {
        assert_eq!(change(&w, op, &w.admin, id).await, StatusCode::OK, "{op}");
        let events = take();
        let kinds: Vec<_> = events.iter().map(|e| e["type"].as_str().unwrap()).collect();
        assert_eq!(
            kinds,
            ["request_chat_changed", "attachments_changed"],
            "{op}"
        );
        assert_eq!(events[0]["conversationId"], w.conv, "{op}");
        assert_eq!(events[0]["requestId"], w.request, "{op}");
        assert_eq!(events[1]["parentKind"], "request", "{op}");
        assert_eq!(events[1]["parentId"], w.request, "{op}");
        assert_eq!(events[1]["requestedByUserId"], w.author.id, "{op}");
        if op == "attachments_delete" {
            assert_eq!(change(&w, op, &w.admin, id).await, StatusCode::OK);
            assert_eq!(take(), Vec::<Value>::new(), "повторное удаление");
        }
    }
    w.ctx.shutdown.cancel();
}

/// Закрытая заявка: чат только для чтения, но «Вложениями» управляют как раньше.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn closed_request_still_manages_attachments() {
    let w = world().await;
    let id = draft_file(&w, 1).await;
    let mid = send_files(&w, &[id], "с файлом").await;
    set_status(&w.ctx, w.request, "completed").await;
    assert_eq!(
        change(&w, "attachments_delete", &w.manager, id).await,
        StatusCode::OK
    );
    assert_state(&w, "закрыта", mid, id, Place::Removed, Feed::Tile).await;
    w.ctx.shutdown.cancel();
}

// ---- Удалённый файл в правке, цитате и пересылке ----

/// Удалённый файл не мешает автору править текст; убрать плитку он тоже может.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn message_with_a_deleted_file_can_be_edited() {
    let w = world().await;
    let (a, b) = (draft_file(&w, 1).await, draft_file(&w, 2).await);
    let mid = send_files(&w, &[a, b], "текст").await;
    change(&w, "attachments_delete", &w.manager, a).await;

    let before = rev(&w, mid);
    let same = edit_files(&w, mid, &[a, b], "текст").await;
    assert_eq!(rev(&w, mid), before, "сохранение без изменений: {same}");
    edit_files(&w, mid, &[a, b], "новый текст").await;
    assert_state(&w, "текст исправлен", mid, a, Place::Removed, Feed::Tile).await;
    assert_state(&w, "текст исправлен", mid, b, Place::Shown, Feed::File).await;

    edit_files(&w, mid, &[b], "новый текст").await;
    assert_state(&w, "плитка убрана", mid, a, Place::Nowhere, Feed::Absent).await;
    w.ctx.shutdown.cancel();
}

/// Пересылка не воскрешает удалённый файл, цитата говорит, что его нет.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deleted_file_is_not_forwarded_and_not_quoted() {
    let w = world().await;
    let id = draft_file(&w, 1).await;
    let mid = send_files(&w, &[id], "").await;
    let room = seed_room(&w.ctx, w.author.id, "Общая", &[w.outsider.id]).await;
    let forward = |cid: &'static str| {
        let body = json!({ "sourceConversationId": w.conv, "messageId": mid,
                           "targets": [{ "conversationId": room, "clientMsgId": cid }] });
        post(&w.ctx, "im_forward", &w.author.ck, body)
    };
    let copies = || {
        let conn = w.ctx.readers.acquire();
        conn.query_row(
            "SELECT COUNT(*) FROM attachments a JOIN im_messages m ON m.id = a.parent_id \
             WHERE a.parent_kind = 'im_message' AND m.conversation_id = ?1",
            [room],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    let (st, r) = forward("ff-00001").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(copies(), 1, "живой файл уходит с копией");

    change(&w, "attachments_delete", &w.manager, id).await;
    let (_, r) = forward("ff-00002").await;
    assert_eq!(copies(), 1, "удалённый файл не копируется: {r}");

    let body = json!({ "conversationId": w.conv, "clientMsgId": "ff-00003", "text": "ответ",
                       "replyToId": mid });
    let r = ok(&w, "im_send", &w.manager.ck, body).await;
    assert_eq!(r["message"]["replyTo"]["preview"], "Файл удалён", "{r}");
    w.ctx.shutdown.cancel();
}
