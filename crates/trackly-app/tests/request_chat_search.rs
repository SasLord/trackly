//! Поиск по сообщениям заявок `request_chat_search` (Фаза 56-16, RCH-12, D-16): доступ,
//! страницы, короткий запрос. Имена и тексты вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_core::domain::im::{SEARCH_PAGE, SEARCH_SHORT_SCAN_MAX};
use trackly_infra::error_conversions::map_rusqlite;

mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::{add_participant, message, seed_request, soft_delete_request};
use im_support::http::post;
use im_support::{build_ctx, cookie, seed_user};
use request_chat_support::{delete, edit, ready, request_conv, sent, world, World};

const WORD: &str = "квитанция";
/// Короткий запрос идёт просмотром, а не по индексу: доступ обязан совпадать в обоих путях.
const BOTH_PATHS: [&str; 2] = [WORD, "кв"];

async fn exec(ctx: &AppCtx, sql: String) {
    ctx.writer
        .execute(move |conn| conn.execute_batch(&sql).map_err(map_rusqlite))
        .await
        .expect("sql");
}

async fn call(ctx: &AppCtx, ck: &str, body: Value) -> Value {
    let (st, r) = post(ctx, "request_chat_search", ck, body).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r
}

async fn find(ctx: &AppCtx, ck: &str, query: &str) -> Vec<i64> {
    ids(&call(ctx, ck, json!({ "query": query })).await)
}

