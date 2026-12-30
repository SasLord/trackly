//! Поиск заявок по данным `requests_search` (Фаза 57-05, LRQ-07): поля, доступ, страницы и
//! подсветка. Имена и тексты вымышленные.

use axum::http::StatusCode;
use rusqlite::params;
use serde_json::{json, Value};

use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::{add_participant, ident, soft_delete_request};
use im_support::http::post;
use request_chat_support::{react, request_conv, sent, unmigrate, world, Person, World};

/// Запрос, поле в ответе и его текст - по одному на каждое поле заявки [`rich`].
const BY_FIELD: [(&str, &str, &str); 7] = [
    ("4118", "number", "4118"),
    ("ноутбук", "subject", "Ноутбук Альфа"),
    ("включается", "description", "Не включается экран"),
    ("инв-77", "inventory", "ИНВ-77"),
    ("белов", "author", "Белов Б.Б."),
    ("особая", "category", "Особая категория"),
    ("шлейф", "resolution", "Заменён шлейф"),
];

struct Seed {
    id: i64,
    author: i64,
    kind: &'static str,
    description: String,
    created: i64,
}

fn seed(id: i64, author: i64, description: &str) -> Seed {
    Seed {
        id,
        author,
        kind: "free_form",
        description: description.into(),
        created: 1_700_000_000,
    }
}

async fn add(w: &World, s: Seed) -> i64 {
    let id = s.id;
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO requests (id, request_type, status, requested_by_user_id, \
                 description, created_at_utc, updated_at_utc) \
                 VALUES (?1, ?2, 'open', ?3, ?4, ?5, ?5)",
                params![s.id, s.kind, s.author, s.description, s.created],
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("заявка");
    id
}

