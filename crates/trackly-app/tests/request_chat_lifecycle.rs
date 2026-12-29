//! Беседа живёт вместе с заявкой (Фаза 56-14, D-17, D-20): появляется в транзакции
//! создания, а закрытие или удаление стирает черновики всех пользователей с их файлами.
//! Каждый путь закрытия - отдельный тест через настоящую операцию сервиса. Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_app::dto::auth::LoginRequest;
use trackly_app::dto::printer::{RequestChatScope, WsEvent};
use trackly_app::dto::repair::{
    RepairCancelDto, RepairCompleteDto, RepairCreateDto, RepairMergeDto, RepairMoveChoiceDto,
    RepairReceiveDto, RepairRejectDto, RepairSendDto,
};
use trackly_app::dto::request::{RequestCreateDto, RequestDto, RequestTransitionPayload};
use trackly_app::services::attachment_service::ParentRef;
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::ParentKind;
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::request_chat;

mod attachments_support;
mod chat_support;
#[path = "entities_support/fixture.rs"]
#[allow(dead_code)]
mod fixture;
mod im_support;
mod request_chat_support;
use chat_support::{ident, upload};
use fixture::{collect_events, drain, seed_device, seed_place};
use im_support::http::post;
use im_support::{build_ctx, seed_user};
use request_chat_support::{send, unmigrate, world, World};

const SENT_AT: i64 = 1_700_000_000;

fn number(ctx: &AppCtx, sql: &str) -> i64 {
    ctx.readers
        .acquire()
        .query_row(sql, [], |r| r.get(0))
        .expect("число")
}

async fn exec(ctx: &AppCtx, sql: &'static str) {
    ctx.writer
        .execute(move |conn| conn.execute_batch(sql).map_err(map_rusqlite))
        .await
        .expect("sql");
}

/// Беседа заявки; `None` - её нет. Заодно проверяет, что она не больше чем одна.
fn conv_of(ctx: &AppCtx, request: i64) -> Option<i64> {
    let n = number(
        ctx,
        &format!("SELECT COUNT(*) FROM im_conversations WHERE request_id = {request}"),
    );
    assert!(n <= 1, "у заявки {n} бесед");
    request_chat::conversation_id_on(&ctx.readers.acquire(), request).expect("беседа")
}

fn free_form(cid: Option<&str>) -> RequestCreateDto {
    RequestCreateDto {
        request_type: "free_form".into(),
        printer_device_id: None,
        cartridge_model_id: None,
        category_id: None,
        description: Some("Не работает сканер".into()),
        client_request_id: cid.map(str::to_string),
    }
}

fn author(w: &World) -> Identity {
    ident(w.author.id, Role::Employee)
}

fn manager(w: &World) -> Identity {
    ident(w.manager.id, Role::Manager)
}

async fn new_free_form(w: &World) -> RequestDto {
    let r = w.ctx.requests.create(free_form(None), &author(w)).await;
    r.expect("создание")
}

/// Ремонтная заявка автора; роль специалиста снимает проверку области устройств.
async fn new_repair(w: &World, device_id: Option<i64>) -> RequestDto {
    let dto = RepairCreateDto {
        device_id,
        description: "Не включается".into(),
    };
    let r = w
        .ctx
        .repairs
        .create(dto, &ident(w.author.id, Role::Manager))
        .await;
    r.expect("создание ремонта").request
}

async fn accept(w: &World, r: &RequestDto, choice: RepairMoveChoiceDto) -> i64 {
    let done = w
        .ctx
        .repairs
        .accept(r.id, r.version, choice, &manager(w))
        .await;
    done.expect("принятие").request.version
}

async fn device(w: &World) -> i64 {
    let room = seed_place(&w.ctx, "Кабинет 12").await;
    seed_device(&w.ctx, 1, "ПК-00014", "INV-14", Some(room), None).await
}

async fn put_draft(w: &World, ck: &str, conv: i64) -> StatusCode {
    let body = json!({ "conversationId": conv, "body": "недописанное" });
    post(&w.ctx, "im_draft_put", ck, body).await.0
}

/// Черновики автора (с файлом) и Менеджера.
async fn seed_drafts(w: &World, conv: i64) {
    for p in [&w.author, &w.manager] {
        assert_eq!(put_draft(w, &p.ck, conv).await, StatusCode::OK);
    }
    let parent = ParentRef {
        kind: ParentKind::ImDraft,
        id: conv,
    };
    let png = attachments_support::png_sized(8, 9);
    let up = upload(&w.ctx, &author(w), parent, "фото.png", &png).await;
    assert!(up.expect("загрузка").attachment.is_some());
    assert_eq!(drafts(w, conv), (2, 1), "подготовка");
}