fn ids(r: &Value) -> Vec<i64> {
    r["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|i| i["messageId"].as_i64().expect("messageId"))
        .collect()
}

/// Одно слово лежит и в доступном, и во всём, чего поиск показать не должен.
struct Spread {
    w: World,
    own: i64,
    foreign: i64,
    joined: i64,
    foreign_request: i64,
    dialog_message: i64,
}

async fn spread() -> Spread {
    let w = world().await;
    let ctx = &w.ctx;
    let own = sent(ctx, &w.author.ck, w.conv, "rs-0001", "квитанция своя").await;

    let foreign_request = seed_request(ctx, w.outsider.id, "free_form", "open").await;
    let conv = request_conv(ctx, foreign_request).await;
    let foreign = sent(ctx, &w.outsider.ck, conv, "rs-0002", "квитанция чужая").await;

    let joined_request = seed_request(ctx, w.outsider.id, "free_form", "open").await;
    add_participant(ctx, joined_request, w.author.id).await;
    let conv = request_conv(ctx, joined_request).await;
    let joined = sent(ctx, &w.outsider.ck, conv, "rs-0003", "квитанция участника").await;

    let removed = seed_request(ctx, w.author.id, "free_form", "open").await;
    let conv = request_conv(ctx, removed).await;
    sent(ctx, &w.author.ck, conv, "rs-0004", "квитанция удалённой").await;
    soft_delete_request(ctx, removed).await;

    let ad = seed_request(ctx, w.author.id, "free_form", "open").await;
    let conv = request_conv(ctx, ad).await;
    sent(ctx, &w.author.ck, conv, "rs-0005", "квитанция домена").await;
    exec(
        ctx,
        format!("UPDATE requests SET request_type = 'ad_register' WHERE id = {ad}"),
    )
    .await;

    let gone = sent(ctx, &w.author.ck, w.conv, "rs-0006", "квитанция стёрта").await;
    let (st, r) = delete(ctx, &w.author.ck, w.conv, gone).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    // Признак удаления или стирания без чистки текста: отсеять обязан сам запрос, а не
    // пустой индекс.
    for (cid, column) in [("rs-0007", "deleted_at_utc"), ("rs-0008", "purged_at_utc")] {
        let id = sent(ctx, &w.author.ck, w.conv, cid, "квитанция с пометкой").await;
        exec(
            ctx,
            format!("UPDATE im_messages SET {column} = 1700000001 WHERE id = {id}"),
        )
        .await;
    }

    let (st, d) = post(
        ctx,
        "im_open_dialog",
        &w.author.ck,
        json!({ "peerUserId": w.manager.id }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{d}");
    let dialog = d["id"].as_i64().expect("диалог");
    let dialog_message = sent(ctx, &w.author.ck, dialog, "rs-0009", "квитанция в диалоге").await;

    Spread {
        own,
        foreign,
        joined,
        foreign_request,
        dialog_message,
        w,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_accessible_requests_are_searched() {
    let s = spread().await;
    let w = &s.w;
    for q in BOTH_PATHS {
        for (who, want) in [
            (&w.author, vec![s.joined, s.own]),
            (&w.participant, vec![s.own]),
            (&w.outsider, vec![s.joined, s.foreign]),
            (&w.manager, vec![s.joined, s.foreign, s.own]),
            (&w.admin, vec![s.joined, s.foreign, s.own]),
        ] {
            assert_eq!(find(&w.ctx, &who.ck, q).await, want, "{q}: {}", who.name);
        }
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_has_no_requests() {
    let s = spread().await;
    for who in [&s.w.author, &s.w.manager] {
        for q in BOTH_PATHS {
            let (st, r) = post(&s.w.ctx, "im_search", &who.ck, json!({ "query": q })).await;
            assert_eq!(st, StatusCode::OK, "{r}");
            assert_eq!(ids(&r), [s.dialog_message], "{q}, {}: {r}", who.name);
        }
    }
    s.w.ctx.shutdown.cancel();
}

/// Сеанс по-прежнему Менеджера, а запись в БД уже сотрудника.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn demoted_role_applies_immediately() {
    let s = spread().await;
    let w = &s.w;
    add_participant(&w.ctx, s.foreign_request, w.manager.id).await;
    assert_eq!(find(&w.ctx, &w.manager.ck, WORD).await.len(), 3);
    exec(
        &w.ctx,
        format!(
            "UPDATE users SET role = 'employee' WHERE id = {}",
            w.manager.id
        ),
    )
    .await;
    for q in BOTH_PATHS {
        assert_eq!(find(&w.ctx, &w.manager.ck, q).await, [s.foreign], "{q}");
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn item_carries_request_and_highlight() {
    let w = world().await;
    let mid = sent(
        &w.ctx,
        &w.author.ck,
        w.conv,
        "hl-0001",
        "Заменить ТОНЕР в кабинете",
    )
    .await;
    let r = call(&w.ctx, &w.manager.ck, json!({ "query": " тонер " })).await;
    let seq = r["items"][0]["seq"].as_i64().expect("seq");
    assert!(seq > 0, "{r}");
    let at = r["items"][0]["createdAtUtc"].as_i64().expect("время");
    assert!(at > 0, "{r}");
    assert_eq!(
        r,
        json!({
            "items": [{
                "messageId": mid,
                "requestId": w.request,
                "requestType": "repair",
                "seq": seq,
                "authorName": w.author.name,
                "createdAtUtc": at,
                "snippet": "Заменить ТОНЕР в кабинете",
                "matchStart": 9,
                "matchLen": 5
            }],
            "hasMore": false
        })
    );
    // После правки ищется новый текст, а не прежний.
    let (st, e) = edit(&w.ctx, &w.author.ck, w.conv, mid, "Заменить барабан").await;
    assert_eq!(st, StatusCode::OK, "{e}");
    assert!(find(&w.ctx, &w.manager.ck, "тонер").await.is_empty());
    assert_eq!(find(&w.ctx, &w.manager.ck, "барабан").await, [mid]);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn yo_short_long_and_special_queries() {
    let w = world().await;
    let (ctx, ck) = (&w.ctx, &w.author.ck);
    let yo = sent(ctx, ck, w.conv, "yo-0001", "Самолёт и ёж").await;
    let ye = sent(ctx, ck, w.conv, "yo-0002", "самолет").await;
    for q in ["самолёт", "САМОЛЕТ", "лё", "ЛЕ"] {
        assert_eq!(find(ctx, ck, q).await, [ye, yo], "{q}");
    }
    assert_eq!(find(ctx, ck, "еж").await, [yo], "два знака");

    // Один знак - пустой ответ, больше 200 - отказ: ровно как у `im_search`.
    for route in ["request_chat_search", "im_search"] {
        for q in ["с", " с ", ""] {
            let (st, r) = post(ctx, route, ck, json!({ "query": q })).await;
            assert_eq!(st, StatusCode::OK, "{route}: {r}");
            assert_eq!(r, json!({ "items": [], "hasMore": false }), "{route}");
        }
        let (st, r) = post(ctx, route, ck, json!({ "query": "с".repeat(201) })).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{route}: {r}");
        assert_eq!(r["code"], "VALIDATION", "{route}: {r}");
    }

    // Операторы FTS и метасимволы LIKE - обычный текст.
    for q in ["%%", "__", "сам*", "самолет OR еж", "\"\"\"", "' OR 1=1 --"] {
        assert!(find(ctx, ck, q).await.is_empty(), "{q}");
    }
    let percent = sent(ctx, ck, w.conv, "yo-0003", "скидка 5%% всем").await;
    assert_eq!(find(ctx, ck, "%%").await, [percent]);
    w.ctx.shutdown.cancel();
}

/// Две заявки вперемешку, лишние сообщения между совпадениями: страницы складываются ровно в
/// полный список.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn paging_no_gaps() {
    let w = world().await;
    let ctx = &w.ctx;
    let second = seed_request(ctx, w.outsider.id, "free_form", "open").await;
    let conv2 = request_conv(ctx, second).await;
    let mut all: Vec<i64> = Vec::new();
    for i in 0..23 {
        let conv = if i % 3 == 0 { conv2 } else { w.conv };
        let text = format!("{WORD} номер {i}");
        all.push(sent(ctx, &w.manager.ck, conv, &format!("pg-{i:04}"), &text).await);
        sent(ctx, &w.manager.ck, conv, &format!("pn-{i:04}"), "прочее").await;
    }
    all.reverse();
    for q in BOTH_PATHS {
        for limit in [json!(7), json!(1), Value::Null] {
            let size = limit.as_i64().unwrap_or(SEARCH_PAGE) as usize;
            let mut got: Vec<i64> = Vec::new();
            let mut before = Value::Null;
            loop {
                let r = call(
                    ctx,
                    &w.admin.ck,
                    json!({ "query": q, "beforeId": before, "limit": limit }),
                )
                .await;
                let page = ids(&r);
                got.extend(&page);
                assert!(got.len() <= all.len(), "{q}: повтор на странице: {r}");
                let more = got.len() < all.len();
                assert_eq!(r["hasMore"], json!(more), "{q}, {limit}: {r}");
                if !more {
                    break;
                }
                assert_eq!(page.len(), size, "{q}, {limit}");
                before = json!(page.last());
            }
            assert_eq!(got, all, "{q}, {limit}");
        }
        // Предел страницы клиент не поднимает и не обнуляет.
        for (limit, want) in [(1000, SEARCH_PAGE as usize), (0, 1), (-5, 1)] {
            let r = call(ctx, &w.admin.ck, json!({ "query": q, "limit": limit })).await;
            assert_eq!(ids(&r).len(), want, "{q}, {limit}");
        }
    }
    w.ctx.shutdown.cancel();
}

/// Совпадение за пределом короткого просмотра: страница пуста, но «Показать ещё» остаётся.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn short_scan_is_bounded_and_says_so() {
    let w = world().await;
    let oldest = sent(&w.ctx, &w.author.ck, w.conv, "sc-0001", "объёмный ъщ").await;
    let filler = SEARCH_SHORT_SCAN_MAX;
    exec(
        &w.ctx,
        format!(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {filler}) \
             INSERT INTO im_messages (conversation_id, seq, rev, kind, author_user_id, \
                                      body_json, body_text, created_at_utc) \
             SELECT {conv}, 100 + i, 100 + i, 'text', {author}, '{{\"v\":1}}', 'запись ' || i, \
                    1700000000 FROM n",
            conv = w.conv,
            author = w.author.id,
        ),
    )
    .await;
    let r = call(&w.ctx, &w.author.ck, json!({ "query": "ъщ" })).await;
    assert_eq!(r, json!({ "items": [], "hasMore": true }));
    // Со следующего места просмотр доходит до конца.
    let r = call(
        &w.ctx,
        &w.author.ck,
        json!({ "query": "ъщ", "beforeId": oldest + 1 }),
    )
    .await;
    assert_eq!(ids(&r), [oldest]);
    assert_eq!(r["hasMore"], json!(false));
    w.ctx.shutdown.cancel();
}

/// До переноса ответ пустой, после - старое сообщение находится (D-26).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn migrated_message_is_found_only_after_migration() {
    let (ctx, _dir) = build_ctx().await;
    let author = seed_user(&ctx, "ms_author", "Сидоров С.С.", "employee").await;
    let other = seed_user(&ctx, "ms_other", "Белов Б.Б.", "employee").await;
    let ck = cookie(&ctx, author, Role::Employee).await;
    let ck_other = cookie(&ctx, other, Role::Employee).await;
    let request = seed_request(&ctx, author, "repair", "completed").await;
    message(
        &ctx,
        request,
        Some(author),
        "старая квитанция",
        1_700_000_000,
        None,
    )
    .await;
    assert!(find(&ctx, &ck, WORD).await.is_empty());
    ready(&ctx).await;
    for q in BOTH_PATHS {
        let r = call(&ctx, &ck, json!({ "query": q })).await;
        assert_eq!(ids(&r).len(), 1, "{q}: {r}");
        assert_eq!(r["items"][0]["requestId"], request, "{r}");
        assert_eq!(r["items"][0]["createdAtUtc"], 1_700_000_000, "{r}");
        assert!(
            find(&ctx, &ck_other, q).await.is_empty(),
            "{q}: посторонний"
        );
    }
    // Сам признак, а не отсутствие строк: беседа и сообщение на месте, признака нет.
    exec(
        &ctx,
        "DELETE FROM app_settings WHERE key = 'request_chat_im_migrated'".into(),
    )
    .await;
    assert!(find(&ctx, &ck, WORD).await.is_empty());
    ctx.shutdown.cancel();
}
