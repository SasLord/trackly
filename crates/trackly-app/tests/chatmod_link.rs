//! Канал Link в модерации чата через настоящий роутер (Фаза 52-42, ADM-03..05; D-25):
//! ключ режима берётся только из серверного сеанса, отметка запуска, `canModerate`,
//! закрытие прежних режимов, файлы чужих бесед. Все имена вымышленные.

use std::time::Duration;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;
use tower_sessions::session::Id;
use tower_sessions::SessionStore;

use trackly_app::context::AppCtx;
use trackly_app::dto::auth::UserNew;
use trackly_app::dto::chat_moderation::CHATMOD_ROUTES;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::attachment_service::ParentRef;
use trackly_app::services::im_moderation_service::ModKey;
use trackly_app::services::link_service::DeviceMeta;
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::ParentKind;

mod attachments_support;
mod chatmod_support;
mod im_support;
use chatmod_support::*;
use im_support::http::app;
use im_support::{cookie, ident};

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

const PASSWORD: &str = "correct-horse-battery";
/// Имя заголовка - часть контракта с клиентом Link, поэтому записано литералом.
const INSTANCE: &str = "x-trackly-link-instance";
const DEVICE: &str = "11111111-1111-4111-8111-111111111111";

struct Resp {
    status: StatusCode,
    content_type: String,
    cookie: Option<String>,
    bytes: Vec<u8>,
    json: Value,
}

