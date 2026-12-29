//! Одноразовый стенд «Модерации чата» для остановки D-20 (фаза 52, план 30).
//!
//! Поднимает НАСТОЯЩИЙ `build_router` со встроенным `ui/dist` на 127.0.0.1 (HTTPS,
//! самоподписанный сертификат) и заполняет временную БД ВЫМЫШЛЕННЫМИ данными под
//! 12 пунктов UI-SPEC §11. Срок бездействия режима расследования сокращён до 90 с
//! только здесь: через `#[doc(hidden)]` конструктор `ImModerationService::new_with_idle_secs`
//! и `AppCtx::with_chatmod`; в продакшен-путях, конфиге и окружении срок не читается.
//!
//! Пароли случайные, одноразовые, печатаются ТОЛЬКО в stdout.
//!
//! Запуск (не входит в обычный прогон, `#[ignore]`):
//! `pnpm --dir ui build && TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 \
//!  cargo test -p trackly-app --test stand_moderation -- --ignored --nocapture`
//! Переменные: STAND_PORT (18490), STAND_HOLD_FILE (флаг; удалить файл = остановка),
//! STAND_MAX_SECS (3600).

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::server::{start_server_on_addr, tls};
use trackly_app::services::attachment_service::ParentRef;
use trackly_app::services::im_moderation_service::ImModerationService;
use trackly_app::services::im_publish::ImPublisher;
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::ParentKind;
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::im_moderation_sqlite::{NewModLogEntry, SqliteImModerationRepository};

mod attachments_support;
mod im_support;
use im_support::http::post;
use im_support::{cookie, ident, remove_member, seed_user_with};

/// Срок бездействия режима на стенде, секунд (D-01, пункт 11).
const STAND_IDLE_SECS: i64 = 90;

fn random_password(tag: u8) -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u8(tag);
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
    );
    format!("Aa1-{:016x}", h.finish())
}

async fn make_user(ctx: &AppCtx, login: &str, full: &str, role: &str, pwd: &str) -> i64 {
    ctx.auth
        .create_user(
            trackly_app::dto::auth::UserNew {
                login: login.to_string(),
                full_name: full.to_string(),
                password: pwd.to_string(),
                role: role.to_string(),
                email: None,
            },
            &Identity::trusted_admin(),
        )
        .await
        .expect("create user");
    let login = login.to_string();
    ctx.writer
        .execute(move |conn| {
            conn.query_row("SELECT id FROM users WHERE login = ?1", [&login], |r| {
                r.get::<_, i64>(0)
            })
            .map_err(map_rusqlite)
        })
        .await
        .expect("user id")
}

async fn ok(ctx: &AppCtx, name: &str, ck: &str, body: Value) -> Value {
    let (st, r) = post(ctx, name, ck, body).await;
    assert!(st.is_success(), "{name}: {st} {r}");
    r
}

fn text_doc(text: &str) -> String {
    json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "text", "text": text}]}
    ]}})
    .to_string()
}

fn image_doc(att: i64, text: &str) -> String {
    json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "text", "text": text}]},
        {"type": "image", "attrs": {"attachmentId": att}}
    ]}})
    .to_string()
}

async fn put_file(ctx: &AppCtx, who: &Identity, conv: i64, n: u32) -> i64 {
    let svc = &ctx.attachments;
    let parent = ParentRef {
        kind: ParentKind::ImDraft,
        id: conv,
    };
    svc.authorize_attach(who, parent).await.expect("authorize");
    let limit = svc.effective_limit().await.expect("limit");
    let mut staged = svc.begin_staging().expect("staging");
    let bytes = attachments_support::png_sized(40 + n, 30 + n);
    assert!(staged.write_chunk(&bytes, limit).is_ok(), "chunk");
    let out = svc
        .ingest(who, parent, "приложение-к-закупке.png", staged)
        .await
        .expect("ingest");
    out.attachment.expect("принят").id
}

struct Sender<'a> {
    ctx: &'a AppCtx,
    ck: String,
    who: Identity,
}