/// (черновики, файлы черновиков) беседы.
fn drafts(w: &World, conv: i64) -> (i64, i64) {
    (
        number(
            &w.ctx,
            &format!("SELECT COUNT(*) FROM im_drafts WHERE conversation_id = {conv}"),
        ),
        number(
            &w.ctx,
            &format!(
                "SELECT COUNT(*) FROM attachments WHERE parent_kind = 'im_draft' AND parent_id = {conv}"
            ),
        ),
    )
}

type Events = tokio::sync::broadcast::Receiver<WsEvent>;

/// Черновики в закрываемой заявке и, для сравнения, в открытой `w.request`.
async fn before(w: &World, request: i64) -> (i64, Events) {
    let conv = conv_of(&w.ctx, request).expect("беседа создана вместе с заявкой");
    seed_drafts(w, conv).await;
    seed_drafts(w, w.conv).await;
    let mut rx = w.ctx.ws_broadcast.subscribe();
    drain(&mut rx);
    (conv, rx)
}

/// Чьи черновики объявлены стёртыми, по возрастанию id.
fn cleared_for(rx: &mut Events, request: i64, conv: i64) -> Vec<i64> {
    let mut out = Vec::new();
    for e in collect_events(rx) {
        if let WsEvent::RequestChatState {
            request_id,
            conversation_id,
            scope: RequestChatScope::Draft,
            user_id,
            ..
        } = e
        {
            assert_eq!((request_id, conversation_id), (request, conv));
            out.push(user_id.expect("черновик всегда чей-то"));
        }
    }
    out.sort_unstable();
    out
}

/// Общие требования ко всем путям; `denied` - ответ на запись в чат после закрытия.
async fn after(w: &World, request: i64, conv: i64, mut rx: Events, denied: StatusCode) {
    assert_eq!(drafts(w, conv), (0, 0), "черновики закрытой заявки");
    assert_eq!(drafts(w, w.conv), (2, 1), "черновики другой заявки");
    let mut owners = vec![w.author.id, w.manager.id];
    owners.sort_unstable();
    assert_eq!(cleared_for(&mut rx, request, conv), owners, "сигналы");
    for (i, p) in [&w.author, &w.manager].into_iter().enumerate() {
        let (st, r) = send(&w.ctx, &p.ck, conv, &format!("late-{i:04}"), "поздно").await;
        assert_eq!(st, denied, "im_send: {r}");
        // Второй ПК не вернёт черновик автосохранением.
        assert_eq!(put_draft(w, &p.ck, conv).await, denied, "im_draft_put");
    }
    assert_eq!(drafts(w, conv), (0, 0), "черновик не вернулся");
    assert_eq!(
        number(
            &w.ctx,
            &format!("SELECT COUNT(*) FROM im_messages WHERE conversation_id = {conv}")
        ),
        0,
        "сообщений нет"
    );
    w.ctx.shutdown.cancel();
}

async fn closed(w: &World, request: i64, conv: i64, rx: Events, status: &str) {
    let real: String = w
        .ctx
        .readers
        .acquire()
        .query_row(
            "SELECT status FROM requests WHERE id = ?1",
            [request],
            |r| r.get(0),
        )
        .expect("статус");
    assert_eq!(real, status);
    after(w, request, conv, rx, StatusCode::FORBIDDEN).await;
}

