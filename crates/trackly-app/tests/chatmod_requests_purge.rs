//! «Удалить навсегда» для сообщений заявок (Фаза 56-18, RCH-06; D-17, D-18, D-25, D-31).
//! Стёртый текст ищется перебором всех таблиц базы, а не по списку известных мест.
//! Имена и тексты вымышленные.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use rusqlite::params;
use serde_json::{json, Value};
use tower::ServiceExt;

use trackly_app::dto::printer::WsEvent;
use trackly_app::dto::repair::{RepairCreateDto, RepairMergeDto, RepairMoveChoiceDto};
use trackly_app::services::attachment_service::ParentRef;
use trackly_core::auth::Role;
use trackly_core::domain::attachments::ParentKind;
use trackly_infra::error_conversions::map_rusqlite;

mod attachments_support;
mod chat_support;
mod entities_support;
mod im_support;
mod repair_support;
mod request_chat_support;
use chat_support::{audit, ident, message, upload};
use entities_support::fixture::{admin, collect_events, drain, seed_device, seed_place};
use im_support::http::{app, post};
use im_support::seed_room;
use repair_support::manager;
use request_chat_support::{delete, migrate_seeded, set_status, unmigrate, world, Person, World};

/// Слово, которого больше нигде в базе нет.
const MARK: &str = "ъщэюжъ";
/// Хвост трёхбуквенного куска «ъщэ»: в индексе FTS5 общее начало соседних кусков не
/// хранится, поэтому ищутся последние две буквы.
const FTS_PIECE: &str = "щэ";
const NEIGHBOUR: &str = "соседнее сообщение";

async fn ok(w: &World, name: &str, p: &Person, body: Value) -> Value {
    let (st, r) = post(&w.ctx, name, &p.ck, body).await;
    assert_eq!(st, StatusCode::OK, "{name}, {}: {r}", p.name);
    r
}

fn at(w: &World, mid: i64) -> Value {
    json!({ "conversationId": w.conv, "messageId": mid })
}

async fn exec(w: &World, sql: &'static str, p: Vec<i64>) {
    let run = w.ctx.writer.execute(move |conn| {
        conn.execute(sql, rusqlite::params_from_iter(p))
            .map_err(map_rusqlite)
    });
    run.await.expect(sql);
}

fn get<T: rusqlite::types::FromSql>(w: &World, sql: &str, id: i64) -> T {
    let conn = w.ctx.readers.acquire();
    conn.query_row(sql, [id], |r| r.get(0)).expect(sql)
}

