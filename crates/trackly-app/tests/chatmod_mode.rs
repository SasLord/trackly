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

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, create_conversation, seed_user};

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
    assert_eq!(acts(&log(&env, g("rooms")).await).len(), 2);
    assert_eq!(acts(&log(&env, g("all")).await).len(), 10);
    let (st, _) = post(ctx, "chatmod_log_list", &env.admin_cookie, g("nope")).await;
    assert!(st.is_client_error(), "неизвестная группа");

    // «Кто».
    assert_eq!(
        acts(&log(&env, json!({ "actorUserId": a })).await).len(),
        10
    );
    assert_eq!(
        acts(&log(&env, json!({ "actorUserId": petrov })).await).len(),
        0
    );

    // «Беседа»: по названию комнаты, по ФИО участника диалога; не по текстам.
    let by_room = log(&env, json!({ "conversationQuery": "образцовая" })).await;
    assert_eq!(acts(&by_room).len(), 5);
    let titles: Vec<&str> = by_room["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["conversationTitle"].as_str().unwrap())
        .collect();
    assert!(titles.iter().all(|t| *t == "Образцовая комната"));
    let by_person = log(&env, json!({ "conversationQuery": "СИДОРОВ" })).await;
    assert_eq!(acts(&by_person).len(), 8, "комната и диалог с Сидоровым");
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