async fn call(
    ctx: &AppCtx,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> Resp {
    let mut b = Request::builder().method(method).uri(uri);
    if body.is_some() {
        b = b.header(header::CONTENT_TYPE, "application/json");
    }
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    let mut req = b
        .body(Body::from(body.map(|v| v.to_string()).unwrap_or_default()))
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo::<std::net::SocketAddr>(
            "192.0.2.55:4000".parse().unwrap(),
        ));
    // Новый роутер на каждый запрос: корзины rate limit входа пустые.
    let res = app(ctx).oneshot(req).await.unwrap();
    let status = res.status();
    let head = |name: header::HeaderName| {
        res.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    let content_type = head(header::CONTENT_TYPE).unwrap_or_default();
    let cookie = head(header::SET_COOKIE).and_then(|v| v.split(';').next().map(str::to_string));
    let bytes = axum::body::to_bytes(res.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap()
        .to_vec();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Resp {
        status,
        content_type,
        cookie,
        bytes,
        json,
    }
}

async fn api(ctx: &AppCtx, name: &str, ck: &str, body: Value) -> Resp {
    let r = call(
        ctx,
        "POST",
        &format!("/api/v1/{name}"),
        Some(ck),
        &[],
        Some(body),
    )
    .await;
    assert!(
        !r.content_type.contains("text/html"),
        "{name}: ответил spa_fallback, а не маршрут"
    );
    r
}

struct Link {
    w: World,
    secret: String,
}

struct Login {
    cookie: String,
    token: String,
    json: Value,
}

impl Link {
    async fn new() -> Self {
        let w = world().await;
        let issued = w
            .ctx
            .link
            .create_invite("trackly.example.local", 8443, [7u8; 32], 3600, w.admin)
            .await
            .unwrap();
        let decoded = link_proto::InviteCode::decode(&issued.code).unwrap();
        let invite = {
            use base64::engine::general_purpose::URL_SAFE_NO_PAD;
            use base64::Engine;
            URL_SAFE_NO_PAD.encode(decoded.secret)
        };
        let secret = w
            .ctx
            .link
            .enroll(
                &invite,
                DeviceMeta {
                    device_id: DEVICE.to_string(),
                    hostname: "PC-EXAMPLE-01".into(),
                    os: "windows".into(),
                    arch: "x86_64".into(),
                    client_version: "1.0.0".into(),
                    ip: None,
                },
            )
            .await
            .unwrap();
        Link { w, secret }
    }

    fn ctx(&self) -> &AppCtx {
        &self.w.ctx
    }

    async fn user(&self, login: &str, name: &str, role: &str) -> i64 {
        self.ctx()
            .auth
            .create_user(
                UserNew {
                    login: login.to_string(),
                    full_name: name.to_string(),
                    password: PASSWORD.to_string(),
                    role: role.to_string(),
                    email: None,
                },
                &Identity::trusted_admin(),
            )
            .await
            .unwrap()
            .id
    }

    /// Вход паролем с клиента Link: `run` - отметка запуска, `ck` - прежний cookie.
    async fn login(&self, login: &str, run: &str, ck: Option<&str>) -> Login {
        let r = call(
            self.ctx(),
            "POST",
            "/api/v1/link_auth_login",
            ck,
            &[
                ("x-link-device", DEVICE),
                ("x-link-secret", &self.secret),
                (INSTANCE, run),
            ],
            Some(json!({ "login": login, "password": PASSWORD })),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.json);
        Login {
            cookie: r.cookie.expect("cookie"),
            token: r.json["deviceToken"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            json: r.json,
        }
    }

    fn registry_has(&self, run: &str, user_id: i64) -> bool {
        self.ctx()
            .chatmod
            .registry
            .get(&ModKey::Link {
                device_id: DEVICE.to_string(),
                instance: run.to_string(),
                user_id,
            })
            .is_some()
    }
}

async fn enable(ctx: &AppCtx, ck: &str) -> Value {
    let r = api(ctx, "chatmod_mode_set", ck, json!({ "enabled": true })).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(r.json["active"], json!(true), "{}", r.json);
    r.json
}

async fn active(ctx: &AppCtx, ck: &str) -> bool {
    let r = api(ctx, "chatmod_mode_get", ck, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    r.json["active"].as_bool().expect("active")
}

/// Вторые строки записей `mode_off`, старые первыми.
async fn off_reasons(ctx: &AppCtx, admin_ck: &str) -> Vec<String> {
    let r = api(ctx, "chatmod_log_list", admin_ck, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let mut v: Vec<String> = r.json["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .filter(|row| row["action"] == json!("mode_off"))
        .map(|row| row["secondLine"].as_str().unwrap_or_default().to_string())
        .collect();
    v.reverse();
    v
}

async fn attach(w: &World) -> (i64, i64) {
    let who = ident(w.author, Role::Employee);
    let svc = &w.ctx.attachments;
    let parent = ParentRef {
        kind: ParentKind::ImDraft,
        id: w.conv,
    };
    svc.authorize_attach(&who, parent).await.expect("authorize");
    let limit = svc.effective_limit().await.expect("limit");
    let mut staged = svc.begin_staging().expect("staging");
    let bytes = attachments_support::png_sized(40, 30);
    assert!(staged.write_chunk(&bytes, limit).is_ok(), "chunk");
    let att = svc
        .ingest(&who, parent, "схема.png", staged)
        .await
        .expect("ingest")
        .attachment
        .expect("принят")
        .id;
    let doc = json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "text", "text": "с файлом"}]},
        {"type": "image", "attrs": {"attachmentId": att}}
    ]}});
    let r = api(
        &w.ctx,
        "im_send",
        &w.ck_author,
        json!({ "conversationId": w.conv, "clientMsgId": "link-0001", "doc": doc.to_string() }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    (att, r.json["message"]["id"].as_i64().expect("id"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_link_admin_reads_files_purges_and_log_is_signed_link() {
    timed!(async {
        let f = Link::new().await;
        let admin = f.user("lk_admin", "Образцов О.О.", "admin").await;
        let (att, mid) = attach(&f.w).await;
        let l = f.login("lk_admin", "run-1", None).await;
        assert_eq!(l.json["user"]["canModerate"], json!(true), "{}", l.json);
        let ctx = f.ctx();
        let file = format!("/api/v1/attachments/{att}/file");

        let denied = call(ctx, "GET", &file, Some(&l.cookie), &[], None).await;
        assert_eq!(denied.status, StatusCode::FORBIDDEN, "без режима");

        let on = enable(ctx, &l.cookie).await;
        assert_eq!(on["via"], json!("link"), "{on}");
        assert!(f.registry_has("run-1", admin), "ключ Link из сеанса");

        let conv = json!({ "conversationId": f.w.conv });
        let opened = api(ctx, "chatmod_conversation_open", &l.cookie, conv).await;
        assert_eq!(opened.status, StatusCode::OK, "{}", opened.json);
        let got = call(ctx, "GET", &file, Some(&l.cookie), &[], None).await;
        assert_eq!(got.status, StatusCode::OK, "файл чужой беседы в режиме");
        assert!(!got.content_type.contains("text/html") && !got.bytes.is_empty());

        author_delete(&f.w, f.w.conv, mid).await;
        let purged = api(
            ctx,
            "chatmod_message_purge",
            &l.cookie,
            json!({ "conversationId": f.w.conv, "messageId": mid }),
        )
        .await;
        assert_eq!(purged.status, StatusCode::OK, "{}", purged.json);

        let log = api(ctx, "chatmod_log_list", &l.cookie, json!({})).await;
        let rows = log.json["rows"].as_array().expect("rows");
        assert!(rows.len() >= 3, "{}", log.json);
        for row in rows {
            assert_eq!(row["via"], json!("link"), "{row}");
            assert_eq!(row["actorLabel"], json!("Образцов О.О. (Link)"), "{row}");
        }
    })
}

/// Ни тело, ни заголовки запроса не выбирают пользователя, устройство или запуск.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_link_key_comes_only_from_the_server_session() {
    timed!(async {
        let f = Link::new().await;
        let admin = f.user("lk_admin", "Образцов О.О.", "admin").await;
        let l = f.login("lk_admin", "run-1", None).await;
        let ctx = f.ctx();

        let forged = call(
            ctx,
            "POST",
            "/api/v1/chatmod_mode_set",
            Some(&l.cookie),
            &[],
            Some(json!({ "enabled": true, "userId": f.w.admin })),
        )
        .await;
        assert!(forged.status.is_client_error(), "{}", forged.status);
        assert_eq!(log_count(&f.w).await, 0);

        let r = call(
            ctx,
            "POST",
            "/api/v1/chatmod_mode_set",
            Some(&l.cookie),
            &[
                (INSTANCE, "run-чужой"),
                ("x-link-device", "22222222-2222-4222-8222-222222222222"),
            ],
            Some(json!({ "enabled": true })),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.json);
        assert!(
            f.registry_has("run-1", admin),
            "пользователь и запуск из сеанса"
        );
        assert!(!f.registry_has("run-1", f.w.admin));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_link_mode_is_isolated_from_the_browser_session_both_ways() {
    timed!(async {
        let f = Link::new().await;
        let admin = f.user("lk_admin", "Образцов О.О.", "admin").await;
        let l = f.login("lk_admin", "run-1", None).await;
        let ctx = f.ctx();
        let browser = cookie(ctx, admin, Role::Admin).await;
        let conv = json!({ "conversationId": f.w.conv });

        enable(ctx, &l.cookie).await;
        assert!(!active(ctx, &browser).await, "браузер не видит режим Link");
        let r = api(ctx, "chatmod_history", &browser, conv.clone()).await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.json);

        let off = json!({ "enabled": false });
        api(ctx, "chatmod_mode_set", &l.cookie, off).await;
        enable(ctx, &browser).await;
        assert!(
            !active(ctx, &l.cookie).await,
            "Link не видит режим браузера"
        );
        let r = api(ctx, "chatmod_history", &l.cookie, conv).await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.json);
    })
}

fn body_for(route: &str, conv: i64, user: i64) -> Value {
    match route {
        "chatmod_mode_get"
        | "chatmod_log_list"
        | "chatmod_deleted_list"
        | "chatmod_conversations_list"
        | "chatmod_requests_list"
        | "chatmod_rooms_list" => json!({}),
        "chatmod_mode_set" => json!({ "enabled": true }),
        "chatmod_deleted_show"
        | "chatmod_message_purge"
        | "chatmod_message_delete"
        | "chatmod_message_info"
        | "chatmod_revisions" => json!({ "conversationId": conv, "messageId": 1 }),
        "chatmod_conversation_open"
        | "chatmod_history"
        | "chatmod_room_archive"
        | "chatmod_room_open_to_all"
        | "chatmod_room_unarchive" => json!({ "conversationId": conv }),
        "chatmod_file_download_log" => {
            json!({ "conversationId": conv, "messageId": 1, "attachmentId": 1 })
        }
        "chatmod_people_search" => json!({ "conversationId": conv, "query": "Пе" }),
        "chatmod_author_assign" => json!({ "conversationId": conv, "authorUserId": user }),
        other => panic!("новый маршрут без тела в тесте: {other}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_link_manager_and_employee_get_403_on_every_route() {
    timed!(async {
        let f = Link::new().await;
        f.user("lk_mgr", "Петров П.П.", "manager").await;
        f.user("lk_emp", "Сидорова А.В.", "employee").await;
        for login in ["lk_mgr", "lk_emp"] {
            let l = f.login(login, "run-1", None).await;
            assert_eq!(l.json["user"]["canModerate"], json!(false), "{}", l.json);
            for route in CHATMOD_ROUTES {
                let body = body_for(route, f.w.conv, f.w.peer);
                let r = api(f.ctx(), route, &l.cookie, body).await;
                assert_eq!(
                    r.status,
                    StatusCode::FORBIDDEN,
                    "{login} {route}: {}",
                    r.json
                );
            }
        }
        assert_eq!(log_count(&f.w).await, 0, "отказы в журнал не пишутся");
    })
}

/// Маршруты Trackly, которых в Link нет: заявки там появятся не раньше Фазы 57 (DSN-15).
const TRACKLY_ONLY: [&str; 1] = ["chatmod_requests_list"];

/// Список прокси Link - все серверные маршруты, кроме `TRACKLY_ONLY`.
#[test]
fn chatmod_link_proxy_omits_only_the_trackly_routes() {
    let proxy = include_str!("../../link-app/src/api_proxy.rs");
    let list = proxy
        .split_once("pub const CHATMOD_ALLOWED")
        .and_then(|(_, rest)| rest.split_once("= &["))
        .and_then(|(_, rest)| rest.split_once("];"))
        .expect("в прокси нет CHATMOD_ALLOWED")
        .0;
    let mut allowed: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
    let mut expected: Vec<&str> = CHATMOD_ROUTES
        .into_iter()
        .filter(|r| !TRACKLY_ONLY.contains(r))
        .collect();
    assert_eq!(expected.len(), CHATMOD_ROUTES.len() - TRACKLY_ONLY.len());
    allowed.sort_unstable();
    expected.sort_unstable();
    assert_eq!(allowed, expected);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_link_new_run_and_logout_close_the_mode_with_their_reasons() {
    timed!(async {
        let f = Link::new().await;
        let admin = f.user("lk_admin", "Образцов О.О.", "admin").await;
        let ctx = f.ctx();
        let first = f.login("lk_admin", "run-1", None).await;
        enable(ctx, &first.cookie).await;

        // Тот же запуск и пользователь (без cookie) режим не закрывает.
        let same = f.login("lk_admin", "run-1", None).await;
        assert!(active(ctx, &same.cookie).await);

        let second = f.login("lk_admin", "run-2", None).await;
        assert!(!f.registry_has("run-1", admin));
        let reasons = off_reasons(ctx, &second.cookie).await;
        assert_eq!(reasons.len(), 1, "{reasons:?}");
        assert!(reasons[0].contains("Link был закрыт"), "{reasons:?}");

        enable(ctx, &second.cookie).await;
        let out = call(
            ctx,
            "POST",
            "/api/v1/link_logout",
            Some(&second.cookie),
            &[],
            None,
        )
        .await;
        assert_eq!(out.status, StatusCode::OK, "{}", out.json);
        assert!(!f.registry_has("run-2", admin));
        let reader = cookie(ctx, admin, Role::Admin).await;
        let reasons = off_reasons(ctx, &reader).await;
        assert_eq!(reasons.len(), 2, "{reasons:?}");
        assert!(
            reasons[1].contains("выход из учётной записи"),
            "{reasons:?}"
        );
    })
}

/// Переподключение Link: вход и возобновление того же запуска приходят с прежним cookie.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_link_relogin_with_the_same_cookie_keeps_the_mode() {
    timed!(async {
        let f = Link::new().await;
        f.user("lk_admin", "Образцов О.О.", "admin").await;
        let ctx = f.ctx();
        let store = RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone());
        let id = |ck: &str| -> Id { ck.trim_start_matches("id=").parse().expect("session id") };
        let first = f.login("lk_admin", "run-1", None).await;
        enable(ctx, &first.cookie).await;

        assert!(store.load(&id(&first.cookie)).await.unwrap().is_some());
        let again = f.login("lk_admin", "run-1", Some(&first.cookie)).await;
        assert!(
            store.load(&id(&first.cookie)).await.unwrap().is_none(),
            "прежний сеанс был передан серверу и сброшен"
        );
        assert_ne!(again.cookie, first.cookie);
        assert!(
            active(ctx, &again.cookie).await,
            "режим пережил повторный вход"
        );

        let resumed = call(
            ctx,
            "POST",
            "/api/v1/link_resume",
            Some(&again.cookie),
            &[
                ("x-link-device", DEVICE),
                ("x-link-secret", &f.secret),
                (INSTANCE, "run-1"),
            ],
            Some(json!({ "deviceToken": again.token })),
        )
        .await;
        assert_eq!(resumed.status, StatusCode::OK, "{}", resumed.json);
        assert_eq!(resumed.json["user"]["canModerate"], json!(true));
        let ck = resumed.cookie.expect("cookie");
        assert!(store.load(&id(&again.cookie)).await.unwrap().is_none());
        assert!(active(ctx, &ck).await, "режим пережил возобновление");
        assert!(log_rows(&f.w, "mode_off").await.is_empty());

        // Другой пользователь с тем же cookie режим прежнего закрывает «выходом».
        f.user("lk_admin2", "Сидоров С.С.", "admin").await;
        let other = f.login("lk_admin2", "run-1", Some(&ck)).await;
        assert!(!active(ctx, &other.cookie).await);
        let reasons = off_reasons(ctx, &other.cookie).await;
        assert_eq!(reasons.len(), 1, "{reasons:?}");
        assert!(
            reasons[0].contains("выход из учётной записи"),
            "{reasons:?}"
        );
    })
}

/// Браузерный вход с подложенным заголовком и мусорный заголовок клиента Link.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_link_header_neither_selects_the_channel_nor_accepts_garbage() {
    timed!(async {
        let f = Link::new().await;
        let admin = f.user("lk_admin", "Образцов О.О.", "admin").await;
        let ctx = f.ctx();
        let r = call(
            ctx,
            "POST",
            "/api/v1/auth_login",
            None,
            &[(INSTANCE, "run-1")],
            Some(
                json!({ "req": { "login": "lk_admin", "password": PASSWORD, "remember": false } }),
            ),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.json);
        let browser = r.cookie.expect("cookie");
        let on = enable(ctx, &browser).await;
        assert_eq!(on["via"], json!("browser"), "{on}");

        let long = "a".repeat(65);
        let l = f.login("lk_admin", &long, None).await;
        enable(ctx, &l.cookie).await;
        assert!(f.registry_has("", admin), "длинный заголовок отброшен");
        assert!(!f.registry_has(&long, admin));
    })
}