/// Места, где встречаются байты `needle`: «таблица.колонка». Перебираются все таблицы из
/// `sqlite_master`, в том числе служебные таблицы FTS, и все их колонки любого типа.
fn places(w: &World, needle: &str) -> Vec<String> {
    let conn = w.ctx.readers.acquire();
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for known in ["chat_messages", "im_messages_fts_data", "audit_log"] {
        assert!(
            tables.iter().any(|t| t == known),
            "перебор пропустил {known}"
        );
    }
    let mut found = Vec::new();
    for t in tables {
        let columns: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info(?1)")
            .unwrap()
            .query_map([&t], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(!columns.is_empty(), "{t}: колонок не видно");
        for c in columns {
            let sql =
                format!("SELECT COUNT(*) FROM \"{t}\" WHERE instr(CAST(\"{c}\" AS BLOB), ?1) > 0");
            let n: i64 = conn
                .query_row(&sql, params![needle.as_bytes()], |r| r.get(0))
                .unwrap_or_else(|e| panic!("{t}.{c}: {e}"));
            if n > 0 {
                found.push(format!("{t}.{c}"));
            }
        }
    }
    found
}

/// Файл старого сообщения: до Фазы 56 он лежал у заявки со ссылкой на сообщение.
async fn legacy_file(w: &World, legacy: i64, n: u32) -> i64 {
    legacy_file_of(w, w.request, legacy, n).await
}

/// Файл, приложенный к самой заявке; у одного `n` всегда одно содержимое.
async fn plain_file(w: &World, request: i64, n: u32) -> i64 {
    let parent = ParentRef {
        kind: ParentKind::Request,
        id: request,
    };
    let who = ident(w.author.id, Role::Employee);
    let png = attachments_support::png_sized(8 + n, 9);
    let up = upload(&w.ctx, &who, parent, &format!("фото{n}.png"), &png).await;
    up.expect("загрузка").attachment.expect("принят").id
}

async fn legacy_file_of(w: &World, request: i64, legacy: i64, n: u32) -> i64 {
    let id = plain_file(w, request, n).await;
    let sql = "UPDATE attachments SET message_id = ?2 WHERE id = ?1";
    exec(w, sql, vec![id, legacy]).await;
    id
}

/// Старое сообщение автора заявки.
async fn legacy(w: &World, text: &str, at: i64) -> i64 {
    message(&w.ctx, w.request, Some(w.author.id), text, at, None).await
}

/// Переносит старую переписку: мир создан уже перенесённым.
async fn migrate(w: &World) {
    migrate_seeded(&w.ctx).await;
}

/// Сообщения, в которые перешло старое.
fn moved(w: &World, legacy: i64) -> Vec<i64> {
    let conn = w.ctx.readers.acquire();
    let mut st = conn
        .prepare("SELECT id FROM im_messages WHERE legacy_chat_id = ?1 ORDER BY seq")
        .unwrap();
    let rows = st.query_map([legacy], |r| r.get(0)).unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

fn old_body(w: &World, legacy: i64) -> String {
    get(w, "SELECT body FROM chat_messages WHERE id = ?1", legacy)
}

fn hash_of(w: &World, file: i64) -> String {
    get(
        w,
        "SELECT content_hash FROM attachments WHERE id = ?1",
        file,
    )
}

fn blob(w: &World, hash: &str) -> bool {
    w.ctx.chatmod.store.blob_exists(hash)
}

async fn link(w: &World, id: i64) -> StatusCode {
    let req = Request::builder()
        .uri(format!("/api/v1/attachments/{id}/file"))
        .header("cookie", &w.admin.ck)
        .body(Body::empty())
        .unwrap();
    app(&w.ctx).oneshot(req).await.unwrap().status()
}

/// Файлы заявки у Администратора: живые и список удалённых.
async fn listed(w: &World) -> (Vec<i64>, Vec<i64>) {
    let body = json!({ "parentKind": "request", "parentId": w.request });
    let r = ok(w, "attachments_list", &w.admin, body).await;
    let ids = |key: &str| {
        let list = r[key].as_array().unwrap_or_else(|| panic!("{key}: {r}"));
        list.iter().map(|a| a["id"].as_i64().unwrap()).collect()
    };
    (ids("items"), ids("deleted"))
}

async fn delete_by_author(w: &World, mid: i64) {
    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
}

async fn mode_on(w: &World) {
    ok(w, "chatmod_mode_set", &w.admin, json!({ "enabled": true })).await;
}

fn logged(w: &World, action: &str) -> i64 {
    let sql = "SELECT COUNT(*) FROM im_moderation_log WHERE action = ?1 AND conversation_id = ?2";
    let conn = w.ctx.readers.acquire();
    conn.query_row(sql, params![action, w.conv], |r| r.get(0))
        .expect("журнал")
}

/// События ленты заявки и счётчик непрочитанного у Менеджера, который чат не открывал.
async fn events_and_unread(w: &World) -> (Vec<i64>, Value) {
    let r = ok(
        w,
        "request_chat_events",
        &w.manager,
        json!({ "requestId": w.request }),
    )
    .await;
    let events = r["events"].as_array().unwrap_or_else(|| panic!("{r}"));
    let ids = events.iter().map(|e| e["auditId"].as_i64().unwrap());
    let unread = ok(w, "request_chat_unread", &w.manager, json!({})).await;
    (ids.collect(), unread)
}

// ---- Текст ----

/// D-31: после стирания текста нет ни в одной таблице, соседние строки целы.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn purged_text_is_in_no_table() {
    let w = world().await;
    // Сообщение несуществующей заявки не переносится и сдвигает номера: номер нового
    // сообщения совпадает с номером чужой старой строки (T-56-18-02).
    let foreign = message(&w.ctx, 9_999, None, "чужая строка", 90, None).await;
    let old = legacy(&w, &format!("пароль {MARK} от шкафа"), 100).await;
    let near = legacy(&w, NEIGHBOUR, 200).await;
    let file = legacy_file(&w, old, 1).await;
    let hash = hash_of(&w, file);
    migrate(&w).await;
    let (mid, near_mid) = (moved(&w, old)[0], moved(&w, near)[0]);
    assert_eq!(mid, foreign, "номера обязаны пересекаться");

    let doc = json!({ "v": 1, "doc": { "type": "doc", "content": [
        { "type": "paragraph", "content": [{ "type": "text", "text": format!("код {MARK}, верно") }] },
        { "type": "image", "attrs": { "attachmentId": file } },
    ]}});
    let mut body = at(&w, mid);
    body["doc"] = json!(doc.to_string());
    ok(&w, "im_edit", &w.author, body).await;
    let reply = json!({ "conversationId": w.conv, "clientMsgId": "pu-0001",
                        "text": "спасибо", "replyToId": mid });
    let r = ok(&w, "im_send", &w.participant, reply).await;
    let reply_mid = r["message"]["id"].as_i64().unwrap();
    for m in [mid, near_mid] {
        let sql = "INSERT INTO im_message_reads (message_id, user_id, at_utc) VALUES (?1, ?2, 5)";
        exec(&w, sql, vec![m, w.manager.id]).await;
    }

    let live = places(&w, MARK);
    for place in [
        "chat_messages.body",
        "im_messages.body_json",
        "im_messages_fts_content.c0",
        "im_message_revisions.body_text",
    ] {
        assert!(live.iter().any(|p| p == place), "{place}: {live:?}");
    }
    delete_by_author(&w, mid).await;
    // Обычное удаление текст прячет, но не стирает: иначе проверка ниже была бы пустой.
    let marker_found_before = places(&w, MARK);
    assert!(marker_found_before.len() >= 3, "{marker_found_before:?}");
    let pieces = places(&w, FTS_PIECE);
    assert!(
        pieces.iter().any(|p| p == "im_messages_fts_data.block"),
        "куски текста в индексе: {pieces:?}"
    );

    let mut rx = w.ctx.ws_broadcast.subscribe();
    ok(&w, "chatmod_message_purge", &w.admin, at(&w, mid)).await;
    let marker_found_after = places(&w, MARK);
    assert_eq!(marker_found_after, Vec::<String>::new());
    assert_eq!(places(&w, FTS_PIECE), Vec::<String>::new(), "куски текста");
    let kinds: Vec<Value> = std::iter::from_fn(|| rx.try_recv().ok())
        .map(|e| serde_json::to_value(e).unwrap()["type"].clone())
        .collect();
    assert_eq!(kinds, ["request_chat_changed", "attachments_changed"]);

    // Файла нет в списках, по ссылке и на диске.
    assert_eq!(listed(&w).await, (vec![], vec![]));
    assert_eq!(link(&w, file).await, StatusCode::NOT_FOUND);
    assert!(!blob(&w, &hash), "файл остался на диске");

    // Чужое не задето; сама старая строка на месте, пустая.
    assert_eq!(old_body(&w, old), "");
    assert_eq!(old_body(&w, near), NEIGHBOUR);
    assert_eq!(old_body(&w, foreign), "чужая строка");
    let sql = "SELECT body_text FROM im_messages WHERE id = ?1";
    assert_eq!(get::<String>(&w, sql, near_mid), NEIGHBOUR);
    assert_eq!(get::<String>(&w, sql, reply_mid), "спасибо");
    let sql = "SELECT COUNT(*) FROM im_message_reads WHERE message_id = ?1";
    assert_eq!(get::<i64>(&w, sql, mid), 0);
    assert_eq!(get::<i64>(&w, sql, near_mid), 1);
    // Поиск по соседу жив после уплотнения индекса.
    let found = ok(
        &w,
        "request_chat_search",
        &w.manager,
        json!({ "query": "соседнее" }),
    )
    .await;
    assert!(found.to_string().contains(NEIGHBOUR), "{found}");
    w.ctx.shutdown.cancel();
}

/// Старое сообщение с 11 файлами стало двумя. Стирание второй части, где текста нет,
/// стирает исходный текст; первая часть остаётся как была.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn purge_split_message() {
    let w = world().await;
    let old = legacy(&w, &format!("снимки {MARK}"), 100).await;
    let mut files = Vec::new();
    for n in 0..11 {
        files.push(legacy_file(&w, old, n).await);
    }
    let hashes: Vec<String> = files.iter().map(|f| hash_of(&w, *f)).collect();
    migrate(&w).await;
    let parts = moved(&w, old);
    assert_eq!(parts.len(), 2);
    assert!(old_body(&w, old).contains(MARK));

    delete_by_author(&w, parts[1]).await;
    ok(&w, "chatmod_message_purge", &w.admin, at(&w, parts[1])).await;
    assert_eq!(old_body(&w, old), "");
    assert!(!blob(&w, &hashes[10]), "файл второй части");
    assert!(hashes[..10].iter().all(|h| blob(&w, h)), "файлы первой");
    let sql = "SELECT body_text FROM im_messages WHERE id = ?1";
    assert!(get::<String>(&w, sql, parts[0]).contains(MARK));

    delete_by_author(&w, parts[0]).await;
    ok(&w, "chatmod_message_purge", &w.admin, at(&w, parts[0])).await;
    assert_eq!(places(&w, MARK), Vec::<String>::new());
    assert!(!hashes.iter().any(|h| blob(&w, h)), "файлы на диске");
    w.ctx.shutdown.cancel();
}

