//! Режим расследования и журнал модерации по HTTP (Фаза 52-04, ADM-04; D-01, D-02, D-03,
//! D-07, D-08). Router-level, настоящий AppCtx; имена вымышленные.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::im_moderation_sqlite::{NewModLogEntry, SqliteImModerationRepository};

mod chat_support;
mod im_support;
use chat_support::seed_request;
use im_support::http::post;
use im_support::{
    build_ctx, cookie, create_announcement_conversation, create_conversation,
    create_request_conversation, seed_user,
};

struct Env {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    admin_id: i64,
    admin_cookie: String,
}

async fn env() -> Env {
    let (ctx, dir) = build_ctx().await;
    let admin_id = seed_user(&ctx, "chatmod_admin", "Иванов И.И.", "admin").await;
    let admin_cookie = cookie(&ctx, admin_id, Role::Admin).await;
    Env {
        ctx,
        _dir: dir,
        admin_id,
        admin_cookie,
    }
}

async fn mode(env: &Env, cookie: &str, enabled: bool) -> Value {
    let (st, body) = post(
        &env.ctx,
        "chatmod_mode_set",
        cookie,
        json!({ "enabled": enabled }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    body
}

async fn log(env: &Env, body: Value) -> Value {
    let (st, v) = post(&env.ctx, "chatmod_log_list", &env.admin_cookie, body).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    v
}

/// Прямая вставка записи журнала через репозиторий на писателе.
async fn insert_log(
    ctx: &AppCtx,
    actor: i64,
    via: &str,
    action: &str,
    conv: Option<i64>,
    at: i64,
    detail: Option<Value>,
) {
    let (via, action) = (via.to_string(), action.to_string());
    ctx.writer
        .execute(move |conn| {
            SqliteImModerationRepository.insert_on(
                conn,
                &NewModLogEntry {
                    at_utc: at,
                    actor_user_id: Some(actor),
                    via,
                    action,
                    conversation_id: conv,
                    mode_id: None,
                    detail_json: detail,
                },
            )?;
            Ok(())
        })
        .await
        .expect("insert log");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_enable_disable_roundtrip_with_server_expiry() {
    let env = env().await;
    let c = env.admin_cookie.clone();
    let (_, off) = post(&env.ctx, "chatmod_mode_get", &c, json!({})).await;
    assert_eq!(off["active"], json!(false), "{off}");
    assert!(off.get("expiresAtUtc").is_none_or(Value::is_null), "{off}");

    let on = mode(&env, &c, true).await;
    assert_eq!(on["active"], json!(true), "{on}");
    assert_eq!(on["via"], json!("browser"));
    let since = on["sinceUtc"].as_i64().expect("sinceUtc");
    assert_eq!(
        on["expiresAtUtc"].as_i64(),
        Some(since + 3600),
        "D-01: {on}"
    );

    // mode_get срок не продлевает.
    let (_, again) = post(&env.ctx, "chatmod_mode_get", &c, json!({})).await;
    assert_eq!(again, on);

    let off2 = mode(&env, &c, false).await;
    assert_eq!(off2["active"], json!(false));
    let (_, off3) = post(&env.ctx, "chatmod_mode_get", &c, json!({})).await;
    assert_eq!(off3["active"], json!(false));

    // Парные записи с одним mode_id (D-06).
    let pairs: Vec<(String, String)> = env
        .ctx
        .writer
        .execute(|conn| {
            let mut st = conn
                .prepare("SELECT action, mode_id FROM im_moderation_log ORDER BY id")
                .map_err(map_rusqlite)?;
            let rows = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(map_rusqlite)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_rusqlite)?;
            Ok(rows)
        })
        .await
        .unwrap();
    assert_eq!(pairs.len(), 2, "{pairs:?}");
    assert_eq!(pairs[0].0, "mode_on");
    assert_eq!(pairs[1].0, "mode_off");
    assert_eq!(pairs[0].1, pairs[1].1, "mode_id пары совпадает");
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_is_bound_to_the_session() {
    let env = env().await;
    mode(&env, &env.admin_cookie, true).await;
    let other = cookie(&env.ctx, env.admin_id, Role::Admin).await;
    let (st, v) = post(&env.ctx, "chatmod_mode_get", &other, json!({})).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        v["active"],
        json!(false),
        "другой сеанс режима не видит: {v}"
    );
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_set_rejects_reason_field() {
    let env = env().await;
    // Отказ десериализации axum отдаёт текстом, поэтому запрос собран вручную.
    let res = im_support::http::app(&env.ctx)
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chatmod_mode_set")
                .header("content-type", "application/json")
                .header("cookie", &env.admin_cookie)
                .body(Body::from(
                    json!({ "enabled": true, "reason": "проверка" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(
        res.status().is_client_error(),
        "D-03: лишнее поле reason: {}",
        res.status()
    );
    let n: i64 = env
        .ctx
        .writer
        .execute(|conn| {
            conn.query_row("SELECT COUNT(*) FROM im_moderation_log", [], |r| r.get(0))
                .map_err(map_rusqlite)
        })
        .await
        .unwrap();
    assert_eq!(n, 0, "отклонённый запрос ничего не пишет");
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_log_available_without_mode_and_shows_pairs_newest_first() {
    let env = env().await;
    let before = log(&env, json!({})).await;
    assert_eq!(before["rows"].as_array().unwrap().len(), 0);
    mode(&env, &env.admin_cookie, true).await;
    mode(&env, &env.admin_cookie, false).await;
    let v = log(&env, json!({})).await;
    let rows = v["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{v}");
    assert_eq!(rows[0]["action"], json!("mode_off"));
    assert_eq!(rows[1]["action"], json!("mode_on"));
    assert_eq!(rows[0]["actorLabel"], json!("Иванов И.И."));
    assert!(rows[0]["conversationTitle"].is_null());
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_log_groups_actor_and_conversation_filters() {
    let env = env().await;
    let ctx = &env.ctx;
    let petrov = seed_user(ctx, "chatmod_petrov", "Петров П.П.", "employee").await;
    let sidorov = seed_user(ctx, "chatmod_sidorov", "Сидоров С.С.", "employee").await;
    let room = create_conversation(ctx, petrov, "room", Some("Образцовая комната"), &[sidorov])
        .await
        .unwrap();
    let dlg = create_conversation(ctx, petrov, "dialog", None, &[sidorov])
        .await
        .unwrap();
    let a = env.admin_id;
    for (i, (action, conv)) in [
        ("mode_on", None),
        ("conv_open", Some(room)),
        ("revisions_open", Some(room)),
        ("file_download", Some(dlg)),
        ("deleted_show", Some(dlg)),
        ("message_delete", Some(room)),
        ("message_purge", Some(dlg)),
        ("author_assign", Some(room)),
        ("room_archive", Some(room)),
        ("room_open_to_all", Some(room)),
        ("mode_off", None),
    ]
    .into_iter()
    .enumerate()
    {
        insert_log(
            ctx,
            a,
            "browser",
            action,
            conv,
            1_800_000_000 + i as i64,
            None,
        )
        .await;
    }
    let acts = |v: &Value| -> Vec<String> {
        v["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["action"].as_str().unwrap().to_string())
            .collect()
    };
    let g = |name: &str| json!({ "actionGroup": name });
    let mut m = acts(&log(&env, g("mode")).await);
    m.sort();
    assert_eq!(m, ["mode_off", "mode_on"]);
    assert_eq!(acts(&log(&env, g("views")).await).len(), 4);
    assert_eq!(acts(&log(&env, g("deletions")).await).len(), 2);
    assert_eq!(acts(&log(&env, g("rooms")).await).len(), 3);
    assert_eq!(acts(&log(&env, g("all")).await).len(), 11);
    let (st, _) = post(ctx, "chatmod_log_list", &env.admin_cookie, g("nope")).await;
    assert!(st.is_client_error(), "неизвестная группа");

    // «Кто».
    assert_eq!(
        acts(&log(&env, json!({ "actorUserId": a })).await).len(),
        11
    );
    assert_eq!(
        acts(&log(&env, json!({ "actorUserId": petrov })).await).len(),
        0
    );

    // «Беседа»: по названию комнаты, по ФИО участника диалога; не по текстам.
    let by_room = log(&env, json!({ "conversationQuery": "образцовая" })).await;
    assert_eq!(acts(&by_room).len(), 6);
    let titles: Vec<&str> = by_room["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["conversationTitle"].as_str().unwrap())
        .collect();
    assert!(titles.iter().all(|t| *t == "Образцовая комната"));
    let by_person = log(&env, json!({ "conversationQuery": "СИДОРОВ" })).await;
    assert_eq!(acts(&by_person).len(), 9, "комната и диалог с Сидоровым");
    let dialog_row = by_person["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["conversationId"] == json!(dlg))
        .unwrap();
    assert_eq!(
        dialog_row["conversationTitle"],
        json!("Петров П.П. — Сидоров С.С.")
    );
    assert_eq!(
        acts(&log(&env, json!({ "conversationQuery": "нет такого" })).await).len(),
        0
    );
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_set_by_non_admin_is_forbidden_and_leaves_no_trace() {
    let env = env().await;
    let boss = seed_user(&env.ctx, "chatmod_boss", "Образцов О.О.", "manager").await;
    let staff = seed_user(&env.ctx, "chatmod_staff", "Петров П.П.", "employee").await;
    for (id, role, who) in [
        (boss, Role::Manager, "manager"),
        (staff, Role::Employee, "employee"),
    ] {
        let c = cookie(&env.ctx, id, role).await;
        for enabled in [true, false] {
            let (st, _) = post(
                &env.ctx,
                "chatmod_mode_set",
                &c,
                json!({ "enabled": enabled }),
            )
            .await;
            assert_eq!(st, StatusCode::FORBIDDEN, "{who} enabled={enabled}");
        }
    }
    let v = log(&env, json!({})).await;
    assert_eq!(v["rows"].as_array().unwrap().len(), 0, "{v}");
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_log_desktop_channel_label_ignores_actor_user() {
    let env = env().await;
    insert_log(
        &env.ctx,
        env.admin_id,
        "desktop",
        "mode_on",
        None,
        1_800_000_000,
        None,
    )
    .await;
    let v = log(&env, json!({})).await;
    let r = &v["rows"][0];
    assert_eq!(r["actorLabel"], json!("Администратор (десктоп)"), "{v}");
    assert_eq!(r["via"], json!("desktop"));
    assert_eq!(r["actorUserId"], json!(env.admin_id));
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_log_second_lines_follow_the_table() {
    let env = env().await;
    let ctx = &env.ctx;
    let petrov = seed_user(ctx, "chatmod_petrov2", "Петров П.П.", "employee").await;
    let target = seed_user(ctx, "chatmod_obraztsov", "Образцов О.О.", "employee").await;
    let room = create_conversation(ctx, petrov, "room", Some("Комната"), &[])
        .await
        .unwrap();
    let a = env.admin_id;
    // 2026-12-05 11:32 UTC = 14:32 по Москве.
    let msg_at = 1_796_470_320_i64;
    let detail = json!({ "msg_created_at": msg_at, "msg_author_user_id": petrov });
    insert_log(
        ctx,
        a,
        "browser",
        "message_delete",
        Some(room),
        1_800_000_001,
        Some(detail),
    )
    .await;
    insert_log(
        ctx,
        a,
        "browser",
        "author_assign",
        Some(room),
        1_800_000_002,
        Some(json!({ "target_user_id": target })),
    )
    .await;
    for (i, reason) in ["timeout", "logout", "no_admin_rights", "restart", "button"]
        .into_iter()
        .enumerate()
    {
        insert_log(
            ctx,
            a,
            "browser",
            "mode_off",
            None,
            1_800_000_010 + i as i64,
            Some(json!({ "reason": reason })),
        )
        .await;
    }
    let v = log(&env, json!({})).await;
    let rows = v["rows"].as_array().unwrap();
    let line = |action: &str, n: usize| -> Value {
        rows.iter()
            .filter(|r| r["action"] == json!(action))
            .nth(n)
            .unwrap()["secondLine"]
            .clone()
    };
    assert_eq!(
        line("message_delete", 0),
        json!("сообщение от 05.12.2026 14:32 · автор: Петров П.П.")
    );
    assert_eq!(line("author_assign", 0), json!("Автор: Образцов О.О."));
    // Новые сверху: button, restart, no_admin_rights, logout, timeout.
    assert!(line("mode_off", 0).is_null());
    assert_eq!(
        line("mode_off", 1),
        json!("Trackly был закрыт или перезапущен")
    );
    assert_eq!(line("mode_off", 2), json!("нет прав администратора"));
    assert_eq!(line("mode_off", 3), json!("выход из учётной записи"));
    assert_eq!(line("mode_off", 4), json!("час без просмотров чужих бесед"));
    env.ctx.shutdown.cancel();
}

/// D-08: ни в `detail_json` записей, созданных сценариями, ни в ответе журнала нет ключей
/// с текстом сообщения или именем файла.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_log_has_no_message_text_or_file_name_keys() {
    const FORBIDDEN: [&str; 6] = ["body", "text", "file_name", "filename", "name", "body_text"];
    fn walk(v: &Value, found: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    if FORBIDDEN.contains(&k.to_lowercase().as_str()) {
                        found.push(k.clone());
                    }
                    walk(x, found);
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, found)),
            _ => {}
        }
    }
    let env = env().await;
    mode(&env, &env.admin_cookie, true).await;
    mode(&env, &env.admin_cookie, false).await;
    let details: Vec<Option<String>> = env
        .ctx
        .writer
        .execute(|conn| {
            let mut st = conn
                .prepare("SELECT detail_json FROM im_moderation_log")
                .map_err(map_rusqlite)?;
            let rows = st
                .query_map([], |r| r.get(0))
                .map_err(map_rusqlite)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_rusqlite)?;
            Ok(rows)
        })
        .await
        .unwrap();
    assert_eq!(details.len(), 2);
    let mut found = Vec::new();
    for d in details.into_iter().flatten() {
        walk(&serde_json::from_str::<Value>(&d).unwrap(), &mut found);
    }
    let resp = log(&env, json!({})).await;
    for r in resp["rows"].as_array().unwrap() {
        for k in r.as_object().unwrap().keys() {
            if FORBIDDEN.contains(&k.to_lowercase().as_str()) {
                found.push(k.clone());
            }
        }
    }
    assert!(found.is_empty(), "запрещённые ключи в журнале: {found:?}");
    env.ctx.shutdown.cancel();
}

/// D-08: записи журнала неизменяемы на уровне БД, API записи и удаления нет.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_log_is_immutable() {
    let env = env().await;
    mode(&env, &env.admin_cookie, true).await;
    let upd = env
        .ctx
        .writer
        .execute(|conn| {
            conn.execute("UPDATE im_moderation_log SET action = 'x'", [])
                .map_err(map_rusqlite)
        })
        .await;
    assert!(upd.is_err(), "UPDATE журнала обязан падать");
    let del = env
        .ctx
        .writer
        .execute(|conn| {
            conn.execute("DELETE FROM im_moderation_log", [])
                .map_err(map_rusqlite)
        })
        .await;
    assert!(del.is_err(), "DELETE журнала обязан падать");
    for name in [
        "chatmod_log_delete",
        "chatmod_log_export",
        "chatmod_log_write",
    ] {
        let res = im_support::http::app(&env.ctx)
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/{name}"))
                    .header("content-type", "application/json")
                    .header("cookie", &env.admin_cookie)
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            res.status(),
            StatusCode::NOT_FOUND,
            "{name}: маршрута быть не должно"
        );
    }
    let v = log(&env, json!({})).await;
    assert_eq!(v["rows"].as_array().unwrap().len(), 1);
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_log_paginates_120_rows_as_50_50_20() {
    let env = env().await;
    for i in 0..120_i64 {
        // Часть записей с одинаковым временем: порядок держится на (at_utc, id).
        insert_log(
            &env.ctx,
            env.admin_id,
            "browser",
            "conv_open",
            None,
            1_800_000_000 + i / 3,
            None,
        )
        .await;
    }
    let mut seen: Vec<i64> = Vec::new();
    let mut sizes = Vec::new();
    let mut before: Option<i64> = None;
    loop {
        let mut req = json!({ "limit": 50 });
        if let Some(b) = before {
            req["beforeId"] = json!(b);
        }
        let v = log(&env, req).await;
        let rows = v["rows"].as_array().unwrap();
        sizes.push(rows.len());
        seen.extend(rows.iter().map(|r| r["id"].as_i64().unwrap()));
        match v["nextBeforeId"].as_i64() {
            Some(b) => before = Some(b),
            None => break,
        }
    }
    assert_eq!(sizes, [50, 50, 20]);
    assert_eq!(seen.len(), 120);
    let mut uniq = seen.clone();
    uniq.sort_unstable();
    uniq.dedup();
    assert_eq!(uniq.len(), 120, "дубли или пропуски");
    // Потолок страницы.
    let big = log(&env, json!({ "limit": 100000 })).await;
    assert_eq!(big["rows"].as_array().unwrap().len(), 120);
    env.ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// Фаза 55-07: объявление закрыто от расследования (D-07); заявка доступна по id (Фаза 56).
// ---------------------------------------------------------------------------

const MISSING: i64 = 987_654;

/// Объекты беседы, по id которых ходят маршруты расследования.
#[derive(Clone, Copy)]
struct Targets {
    conv: i64,
    live: i64,
    deleted: i64,
    attachment: i64,
}

async fn sql(ctx: &AppCtx, sql: &'static str, p: Vec<i64>) -> i64 {
    ctx.writer
        .execute(move |conn| {
            conn.query_row(sql, rusqlite::params_from_iter(p), |r| r.get(0))
                .map_err(map_rusqlite)
        })
        .await
        .expect("sql")
}

async fn exec(ctx: &AppCtx, sql: &'static str, p: Vec<i64>) {
    ctx.writer
        .execute(move |conn| {
            conn.execute(sql, rusqlite::params_from_iter(p))
                .map_err(map_rusqlite)
        })
        .await
        .expect("exec");
}

/// Живое и удалённое сообщения с вложением, перенесённые из комнаты в беседу `target`:
/// сервисного пути наполнить объявление нет.
async fn fill(env: &Env, author: i64, ck: &str, target: i64, title: &str) -> Targets {
    let ctx = &env.ctx;
    let room = create_conversation(ctx, author, "room", Some(title), &[])
        .await
        .unwrap();
    let mut ids = Vec::new();
    for n in 0..2 {
        let (st, r) = post(
            ctx,
            "im_send",
            ck,
            json!({
                "conversationId": room,
                "clientMsgId": format!("mod-{target}-{n}"),
                "text": "сообщение"
            }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        ids.push(r["message"]["id"].as_i64().expect("id"));
    }
    let (live, deleted) = (ids[0], ids[1]);
    let (st, r) = post(
        ctx,
        "im_delete",
        ck,
        json!({ "conversationId": room, "messageId": deleted }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    for mid in [live, deleted] {
        exec(
            ctx,
            "UPDATE im_messages SET conversation_id = ?1 WHERE id = ?2",
            vec![target, mid],
        )
        .await;
    }
    exec(
        ctx,
        "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes, \
         content_hash, uploaded_by_user_id, created_at_utc) \
         VALUES ('im_message', ?1, 'файл.txt', 'text/plain', 1, 'aa', ?2, 1700000000)",
        vec![live, author],
    )
    .await;
    let attachment = sql(
        ctx,
        "SELECT id FROM attachments WHERE parent_id = ?1",
        vec![live],
    )
    .await;
    Targets {
        conv: target,
        live,
        deleted,
        attachment,
    }
}

/// Все маршруты расследования по id: (имя, статус, тело с id, заменёнными на метки).
async fn moderation_answers(
    env: &Env,
    t: Targets,
    person: i64,
) -> Vec<(String, StatusCode, String)> {
    let conv = json!({ "conversationId": t.conv });
    let live = json!({ "conversationId": t.conv, "messageId": t.live });
    let deleted = json!({ "conversationId": t.conv, "messageId": t.deleted });
    let requests = [
        ("chatmod_history", conv.clone(), t.conv),
        ("chatmod_conversation_open", conv.clone(), t.conv),
        ("chatmod_message_info", live.clone(), t.live),
        ("chatmod_revisions", live.clone(), t.live),
        ("chatmod_message_delete", live, t.live),
        ("chatmod_deleted_show", deleted.clone(), t.deleted),
        ("chatmod_message_purge", deleted, t.deleted),
        (
            "chatmod_file_download_log",
            json!({ "attachmentId": t.attachment }),
            t.attachment,
        ),
        (
            "chatmod_author_assign",
            json!({ "conversationId": t.conv, "authorUserId": person }),
            t.conv,
        ),
        ("chatmod_room_archive", conv.clone(), t.conv),
        ("chatmod_room_unarchive", conv.clone(), t.conv),
        ("chatmod_room_open_to_all", conv, t.conv),
        (
            "chatmod_people_search",
            json!({ "conversationId": t.conv, "query": "" }),
            t.conv,
        ),
    ];
    let mut out = Vec::new();
    for (name, body, id) in requests {
        let (st, r) = post(&env.ctx, name, &env.admin_cookie, body).await;
        // Поиск людей отвечает без id беседы: замена задела бы id людей.
        let text = if name == "chatmod_people_search" {
            r.to_string()
        } else {
            r.to_string().replace(&id.to_string(), "ID")
        };
        out.push((name.to_string(), st, text));
    }
    out
}

/// Беседы заявки и объявления с сообщениями и подброшенным членством автора.
struct KindTargets {
    author: i64,
    request: Targets,
    announcement: Targets,
}

async fn kind_targets(env: &Env) -> KindTargets {
    let ctx = &env.ctx;
    let author = seed_user(ctx, "chatmod_kind_author", "Петров П.П.", "employee").await;
    let ck = cookie(ctx, author, Role::Employee).await;
    let request = seed_request(ctx, author, "repair", "open").await;
    let req_conv = create_request_conversation(ctx, request, author).await;
    let ann_conv = create_announcement_conversation(ctx, author).await;
    let out = KindTargets {
        author,
        request: fill(env, author, &ck, req_conv, "Заявочная").await,
        announcement: fill(env, author, &ck, ann_conv, "Объявленческая").await,
    };
    // Подброшенное членство не должно просвечивать через поиск людей.
    for conv in [req_conv, ann_conv] {
        exec(
            ctx,
            "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc, \
             visible_from_seq) VALUES (?1, ?2, 'member', 1700000000, 0)",
            vec![conv, author],
        )
        .await;
    }
    out
}

const JOURNAL: &str = "SELECT COUNT(*) FROM im_moderation_log";

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_does_not_reach_announcement() {
    let env = env().await;
    let ctx = &env.ctx;
    let k = kind_targets(&env).await;
    let t = k.announcement;
    mode(&env, &env.admin_cookie, true).await;
    let before = sql(ctx, JOURNAL, vec![]).await;
    let missing = moderation_answers(
        &env,
        Targets {
            conv: MISSING,
            live: MISSING + 1,
            deleted: MISSING + 2,
            attachment: MISSING + 3,
        },
        k.author,
    )
    .await;
    let real = moderation_answers(&env, t, k.author).await;
    for ((name, st, body), (_, mst, mbody)) in real.into_iter().zip(missing) {
        assert_eq!((st, body), (mst, mbody), "{name} беседы {}", t.conv);
    }
    assert_eq!(
        sql(
            ctx,
            "SELECT COUNT(*) FROM im_messages WHERE conversation_id = ?1 \
             AND purged_at_utc IS NULL",
            vec![t.conv]
        )
        .await,
        2,
        "ничего не стёрто"
    );
    assert_eq!(
        sql(
            ctx,
            "SELECT deleted_at_utc IS NULL FROM im_messages WHERE id = ?1",
            vec![t.live]
        )
        .await,
        1,
        "живое сообщение не удалено"
    );
    assert_eq!(sql(ctx, JOURNAL, vec![]).await, before, "журнал не растёт");
    env.ctx.shutdown.cancel();
}

/// Фаза 56 (D-21, D-22, D-25): беседа заявки открывается расследованием по id и попадает
/// в журнал и в «Удалённые», но в списке «Беседы» её нет, а управление комнатами её не видит.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_reaches_request_by_id_only() {
    let env = env().await;
    let ctx = &env.ctx;
    let k = kind_targets(&env).await;
    mode(&env, &env.admin_cookie, true).await;

    let mut requests = 0;
    for name in ["chatmod_conversations_list", "chatmod_deleted_list"] {
        let (st, r) = post(ctx, name, &env.admin_cookie, json!({})).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        for row in r["rows"].as_array().expect("rows") {
            let id = row
                .get("conversationId")
                .unwrap_or(&row["id"])
                .as_i64()
                .expect("id");
            assert_ne!(id, k.announcement.conv, "{name}: {row}");
            if id == k.request.conv {
                assert_eq!(name, "chatmod_deleted_list", "{row}");
                let number = row["requestId"].as_i64().expect("номер заявки");
                assert_eq!(row["conversationTitle"], format!("Заявка №{number}"));
                requests += 1;
            }
        }
    }
    assert_eq!(requests, 1, "заявка только в «Удалённых» (D-25)");

    let before = sql(ctx, JOURNAL, vec![]).await;
    for (name, st, body) in moderation_answers(&env, k.request, k.author).await {
        let want = match name.as_str() {
            "chatmod_author_assign"
            | "chatmod_room_archive"
            | "chatmod_room_unarchive"
            | "chatmod_room_open_to_all" => StatusCode::NOT_FOUND,
            _ => StatusCode::OK,
        };
        assert_eq!(st, want, "{name}: {body}");
    }
    assert!(
        sql(ctx, JOURNAL, vec![]).await > before,
        "открытие заявки в журнале"
    );
    env.ctx.shutdown.cancel();
}
