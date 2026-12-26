//! Корпус golden-фикстуры через маршрут `im_send` (Phase 47-08, RTE-09, D-17, D-21, T-47-35/39).
//! `reject` -> 400 JSON и ни одной новой строки / seq; `ok` -> 200, канонический
//! JSON и серверная проекция. Имена вымышленные.

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

use trackly_app::context::AppCtx;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_core::auth::Role;
use trackly_core::domain::im_doc::validate_doc;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::{build_ctx, cookie, count_messages, last_seq, seed_user};

const RAW: &str = include_str!("../../../scripts/fixtures/chat-doc/cases.json");

fn app(ctx: &AppCtx) -> axum::Router {
    build_router(
        ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    )
}

async fn post(ctx: &AppCtx, cookie: &str, body: Value) -> (StatusCode, Value) {
    let res = app(ctx)
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/im_send")
                .header("content-type", "application/json")
                .header("cookie", cookie)
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let ct = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    assert!(
        ct.contains("application/json"),
        "ожидался JSON, получен {ct:?} (spa_fallback?)"
    );
    let bytes = axum::body::to_bytes(res.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// Таблица `rows` x `cols` из ячеек с пустым абзацем.
fn grid(rows: usize, cols: usize) -> Value {
    let cell = json!({"type": "tableCell", "content": [{"type": "paragraph"}]});
    let row = json!({"type": "tableRow", "content": vec![cell; cols]});
    json!({"type": "table", "content": vec![row; rows]})
}

/// Развернуть `gen` фикстуры (формат описан в `_about`).
fn expand(g: &Value) -> String {
    if let Some(tables) = g.get("tables").and_then(Value::as_array) {
        let nodes: Vec<Value> = tables
            .iter()
            .map(|t| {
                let dim = |i: usize| usize::try_from(t[i].as_u64().unwrap()).unwrap();
                grid(dim(0), dim(1))
            })
            .collect();
        return json!({"v": 1, "doc": {"type": "doc", "content": nodes}}).to_string();
    }
    if let Some(d) = g.get("nestBlockquote").and_then(Value::as_u64) {
        let mut node = json!({"type": "paragraph", "content": [{"type": "text", "text": "x"}]});
        for _ in 0..d {
            node = json!({"type": "blockquote", "content": [node]});
        }
        return json!({"v": 1, "doc": {"type": "doc", "content": [node]}}).to_string();
    }
    let n = usize::try_from(g["times"].as_u64().unwrap_or(0)).unwrap_or(0);
    let para = if let Some(ch) = g.get("repeatChar").and_then(Value::as_str) {
        json!({"type": "paragraph", "content": [{"type": "text", "text": ch.repeat(n)}]})
    } else if let Some(node) = g.get("repeatNode") {
        json!({"type": "paragraph", "content": vec![node.clone(); n]})
    } else {
        panic!("неизвестный gen: {g}");
    };
    json!({"v": 1, "doc": {"type": "doc", "content": [para]}}).to_string()
}

struct Env {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    conv: i64,
    creator: i64,
    author: String,
}

/// Комната, где Автор — администратор, а пользователи с id 1 и 7 (их упоминает
/// фикстура) — активные участники.
async fn env() -> Env {
    let (ctx, dir) = build_ctx().await;
    let mut ids = Vec::new();
    for i in 0..8 {
        ids.push(
            seed_user(
                &ctx,
                &format!("xss_{i}"),
                &format!("Участник {i}"),
                if i == 0 { "admin" } else { "employee" },
            )
            .await,
        );
    }
    let all: Vec<i64> = ctx
        .writer
        .execute(|conn| {
            let mut st = conn
                .prepare("SELECT id FROM users ORDER BY id")
                .map_err(map_rusqlite)?;
            let rows = st.query_map([], |r| r.get(0)).map_err(map_rusqlite)?;
            rows.collect::<Result<Vec<i64>, _>>().map_err(map_rusqlite)
        })
        .await
        .unwrap();
    assert!(
        all.contains(&1) && all.contains(&7),
        "нужны id 1 и 7: {all:?}"
    );
    let creator = ids[0];
    let members: Vec<i64> = all.iter().copied().filter(|u| *u != creator).collect();
    let conv = im_support::create_conversation(&ctx, creator, "room", Some("Корпус"), &members)
        .await
        .unwrap();
    let author = cookie(&ctx, creator, Role::Admin).await;
    Env {
        ctx,
        _dir: dir,
        conv,
        creator,
        author,
    }
}

async fn seed_draft_files(e: &Env, ids: &[i64]) {
    let (conv, creator, ids) = (e.conv, e.creator, ids.to_vec());
    e.ctx
        .writer
        .execute(move |conn| {
            for id in ids {
                conn.execute(
                    "INSERT OR REPLACE INTO attachments (id, parent_kind, parent_id, \
                     original_name, mime, size_bytes, content_hash, uploaded_by_user_id, \
                     created_at_utc) VALUES (?1, 'im_draft', ?2, 'файл.png', 'image/png', 10, \
                     ?3, ?4, 1700000000)",
                    rusqlite::params![id, conv, "a1".repeat(32), creator],
                )
                .map_err(map_rusqlite)?;
            }
            Ok(())
        })
        .await
        .expect("seed draft files");
}

fn doc_body(conv: i64, id: &str, doc: &str) -> Value {
    json!({ "conversationId": conv, "clientMsgId": id, "doc": doc })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn fixture_corpus_through_im_send() {
    tokio::time::timeout(std::time::Duration::from_secs(300), async {
        let e = env().await;
        let v: Value = serde_json::from_str(RAW).expect("фикстура — JSON");
        let mut processed = 0usize;
        let (mut oks, mut rejects) = (0usize, 0usize);
        for c in v["cases"].as_array().expect("cases") {
            let id = c["id"].as_str().unwrap();
            let raw = match (c.get("doc").and_then(Value::as_str), c.get("gen")) {
                (Some(d), None) => d.to_string(),
                (None, Some(g)) => expand(g),
                _ => panic!("кейс {id}: нужен ровно один из doc/gen"),
            };
            // WR-03: медиа из фикстуры должны быть живыми файлами черновика автора.
            if c["expect"].as_str() != Some("reject") {
                if let Ok(v) = validate_doc(&raw) {
                    seed_draft_files(&e, &v.attachment_ids).await;
                }
            }
            let before_n = count_messages(&e.ctx, e.conv).await;
            let before_seq = last_seq(&e.ctx, e.conv).await;
            let (st, body) = post(
                &e.ctx,
                &e.author,
                doc_body(e.conv, &format!("xss-{processed}"), &raw),
            )
            .await;
            match c["expect"].as_str().unwrap() {
                "reject" => {
                    rejects += 1;
                    assert_eq!(st, StatusCode::BAD_REQUEST, "кейс {id}: {body}");
                    assert!(body["code"].is_string(), "кейс {id}: {body}");
                    assert_eq!(
                        count_messages(&e.ctx, e.conv).await,
                        before_n,
                        "кейс {id}: строка попала в хранилище"
                    );
                    assert_eq!(
                        last_seq(&e.ctx, e.conv).await,
                        before_seq,
                        "кейс {id}: last_seq сдвинулся"
                    );
                }
                _ => {
                    oks += 1;
                    assert_eq!(st, StatusCode::OK, "кейс {id}: {body}");
                    let stored = body["message"]["bodyJson"].as_str().unwrap();
                    // Каноническая форма: повторная проверка даёт ту же строку.
                    let again = validate_doc(stored)
                        .unwrap_or_else(|er| panic!("кейс {id}: сохранённое невалидно: {er}"));
                    assert_eq!(again.canonical_json, stored, "кейс {id}: не канонично");
                    // WR-04: подпись упоминания подставляет сервер (users.full_name / «все»),
                    // поэтому у документов с упоминаниями проекция расходится с фикстурой
                    // (она описывает чистую валидацию). Фикстура не меняется.
                    let has_mentions = validate_doc(&raw).is_ok_and(|v| !v.mentions.is_empty());
                    if let Some(p) = c
                        .get("plainText")
                        .and_then(Value::as_str)
                        .filter(|_| !has_mentions)
                    {
                        assert_eq!(body["message"]["bodyText"], json!(p), "кейс {id}");
                    }
                    if let Some(n) = c
                        .get("plainLength")
                        .and_then(Value::as_u64)
                        .filter(|_| !has_mentions)
                    {
                        let got = body["message"]["bodyText"]
                            .as_str()
                            .unwrap()
                            .chars()
                            .count();
                        assert_eq!(got as u64, n, "кейс {id}: plainLength");
                    }
                    assert_eq!(count_messages(&e.ctx, e.conv).await, before_n + 1, "{id}");
                }
            }
            processed += 1;
        }
        assert!(
            processed >= 260,
            "обработано {processed} кейсов — фикстуру урезали"
        );
        assert!(oks >= 60 && rejects >= 200, "ok={oks} reject={rejects}");
    })
    .await
    .expect("таймаут корпуса");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn client_body_text_is_ignored_and_projection_is_server_side() {
    let e = env().await;
    let raw = json!({"v":1,"doc":{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"настоящий"}]}]}}).to_string();
    let (st, body) = post(
        &e.ctx,
        &e.author,
        json!({"conversationId": e.conv, "clientMsgId": "bt1", "doc": raw,
               "bodyText": "<script>alert(1)</script>", "bodyJson": "{}"}),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["message"]["bodyText"], json!("настоящий"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn text_xor_doc_is_required() {
    let e = env().await;
    let raw = json!({"v":1,"doc":{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"а"}]}]}}).to_string();
    let n = count_messages(&e.ctx, e.conv).await;
    for (id, body) in [
        (
            "both",
            json!({"conversationId": e.conv, "clientMsgId": "both", "text": "а", "doc": raw}),
        ),
        (
            "none",
            json!({"conversationId": e.conv, "clientMsgId": "none"}),
        ),
    ] {
        let (st, b) = post(&e.ctx, &e.author, body).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{id}: {b}");
        assert!(b["code"].is_string(), "{id}: {b}");
    }
    assert_eq!(count_messages(&e.ctx, e.conv).await, n);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn duplicate_keys_rejected() {
    let e = env().await;
    let raw = r#"{"v":1,"doc":{"type":"doc","content":[{"type":"paragraph","type":"script"}]}}"#;
    let (st, b) = post(&e.ctx, &e.author, doc_body(e.conv, "dup", raw)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{b}");
}

fn link_doc(href: &str) -> String {
    json!({"v":1,"doc":{"type":"doc","content":[{"type":"paragraph","content":[
        {"type":"text","text":"ссылка","marks":[{"type":"link","attrs":{"href":href}}]}]}]}})
    .to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dangerous_hrefs_rejected_by_name() {
    let e = env().await;
    let n = count_messages(&e.ctx, e.conv).await;
    for (i, href) in [
        "javascript:alert(1)",
        "JaVaScRiPt:alert(1)",
        "data:text/html;base64,PHNjcmlwdD4=",
        "file:///C:/Windows/win.ini",
        "vbscript:msgbox(1)",
    ]
    .iter()
    .enumerate()
    {
        let (st, b) = post(
            &e.ctx,
            &e.author,
            doc_body(e.conv, &format!("href{i}"), &link_doc(href)),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{href}: {b}");
        assert!(b["code"].is_string(), "{href}: {b}");
    }
    assert_eq!(count_messages(&e.ctx, e.conv).await, n);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn external_image_and_event_handlers_rejected_by_name() {
    let e = env().await;
    let n = count_messages(&e.ctx, e.conv).await;
    let ext_img = json!({"v":1,"doc":{"type":"doc","content":[
        {"type":"image","attrs":{"src":"http://evil.example/x.png"}}]}})
    .to_string();
    let onerror = json!({"v":1,"doc":{"type":"doc","content":[{"type":"paragraph","attrs":{"onerror":"alert(1)"},
        "content":[{"type":"text","text":"x"}]}]}})
    .to_string();
    for (id, raw) in [("img", ext_img), ("onerror", onerror)] {
        let (st, b) = post(&e.ctx, &e.author, doc_body(e.conv, id, &raw)).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{id}: {b}");
        assert!(b["code"].is_string(), "{id}: {b}");
    }
    assert_eq!(count_messages(&e.ctx, e.conv).await, n);
}

fn cell(text: &str, attrs: Value) -> Value {
    json!({"type": "tableCell", "attrs": attrs, "content": [
        {"type": "paragraph", "content": [{"type": "text", "text": text}]}]})
}

fn table_row(cells: Vec<Value>) -> Value {
    json!({"type": "tableRow", "content": cells})
}

fn wrap(nodes: Vec<Value>) -> String {
    json!({"v": 1, "doc": {"type": "doc", "content": nodes}}).to_string()
}

fn one_table(rows: Vec<Value>) -> String {
    wrap(vec![json!({"type": "table", "content": rows})])
}

/// Сетки, которые редактор не выдаёт: их может прислать только клиент мимо редактора.
fn hostile_grids() -> Vec<(&'static str, String)> {
    let span = |attrs: Value| one_table(vec![table_row(vec![cell("а", attrs)])]);
    let plain = || cell("а", json!({}));
    vec![
        ("colspan-1e9", span(json!({"colspan": 1_000_000_000}))),
        ("rowspan-1e9", span(json!({"rowspan": 1_000_000_000}))),
        ("cells-501", wrap(vec![grid(25, 20), grid(1, 1)])),
        (
            "overlap",
            one_table(vec![
                table_row(vec![plain(), cell("б", json!({"rowspan": 2}))]),
                table_row(vec![cell("в", json!({"colspan": 2}))]),
            ]),
        ),
        (
            "ragged",
            one_table(vec![
                table_row(vec![plain(), plain()]),
                table_row(vec![plain()]),
            ]),
        ),
        (
            "table-in-list",
            wrap(vec![
                json!({"type": "bulletList", "content": [{"type": "listItem",
                "content": [{"type": "paragraph"}, grid(1, 1)]}]}),
            ]),
        ),
        ("cell-style", span(json!({"style": "color:red"}))),
        ("cell-onclick", span(json!({"onclick": "alert(1)"}))),
    ]
}

/// Принятая таблица с объединениями по обоим направлениям.
fn good_table() -> String {
    one_table(vec![
        table_row(vec![
            cell("Позиция", json!({"colspan": 2})),
            cell("Кабинет 101", json!({"rowspan": 2})),
        ]),
        table_row(vec![cell("Картридж", json!({})), cell("2", json!({}))]),
    ])
}

/// Всё, что пишет правка сообщения: тело, проекция, отметка правки и число ревизий.
async fn stored(e: &Env, mid: i64) -> (String, String, Option<i64>, i64) {
    e.ctx
        .writer
        .execute(move |conn| {
            conn.query_row(
                "SELECT body_json, body_text, edited_at_utc, \
                 (SELECT COUNT(*) FROM im_message_revisions WHERE message_id = ?1) \
                 FROM im_messages WHERE id = ?1",
                [mid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("сообщение")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hostile_tables_rejected_on_send_and_edit() {
    tokio::time::timeout(std::time::Duration::from_secs(120), async {
        let e = env().await;
        let (st, sent) = post(
            &e.ctx,
            &e.author,
            doc_body(e.conv, "tbl-base", &good_table()),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{sent}");
        let mid = sent["message"]["id"].as_i64().unwrap();
        let before = stored(&e, mid).await;
        let before_n = count_messages(&e.ctx, e.conv).await;
        let before_seq = last_seq(&e.ctx, e.conv).await;

        for (id, raw) in hostile_grids() {
            let (st, b) = post(&e.ctx, &e.author, doc_body(e.conv, id, &raw)).await;
            assert_eq!(st, StatusCode::BAD_REQUEST, "send {id}: {b}");
            assert!(b["code"].is_string(), "send {id}: {b}");

            let (st, b) = im_support::http::post(
                &e.ctx,
                "im_edit",
                &e.author,
                json!({"conversationId": e.conv, "messageId": mid, "doc": raw}),
            )
            .await;
            assert_eq!(st, StatusCode::BAD_REQUEST, "edit {id}: {b}");
            assert!(b["code"].is_string(), "edit {id}: {b}");

            assert_eq!(count_messages(&e.ctx, e.conv).await, before_n, "{id}");
            assert_eq!(last_seq(&e.ctx, e.conv).await, before_seq, "{id}");
            assert_eq!(stored(&e, mid).await, before, "edit {id}: тело изменилось");
        }
    })
    .await
    .expect("таймаут");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn accepted_table_reaches_reader_unchanged() {
    let e = env().await;
    let raw = good_table();
    let (st, sent) = post(&e.ctx, &e.author, doc_body(e.conv, "tbl-sync", &raw)).await;
    assert_eq!(st, StatusCode::OK, "{sent}");
    let mid = sent["message"]["id"].as_i64().unwrap();
    let reader = cookie(&e.ctx, 7, Role::Employee).await;
    let (st, sync) = im_support::http::post(
        &e.ctx,
        "im_sync",
        &reader,
        json!({"cursors": [{"conversationId": e.conv, "rev": 0}]}),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{sync}");
    let got = sync["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|c| c["messages"].as_array().unwrap())
        .find(|m| m["id"] == json!(mid))
        .unwrap_or_else(|| panic!("сообщения нет в sync: {sync}"));
    assert_eq!(got["bodyJson"], sent["message"]["bodyJson"]);
    // Сетка у получателя та же, что прислал отправитель: сервер ничего не нормализует.
    let body: Value = serde_json::from_str(got["bodyJson"].as_str().unwrap()).unwrap();
    assert_eq!(body, serde_json::from_str::<Value>(&raw).unwrap());
}

/// Ревью 54, WR-01: редактор старого клиента отбрасывает узел `table`. Без признака
/// `tablesSupported` правка не вправе убрать таблицу; прочие правки старых клиентов проходят.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn edit_without_table_support_cannot_drop_table() {
    tokio::time::timeout(std::time::Duration::from_secs(120), async {
        let e = env().await;
        let table: Value = serde_json::from_str(&good_table()).unwrap();
        let text = |s: &str| json!({"type": "paragraph", "content": [{"type": "text", "text": s}]});
        let with_table = wrap(vec![text("итог"), table["doc"]["content"][0].clone()]);
        let without = wrap(vec![text("итог")]);
        let (st, sent) = post(
            &e.ctx,
            &e.author,
            doc_body(e.conv, "tbl-old", &good_table()),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{sent}");
        let mid = sent["message"]["id"].as_i64().unwrap();
        let before = stored(&e, mid).await;
        let edit = |body: Value| im_support::http::post(&e.ctx, "im_edit", &e.author, body);

        // Без признака, таблица убрана (документом или простым текстом) — отказ, тело цело.
        for body in [
            json!({"conversationId": e.conv, "messageId": mid, "doc": without}),
            json!({"conversationId": e.conv, "messageId": mid, "text": "итог"}),
        ] {
            let (st, b) = edit(body).await;
            assert_eq!(st, StatusCode::BAD_REQUEST, "{b}");
            assert!(
                b.to_string()
                    .contains("Сообщение с таблицей нельзя изменить"),
                "{b}"
            );
            assert_eq!(stored(&e, mid).await, before, "тело изменилось");
        }

        // Без признака, таблица сохранена — принято.
        let (st, b) =
            edit(json!({"conversationId": e.conv, "messageId": mid, "doc": with_table})).await;
        assert_eq!(st, StatusCode::OK, "{b}");

        // С признаком убрать таблицу можно.
        let (st, b) = edit(json!({
            "conversationId": e.conv, "messageId": mid, "doc": without,
            "tablesSupported": true,
        }))
        .await;
        assert_eq!(st, StatusCode::OK, "{b}");
        assert!(
            !b["bodyJson"].as_str().unwrap().contains("\"table\""),
            "{b}"
        );

        // Сообщение без таблицы старый клиент правит как раньше.
        let (st, b) =
            edit(json!({"conversationId": e.conv, "messageId": mid, "text": "ещё правка"})).await;
        assert_eq!(st, StatusCode::OK, "{b}");
    })
    .await
    .expect("таймаут");
}