// ---- Файлы ----

/// Пересланная копия живёт сама: её текст и файл стирание исходного не трогает.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn purge_keeps_forwarded_copy_and_its_file() {
    let w = world().await;
    let old = legacy(&w, MARK, 100).await;
    let file = legacy_file(&w, old, 1).await;
    let hash = hash_of(&w, file);
    migrate(&w).await;
    let mid = moved(&w, old)[0];
    let room = seed_room(&w.ctx, w.author.id, "Склад", &[w.manager.id]).await;
    let body = json!({ "sourceConversationId": w.conv, "messageId": mid,
                       "targets": [{ "conversationId": room, "clientMsgId": "pu-fw01" }] });
    let r = ok(&w, "im_forward", &w.author, body).await;
    let copy = r["results"][0]["message"]["id"].as_i64().expect("копия");

    delete_by_author(&w, mid).await;
    ok(&w, "chatmod_message_purge", &w.admin, at(&w, mid)).await;
    assert_eq!(old_body(&w, old), "");
    assert_eq!(listed(&w).await, (vec![], vec![]));
    assert_eq!(link(&w, file).await, StatusCode::NOT_FOUND);
    assert!(blob(&w, &hash), "файл копии удалён вместе с исходным");
    let sql = "SELECT body_text FROM im_messages WHERE id = ?1";
    assert!(get::<String>(&w, sql, copy).contains(MARK));
    let sql =
        "SELECT COUNT(*) FROM attachments WHERE parent_kind = 'im_message' AND parent_id = ?1";
    assert_eq!(get::<i64>(&w, sql, copy), 1);

    // Последняя ссылка ушла: файла и текста больше нет нигде.
    let (st, r) = delete(&w.ctx, &w.author.ck, room, copy).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let target = json!({ "conversationId": room, "messageId": copy });
    ok(&w, "chatmod_message_purge", &w.admin, target).await;
    assert!(!blob(&w, &hash));
    assert_eq!(places(&w, MARK), Vec::<String>::new());
    w.ctx.shutdown.cancel();
}

