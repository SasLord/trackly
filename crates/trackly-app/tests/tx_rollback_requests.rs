//! DBT-02 (Phase 53): обычный переход заявки (`RequestService::transition`:
//! «Принять», «Выполнить», «Отклонить» не-AD заявку) атомарен.
//!
//! Переход пишет `requests` и `audit_log` одной транзакцией и шлёт
//! `WsEvent::RequestStatusChanged` только после коммита. Сбой записи в журнал
//! воспроизводится триггером SQLite `RAISE(ABORT)` на `audit_log`; снимок после
//! ошибки обязан совпадать со снимком до неё, события быть не должно.
//! Положительный контроль без триггера доказывает, что тест не вакуумный.
//! Все данные вымышленные.

mod im_support;

use im_support::{build_ctx, ident, seed_user};
use rusqlite::params;
use trackly_app::context::AppCtx;
use trackly_app::dto::printer::WsEvent;
use trackly_app::dto::request::RequestTransitionPayload;
use trackly_core::auth::Role;
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;

const FAIL_AUDIT: &str = "CREATE TRIGGER fail_request_audit BEFORE INSERT ON audit_log \
     WHEN NEW.entity_type = 'request' \
     BEGIN SELECT RAISE(ABORT, 'boom_request_audit'); END";

async fn exec_sql(ctx: &AppCtx, sql: &'static str) {
    ctx.writer
        .execute(move |conn| conn.execute_batch(sql).map_err(map_rusqlite))
        .await
        .expect("exec sql");
}

fn rows(ctx: &AppCtx, sql: &str) -> Vec<String> {
    let conn = ctx.readers.acquire();
    let mut st = conn.prepare(sql).expect("prepare");
    let out = st
        .query_map([], |r| r.get::<_, String>(0))
        .expect("query")
        .collect::<Result<Vec<_>, _>>()
        .expect("rows");
    out
}

/// Всё, что переход заявки может изменить в БД.
fn snapshot(ctx: &AppCtx) -> Vec<Vec<String>> {
    [
        "SELECT quote(id)||'|'||quote(status)||'|'||quote(version)||'|'|| \
         quote(assigned_to_user_id)||'|'||quote(completed_cartridge_id)||'|'|| \
         quote(resolution_notes)||'|'||quote(updated_at_utc) FROM requests ORDER BY id",
        "SELECT quote(id)||'|'||quote(status_id)||'|'||quote(version) \
         FROM cartridges ORDER BY id",
        "SELECT quote(entity_type)||'|'||quote(entity_id)||'|'||quote(action) \
         FROM audit_log ORDER BY id",
    ]
    .iter()
    .map(|sql| rows(ctx, sql))
    .collect()
}

fn assert_from_trigger<T: std::fmt::Debug>(res: Result<T, AppError>) {
    let err = res.expect_err("сбой триггера должен вернуть ошибку");
    assert!(
        format!("{err:?}").contains("boom_request_audit"),
        "ошибка должна происходить от триггера boom_request_audit: {err:?}"
    );
}

/// Число событий `RequestStatusChanged` по заявке `request_id`.
fn status_events(rx: &mut tokio::sync::broadcast::Receiver<WsEvent>, request_id: i64) -> usize {
    let mut n = 0;
    while let Ok(ev) = rx.try_recv() {
        if let WsEvent::RequestStatusChanged { request_id: id, .. } = ev {
            if id == request_id {
                n += 1;
            }
        }
    }
    n
}

/// Заявка `free_form` в заданном статусе, версия 1.
async fn seed_request(ctx: &AppCtx, user_id: i64, status: &'static str) -> i64 {
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO requests (request_type, status, requested_by_user_id, description, \
                 created_at_utc, updated_at_utc, version) \
                 VALUES ('free_form', ?1, ?2, 'Не печатает принтер', 1700000000, 1700000000, 1)",
                params![status, user_id],
            )
            .map_err(map_rusqlite)?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("seed request")
}

