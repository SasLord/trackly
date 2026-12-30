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
    let mut unread = ok(w, "request_chat_unread", &w.manager, json!({})).await;
    // Граница всего журнала: само стирание пишет в него запись.
    unread.as_object_mut().expect("ответ").remove("maxAuditId");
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

    // Кто, что и когда сделал, в записи осталось прежним. Имя стёрто только у файла стёртого
    // сообщения.
    let sql = "SELECT action || '|' || user_id || '|' || created_at_utc || '|' || \
               COALESCE(json_extract(payload_json, '$.name'), '-') FROM audit_log WHERE id = ?1";
    let who = format!("custom:attachment_deleted|{}|300|", w.author.id);
    assert_eq!(get::<String>(&w, sql, old_rows[0]), format!("{who}-"));
    for id in [old_rows[1], old_rows[2]] {
        assert_eq!(get::<String>(&w, sql, id), format!("{who}фото.png"));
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

/// BE-WR-01: заявку A до переноса объединили с B, а B - с C. Каждое объединение копировало файлы
/// сообщения новой строкой, прежняя оставалась у поглощённой заявки. При `twice: false` второго
/// объединения нет, и сообщение у B.
struct Merged {
    w: World,
    requests: Vec<i64>,
    conv: i64,
    mid: i64,
    /// Исходный файл сообщения.
    file: i64,
    /// Содержимое второго файла того же сообщения.
    second: String,
    /// Тот же файл, приложенный к A отдельно.
    own: Option<i64>,
    hash: String,
}

async fn merged(twice: bool, with_own: bool) -> Merged {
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
    let second = legacy_file_of(&w, a, old, 2).await;
    let second = hash_of(&w, second);
    let own = if with_own {
        Some(plain_file(&w, a, 1).await)
    } else {
        None
    };
    let hash = hash_of(&w, file);
    merge_into(&w, a, d1).await;
    let mut requests = vec![a, b];
    if twice {
        // Объединить можно только заявку без устройства.
        let sql = "UPDATE requests SET printer_device_id = NULL WHERE id = ?1";
        exec(&w, sql, vec![b]).await;
        merge_into(&w, b, d2).await;
        requests.push(c);
    }
    migrate(&w).await;

    let mid = moved(&w, old)[0];
    let sql = "SELECT conversation_id FROM im_messages WHERE id = ?1";
    let conv: i64 = get(&w, sql, mid);
    let sql = "SELECT request_id FROM im_conversations WHERE id = ?1";
    let last = requests[requests.len() - 1];
    assert_eq!(
        get::<i64>(&w, sql, conv),
        last,
        "сообщение у последней заявки"
    );
    let copies = requests.len() * if with_own { 2 } else { 1 };
    assert_eq!(rows_with(&w, &hash).len(), copies, "по строке у заявки");
    assert_eq!(rows_with(&w, &second).len(), requests.len());
    Merged {
        w,
        requests,
        conv,
        mid,
        file,
        second,
        own,
        hash,
    }
}

/// Заявки, чьи «Вложения» и «История» просят перечитать.
fn told(rx: &mut tokio::sync::broadcast::Receiver<WsEvent>) -> Vec<i64> {
    let mut ids: Vec<i64> = collect_events(rx)
        .into_iter()
        .filter_map(|e| match e {
            WsEvent::AttachmentsChanged { parent_id, .. } => Some(parent_id),
            _ => None,
        })
        .collect();
    ids.sort_unstable();
    ids
}

async fn purge_as_author_and_admin(m: &Merged) {
    let (st, r) = delete(&m.w.ctx, &m.w.author.ck, m.conv, m.mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let target = json!({ "conversationId": m.conv, "messageId": m.mid });
    ok(&m.w, "chatmod_message_purge", &m.w.admin, target).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn purge_takes_the_file_left_at_requests_merged_before_migration() {
    let m = merged(true, false).await;
    assert_eq!(link(&m.w, m.file).await, StatusCode::OK, "файл открыт у A");
    let mut rx = m.w.ctx.ws_broadcast.subscribe();
    drain(&mut rx);

    purge_as_author_and_admin(&m).await;

    assert_eq!(rows_with(&m.w, &m.hash), vec![]);
    assert_eq!(rows_with(&m.w, &m.second), vec![]);
    assert_eq!(link(&m.w, m.file).await, StatusCode::NOT_FOUND);
    assert!(!blob(&m.w, &m.hash), "файл остался на диске");
    // Открытые «Вложения» всех трёх заявок перечитают список.
    assert_eq!(told(&mut rx), m.requests);
    m.w.ctx.shutdown.cancel();
}

/// Тот же файл человек приложил к заявке A отдельно: совпадение содержимого - не связь.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn purge_keeps_the_same_file_attached_separately() {
    let m = merged(true, true).await;
    let own = m.own.expect("отдельный файл");

    purge_as_author_and_admin(&m).await;

    let left = rows_with(&m.w, &m.hash);
    let parents: Vec<(&str, i64)> = left.iter().map(|r| (r.1.as_str(), r.2)).collect();
    assert_eq!(
        parents,
        m.requests
            .iter()
            .map(|id| ("request", *id))
            .collect::<Vec<_>>()
    );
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

// ---- Имя файла в «Истории» (quick 261230-r56) ----

/// Записи «Истории» заявки о файлах: (действие, имя, кто, когда).
async fn history(w: &World, request: i64) -> Vec<(String, String, Value, i64)> {
    let body = json!({ "parentKind": "request", "parentId": request });
    let r = ok(w, "attachments_history", &w.admin, body).await;
    let rows = r.as_array().unwrap_or_else(|| panic!("{r}"));
    let text = |v: &Value| v.as_str().unwrap_or_else(|| panic!("{r}")).to_string();
    rows.iter()
        .map(|e| {
            let at = e["createdAtUtc"].as_i64().unwrap();
            (
                text(&e["action"]),
                text(&e["name"]),
                e["userName"].clone(),
                at,
            )
        })
        .collect()
}

/// То же без имён: кто, что и когда сделал.
fn nameless(rows: &[(String, String, Value, i64)]) -> Vec<(String, Value, i64)> {
    let row = |r: &(String, String, Value, i64)| (r.0.clone(), r.2.clone(), r.3);
    rows.iter().map(row).collect()
}

/// Имя файла в служебной записи о стирании: в «Истории» её нет, но имя уходит и из неё.
fn purge_record_name(w: &World, id: i64) -> String {
    let sql = "SELECT COALESCE(json_extract(payload_json, '$.name'), '') FROM audit_log \
               WHERE action = 'custom:attachment_purged' \
                 AND json_extract(payload_json, '$.attachment_id') = ?1";
    get(w, sql, id)
}

async fn rename(w: &World, id: i64, name: &'static str) {
    let run = w.ctx.writer.execute(move |conn| {
        let sql = "UPDATE attachments SET original_name = ?2 WHERE id = ?1";
        conn.execute(sql, params![id, name]).map_err(map_rusqlite)?;
        let sql = "UPDATE audit_log SET payload_json = json_set(payload_json, '$.name', ?2) \
                   WHERE json_extract(payload_json, '$.attachment_id') = ?1";
        conn.execute(sql, params![id, name]).map_err(map_rusqlite)
    });
    run.await.expect("имя");
}

/// «Удалить навсегда» стирает имя файла из всех записей о нём: приложен, удалён, восстановлен, и у
/// файла, которого во «Вложениях» уже нет. Имена остальных файлов целы, хотя содержимое то же.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn purge_erases_the_file_name_from_the_history() {
    let w = world().await;
    // Номера старых и новых сообщений пересекаются, и записи старого чата хранят старый номер.
    let foreign = message(&w.ctx, 9_999, None, "чужая строка", 90, None).await;
    let old = legacy(&w, "первое", 100).await;
    let near = legacy(&w, "второе", 200).await;
    let file = legacy_file(&w, old, 1).await;
    let gone = legacy_file(&w, old, 2).await;
    let twin = legacy_file(&w, near, 1).await;
    rename(&w, file, "секрет-а.png").await;
    rename(&w, gone, "секрет-б.png").await;
    rename(&w, twin, "сосед.png").await;
    let who = Some(w.author.id);
    let added = "custom:attachment_added";
    // Файл этого сообщения стёрли из «Вложений» до обновления: связь только через номер сообщения.
    let mine = json!({ "attachment_id": 7_001, "name": "секрет-в.png", "message_id": old });
    audit(&w.ctx, w.request, added, who, Some(&mine.to_string()), 100).await;
    let deleted = json!({ "attachment_id": 7_001, "name": "секрет-в.png" });
    let action = "custom:attachment_deleted";
    audit(
        &w.ctx,
        w.request,
        action,
        who,
        Some(&deleted.to_string()),
        110,
    )
    .await;
    // Такая же запись о файле чужого старого сообщения с номером, равным номеру нового.
    let other = json!({ "attachment_id": 7_002, "name": "чужой.png", "message_id": foreign });
    audit(&w.ctx, w.request, added, who, Some(&other.to_string()), 90).await;
    migrate(&w).await;
    let mid = moved(&w, old)[0];
    assert_eq!(mid, foreign, "номера обязаны пересекаться");

    ok(&w, "attachments_delete", &w.admin, json!({ "id": file })).await;
    ok(&w, "attachments_restore", &w.admin, json!({ "id": file })).await;
    ok(&w, "attachments_delete", &w.admin, json!({ "id": gone })).await;
    ok(&w, "attachments_purge", &w.admin, json!({ "id": gone })).await;
    let before = history(&w, w.request).await;
    let secret = |rows: &[(String, String, Value, i64)]| {
        rows.iter().filter(|r| r.1.starts_with("секрет")).count()
    };
    assert_eq!(secret(&before), 7, "{before:?}");
    assert_eq!(purge_record_name(&w, gone), "секрет-б.png");
    delete_by_author(&w, mid).await;
    let still = history(&w, w.request).await;
    assert_eq!(secret(&still), 7, "обычное «Удалить» имён не трогает");

    ok(&w, "chatmod_message_purge", &w.admin, at(&w, mid)).await;

    assert_eq!(places(&w, "секрет-"), Vec::<String>::new());
    let after = history(&w, w.request).await;
    assert_eq!(nameless(&after), nameless(&before), "строки «Истории»");
    assert_eq!(purge_record_name(&w, gone), "");
    let left: Vec<&str> = after
        .iter()
        .map(|r| r.1.as_str())
        .filter(|n| !n.is_empty())
        .collect();
    assert_eq!(left, ["чужой.png", "сосед.png"]);
    w.ctx.shutdown.cancel();
}

/// Объединённые до переноса заявки: имя уходит из «Истории» каждой, но не у такого же файла,
/// приложенного отдельно.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn purge_erases_the_name_at_every_merged_request() {
    let m = merged(true, true).await;
    let own = m.own.expect("отдельный файл");
    let copies: Vec<i64> = rows_with(&m.w, &m.hash).iter().map(|r| r.0).collect();
    for id in copies {
        rename(&m.w, id, "секрет-а.png").await;
    }
    rename(&m.w, own, "отдельный.png").await;
    let mut before = Vec::new();
    for r in &m.requests {
        before.push(nameless(&history(&m.w, *r).await));
    }

    purge_as_author_and_admin(&m).await;

    let mut names = Vec::new();
    for (r, was) in m.requests.iter().zip(&before) {
        let rows = history(&m.w, *r).await;
        assert_eq!(&nameless(&rows), was, "заявка {r}");
        names.push(rows.into_iter().map(|r| r.1).collect::<Vec<_>>());
    }
    // Два файла сообщения без имён; отдельный файл и его копии имя сохранили.
    let kept = |v: &[String]| {
        v.iter()
            .filter(|n| !n.is_empty())
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(kept(&names[0]), ["отдельный.png"]);
    assert_eq!(kept(&names[1]), ["секрет-а.png"]);
    assert_eq!(kept(&names[2]), ["секрет-а.png"]);
    assert!(names.iter().all(|v| v.len() == 3), "{names:?}");
    m.w.ctx.shutdown.cancel();
}

/// Объединение после переноса пишет в целевую заявку запись с `merged_from_request_id`: имя уходит
/// и из неё, и из записи присоединённой.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn purge_erases_the_name_after_a_merge_in_the_new_model() {
    let w = world().await;
    unmigrate(&w.ctx).await;
    let room = seed_place(&w.ctx, "Кабинет 12").await;
    let dev = seed_device(&w.ctx, 1, "ПК-1", "INV-1", Some(room), None).await;
    let a = repair_in_work(&w, None).await;
    let b = repair_in_work(&w, Some(dev)).await;
    let old = message(&w.ctx, a, Some(w.author.id), "снимок", 100, None).await;
    let file = legacy_file_of(&w, a, old, 1).await;
    rename(&w, file, "секрет-а.png").await;
    migrate(&w).await;
    merge_into(&w, a, dev).await;
    for r in [a, b] {
        assert!(history(&w, r).await.iter().any(|e| e.1 == "секрет-а.png"));
    }
    let mid = moved(&w, old)[0];
    let conv: i64 = get(
        &w,
        "SELECT conversation_id FROM im_messages WHERE id = ?1",
        mid,
    );
    let (st, r) = delete(&w.ctx, &w.author.ck, conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let mut rx = w.ctx.ws_broadcast.subscribe();
    drain(&mut rx);
    let target = json!({ "conversationId": conv, "messageId": mid });
    ok(&w, "chatmod_message_purge", &w.admin, target).await;

    assert_eq!(places(&w, "секрет-"), Vec::<String>::new());
    for r in [a, b] {
        assert!(history(&w, r).await.iter().any(|e| e.1.is_empty()), "{r}");
    }
    // «Историю» с именем могли держать открытой у обеих заявок.
    assert_eq!(told(&mut rx), [a, b]);
    w.ctx.shutdown.cancel();
}

/// Старое сообщение разделилось на два: стирание одной части не трогает имена файлов другой, даже
/// если такой файл уже стёрт из «Вложений», а старая запись помнит только номер целого сообщения.
/// Живой файл другой части тоже сохраняет имя.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn purge_of_one_part_keeps_the_names_of_the_other() {
    let w = world().await;
    let old = legacy(&w, "много файлов", 100).await;
    let mut files = Vec::new();
    for n in 1..=12 {
        files.push(legacy_file(&w, old, n).await);
    }
    for (id, name) in [
        (files[0], "первая.png"),
        (files[10], "живая.png"),
        (files[11], "вторая.png"),
    ] {
        rename(&w, id, name).await;
        let row = json!({ "attachment_id": id, "name": name, "message_id": old }).to_string();
        let who = Some(w.author.id);
        audit(
            &w.ctx,
            w.request,
            "custom:attachment_added",
            who,
            Some(&row),
            100,
        )
        .await;
    }
    migrate(&w).await;
    let parts = moved(&w, old);
    assert_eq!(parts.len(), 2);
    let parent = "SELECT parent_id FROM attachments WHERE id = ?1";
    for id in &files[10..] {
        assert_eq!(get::<i64>(&w, parent, *id), parts[1]);
    }
    ok(
        &w,
        "attachments_delete",
        &w.admin,
        json!({ "id": files[11] }),
    )
    .await;
    ok(
        &w,
        "attachments_purge",
        &w.admin,
        json!({ "id": files[11] }),
    )
    .await;

    let named = |rows: Vec<(String, String, Value, i64)>, name: &str| {
        rows.iter().filter(|r| r.1 == name).count()
    };
    let live = named(history(&w, w.request).await, "живая.png");
    assert!(live > 0, "запись о живом файле есть");

    delete_by_author(&w, parts[0]).await;
    ok(&w, "chatmod_message_purge", &w.admin, at(&w, parts[0])).await;

    assert_eq!(places(&w, "первая.png"), Vec::<String>::new());
    assert_eq!(named(history(&w, w.request).await, "живая.png"), live);
    assert_eq!(
        named(history(&w, w.request).await, "вторая.png"),
        3,
        "две «приложен», удалён"
    );
    assert_eq!(purge_record_name(&w, files[11]), "вторая.png");
    w.ctx.shutdown.cancel();
}

// ---- Файл, убранный правкой (quick 261230-r56) ----

/// Файлы сообщения по порядку приложения.
fn files_of(m: &Merged) -> Vec<i64> {
    let conn = m.w.ctx.readers.acquire();
    let mut st = conn
        .prepare("SELECT id FROM attachments WHERE parent_kind = 'im_message' AND parent_id = ?1 ORDER BY id")
        .unwrap();
    let rows = st.query_map([m.mid], |r| r.get(0)).unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

/// Автор сохраняет правку: в сообщении остаются только `files`.
async fn edit_to(m: &Merged, text: &str, files: &[i64]) {
    let mut content =
        vec![json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] })];
    for id in files {
        content.push(json!({ "type": "image", "attrs": { "attachmentId": id } }));
    }
    let doc = json!({ "v": 1, "doc": { "type": "doc", "content": content } });
    let body = json!({ "conversationId": m.conv, "messageId": m.mid, "doc": doc.to_string() });
    ok(&m.w, "im_edit", &m.w.author, body).await;
}