/// D-17: в закрытой заявке автор удалить не может, Администратор в режиме может.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn admin_delete_in_closed_request_keeps_file() {
    let w = world().await;
    let old = legacy(&w, MARK, 100).await;
    let file = legacy_file(&w, old, 1).await;
    let hash = hash_of(&w, file);
    migrate(&w).await;
    let mid = moved(&w, old)[0];
    set_status(&w.ctx, w.request, "completed").await;

    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert!(st.is_client_error(), "закрытая заявка: {st} {r}");
    let (st, r) = post(&w.ctx, "chatmod_message_delete", &w.admin.ck, at(&w, mid)).await;
    assert_eq!(st, StatusCode::CONFLICT, "без режима: {r}");
    assert_eq!(logged(&w, "message_delete"), 0);

    mode_on(&w).await;
    ok(&w, "chatmod_message_delete", &w.admin, at(&w, mid)).await;
    assert_eq!(logged(&w, "message_delete"), 1);
    let sql = "SELECT deleted_by_user_id FROM im_messages WHERE id = ?1";
    assert_eq!(get::<i64>(&w, sql, mid), w.admin.id);
    assert_eq!(listed(&w).await, (vec![file], vec![]), "файл остаётся");
    assert_eq!(link(&w, file).await, StatusCode::OK);
    // Удаление - ещё не стирание.
    assert_eq!(old_body(&w, old), MARK);

    ok(&w, "chatmod_message_purge", &w.admin, at(&w, mid)).await;
    assert_eq!(logged(&w, "message_purge"), 1);
    assert_eq!(places(&w, MARK), Vec::<String>::new());
    assert_eq!(listed(&w).await, (vec![], vec![]));
    assert!(!blob(&w, &hash));
    w.ctx.shutdown.cancel();
}