/// Модель и картридж на складе; возвращает id картриджа.
async fn seed_cartridge(ctx: &AppCtx) -> i64 {
    ctx.writer
        .execute(|conn| {
            conn.execute(
                "INSERT INTO cartridge_models (brand, model, kind_id, \
                 created_at_utc, updated_at_utc, version) \
                 VALUES ('Pantum', 'TL-5120X', 1, 1700000000, 1700000000, 1)",
                [],
            )
            .map_err(map_rusqlite)?;
            let model_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO cartridges (code, model_id, status_id, state_id, \
                 created_at_utc, updated_at_utc, version) \
                 VALUES ('C-000901', ?1, 1, 1, 1700000000, 1700000000, 1)",
                params![model_id],
            )
            .map_err(map_rusqlite)?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("seed cartridge")
}

/// Администратор и сотрудник-автор заявки.
async fn seed_pair(ctx: &AppCtx) -> (i64, i64) {
    let adm = seed_user(ctx, "txr_adm", "Смирнов С.С.", "admin").await;
    let emp = seed_user(ctx, "txr_emp", "Иванов И.И.", "employee").await;
    (adm, emp)
}

fn accept(request_id: i64) -> RequestTransitionPayload {
    RequestTransitionPayload::Accept {
        request_id,
        version: 1,
        assigned_to_user_id: None,
    }
}

fn complete(request_id: i64, cartridge_id: Option<i64>) -> RequestTransitionPayload {
    RequestTransitionPayload::Complete {
        request_id,
        version: 1,
        notes: Some("Заменён картридж".to_string()),
        linked_cartridge_id: cartridge_id.map(|id| id as _),
    }
}

fn reject(request_id: i64) -> RequestTransitionPayload {
    RequestTransitionPayload::Reject {
        request_id,
        version: 1,
        notes: Some("Дубликат".to_string()),
    }
}

/// Сбой журнала откатывает переход целиком и не шлёт событие.
async fn rollback_case(
    status: &'static str,
    make: fn(i64, Option<i64>) -> RequestTransitionPayload,
) {
    let (ctx, _d) = build_ctx().await;
    let (adm, emp) = seed_pair(&ctx).await;
    let request_id = seed_request(&ctx, emp, status).await;
    let cartridge_id = seed_cartridge(&ctx).await;
    exec_sql(&ctx, FAIL_AUDIT).await;
    let before = snapshot(&ctx);
    let mut rx = ctx.ws_broadcast.subscribe();

    let res = ctx
        .requests
        .transition(
            make(request_id, Some(cartridge_id)),
            &ident(adm, Role::Admin),
        )
        .await;

    assert_from_trigger(res);
    assert_eq!(snapshot(&ctx), before, "переход должен откатиться целиком");
    assert_eq!(
        status_events(&mut rx, request_id),
        0,
        "после отката не должно быть RequestStatusChanged"
    );
}

#[tokio::test]
async fn tx_rollback_request_accept_keeps_everything() {
    rollback_case("open", |id, _| accept(id)).await;
}

#[tokio::test]
async fn tx_rollback_request_complete_keeps_everything() {
    rollback_case("in_progress", complete).await;
}

#[tokio::test]
async fn tx_rollback_request_reject_non_ad_keeps_everything() {
    rollback_case("open", |id, _| reject(id)).await;
}

/// Положительный контроль: без триггера переходы проходят, пишут заявку и
/// журнал и шлют по одному событию. Без этого тесты отката были бы вакуумными
/// (например, если бы `transition` падал по другой причине).
#[tokio::test]
async fn tx_rollback_request_control_without_trigger_succeeds() {
    let (ctx, _d) = build_ctx().await;
    let (adm, emp) = seed_pair(&ctx).await;
    let request_id = seed_request(&ctx, emp, "open").await;
    let cartridge_id = seed_cartridge(&ctx).await;
    let mut rx = ctx.ws_broadcast.subscribe();
    let who = ident(adm, Role::Admin);

    let dto = ctx
        .requests
        .transition(accept(request_id), &who)
        .await
        .expect("accept");
    assert_eq!(dto.status, "in_progress");
    assert_eq!(status_events(&mut rx, request_id), 1);

    let dto = ctx
        .requests
        .transition(
            RequestTransitionPayload::Complete {
                request_id,
                version: 2,
                notes: None,
                linked_cartridge_id: Some(cartridge_id as _),
            },
            &who,
        )
        .await
        .expect("complete");
    assert_eq!(dto.status, "completed");
    assert_eq!(status_events(&mut rx, request_id), 1);

    assert_eq!(
        rows(
            &ctx,
            "SELECT status||'|'||version||'|'||quote(assigned_to_user_id)||'|'|| \
             quote(completed_cartridge_id) FROM requests",
        ),
        vec![format!("completed|3|{adm}|{cartridge_id}")]
    );
    assert_eq!(
        rows(
            &ctx,
            "SELECT entity_type FROM audit_log WHERE entity_type = 'request'"
        )
        .len(),
        2,
        "две записи журнала по заявке"
    );

    let other = seed_request(&ctx, emp, "open").await;
    let dto = ctx
        .requests
        .transition(reject(other), &who)
        .await
        .expect("reject");
    assert_eq!(dto.status, "rejected");
    assert_eq!(status_events(&mut rx, other), 1);
}