impl Sender<'_> {
    async fn text(&self, conv: i64, cid: &str, text: &str, reply: Option<i64>) -> i64 {
        let r = ok(
            self.ctx,
            "im_send",
            &self.ck,
            json!({"conversationId": conv, "clientMsgId": cid, "text": text, "replyToId": reply}),
        )
        .await;
        r["message"]["id"].as_i64().unwrap()
    }

    /// Сообщение с картинкой; возвращает (id сообщения, id вложения).
    async fn with_file(&self, conv: i64, cid: &str, text: &str, n: u32) -> (i64, i64) {
        let a = put_file(self.ctx, &self.who, conv, n).await;
        let r = ok(
            self.ctx,
            "im_send",
            &self.ck,
            json!({"conversationId": conv, "clientMsgId": cid, "doc": image_doc(a, text)}),
        )
        .await;
        (r["message"]["id"].as_i64().unwrap(), a)
    }

    async fn delete(&self, conv: i64, mid: i64) {
        ok(
            self.ctx,
            "im_delete",
            &self.ck,
            json!({"conversationId": conv, "messageId": mid}),
        )
        .await;
    }
}

async fn log_row(ctx: &AppCtx, e: NewModLogEntry) {
    ctx.writer
        .execute(move |conn| SqliteImModerationRepository.insert_on(conn, &e))
        .await
        .expect("log row");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "stand: запускать вручную -- --ignored"]