/// Старые записи о файле сообщения не знали `message_id`. Пока есть строка вложения, лента
/// узнаёт их по ней; после стирания файла любым из двух путей они не должны всплыть.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn old_file_events_stay_hidden_after_purge() {
    let w = world().await;
    let by_message = legacy(&w, "первое", 100).await;
    let by_file = legacy(&w, "второе", 200).await;
    let f1 = legacy_file(&w, by_message, 1).await;
    let f2 = legacy_file(&w, by_file, 2).await;
    for f in [f1, f2] {
        let sql = "UPDATE attachments SET deleted_at_utc = 300 WHERE id = ?1";
        exec(&w, sql, vec![f]).await;
    }
    let mut old_rows = Vec::new();
    // Последняя запись - про обычный файл заявки, стёртый раньше: она видна всегда.
    for f in [f1, f2, 9_999] {
        let payload = format!("{{\"attachment_id\":{f},\"name\":\"фото.png\"}}");
        let who = Some(w.author.id);
        let action = "custom:attachment_deleted";
        old_rows.push(audit(&w.ctx, w.request, action, who, Some(&payload), 300).await);
    }
    migrate(&w).await;
    let before = events_and_unread(&w).await;
    assert!(before.0.contains(&old_rows[2]), "{before:?}");
    assert!(!before.0.contains(&old_rows[0]) && !before.0.contains(&old_rows[1]));

    ok(&w, "attachments_purge", &w.admin, json!({ "id": f2 })).await;
    assert_eq!(events_and_unread(&w).await, before, "стёрт файл");

    let mid = moved(&w, by_message)[0];
    // Менеджер прочитал сообщения: удаление одного из них счётчик не изменит.
    let r = ok(
        &w,
        "im_history",
        &w.manager,
        json!({ "conversationId": w.conv }),
    )
    .await;
    let up_to = r["messages"].as_array().unwrap().last().unwrap()["seq"].clone();
    let read = json!({ "conversationId": w.conv, "upToSeq": up_to });
    ok(&w, "im_mark_read", &w.manager, read).await;
    let before = events_and_unread(&w).await;
    delete_by_author(&w, mid).await;
    ok(&w, "chatmod_message_purge", &w.admin, at(&w, mid)).await;
    assert_eq!(events_and_unread(&w).await, before, "стёрто сообщение");

    // Кто, что и когда сделал, в записи осталось прежним.
    let sql = "SELECT action || '|' || user_id || '|' || created_at_utc || '|' || \
               json_extract(payload_json, '$.name') FROM audit_log WHERE id = ?1";
    let kept = format!("custom:attachment_deleted|{}|300|фото.png", w.author.id);
    for id in [old_rows[0], old_rows[1], old_rows[2]] {
        assert_eq!(get::<String>(&w, sql, id), kept);
    }
    w.ctx.shutdown.cancel();
}

// ---- Объединение до переноса ----

/// Заявка на ремонт в работе, как её заводит сервис.
async fn repair_in_work(w: &World, device_id: Option<i64>) -> i64 {
    let dto = RepairCreateDto {
        device_id,
        description: "Не включается".into(),
    };
    let r = w.ctx.repairs.create(dto, &manager(w.author.id)).await;
    let r = r.expect("создание").request;
    let stay = RepairMoveChoiceDto::Stay;
    let accepted = w.ctx.repairs.accept(r.id, r.version, stay, &admin()).await;
    accepted.expect("принятие");
    r.id
}

/// Объединяет заявку с той, что открыта на устройстве.
async fn merge_into(w: &World, request_id: i64, device_id: i64) {
    let dto = RepairMergeDto {
        request_id,
        version: get(w, "SELECT version FROM requests WHERE id = ?1", request_id),
        device_id,
    };
    let merged = w.ctx.repairs.merge_into_open(dto, &admin()).await;
    merged.expect("объединение");
}