/// Заявки, у которых строка с этим содержимым жива или, наоборот, помечена удалённой.
fn requests_with(m: &Merged, hash: &str, deleted: bool) -> Vec<i64> {
    let mark = "SELECT deleted_at_utc IS NOT NULL FROM attachments WHERE id = ?1";
    let rows = rows_with(&m.w, hash).into_iter();
    rows.filter(|r| r.1 == "request" && get::<bool>(&m.w, mark, r.0) == deleted)
        .map(|r| r.2)
        .collect()
}

/// Заявки, у которых файл с этим содержимым есть во «Вложениях».
fn holders(m: &Merged, hash: &str) -> Vec<i64> {
    requests_with(m, hash, false)
}

/// `(id, removedByEdit)` в «Удалённых» заявки у Администратора.
async fn deleted_at(w: &World, request: i64) -> Vec<(i64, bool)> {
    let body = json!({ "parentKind": "request", "parentId": request });
    let r = ok(w, "attachments_list", &w.admin, body).await;
    let rows = r["deleted"].as_array().unwrap_or_else(|| panic!("{r}"));
    rows.iter()
        .map(|a| {
            let by_edit = a["removedByEdit"].as_bool();
            (
                a["id"].as_i64().unwrap(),
                by_edit.unwrap_or_else(|| panic!("{r}")),
            )
        })
        .collect()
}