async fn stand_serves_moderation() {
    tls::ensure_crypto_provider();

    let dir = tempfile::TempDir::new().expect("tempdir");
    let paths = trackly_infra::Paths::resolve_for_exe_dir(dir.keep()).expect("paths");
    let config = trackly_infra::AppConfig::default();
    let log_guard = trackly_app::logging::init(&paths, &config).unwrap_or_else(|_| {
        let (_nb, guard) = tracing_appender::non_blocking(std::io::sink());
        guard
    });
    let ctx = AppCtx::build(paths, config, log_guard)
        .await
        .expect("AppCtx::build");

    // D-01: короткий срок только здесь, через pub #[doc(hidden)] конструктор.
    let svc = Arc::new(
        ImModerationService::new_with_idle_secs(
            ctx.writer.clone(),
            ctx.readers.clone(),
            ctx.chatmod.store.clone(),
            ctx.clock.clone(),
            STAND_IDLE_SECS,
        )
        .with_publisher(ImPublisher::new(
            ctx.im_hub.clone(),
            ctx.ws_broadcast.clone(),
        )),
    );
    let ctx = ctx.with_chatmod(svc);

    // --- люди (вымышленные) ---
    let (pw_admin, pw_petrov, pw_sidorova) =
        (random_password(1), random_password(2), random_password(3));
    let admin = make_user(&ctx, "stand_admin", "Иванов И.И.", "admin", &pw_admin).await;
    let petrov = make_user(&ctx, "stand_petrov", "Петров П.П.", "employee", &pw_petrov).await;
    let sidorova = make_user(
        &ctx,
        "stand_sidorova",
        "Сидорова А.В.",
        "employee",
        &pw_sidorova,
    )
    .await;
    let sidorov = seed_user_with(
        &ctx,
        "stand_sidorov",
        "Сидоров С.С.",
        "employee",
        false,
        false,
    )
    .await;
    let obraztsov = seed_user_with(
        &ctx,
        "stand_obraztsov",
        "Образцов О.О.",
        "employee",
        true,
        false,
    )
    .await;

    let ck_admin = cookie(&ctx, admin, Role::Admin).await;
    let petrov_s = Sender {
        ctx: &ctx,
        ck: cookie(&ctx, petrov, Role::Employee).await,
        who: ident(petrov, Role::Employee),
    };
    let sidorova_s = Sender {
        ctx: &ctx,
        ck: cookie(&ctx, sidorova, Role::Employee).await,
        who: ident(sidorova, Role::Employee),
    };
    let _ = sidorov; // отключённый сотрудник: виден в составе и поиске людей

    // --- диалог «Петров П.П. — Сидорова А.В.» ---
    let dlg = ok(
        &ctx,
        "im_open_dialog",
        &petrov_s.ck,
        json!({"peerUserId": sidorova}),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    let m1 = petrov_s
        .text(
            dlg,
            "s-d-01",
            "Добрый день, согласуйте закупку картриджей.",
            None,
        )
        .await;
    let m2 = sidorova_s
        .text(dlg, "s-d-02", "Добрый день, смотрю счёт.", Some(m1))
        .await;
    ok(
        &ctx,
        "im_react",
        &petrov_s.ck,
        json!({"conversationId": dlg, "messageId": m2, "emoji": "👍", "present": true}),
    )
    .await;
    ok(
        &ctx,
        "im_message_pin",
        &petrov_s.ck,
        json!({"conversationId": dlg, "messageId": m1}),
    )
    .await;
    // Изменённое сообщение: правка убрала вложение (пункт 8).
    let (edited, edited_att) = petrov_s
        .with_file(dlg, "s-d-03", "Счёт на оплату во вложении.", 1)
        .await;
    ok(
        &ctx,
        "im_edit",
        &petrov_s.ck,
        json!({"conversationId": dlg, "messageId": edited, "doc": text_doc("Счёт отправлю позже, вложение убрано.")}),
    )
    .await;
    // Удалённое автором с вложением; на него есть ответ-цитата (пункт 4).
    let (del_file, del_file_att) = petrov_s
        .with_file(
            dlg,
            "s-d-04",
            "Секретная закупочная фраза со скриншотом.",
            2,
        )
        .await;
    sidorova_s
        .text(
            dlg,
            "s-d-05",
            "Увидела, отвечаю на это сообщение.",
            Some(del_file),
        )
        .await;
    petrov_s.delete(dlg, del_file).await;
    // Удалённое автором без вложения.
    let del_plain = petrov_s
        .text(dlg, "s-d-06", "Это сообщение автор удалил сам.", None)
        .await;
    petrov_s.delete(dlg, del_plain).await;
    // Будет стёрто навсегда ради записи журнала (message_purge).
    let to_purge = sidorova_s
        .text(dlg, "s-d-07", "Сообщение для стирания навсегда.", None)
        .await;
    sidorova_s.delete(dlg, to_purge).await;
    // Кандидаты на удаление администратором: с файлом и без.
    let (adm_file, _) = sidorova_s
        .with_file(dlg, "s-d-08", "Файл, который удалит администратор.", 3)
        .await;
    let adm_plain = sidorova_s
        .text(
            dlg,
            "s-d-09",
            "Сообщение, которое удалит администратор.",
            None,
        )
        .await;
    // Живые сообщения «на показ» (пункты 7, 8): чтобы меню чужого сообщения было с чем работать.
    petrov_s
        .text(
            dlg,
            "s-d-10",
            "Живое сообщение, его можно удалить из чужой ленты.",
            None,
        )
        .await;

    // --- комнаты ---
    let procure = ok(
        &ctx,
        "im_room_create",
        &petrov_s.ck,
        json!({"title": "Закупки — согласование", "memberUserIds": [sidorova]}),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    petrov_s
        .text(
            procure,
            "s-r1-01",
            "Коллеги, начинаем согласование закупок.",
            None,
        )
        .await;
    sidorova_s.text(procure, "s-r1-02", "Принято.", None).await;

    let warehouse = ok(
        &ctx,
        "im_room_create",
        &petrov_s.ck,
        json!({"title": "Склад — смена", "memberUserIds": [sidorova]}),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    petrov_s
        .text(warehouse, "s-r2-01", "Смена закрыта, склад сдан.", None)
        .await;

    let supply = ok(
        &ctx,
        "im_room_create",
        &petrov_s.ck,
        json!({"title": "Отдел снабжения", "memberUserIds": [sidorova]}),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    petrov_s
        .text(supply, "s-r3-01", "Заявки отдела снабжения за месяц.", None)
        .await;

    let sync = ok(
        &ctx,
        "im_room_create",
        &ck_admin,
        json!({"title": "Планёрка", "memberUserIds": [petrov]}),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    petrov_s
        .text(sync, "s-r4-01", "Планёрка в понедельник в девять.", None)
        .await;

    let spare = ok(
        &ctx,
        "im_room_create",
        &petrov_s.ck,
        json!({"title": "Договоры — резерв", "memberUserIds": [sidorova]}),
    )
    .await["id"]
        .as_i64()
        .unwrap();

    // --- действия администратора (в режиме) ради записей журнала ---
    ok(
        &ctx,
        "chatmod_mode_set",
        &ck_admin,
        json!({"enabled": true}),
    )
    .await;
    for conv in [dlg, procure] {
        ok(
            &ctx,
            "chatmod_conversation_open",
            &ck_admin,
            json!({"conversationId": conv}),
        )
        .await;
    }
    ok(
        &ctx,
        "chatmod_revisions",
        &ck_admin,
        json!({"conversationId": dlg, "messageId": edited}),
    )
    .await;
    ok(
        &ctx,
        "chatmod_deleted_show",
        &ck_admin,
        json!({"conversationId": dlg, "messageId": del_plain}),
    )
    .await;
    ok(
        &ctx,
        "chatmod_message_delete",
        &ck_admin,
        json!({"conversationId": dlg, "messageId": adm_file}),
    )
    .await;
    ok(
        &ctx,
        "chatmod_message_delete",
        &ck_admin,
        json!({"conversationId": dlg, "messageId": adm_plain}),
    )
    .await;
    ok(
        &ctx,
        "chatmod_message_purge",
        &ck_admin,
        json!({"conversationId": dlg, "messageId": to_purge}),
    )
    .await;
    ok(
        &ctx,
        "chatmod_author_assign",
        &ck_admin,
        json!({"conversationId": spare, "authorUserId": obraztsov}),
    )
    .await;
    ok(
        &ctx,
        "chatmod_room_archive",
        &ck_admin,
        json!({"conversationId": spare}),
    )
    .await;
    ok(
        &ctx,
        "chatmod_room_unarchive",
        &ck_admin,
        json!({"conversationId": spare}),
    )
    .await;
    // Архив для пунктов 9–10: «Склад — смена» без активных участников (D-16: выбор Автора),
    // «Отдел снабжения» без действующего Автора, но с участниками (возврат сразу).
    ok(
        &ctx,
        "chatmod_room_archive",
        &ck_admin,
        json!({"conversationId": warehouse}),
    )
    .await;
    ok(
        &ctx,
        "chatmod_room_archive",
        &ck_admin,
        json!({"conversationId": supply}),
    )
    .await;
    ok(
        &ctx,
        "chatmod_mode_set",
        &ck_admin,
        json!({"enabled": false}),
    )
    .await;
    for u in [petrov, sidorova] {
        remove_member(&ctx, warehouse, u).await.expect("remove");
    }
    remove_member(&ctx, supply, petrov).await.expect("remove");

    // Записи журнала, которых нельзя получить через браузер: канал десктопа, скачивание
    // файла, остальные причины закрытия режима. Время раньше «сейчас».
    let now = ctx.clock.unix_seconds();
    let msg_created = now - 4000;
    let mk = |at: i64,
              via: &str,
              action: &str,
              conv: Option<i64>,
              mode: Option<&str>,
              d: Option<Value>| {
        NewModLogEntry {
            at_utc: at,
            actor_user_id: Some(admin),
            via: via.to_string(),
            action: action.to_string(),
            conversation_id: conv,
            mode_id: mode.map(str::to_string),
            detail_json: d,
        }
    };
    log_row(
        &ctx,
        mk(
            now - 86_400,
            "desktop",
            "mode_on",
            None,
            Some("stand-desktop-1"),
            None,
        ),
    )
    .await;
    log_row(
        &ctx,
        mk(
            now - 86_300,
            "desktop",
            "conv_open",
            Some(procure),
            Some("stand-desktop-1"),
            None,
        ),
    )
    .await;
    log_row(
        &ctx,
        mk(
            now - 86_250,
            "desktop",
            "file_download",
            Some(dlg),
            Some("stand-desktop-1"),
            Some(json!({
                "msg_created_at": msg_created,
                "msg_author_user_id": petrov,
                "attachment_id": del_file_att,
            })),
        ),
    )
    .await;
    log_row(
        &ctx,
        mk(
            now - 82_000,
            "desktop",
            "mode_off",
            None,
            Some("stand-desktop-1"),
            Some(json!({"reason": "restart"})),
        ),
    )
    .await;
    log_row(
        &ctx,
        mk(
            now - 50_000,
            "browser",
            "mode_on",
            None,
            Some("stand-browser-1"),
            None,
        ),
    )
    .await;
    log_row(
        &ctx,
        mk(
            now - 49_900,
            "browser",
            "file_download",
            Some(dlg),
            Some("stand-browser-1"),
            Some(json!({
                "msg_created_at": msg_created,
                "msg_author_user_id": petrov,
                "attachment_id": edited_att,
            })),
        ),
    )
    .await;
    log_row(
        &ctx,
        mk(
            now - 46_000,
            "browser",
            "mode_off",
            None,
            Some("stand-browser-1"),
            Some(json!({"reason": "timeout"})),
        ),
    )
    .await;
    log_row(
        &ctx,
        mk(
            now - 30_000,
            "browser",
            "mode_on",
            None,
            Some("stand-browser-2"),
            None,
        ),
    )
    .await;
    log_row(
        &ctx,
        mk(
            now - 29_000,
            "browser",
            "mode_off",
            None,
            Some("stand-browser-2"),
            Some(json!({"reason": "logout"})),
        ),
    )
    .await;

    // Сервис проверки срока: фоновый тик, как у супервизора, но каждые 5 с (только стенд).
    let sweeper = ctx.clone();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(5)) => {
                    let _ = sweeper.chatmod.sweep(sweeper.clock.unix_seconds()).await;
                }
                _ = sweeper.shutdown.cancelled() => break,
            }
        }
    });

    let session_store = RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone());
    let router = build_router(&ctx, session_store);

    let port: u16 = std::env::var("STAND_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(18490);
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let bundle = tls::generate_self_signed("127.0.0.1").expect("self-signed");
    let token = ctx.shutdown.child_token();
    let server = tokio::spawn(start_server_on_addr(
        router,
        addr,
        bundle.acceptor,
        token.clone(),
    ));

    let hold = std::env::var("STAND_HOLD_FILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("trackly-stand-moderation-hold"));
    std::fs::write(&hold, b"remove this file to stop the stand").expect("hold file");
    let max_secs: u64 = std::env::var("STAND_MAX_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3600);

    println!("STAND READY: https://127.0.0.1:{port}/  (idle режима: {STAND_IDLE_SECS} с)");
    println!("STAND LOGIN admin    : stand_admin / {pw_admin}  (Иванов И.И., администратор)");
    println!("STAND LOGIN employee : stand_petrov / {pw_petrov}  (Петров П.П.)");
    println!("STAND LOGIN employee : stand_sidorova / {pw_sidorova}  (Сидорова А.В.)");
    println!(
        "STAND IDS: dialog={dlg} room_procure={procure} room_warehouse_archived={warehouse} \
         room_supply_archived={supply} room_planning={sync} room_spare={spare} \
         deleted_with_file={del_file} deleted_plain={del_plain} edited_no_file={edited}"
    );
    println!("STAND HOLD FILE: {}", hold.display());

    let started = Instant::now();
    while hold.exists() && started.elapsed() < Duration::from_secs(max_secs) {
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    let _ = std::fs::remove_file(&hold);
    token.cancel();
    ctx.shutdown.cancel();
    let _ = tokio::time::timeout(Duration::from_secs(10), server).await;
    println!("STAND STOPPED");
}