/// Строки вложений с этим содержимым: (id, вид родителя, родитель).
fn rows_with(w: &World, hash: &str) -> Vec<(i64, String, i64)> {
    let conn = w.ctx.readers.acquire();
    let mut st = conn
        .prepare("SELECT id, parent_kind, parent_id FROM attachments WHERE content_hash = ?1 ORDER BY id")
        .unwrap();
    let rows = st
        .query_map([hash], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

/// BE-WR-01: заявку A до переноса объединили с B, а B - с C. Каждое объединение копировало файл
/// сообщения новой строкой, прежняя оставалась у поглощённой заявки.
struct MergedTwice {
    w: World,
    requests: [i64; 3],
    conv: i64,
    mid: i64,
    /// Исходный файл сообщения.
    file: i64,
    /// Тот же файл, приложенный к A отдельно.
    own: Option<i64>,
    hash: String,
}

async fn merged_twice(with_own: bool) -> MergedTwice {
    let w = world().await;
    unmigrate(&w.ctx).await;
    let room = seed_place(&w.ctx, "Кабинет 12").await;
    let d1 = seed_device(&w.ctx, 1, "ПК-1", "INV-1", Some(room), None).await;
    let d2 = seed_device(&w.ctx, 1, "ПК-2", "INV-2", Some(room), None).await;
    let a = repair_in_work(&w, None).await;
    let b = repair_in_work(&w, Some(d1)).await;
    let c = repair_in_work(&w, Some(d2)).await;
    let old = message(&w.ctx, a, Some(w.author.id), "снимок", 100, None).await;
    let file = legacy_file_of(&w, a, old, 1).await;
    let own = if with_own {
        Some(plain_file(&w, a, 1).await)
    } else {
        None
    };
    let hash = hash_of(&w, file);
    merge_into(&w, a, d1).await;
    // Объединить можно только заявку без устройства.
    let sql = "UPDATE requests SET printer_device_id = NULL WHERE id = ?1";
    exec(&w, sql, vec![b]).await;
    merge_into(&w, b, d2).await;
    migrate(&w).await;

    let mid = moved(&w, old)[0];
    let sql = "SELECT conversation_id FROM im_messages WHERE id = ?1";
    let conv: i64 = get(&w, sql, mid);
    let sql = "SELECT request_id FROM im_conversations WHERE id = ?1";
    assert_eq!(get::<i64>(&w, sql, conv), c, "сообщение у последней заявки");
    let copies = if with_own { 6 } else { 3 };
    assert_eq!(rows_with(&w, &hash).len(), copies, "по строке у A, B и C");
    MergedTwice {
        w,
        requests: [a, b, c],
        conv,
        mid,
        file,
        own,
        hash,
    }
}

async fn purge_as_author_and_admin(m: &MergedTwice) {
    let (st, r) = delete(&m.w.ctx, &m.w.author.ck, m.conv, m.mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let target = json!({ "conversationId": m.conv, "messageId": m.mid });
    ok(&m.w, "chatmod_message_purge", &m.w.admin, target).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn purge_takes_the_file_left_at_requests_merged_before_migration() {
    let m = merged_twice(false).await;
    assert_eq!(link(&m.w, m.file).await, StatusCode::OK, "файл открыт у A");
    let mut rx = m.w.ctx.ws_broadcast.subscribe();
    drain(&mut rx);

    purge_as_author_and_admin(&m).await;

    assert_eq!(rows_with(&m.w, &m.hash), vec![]);
    assert_eq!(link(&m.w, m.file).await, StatusCode::NOT_FOUND);
    assert!(!blob(&m.w, &m.hash), "файл остался на диске");
    // Открытые «Вложения» всех трёх заявок перечитают список.
    let mut told: Vec<i64> = collect_events(&mut rx)
        .into_iter()
        .filter_map(|e| match e {
            WsEvent::AttachmentsChanged { parent_id, .. } => Some(parent_id),
            _ => None,
        })
        .collect();
    told.sort_unstable();
    assert_eq!(told, m.requests);
    m.w.ctx.shutdown.cancel();
}

/// Тот же файл человек приложил к заявке A отдельно: совпадение содержимого - не связь.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn purge_keeps_the_same_file_attached_separately() {
    let m = merged_twice(true).await;
    let own = m.own.expect("отдельный файл");

    purge_as_author_and_admin(&m).await;

    let left = rows_with(&m.w, &m.hash);
    let parents: Vec<(&str, i64)> = left.iter().map(|r| (r.1.as_str(), r.2)).collect();
    assert_eq!(parents, m.requests.map(|id| ("request", id)));
    assert_eq!(
        left[0].0, own,
        "у A остался отдельный файл, а не файл сообщения"
    );
    assert_eq!(link(&m.w, m.file).await, StatusCode::NOT_FOUND);
    for (id, _, _) in &left {
        assert_eq!(link(&m.w, *id).await, StatusCode::OK);
    }
    assert!(blob(&m.w, &m.hash), "содержимое отдельного файла стёрто");
    m.w.ctx.shutdown.cancel();
}
