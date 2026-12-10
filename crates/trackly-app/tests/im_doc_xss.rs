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

/// Развернуть `gen` фикстуры (формат описан в `_about`).
fn expand(g: &Value) -> String {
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
            processed >= 85,
            "обработано {processed} кейсов — фикстуру урезали"
        );
        assert!(oks >= 25 && rejects >= 60, "ok={oks} reject={rejects}");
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