/// Лента событий заявки и счётчик Менеджера.
async fn feed_of(w: &World, request: i64) -> (Value, Value) {
    let events = json!({ "requestId": request });
    let events = ok(w, "request_chat_events", &w.manager, events).await;
    let mut unread = ok(w, "request_chat_unread", &w.manager, json!({})).await;
    // Граница всего журнала: само стирание пишет в него запись.
    unread.as_object_mut().expect("ответ").remove("maxAuditId");
    // Строка «Приложен файл» остаётся, но файла по ней уже не открыть: `available` меняется.
    let rows = events["events"].as_array().unwrap().iter();
    let rows = rows.map(|e| json!([e["auditId"], e["action"]])).collect();
    (rows, unread)
}

/// Кто удалил файл `name` по «Истории» заявки.
async fn removals(w: &World, request: i64, name: &str) -> Vec<Value> {
    let rows = history(w, request).await.into_iter();
    rows.filter(|e| e.0 == "deleted" && e.1 == name)
        .map(|e| e.2)
        .collect()
}

/// Автор убрал из сообщения первый файл из двух: он ушёл и у присоединённых заявок, второй остался.
async fn edit_takes_the_removed_file_everywhere(twice: bool) {
    let m = merged(twice, false).await;
    let absorbed = m.requests[..m.requests.len() - 1].to_vec();
    assert_eq!(holders(&m, &m.hash), absorbed);
    let files = files_of(&m);
    let mut rx = m.w.ctx.ws_broadcast.subscribe();

    // Правка одного текста файлов не касается.
    drain(&mut rx);
    edit_to(&m, "снимок, уточнено", &files).await;
    assert_eq!(holders(&m, &m.hash), absorbed);
    assert_eq!(told(&mut rx), Vec::<i64>::new());

    let before = feed_of(&m.w, m.requests[0]).await;
    edit_to(&m, "снимок", &files[1..]).await;
    assert_eq!(holders(&m, &m.hash), Vec::<i64>::new());
    assert_eq!(requests_with(&m, &m.hash, true), absorbed);
    assert_eq!(holders(&m, &m.second), absorbed, "оставшийся файл");
    assert_eq!(link(&m.w, m.file).await, StatusCode::OK, "Администратор");
    // Открытые «Вложения» каждой заявки перечитают список.
    assert_eq!(told(&mut rx), m.requests);
    assert!(blob(&m.w, &m.hash));
    // «История» каждой заявки говорит, кто удалил файл; второй файл никто не удалял.
    let author = json!(m.w.author.name);
    for r in &m.requests {
        let by = removals(&m.w, *r, "фото1.png").await;
        assert_eq!(by, std::slice::from_ref(&author), "заявка {r}");
        assert_eq!(removals(&m.w, *r, "фото2.png").await, Vec::<Value>::new());
    }
    assert_eq!(feed_of(&m.w, m.requests[0]).await, before, "лента A");
    // Менеджер файла у присоединённой не видит, Администратор видит, но вернуть не может.
    let a = m.requests[0];
    assert_eq!(deleted_at(&m.w, a).await, [(m.file, true)]);
    let id = json!({ "id": m.file });
    let (st, r) = post(&m.w.ctx, "attachments_restore", &m.w.admin.ck, id.clone()).await;
    assert!(st.is_client_error(), "{st} {r}");
    let body = json!({ "parentKind": "request", "parentId": a });
    let seen = ok(&m.w, "attachments_list", &m.w.manager, body).await;
    let own: Vec<&Value> = seen["items"].as_array().unwrap().iter().collect();
    assert!(own.len() == 1 && own[0]["originalName"] == "фото2.png");
    assert_eq!(seen["deleted"], json!([]));

    // Стереть его у присоединённой заявки можно отдельно; лента и счётчик молчат.
    ok(&m.w, "attachments_purge", &m.w.admin, id).await;
    assert!(deleted_at(&m.w, a).await.is_empty());
    assert_eq!(feed_of(&m.w, a).await, before, "лента после стирания");
    // Потом стёрли сообщение: ссылок не осталось, файл ушёл с диска, имя - из всех записей.
    purge_as_author_and_admin(&m).await;
    assert_eq!(rows_with(&m.w, &m.hash), vec![]);
    assert!(!blob(&m.w, &m.hash) && !blob(&m.w, &m.second));
    for name in ["фото1.png", "фото2.png"] {
        assert_eq!(places(&m.w, name), Vec::<String>::new());
    }
    m.w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn edit_takes_the_removed_file_from_the_absorbed_request() {
    edit_takes_the_removed_file_everywhere(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn edit_takes_the_removed_file_along_the_chain_of_merges() {
    edit_takes_the_removed_file_everywhere(true).await;
}

/// Такой же файл, приложенный к заявке отдельно, - не файл сообщения.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn edit_keeps_the_same_file_attached_separately() {
    let m = merged(true, true).await;
    let own = m.own.expect("отдельный файл");
    let files = files_of(&m);
    edit_to(&m, "снимок", &files[1..]).await;
    assert_eq!(holders(&m, &m.hash), m.requests, "по отдельному файлу");
    assert_eq!(link(&m.w, own).await, StatusCode::OK);
    assert_eq!(deleted_at(&m.w, m.requests[0]).await, [(m.file, true)]);
    // Отдельный файл, удалённый как обычно, восстанавливается.
    let id = json!({ "id": own });
    ok(&m.w, "attachments_delete", &m.w.admin, id.clone()).await;
    let listed = deleted_at(&m.w, m.requests[0]).await;
    assert!(listed.contains(&(own, false)), "{listed:?}");
    ok(&m.w, "attachments_restore", &m.w.admin, id).await;
    m.w.ctx.shutdown.cancel();
}

/// Убранный правкой файл Администратор уже стёр у основной заявки. «Удалить навсегда» сообщения
/// всё равно забирает строки присоединённых, содержимое и имена.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn purge_takes_the_sources_of_a_file_purged_after_the_edit() {
    let m = merged(true, false).await;
    let files = files_of(&m);
    edit_to(&m, "снимок", &files[1..]).await;
    let id = json!({ "id": files[0] });
    ok(&m.w, "attachments_purge", &m.w.admin, id).await;
    assert_eq!(requests_with(&m, &m.hash, true), m.requests[..2]);
    // Восстановить у присоединённой нельзя и теперь.
    assert_eq!(deleted_at(&m.w, m.requests[0]).await, [(m.file, true)]);
    assert!(blob(&m.w, &m.hash));

    purge_as_author_and_admin(&m).await;
    assert_eq!(rows_with(&m.w, &m.hash), vec![]);
    assert!(!blob(&m.w, &m.hash), "файл остался на диске");
    assert_eq!(places(&m.w, "фото1.png"), Vec::<String>::new());
    m.w.ctx.shutdown.cancel();
}

/// Файл сначала удалили из «Вложений» основной заявки, потом автор убрал его плитку правкой.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn edit_takes_the_file_deleted_from_the_list_before() {
    let m = merged(false, false).await;
    let files = files_of(&m);
    let body = json!({ "id": files[0] });
    ok(&m.w, "attachments_delete", &m.w.admin, body).await;
    assert_eq!(holders(&m, &m.hash), m.requests[..1], "отдельное удаление");
    edit_to(&m, "снимок", &files[1..]).await;
    assert_eq!(holders(&m, &m.hash), Vec::<i64>::new());
    // У основной удаление уже записано, у присоединённой его ещё не было.
    let by = removals(&m.w, m.requests[1], "фото1.png").await;
    assert_eq!(by, [json!(m.w.admin.name)]);
    let by = removals(&m.w, m.requests[0], "фото1.png").await;
    assert_eq!(by, [json!(m.w.author.name)]);
    m.w.ctx.shutdown.cancel();
}

/// D-18: обычное «Удалить» оставляет файлы во «Вложениях» всех заявок.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn plain_delete_keeps_the_files_at_every_merged_request() {
    let m = merged(true, false).await;
    let before = (rows_with(&m.w, &m.hash), rows_with(&m.w, &m.second));
    let mut logs = Vec::new();
    for r in &m.requests {
        logs.push(history(&m.w, *r).await);
    }
    let (st, r) = delete(&m.w.ctx, &m.w.author.ck, m.conv, m.mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let after = (rows_with(&m.w, &m.hash), rows_with(&m.w, &m.second));
    assert_eq!(after, before);
    for (r, log) in m.requests.iter().zip(&logs) {
        assert_eq!(&history(&m.w, *r).await, log, "«История» заявки {r}");
    }
    assert_eq!(link(&m.w, m.file).await, StatusCode::OK);
    m.w.ctx.shutdown.cancel();
}