// ------------------------------------------------------------------ закрытие

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn completing_a_request_clears_drafts() {
    let w = world().await;
    let r = new_free_form(&w).await;
    let (conv, mut rx) = before(&w, r.id).await;
    let accept = RequestTransitionPayload::Accept {
        request_id: r.id,
        version: r.version,
        assigned_to_user_id: None,
    };
    let taken = w.ctx.requests.transition(accept, &manager(&w)).await;
    // Принятие заявку не закрывает: черновики на месте.
    assert_eq!(drafts(&w, conv), (2, 1), "после принятия");
    assert_eq!(cleared_for(&mut rx, r.id, conv), Vec::<i64>::new());
    let done = RequestTransitionPayload::Complete {
        request_id: r.id,
        version: taken.expect("принятие").version,
        notes: None,
        linked_cartridge_id: None,
    };
    let done = w.ctx.requests.transition(done, &manager(&w)).await;
    done.expect("выполнение");
    closed(&w, r.id, conv, rx, "completed").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rejecting_a_request_clears_drafts() {
    let w = world().await;
    let r = new_free_form(&w).await;
    let (conv, rx) = before(&w, r.id).await;
    let reject = RequestTransitionPayload::Reject {
        request_id: r.id,
        version: r.version,
        notes: Some("Дубль".into()),
    };
    let done = w.ctx.requests.transition(reject, &manager(&w)).await;
    done.expect("отклонение");
    closed(&w, r.id, conv, rx, "rejected").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cancelling_own_request_clears_drafts() {
    let w = world().await;
    let r = new_free_form(&w).await;
    let (conv, rx) = before(&w, r.id).await;
    let done = w.ctx.requests.cancel(r.id, r.version, &author(&w)).await;
    done.expect("отмена");
    closed(&w, r.id, conv, rx, "cancelled").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn completing_a_repair_clears_drafts() {
    let w = world().await;
    let r = new_repair(&w, None).await;
    let version = accept(&w, &r, RepairMoveChoiceDto::Stay).await;
    let (conv, rx) = before(&w, r.id).await;
    let dto = RepairCompleteDto {
        request_id: r.id,
        version,
        place_id: None,
        notes: None,
    };
    let done = w.ctx.repairs.complete(dto, &manager(&w)).await;
    done.expect("выполнение ремонта");
    closed(&w, r.id, conv, rx, "completed").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cancelling_a_repair_clears_drafts() {
    let w = world().await;
    let dev = device(&w).await;
    let r = new_repair(&w, Some(dev)).await;
    let place_id = seed_place(&w.ctx, "Склад А").await;
    let version = accept(&w, &r, RepairMoveChoiceDto::Move { place_id }).await;
    let (conv, rx) = before(&w, r.id).await;
    let dto = RepairCancelDto {
        request_id: r.id,
        version,
    };
    let done = w.ctx.repairs.cancel_repair(dto, &manager(&w)).await;
    done.expect("отмена ремонта");
    closed(&w, r.id, conv, rx, "cancelled").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rejecting_a_repair_clears_drafts() {
    let w = world().await;
    let r = new_repair(&w, None).await;
    let (conv, rx) = before(&w, r.id).await;
    let dto = RepairRejectDto {
        request_id: r.id,
        version: r.version,
        notes: None,
    };
    let done = w.ctx.repairs.reject(dto, &manager(&w)).await;
    done.expect("отклонение ремонта");
    closed(&w, r.id, conv, rx, "rejected").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cancelling_own_repair_clears_drafts() {
    let w = world().await;
    let r = new_repair(&w, None).await;
    let (conv, rx) = before(&w, r.id).await;
    let dto = RepairCancelDto {
        request_id: r.id,
        version: r.version,
    };
    let done = w.ctx.repairs.cancel_by_author(dto, &author(&w)).await;
    done.expect("отмена автором");
    closed(&w, r.id, conv, rx, "cancelled").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn returning_to_workplace_clears_drafts() {
    let w = world().await;
    let dev = device(&w).await;
    let r = new_repair(&w, Some(dev)).await;
    let version = accept(&w, &r, RepairMoveChoiceDto::Stay).await;
    let service = seed_place(&w.ctx, "Сервис Альфа").await;
    let (conv, mut rx) = before(&w, r.id).await;
    let dto = RepairSendDto {
        request_id: r.id,
        version,
        date_utc: SENT_AT,
        giver_name: "Иванов И.И.".into(),
        receiver_name: "Петров П.П.".into(),
        service_place_id: service,
        fault_description: "Не включается".into(),
    };
    let sent = w
        .ctx
        .repairs
        .send(dto, &manager(&w))
        .await
        .expect("в сервис");
    assert_eq!(drafts(&w, conv), (2, 1), "в ремонте заявка ещё открыта");
    assert_eq!(cleared_for(&mut rx, r.id, conv), Vec::<i64>::new());
    let dto = RepairReceiveDto {
        request_id: r.id,
        version: sent.request.version,
        date_utc: SENT_AT,
        received_by_name: "Иванов И.И.".into(),
        place_id: seed_place(&w.ctx, "Кабинет 14").await,
        return_to_workplace: true,
        works_done: None,
        cost: None,
    };
    let done = w.ctx.repairs.receive(dto, &manager(&w)).await;
    done.expect("возврат на рабочее место");
    closed(&w, r.id, conv, rx, "completed").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn merging_clears_drafts_of_the_source_only() {
    let w = world().await;
    let dev = device(&w).await;
    let target = new_repair(&w, Some(dev)).await;
    let r = new_repair(&w, None).await;
    let version = accept(&w, &r, RepairMoveChoiceDto::Stay).await;
    let (conv, rx) = before(&w, r.id).await;
    let target_conv = conv_of(&w.ctx, target.id).expect("беседа цели");
    seed_drafts(&w, target_conv).await;
    let mut rx = rx.resubscribe();
    drain(&mut rx);
    let dto = RepairMergeDto {
        request_id: r.id,
        version,
        device_id: dev,
    };
    let done = w.ctx.repairs.merge_into_open(dto, &manager(&w)).await;
    assert_eq!(done.expect("объединение").target_request_id, target.id);
    assert_eq!(drafts(&w, target_conv), (2, 1), "черновики цели");
    closed(&w, r.id, conv, rx, "cancelled").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deleting_a_request_clears_drafts() {
    let w = world().await;
    let r = new_free_form(&w).await;
    let (conv, mut rx) = before(&w, r.id).await;
    // Отказ по версии откатывает и стирание.
    let stale = w
        .ctx
        .requests
        .delete(r.id, r.version + 1, &manager(&w))
        .await;
    stale.expect_err("чужая версия");
    assert_eq!(drafts(&w, conv), (2, 1), "после отказа");
    assert_eq!(cleared_for(&mut rx, r.id, conv), Vec::<i64>::new());
    let done = w.ctx.requests.delete(r.id, r.version, &manager(&w)).await;
    done.expect("удаление");
    // У удалённой заявки чата нет ни для кого: ответ тот же, что для чужой беседы.
    after(&w, r.id, conv, rx, StatusCode::NOT_FOUND).await;
}

// ------------------------------------------------------------------ создание

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn new_request_has_a_conversation_ready_to_write() {
    let w = world().await;
    let plain = new_free_form(&w).await;
    let repair = new_repair(&w, None).await;
    for id in [plain.id, repair.id] {
        let conv = conv_of(&w.ctx, id).expect("беседа");
        let body = json!({ "requestId": id });
        let (st, r) = post(&w.ctx, "request_chat_open", &w.author.ck, body).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        for p in [&w.author, &w.manager] {
            let cid = format!("new-{id}-{:04}", p.id);
            let (st, r) = send(&w.ctx, &p.ck, conv, &cid, "Здравствуйте").await;
            assert_eq!(st, StatusCode::OK, "{r}");
        }
        let body = json!({ "conversationId": conv });
        let (st, _) = post(&w.ctx, "im_history", &w.outsider.ck, body).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "посторонний");
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn repeated_creation_does_not_add_a_conversation() {
    let w = world().await;
    let total = || number(&w.ctx, "SELECT COUNT(*) FROM im_conversations");
    let start = total();
    let mut ids = Vec::new();
    for _ in 0..2 {
        let r = w
            .ctx
            .requests
            .create(free_form(Some("rq-1")), &author(&w))
            .await;
        ids.push(r.expect("создание").id);
    }
    assert_eq!(ids[0], ids[1]);
    assert_eq!(total(), start + 1);
    // Присоединение к открытой заявке на то же устройство новой беседы не заводит.
    let dev = device(&w).await;
    let first = new_repair(&w, Some(dev)).await;
    let joined = new_repair(&w, Some(dev)).await;
    assert_eq!(first.id, joined.id);
    assert_eq!(total(), start + 2);
    // Прямой повтор тоже безопасен.
    let (id, who) = (first.id, w.author.id);
    let again = w
        .ctx
        .writer
        .execute(move |c| request_chat::ensure_conversation_on(c, id, who, SENT_AT));
    again.await.expect("повтор");
    assert_eq!(total(), start + 2);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn before_the_migration_requests_have_no_conversation() {
    let (ctx, _dir) = build_ctx().await;
    unmigrate(&ctx).await;
    let id = seed_user(&ctx, "ivanov", "Иванов И.И.", "manager").await;
    let who = ident(id, Role::Manager);
    let r = ctx.requests.create(free_form(None), &who).await;
    let r = r.expect("создание");
    let dto = RepairCreateDto {
        device_id: None,
        description: "Не включается".into(),
    };
    let repair = ctx.repairs.create(dto, &who).await.expect("ремонт").request;
    assert_eq!(conv_of(&ctx, r.id), None);
    assert_eq!(conv_of(&ctx, repair.id), None);
    // Закрытие без беседы проходит как прежде.
    let done = ctx.requests.cancel(r.id, r.version, &who).await;
    assert_eq!(done.expect("отмена").status, "cancelled");
    ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ad_register_never_has_a_conversation() {
    let w = world().await;
    let admin = ident(w.admin.id, Role::Admin);
    w.ctx.auth.set_ad_enabled(true, &admin).await.expect("AD");
    let login = LoginRequest {
        login: "us100".into(),
        password: "Passw0rd!".into(),
        remember: false,
    };
    // Итог входа зависит от автоприёма; важна только заявка.
    let _ = w.ctx.auth.login(login).await;
    let sql = "SELECT id FROM requests WHERE request_type = 'ad_register'";
    let id = number(&w.ctx, sql);
    assert_eq!(conv_of(&w.ctx, id), None, "создание");
    let user = number(&w.ctx, "SELECT id FROM users WHERE login = 'us100'");
    let direct = w
        .ctx
        .writer
        .execute(move |c| request_chat::ensure_conversation_on(c, id, user, SENT_AT));
    direct.await.expect("вызов напрямую");
    assert_eq!(conv_of(&w.ctx, id), None, "вызов напрямую");
    let reject = RequestTransitionPayload::Reject {
        request_id: id,
        version: 1,
        notes: None,
    };
    let done = w.ctx.requests.transition(reject, &admin).await;
    assert_eq!(done.expect("отклонение").status, "rejected");
    w.ctx.shutdown.cancel();
}

/// Сбой на любом шаге создания не оставляет ни заявки, ни беседы.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn failed_creation_leaves_neither_request_nor_conversation() {
    let w = world().await;
    let totals = || {
        ["requests", "im_conversations"]
            .map(|t| number(&w.ctx, &format!("SELECT COUNT(*) FROM {t}")))
    };
    let start = totals();
    for (trigger, drop) in [
        (
            "CREATE TRIGGER boom BEFORE INSERT ON audit_log WHEN NEW.action = 'create' \
             BEGIN SELECT RAISE(ABORT, 'boom'); END",
            "DROP TRIGGER boom",
        ),
        (
            "CREATE TRIGGER boom BEFORE INSERT ON im_conversations \
             BEGIN SELECT RAISE(ABORT, 'boom'); END",
            "DROP TRIGGER boom",
        ),
    ] {
        exec(&w.ctx, trigger).await;
        let r = w.ctx.requests.create(free_form(None), &author(&w)).await;
        r.expect_err("обычная заявка");
        let dto = RepairCreateDto {
            device_id: None,
            description: "Не включается".into(),
        };
        let r = w.ctx.repairs.create(dto, &author(&w)).await;
        r.expect_err("ремонт");
        assert_eq!(totals(), start, "{trigger}");
        exec(&w.ctx, drop).await;
    }
    // Без триггера то же самое проходит.
    new_free_form(&w).await;
    assert_eq!(totals(), start.map(|n| n + 1));
    w.ctx.shutdown.cancel();
}

/// Сбой закрытия после стирания возвращает черновики.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn failed_closing_keeps_drafts() {
    let w = world().await;
    let r = new_free_form(&w).await;
    let (conv, mut rx) = before(&w, r.id).await;
    exec(
        &w.ctx,
        "CREATE TRIGGER boom BEFORE INSERT ON audit_log WHEN NEW.entity_type = 'request' \
         BEGIN SELECT RAISE(ABORT, 'boom'); END",
    )
    .await;
    let done = w.ctx.requests.cancel(r.id, r.version, &author(&w)).await;
    done.expect_err("сбой журнала");
    assert_eq!(drafts(&w, conv), (2, 1));
    assert_eq!(cleared_for(&mut rx, r.id, conv), Vec::<i64>::new());
    let body = json!({ "requestId": r.id });
    let (_, open): (_, Value) = post(&w.ctx, "request_chat_open", &w.author.ck, body).await;
    assert_eq!(open["draft"]["body"], "недописанное");
    w.ctx.shutdown.cancel();
}