/// Заявка №4118 постороннего, у которой заполнено каждое поле поиска.
async fn rich(w: &World, kind: &'static str) -> i64 {
    let s = seed(4118, w.outsider.id, "Не включается экран");
    let id = add(w, Seed { kind, ..s }).await;
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute_batch(
                "INSERT INTO request_categories (name) VALUES ('Особая категория'); \
                 INSERT INTO devices (type_id, name, inventory_number, created_at_utc, updated_at_utc) \
                 VALUES ((SELECT MIN(id) FROM device_types), 'Ноутбук Альфа', 'ИНВ-77', 1, 1); \
                 UPDATE requests SET resolution_notes = 'Заменён шлейф', \
                   printer_device_id = (SELECT id FROM devices WHERE inventory_number = 'ИНВ-77'), \
                   category_id = (SELECT id FROM request_categories WHERE name = 'Особая категория') \
                 WHERE id = 4118;",
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("поля заявки");
    id
}

async fn search(w: &World, p: &Person, body: Value) -> Value {
    let (st, r) = post(&w.ctx, "requests_search", &p.ck, body).await;
    assert_eq!(st, StatusCode::OK, "{}: {r}", p.name);
    r
}

fn ids(r: &Value) -> Vec<i64> {
    r["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|i| i["row"]["request"]["id"].as_i64().expect("id"))
        .collect()
}

async fn find(w: &World, p: &Person, query: &str) -> Vec<i64> {
    ids(&search(w, p, json!({ "query": query })).await)
}

/// Подсвеченная часть фрагмента.
fn marked(hit: &Value) -> String {
    let at = |k: &str| hit[k].as_u64().expect("число") as usize;
    let snippet = hit["snippet"].as_str().expect("snippet");
    snippet
        .chars()
        .skip(at("matchStart"))
        .take(at("matchLen"))
        .collect()
}

async fn rejected(w: &World, body: Value, field: &str) {
    let (st, r) = post(&w.ctx, "requests_search", &w.admin.ck, body).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{field}: {r}");
    assert_eq!(r["code"], "VALIDATION", "{field}: {r}");
    assert!(r.to_string().contains(field), "{field}: {r}");
}

// ---- Поля и совпадение ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_field_is_searched_and_named() {
    let w = world().await;
    let id = rich(&w, "repair").await;
    for (query, field, text) in BY_FIELD {
        let r = search(&w, &w.manager, json!({ "query": query })).await;
        assert_eq!(ids(&r), [id], "{query}: {r}");
        let hit = &r["items"][0];
        assert_eq!(hit["field"], field, "{query}: {hit}");
        assert_eq!(hit["snippet"], text, "{query}: {hit}");
        assert_eq!(marked(hit).to_lowercase(), query, "{hit}");
    }
    w.ctx.shutdown.cancel();
}

/// Слово есть сразу в нескольких полях: называется первое по порядку.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn first_field_in_order_wins() {
    let w = world().await;
    rich(&w, "repair").await;
    let columns = [
        ("subject", "UPDATE devices SET name = 'ъщ'"),
        ("description", "UPDATE requests SET description = 'ъщ'"),
        ("inventory", "UPDATE devices SET inventory_number = 'ъщ'"),
        ("author", "UPDATE users SET full_name = 'ъщ'"),
        ("category", "UPDATE request_categories SET name = 'ъщ'"),
        ("resolution", "UPDATE requests SET resolution_notes = 'ъщ'"),
    ];
    // С последнего поля к первому: каждое следующее перехватывает название.
    for (field, sql) in columns.into_iter().rev() {
        let table = sql.split(' ').nth(1).unwrap();
        let of_request = match table {
            "devices" => "id = (SELECT printer_device_id FROM requests WHERE id = 4118)",
            "users" => "id = (SELECT requested_by_user_id FROM requests WHERE id = 4118)",
            "request_categories" => "id = (SELECT category_id FROM requests WHERE id = 4118)",
            _ => "id = 4118",
        };
        let sql = format!("{sql} WHERE {of_request}");
        w.ctx
            .writer
            .execute(move |conn| conn.execute(&sql, []).map_err(map_rusqlite))
            .await
            .expect("поле");
        let r = search(&w, &w.manager, json!({ "query": "ъщ" })).await;
        assert_eq!(r["items"][0]["field"], field, "{r}");
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_and_yo_do_not_matter() {
    let w = world().await;
    let id = add(&w, seed(500, w.author.id, "Чёрный НОУТБУК")).await;
    for query in [
        "ноутбук",
        "Ноутбук",
        "НОУТБУК",
        "  ноутбук  ",
        "черный",
        "ЧЁРНЫЙ",
    ] {
        assert_eq!(find(&w, &w.author, query).await, [id], "{query}");
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn number_with_and_without_sign_exact_first() {
    let w = world().await;
    let exact = add(&w, seed(118, w.author.id, "старая")).await;
    let mut other = Vec::new();
    for (n, (id, text)) in [
        (1185, "начинается с номера"),
        (2118, "кончается номером"),
        (700, "кабинет 118"),
    ]
    .into_iter()
    .enumerate()
    {
        let s = seed(id, w.author.id, text);
        let created = s.created + 100 + n as i64;
        other.insert(0, add(&w, Seed { created, ..s }).await);
    }
    let want: Vec<i64> = std::iter::once(exact).chain(other).collect();
    let plain = search(&w, &w.manager, json!({ "query": "118" })).await;
    assert_eq!(ids(&plain), want, "{plain}");
    assert_eq!(plain["items"][3]["field"], "number", "{plain}");
    assert_eq!(plain["items"][1]["field"], "description", "{plain}");
    for query in ["№118", "№ 118", "#118", "Заявка №118", " 118 "] {
        let r = search(&w, &w.manager, json!({ "query": query })).await;
        assert_eq!(r, plain, "{query}");
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn like_wildcards_and_quotes_are_literal() {
    let w = world().await;
    let a = w.author.id;
    add(&w, seed(500, a, "обычный текст")).await;
    let percent = add(&w, seed(501, a, "заряд 5% и падает")).await;
    let under = add(&w, seed(502, a, "файл a_b")).await;
    let slash = add(&w, seed(503, a, r"путь c\d")).await;
    let quote = add(&w, seed(504, a, "экран 15' мигает")).await;
    for (query, want) in [
        ("%", percent),
        ("5% и", percent),
        ("_", under),
        ("a_b", under),
        (r"\", slash),
        ("'", quote),
        ("15' м", quote),
    ] {
        assert_eq!(find(&w, &w.admin, query).await, [want], "{query}");
    }
    for query in ["5%падает", "a%b", "' OR 1=1 --", "о_ычный"] {
        assert!(find(&w, &w.admin, query).await.is_empty(), "{query}");
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn query_and_limit_bounds() {
    let w = world().await;
    let id = add(&w, seed(500, w.author.id, &"ъ".repeat(250))).await;
    assert_eq!(find(&w, &w.author, "ъ").await, [id]);
    assert_eq!(find(&w, &w.author, &"ъ".repeat(200)).await, [id]);
    for query in [String::new(), " \t\n ".into(), "ъ".repeat(201)] {
        rejected(&w, json!({ "query": query }), "query").await;
    }
    for limit in [0, -1, 21] {
        rejected(&w, json!({ "query": "ъ", "limit": limit }), "limit").await;
    }
    w.ctx.shutdown.cancel();
}

/// `matchStart` и `matchLen` считаются в знаках, а не в байтах, и указывают на само слово.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn highlight_points_at_the_match() {
    let w = world().await;
    let a = w.author.id;
    let far = format!(
        "{}Сломан Картридж{}",
        "слово ".repeat(60),
        " конец".repeat(60)
    );
    for (id, text) in [
        (500, "ёж 🖨 Картридж"),
        (501, "Течёт чёрный Картридж"),
        (502, far.as_str()),
        (503, "многофункциональныйКартридж цел"),
    ] {
        add(&w, seed(id, a, text)).await;
    }
    let r = search(&w, &w.author, json!({ "query": "картридж" })).await;
    let items = r["items"].as_array().unwrap();
    assert_eq!(ids(&r), [503, 502, 501, 500], "{r}");
    for hit in items {
        assert_eq!(marked(hit), "Картридж", "{hit}");
    }
    // До 10 знаков начало остаётся, дальше фрагмент начинается со слова с совпадением.
    assert_eq!(items[3]["snippet"], "ёж 🖨 Картридж");
    assert_eq!(items[2]["snippet"], "…Картридж");
    let long = items[1]["snippet"].as_str().unwrap();
    assert!(long.starts_with("…Картридж конец"), "{long}");
    assert!(long.ends_with('…'), "{long}");
    assert_eq!(items[0]["snippet"], "многофункциональныйКартридж цел");
    // Ровно 10 знаков до совпадения - ещё не «больше 10».
    add(&w, seed(504, a, "123456 89 тонер")).await;
    let r = search(&w, &w.author, json!({ "query": "тонер" })).await;
    assert_eq!(r["items"][0]["matchStart"], 10, "{r}");
    w.ctx.shutdown.cancel();
}

// ---- Доступ (D-13) ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn employee_never_finds_foreign_request() {
    let w = world().await;
    let id = rich(&w, "repair").await;
    for (query, ..) in BY_FIELD {
        assert!(find(&w, &w.author, query).await.is_empty(), "{query}");
        for who in [&w.outsider, &w.manager, &w.admin] {
            assert_eq!(find(&w, who, query).await, [id], "{}, {query}", who.name);
        }
    }
    // Присоединившийся находит, удалённая заявка не находится никем.
    add_participant(&w.ctx, id, w.author.id).await;
    for (query, ..) in BY_FIELD {
        assert_eq!(find(&w, &w.author, query).await, [id], "{query}");
    }
    soft_delete_request(&w.ctx, id).await;
    for (query, ..) in BY_FIELD {
        for who in [&w.author, &w.outsider, &w.manager, &w.admin] {
            assert!(
                find(&w, who, query).await.is_empty(),
                "{}, {query}",
                who.name
            );
        }
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ad_register_only_for_admin_with_flag() {
    let w = world().await;
    // Автор заявки - обычный сотрудник: ему она тоже не отдаётся.
    let ad = rich(&w, "ad_register").await;
    for (query, field, _) in BY_FIELD {
        for flag in [json!(false), json!(null), json!(true)] {
            let body = json!({ "query": query, "includeAdRegister": flag });
            for who in [&w.manager, &w.outsider, &w.author] {
                let r = search(&w, who, body.clone()).await;
                assert_eq!(r["items"], json!([]), "{}, {body}", who.name);
            }
            let r = search(&w, &w.admin, body.clone()).await;
            if flag != json!(true) {
                assert_eq!(r["items"], json!([]), "{body}");
                continue;
            }
            assert_eq!(ids(&r), [ad], "{body}: {r}");
            let (hit, row) = (&r["items"][0], &r["items"][0]["row"]);
            assert_eq!(hit["field"], field, "{hit}");
            for counter in ["unread", "mentions", "reactions"] {
                assert_eq!(row[counter], 0, "{counter}: {row}");
            }
            assert_eq!(
                (&row["muted"], &row["draft"]),
                (&json!(false), &json!(null))
            );
        }
        assert!(find(&w, &w.admin, query).await.is_empty(), "{query}");
    }
    w.ctx.shutdown.cancel();
}

/// Маршрут сам освежает личность, поэтому устаревшую роль проверяет вызов сервиса.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn role_is_read_from_database() {
    let w = world().await;
    let foreign = rich(&w, "repair").await;
    let ad = seed(4200, w.outsider.id, "регистрация");
    let ad = add(
        &w,
        Seed {
            kind: "ad_register",
            ..ad
        },
    )
    .await;
    let call = |id: i64, stale: Role| {
        let body = json!({ "query": w.outsider.name, "includeAdRegister": true });
        let req = serde_json::from_value(body).unwrap();
        let ctx = w.ctx.clone();
        async move {
            let who = ident(id, stale);
            let r = ctx.request_chat.search_requests(&who, req).await;
            let r = r.expect("поиск");
            r.items.iter().map(|h| h.row.request.id).collect::<Vec<_>>()
        }
    };
    for stale in [Role::Admin, Role::Manager, Role::Employee] {
        assert_eq!(call(w.admin.id, stale.clone()).await, [ad, foreign]);
        assert_eq!(call(w.manager.id, stale.clone()).await, [foreign]);
        assert!(call(w.author.id, stale).await.is_empty());
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn disabled_user_and_missing_session_are_rejected() {
    let w = world().await;
    let body = json!({ "query": "а" });
    let (st, r) = post(&w.ctx, "requests_search", "", body.clone()).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED, "{r}");
    let id = w.manager.id;
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute("UPDATE users SET is_active = 0 WHERE id = ?1", [id])
                .map_err(map_rusqlite)
        })
        .await
        .expect("отключён");
    let (st, r) = post(&w.ctx, "requests_search", &w.manager.ck, body.clone()).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED, "{r}");
    let req = serde_json::from_value(body).unwrap();
    let who = ident(id, Role::Manager);
    let r = w.ctx.request_chat.search_requests(&who, req).await;
    r.expect_err("отключённый");
    w.ctx.shutdown.cancel();
}

// ---- Страницы ----

/// Без повторов и пропусков при любом размере, в том числе когда точный номер занимает всю
/// первую страницу. У половины заявок активность одинаковая: порядок решает номер.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pages_have_no_gaps_or_repeats() {
    let w = world().await;
    let mut want = Vec::new();
    for n in 0..45_i64 {
        let s = seed(7000 + n, w.author.id, "постранично 7010");
        let created = s.created + (n % 2) * n;
        want.push((created, add(&w, Seed { created, ..s }).await));
    }
    want.sort_by(|a, b| b.cmp(a));
    let by_activity: Vec<i64> = want.iter().map(|(_, id)| *id).collect();
    let mut exact_first = by_activity.clone();
    exact_first.retain(|id| *id != 7010);
    exact_first.insert(0, 7010);

    for (query, want) in [("постранично", &by_activity), ("№7010", &exact_first)] {
        for limit in [1, 2, 7, 20] {
            let (mut got, mut cursor) = (Vec::<i64>::new(), Value::Null);
            loop {
                let body = json!({ "query": query, "cursor": cursor, "limit": limit });
                let r = search(&w, &w.author, body).await;
                let page = ids(&r);
                got.extend(&page);
                assert!(got.len() <= want.len(), "{query}, {limit}: повтор: {got:?}");
                cursor = r["nextCursor"].clone();
                if cursor.is_null() {
                    break;
                }
                assert_eq!(page.len(), limit, "{query}: {r}");
            }
            assert_eq!(&got, want, "{query}, {limit}");
        }
    }
    let r = search(&w, &w.author, json!({ "query": "постранично" })).await;
    assert_eq!(ids(&r).len(), 20, "без limit - вся страница");
    w.ctx.shutdown.cancel();
}

// ---- Строка результата и переписка ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn row_is_the_feed_row() {
    let w = world().await;
    let id = rich(&w, "repair").await;
    let conv = request_conv(&w.ctx, id).await;
    let mid = sent(&w.ctx, &w.outsider.ck, conv, "rs-0001", "Когда заберёте?").await;
    react(&w.ctx, &w.admin.ck, conv, mid, "👍", true).await;
    for who in [&w.manager, &w.outsider] {
        let body = json!({ "group": "all", "requestIds": [id] });
        let (st, feed) = post(&w.ctx, "requests_feed", &who.ck, body).await;
        assert_eq!(st, StatusCode::OK, "{feed}");
        let r = search(&w, who, json!({ "query": "4118" })).await;
        assert_eq!(r["items"][0]["row"], feed["items"][0], "{}", who.name);
        assert_eq!(r["items"][0]["row"]["last"]["bodyText"], "Когда заберёте?");
    }
    // Текст сообщения ищет `request_chat_search`, а не этот маршрут.
    assert!(find(&w, &w.manager, "заберёте").await.is_empty());
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn works_before_migration() {
    let w = world().await;
    let id = rich(&w, "repair").await;
    unmigrate(&w.ctx).await;
    for (query, field, _) in BY_FIELD {
        let r = search(&w, &w.outsider, json!({ "query": query })).await;
        assert_eq!(ids(&r), [id], "{query}: {r}");
        assert_eq!(r["items"][0]["field"], field);
        assert_eq!(r["items"][0]["row"]["unread"], 0);
        assert!(find(&w, &w.author, query).await.is_empty(), "{query}");
    }
    w.ctx.shutdown.cancel();
}
