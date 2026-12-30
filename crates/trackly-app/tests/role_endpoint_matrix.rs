//! Role×Endpoint matrix CI test — Phase 5 Plan 04 (GREEN after RBAC retrofit).
//!
//! ROADMAP success criterion #3: при попытке через curl дёрнуть mutation-эндпоинт
//! устройств/актов/картриджей сотрудник получает 403 Forbidden.
//!
//! Test matrix (15 cases):
//! 1. No session → POST /api/v1/devices_create_single_with_number_check → 401 Unauthorized
//! 2. Employee session → POST /api/v1/devices_create_single_with_number_check → 403 Forbidden
//! 3. Manager session → POST /api/v1/devices_create_single_with_number_check → not 401/403
//!    (до quick 261121-hei — /api/v1/devices_create; маршрут удалён как мёртвый, INT-11)
//! 4. Employee session → POST /api/v1/acts_create → 403 Forbidden
//! 5. Employee session → POST /api/v1/cartridges_create → 403 Forbidden
//! 6. Employee session → POST /api/v1/users_create → 403 Forbidden
//! 7. Manager session → POST /api/v1/users_create → 403 Forbidden (admin only)
//! 8. Admin session → POST /api/v1/users_create → not 401/403 (200 or 422)
//! 9. Employee session → POST /api/v1/devices_list → 403 Forbidden (reads now gated — D-GATE-01/02)
//! 10. Employee session → POST /api/v1/requests_list → 200 OK (own-requests read retained)
//! 11. Employee session → POST /api/v1/acts_list → 403 Forbidden (reads now gated — D-GATE-01/02)
//! 12. Manager session → POST /api/v1/acts_list → not 401/403 (200 or 422)
//! 13. Employee session → POST /api/v1/cartridges_list → 403 Forbidden (reads now gated — D-GATE-01/02)
//! 14. Manager session → POST /api/v1/cartridges_list → not 401/403 (200 or 422)
//! 15. Employee session → POST /api/v1/printers_list → 403 Forbidden (reads now gated — D-GATE-01/02)
//! 16. Manager session → POST /api/v1/printers_list → not 401/403 (200 or 422)
//! 17. Employee session → POST /api/v1/reports_list_device_acts → 403 Forbidden (reads now gated — D-GATE-01/02)
//! 18. Manager session → POST /api/v1/reports_list_device_acts → not 401/403 (200 or 422)
//! 19. Employee session → POST /api/v1/users_list → 403 Forbidden (regression-proof — already gated, CR-03)
//!
//! Plan 10-03 adds Cases 16-20 (renumbered 20-24 below to avoid colliding with
//! 10-02's Cases 16-19 listed above): own-requests override (D-REQ-01), BOLA
//! closure on requests_get/requests_get_history (D-REQ-01/BOLA), dashboard
//! scoping (D-GATE-03), Manager/Admin regression.
//! 20. Employee session → POST /api/v1/requests_list with requestedByUserId
//!     forged to another user's id → 200 OK, every item's requestedByUserId
//!     == employee_dto.id (server overrides, not just defaults — D-REQ-01)
//! 21. Employee session → POST /api/v1/requests_get_history on a
//!     manager-owned request id → 403 Forbidden (BOLA closure)
//! 22. Employee session → POST /api/v1/requests_get on a manager-owned
//!     request id → 403 Forbidden (BOLA closure)
//! 23. Employee session → POST /api/v1/dashboard_get_all_widgets → 200 OK,
//!     org-wide fields (devices/cartridges/printers) all zeroed/empty
//!     (D-GATE-03)
//! 24. Manager session regression: dashboard_get_all_widgets still returns
//!     the full org-wide shape; requests_get/requests_get_history against
//!     the employee-owned request are NOT Forbidden (Manager retains full
//!     visibility)
//!
//! Cases 25-30 (devices_export_csv, dashboard_get_consumption_chart,
//! request_printer_options gating) were added by later quick-tasks/plans
//! without updating this header — see their inline `// Case N` comments below.
//!
//! Phase 41.9 Plan 05 adds `devices_container_reads_role_matrix` (devices_list_entries,
//! devices_list_containers, devices_group_children): без сессии 401, Employee 403,
//! Manager/Admin 200 с JSON-массивом rows/containers.
//!
//! Phase 41.13 Plan 04 adds Case 87 (запись USB-хоста принтера): Employee -> 403
//! на devices_update / devices_create_single_with_number_check с хостом;
//! Manager -> 400 с JSON-телом VALIDATION / usb_host_device_id (проверка тела).
//!
//! Phase 41.13 Plan 10 adds Case 88 (запись IP принтера через devices_update):
//! Employee -> 403; Manager -> 400 на адрес с портом (JSON-тело VALIDATION /
//! printer_ip_address); допустимый IP записан в БД (проверка состояния), null его
//! стирает; принтеру с заданным хостом IP записывается, хост остаётся (D-15).
//!
//! Quick 261121-heg (N2) adds Case 89: история опросов принтера.
//! 89. Employee session → POST /api/v1/printers_get_readings → 403 Forbidden
//!     (Action::ReadData, Admin|Manager only — тот же гейт, что printers_get).
//!
//! Plan 12-02 (T-12-01) adds Cases 31-32: closes a test-coverage gap on two
//! transition endpoints that were already RBAC-gated in the service layer
//! but never exercised by this matrix.
//! 31. Employee session → POST /api/v1/cartridges_transition → 403 Forbidden
//!     (Action::MutateCartridges, Admin|Manager only)
//! 32. Employee session → POST /api/v1/requests_transition on their OWN
//!     request → 403 Forbidden (Action::TransitionRequests, Admin|Manager
//!     only — the gate fires before any ownership check)
//!
//! Plan 12-05 (T-12-05-02, GAP-12-02) added Cases 33-35 for the V029
//! per-device junction compatibility commands (printers_get_compatible_models,
//! printers_set_compatible_models, cartridge_models_set_compatible_devices).
//! Plan 13-02 removed those commands from both transports (V029 table dropped
//! in Plan 13-01) — Cases 33-35 were removed accordingly. A replacement
//! read-only aggregate command (R4) is expected to land its own RBAC case in
//! Plan 13-03.
//!
//! Plan 12-14 (GAP-12-07/A4) adds Cases 36-39: Admin/Manager request
//! deletion (any status) + Employee self-cancel (own request, open only) —
//! a separate path from the Admin/Manager-only `transition()` dispatcher.
//! 36. Employee session → POST /api/v1/requests_delete → 403 Forbidden
//!     (Action::DeleteRequests, Admin|Manager only)
//! 37. Manager session → POST /api/v1/requests_delete on a "completed"
//!     request → 200 OK (delete allowed in ANY status, not just open)
//! 38. Employee session (author) → POST /api/v1/requests_cancel on their
//!     OWN "open" request → 200 OK, response status == "cancelled"
//! 39. Employee session (not author) → POST /api/v1/requests_cancel on the
//!     manager-owned "open" request → 403 Forbidden (BOLA)
//!
//! Plan 12-21 (Round 5 gap closure, GAP-12-13) adds Case 40: новая
//! device-id-keyed read команда — тот же класс гейта, что и printers_get.
//! 40. Employee session → POST /api/v1/printers_get_by_device_id → 403
//!     Forbidden (Action::ReadData, Admin|Manager only).
//!
//! Plan 13-03 adds Case 41: the new R4 read-only aggregate command replacing
//! the deleted V029 per-device junction commands (Cases 33-35, removed).
//! 41. Employee session → POST /api/v1/printers_get_compatible_aggregates →
//!     403 Forbidden (Action::ReadData, Admin|Manager only — same gate as
//!     printers_get/printers_get_by_device_id).
//!
//! Quick task 260819-wq5 adds Case 44: new mutation command, same
//! ManageSettings gate as settings_set_low_stock_threshold.
//! 44. Employee session → POST /api/v1/settings_set_low_stock_basis → 403
//!     Forbidden (Action::ManageSettings).
//!
//! Phase 39 Plan 12 adds Cases 45-48: D-20's non-standard Admin-only-mutate /
//! Admin+Manager-read Places split, proven on BOTH transports — this is the
//! one entity in the whole matrix where Manager is rejected on a mutation
//! that every other entity's equivalent endpoint would accept (T-39-12-01/02).
//! 45. Manager session (HTTP) → POST /api/v1/places_create /
//!     places_rename / places_move / places_archive / places_unarchive /
//!     places_delete / places_set_path_variant → 403 Forbidden for all seven
//!     (Action::MutatePlaces, Admin-only — the regression test explicitly
//!     designed to catch a copy-paste of the
//!     MutateDevices/MutateCartridges Admin|Manager bucket). Седьмая мутация
//!     (places_set_path_variant) добавлена фазой 39.2 по IN-02: гейт у неё тот
//!     же Action::MutatePlaces, но Manager до этого был покрыт только на шести.
//! 46. Manager session (HTTP) → POST /api/v1/places_list_all /
//!     places_get → not 401/403 (Action::ReadPlaces, Admin|Manager — proves
//!     the split is precise, Manager is NOT blocked from everything
//!     places-related, only from mutations).
//! 47. Employee session (HTTP) → POST /api/v1/places_list_all /
//!     places_get → 403 Forbidden (Action::ReadPlaces denies Employee).
//! 48. Manager Identity (Tauri path — build_places_* helpers called
//!     directly, the exact function every `#[tauri::command]` wrapper
//!     delegates to) → create/rename/move/archive/unarchive/delete/
//!     set_path_variant → Err(AppError::Forbidden) for all seven,
//!     mirroring Case 45 on the second transport.
//!
//! Phase 40 Plan 14 (HST-01/02/04, D-12, IN-02) adds Cases 52-59: closes the
//! access-control regression coverage for every new endpoint this phase
//! introduced (timeline read — Plan 40-10, movements report list/export —
//! Plan 40-12, bulk-move — Plan 40-13). Each family gets one HTTP Case and
//! one Tauri Case (per the IN-02 lesson above — Case 45-48's own precedent —
//! a gate proven on only one transport is a real, previously-shipped gap in
//! this codebase).
//! 52–53. (R8-02, quick 261123-vn3) Эндпоинт `place_movements_get_timeline` удалён как мёртвый —
//!     UI читает ленту через `history_get_timeline` (его ворота — кейсы ниже); номера
//!     не переиспользуются.
//! 54. Manager session (HTTP) → POST /api/v1/reports_list_movements → 200;
//!     Employee session (HTTP) → same → 403 Forbidden.
//! 55. Manager Identity (Tauri path) → build_reports_list_movements → Ok;
//!     Employee Identity → same → Err(AppError::Forbidden). Asserts
//!     Action::ReadPlaces explicitly — the ONE report in the 13-report
//!     family gated on ReadPlaces instead of ReadData (D-12).
//! 56. Manager session (HTTP) → POST /api/v1/reports_export_csv and
//!     /api/v1/reports_export_pdf with reportType: "movements" → 200;
//!     Employee session (HTTP) → same two → 403 Forbidden.
//! 57. Manager Identity (Tauri path) → build_reports_export_csv /
//!     build_reports_export_pdf with report_type "movements" → Ok;
//!     Employee Identity → same two → Err(AppError::Forbidden).
//! 58. Manager session (HTTP) → POST /api/v1/places_move_subtree_contents →
//!     200; Employee session (HTTP) → same → 403 Forbidden (D-13: reuses
//!     MutateDevices + MutateCartridges, both Admin|Manager — NOT
//!     MutatePlaces, which would incorrectly deny Manager per D-20).
//! 59. Manager Identity (Tauri path) → build_places_move_subtree_contents →
//!     Ok; Employee Identity → same → Err(AppError::Forbidden).
//!
//! Phase 40.2 Plan 05 adds Cases 64-73: proves the Group A (CRUD, Admin-only
//! `Action::ManageSettings`) vs Group B (usage, per-popup `Action::Mutate{
//! Devices,Acts,Cartridges}` via `action_for_context`) split from RESEARCH
//! Pitfall 3 — the single non-trivial RBAC decision of this plan.
//! 64. Admin session (HTTP) → number_templates_create → 200, then
//!     number_templates_update_mask/_delete on the created id → 200, then
//!     number_templates_list → 200 (Group A, Admin allowed).
//! 65. Admin Identity (Tauri path) → build_number_templates_create/
//!     _update_mask/_delete/_list → Ok for all four, mirroring Case 64.
//! 66. Manager session (HTTP) → number_templates_create/_update_mask/
//!     _delete/_list → 403 Forbidden for all four — THE regression test for
//!     Pitfall 3: Manager must NOT be able to touch template CRUD even
//!     though Manager passes every other Mutate* gate in this matrix.
//! 67. Manager Identity (Tauri path) → build_number_templates_create/
//!     _update_mask/_delete/_list → Err(AppError::Forbidden) for all four,
//!     mirroring Case 66.
//! 68. Employee session (HTTP) → all 4 Group A endpoints AND 4 Group B
//!     endpoints (list_by_context/peek_next/contexts_get/is_occupied,
//!     context=device_create) → 403 Forbidden for all eight (HTTP-маршрут
//!     contexts_set удалён quick 261121-hei, INT-11).
//! 69. Employee Identity (Tauri path) → build_number_templates_* for the
//!     nine (включая contexts_set) → Err(AppError::Forbidden).
//! 70. Manager session (HTTP) → number_templates_list_by_context with
//!     context=device_create / act_create / cartridge_create → not 401/403
//!     for all three — proves each `action_for_context` branch
//!     (MutateDevices/MutateActs/MutateCartridges) independently grants
//!     Manager access to their own popup's template menu.
//! 71. Manager Identity (Tauri path) → build_number_templates_list_by_context
//!     for the same three contexts → Ok, mirroring Case 70.
//! 72. Admin session (HTTP) → same three contexts → not 401/403 (Admin has
//!     every Mutate* right too).
//! 73. Admin Identity (Tauri path) → build_number_templates_list_by_context
//!     for the same three contexts → Ok, mirroring Case 72.
//!
//! Session setup: sessions are created programmatically (bypassing /auth_login which
//! has GovernorLayer that requires real TCP peer IP unavailable in unit tests).

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::json;
use time::{Duration, OffsetDateTime};
use tower::ServiceExt;
use tower_sessions::session::{Id, Record};
use tower_sessions::SessionStore;

use trackly_app::context::AppCtx;
use trackly_app::dto::auth::UserNew;
use trackly_app::dto::device::{DeviceNew, DeviceNumberEditInput, DevicePatch};
use trackly_app::dto::number_template::{TemplateContextDto, TemplateTypeDto};
use trackly_app::dto::place::PlaceNewDto;
use trackly_app::dto::reports::{PeriodDto, ReportFilter};
use trackly_app::dto::request::RequestCreateDto;
use trackly_app::http::auth::SessionIdentity;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::tauri_cmds::cartridges::{
    build_cartridges_operation_default_place, build_cartridges_to_refill_last_send,
};
use trackly_app::tauri_cmds::devices::{build_devices_create, build_devices_update};
use trackly_app::tauri_cmds::history::build_history_get_timeline;
use trackly_app::tauri_cmds::number_templates::{
    build_number_template_contexts_get, build_number_template_contexts_set,
    build_number_templates_create, build_number_templates_delete,
    build_number_templates_is_occupied, build_number_templates_list,
    build_number_templates_list_by_context, build_number_templates_peek_next,
    build_number_templates_update_mask,
};
use trackly_app::tauri_cmds::places::{
    build_places_archive, build_places_create, build_places_delete, build_places_move,
    build_places_move_subtree_contents, build_places_rename, build_places_set_path_variant,
    build_places_unarchive,
};
use trackly_app::tauri_cmds::reports::{
    build_reports_export_csv, build_reports_export_pdf, build_reports_list_movements,
};
use trackly_core::auth::{Identity, Role};
use trackly_core::error::AppError;

mod chat_support;
mod im_support;
mod request_chat_support;

/// Построить тестовый AppCtx.
async fn make_test_ctx() -> anyhow::Result<(AppCtx, tempfile::TempDir)> {
    let dir = tempfile::TempDir::new()?;
    let dir_path = dir.path().to_path_buf();
    let paths = trackly_infra::Paths::resolve_for_exe_dir(dir_path)?;
    let config = trackly_infra::AppConfig::default();
    let log_guard = trackly_app::logging::init(&paths, &config).or_else(|_| {
        let (_nb, guard) = tracing_appender::non_blocking(std::io::sink());
        Ok::<_, anyhow::Error>(guard)
    })?;
    let ctx = AppCtx::build(paths, config, log_guard).await?;
    Ok((ctx, dir))
}

/// Создать сессию программно в RusqliteSessionStore, вернуть cookie строку.
///
/// Это обходит GovernorLayer на /auth_login (требует реального TCP peer IP).
/// Сессия создаётся напрямую как tower-sessions Record.
async fn create_session_cookie(
    store: &RusqliteSessionStore,
    user_id: i64,
    role: Role,
) -> anyhow::Result<String> {
    let session_id = Id::default(); // random UUID

    let si = SessionIdentity {
        user_id: Some(user_id),
        role: role.as_str().to_string(),
    };

    // Serialize SessionIdentity into a tower-sessions Record.
    // Record stores arbitrary data — we insert "identity" key with SessionIdentity value.
    let mut record = Record {
        id: session_id,
        data: Default::default(),
        expiry_date: OffsetDateTime::now_utc() + Duration::days(1),
    };
    record
        .data
        .insert("identity".to_string(), serde_json::to_value(&si)?);

    store.create(&mut record).await?;

    // tower-sessions uses cookie name "id" by default; actual name depends on
    // SessionManagerLayer config. The default cookie name in tower-sessions is "id".
    // build_router uses SessionManagerLayer::new(store) without custom name → default "id".
    let cookie = format!("id={}", session_id);
    Ok(cookie)
}

/// Выполнить POST запрос с опциональным cookie.
async fn post_with_cookie(
    app: axum::Router,
    uri: &str,
    body: serde_json::Value,
    cookie: Option<&str>,
) -> StatusCode {
    let mut builder = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json");

    if let Some(c) = cookie {
        builder = builder.header("cookie", c);
    }

    let req = builder
        .body(Body::from(serde_json::to_string(&body).unwrap()))
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    res.status()
}

/// Выполнить POST запрос с опциональным cookie, вернуть статус И тело (JSON).
///
/// Body-aware вариант `post_with_cookie` — используется тестами, которым нужно
/// проверить не только status code, но и содержимое ответа (например, "только
/// свои заявки в списке" / "нет org-wide полей в employee-дашборде").
/// При ошибке парсинга тела (например, пустое тело на 403) возвращает `json!({})`.
async fn post_with_cookie_json(
    app: axum::Router,
    uri: &str,
    body: serde_json::Value,
    cookie: Option<&str>,
) -> (StatusCode, serde_json::Value) {
    let mut builder = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json");

    if let Some(c) = cookie {
        builder = builder.header("cookie", c);
    }

    let req = builder
        .body(Body::from(serde_json::to_string(&body).unwrap()))
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1024 * 1024)
        .await
        .unwrap_or_default();
    let value = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
    (status, value)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn role_endpoint_matrix_test() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let (ctx, _dir) = make_test_ctx().await.expect("make_test_ctx failed");

        // --- Создаём тестовых пользователей ---
        let admin_identity = Identity::trusted_admin();

        let admin_dto = ctx
            .auth
            .create_user(
                UserNew {
                    login: "admin_user".to_string(),
                    full_name: "Admin User".to_string(),
                    password: "password123".to_string(),
                    role: "admin".to_string(),
                    email: None,
                },
                &admin_identity,
            )
            .await
            .expect("create admin_user");

        let manager_dto = ctx
            .auth
            .create_user(
                UserNew {
                    login: "manager_user".to_string(),
                    full_name: "Manager User".to_string(),
                    password: "password123".to_string(),
                    role: "manager".to_string(),
                    email: None,
                },
                &admin_identity,
            )
            .await
            .expect("create manager_user");

        let employee_dto = ctx
            .auth
            .create_user(
                UserNew {
                    login: "employee_user".to_string(),
                    full_name: "Employee User".to_string(),
                    password: "password123".to_string(),
                    role: "employee".to_string(),
                    email: None,
                },
                &admin_identity,
            )
            .await
            .expect("create employee_user");

        // --- Создаём сессии программно ---
        let session_store = RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone());

        let admin_cookie = create_session_cookie(&session_store, admin_dto.id, Role::Admin)
            .await
            .expect("create admin session");

        let manager_cookie = create_session_cookie(&session_store, manager_dto.id, Role::Manager)
            .await
            .expect("create manager session");

        let employee_cookie =
            create_session_cookie(&session_store, employee_dto.id, Role::Employee)
                .await
                .expect("create employee session");

        // --- Payloads ---
        // Тело /api/v1/devices_create_single_with_number_check (как в Case 74):
        // UI создаёт устройство только этим маршрутом (devices_create удалён, INT-11).
        let device_payload = json!({
            "device": {
                "type_id": 1,
                "name": "Test Device",
                "inventory_no": null,
                "serial_no": null,
                "model": null,
                "specs": null,
                "kit": null,
                "state": null,
                "place_id": null,
                "status_id": 1
            },
            "numberInput": {
                "value": "RBAC01-000001",
                "templateId": null,
                "confirmMismatch": false,
                "confirmScriptMix": false
            },
            "context": "device_create"
        });

        let act_payload = json!({
            "payload": {
                "number_input": {
                    "value": "1",
                    "templateId": null,
                    "confirmMismatch": false,
                    "confirmScriptMix": false
                },
                "giver_name": "Тест Тестов",
                "receiver_name": "Тест2 Тестов",
                "place_id": null,
                "notes": null,
                "deadline_utc": null,
                "handover_date_utc": null,
                "items": []
            }
        });

        // Phase 19 Plan 04 (ACT-02): acts_update — id/expected_version don't
        // need to reference a real act, RBAC must reject before any lookup.
        let act_update_payload = json!({
            "payload": {
                "id": 1,
                "expected_version": 1,
                "number_input": {
                    "value": "1",
                    "confirm_script_mix": false
                },
                "giver_name": "Тест Тестов",
                "receiver_name": "Тест2 Тестов",
                "place_id": null,
                "notes": null,
                "deadline_utc": null,
                "handover_date_utc": null,
                "items": []
            }
        });

        // Phase 22 Plan 03 (ACT-03): acts_update_return — id/expected_version
        // don't need to reference a real return act, RBAC must reject before
        // any lookup (same shape precedent as act_update_payload above).
        let act_update_return_payload = json!({
            "payload": {
                "id": 1,
                "expected_version": 1,
                "giver_name": "Тест",
                "receiver_name": "Тест2",
                "place_id": null,
                "notes": null,
                "deadline_utc": null,
                "handover_date_utc": 0,
                "bulk_condition": null,
                "bulk_place_id": null,
                "apply_to_all": false,
                "items": []
            }
        });

        // Phase 40.2 Plan 07 (NUM-13): `code_override: Option<String>` ->
        // `number_input: NumberFieldInput` (required, own camelCase rename_all)
        // — without it axum's `Json` extractor 422s before `authorize()` ever
        // runs, silently breaking the Case 5 RBAC assertion below (matches
        // Plan 06's identical acts_create fix).
        let cartridge_payload = json!({
            "payload": {
                "model_id": 1,
                "number_input": {
                    "value": "TEST-1",
                    "templateId": null,
                    "confirmMismatch": false,
                    "confirmScriptMix": false
                },
                "place_id": null,
                "notes": null
            }
        });

        // S-5: HTTP transport receives camelCase top-level arg keys (frontend sends
        // them verbatim via fetch). `user_new` wrapper field -> `userNew` on the wire.
        let user_create_payload = json!({
            "userNew": {
                "login": "newuser_test",
                "full_name": "New Test User",
                "password": "password123",
                "role": "employee",
                "email": null
            }
        });

        let device_list_payload = json!({
            "filter": {
                "type_id": null,
                "place_id": null,
                "status_id": null,
                "state": null,
                "name_prefix": null,
                "include_deleted": false,
                "group_by_condition": false
            },
            "pagination": { "offset": 0, "limit": 20 }
        });

        // Case 10: Employee's own requests_list — empty filter, ReadRequests
        // action (separate from ReadData, untouched by the Task 1 matrix fix).
        let requests_list_payload = json!({
            "filter": {
                "status": null,
                "requestType": null,
                "assignedToUserId": null,
                "requestedByUserId": null
            },
            "pagination": { "offset": 0, "limit": 20 }
        });

        // Case 11/12: acts_list — ActFilter (snake_case fields) + Pagination.
        let acts_list_payload = json!({
            "filter": {
                "act_type": null,
                "archived": null,
                "search": null,
                "include_deleted": false
            },
            "pagination": { "offset": 0, "limit": 20 }
        });

        // Case 13/14: cartridges_list — CartridgeFilter (snake_case fields) + Pagination.
        let cartridges_list_payload = json!({
            "filter": {
                "status_id": null,
                "kind_id": null,
                "model_id": null,
                "search": null,
                "include_deleted": false
            },
            "pagination": { "offset": 0, "limit": 20 }
        });

        // Case 60/61 (Plan 40-30, HST-01): cartridges_operation_default_place —
        // OperationDefaultPlacePayload (camelCase rename_all). Plan 40-33: op is
        // now "from_refill" — "to_refill" is no longer served by this endpoint
        // (superseded by cartridges_to_refill_last_send, UAT4-02). Authorization
        // is checked BEFORE op/cartridge_id validation, so the 403/not-403
        // asymmetry does not depend on payload validity.
        let operation_default_place_payload = json!({
            "op": "from_refill",
            "cartridgeId": null
        });

        // Case 15/16: printers_list — PrinterFilter (camelCase rename_all) + Pagination.
        let printers_list_payload = json!({
            "filter": {
                "status": null,
                "search": null
            },
            "pagination": { "offset": 0, "limit": 20 }
        });

        // Case 17/18: reports_list_device_acts — ReportFilter + PeriodDto
        // (both snake_case fields; only the wrapper payload struct is camelCase).
        let reports_list_device_acts_payload = json!({
            "filter": {
                "date_from_utc": null,
                "date_to_utc": null,
                "place_id": null,
                "status_id": null,
                "type_id": null,
                "act_type": null,
                "model_id": null,
                "color": null,
                "search": null
            },
            "period": {
                "mode": "year",
                "year": 2026,
                "month": null,
                "date_from": null,
                "date_to": null
            }
        });

        // Case 19: users_list — UserFilter (snake_case fields) + Pagination
        // (regression-proof, CR-03 — already gated, not part of this plan's fix).
        let users_list_payload = json!({
            "filter": {
                "search": null
            },
            "pagination": { "offset": 0, "limit": 20 }
        });

        // Cases 64-73 (Phase 40.2 Plan 05): numbering-template payloads.
        // Group A (CRUD, Action::ManageSettings, Admin-only).
        let number_template_create_payload = json!({
            "templateType": "device_inventory",
            "mask": "RBAC64-[XXXX]"
        });
        let number_template_list_payload = json!({ "templateType": null });
        // update_mask/delete payloads with a dummy id — RBAC denial (Manager/
        // Employee) fires in authorize() BEFORE any DB lookup, so a
        // nonexistent id is fine for those; the Admin-success case (64/65)
        // rewrites `id` to the real id returned by number_templates_create.
        let number_template_update_mask_dummy_payload = json!({
            "id": 999999,
            "mask": "RBAC64-UPD-[XXXX]",
            "version": 1
        });
        let number_template_delete_dummy_payload = json!({ "id": 999999 });

        // Group B (usage, gate derived from `context` via action_for_context).
        // device_create → Action::MutateDevices.
        let number_template_list_by_context_device_payload = json!({
            "context": "device_create"
        });
        let number_template_peek_next_device_payload = json!({
            "templateId": 999999,
            "context": "device_create"
        });
        let number_template_contexts_get_device_payload = json!({
            "context": "device_create"
        });
        let number_template_is_occupied_device_payload = json!({
            "context": "device_create",
            "candidate": "RBAC-64-CANDIDATE",
            "excludeId": null
        });
        // act_create → Action::MutateActs.
        let number_template_list_by_context_act_payload = json!({ "context": "act_create" });
        // cartridge_create → Action::MutateCartridges.
        let number_template_list_by_context_cartridge_payload =
            json!({ "context": "cartridge_create" });

        // Макрос для создания нового router + store на каждый тест (oneshot потребляет роутер).
        macro_rules! new_app {
            () => {{
                let ss = RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone());
                build_router(&ctx, ss)
            }};
        }

        // =====================================================================
        // Case 1: No session → POST /api/v1/devices_create_single_with_number_check → 401 Unauthorized
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/devices_create_single_with_number_check",
                device_payload.clone(),
                None,
            )
            .await;
            assert_eq!(
                status,
                StatusCode::UNAUTHORIZED,
                "Case 1: No session → devices_create_single_with_number_check → expected 401, got {status}"
            );
        }

        // =====================================================================
        // Case 2: Employee session → POST /api/v1/devices_create_single_with_number_check → 403 Forbidden
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/devices_create_single_with_number_check",
                device_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 2: Employee → devices_create_single_with_number_check → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 3: Manager session → POST /api/v1/devices_create_single_with_number_check → not 401/403
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/devices_create_single_with_number_check",
                device_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 3: Manager → devices_create_single_with_number_check → expected not 401/403, got {status}"
            );
        }

        // =====================================================================
        // Case 4: Employee session → POST /api/v1/acts_create → 403 Forbidden
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/acts_create",
                act_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 4: Employee → acts_create → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 5: Employee session → POST /api/v1/cartridges_create → 403 Forbidden
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/cartridges_create",
                cartridge_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 5: Employee → cartridges_create → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 6: Employee session → POST /api/v1/users_create → 403 Forbidden
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/users_create",
                user_create_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 6: Employee → users_create → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 7: Manager session → POST /api/v1/users_create → 403 Forbidden
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/users_create",
                user_create_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 7: Manager → users_create → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 8: Admin session → POST /api/v1/users_create → not 401/403
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/users_create",
                user_create_payload.clone(),
                Some(&admin_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 8: Admin → users_create → expected not 401/403, got {status}"
            );
        }

        // =====================================================================
        // Case 9: Employee session → POST /api/v1/devices_list → 403 Forbidden
        // (reads now gated — D-GATE-01/02)
        // =====================================================================
        {
            let (status, _body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/devices_list",
                device_list_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 9: Employee → devices_list (reads now gated — D-GATE-01/02) → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 10: Employee session → POST /api/v1/requests_list → 200 OK
        // (own-requests read retained — ReadRequests is unaffected by the
        // ReadData matrix fix; ownership filtering is wired in Plan 10-03)
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/requests_list",
                requests_list_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 10: Employee → requests_list (own-requests read retained) → expected 200, got {status}"
            );
        }

        // =====================================================================
        // Case 11: Employee session → POST /api/v1/acts_list → 403 Forbidden
        // (reads now gated — D-GATE-01/02)
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/acts_list",
                acts_list_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 11: Employee → acts_list (reads now gated — D-GATE-01/02) → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 12: Manager session → POST /api/v1/acts_list → not 401/403
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/acts_list",
                acts_list_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 12: Manager → acts_list → expected not 401/403, got {status}"
            );
        }

        // =====================================================================
        // Case 13: Employee session → POST /api/v1/cartridges_list → 403 Forbidden
        // (reads now gated — D-GATE-01/02)
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/cartridges_list",
                cartridges_list_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 13: Employee → cartridges_list (reads now gated — D-GATE-01/02) → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 14: Manager session → POST /api/v1/cartridges_list → not 401/403
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/cartridges_list",
                cartridges_list_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 14: Manager → cartridges_list → expected not 401/403, got {status}"
            );
        }

        // =====================================================================
        // Case 15: Employee session → POST /api/v1/printers_list → 403 Forbidden
        // (reads now gated — D-GATE-01/02)
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/printers_list",
                printers_list_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 15: Employee → printers_list (reads now gated — D-GATE-01/02) → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 16: Manager session → POST /api/v1/printers_list → not 401/403
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/printers_list",
                printers_list_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 16: Manager → printers_list → expected not 401/403, got {status}"
            );
        }

        // =====================================================================
        // Case 17: Employee session → POST /api/v1/reports_list_device_acts → 403 Forbidden
        // (reads now gated — D-GATE-01/02)
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/reports_list_device_acts",
                reports_list_device_acts_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 17: Employee → reports_list_device_acts (reads now gated — D-GATE-01/02) → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 18: Manager session → POST /api/v1/reports_list_device_acts → not 401/403
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/reports_list_device_acts",
                reports_list_device_acts_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 18: Manager → reports_list_device_acts → expected not 401/403, got {status}"
            );
        }

        // =====================================================================
        // Case 19: Employee session → POST /api/v1/users_list → 403 Forbidden
        // (regression-proof — already gated via CR-03, not part of this plan's fix)
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/users_list",
                users_list_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 19: Employee → users_list (regression-proof, CR-03) → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Fixtures for Cases 20-24 (Plan 10-03): two requests with distinct
        // owners — one belongs to the Employee, one to the Manager.
        // =====================================================================
        let employee_identity = Identity {
            user_id: Some(employee_dto.id),
            role: Role::Employee,
        };
        let manager_identity = Identity {
            user_id: Some(manager_dto.id),
            role: Role::Manager,
        };

        let employee_request = ctx
            .requests
            .create(
                RequestCreateDto {
                    request_type: "free_form".to_string(),
                    printer_device_id: None,
                    cartridge_model_id: None,
                    category_id: None,
                    description: Some("employee-owned request".to_string()), client_request_id: None, },
                &employee_identity,
            )
            .await
            .expect("create employee-owned request");

        let manager_request = ctx
            .requests
            .create(
                RequestCreateDto {
                    request_type: "free_form".to_string(),
                    printer_device_id: None,
                    cartridge_model_id: None,
                    category_id: None,
                    description: Some("manager-owned request".to_string()), client_request_id: None, },
                &manager_identity,
            )
            .await
            .expect("create manager-owned request");

        // =====================================================================
        // Case 20 (D-REQ-01, own-requests override): Employee POSTs
        // requests_list with requestedByUserId forged to the manager's id —
        // server must override, not trust, the client-supplied filter.
        // =====================================================================
        {
            let forged_payload = json!({
                "filter": {
                    "status": null,
                    "requestType": null,
                    "assignedToUserId": null,
                    "requestedByUserId": manager_dto.id
                },
                "pagination": { "offset": 0, "limit": 20 }
            });

            let (status, body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/requests_list",
                forged_payload,
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 20: Employee → requests_list (forged requestedByUserId) → expected 200, got {status}"
            );
            let items = body["items"]
                .as_array()
                .expect("Case 20: response body missing 'items' array");
            assert!(
                !items.is_empty(),
                "Case 20: requests_list returned an empty items array — assertion below would be \
                 vacuously true, which would mask a missing override; expected at least the \
                 employee-owned request fixture"
            );
            for item in items {
                let owner = item["requestedByUserId"]
                    .as_i64()
                    .expect("Case 20: item missing requestedByUserId");
                assert_eq!(
                    owner, employee_dto.id,
                    "Case 20: Employee's requests_list returned a request owned by {owner}, \
                     not the caller ({}) — server-side override failed (D-REQ-01)",
                    employee_dto.id
                );
            }
        }

        // =====================================================================
        // Case 21 (BOLA close on get_history): Employee POSTs
        // requests_get_history for the manager-owned request id.
        // =====================================================================
        {
            let payload = json!({ "id": manager_request.id });
            let (status, _body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/requests_get_history",
                payload,
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 21: Employee → requests_get_history (manager-owned id) → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 22 (BOLA close on get): Employee POSTs requests_get for the
        // manager-owned request id.
        // =====================================================================
        {
            let payload = json!({ "id": manager_request.id });
            let (status, _body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/requests_get",
                payload,
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 22: Employee → requests_get (manager-owned id) → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 23 (D-GATE-03 dashboard body assertion): Employee POSTs
        // dashboard_get_all_widgets — org-wide fields must be zeroed/empty.
        // NOTE: snake_case keys — DashboardWidgetDto has no
        // `#[serde(rename_all = "camelCase")]` (verified by direct read of
        // dto/reports.rs), unlike RequestDto/RequestFilter which do.
        // =====================================================================
        {
            let (status, body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/dashboard_get_all_widgets",
                json!({ "period": null }),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 23: Employee → dashboard_get_all_widgets → expected 200, got {status}"
            );
            assert_eq!(
                body["devices_total"], 0,
                "Case 23: employee dashboard devices_total must be 0, got {:?}",
                body["devices_total"]
            );
            assert_eq!(
                body["devices_by_status"].as_array().map(|a| a.len()),
                Some(0),
                "Case 23: employee dashboard devices_by_status must be empty, got {:?}",
                body["devices_by_status"]
            );
            assert_eq!(
                body["cartridge_by_status"].as_array().map(|a| a.len()),
                Some(0),
                "Case 23: employee dashboard cartridge_by_status must be empty, got {:?}",
                body["cartridge_by_status"]
            );
            assert_eq!(
                body["low_stock_count"], 0,
                "Case 23: employee dashboard low_stock_count must be 0, got {:?}",
                body["low_stock_count"]
            );
            assert_eq!(
                body["low_stock_models"].as_array().map(|a| a.len()),
                Some(0),
                "Case 23: employee dashboard low_stock_models must be empty, got {:?}",
                body["low_stock_models"]
            );
            assert_eq!(
                body["printer_online"], 0,
                "Case 23: employee dashboard printer_online must be 0, got {:?}",
                body["printer_online"]
            );
            assert_eq!(
                body["printer_offline"], 0,
                "Case 23: employee dashboard printer_offline must be 0, got {:?}",
                body["printer_offline"]
            );
            assert_eq!(
                body["printer_problematic"], 0,
                "Case 23: employee dashboard printer_problematic must be 0, got {:?}",
                body["printer_problematic"]
            );
            // request_counts_* are NOT asserted to an exact value here — the
            // employee-owned request created above affects these counts;
            // only presence-as-number is implied by the snake_case keys
            // existing in the deserialized body (any access above would have
            // panicked on a totally missing/null shape).
        }

        // =====================================================================
        // Case 24 (Manager/Admin regression): dashboard_get_all_widgets keeps
        // the full org-wide shape for Manager; requests_get/get_history
        // against the employee-owned request are NOT Forbidden for Manager.
        // =====================================================================
        {
            let (status, body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/dashboard_get_all_widgets",
                json!({ "period": null }),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 24: Manager → dashboard_get_all_widgets → expected 200, got {status}"
            );
            assert!(
                body.get("devices_by_status").is_some(),
                "Case 24: Manager dashboard response missing 'devices_by_status' key — \
                 org-wide shape must be preserved for Manager, got {body:?}"
            );
            assert!(
                body.get("cartridge_by_status").is_some(),
                "Case 24: Manager dashboard response missing 'cartridge_by_status' key — \
                 org-wide shape must be preserved for Manager, got {body:?}"
            );

            let get_payload = json!({ "id": employee_request.id });
            let (status, _body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/requests_get",
                get_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 24: Manager → requests_get (employee-owned id) → expected not 401/403, got {status}"
            );

            let (status, _body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/requests_get_history",
                get_payload,
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 24: Manager → requests_get_history (employee-owned id) → expected not 401/403, got {status}"
            );
        }

        // =====================================================================
        // Case 25/26: devices_export_csv — read-only data export, must be gated
        // (gap-closure: handler previously discarded _identity — D-GATE-02).
        // ExportCsvPayload = { filter: DeviceFilter }.
        // =====================================================================
        let devices_export_payload = json!({
            "filter": {
                "type_id": null,
                "place_id": null,
                "status_id": null,
                "state": null,
                "name_prefix": null,
                "include_deleted": false,
                "group_by_condition": false
            }
        });
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/devices_export_csv",
                devices_export_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 25: Employee → devices_export_csv (read export now gated — D-GATE-02) → expected 403, got {status}"
            );
        }
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/devices_export_csv",
                devices_export_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 26: Manager → devices_export_csv → expected not 401/403, got {status}"
            );
        }

        // =====================================================================
        // Case 27/28: dashboard_get_consumption_chart — org-wide consumption
        // analytics, must be gated (gap-closure — D-GATE-02/D-GATE-03).
        // GetConsumptionChartPayload = { window_months: u8 }.
        // =====================================================================
        let consumption_chart_payload = json!({ "windowMonths": 6 });
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/dashboard_get_consumption_chart",
                consumption_chart_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 27: Employee → dashboard_get_consumption_chart (org analytics gated — D-GATE-02/03) → expected 403, got {status}"
            );
        }
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/dashboard_get_consumption_chart",
                consumption_chart_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 28: Manager → dashboard_get_consumption_chart → expected not 401/403, got {status}"
            );
        }

        // =====================================================================
        // Case 29/30 (D-PRN-01, Plan 11-02): request_printer_options must stay
        // reachable by Employee (Action::CreateRequest gate, NOT ReadData/
        // ReadPrinters which Phase 10 closed for Employee) — regression guard
        // against this narrow read-endpoint accidentally being folded into
        // the ReadData gate in a future change.
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/request_printer_options",
                json!({}),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 29: Employee → request_printer_options (CreateRequest-gated, D-PRN-01) → expected 200, got {status}"
            );
        }
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/request_printer_options",
                json!({}),
                None,
            )
            .await;
            assert_eq!(
                status,
                StatusCode::UNAUTHORIZED,
                "Case 30: No session → request_printer_options → expected 401, got {status}"
            );
        }

        // =====================================================================
        // Case 31 (T-12-01, Plan 12-02): Employee → cartridges_transition →
        // 403 Forbidden. RBAC gate (authorize(&Action::MutateCartridges))
        // fires before any DB read, so cartridge_id: 1 need not exist —
        // same pattern as Case 5 (cartridges_create not validating model_id).
        // =====================================================================
        {
            let cartridges_transition_payload = json!({
                "payload": {
                    "op": "install",
                    "cartridge_id": 1,
                    "version": 1,
                    "date_utc": 1_700_000_000,
                    "given_by_name": "Тест",
                    "given_to_name": "Тест2",
                    "place_id": null
                }
            });
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/cartridges_transition",
                cartridges_transition_payload,
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 31: Employee → cartridges_transition → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 32 (T-12-01, Plan 12-02): Employee → requests_transition on
        // their OWN request → 403 Forbidden. authorize(&Action::TransitionRequests)
        // (Admin|Manager only) fires before any ownership check — Employee is
        // denied even on a request they own, unlike ReadRequests/CreateRequest
        // which are scoped-but-allowed for Employee.
        // =====================================================================
        {
            let requests_transition_payload = json!({
                "payload": {
                    "op": "accept",
                    "requestId": employee_request.id,
                    "version": employee_request.version,
                    "assignedToUserId": null
                }
            });
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/requests_transition",
                requests_transition_payload,
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 32: Employee → requests_transition (even on own request) → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Cases 33-35 (T-12-05-02, Plan 12-05) removed in Plan 13-02: the V029
        // per-device junction commands (printers_get_compatible_models,
        // printers_set_compatible_models, cartridge_models_set_compatible_devices)
        // no longer exist in either transport (Plan 13-01 dropped the table,
        // Plan 13-02 removed the service methods + their Tauri/HTTP wrappers).
        // A replacement read command (printers_get_compatible_aggregates, R4)
        // is planned for 13-03 and will get its own RBAC case there.
        // =====================================================================

        // =====================================================================
        // Case 36 (Plan 12-14, GAP-12-07/A4): Employee → requests_delete →
        // 403 Forbidden. authorize(&Action::DeleteRequests) (Admin|Manager
        // only) fires before any DB read, so id: 1 need not exist.
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/requests_delete",
                json!({ "id": 1, "version": 1 }),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 36: Employee → requests_delete → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 37 (Plan 12-14, GAP-12-07/A4): Manager → requests_delete on a
        // "completed" request → 200 OK. Delete must be allowed in ANY status,
        // not just "open" — drives a fresh request through accept→complete
        // via the service layer directly (transition() is already exercised
        // by Cases 31/32; this fixture only needs the end state).
        // =====================================================================
        {
            let to_complete = ctx
                .requests
                .create(
                    RequestCreateDto {
                        request_type: "free_form".to_string(),
                        printer_device_id: None,
                        cartridge_model_id: None,
                        category_id: None,
                        description: Some("to be completed then deleted".to_string()), client_request_id: None, },
                    &employee_identity,
                )
                .await
                .expect("create request for Case 37 fixture");

            let accepted = ctx
                .requests
                .transition(
                    trackly_app::dto::request::RequestTransitionPayload::Accept {
                        request_id: to_complete.id,
                        version: to_complete.version,
                        assigned_to_user_id: None,
                    },
                    &manager_identity,
                )
                .await
                .expect("accept Case 37 fixture");

            let completed = ctx
                .requests
                .transition(
                    trackly_app::dto::request::RequestTransitionPayload::Complete {
                        request_id: accepted.id,
                        version: accepted.version,
                        notes: None,
                        linked_cartridge_id: None,
                    },
                    &manager_identity,
                )
                .await
                .expect("complete Case 37 fixture");
            assert_eq!(completed.status, "completed");

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/requests_delete",
                json!({ "id": completed.id, "version": completed.version }),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 37: Manager → requests_delete (completed request) → expected 200, got {status}"
            );
        }

        // =====================================================================
        // Case 38 (Plan 12-14, GAP-12-07/A4): Employee (author) →
        // requests_cancel on their OWN "open" request → 200 OK, status
        // becomes "cancelled". Separate path from transition() (Case 32
        // proved transition() denies Employee outright).
        // =====================================================================
        {
            let (status, body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/requests_cancel",
                json!({ "id": employee_request.id, "version": employee_request.version }),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 38: Employee → requests_cancel (own open request) → expected 200, got {status}"
            );
            assert_eq!(
                body["status"], "cancelled",
                "Case 38: cancelled request's status should be \"cancelled\", got {:?}",
                body["status"]
            );
        }

        // =====================================================================
        // Case 39 (Plan 12-14, GAP-12-07/A4): Employee (not author) →
        // requests_cancel on the manager-owned "open" request → 403
        // Forbidden (BOLA — ownership check inside RequestService::cancel).
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/requests_cancel",
                json!({ "id": manager_request.id, "version": manager_request.version }),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 39: Employee → requests_cancel (manager-owned request) → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 40 (Plan 12-21, Round 5 gap closure, GAP-12-13): Employee →
        // printers_get_by_device_id → 403 Forbidden. authorize(&Action::ReadData)
        // (Admin|Manager only) fires before any DB read, so device_id: 1 need
        // not exist — same gate class as printers_get.
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/printers_get_by_device_id",
                json!({ "deviceId": 1 }),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 40: Employee → printers_get_by_device_id → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 41 (Plan 13-03): Employee → printers_get_compatible_aggregates
        // → 403 Forbidden. Same authorize(&Action::ReadData) gate as
        // printers_get/printers_get_by_device_id — replaces the deleted V029
        // per-device junction commands (Cases 33-35).
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/printers_get_compatible_aggregates",
                json!({ "deviceId": 1 }),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 41: Employee → printers_get_compatible_aggregates → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 89 (quick 261121-heg, N2): Employee → printers_get_readings →
        // 403 Forbidden. authorize(&Action::ReadData) срабатывает до чтения БД,
        // поэтому id: 1 существовать не обязан — тот же класс, что printers_get.
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/printers_get_readings",
                json!({ "id": 1 }),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 89: Employee → printers_get_readings → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 42 (Plan 19-04, ACT-02 transports): Employee session →
        // POST /api/v1/acts_update → 403 Forbidden. RBAC (Action::MutateActs)
        // must reject before any act lookup — id/expected_version don't need
        // to reference a real row.
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/acts_update",
                act_update_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 42: Employee → acts_update → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 43 (Plan 22-03, ACT-03 transports): Employee session →
        // POST /api/v1/acts_update_return → 403 Forbidden. Same
        // authorize(&Action::MutateActs) gate as acts_update/acts_return/
        // acts_delete — RBAC must reject before any act lookup.
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/acts_update_return",
                act_update_return_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 43: Employee → acts_update_return → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 44 (quick 260819-wq5): Employee session →
        // POST /api/v1/settings_set_low_stock_basis → 403 Forbidden. Same
        // authorize(&Action::ManageSettings) gate as settings_set_low_stock_threshold.
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/settings_set_low_stock_basis",
                json!({"basis": "printer_model"}),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 44: Employee → settings_set_low_stock_basis → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 49 (Phase 39.1 Plan 02): Employee session → POST
        // /api/v1/settings_set_place_path_defaults → 403 Forbidden. Same
        // authorize(&Action::ManageSettings) gate as
        // settings_set_low_stock_basis/settings_set_low_stock_threshold.
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/settings_set_place_path_defaults",
                json!({"patch": {"variant": "ends", "sep_ends": " // ", "sep_last_two": " / "}}),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 49: Employee → settings_set_place_path_defaults → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 50 (Phase 39.1 Plan 07): Employee session → POST
        // /api/v1/places_set_path_variant → 403 Forbidden.
        // authorize(&Action::MutatePlaces) — D-12: та же семантика прав, что
        // places_rename, НЕ Action::ManageSettings.
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_set_path_variant",
                json!({"id": 1, "pathVariantOverride": "ends", "version": 1}),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 50: Employee → places_set_path_variant → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 45 (Phase 39 Plan 12, T-39-12-01): Manager session (HTTP) →
        // all seven places_* mutations → 403 Forbidden. authorize(&Action::
        // MutatePlaces) is the FIRST line of every PlaceService mutation
        // method AND of every build_places_* helper (belt-and-suspenders),
        // so a nonexistent id/version is fine — the gate fires before any
        // DB lookup, same pattern as Case 5 (cartridges_create) / Case 31
        // (cartridges_transition).
        //
        // Седьмая проверка (places_set_path_variant) добавлена фазой 39.2 по
        // IN-02: гейт тот же — Action::MutatePlaces, — но до неё Manager на
        // этой мутации не проверялся вообще, и её ослабление до Admin|Manager
        // прошло бы мимо матрицы. Employee на ней покрыт Case 50.
        // =====================================================================
        {
            let create_payload = json!({
                "place": {
                    "parent_id": null,
                    "kind": "room",
                    "name": "D-20 Manager probe",
                    "level": null,
                    "is_storage": false,
                    "sort_order": null,
                    "notes": null
                }
            });
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_create",
                create_payload,
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 45: Manager → places_create → expected 403 (D-20 Admin-only), got {status}"
            );

            let rename_payload = json!({ "id": 1, "name": "Renamed", "version": 1 });
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_rename",
                rename_payload,
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 45: Manager → places_rename → expected 403 (D-20 Admin-only), got {status}"
            );

            let move_payload = json!({ "id": 1, "newParentId": null, "version": 1 });
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_move",
                move_payload,
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 45: Manager → places_move → expected 403 (D-20 Admin-only), got {status}"
            );

            let archive_payload = json!({ "id": 1, "version": 1 });
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_archive",
                archive_payload,
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 45: Manager → places_archive → expected 403 (D-20 Admin-only), got {status}"
            );

            let unarchive_payload = json!({ "id": 1, "version": 1 });
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_unarchive",
                unarchive_payload,
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 45: Manager → places_unarchive → expected 403 (D-20 Admin-only), got {status}"
            );

            let delete_payload = json!({ "id": 1, "version": 1 });
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_delete",
                delete_payload,
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 45: Manager → places_delete → expected 403 (D-20 Admin-only), got {status}"
            );

            let set_path_variant_payload =
                json!({ "id": 1, "pathVariantOverride": "ends", "version": 1 });
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_set_path_variant",
                set_path_variant_payload,
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 45: Manager → places_set_path_variant → expected 403 (D-20 Admin-only, \
                 IN-02), got {status}"
            );
        }

        // =====================================================================
        // Case 51 (Phase 39.2 Plan 03, IN-02): Manager session (HTTP) → POST
        // /api/v1/settings_set_place_path_defaults → 403 Forbidden.
        // authorize(&Action::ManageSettings) — Admin-only, как и у соседних
        // settings_set_low_stock_*. Симметрично Case 49 (тот же эндпоинт,
        // Employee): гейт был покрыт только на одной роли, поэтому его
        // ослабление до Admin|Manager матрица бы не заметила.
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/settings_set_place_path_defaults",
                json!({"patch": {"variant": "ends", "sep_ends": " // ", "sep_last_two": " / "}}),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 51: Manager → settings_set_place_path_defaults → expected 403 \
                 (Action::ManageSettings, IN-02), got {status}"
            );
        }

        // =====================================================================
        // Case 46 (Phase 39 Plan 12, T-39-12-02): Manager session (HTTP) →
        // places_list_all / places_get → not 401/403. Proves the D-20 split
        // is precise: Manager CAN read places, only mutation is denied
        // (Case 45).
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_list_all",
                json!({ "includeArchived": false }),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 46: Manager → places_list_all → expected 200, got {status}"
            );

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_get",
                json!({ "id": 1 }),
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 46: Manager → places_get → expected not 401/403, got {status}"
            );
        }

        // =====================================================================
        // Case 47 (Phase 39 Plan 12, T-39-12-02): Employee session (HTTP) →
        // places_list_all / places_get → 403 Forbidden (Action::ReadPlaces
        // denies Employee, Admin|Manager only).
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_list_all",
                json!({ "includeArchived": false }),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 47: Employee → places_list_all → expected 403, got {status}"
            );

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_get",
                json!({ "id": 1 }),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 47: Employee → places_get → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 48 (Phase 39 Plan 12, T-39-12-01): Manager Identity (Tauri
        // path) → build_places_* helpers called directly — the exact
        // function every #[tauri::command] wrapper delegates to after
        // resolve_tauri_identity — → Err(AppError::Forbidden) for all seven
        // mutations, mirroring Case 45 on the second transport (mirrors the
        // devices_http_smoke.rs precedent of exercising build_devices_*
        // directly as "the Tauri path").
        //
        // Седьмая мутация (set_path_variant) добавлена быстрозадачей 260901-qj7,
        // закрывающей остаток IN-02: Фаза 39.2 расширила только Case 45 (HTTP),
        // оставив здесь асимметрию. Право и тогда было покрыто — authorize()
        // стоит первой строкой ВНУТРИ build_places_set_path_variant, а оба
        // транспорта лишь делегируют, — но именно на случай, если Tauri-команда
        // однажды перестанет делегировать, этот кейс и заводится.
        // =====================================================================
        {
            let manager_id = Identity {
                user_id: Some(manager_dto.id),
                role: Role::Manager,
            };

            let new_place = PlaceNewDto {
                parent_id: None,
                kind: "room".to_string(),
                name: "D-20 Tauri-path Manager probe".to_string(),
                level: None,
                is_storage: false,
                sort_order: None,
                notes: None,
            };
            let result = build_places_create(&ctx, &manager_id, new_place).await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 48: Manager (Tauri path) → build_places_create → expected \
                 Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_places_rename(&ctx, &manager_id, 1, "Renamed".to_string(), 1).await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 48: Manager (Tauri path) → build_places_rename → expected \
                 Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_places_move(&ctx, &manager_id, 1, None, 1).await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 48: Manager (Tauri path) → build_places_move → expected \
                 Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_places_archive(&ctx, &manager_id, 1, 1).await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 48: Manager (Tauri path) → build_places_archive → expected \
                 Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_places_unarchive(&ctx, &manager_id, 1, 1).await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 48: Manager (Tauri path) → build_places_unarchive → expected \
                 Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_places_delete(&ctx, &manager_id, 1, 1).await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 48: Manager (Tauri path) → build_places_delete → expected \
                 Err(AppError::Forbidden), got {result:?}"
            );

            let result =
                build_places_set_path_variant(&ctx, &manager_id, 1, Some("ends".to_string()), 1)
                    .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 48: Manager (Tauri path) → build_places_set_path_variant → expected \
                 Err(AppError::Forbidden), got {result:?}"
            );
        }

        // Cases 52/53 (R8-02, quick 261123-vn3): эндпоинт `place_movements_get_timeline`
        // удалён вместе с маршрутом и Tauri-командой; ворота ReadPlaces для ленты места
        // держит `history_get_timeline`.

        // =====================================================================
        // Case 54 (Phase 40 Plan 14, HST-04, D-12/IN-02): Manager session
        // (HTTP) → POST /api/v1/reports_list_movements → 200; Employee
        // session (HTTP) → same endpoint → 403 Forbidden.
        // `build_reports_list_movements` (Plan 40-12) gates on
        // `Action::ReadPlaces` — the one report in the whole 13-report
        // family that diverges from `Action::ReadData` (see Case 55's Tauri
        // variant, which asserts the divergence explicitly).
        // =====================================================================
        let movements_filter_json = json!({
            "date_from_utc": null,
            "date_to_utc": null,
            "place_id": null,
            "from_place_id": null,
            "to_place_id": null,
            "status_id": null,
            "type_id": null,
            "act_type": null,
            "model_id": null,
            "color": null,
            "search": null,
            "request_category_filter": null,
            "is_storage": null
        });
        let movements_period_json = json!({
            "mode": "range",
            "year": null,
            "month": null,
            "date_from": "2000-01-01",
            "date_to": "2099-12-31"
        });
        {
            let movements_payload = json!({
                "filter": movements_filter_json.clone(),
                "period": movements_period_json.clone()
            });

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/reports_list_movements",
                movements_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 54: Manager → reports_list_movements → expected 200, got {status}"
            );

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/reports_list_movements",
                movements_payload,
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 54: Employee → reports_list_movements → expected 403 \
                 (Action::ReadPlaces, D-12), got {status}"
            );
        }

        // =====================================================================
        // Case 55 (Phase 40 Plan 14, HST-04, D-12/IN-02): Manager Identity
        // (Tauri path) → build_reports_list_movements → Ok; Employee
        // Identity → same call → Err(AppError::Forbidden). Explicitly
        // asserted against `Action::ReadPlaces` semantics (Admin|Manager) —
        // NOT `Action::ReadData`, which every other `build_reports_list_*`
        // uses — making the deliberate divergence visible in the test
        // itself, not just in the source comment on
        // `build_reports_list_movements`.
        // =====================================================================
        {
            let manager_id = Identity {
                user_id: Some(manager_dto.id),
                role: Role::Manager,
            };
            let employee_id = Identity {
                user_id: Some(employee_dto.id),
                role: Role::Employee,
            };
            let period = PeriodDto {
                mode: "range".to_string(),
                year: None,
                month: None,
                date_from: Some("2000-01-01".to_string()),
                date_to: Some("2099-12-31".to_string()),
            };

            let result = build_reports_list_movements(
                &ctx,
                &manager_id,
                ReportFilter::default(),
                period.clone(),
            )
            .await;
            assert!(
                result.is_ok(),
                "Case 55: Manager (Tauri path) → build_reports_list_movements → expected Ok \
                 (Action::ReadPlaces, D-12 — NOT Action::ReadData like every sibling report), \
                 got {result:?}"
            );

            let result =
                build_reports_list_movements(&ctx, &employee_id, ReportFilter::default(), period)
                    .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 55: Employee (Tauri path) → build_reports_list_movements → expected \
                 Err(AppError::Forbidden), got {result:?}"
            );
        }

        // =====================================================================
        // Case 56 (Phase 40 Plan 14, HST-04, D-12/IN-02): Manager session
        // (HTTP) → POST /api/v1/reports_export_csv and
        // /api/v1/reports_export_pdf with reportType: "movements" → 200;
        // Employee session (HTTP) → same two endpoints → 403 Forbidden. Both
        // handlers delegate to build_reports_export_csv/
        // build_reports_export_pdf, which gate on `Action::ReadData`
        // (unchanged, zero new export code per D-26) — currently the same
        // Admin|Manager/Employee-denied role split as `Action::ReadPlaces`,
        // so Manager-allow/Employee-deny holds for the movements report type
        // as well.
        // =====================================================================
        {
            let export_csv_payload = json!({
                "reportType": "movements",
                "filter": movements_filter_json.clone(),
                "period": movements_period_json.clone()
            });

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/reports_export_csv",
                export_csv_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 56: Manager → reports_export_csv (movements) → expected 200, got {status}"
            );

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/reports_export_csv",
                export_csv_payload,
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 56: Employee → reports_export_csv (movements) → expected 403, got {status}"
            );

            let export_pdf_payload = json!({
                "reportType": "movements",
                "filter": movements_filter_json.clone(),
                "period": movements_period_json.clone()
            });

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/reports_export_pdf",
                export_pdf_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 56: Manager → reports_export_pdf (movements) → expected 200, got {status}"
            );

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/reports_export_pdf",
                export_pdf_payload,
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 56: Employee → reports_export_pdf (movements) → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 57 (Phase 40 Plan 14, HST-04, D-12/IN-02): Manager Identity
        // (Tauri path) → build_reports_export_csv / build_reports_export_pdf
        // with report_type "movements" → Ok; Employee Identity → same two
        // calls → Err(AppError::Forbidden). Mirrors Case 56 on the second
        // transport.
        // =====================================================================
        {
            let manager_id = Identity {
                user_id: Some(manager_dto.id),
                role: Role::Manager,
            };
            let employee_id = Identity {
                user_id: Some(employee_dto.id),
                role: Role::Employee,
            };
            let period = PeriodDto {
                mode: "range".to_string(),
                year: None,
                month: None,
                date_from: Some("2000-01-01".to_string()),
                date_to: Some("2099-12-31".to_string()),
            };

            let result = build_reports_export_csv(
                &ctx,
                &manager_id,
                "movements".to_string(),
                ReportFilter::default(),
                Some(period.clone()),
            )
            .await;
            assert!(
                result.is_ok(),
                "Case 57: Manager (Tauri path) → build_reports_export_csv (movements) → \
                 expected Ok, got {result:?}"
            );

            let result = build_reports_export_csv(
                &ctx,
                &employee_id,
                "movements".to_string(),
                ReportFilter::default(),
                Some(period.clone()),
            )
            .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 57: Employee (Tauri path) → build_reports_export_csv (movements) → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_reports_export_pdf(
                &ctx,
                &manager_id,
                "movements".to_string(),
                ReportFilter::default(),
                Some(period.clone()),
            )
            .await;
            assert!(
                result.is_ok(),
                "Case 57: Manager (Tauri path) → build_reports_export_pdf (movements) → \
                 expected Ok, got {result:?}"
            );

            let result = build_reports_export_pdf(
                &ctx,
                &employee_id,
                "movements".to_string(),
                ReportFilter::default(),
                Some(period),
            )
            .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 57: Employee (Tauri path) → build_reports_export_pdf (movements) → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );
        }

        // =====================================================================
        // Case 58 (Phase 40 Plan 14, HST-01, D-13/IN-02): Manager session
        // (HTTP) → POST /api/v1/places_move_subtree_contents on an empty
        // subtree → 200 OK (D-13 reuses `Action::MutateDevices` +
        // `Action::MutateCartridges`, both Admin|Manager — deliberately NOT
        // `Action::MutatePlaces`, which would incorrectly deny Manager per
        // D-20); Employee session (HTTP) → same endpoint → 403 Forbidden. A
        // nonexistent root_id is fine — `list_subtree_contents`'s recursive
        // CTE simply returns zero rows, so the call still reaches a genuine
        // success path (Ok(0)), not an unrelated error the Employee-deny
        // half would be riding on.
        // =====================================================================
        {
            let bulk_move_payload = json!({
                "rootId": 1,
                "targetPlaceId": 1,
                "note": null
            });

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_move_subtree_contents",
                bulk_move_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 58: Manager → places_move_subtree_contents → expected 200, got {status}"
            );

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/places_move_subtree_contents",
                bulk_move_payload,
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 58: Employee → places_move_subtree_contents → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 59 (Phase 40 Plan 14, HST-01, D-13/IN-02): Manager Identity
        // (Tauri path) → build_places_move_subtree_contents → Ok; Employee
        // Identity → same call → Err(AppError::Forbidden). Mirrors Case 58
        // on the second transport.
        // =====================================================================
        {
            let manager_id = Identity {
                user_id: Some(manager_dto.id),
                role: Role::Manager,
            };
            let employee_id = Identity {
                user_id: Some(employee_dto.id),
                role: Role::Employee,
            };

            let result =
                build_places_move_subtree_contents(&ctx, &manager_id, 1, 1, None).await;
            assert!(
                result.is_ok(),
                "Case 59: Manager (Tauri path) → build_places_move_subtree_contents → \
                 expected Ok, got {result:?}"
            );

            let result =
                build_places_move_subtree_contents(&ctx, &employee_id, 1, 1, None).await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 59: Employee (Tauri path) → build_places_move_subtree_contents → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );
        }

        // =====================================================================
        // Case 60: Employee session → POST /api/v1/cartridges_operation_default_place
        // → 403 Forbidden (Plan 40-30, HST-01)
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/cartridges_operation_default_place",
                operation_default_place_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 60: Employee → cartridges_operation_default_place → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 61: Manager session → POST /api/v1/cartridges_operation_default_place
        // → not 401/403 (200)
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/cartridges_operation_default_place",
                operation_default_place_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 61: Manager → cartridges_operation_default_place → expected not 401/403, got {status}"
            );
        }

        // =====================================================================
        // Case 62: Employee session → POST /api/v1/cartridges_to_refill_last_send
        // → 403 Forbidden (Plan 40-33, HST-01, UAT4-02)
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/cartridges_to_refill_last_send",
                json!({}),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 62: Employee → cartridges_to_refill_last_send → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 63: Manager session → POST /api/v1/cartridges_to_refill_last_send
        // → not 401/403 (200)
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/cartridges_to_refill_last_send",
                json!({}),
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 63: Manager → cartridges_to_refill_last_send → expected not 401/403, got {status}"
            );
        }

        // =====================================================================
        // Case 63a/63b (WARNING-01 фазы 40, quick 261123-vn3): Tauri-половина Cases 60-63 —
        // `build_cartridges_operation_default_place` / `build_cartridges_to_refill_last_send`
        // (функции, которые делегируют Tauri-обёртки). Employee → Forbidden, Manager → не
        // Forbidden: инвариант T-40-28 «оба транспорта» для двух поздних эндпоинтов.
        // =====================================================================
        {
            let manager_id = Identity {
                user_id: Some(manager_dto.id),
                role: Role::Manager,
            };
            let employee_id = Identity {
                user_id: Some(employee_dto.id),
                role: Role::Employee,
            };

            let result = build_cartridges_operation_default_place(
                &ctx,
                &employee_id,
                "from_refill".to_string(),
                None,
            )
            .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 63a: Employee (Tauri path) → build_cartridges_operation_default_place → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );
            let result = build_cartridges_operation_default_place(
                &ctx,
                &manager_id,
                "from_refill".to_string(),
                None,
            )
            .await;
            assert!(
                !matches!(result, Err(AppError::Forbidden)),
                "Case 63a: Manager (Tauri path) → build_cartridges_operation_default_place → \
                 expected not Forbidden, got {result:?}"
            );

            let result = build_cartridges_to_refill_last_send(&ctx, &employee_id).await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 63b: Employee (Tauri path) → build_cartridges_to_refill_last_send → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );
            let result = build_cartridges_to_refill_last_send(&ctx, &manager_id).await;
            assert!(
                !matches!(result, Err(AppError::Forbidden)),
                "Case 63b: Manager (Tauri path) → build_cartridges_to_refill_last_send → \
                 expected not Forbidden, got {result:?}"
            );
        }

        // =====================================================================
        // Case 64 (Phase 40.2 Plan 05, T-40.2-09): Admin session (HTTP) →
        // number_templates_create → 200 OK; number_templates_update_mask /
        // number_templates_delete on the just-created id → 200 OK;
        // number_templates_list → 200 OK. Group A, Admin allowed on all four.
        // =====================================================================
        {
            let (status, body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/number_templates_create",
                number_template_create_payload.clone(),
                Some(&admin_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 64: Admin → number_templates_create → expected 200, got {status}"
            );
            let created_id = body["id"].as_i64().expect("created template id");

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/number_templates_update_mask",
                json!({ "id": created_id, "mask": "RBAC64-UPD-[XXXX]", "version": 1 }),
                Some(&admin_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 64: Admin → number_templates_update_mask → expected 200, got {status}"
            );

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/number_templates_delete",
                json!({ "id": created_id }),
                Some(&admin_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 64: Admin → number_templates_delete → expected 200, got {status}"
            );

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/number_templates_list",
                number_template_list_payload.clone(),
                Some(&admin_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 64: Admin → number_templates_list → expected 200, got {status}"
            );
        }

        // =====================================================================
        // Case 65 (mirrors Case 64 on the Tauri path): Admin Identity →
        // build_number_templates_create/_update_mask/_delete/_list → Ok for
        // all four.
        // =====================================================================
        {
            let admin_id = Identity {
                user_id: Some(admin_dto.id),
                role: Role::Admin,
            };

            let created = build_number_templates_create(
                &ctx,
                &admin_id,
                TemplateTypeDto::DeviceInventory,
                "RBAC65-[XXXX]".to_string(),
            )
            .await
            .expect("Case 65: Admin (Tauri path) → build_number_templates_create → expected Ok");

            let updated = build_number_templates_update_mask(
                &ctx,
                &admin_id,
                created.id,
                "RBAC65-UPD-[XXXX]".to_string(),
                created.version,
            )
            .await;
            assert!(
                updated.is_ok(),
                "Case 65: Admin (Tauri path) → build_number_templates_update_mask → \
                 expected Ok, got {updated:?}"
            );

            let deleted = build_number_templates_delete(&ctx, &admin_id, created.id).await;
            assert!(
                deleted.is_ok(),
                "Case 65: Admin (Tauri path) → build_number_templates_delete → \
                 expected Ok, got {deleted:?}"
            );

            let listed = build_number_templates_list(&ctx, &admin_id, None).await;
            assert!(
                listed.is_ok(),
                "Case 65: Admin (Tauri path) → build_number_templates_list → \
                 expected Ok, got {listed:?}"
            );
        }

        // =====================================================================
        // Case 66 (Phase 40.2 Plan 05, T-40.2-09 — THE Pitfall 3 regression
        // test): Manager session (HTTP) → number_templates_create/
        // _update_mask/_delete/_list → 403 Forbidden for all four. Manager
        // passes every other Mutate* gate in this matrix — this is the ONE
        // family where Manager must be denied (Action::ManageSettings,
        // Admin-only).
        // =====================================================================
        {
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/number_templates_create",
                number_template_create_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 66: Manager → number_templates_create → expected 403, got {status}"
            );

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/number_templates_update_mask",
                number_template_update_mask_dummy_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 66: Manager → number_templates_update_mask → expected 403, got {status}"
            );

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/number_templates_delete",
                number_template_delete_dummy_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 66: Manager → number_templates_delete → expected 403, got {status}"
            );

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/number_templates_list",
                number_template_list_payload.clone(),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 66: Manager → number_templates_list → expected 403, got {status}"
            );
        }

        // =====================================================================
        // Case 67 (mirrors Case 66 on the Tauri path): Manager Identity →
        // build_number_templates_create/_update_mask/_delete/_list →
        // Err(AppError::Forbidden) for all four.
        // =====================================================================
        {
            let manager_id = Identity {
                user_id: Some(manager_dto.id),
                role: Role::Manager,
            };

            let result = build_number_templates_create(
                &ctx,
                &manager_id,
                TemplateTypeDto::DeviceInventory,
                "RBAC67-[XXXX]".to_string(),
            )
            .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 67: Manager (Tauri path) → build_number_templates_create → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_number_templates_update_mask(
                &ctx,
                &manager_id,
                999999,
                "RBAC67-UPD-[XXXX]".to_string(),
                1,
            )
            .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 67: Manager (Tauri path) → build_number_templates_update_mask → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_number_templates_delete(&ctx, &manager_id, 999999).await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 67: Manager (Tauri path) → build_number_templates_delete → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_number_templates_list(&ctx, &manager_id, None).await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 67: Manager (Tauri path) → build_number_templates_list → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );
        }

        // =====================================================================
        // Case 68 (Phase 40.2 Plan 05): Employee session (HTTP) → all 4
        // Group A endpoints AND 4 Group B endpoints (context=device_create)
        // → 403 Forbidden for all eight. HTTP-маршрут contexts_set удалён
        // quick 261121-hei (INT-11); его гейт держит Tauri-кейс 69.
        // =====================================================================
        {
            let group_a: &[(&str, serde_json::Value)] = &[
                (
                    "/api/v1/number_templates_create",
                    number_template_create_payload.clone(),
                ),
                (
                    "/api/v1/number_templates_update_mask",
                    number_template_update_mask_dummy_payload.clone(),
                ),
                (
                    "/api/v1/number_templates_delete",
                    number_template_delete_dummy_payload.clone(),
                ),
                (
                    "/api/v1/number_templates_list",
                    number_template_list_payload.clone(),
                ),
            ];
            for (uri, payload) in group_a {
                let status =
                    post_with_cookie(new_app!(), uri, payload.clone(), Some(&employee_cookie))
                        .await;
                assert_eq!(
                    status,
                    StatusCode::FORBIDDEN,
                    "Case 68: Employee → {uri} (Group A) → expected 403, got {status}"
                );
            }

            let group_b: &[(&str, serde_json::Value)] = &[
                (
                    "/api/v1/number_templates_list_by_context",
                    number_template_list_by_context_device_payload.clone(),
                ),
                (
                    "/api/v1/number_templates_peek_next",
                    number_template_peek_next_device_payload.clone(),
                ),
                (
                    "/api/v1/number_template_contexts_get",
                    number_template_contexts_get_device_payload.clone(),
                ),
                (
                    "/api/v1/number_templates_is_occupied",
                    number_template_is_occupied_device_payload.clone(),
                ),
            ];
            for (uri, payload) in group_b {
                let status =
                    post_with_cookie(new_app!(), uri, payload.clone(), Some(&employee_cookie))
                        .await;
                assert_eq!(
                    status,
                    StatusCode::FORBIDDEN,
                    "Case 68: Employee → {uri} (Group B, context=device_create) → \
                     expected 403, got {status}"
                );
            }
        }

        // =====================================================================
        // Case 69 (mirrors Case 68 on the Tauri path): Employee Identity →
        // build_number_templates_* for the same nine → Err(AppError::Forbidden).
        // =====================================================================
        {
            let employee_id = Identity {
                user_id: Some(employee_dto.id),
                role: Role::Employee,
            };

            let result = build_number_templates_create(
                &ctx,
                &employee_id,
                TemplateTypeDto::DeviceInventory,
                "RBAC69-[XXXX]".to_string(),
            )
            .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 69: Employee (Tauri) → build_number_templates_create → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_number_templates_update_mask(
                &ctx,
                &employee_id,
                999999,
                "RBAC69-UPD-[XXXX]".to_string(),
                1,
            )
            .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 69: Employee (Tauri) → build_number_templates_update_mask → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_number_templates_delete(&ctx, &employee_id, 999999).await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 69: Employee (Tauri) → build_number_templates_delete → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_number_templates_list(&ctx, &employee_id, None).await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 69: Employee (Tauri) → build_number_templates_list → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_number_templates_list_by_context(
                &ctx,
                &employee_id,
                TemplateContextDto::DeviceCreate,
            )
            .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 69: Employee (Tauri) → build_number_templates_list_by_context → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_number_templates_peek_next(
                &ctx,
                &employee_id,
                999999,
                TemplateContextDto::DeviceCreate,
            )
            .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 69: Employee (Tauri) → build_number_templates_peek_next → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_number_template_contexts_get(
                &ctx,
                &employee_id,
                TemplateContextDto::DeviceCreate,
            )
            .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 69: Employee (Tauri) → build_number_template_contexts_get → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_number_template_contexts_set(
                &ctx,
                &employee_id,
                TemplateContextDto::DeviceCreate,
                None,
            )
            .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 69: Employee (Tauri) → build_number_template_contexts_set → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );

            let result = build_number_templates_is_occupied(
                &ctx,
                &employee_id,
                TemplateContextDto::DeviceCreate,
                "RBAC-69-CANDIDATE".to_string(),
                None,
            )
            .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "Case 69: Employee (Tauri) → build_number_templates_is_occupied → \
                 expected Err(AppError::Forbidden), got {result:?}"
            );
        }

        // =====================================================================
        // Case 70 (Phase 40.2 Plan 05): Manager session (HTTP) →
        // number_templates_list_by_context with context=device_create /
        // act_create / cartridge_create → not 401/403 for all three — proves
        // each `action_for_context` branch independently grants Manager
        // access to their own popup's template menu.
        // =====================================================================
        {
            for (label, payload) in [
                (
                    "device_create",
                    number_template_list_by_context_device_payload.clone(),
                ),
                (
                    "act_create",
                    number_template_list_by_context_act_payload.clone(),
                ),
                (
                    "cartridge_create",
                    number_template_list_by_context_cartridge_payload.clone(),
                ),
            ] {
                let status = post_with_cookie(
                    new_app!(),
                    "/api/v1/number_templates_list_by_context",
                    payload,
                    Some(&manager_cookie),
                )
                .await;
                assert!(
                    status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                    "Case 70: Manager → number_templates_list_by_context (context={label}) \
                     → expected not 401/403, got {status}"
                );
            }
        }

        // =====================================================================
        // Case 71 (mirrors Case 70 on the Tauri path): Manager Identity →
        // build_number_templates_list_by_context for the same three
        // contexts → Ok.
        // =====================================================================
        {
            let manager_id = Identity {
                user_id: Some(manager_dto.id),
                role: Role::Manager,
            };

            for (label, context) in [
                ("device_create", TemplateContextDto::DeviceCreate),
                ("act_create", TemplateContextDto::ActCreate),
                ("cartridge_create", TemplateContextDto::CartridgeCreate),
            ] {
                let result =
                    build_number_templates_list_by_context(&ctx, &manager_id, context).await;
                assert!(
                    result.is_ok(),
                    "Case 71: Manager (Tauri) → build_number_templates_list_by_context \
                     (context={label}) → expected Ok, got {result:?}"
                );
            }
        }

        // =====================================================================
        // Case 72 (Phase 40.2 Plan 05): Admin session (HTTP) → same three
        // contexts → not 401/403 (Admin has every Mutate* right too).
        // =====================================================================
        {
            for (label, payload) in [
                (
                    "device_create",
                    number_template_list_by_context_device_payload.clone(),
                ),
                (
                    "act_create",
                    number_template_list_by_context_act_payload.clone(),
                ),
                (
                    "cartridge_create",
                    number_template_list_by_context_cartridge_payload.clone(),
                ),
            ] {
                let status = post_with_cookie(
                    new_app!(),
                    "/api/v1/number_templates_list_by_context",
                    payload,
                    Some(&admin_cookie),
                )
                .await;
                assert!(
                    status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                    "Case 72: Admin → number_templates_list_by_context (context={label}) \
                     → expected not 401/403, got {status}"
                );
            }
        }

        // =====================================================================
        // Case 73 (mirrors Case 72 on the Tauri path): Admin Identity →
        // build_number_templates_list_by_context for the same three
        // contexts → Ok.
        // =====================================================================
        {
            let admin_id = Identity {
                user_id: Some(admin_dto.id),
                role: Role::Admin,
            };

            for (label, context) in [
                ("device_create", TemplateContextDto::DeviceCreate),
                ("act_create", TemplateContextDto::ActCreate),
                ("cartridge_create", TemplateContextDto::CartridgeCreate),
            ] {
                let result =
                    build_number_templates_list_by_context(&ctx, &admin_id, context).await;
                assert!(
                    result.is_ok(),
                    "Case 73: Admin (Tauri) → build_number_templates_list_by_context \
                     (context={label}) → expected Ok, got {result:?}"
                );
            }
        }

        // =====================================================================
        // Case 74 (Phase 40.2 Plan 08, NUM-09): Manager → POST /api/v1/
        // devices_create_single_with_number_check → not 401/403; Employee →
        // 403. Continues this file's own numbering (last used: 73).
        // =====================================================================
        {
            let create_single_payload = json!({
                "device": {
                    "type_id": 1,
                    "name": "RBAC74 Device",
                    "inventory_no": null,
                    "serial_no": null,
                    "model": null,
                    "specs": null,
                    "kit": null,
                    "state": null,
                    "place_id": null,
                    "status_id": 1
                },
                "numberInput": {
                    "value": "RBAC74-000001",
                    "templateId": null,
                    "confirmMismatch": false,
                    "confirmScriptMix": false
                },
                "context": "device_create"
            });

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/devices_create_single_with_number_check",
                create_single_payload.clone(),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 74: Employee → devices_create_single_with_number_check → \
                 expected 403, got {status}"
            );

            let status = post_with_cookie(
                new_app!(),
                "/api/v1/devices_create_single_with_number_check",
                create_single_payload,
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 74: Manager → devices_create_single_with_number_check → \
                 expected not 401/403, got {status}"
            );
        }

        // =====================================================================
        // Case 75 (Phase 40.2 Plan 08, NUM-09): Manager → devices_update with
        // a number already occupied by ANOTHER live device → rejected. This
        // is NOT an RBAC gate — Manager legitimately has MutateDevices — it
        // proves the occupied-number business rule applies regardless of
        // role, mirroring this file's own Case 66's "Manager cannot bypass
        // via role" precedent for a different endpoint family.
        // =====================================================================
        {
            let manager_id = Identity {
                user_id: Some(manager_dto.id),
                role: Role::Manager,
            };

            let device1 = build_devices_create(
                &ctx,
                &manager_id,
                DeviceNew {
                    type_id: 1,
                    name: "RBAC75 Device 1".to_string(),
                    inventory_no: Some("RBAC75-000001".to_string()),
                    serial_no: None,
                    model: None,
                    specs: None,
                    kit: None,
                    state: None,
                    place_id: None,
                    status_id: 1,
                    origin_group_id: None,
                },
            )
            .await
            .expect("Case 75: create device 1")
            .expect_created("Case 75: create device 1");

            let device2 = build_devices_create(
                &ctx,
                &manager_id,
                DeviceNew {
                    type_id: 1,
                    name: "RBAC75 Device 2".to_string(),
                    inventory_no: Some("RBAC75-000002".to_string()),
                    serial_no: None,
                    model: None,
                    specs: None,
                    kit: None,
                    state: None,
                    place_id: None,
                    status_id: 1,
                    origin_group_id: None,
                },
            )
            .await
            .expect("Case 75: create device 2")
            .expect_created("Case 75: create device 2");

            let result = build_devices_update(
                &ctx,
                &manager_id,
                device2.id,
                device2.version,
                DevicePatch {
                    number_input: Some(DeviceNumberEditInput {
                        value: "RBAC75-000001".to_string(),
                        confirm_script_mix: false,
                    }),
                    ..Default::default()
                },
            )
            .await;
            match result {
                Err(AppError::Conflict { .. }) => {}
                other => panic!(
                    "Case 75: Manager → devices_update to an occupied number → \
                     expected Err(Conflict), got {other:?}"
                ),
            }

            // Self-check: device1 (the occupant) is unaffected by the rejected rename.
            assert_eq!(device1.inventory_no.as_deref(), Some("RBAC75-000001"));
        }

        // =====================================================================
        // Case 87 (Phase 41.13 Plan 04, PGR-03, T-41.13-14/16): запись USB-хоста
        // принтера доступна ровно тем, у кого MutateDevices. Employee -> 403 и на
        // devices_update, и на devices_create_single_with_number_check с хостом;
        // Manager получает JSON-ошибку валидации (code VALIDATION,
        // details.field usb_host_device_id), а НЕ index.html: проверка ТЕЛА, не
        // только статуса, потому что SPA-fallback прячет забытые маршруты.
        // =====================================================================
        {
            let manager_id = Identity {
                user_id: Some(manager_dto.id),
                role: Role::Manager,
            };
            let host = build_devices_create(
                &ctx,
                &manager_id,
                DeviceNew {
                    type_id: 1,
                    name: "RBAC87 Рабочая станция А".to_string(),
                    inventory_no: None,
                    serial_no: None,
                    model: None,
                    specs: None,
                    kit: None,
                    state: None,
                    place_id: None,
                    status_id: 1,
                    origin_group_id: None,
                },
            )
            .await
            .expect("Case 87: create host")
            .expect_created("Case 87: create host");
            let printer = build_devices_create(
                &ctx,
                &manager_id,
                DeviceNew {
                    type_id: 2,
                    name: "RBAC87 Принтер А".to_string(),
                    inventory_no: None,
                    serial_no: None,
                    model: None,
                    specs: None,
                    kit: None,
                    state: None,
                    place_id: None,
                    status_id: 1,
                    origin_group_id: None,
                },
            )
            .await
            .expect("Case 87: create printer")
            .expect_created("Case 87: create printer");

            // (1) Employee -> devices_update с хостом -> 403.
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/devices_update",
                json!({
                    "id": printer.id,
                    "version": printer.version,
                    "patch": { "usb_host_device_id": host.id }
                }),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 87: Employee → devices_update (usb_host_device_id) → expected 403, got {status}"
            );

            // (2) Employee -> создание с блоком принтера, где задан хост -> 403.
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/devices_create_single_with_number_check",
                json!({
                    "device": {
                        "type_id": 2,
                        "name": "RBAC87 Принтер Б",
                        "inventory_no": null,
                        "serial_no": null,
                        "model": null,
                        "specs": null,
                        "kit": null,
                        "state": null,
                        "place_id": null,
                        "status_id": 1
                    },
                    "numberInput": {
                        "value": "",
                        "templateId": null,
                        "confirmMismatch": false,
                        "confirmScriptMix": false
                    },
                    "context": "printer_create",
                    "printer": {
                        "ipAddress": null,
                        "community": null,
                        "usbHostDeviceId": host.id
                    }
                }),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 87: Employee → devices_create_single_with_number_check (printer.usbHostDeviceId) → expected 403, got {status}"
            );

            // (3) Manager -> несуществующий хост -> JSON-ошибка валидации.
            let (status, body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/devices_update",
                json!({
                    "id": printer.id,
                    "version": printer.version,
                    "patch": { "usb_host_device_id": 999999 }
                }),
                Some(&manager_cookie),
            )
            .await;
            assert!(
                status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
                "Case 87: Manager → devices_update (usb_host_device_id) → expected not 401/403, got {status}"
            );
            assert_eq!(
                status,
                StatusCode::BAD_REQUEST,
                "Case 87: Manager → несуществующий хост → expected 400, got {status} ({body})"
            );
            assert!(
                body.is_object(),
                "Case 87: тело ответа обязано быть JSON-объектом, а не страницей SPA: {body}"
            );
            assert_eq!(body["code"], "VALIDATION", "Case 87: код ошибки: {body}");
            assert_eq!(
                body["details"]["field"], "usb_host_device_id",
                "Case 87: поле ошибки: {body}"
            );

            // Контроль не-вакуумности: тот же маршрут с ЖИВЫМ хостом проходит (200,
            // без кода ошибки), значит 400 выше дала именно проверка хоста.
            let (status, body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/devices_update",
                json!({
                    "id": printer.id,
                    "version": printer.version,
                    "patch": { "usb_host_device_id": host.id }
                }),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 87: Manager → devices_update с живым хостом → expected 200, got {status} ({body})"
            );
            assert!(
                body.is_object() && body.get("code").is_none(),
                "Case 87: успешный ответ — JSON-объект без кода ошибки: {body}"
            );
        }

        // =====================================================================
        // Case 88 (Phase 41.13 Plan 10, PGR-03, D-13/D-15): запись IP принтера
        // через devices_update. (1) Employee -> 403 (MutateDevices); (2) Manager,
        // адрес с портом -> 400 с JSON-телом VALIDATION / printer_ip_address;
        // (3) Manager, допустимый IP -> 200 и IP ДЕЙСТВИТЕЛЬНО записан в БД (код
        // 200 при молча проигнорированном неизвестном ключе записи не доказывает),
        // затем null стирает; (4) Manager, принтер с заданным хостом -> 200, IP
        // записан И хост остался (сервер не отказывает и не сбрасывает хост).
        // Тело проверяется по полям DeviceDto, а не только по коду: SPA-fallback
        // отдаёт index.html, а помощник post_with_cookie_json превращает
        // нераспарсенное тело в `{}`.
        // =====================================================================
        {
            async fn case88_row(ctx: &AppCtx, device_id: i64) -> (Option<String>, Option<i64>) {
                let readers = ctx.devices.readers.clone();
                tokio::task::spawn_blocking(move || {
                    let conn = readers.acquire();
                    conn.query_row(
                        "SELECT ip_address, usb_host_device_id FROM printers WHERE device_id = ?1",
                        [device_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .expect("Case 88: printers row")
                })
                .await
                .expect("Case 88: spawn_blocking")
            }

            let manager_id = Identity {
                user_id: Some(manager_dto.id),
                role: Role::Manager,
            };
            let new_device = |name: &str, type_id: i64| DeviceNew {
                type_id,
                name: name.to_string(),
                inventory_no: None,
                serial_no: None,
                model: None,
                specs: None,
                kit: None,
                state: None,
                place_id: None,
                status_id: 1,
                origin_group_id: None,
            };
            let host = build_devices_create(
                &ctx,
                &manager_id,
                new_device("RBAC88 Рабочая станция А", 1),
            )
            .await
            .expect("Case 88: create host")
            .expect_created("Case 88: create host");
            let printer = build_devices_create(
                &ctx,
                &manager_id,
                new_device("RBAC88 Принтер А", 2),
            )
            .await
            .expect("Case 88: create printer")
            .expect_created("Case 88: create printer");
            assert_eq!(
                case88_row(&ctx, printer.id).await,
                (None, None),
                "Case 88: ПРЕДУСЛОВИЕ: у нового принтера нет ни IP, ни хоста"
            );

            // (1) Employee -> devices_update с printer_ip_address -> 403.
            let status = post_with_cookie(
                new_app!(),
                "/api/v1/devices_update",
                json!({
                    "id": printer.id,
                    "version": printer.version,
                    "patch": { "printer_ip_address": "192.0.2.80" }
                }),
                Some(&employee_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 88: Employee → devices_update (printer_ip_address) → expected 403, got {status}"
            );
            assert_eq!(
                case88_row(&ctx, printer.id).await.0,
                None,
                "Case 88: отказ роли ничего не записал"
            );

            // (2) Manager, адрес с портом -> 400, JSON-тело VALIDATION.
            let (status, body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/devices_update",
                json!({
                    "id": printer.id,
                    "version": printer.version,
                    "patch": { "printer_ip_address": "192.0.2.80:161" }
                }),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::BAD_REQUEST,
                "Case 88: Manager → адрес с портом → expected 400, got {status} ({body})"
            );
            assert!(
                body.is_object(),
                "Case 88: тело ответа обязано быть JSON-объектом: {body}"
            );
            assert_eq!(body["code"], "VALIDATION", "Case 88: код ошибки: {body}");
            assert_eq!(
                body["details"]["field"], "printer_ip_address",
                "Case 88: поле ошибки: {body}"
            );
            assert_eq!(
                case88_row(&ctx, printer.id).await.0,
                None,
                "Case 88: отклонённый адрес ничего не записал"
            );

            // (3) Manager, допустимый IP -> 200, тело DeviceDto, состояние БД.
            let (status, body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/devices_update",
                json!({
                    "id": printer.id,
                    "version": printer.version,
                    "patch": { "printer_ip_address": "192.0.2.81" }
                }),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 88: Manager → допустимый IP → expected 200, got {status} ({body})"
            );
            assert!(
                body.is_object() && body.get("code").is_none(),
                "Case 88: успешный ответ — JSON-объект без кода ошибки: {body}"
            );
            assert_eq!(body["outcome"], "created", "Case 88: тело SaveOutcome: {body}");
            assert_eq!(body["id"], printer.id, "Case 88: тело — DeviceDto принтера: {body}");
            assert_eq!(
                case88_row(&ctx, printer.id).await.0.as_deref(),
                Some("192.0.2.81"),
                "Case 88: IP обязан быть ЗАПИСАН в БД (а не только принят с кодом 200)"
            );
            let next_version = body["version"]
                .as_i64()
                .expect("Case 88: в теле ответа есть version");

            let (status, body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/devices_update",
                json!({
                    "id": printer.id,
                    "version": next_version,
                    "patch": { "printer_ip_address": null }
                }),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 88: Manager → стирание IP → expected 200, got {status} ({body})"
            );
            assert_eq!(body["id"], printer.id, "Case 88: тело — DeviceDto принтера: {body}");
            assert_eq!(
                case88_row(&ctx, printer.id).await.0,
                None,
                "Case 88: null обязан стереть IP"
            );

            // (4) Принтер с заданным хостом: IP записывается, хост остаётся.
            let with_host = ctx
                .devices
                .create_single_with_number_check_with_printer(
                    new_device("RBAC88 Принтер Б", 2),
                    trackly_app::dto::number_template::NumberFieldInput {
                        value: String::new(),
                        template_id: None,
                        confirm_mismatch: false,
                        confirm_script_mix: false,
                    },
                    TemplateContextDto::PrinterCreate,
                    Some(trackly_app::dto::printer::PrinterCreateBlockDto {
                        ip_address: None,
                        community: None,
                        usb_host_device_id: Some(host.id),
                    }),
                )
                .await
                .expect("Case 88: create printer with host")
                .expect_created("Case 88: create printer with host");
            assert_eq!(
                case88_row(&ctx, with_host.id).await,
                (None, Some(host.id)),
                "Case 88: ПРЕДУСЛОВИЕ: хост принтера непуст, прочитан из БД ДО запроса"
            );
            let (status, body) = post_with_cookie_json(
                new_app!(),
                "/api/v1/devices_update",
                json!({
                    "id": with_host.id,
                    "version": with_host.version,
                    "patch": { "printer_ip_address": "192.0.2.82" }
                }),
                Some(&manager_cookie),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "Case 88: Manager → IP принтеру с хостом → expected 200, got {status} ({body})"
            );
            assert!(
                body.is_object() && body.get("code").is_none(),
                "Case 88: успешный ответ — JSON-объект без кода ошибки: {body}"
            );
            assert_eq!(body["id"], with_host.id, "Case 88: тело — DeviceDto принтера: {body}");
            assert_eq!(
                case88_row(&ctx, with_host.id).await,
                (Some("192.0.2.82".to_string()), Some(host.id)),
                "Case 88: IP записан И хост остался прежним (D-15)"
            );
        }

        ctx.shutdown.cancel();
    })
    .await
    .expect("role_endpoint_matrix_test exceeded 60s budget");
}

// ===========================================================================
// Phase 41 Plan 09 — Group types (GRP-09, SPEC 1/3/4)
//
// Матрица 3 роли x (мутации типа/свойства, чтения) x 2 транспорта (HTTP и
// прямой вызов `build_group_types_*`), HTTP-проверки неизменяемости и правил
// защиты, тест полноты маршрутов. Пользователи и данные вымышленные.
// Эти тесты живут в отдельных функциях, а не в `role_endpoint_matrix_test`:
// Cases 76+ не трогают существующие Cases.
// ===========================================================================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GateKind {
    /// `Action::ManageGroupTypes` — только Admin.
    TypeMut,
    /// `Action::ReadGroups` — Admin|Manager.
    Read,
}

/// Таблица-драйвер: (имя команды == имя маршрута, вид гейта, JSON-payload HTTP).
/// Payload'ы корректны по форме: employee обязан получить именно 403, а не 422.
fn group_type_cases() -> Vec<(&'static str, GateKind, serde_json::Value)> {
    vec![
        (
            "group_types_list",
            GateKind::Read,
            json!({ "includeArchived": false }),
        ),
        (
            "group_types_create",
            GateKind::TypeMut,
            json!({ "dto": { "name": "Проба типа", "behavior": "container" } }),
        ),
        (
            "group_types_update",
            GateKind::TypeMut,
            json!({ "id": 1, "version": 1, "dto": {} }),
        ),
        (
            "group_types_delete",
            GateKind::TypeMut,
            json!({ "id": 999999 }),
        ),
        (
            "group_type_properties_create",
            GateKind::TypeMut,
            json!({ "dto": {
                "type_id": 999999,
                "name": "Проба свойства",
                "data_type": "text",
                "is_required": false,
                "show_on_map": false
            } }),
        ),
        (
            "group_type_properties_update",
            GateKind::TypeMut,
            json!({ "id": 999999, "version": 1, "dto": {} }),
        ),
        (
            "group_type_properties_delete",
            GateKind::TypeMut,
            json!({ "id": 999999 }),
        ),
        (
            "group_type_properties_unarchive",
            GateKind::TypeMut,
            json!({ "id": 999999 }),
        ),
        (
            "group_type_properties_reorder",
            GateKind::TypeMut,
            json!({ "typeId": 999999, "orderedIds": [] }),
        ),
        (
            "group_type_properties_empty_groups",
            GateKind::Read,
            json!({ "propertyId": 999999 }),
        ),
    ]
}

/// Прямой вызов `build_group_types_*` (Tauri-путь) с фиксированными аргументами,
/// симметричными `group_type_cases()`. Возвращает только исход гейта.
async fn gt_call_build(ctx: &AppCtx, name: &str, caller: &Identity) -> Result<(), AppError> {
    use trackly_app::dto::group_types::{
        GroupTypeCreateDto, GroupTypeUpdateDto, PropertyCreateDto, PropertyUpdateDto,
    };
    use trackly_app::tauri_cmds::group_types as g;
    match name {
        "group_types_list" => g::build_group_types_list(ctx, caller, false)
            .await
            .map(|_| ()),
        "group_types_create" => g::build_group_types_create(
            ctx,
            caller,
            GroupTypeCreateDto {
                name: "Проба типа Tauri".to_string(),
                behavior: "container".to_string(),
            },
        )
        .await
        .map(|_| ()),
        "group_types_update" => {
            g::build_group_types_update(ctx, caller, 1, 1, GroupTypeUpdateDto::default())
                .await
                .map(|_| ())
        }
        "group_types_delete" => g::build_group_types_delete(ctx, caller, 999999).await,
        "group_type_properties_create" => g::build_group_type_properties_create(
            ctx,
            caller,
            PropertyCreateDto {
                type_id: 999999,
                name: "Проба свойства Tauri".to_string(),
                data_type: "text".to_string(),
                is_required: false,
                show_on_map: false,
            },
        )
        .await
        .map(|_| ()),
        "group_type_properties_update" => g::build_group_type_properties_update(
            ctx,
            caller,
            999999,
            1,
            PropertyUpdateDto::default(),
        )
        .await
        .map(|_| ()),
        "group_type_properties_delete" => {
            g::build_group_type_properties_delete(ctx, caller, 999999)
                .await
                .map(|_| ())
        }
        "group_type_properties_unarchive" => {
            g::build_group_type_properties_unarchive(ctx, caller, 999999)
                .await
                .map(|_| ())
        }
        "group_type_properties_reorder" => {
            g::build_group_type_properties_reorder(ctx, caller, 999999, vec![])
                .await
                .map(|_| ())
        }
        "group_type_properties_empty_groups" => {
            g::build_group_type_properties_empty_groups(ctx, caller, 999999)
                .await
                .map(|_| ())
        }
        other => panic!("gt_call_build: неизвестная команда {other}"),
    }
}

struct GtEnv {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    admin: Identity,
    manager: Identity,
    employee: Identity,
    admin_cookie: String,
    manager_cookie: String,
    employee_cookie: String,
}

async fn gt_make_user(ctx: &AppCtx, login: &str, full_name: &str, role: Role) -> (Identity, i64) {
    let dto = ctx
        .auth
        .create_user(
            UserNew {
                login: login.to_string(),
                full_name: full_name.to_string(),
                password: "password123".to_string(),
                role: role.as_str().to_string(),
                email: None,
            },
            &Identity::trusted_admin(),
        )
        .await
        .expect("create test user");
    (
        Identity {
            user_id: Some(dto.id),
            role,
        },
        dto.id,
    )
}

async fn gt_env() -> GtEnv {
    let (ctx, dir) = make_test_ctx().await.expect("make_test_ctx");
    let (admin, admin_id) = gt_make_user(&ctx, "gt_admin", "Иванов И.И.", Role::Admin).await;
    let (manager, manager_id) =
        gt_make_user(&ctx, "gt_manager", "Петров П.П.", Role::Manager).await;
    let (employee, employee_id) =
        gt_make_user(&ctx, "gt_employee", "Сидоров С.С.", Role::Employee).await;
    let store = RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone());
    let admin_cookie = create_session_cookie(&store, admin_id, Role::Admin)
        .await
        .expect("admin session");
    let manager_cookie = create_session_cookie(&store, manager_id, Role::Manager)
        .await
        .expect("manager session");
    let employee_cookie = create_session_cookie(&store, employee_id, Role::Employee)
        .await
        .expect("employee session");
    GtEnv {
        ctx,
        _dir: dir,
        admin,
        manager,
        employee,
        admin_cookie,
        manager_cookie,
        employee_cookie,
    }
}

fn gt_app(ctx: &AppCtx) -> axum::Router {
    build_router(
        ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    )
}

async fn gt_post(
    env: &GtEnv,
    cookie: &str,
    name: &str,
    body: serde_json::Value,
) -> (StatusCode, serde_json::Value) {
    post_with_cookie_json(
        gt_app(&env.ctx),
        &format!("/api/v1/{name}"),
        body,
        Some(cookie),
    )
    .await
}

async fn gt_db_i64(ctx: &AppCtx, sql: &'static str, p: Vec<rusqlite::types::Value>) -> i64 {
    ctx.writer
        .execute(move |conn| {
            conn.query_row(sql, rusqlite::params_from_iter(p), |r| r.get::<_, i64>(0))
                .map_err(trackly_infra::error_conversions::map_rusqlite)
        })
        .await
        .expect("scalar i64")
}

async fn gt_db_string(ctx: &AppCtx, sql: &'static str, p: Vec<rusqlite::types::Value>) -> String {
    ctx.writer
        .execute(move |conn| {
            conn.query_row(sql, rusqlite::params_from_iter(p), |r| {
                r.get::<_, String>(0)
            })
            .map_err(trackly_infra::error_conversions::map_rusqlite)
        })
        .await
        .expect("scalar string")
}

async fn gt_db_exec(ctx: &AppCtx, sql: &'static str, p: Vec<rusqlite::types::Value>) {
    ctx.writer
        .execute(move |conn| {
            conn.execute(sql, rusqlite::params_from_iter(p))
                .map_err(trackly_infra::error_conversions::map_rusqlite)?;
            Ok(())
        })
        .await
        .expect("exec");
}

fn gt_int(v: i64) -> rusqlite::types::Value {
    rusqlite::types::Value::Integer(v)
}

fn gt_text(v: &str) -> rusqlite::types::Value {
    rusqlite::types::Value::Text(v.to_string())
}

// ---------------------------------------------------------------------------
// Case 76: HTTP, 3 роли x все 10 команд
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn group_types_role_matrix_http() {
    let env = gt_env().await;
    for (name, kind, payload) in group_type_cases() {
        // Без сессии — 401: маршрут существует и закрыт аутентификацией.
        let status = post_with_cookie(
            gt_app(&env.ctx),
            &format!("/api/v1/{name}"),
            payload.clone(),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "Case 76: {name} без сессии"
        );

        // Admin: гейт пропускает, форма payload'а принята (не 401/403/415/422) —
        // иначе проверки отказа ниже были бы вакуумными.
        let (status, body) = gt_post(&env, &env.admin_cookie, name, payload.clone()).await;
        assert!(
            ![
                StatusCode::UNAUTHORIZED,
                StatusCode::FORBIDDEN,
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                StatusCode::UNPROCESSABLE_ENTITY
            ]
            .contains(&status),
            "Case 76: Admin → {name} → получил {status} ({body})"
        );

        // Manager.
        let (status, _) = gt_post(&env, &env.manager_cookie, name, payload.clone()).await;
        match kind {
            GateKind::TypeMut => assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "Case 76: Manager → {name} (ManageGroupTypes) → ожидали 403, получили {status}"
            ),
            GateKind::Read => assert!(
                ![
                    StatusCode::UNAUTHORIZED,
                    StatusCode::FORBIDDEN,
                    StatusCode::UNPROCESSABLE_ENTITY
                ]
                .contains(&status),
                "Case 76: Manager → {name} (ReadGroups) → получил {status}"
            ),
        }

        // Employee: 403 на всём (и на чтениях).
        let (status, _) = gt_post(&env, &env.employee_cookie, name, payload.clone()).await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "Case 76: Employee → {name} → ожидали 403, получили {status}"
        );
    }
    env.ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// Case 77: Tauri-путь, прямой вызов build_* с Identity каждой роли
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn group_types_role_matrix_tauri_path() {
    let env = gt_env().await;
    for (name, kind, _) in group_type_cases() {
        // Admin не получает Forbidden (любой другой исход — бизнес-ответ сервиса).
        let res = gt_call_build(&env.ctx, name, &env.admin).await;
        assert!(
            !matches!(res, Err(AppError::Forbidden)),
            "Case 77: Admin → build {name} → Forbidden"
        );

        let res = gt_call_build(&env.ctx, name, &env.manager).await;
        match kind {
            GateKind::TypeMut => assert!(
                matches!(res, Err(AppError::Forbidden)),
                "Case 77: Manager → build {name} → ожидали Forbidden, получили {res:?}"
            ),
            GateKind::Read => assert!(
                !matches!(res, Err(AppError::Forbidden)),
                "Case 77: Manager → build {name} (чтение) → Forbidden"
            ),
        }

        let res = gt_call_build(&env.ctx, name, &env.employee).await;
        assert!(
            matches!(res, Err(AppError::Forbidden)),
            "Case 77: Employee → build {name} → ожидали Forbidden, получили {res:?}"
        );
    }
    env.ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// Case 78: неизменяемость code/behavior через HTTP — невакуумно
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn group_types_http_immutability_not_vacuous() {
    let env = gt_env().await;
    let ws = env
        .ctx
        .group_types
        .list_types(&env.admin, false)
        .await
        .expect("list_types")
        .into_iter()
        .find(|t| t.code == "workstation")
        .expect("встроенный тип workstation");

    let read_row = |ctx: &AppCtx| {
        let id = ws.id;
        let ctx = ctx.clone();
        async move {
            (
                gt_db_string(
                    &ctx,
                    "SELECT code FROM group_types WHERE id = ?1",
                    vec![gt_int(id)],
                )
                .await,
                gt_db_string(
                    &ctx,
                    "SELECT behavior FROM group_types WHERE id = ?1",
                    vec![gt_int(id)],
                )
                .await,
                gt_db_i64(
                    &ctx,
                    "SELECT version FROM group_types WHERE id = ?1",
                    vec![gt_int(id)],
                )
                .await,
            )
        }
    };

    let before = read_row(&env.ctx).await;
    assert_eq!(before.0, "workstation");
    assert_eq!(before.1, ws.behavior);

    // Другой code -> 400, строка не изменилась.
    assert_ne!("other_code", before.0, "payload должен отличаться от БД");
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "group_types_update",
        json!({ "id": ws.id, "version": ws.version, "dto": { "code": "other_code" } }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "смена code: {body}");
    assert_eq!(
        read_row(&env.ctx).await,
        before,
        "смена code изменила строку"
    );

    // Другой behavior -> 400, строка не изменилась.
    let other_behavior = "teardown";
    assert_ne!(other_behavior, before.1, "payload должен отличаться от БД");
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "group_types_update",
        json!({ "id": ws.id, "version": ws.version, "dto": { "behavior": other_behavior } }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "смена behavior: {body}");
    assert_eq!(
        read_row(&env.ctx).await,
        before,
        "смена behavior изменила строку"
    );

    // Только name -> 200, имя изменилось, code/behavior те же.
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "group_types_update",
        json!({ "id": ws.id, "version": ws.version, "dto": { "name": "Рабочее место" } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "переименование: {body}");
    assert_eq!(
        gt_db_string(
            &env.ctx,
            "SELECT name FROM group_types WHERE id = ?1",
            vec![gt_int(ws.id)]
        )
        .await,
        "Рабочее место"
    );
    let after = read_row(&env.ctx).await;
    assert_eq!(
        (after.0.as_str(), after.1.as_str()),
        ("workstation", before.1.as_str())
    );
    env.ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// Case 79: правила защиты (D-14, D-16, встроенный тип) через HTTP
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn group_types_http_protect_rules() {
    let env = gt_env().await;

    // Пользовательский тип и три свойства — всё через HTTP.
    let (status, ty) = gt_post(
        &env,
        &env.admin_cookie,
        "group_types_create",
        json!({ "dto": { "name": "Стойка", "behavior": "container" } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "create type: {ty}");
    let type_id = ty["id"].as_i64().expect("id типа");

    let mut props = Vec::new();
    for name in ["Заполненное", "Пустое", "Обязательное"] {
        let (status, p) = gt_post(
            &env,
            &env.admin_cookie,
            "group_type_properties_create",
            json!({ "dto": {
                "type_id": type_id,
                "name": name,
                "data_type": "text",
                "is_required": false,
                "show_on_map": false
            } }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "create property {name}: {p}");
        props.push((p["id"].as_i64().unwrap(), p["version"].as_i64().unwrap()));
    }
    let (filled, empty, required) = (props[0], props[1], props[2]);

    // Две группы типа; «Заполненное» заполнено у обеих прямым INSERT.
    let mut group_ids = Vec::new();
    for (seq, name) in [(1_i64, "Стойка Альфа"), (2, "Стойка Бета")] {
        let id = env
            .ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO groups (type_id, name, seq, created_at_utc, updated_at_utc, version)
                     VALUES (?1, ?2, ?3, 1700000000, 1700000000, 1)",
                    rusqlite::params![type_id, name, seq],
                )
                .map_err(trackly_infra::error_conversions::map_rusqlite)?;
                Ok(conn.last_insert_rowid())
            })
            .await
            .expect("seed group");
        group_ids.push(id);
    }
    for g in &group_ids {
        gt_db_exec(
            &env.ctx,
            "INSERT INTO group_property_values (group_id, property_id, value_text, updated_at_utc)
             VALUES (?1, ?2, 'v', 1700000000)",
            vec![gt_int(*g), gt_int(filled.0)],
        )
        .await;
    }

    // D-16: смена data_type заполненного -> 400, БД не изменилась.
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "group_type_properties_update",
        json!({ "id": filled.0, "version": filled.1, "dto": { "data_type": "number" } }),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "data_type заполненного: {body}"
    );
    assert_eq!(
        gt_db_string(
            &env.ctx,
            "SELECT data_type FROM group_type_properties WHERE id = ?1",
            vec![gt_int(filled.0)]
        )
        .await,
        "text"
    );

    // Пустое свойство тип данных менять можно -> 200.
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "group_type_properties_update",
        json!({ "id": empty.0, "version": empty.1, "dto": { "data_type": "number" } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "data_type пустого: {body}");
    assert_eq!(
        gt_db_string(
            &env.ctx,
            "SELECT data_type FROM group_type_properties WHERE id = ?1",
            vec![gt_int(empty.0)]
        )
        .await,
        "number"
    );

    // D-14: is_required при группах без значения -> 400 с именем группы.
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "group_type_properties_update",
        json!({ "id": required.0, "version": required.1, "dto": { "is_required": true } }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "is_required: {body}");
    assert!(
        body.to_string().contains("Стойка Альфа"),
        "в ответе нет имени группы-нарушителя: {body}"
    );
    assert_eq!(
        gt_db_i64(
            &env.ctx,
            "SELECT is_required FROM group_type_properties WHERE id = ?1",
            vec![gt_int(required.0)]
        )
        .await,
        0
    );

    // empty_groups — и Admin, и Manager видят нарушителей.
    for cookie in [&env.admin_cookie, &env.manager_cookie] {
        let (status, body) = gt_post(
            &env,
            cookie,
            "group_type_properties_empty_groups",
            json!({ "propertyId": required.0 }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "empty_groups: {body}");
        let names: Vec<String> = body
            .as_array()
            .expect("массив")
            .iter()
            .map(|g| g["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(names.contains(&"Стойка Альфа".to_string()), "{names:?}");
        assert!(names.contains(&"Стойка Бета".to_string()), "{names:?}");
    }

    // Встроенный тип удалить нельзя -> 400, строка на месте.
    let ws_id = gt_db_i64(
        &env.ctx,
        "SELECT id FROM group_types WHERE code = ?1",
        vec![gt_text("workstation")],
    )
    .await;
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "group_types_delete",
        json!({ "id": ws_id }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "delete builtin: {body}");
    assert_eq!(
        gt_db_i64(
            &env.ctx,
            "SELECT COUNT(*) FROM group_types WHERE id = ?1",
            vec![gt_int(ws_id)]
        )
        .await,
        1
    );
    env.ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// Case 80: полнота маршрутов — множество путей в исходнике == таблица-драйвер
// ---------------------------------------------------------------------------

#[test]
fn group_types_http_route_completeness() {
    let src = include_str!("../src/http/group_types.rs");
    let re = regex::Regex::new(r#""/api/v1/(\w+)""#).unwrap();
    let in_source: std::collections::BTreeSet<String> =
        re.captures_iter(src).map(|c| c[1].to_string()).collect();
    let in_table: std::collections::BTreeSet<String> = group_type_cases()
        .into_iter()
        .map(|(n, _, _)| n.to_string())
        .collect();
    assert_eq!(
        in_source.difference(&in_table).collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "маршрут есть в http/group_types.rs, но нет в таблице group_type_cases()"
    );
    assert_eq!(
        in_table.difference(&in_source).collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "команда есть в таблице, но нет маршрута в http/group_types.rs"
    );
    assert_eq!(in_source.len(), 10);
}

// ===========================================================================
// Phase 41 Plan 13 — Groups (GRP-09, SPEC 13)
//
// Матрица 3 роли x 15 команд групп x 2 транспорта (HTTP и прямой вызов
// `build_groups_*`), кросс-проверка с типами (manager создаёт группу, но не
// тип), серверная валидация и правила состава/вложенности через HTTP, тест
// полноты маршрутов. Пользователи и данные вымышленные. Существующие Cases и
// тесты плана 09 не менялись; фикстуры и хелперы `gt_*` переиспользованы.
// ===========================================================================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GroupGate {
    /// `Action::MutateGroups` — Admin|Manager.
    Mut,
    /// `Action::ReadGroups` — Admin|Manager.
    Read,
}

/// Таблица-драйвер: (имя команды == имя маршрута, вид гейта, JSON-payload HTTP).
/// Payload'ы корректны по форме: employee обязан получить именно 403, а не 422.
fn group_cases() -> Vec<(&'static str, GroupGate, serde_json::Value)> {
    vec![
        ("groups_list", GroupGate::Read, json!({})),
        ("groups_get", GroupGate::Read, json!({ "id": 999999 })),
        ("groups_card", GroupGate::Read, json!({ "id": 999999 })),
        (
            "groups_composition",
            GroupGate::Read,
            json!({ "groupId": 999999 }),
        ),
        (
            "groups_act_expansion",
            GroupGate::Read,
            json!({ "groupId": 999999 }),
        ),
        (
            "groups_search",
            GroupGate::Read,
            json!({ "query": "а", "excludeGroupId": null }),
        ),
        (
            "groups_for_devices",
            GroupGate::Read,
            json!({ "deviceIds": [] }),
        ),
        (
            "groups_user_options",
            GroupGate::Read,
            json!({ "query": "а" }),
        ),
        (
            "groups_create",
            GroupGate::Mut,
            json!({ "dto": { "type_id": 999999, "name": null, "place_id": null } }),
        ),
        (
            "groups_update",
            GroupGate::Mut,
            json!({ "id": 999999, "version": 1, "name": "Проба" }),
        ),
        ("groups_delete", GroupGate::Mut, json!({ "id": 999999 })),
        (
            "groups_set_parent",
            GroupGate::Mut,
            json!({ "dto": { "id": 999999, "version": 1, "parent_group_id": null } }),
        ),
        (
            "groups_add_devices",
            GroupGate::Mut,
            json!({ "dto": { "group_id": 999999, "device_ids": [] } }),
        ),
        (
            "groups_move_devices",
            GroupGate::Mut,
            json!({ "dto": { "group_id": 999999, "device_ids": [] } }),
        ),
        (
            "groups_write_off_device",
            GroupGate::Mut,
            json!({ "dto": { "device_id": 999999, "version": 1, "release_from_group": false } }),
        ),
        (
            "groups_write_off_group",
            GroupGate::Mut,
            json!({ "dto": { "id": 999999, "version": 1 } }),
        ),
        (
            "groups_remove_devices",
            GroupGate::Mut,
            json!({ "dto": { "group_id": 999999, "device_ids": [] } }),
        ),
        (
            "groups_move",
            GroupGate::Mut,
            json!({ "dto": { "id": 999999, "version": 1, "target_place_id": 999999 } }),
        ),
        (
            "groups_move_status_preview",
            GroupGate::Mut,
            json!({ "dto": { "id": 999999, "target_place_id": 999999 } }),
        ),
        (
            "groups_set_values",
            GroupGate::Mut,
            json!({ "dto": { "id": 999999, "version": 1, "values": [] } }),
        ),
    ]
}

/// Прямой вызов `build_groups_*` (Tauri-путь) с аргументами, симметричными
/// `group_cases()`. Возвращает только исход гейта.
async fn groups_call_build(ctx: &AppCtx, name: &str, caller: &Identity) -> Result<(), AppError> {
    use trackly_app::dto::groups::{
        GroupAddDevicesDto, GroupCreateDto, GroupMoveDevicesDto, GroupMoveDto,
        GroupRemoveDevicesDto, GroupSetParentDto, GroupSetValuesDto, GroupWriteOffDeviceDto,
        GroupWriteOffGroupDto,
    };
    use trackly_app::tauri_cmds::groups as g;
    match name {
        "groups_list" => g::build_groups_list(ctx, caller).await.map(|_| ()),
        "groups_get" => g::build_groups_get(ctx, caller, 999999).await.map(|_| ()),
        "groups_card" => g::build_groups_card(ctx, caller, 999999).await.map(|_| ()),
        "groups_composition" => g::build_groups_composition(ctx, caller, 999999)
            .await
            .map(|_| ()),
        "groups_act_expansion" => g::build_groups_act_expansion(ctx, caller, 999999)
            .await
            .map(|_| ()),
        "groups_search" => g::build_groups_search(ctx, caller, "а".to_string(), None)
            .await
            .map(|_| ()),
        "groups_for_devices" => g::build_groups_for_devices(ctx, caller, vec![])
            .await
            .map(|_| ()),
        "groups_user_options" => g::build_groups_user_options(ctx, caller, "а".to_string())
            .await
            .map(|_| ()),
        "groups_create" => g::build_groups_create(
            ctx,
            caller,
            GroupCreateDto {
                type_id: 999999,
                name: None,
                place_id: None,
                source_device_id: None,
            },
        )
        .await
        .map(|_| ()),
        "groups_update" => g::build_groups_update(ctx, caller, 999999, 1, "Проба".to_string())
            .await
            .map(|_| ()),
        "groups_delete" => g::build_groups_delete(ctx, caller, 999999)
            .await
            .map(|_| ()),
        "groups_set_parent" => g::build_groups_set_parent(
            ctx,
            caller,
            GroupSetParentDto {
                id: 999999,
                version: 1,
                parent_group_id: None,
                replace_parent: false,
            },
        )
        .await
        .map(|_| ()),
        "groups_add_devices" => g::build_groups_add_devices(
            ctx,
            caller,
            GroupAddDevicesDto {
                group_id: 999999,
                device_ids: vec![],
            },
        )
        .await
        .map(|_| ()),
        "groups_move_devices" => g::build_groups_move_devices(
            ctx,
            caller,
            GroupMoveDevicesDto {
                group_id: 999999,
                device_ids: vec![],
            },
        )
        .await
        .map(|_| ()),
        "groups_write_off_device" => g::build_groups_write_off_device(
            ctx,
            caller,
            GroupWriteOffDeviceDto {
                device_id: 999999,
                version: 1,
                release_from_group: false,
            },
        )
        .await
        .map(|_| ()),
        "groups_write_off_group" => g::build_groups_write_off_group(
            ctx,
            caller,
            GroupWriteOffGroupDto {
                id: 999999,
                version: 1,
            },
        )
        .await
        .map(|_| ()),
        "groups_remove_devices" => g::build_groups_remove_devices(
            ctx,
            caller,
            GroupRemoveDevicesDto {
                group_id: 999999,
                device_ids: vec![],
            },
        )
        .await
        .map(|_| ()),
        "groups_move" => g::build_groups_move(
            ctx,
            caller,
            GroupMoveDto {
                id: 999999,
                version: 1,
                target_place_id: 999999,
                change_status: None,
            },
        )
        .await
        .map(|_| ()),
        "groups_move_status_preview" => g::build_groups_move_status_preview(
            ctx,
            caller,
            trackly_app::dto::groups::GroupMoveStatusPreviewQueryDto {
                id: 999999,
                target_place_id: 999999,
            },
        )
        .await
        .map(|_| ()),
        "groups_set_values" => g::build_groups_set_values(
            ctx,
            caller,
            GroupSetValuesDto {
                id: 999999,
                version: 1,
                values: vec![],
            },
        )
        .await
        .map(|_| ()),
        other => panic!("groups_call_build: неизвестная команда {other}"),
    }
}

/// Статусы, при которых маршрут «не дошёл» до бизнес-логики: аутентификация,
/// гейт или форма payload'а. Для admin/manager любой другой статус допустим.
const GROUP_NOT_REACHED: [StatusCode; 4] = [
    StatusCode::UNAUTHORIZED,
    StatusCode::FORBIDDEN,
    StatusCode::UNSUPPORTED_MEDIA_TYPE,
    StatusCode::UNPROCESSABLE_ENTITY,
];

async fn groups_type_id(env: &GtEnv, code: &'static str) -> i64 {
    gt_db_i64(
        &env.ctx,
        "SELECT id FROM group_types WHERE code = ?1",
        vec![gt_text(code)],
    )
    .await
}

async fn groups_seed_place(env: &GtEnv, name: &'static str) -> i64 {
    gt_db_exec(
        &env.ctx,
        "INSERT INTO places (kind, name, parent_id, is_storage, created_at_utc, \
         updated_at_utc, version) VALUES ('room', ?1, NULL, 0, 1700000000, 1700000000, 1)",
        vec![gt_text(name)],
    )
    .await;
    gt_db_i64(
        &env.ctx,
        "SELECT id FROM places WHERE name = ?1",
        vec![gt_text(name)],
    )
    .await
}

async fn groups_seed_device(env: &GtEnv, name: &'static str, inv: &'static str) -> i64 {
    gt_db_exec(
        &env.ctx,
        "INSERT INTO devices (type_id, name, inventory_number, serial_number, place_id, \
         status_id, created_at_utc, updated_at_utc, version) \
         VALUES (1, ?1, ?2, ?2, NULL, 1, 1700000000, 1700000000, 1)",
        vec![gt_text(name), gt_text(inv)],
    )
    .await;
    gt_db_i64(
        &env.ctx,
        "SELECT id FROM devices WHERE inventory_number = ?1",
        vec![gt_text(inv)],
    )
    .await
}

/// Создаёт группу типа `type_id` через HTTP от admin; возвращает её id.
async fn groups_http_create(env: &GtEnv, type_id: i64, name: &str, place_id: Option<i64>) -> i64 {
    let (status, body) = gt_post(
        env,
        &env.admin_cookie,
        "groups_create",
        json!({ "dto": { "type_id": type_id, "name": name, "place_id": place_id } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "groups_create {name}: {body}");
    body["id"].as_i64().expect("id группы")
}

async fn groups_version(env: &GtEnv, id: i64) -> i64 {
    gt_db_i64(
        &env.ctx,
        "SELECT version FROM groups WHERE id = ?1",
        vec![gt_int(id)],
    )
    .await
}

// ---------------------------------------------------------------------------
// Case 81: HTTP, 3 роли x все 15 команд
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn groups_role_matrix_http() {
    let env = gt_env().await;
    for (name, kind, payload) in group_cases() {
        // Без сессии — 401: маршрут существует и закрыт аутентификацией.
        let status = post_with_cookie(
            gt_app(&env.ctx),
            &format!("/api/v1/{name}"),
            payload.clone(),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "Case 81: {name} без сессии"
        );

        // Admin и Manager: гейт пропускает, форма payload'а принята — иначе
        // проверка отказа employee была бы вакуумной (403 вместо несуществующего роута).
        for (who, cookie) in [
            ("Admin", &env.admin_cookie),
            ("Manager", &env.manager_cookie),
        ] {
            let (status, body) = gt_post(&env, cookie, name, payload.clone()).await;
            assert!(
                !GROUP_NOT_REACHED.contains(&status),
                "Case 81: {who} → {name} ({kind:?}) → получил {status} ({body})"
            );
        }

        // Employee: 403 на всём (и на чтениях).
        let (status, _) = gt_post(&env, &env.employee_cookie, name, payload.clone()).await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "Case 81: Employee → {name} ({kind:?}) → ожидали 403, получили {status}"
        );
    }
    env.ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// Case 82: Tauri-путь, прямой вызов build_groups_* с Identity каждой роли
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn groups_role_matrix_tauri_path() {
    let env = gt_env().await;
    for (name, kind, _) in group_cases() {
        for (who, caller) in [("Admin", &env.admin), ("Manager", &env.manager)] {
            let res = groups_call_build(&env.ctx, name, caller).await;
            assert!(
                !matches!(res, Err(AppError::Forbidden)),
                "Case 82: {who} → build {name} ({kind:?}) → Forbidden"
            );
        }
        let res = groups_call_build(&env.ctx, name, &env.employee).await;
        assert!(
            matches!(res, Err(AppError::Forbidden)),
            "Case 82: Employee → build {name} ({kind:?}) → ожидали Forbidden, получили {res:?}"
        );
    }
    env.ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// Phase 41.1 plan 11: groups_create с source_device_id — роль проверяется ДО любой
// логики источника (T-41.1-11-01), на обоих транспортах.
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn groups_create_with_source_device_is_gated_by_role() {
    use trackly_app::dto::groups::GroupCreateDto;
    use trackly_app::tauri_cmds::groups as g;

    let env = gt_env().await;
    let arm = groups_type_id(&env, "workstation").await;
    let device = groups_seed_device(&env, "Системный блок #4", "INV-SRC-1").await;
    let before = gt_db_i64(&env.ctx, "SELECT COUNT(*) FROM groups", vec![]).await;

    // HTTP: employee получает 403 и с источником.
    let (status, _) = gt_post(
        &env,
        &env.employee_cookie,
        "groups_create",
        json!({ "dto": { "type_id": arm, "name": null, "place_id": null,
                          "source_device_id": device } }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "HTTP employee с источником");

    // Tauri-путь: тот же отказ.
    let res = g::build_groups_create(
        &env.ctx,
        &env.employee,
        GroupCreateDto {
            type_id: arm,
            name: None,
            place_id: None,
            source_device_id: Some(device),
        },
    )
    .await;
    assert!(
        matches!(res, Err(AppError::Forbidden)),
        "Tauri employee с источником: {res:?}"
    );
    let after = gt_db_i64(&env.ctx, "SELECT COUNT(*) FROM groups", vec![]).await;
    assert_eq!(before, after, "группа не создана");

    // Manager с источником проходит гейт и создаёт группу.
    let (status, body) = gt_post(
        &env,
        &env.manager_cookie,
        "groups_create",
        json!({ "dto": { "type_id": arm, "name": null, "place_id": null,
                          "source_device_id": device } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "manager с источником: {body}");
    env.ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// Case 83: manager создаёт группу, но не тип; user_options доступен, users_list нет
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn groups_manager_can_create_group_not_type() {
    let env = gt_env().await;
    let arm = groups_type_id(&env, "workstation").await;
    let before = gt_db_i64(&env.ctx, "SELECT COUNT(*) FROM groups", vec![]).await;

    let (status, body) = gt_post(
        &env,
        &env.manager_cookie,
        "groups_create",
        json!({ "dto": { "type_id": arm, "name": "АРМ менеджера", "place_id": null } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "manager groups_create: {body}");
    assert_eq!(
        gt_db_i64(&env.ctx, "SELECT COUNT(*) FROM groups", vec![]).await,
        before + 1,
        "группа реально создана"
    );

    // Тот же manager: создание типа закрыто (ManageGroupTypes — Admin-only).
    let types_before = gt_db_i64(&env.ctx, "SELECT COUNT(*) FROM group_types", vec![]).await;
    let type_payload = json!({ "dto": { "name": "Тип менеджера", "behavior": "container" } });
    let (status, _) = gt_post(
        &env,
        &env.manager_cookie,
        "group_types_create",
        type_payload.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "manager group_types_create");
    assert_eq!(
        gt_db_i64(&env.ctx, "SELECT COUNT(*) FROM group_types", vec![]).await,
        types_before,
        "тип не создан"
    );
    // Контроль не-вакуумности: admin тот же запрос проходит.
    let (status, body) = gt_post(&env, &env.admin_cookie, "group_types_create", type_payload).await;
    assert_eq!(status, StatusCode::OK, "admin group_types_create: {body}");

    // groups_user_options доступен manager и отдаёт ровно три поля.
    let (status, body) = gt_post(
        &env,
        &env.manager_cookie,
        "groups_user_options",
        json!({ "query": "Петров" }),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "manager groups_user_options: {body}"
    );
    let items = body.as_array().expect("массив");
    assert!(!items.is_empty(), "Петров найден: {body}");
    for it in items {
        let mut keys: Vec<&str> = it
            .as_object()
            .expect("объект")
            .keys()
            .map(|k| k.as_str())
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, vec!["full_name", "id", "login"], "T-41-13-05");
    }

    // В отличие от него users_list для manager закрыт.
    let (status, _) = gt_post(
        &env,
        &env.manager_cookie,
        "users_list",
        json!({ "filter": { "search": null }, "pagination": { "offset": 0, "limit": 20 } }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "manager users_list");
    env.ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// Case 84: серверная валидация значений свойств через HTTP
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn groups_http_server_side_validation() {
    let env = gt_env().await;
    let arm = groups_type_id(&env, "workstation").await;
    let g = groups_http_create(&env, arm, "АРМ валидация", None).await;
    let ip_prop = gt_db_i64(
        &env.ctx,
        "SELECT id FROM group_type_properties WHERE type_id = ?1 AND name = 'IP'",
        vec![gt_int(arm)],
    )
    .await;
    let mac_prop = gt_db_i64(
        &env.ctx,
        "SELECT id FROM group_type_properties WHERE type_id = ?1 AND name = 'MAC'",
        vec![gt_int(arm)],
    )
    .await;

    let set_value = |version: i64, prop: i64, text: String| {
        json!({ "dto": { "id": g, "version": version, "values": [
            { "property_id": prop, "text": text, "refs": [] }
        ] } })
    };

    // Невалидный ip → 400, значение не записано, версия не выросла.
    let rows_before = gt_db_i64(
        &env.ctx,
        "SELECT COUNT(*) FROM group_property_values WHERE group_id = ?1",
        vec![gt_int(g)],
    )
    .await;
    let ver = groups_version(&env, g).await;
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "groups_set_values",
        set_value(ver, ip_prop, "01.2.3.4".to_string()),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "ip 01.2.3.4: {body}");
    assert_eq!(
        gt_db_i64(
            &env.ctx,
            "SELECT COUNT(*) FROM group_property_values WHERE group_id = ?1",
            vec![gt_int(g)],
        )
        .await,
        rows_before,
        "после отказа в group_property_values ничего не появилось"
    );
    assert_eq!(groups_version(&env, g).await, ver, "версия не изменилась");

    // Контроль не-вакуумности: валидный ip тем же маршрутом проходит и пишется.
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "groups_set_values",
        set_value(ver, ip_prop, "10.0.0.7".to_string()),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "валидный ip: {body}");
    assert_eq!(
        gt_db_string(
            &env.ctx,
            "SELECT value_text FROM group_property_values WHERE group_id = ?1 AND property_id = ?2",
            vec![gt_int(g), gt_int(ip_prop)],
        )
        .await,
        "10.0.0.7"
    );

    // mac в трёх формах нормализуется к одному виду; перед каждой формой пишется
    // другое значение, чтобы не получить зелёный тест от остатка прошлой итерации.
    for raw in ["AA-BB-CC-DD-EE-FF", "aa:bb:cc:dd:ee:ff", "aabbccddeeff"] {
        let ver = groups_version(&env, g).await;
        let (status, body) = gt_post(
            &env,
            &env.admin_cookie,
            "groups_set_values",
            set_value(ver, mac_prop, "00:00:00:00:00:01".to_string()),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "mac предзначение: {body}");
        let ver = groups_version(&env, g).await;
        let (status, body) = gt_post(
            &env,
            &env.admin_cookie,
            "groups_set_values",
            set_value(ver, mac_prop, raw.to_string()),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "mac {raw}: {body}");
        assert_eq!(
            gt_db_string(
                &env.ctx,
                "SELECT value_text FROM group_property_values \
                 WHERE group_id = ?1 AND property_id = ?2",
                vec![gt_int(g), gt_int(mac_prop)],
            )
            .await,
            "aa:bb:cc:dd:ee:ff",
            "mac {raw} в БД"
        );
        let (status, card) =
            gt_post(&env, &env.admin_cookie, "groups_card", json!({ "id": g })).await;
        assert_eq!(status, StatusCode::OK, "card: {card}");
        let mac_text = card["properties"]
            .as_array()
            .expect("properties")
            .iter()
            .find(|p| p["property_id"].as_i64() == Some(mac_prop))
            .and_then(|p| p["text"].as_str().map(str::to_string));
        assert_eq!(
            mac_text.as_deref(),
            Some("aa:bb:cc:dd:ee:ff"),
            "mac {raw} в карточке"
        );
    }
    env.ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// Case 85: правила состава и вложенности через HTTP
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn groups_http_membership_and_nesting_rules() {
    let env = gt_env().await;
    let arm = groups_type_id(&env, "workstation").await;
    let place_a = groups_seed_place(&env, "Склад А").await;
    let place_b = groups_seed_place(&env, "Склад Б").await;

    let root = groups_http_create(&env, arm, "АРМ корень", Some(place_a)).await;
    let other = groups_http_create(&env, arm, "АРМ чужая", None).await;
    let d_busy = groups_seed_device(&env, "Системный блок 1", "INV-GRP-1").await;
    let d_free = groups_seed_device(&env, "Системный блок 2", "INV-GRP-2").await;
    gt_db_exec(
        &env.ctx,
        "INSERT INTO group_devices (device_id, group_id, added_at_utc) VALUES (?1, ?2, 1700000000)",
        vec![gt_int(d_busy), gt_int(other)],
    )
    .await;

    // Устройство из другой группы → 409 ALREADY_IN_GROUP (с плана 03), текст называет группу, состав не менялся.
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "groups_add_devices",
        json!({ "dto": { "group_id": root, "device_ids": [d_busy] } }),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "занятое устройство: {body}");
    assert_eq!(
        body["code"].as_str(),
        Some("ALREADY_IN_GROUP"),
        "код отказа: {body}"
    );
    assert!(
        body.to_string().contains("АРМ чужая"),
        "текст отказа называет группу: {body}"
    );
    assert_eq!(
        gt_db_i64(
            &env.ctx,
            "SELECT COUNT(*) FROM group_devices WHERE device_id = ?1 AND group_id = ?2",
            vec![gt_int(d_busy), gt_int(root)],
        )
        .await,
        0,
        "занятое устройство в root не попало"
    );

    // Контроль не-вакуумности: свободное устройство тем же маршрутом добавляется.
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "groups_add_devices",
        json!({ "dto": { "group_id": root, "device_ids": [d_free] } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "свободное устройство: {body}");
    assert_eq!(body["added"].as_i64(), Some(1), "{body}");

    // Вложение `other` под `root` (200), обратное вложение root под other → цикл, 400.
    let ver_other = groups_version(&env, other).await;
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "groups_set_parent",
        json!({ "dto": { "id": other, "version": ver_other, "parent_group_id": root } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "вложение: {body}");
    let ver_root = groups_version(&env, root).await;
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "groups_set_parent",
        json!({ "dto": { "id": root, "version": ver_root, "parent_group_id": other } }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "цикл: {body}");
    assert_eq!(
        gt_db_i64(
            &env.ctx,
            "SELECT COUNT(*) FROM groups WHERE id = ?1 AND parent_group_id IS NULL",
            vec![gt_int(root)],
        )
        .await,
        1,
        "parent_group_id root не изменился"
    );

    // Вложение в группу типа «Разбор» → 400.
    gt_db_exec(
        &env.ctx,
        "INSERT INTO group_types (code, name, behavior, created_at_utc, updated_at_utc) \
         VALUES ('dismantle_grp13', 'Разбор', 'teardown', 1700000000, 1700000000)",
        vec![],
    )
    .await;
    let teardown_type = groups_type_id(&env, "dismantle_grp13").await;
    let teardown = groups_http_create(&env, teardown_type, "Разбор #1", None).await;
    let loose = groups_http_create(&env, arm, "АРМ свободная", None).await;
    let ver_loose = groups_version(&env, loose).await;
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "groups_set_parent",
        json!({ "dto": { "id": loose, "version": ver_loose, "parent_group_id": teardown } }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "teardown: {body}");
    assert_eq!(
        gt_db_i64(
            &env.ctx,
            "SELECT COUNT(*) FROM groups WHERE id = ?1 AND parent_group_id IS NULL",
            vec![gt_int(loose)],
        )
        .await,
        1,
        "loose осталась корневой"
    );

    // groups_move вложенной группы → 400 (D-20), место не менялось.
    let place_of_other = gt_db_i64(
        &env.ctx,
        "SELECT COALESCE(place_id, 0) FROM groups WHERE id = ?1",
        vec![gt_int(other)],
    )
    .await;
    let ver_other = groups_version(&env, other).await;
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "groups_move",
        json!({ "dto": { "id": other, "version": ver_other, "target_place_id": place_b } }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "move вложенной: {body}");
    assert_eq!(
        gt_db_i64(
            &env.ctx,
            "SELECT COALESCE(place_id, 0) FROM groups WHERE id = ?1",
            vec![gt_int(other)],
        )
        .await,
        place_of_other,
        "место вложенной группы не изменилось"
    );

    // Контроль не-вакуумности: корневая группа переносится, ответ несёт summary.
    let ver_root = groups_version(&env, root).await;
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "groups_move",
        json!({ "dto": { "id": root, "version": ver_root, "target_place_id": place_b } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "move корневой: {body}");
    assert!(body["summary"].is_string(), "summary в ответе: {body}");
    assert!(
        body["changed_place_ids"].is_array(),
        "changed_place_ids в ответе: {body}"
    );
    assert_eq!(
        gt_db_i64(
            &env.ctx,
            "SELECT place_id FROM groups WHERE id = ?1",
            vec![gt_int(root)],
        )
        .await,
        place_b,
        "корневая группа перенесена"
    );
    env.ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// Case 86: полнота маршрутов — множество путей в исходнике == таблица-драйвер
// ---------------------------------------------------------------------------

#[test]
fn groups_http_route_completeness() {
    let src = include_str!("../src/http/groups.rs");
    let re = regex::Regex::new(r#""/api/v1/(\w+)""#).unwrap();
    let in_source: std::collections::BTreeSet<String> =
        re.captures_iter(src).map(|c| c[1].to_string()).collect();
    let in_table: std::collections::BTreeSet<String> = group_cases()
        .into_iter()
        .map(|(n, _, _)| n.to_string())
        .collect();
    assert_eq!(
        in_source.difference(&in_table).collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "маршрут есть в http/groups.rs, но нет в таблице group_cases()"
    );
    assert_eq!(
        in_table.difference(&in_source).collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "команда есть в таблице, но нет маршрута в http/groups.rs"
    );
    assert_eq!(in_source.len(), 20);
}

/// Разворот группы в единицы акта (Phase 41.2 plan 06): `Action::ReadGroups`.
/// Отдельная функция: фильтр cargo по имени не видит кейсов внутри монолита.
/// Для manager/admin ожидается ровно 404 JSON-ошибкой (группы нет), а не 200:
/// `spa_fallback` на незарегистрированный маршрут отдаёт index.html с 200.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn groups_act_expansion_role_matrix() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let env = gt_env().await;
        let payload = json!({ "groupId": 999999 });

        let (status, _) = gt_post(
            &env,
            &env.employee_cookie,
            "groups_act_expansion",
            payload.clone(),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "employee -> groups_act_expansion -> ожидался 403, получен {status}"
        );

        for (who, cookie) in [
            ("manager", &env.manager_cookie),
            ("admin", &env.admin_cookie),
        ] {
            let (status, body) =
                gt_post(&env, cookie, "groups_act_expansion", payload.clone()).await;
            assert_eq!(
                status,
                StatusCode::NOT_FOUND,
                "{who} -> groups_act_expansion -> ожидался 404 (нет группы), получен {status} ({body})"
            );
        }
        env.ctx.shutdown.cancel();
    })
    .await
    .expect("groups_act_expansion_role_matrix exceeded 60s");
}

/// Справочник статусов устройств (Phase 41.1, D-06): `Action::ReadData`.
/// Отдельная функция, а не кейс монолита: фильтр cargo по имени теста
/// не видит кейсов внутри `role_endpoint_matrix_test`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn device_statuses_role_matrix() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let env = gt_env().await;

        let (status, _) = gt_post(
            &env,
            &env.employee_cookie,
            "device_statuses_list",
            json!({}),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "employee → device_statuses_list → ожидался 403, получен {status}"
        );

        for (who, cookie) in [
            ("manager", &env.manager_cookie),
            ("admin", &env.admin_cookie),
        ] {
            let (status, body) = gt_post(&env, cookie, "device_statuses_list", json!({})).await;
            assert_eq!(
                status,
                StatusCode::OK,
                "{who} → device_statuses_list → ожидался 200, получен {status}"
            );
            let items = body.as_array().unwrap_or_else(|| {
                panic!("{who}: ответ не массив (spa_fallback вместо роута?): {body}")
            });
            assert_eq!(items.len(), 6, "{who}: ожидалось шесть статусов");
        }
    })
    .await
    .expect("device_statuses_role_matrix exceeded 60s");
}

/// Справочник типов устройств (Phase 41.12, INT-14): `Action::ReadData`.
/// Отдельная функция по той же причине, что и у статусов. Ответ разбирается как
/// JSON-массив с конкретными подписями: `spa_fallback` на отсутствующий маршрут
/// отдаёт не массив, и тест краснеет (а не проходит по коду 200).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn device_types_role_matrix() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let env = gt_env().await;

        let (status, _) = gt_post(&env, &env.employee_cookie, "device_types_list", json!({})).await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "employee → device_types_list → ожидался 403, получен {status}"
        );

        for (who, cookie) in [
            ("manager", &env.manager_cookie),
            ("admin", &env.admin_cookie),
        ] {
            let (status, body) = gt_post(&env, cookie, "device_types_list", json!({})).await;
            assert_eq!(
                status,
                StatusCode::OK,
                "{who} → device_types_list → ожидался 200, получен {status}"
            );
            let items = body.as_array().unwrap_or_else(|| {
                panic!("{who}: ответ не массив (spa_fallback вместо роута?): {body}")
            });
            assert_eq!(items.len(), 2, "{who}: ожидалось два типа");
            let names: Vec<&str> = items
                .iter()
                .map(|it| {
                    it.get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or_else(|| panic!("{who}: у строки нет строкового name: {it}"))
                })
                .collect();
            assert_eq!(
                names,
                ["Устройство", "Принтер"],
                "{who}: подписи справочника device_types"
            );
        }
    })
    .await
    .expect("device_types_role_matrix exceeded 60s");
}

/// Состав группы для раскрытия строки в «Местах» (Phase 41.2 plan 06):
/// `Action::ReadPlaces`. Отдельная функция: фильтр cargo по имени не видит кейсов
/// внутри монолита. Для manager/admin ожидается 200 с JSON-массивом (пустым: группы
/// нет), а не index.html от `spa_fallback`, который тоже отдаёт 200.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn places_group_members_role_matrix() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let env = gt_env().await;
        let payload = json!({ "groupId": 999999 });

        let (status, _) = gt_post(
            &env,
            &env.employee_cookie,
            "places_group_members",
            payload.clone(),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "employee -> places_group_members -> ожидался 403, получен {status}"
        );

        for (who, cookie) in [
            ("manager", &env.manager_cookie),
            ("admin", &env.admin_cookie),
        ] {
            let (status, body) =
                gt_post(&env, cookie, "places_group_members", payload.clone()).await;
            assert_eq!(
                status,
                StatusCode::OK,
                "{who} -> places_group_members -> ожидался 200, получен {status}"
            );
            let items = body.as_array().unwrap_or_else(|| {
                panic!("{who}: ответ не массив (spa_fallback вместо роута?): {body}")
            });
            assert!(
                items.is_empty(),
                "{who}: несуществующая группа даёт пустой список"
            );
        }
        env.ctx.shutdown.cancel();
    })
    .await
    .expect("places_group_members_role_matrix exceeded 60s");
}

/// Вложения (Phase 41.3 plan 11, ATT-02, T-41.3-45): Employee не видит вложения
/// чужой заявки, устройства и картриджа (403); Manager не управляет удалёнными и
/// отчётом целостности (403); Admin получает JSON-ответы (200), а не index.html.
/// Отдельная функция: фильтр cargo по имени не видит кейсов внутри монолита.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn attachments_role_matrix_http() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let env = gt_env().await;
        let employee_id = env.employee.user_id.unwrap();
        let admin_id = env.admin.user_id.unwrap();

        // Заявка чужого автора (admin), устройство и картридж.
        gt_db_exec(
            &env.ctx,
            "INSERT INTO requests (request_type, status, requested_by_user_id, \
             created_at_utc, updated_at_utc) VALUES ('free_form', 'open', ?1, 1700000000, 1700000000)",
            vec![gt_int(admin_id)],
        )
        .await;
        let request_id = gt_db_i64(
            &env.ctx,
            "SELECT id FROM requests WHERE requested_by_user_id = ?1",
            vec![gt_int(admin_id)],
        )
        .await;
        let device_id = groups_seed_device(&env, "Тестовое устройство вложений", "ATT-INV-1").await;
        gt_db_exec(
            &env.ctx,
            "INSERT INTO cartridge_models (brand, model, created_at_utc, updated_at_utc) \
             VALUES ('Brand', 'M-ATT', 1700000000, 1700000000)",
            vec![],
        )
        .await;
        gt_db_exec(
            &env.ctx,
            "INSERT INTO cartridges (code, model_id, created_at_utc, updated_at_utc) \
             VALUES ('C-ATT001', (SELECT id FROM cartridge_models WHERE model = 'M-ATT'), \
             1700000000, 1700000000)",
            vec![],
        )
        .await;
        let cartridge_id = gt_db_i64(
            &env.ctx,
            "SELECT id FROM cartridges WHERE code = 'C-ATT001'",
            vec![],
        )
        .await;
        gt_db_exec(
            &env.ctx,
            "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes, \
             content_hash, uploaded_by_user_id, created_at_utc, deleted_at_utc) \
             VALUES ('request', ?1, 'a.pdf', 'application/pdf', 4, ?2, ?3, 1700000000, 1700000001)",
            vec![gt_int(request_id), gt_text(&"ab".repeat(32)), gt_int(admin_id)],
        )
        .await;
        let att_id = gt_db_i64(
            &env.ctx,
            "SELECT id FROM attachments WHERE parent_id = ?1",
            vec![gt_int(request_id)],
        )
        .await;
        assert!(employee_id > 0);

        // Employee: чужая заявка, устройство, картридж -> 403.
        for (kind, id) in [
            ("request", request_id),
            ("device", device_id),
            ("cartridge", cartridge_id),
        ] {
            let (status, _) = gt_post(
                &env,
                &env.employee_cookie,
                "attachments_list",
                json!({ "parentKind": kind, "parentId": id }),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "employee -> attachments_list({kind}) -> ожидался 403, получен {status}"
            );
        }

        // Manager: restore/purge/report -> 403.
        for (name, body) in [
            ("attachments_restore", json!({ "id": att_id })),
            ("attachments_purge", json!({ "id": att_id })),
            ("attachments_report", json!({})),
        ] {
            let (status, _) = gt_post(&env, &env.manager_cookie, name, body).await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "manager -> {name} -> ожидался 403, получен {status}"
            );
        }

        // Admin: настоящие JSON-ответы.
        let (status, body) = gt_post(
            &env,
            &env.admin_cookie,
            "attachments_list",
            json!({ "parentKind": "device", "parentId": device_id }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "admin -> attachments_list: {body}");
        assert!(body["items"].is_array(), "admin: не JSON списка: {body}");
        let (status, body) =
            gt_post(&env, &env.admin_cookie, "attachments_report", json!({})).await;
        assert_eq!(status, StatusCode::OK, "admin -> attachments_report: {body}");
        let (status, body) = gt_post(
            &env,
            &env.admin_cookie,
            "attachments_restore",
            json!({ "id": att_id }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "admin -> attachments_restore: {body}");

        // attachments_purge с родителем `request`, все три роли (Phase 57 plan 07): маршрут
        // открыт в прокси Link, поэтому отказ держит только сервер. Заявка своя у Сотрудника:
        // отказ не может объясняться тем, что она чужая.
        gt_db_exec(
            &env.ctx,
            "INSERT INTO requests (request_type, status, requested_by_user_id, \
             created_at_utc, updated_at_utc) VALUES ('free_form', 'open', ?1, 1700000000, 1700000000)",
            vec![gt_int(employee_id)],
        )
        .await;
        let own_id = gt_db_i64(
            &env.ctx,
            "SELECT id FROM requests WHERE requested_by_user_id = ?1",
            vec![gt_int(employee_id)],
        )
        .await;
        gt_db_exec(
            &env.ctx,
            "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes, \
             content_hash, uploaded_by_user_id, created_at_utc, deleted_at_utc) \
             VALUES ('request', ?1, 'b.pdf', 'application/pdf', 4, ?2, ?3, 1700000000, 1700000001)",
            vec![gt_int(own_id), gt_text(&"cd".repeat(32)), gt_int(employee_id)],
        )
        .await;
        let own_att = gt_db_i64(
            &env.ctx,
            "SELECT id FROM attachments WHERE parent_id = ?1 AND parent_kind = 'request'",
            vec![gt_int(own_id)],
        )
        .await;
        let (status, body) = gt_post(
            &env,
            &env.employee_cookie,
            "attachments_list",
            json!({ "parentKind": "request", "parentId": own_id }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "employee читает свою заявку: {body}");
        for (who, cookie, expected, left) in [
            ("employee", &env.employee_cookie, StatusCode::FORBIDDEN, 1),
            ("manager", &env.manager_cookie, StatusCode::FORBIDDEN, 1),
            ("admin", &env.admin_cookie, StatusCode::OK, 0),
        ] {
            let (status, body) =
                gt_post(&env, cookie, "attachments_purge", json!({ "id": own_att })).await;
            assert_eq!(status, expected, "{who} -> attachments_purge(request): {body}");
            let rows = gt_db_i64(
                &env.ctx,
                "SELECT COUNT(*) FROM attachments WHERE id = ?1",
                vec![gt_int(own_att)],
            )
            .await;
            assert_eq!(rows, left, "{who}: строк вложения после attachments_purge");
        }
        env.ctx.shutdown.cancel();
    })
    .await
    .expect("attachments_role_matrix_http exceeded 60s");
}

/// Операции `request_chat_*` с номером заявки: имя и тело.
fn request_chat_cases(request_id: i64, up_to: i64) -> [(&'static str, serde_json::Value); 5] {
    [
        ("request_chat_open", json!({ "requestId": request_id })),
        ("request_chat_events", json!({ "requestId": request_id })),
        (
            "request_chat_events_read",
            json!({ "requestId": request_id, "upToAuditId": up_to }),
        ),
        ("request_chat_people", json!({ "requestId": request_id })),
        (
            "request_chat_mute",
            json!({ "requestId": request_id, "muted": true }),
        ),
    ]
}

/// Та же операция путём десктопа: общий `build_request_chat_*` от имени `who`.
async fn request_chat_build(
    ctx: &AppCtx,
    who: &Identity,
    name: &str,
    body: &serde_json::Value,
) -> Result<serde_json::Value, AppError> {
    use trackly_app::tauri_cmds::request_chat as rc;
    fn arg<T: serde::de::DeserializeOwned>(v: &serde_json::Value) -> T {
        serde_json::from_value(v.clone()).expect("тело операции")
    }
    fn val<T: serde::Serialize>(v: T) -> serde_json::Value {
        serde_json::to_value(v).expect("ответ операции")
    }
    match name {
        "request_chat_open" => rc::build_request_chat_open(ctx, who, arg(body))
            .await
            .map(val),
        "request_chat_events" => rc::build_request_chat_events(ctx, who, arg(body))
            .await
            .map(val),
        "request_chat_events_read" => rc::build_request_chat_events_read(ctx, who, arg(body))
            .await
            .map(val),
        "request_chat_unread" => rc::build_request_chat_unread(ctx, who).await.map(val),
        "request_chat_search" => rc::build_request_chat_search(ctx, who, arg(body))
            .await
            .map(val),
        "request_chat_people" => rc::build_request_chat_people(ctx, who, arg(body))
            .await
            .map(val),
        "request_chat_mute" => rc::build_request_chat_mute(ctx, who, arg(body))
            .await
            .map(val),
        "requests_feed" => rc::build_requests_feed(ctx, who, arg(body)).await.map(val),
        "requests_search" => rc::build_requests_search(ctx, who, arg(body))
            .await
            .map(val),
        other => panic!("нет ветки для {other}"),
    }
}

/// Лента заявок (Фаза 57-04): открыта всем трём ролям, состав и `role` зависят от вызывающего,
/// без сессии 401. Десктопный путь обязан ответить тем же.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn requests_feed_role_matrix_http() {
    use im_support::http::post;

    let w = request_chat_support::world().await;
    let (ctx, rid) = (&w.ctx, w.request);
    request_chat_support::sent(ctx, &w.author.ck, w.conv, "rfm-0001", "Не печатает").await;
    let ad = chat_support::seed_request(ctx, w.author.id, "ad_register", "open").await;
    let page = json!({ "group": "all", "cursor": null, "limit": 50 });
    let by_ids = json!({ "group": "active", "requestIds": [rid, ad] });

    for (who, role, want) in [
        (&w.admin, Role::Admin, vec![rid]),
        (&w.manager, Role::Manager, vec![rid]),
        (&w.author, Role::Employee, vec![rid]),
        (&w.participant, Role::Employee, vec![rid]),
        (&w.outsider, Role::Employee, vec![]),
    ] {
        let me = chat_support::ident(who.id, role.clone());
        for body in [&page, &by_ids] {
            let (st, http) = post(ctx, "requests_feed", &who.ck, body.clone()).await;
            assert_eq!(st, StatusCode::OK, "{} -> requests_feed: {http}", who.name);
            assert_eq!(http["role"], role.as_str(), "{}: {http}", who.name);
            let got: Vec<i64> = http["items"]
                .as_array()
                .expect("items")
                .iter()
                .map(|i| i["request"]["id"].as_i64().expect("id"))
                .collect();
            assert_eq!(got, want, "{}: {http}", who.name);
            let desktop = request_chat_build(ctx, &me, "requests_feed", body)
                .await
                .expect("build requests_feed");
            assert_eq!(desktop, http, "{}: транспорты разошлись", who.name);
        }
    }
    for body in [page, by_ids] {
        let (st, http) = post(ctx, "requests_feed", "", body).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "без сессии: {http}");
    }
    ctx.shutdown.cancel();
}

/// Поиск заявок по данным (Фаза 57-05): открыт всем трём ролям, находит только доступное,
/// `ad_register` - лишь Администратору с `includeAdRegister`. Без сессии 401.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn requests_search_role_matrix_http() {
    use im_support::http::post;

    let w = request_chat_support::world().await;
    let ctx = &w.ctx;
    // Автор - сотрудник: заявка находится по его ФИО.
    let ad = chat_support::seed_request(ctx, w.author.id, "ad_register", "open").await;
    let plain = json!({ "query": w.author.name });
    let with_ad = json!({ "query": w.author.name, "includeAdRegister": true });
    for (who, role) in [
        (&w.admin, Role::Admin),
        (&w.manager, Role::Manager),
        (&w.author, Role::Employee),
        (&w.participant, Role::Employee),
        (&w.outsider, Role::Employee),
    ] {
        let me = chat_support::ident(who.id, role.clone());
        for (body, asked) in [(&plain, false), (&with_ad, true)] {
            let mut want = std::collections::BTreeSet::new();
            if who.id != w.outsider.id {
                want.insert(w.request);
            }
            if asked && role == Role::Admin {
                want.insert(ad);
            }
            let (st, http) = post(ctx, "requests_search", &who.ck, body.clone()).await;
            assert_eq!(st, StatusCode::OK, "{} -> search: {http}", who.name);
            let got: std::collections::BTreeSet<i64> = http["items"]
                .as_array()
                .expect("items")
                .iter()
                .map(|i| i["row"]["request"]["id"].as_i64().expect("id"))
                .collect();
            assert_eq!(got, want, "{}: {http}", who.name);
            let desktop = request_chat_build(ctx, &me, "requests_search", body)
                .await
                .expect("build requests_search");
            assert_eq!(desktop, http, "{}: транспорты разошлись", who.name);
        }
    }
    let (st, http) = post(ctx, "requests_search", "", plain).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED, "без сессии: {http}");
    ctx.shutdown.cancel();
}

/// Чат заявки (Фаза 56, план 38, T-56-38-01/02): семь операций x Администратор, Менеджер,
/// автор, участник, посторонний, без сессии. Ответ сверяется по телу: 404 даёт и
/// отсутствующий маршрут, а 200 - `spa_fallback`; `im_support::http::post` требует
/// `application/json`. Десктопный путь обязан ответить тем же.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn request_chat_role_matrix_http() {
    use im_support::http::post;

    let w = request_chat_support::world().await;
    let (ctx, rid) = (&w.ctx, w.request);
    request_chat_support::sent(ctx, &w.author.ck, w.conv, "rcm-0001", "Не печатает").await;
    let last = chat_support::audit(ctx, rid, "create", Some(w.author.id), None, 100).await;
    let search_body = json!({ "query": "печатает" });

    for (who, role) in [
        (&w.admin, Role::Admin),
        (&w.manager, Role::Manager),
        (&w.author, Role::Employee),
        (&w.participant, Role::Employee),
    ] {
        let me = chat_support::ident(who.id, role);
        for (name, body) in request_chat_cases(rid, last) {
            let (st, http) = post(ctx, name, &who.ck, body.clone()).await;
            assert_eq!(st, StatusCode::OK, "{} -> {name}: {http}", who.name);
            match name {
                "request_chat_open" => {
                    assert_eq!(http["state"], "ok", "{http}");
                    assert_eq!(http["conversation"]["id"], w.conv, "{http}");
                    assert_eq!(http["events"][0]["auditId"], last, "{http}");
                }
                "request_chat_events" => {
                    assert_eq!(http["events"][0]["auditId"], last, "{http}");
                }
                "request_chat_people" => {
                    let has = |id: i64| {
                        http["items"]
                            .as_array()
                            .expect("items")
                            .iter()
                            .any(|p| p["userId"] == id)
                    };
                    assert!(has(w.author.id) && !has(w.outsider.id), "{http}");
                }
                // Записи сверяются до вызова десктопного пути: он сделал бы то же самое.
                "request_chat_events_read" => {
                    assert!(http.is_null(), "{http}");
                    let ev = ctx.request_chat.events(&me, rid).await.expect("events");
                    assert_eq!(ev.read_audit_id, last, "{}: не записано", who.name);
                }
                "request_chat_mute" => {
                    assert!(http.is_null(), "{http}");
                    let un = ctx.request_chat.unread(&me).await.expect("unread");
                    assert_eq!(un.muted_request_ids, [rid], "{}: не записано", who.name);
                }
                other => panic!("нет ожидания для {other}"),
            }
            let desktop = request_chat_build(ctx, &me, name, &body)
                .await
                .unwrap_or_else(|e| panic!("{} -> build {name}: {e:?}", who.name));
            assert_eq!(
                desktop, http,
                "{} -> {name}: транспорты разошлись",
                who.name
            );
        }
        let (st, un) = post(ctx, "request_chat_unread", &who.ck, json!({})).await;
        assert_eq!(st, StatusCode::OK, "{} -> unread: {un}", who.name);
        assert_eq!(un["migrated"], true, "{un}");
        assert_eq!(un["mutedRequestIds"], json!([rid]), "{}: {un}", who.name);
        // Осталось только чужое сообщение: событие прочитано, своё не считается.
        let want = if who.id == w.author.id {
            json!([])
        } else {
            json!([{
                "requestId": rid, "count": 1, "requestType": "repair",
                "involved": who.id == w.participant.id, "mentions": 0, "reactions": 0,
                "lastSeq": 1, "lastAuditId": 0,
            }])
        };
        assert_eq!(un["items"], want, "{}: {un}", who.name);
        let desktop = request_chat_build(ctx, &me, "request_chat_unread", &json!({}))
            .await
            .expect("build unread");
        assert_eq!(desktop, un, "{}: транспорты разошлись", who.name);

        let (st, found) = post(ctx, "request_chat_search", &who.ck, search_body.clone()).await;
        assert_eq!(st, StatusCode::OK, "{} -> search: {found}", who.name);
        assert_eq!(found["items"].as_array().map(Vec::len), Some(1), "{found}");
        assert_eq!(found["items"][0]["requestId"], rid, "{found}");
        let built = request_chat_build(ctx, &me, "request_chat_search", &search_body)
            .await
            .expect("build search");
        assert_eq!(built, found, "{}: пути разошлись", who.name);
    }

    // Посторонний: 404 нашей ошибкой, а не отсутствием маршрута; чужая и
    // несуществующая заявка неотличимы.
    let out = chat_support::ident(w.outsider.id, Role::Employee);
    for id in [rid, 999_999] {
        for (name, body) in request_chat_cases(id, last) {
            let (st, http) = post(ctx, name, &w.outsider.ck, body.clone()).await;
            assert_eq!(st, StatusCode::NOT_FOUND, "посторонний -> {name}: {http}");
            assert_eq!(http["code"], "NOT_FOUND", "{name}: {http}");
            assert_eq!(
                http["details"],
                json!({ "entity": "request", "id": id }),
                "{name}: {http}"
            );
            let e = request_chat_build(ctx, &out, name, &body)
                .await
                .expect_err("посторонний на десктопном пути");
            assert_eq!(serde_json::to_value(&e).unwrap(), http, "{name}");
        }
    }
    let (st, un) = post(ctx, "request_chat_unread", &w.outsider.ck, json!({})).await;
    assert_eq!(st, StatusCode::OK, "посторонний -> unread: {un}");
    let max = un["maxAuditId"].as_i64().expect("maxAuditId");
    assert!(max >= last, "{un}");
    assert_eq!(
        un,
        json!({ "migrated": true, "items": [], "mutedRequestIds": [], "maxAuditId": max })
    );
    let (st, found) = post(
        ctx,
        "request_chat_search",
        &w.outsider.ck,
        search_body.clone(),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "посторонний -> search: {found}");
    assert_eq!(found, json!({ "items": [], "hasMore": false }));

    // Без сессии: 401 на всех семи.
    let mut all = request_chat_cases(rid, last).to_vec();
    all.push(("request_chat_unread", json!({})));
    all.push(("request_chat_search", search_body.clone()));
    assert_eq!(all.len(), 7);
    for (name, body) in all {
        let (st, http) = post(ctx, name, "", body).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "без сессии -> {name}: {http}");
    }
    ctx.shutdown.cancel();
}

/// Три чтения списка «Устройства» с контейнерами (Phase 41.9 plan 05, T-41.9-13/14/15):
/// без сессии 401, Employee 403, Manager/Admin получают JSON нужной формы (а не
/// index.html от `spa_fallback`, тоже отдающий 200). Отдельная функция: фильтр cargo
/// по имени не видит кейсов внутри монолита.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn devices_container_reads_role_matrix() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let env = gt_env().await;
        let filter =
            serde_json::to_value(trackly_app::dto::device::DeviceFilter::default()).unwrap();
        let cases = [
            (
                "devices_list_entries",
                json!({ "filter": filter, "pagination": { "limit": 10, "offset": 0 } }),
                "rows",
            ),
            (
                "devices_list_containers",
                json!({ "filter": filter, "query": null }),
                "containers",
            ),
            (
                "devices_group_children",
                json!({ "groupId": 999999, "pagination": { "limit": 10, "offset": 0 } }),
                "rows",
            ),
        ];
        for (name, payload, field) in cases {
            let status = post_with_cookie(
                gt_app(&env.ctx),
                &format!("/api/v1/{name}"),
                payload.clone(),
                None,
            )
            .await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{name} без сессии");

            let (status, _) = gt_post(&env, &env.employee_cookie, name, payload.clone()).await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "employee -> {name} -> ожидался 403, получен {status}"
            );

            for (who, cookie) in [
                ("manager", &env.manager_cookie),
                ("admin", &env.admin_cookie),
            ] {
                let (status, body) = gt_post(&env, cookie, name, payload.clone()).await;
                assert_ne!(status, StatusCode::UNAUTHORIZED, "{who} -> {name}");
                assert_ne!(status, StatusCode::FORBIDDEN, "{who} -> {name}");
                assert_eq!(status, StatusCode::OK, "{who} -> {name}: {body}");
                assert!(
                    body.get(field).and_then(|v| v.as_array()).is_some(),
                    "{who} -> {name}: нет массива {field} (spa_fallback вместо роута?): {body}"
                );
            }
        }
        env.ctx.shutdown.cancel();
    })
    .await
    .expect("devices_container_reads_role_matrix exceeded 60s");
}

// ---------------------------------------------------------------------------
// Phase 41.4 plan 14: ремонтные заявки — роли и серверные блокировки на обоих
// транспортах. spa_fallback прячет забытые маршруты, поэтому каждая команда
// проверяется живым build_router: без сессии 401, у сотрудника 403.
// ---------------------------------------------------------------------------

/// Команды, закрытые для сотрудника целиком (персонал: Admin | Manager).
fn repair_staff_only_cases() -> Vec<(&'static str, serde_json::Value)> {
    let dto = |extra: serde_json::Value| {
        let mut v = json!({ "requestId": 999999, "version": 1 });
        if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
            for (k, x) in e {
                o.insert(k.clone(), x.clone());
            }
        }
        json!({ "dto": v })
    };
    vec![
        ("repairs_last_places", json!({})),
        ("repairs_open_for_devices", json!({ "deviceIds": [1] })),
        (
            "repairs_accept",
            json!({ "requestId": 999999, "version": 1, "choice": { "kind": "stay" } }),
        ),
        (
            "repairs_move_to_storage",
            json!({ "requestId": 999999, "version": 1, "placeId": 1 }),
        ),
        (
            "repairs_send",
            dto(json!({
                "dateUtc": 1700000000, "giverName": "Иванов И.И.", "receiverName": "Петров П.П.",
                "servicePlaceId": 1, "faultDescription": "Не включается"
            })),
        ),
        (
            "repairs_receive",
            dto(json!({
                "dateUtc": 1700000000, "receivedByName": "Петров П.П.", "placeId": 1,
                "returnToWorkplace": false, "worksDone": null, "cost": null
            })),
        ),
        (
            "repairs_complete",
            dto(json!({ "placeId": null, "notes": null })),
        ),
        ("repairs_cancel_repair", dto(json!({}))),
        ("repairs_reject", dto(json!({ "notes": null }))),
        ("repairs_assign_device", dto(json!({ "deviceId": 1 }))),
        ("repairs_merge_into_open", dto(json!({ "deviceId": 1 }))),
        ("repairs_device_history", json!({ "deviceId": 1 })),
        (
            "repairs_link_scans",
            json!({ "visitId": 999999, "attachmentIds": [] }),
        ),
        ("repairs_render_act", json!({ "visitId": 999999 })),
        (
            "repairs_render_device_report",
            json!({ "deviceId": 999999 }),
        ),
        (
            "reports_list_repairs",
            json!({
                "filter": {
                    "date_from_utc": null, "date_to_utc": null, "place_id": null,
                    "status_id": null, "type_id": null, "act_type": null,
                    "model_id": null, "color": null, "search": null
                },
                "period": {
                    "mode": "year", "year": 2026, "month": null,
                    "date_from": null, "date_to": null
                }
            }),
        ),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn repairs_role_matrix_http() {
    let env = gt_env().await;
    for (name, payload) in repair_staff_only_cases() {
        let status = post_with_cookie(
            gt_app(&env.ctx),
            &format!("/api/v1/{name}"),
            payload.clone(),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{name} без сессии");

        let (status, body) = gt_post(&env, &env.employee_cookie, name, payload.clone()).await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "Employee → {name} → ожидали 403, получили {status} ({body})"
        );

        for (who, cookie) in [
            ("Admin", &env.admin_cookie),
            ("Manager", &env.manager_cookie),
        ] {
            let (status, body) = gt_post(&env, cookie, name, payload.clone()).await;
            assert!(
                !GROUP_NOT_REACHED.contains(&status),
                "{who} → {name} → не дошёл до логики: {status} ({body})"
            );
        }
    }

    // Открытые всем ролям: repairs_create и repairs_device_options.
    for (who, cookie) in [
        ("Admin", &env.admin_cookie),
        ("Manager", &env.manager_cookie),
        ("Employee", &env.employee_cookie),
    ] {
        let (status, body) = gt_post(&env, cookie, "repairs_device_options", json!({})).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "{who} → repairs_device_options: {body}"
        );
        let (status, body) = gt_post(
            &env,
            cookie,
            "repairs_create",
            json!({ "dto": { "deviceId": null, "description": "Не загружается" } }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{who} → repairs_create: {body}");
    }
    for (name, payload) in [
        ("repairs_device_options", json!({})),
        (
            "repairs_create",
            json!({ "dto": { "deviceId": null, "description": "x" } }),
        ),
        ("repairs_get_state", json!({ "requestId": 1 })),
    ] {
        let status =
            post_with_cookie(gt_app(&env.ctx), &format!("/api/v1/{name}"), payload, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{name} без сессии");
    }
    // Контроль: несуществующий путь /api/ даёт 404, а не маскируется spa_fallback.
    let status = post_with_cookie(
        gt_app(&env.ctx),
        "/api/v1/repairs_no_such_command",
        json!({}),
        Some(&env.admin_cookie),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "контрольный путь");
    env.ctx.shutdown.cancel();
}

/// Tauri-путь: build_repairs_* с Identity каждой роли.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn repairs_role_matrix_tauri_path() {
    use trackly_app::dto::repair::{
        RepairAssignDeviceDto, RepairCancelDto, RepairCompleteDto, RepairMergeDto,
        RepairMoveChoiceDto, RepairReceiveDto, RepairRejectDto, RepairSendDto,
    };
    use trackly_app::tauri_cmds::repairs as r;

    let env = gt_env().await;
    let cancel = || RepairCancelDto {
        request_id: 999999,
        version: 1,
    };
    for (who, caller) in [("Admin", &env.admin), ("Manager", &env.manager)] {
        // Для персонала гейт пропускает (ошибка допустима любая, кроме Forbidden).
        let results: Vec<(&str, Result<(), AppError>)> = vec![
            (
                "last_places",
                r::build_repairs_last_places(&env.ctx, caller)
                    .await
                    .map(|_| ()),
            ),
            (
                "open_for_devices",
                r::build_repairs_open_for_devices(&env.ctx, caller, vec![1])
                    .await
                    .map(|_| ()),
            ),
            (
                "accept",
                r::build_repairs_accept(&env.ctx, caller, 999999, 1, RepairMoveChoiceDto::Stay)
                    .await
                    .map(|_| ()),
            ),
            (
                "move_to_storage",
                r::build_repairs_move_to_storage(&env.ctx, caller, 999999, 1, 1)
                    .await
                    .map(|_| ()),
            ),
            (
                "cancel_repair",
                r::build_repairs_cancel_repair(&env.ctx, caller, cancel())
                    .await
                    .map(|_| ()),
            ),
            (
                "link_scans",
                r::build_repairs_link_scans(&env.ctx, caller, 999999, vec![])
                    .await
                    .map(|_| ()),
            ),
            (
                "render_act",
                r::build_repairs_render_act(&env.ctx, caller, 999999)
                    .await
                    .map(|_| ()),
            ),
            (
                "render_device_report",
                r::build_repairs_render_device_report(&env.ctx, caller, 999999)
                    .await
                    .map(|_| ()),
            ),
        ];
        for (n, res) in results {
            assert!(
                !matches!(res, Err(AppError::Forbidden)),
                "{who} → build_repairs_{n} → Forbidden"
            );
        }
    }

    let emp = &env.employee;
    let forbidden: Vec<(&str, Result<(), AppError>)> = vec![
        (
            "last_places",
            r::build_repairs_last_places(&env.ctx, emp)
                .await
                .map(|_| ()),
        ),
        (
            "open_for_devices",
            r::build_repairs_open_for_devices(&env.ctx, emp, vec![1])
                .await
                .map(|_| ()),
        ),
        (
            "accept",
            r::build_repairs_accept(&env.ctx, emp, 999999, 1, RepairMoveChoiceDto::Stay)
                .await
                .map(|_| ()),
        ),
        (
            "move_to_storage",
            r::build_repairs_move_to_storage(&env.ctx, emp, 999999, 1, 1)
                .await
                .map(|_| ()),
        ),
        (
            "send",
            r::build_repairs_send(
                &env.ctx,
                emp,
                RepairSendDto {
                    request_id: 999999,
                    version: 1,
                    date_utc: 1700000000,
                    giver_name: "Иванов И.И.".into(),
                    receiver_name: "Петров П.П.".into(),
                    service_place_id: 1,
                    fault_description: "x".into(),
                },
            )
            .await
            .map(|_| ()),
        ),
        (
            "receive",
            r::build_repairs_receive(
                &env.ctx,
                emp,
                RepairReceiveDto {
                    request_id: 999999,
                    version: 1,
                    date_utc: 1700000000,
                    received_by_name: "Петров П.П.".into(),
                    place_id: 1,
                    return_to_workplace: false,
                    works_done: None,
                    cost: None,
                },
            )
            .await
            .map(|_| ()),
        ),
        (
            "complete",
            r::build_repairs_complete(
                &env.ctx,
                emp,
                RepairCompleteDto {
                    request_id: 999999,
                    version: 1,
                    place_id: None,
                    notes: None,
                },
            )
            .await
            .map(|_| ()),
        ),
        (
            "cancel_repair",
            r::build_repairs_cancel_repair(&env.ctx, emp, cancel())
                .await
                .map(|_| ()),
        ),
        (
            "reject",
            r::build_repairs_reject(
                &env.ctx,
                emp,
                RepairRejectDto {
                    request_id: 999999,
                    version: 1,
                    notes: None,
                },
            )
            .await
            .map(|_| ()),
        ),
        (
            "assign_device",
            r::build_repairs_assign_device(
                &env.ctx,
                emp,
                RepairAssignDeviceDto {
                    request_id: 999999,
                    version: 1,
                    device_id: 1,
                },
            )
            .await
            .map(|_| ()),
        ),
        (
            "merge_into_open",
            r::build_repairs_merge_into_open(
                &env.ctx,
                emp,
                RepairMergeDto {
                    request_id: 999999,
                    version: 1,
                    device_id: 1,
                },
            )
            .await
            .map(|_| ()),
        ),
        (
            "device_history",
            r::build_repairs_device_history(&env.ctx, emp, 1)
                .await
                .map(|_| ()),
        ),
        (
            "link_scans",
            r::build_repairs_link_scans(&env.ctx, emp, 999999, vec![])
                .await
                .map(|_| ()),
        ),
        (
            "render_act",
            r::build_repairs_render_act(&env.ctx, emp, 999999)
                .await
                .map(|_| ()),
        ),
        (
            "render_device_report",
            r::build_repairs_render_device_report(&env.ctx, emp, 999999)
                .await
                .map(|_| ()),
        ),
    ];
    for (n, res) in forbidden {
        assert!(
            matches!(res, Err(AppError::Forbidden)),
            "Employee → build_repairs_{n} → ожидали Forbidden, получили {res:?}"
        );
    }
    // Открыто всем ролям.
    for caller in [&env.admin, &env.manager, &env.employee] {
        r::build_repairs_device_options(&env.ctx, caller)
            .await
            .expect("device_options");
    }
    env.ctx.shutdown.cancel();
}

/// repairs_get_state и requests_get: автор и участник — 200, посторонний сотрудник — 403.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn repairs_get_state_visibility_http() {
    let env = gt_env().await;
    let (st, body) = gt_post(
        &env,
        &env.employee_cookie,
        "repairs_create",
        json!({ "dto": { "deviceId": null, "description": "Не загружается" } }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "create: {body}");
    let rid = body["request"]["id"].as_i64().expect("id заявки");

    // Второй сотрудник, не участник.
    let (_outsider, outsider_id) =
        gt_make_user(&env.ctx, "gt_outsider", "Кузнецов К.К.", Role::Employee).await;
    let store = RusqliteSessionStore::new(env.ctx.writer.clone(), env.ctx.readers.clone());
    let outsider_cookie = create_session_cookie(&store, outsider_id, Role::Employee)
        .await
        .expect("session");

    for name in ["repairs_get_state", "requests_get"] {
        let payload = if name == "requests_get" {
            json!({ "id": rid })
        } else {
            json!({ "requestId": rid })
        };
        let (st, b) = gt_post(&env, &env.employee_cookie, name, payload.clone()).await;
        assert_eq!(st, StatusCode::OK, "автор → {name}: {b}");
        let (st, b) = gt_post(&env, &env.manager_cookie, name, payload.clone()).await;
        assert_eq!(st, StatusCode::OK, "персонал → {name}: {b}");
        let (st, _) = gt_post(&env, &outsider_cookie, name, payload.clone()).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "посторонний → {name}");
    }

    // Участник (присоединился к открытой заявке) видит состояние.
    gt_db_exec(
        &env.ctx,
        "INSERT INTO request_participants (request_id, user_id, joined_at_utc) \
         VALUES (?1, ?2, 1700000001)",
        vec![gt_int(rid), gt_int(outsider_id)],
    )
    .await;
    let (st, b) = gt_post(
        &env,
        &outsider_cookie,
        "repairs_get_state",
        json!({ "requestId": rid }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "участник → repairs_get_state: {b}");
    env.ctx.shutdown.cancel();
}

/// D-21 и D-22 по HTTP: открытая ремонтная заявка блокирует ручную смену статуса/места
/// устройства и включение его в акт, ответ — 409 с JSON-телом.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn repairs_open_request_blocks_device_update_and_act_over_http() {
    use trackly_app::dto::act::{ActCreateDto, ActItemNewDto};
    use trackly_app::dto::number_template::NumberFieldInput;

    let env = gt_env().await;
    let device = groups_seed_device(&env, "Принтер для проверки", "INV-REP-1").await;
    let place = groups_seed_place(&env, "Кабинет ремонта").await;
    let other_status = gt_db_i64(
        &env.ctx,
        "SELECT id FROM device_statuses WHERE id <> 1 ORDER BY id LIMIT 1",
        vec![],
    )
    .await;
    let version = gt_db_i64(
        &env.ctx,
        "SELECT version FROM devices WHERE id = ?1",
        vec![gt_int(device)],
    )
    .await;

    let (st, body) = gt_post(
        &env,
        &env.manager_cookie,
        "repairs_create",
        json!({ "dto": { "deviceId": device, "description": "Не печатает" } }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "create: {body}");

    // D-21: смена статуса и смена места — отказ.
    for patch in [
        json!({ "status_id": other_status }),
        json!({ "place_id": place }),
    ] {
        let (st, b) = gt_post(
            &env,
            &env.manager_cookie,
            "devices_update",
            json!({ "id": device, "version": version, "patch": patch }),
        )
        .await;
        assert_eq!(st, StatusCode::CONFLICT, "D-21 {patch}: {b}");
        assert_eq!(b["code"], "CONFLICT", "тело ошибки: {b}");
    }
    // Ничего не изменилось.
    assert_eq!(
        gt_db_i64(
            &env.ctx,
            "SELECT status_id FROM devices WHERE id = ?1",
            vec![gt_int(device)]
        )
        .await,
        1
    );

    // D-22: акт с этим устройством — отказ.
    let dto = ActCreateDto {
        number_input: NumberFieldInput {
            value: "REP-1".into(),
            ..Default::default()
        },
        giver_name: "Иванов И.И.".into(),
        receiver_name: "Петров П.П.".into(),
        items: vec![ActItemNewDto {
            device_id: device,
            device_ids: vec![device],
            quantity: 1,
        }],
        ..Default::default()
    };
    let (st, b) = gt_post(
        &env,
        &env.manager_cookie,
        "acts_create",
        json!({ "payload": dto }),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "D-22: {b}");
    assert_eq!(
        gt_db_i64(&env.ctx, "SELECT COUNT(*) FROM acts", vec![]).await,
        0,
        "акт не должен создаваться"
    );
    env.ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// Phase 41.4, план 41 (раунд 3): путь сотрудника на живом роутере (D-38, D-40)
// ---------------------------------------------------------------------------

/// Устройство в группе АРМ сотрудника: тот же набор строк, что у
/// `repair_support::seed_user_group` (область `employee_device_ids`).
async fn gt_seed_employee_device(env: &GtEnv, name: &str, inv: &str) -> i64 {
    let employee_id = env.employee.user_id.expect("employee id");
    gt_db_exec(
        &env.ctx,
        "INSERT INTO devices (type_id, name, inventory_number, place_id, status_id, \
         created_at_utc, updated_at_utc, version) \
         VALUES (1, ?1, ?2, NULL, 1, 1700000000, 1700000000, 1)",
        vec![gt_text(name), gt_text(inv)],
    )
    .await;
    let device_id = gt_db_i64(
        &env.ctx,
        "SELECT id FROM devices WHERE inventory_number = ?1",
        vec![gt_text(inv)],
    )
    .await;
    gt_db_exec(
        &env.ctx,
        "INSERT INTO group_types (code, name, behavior, created_at_utc, updated_at_utc) \
         VALUES ('arm_gt41', 'АРМ-тест', 'workstation', 1700000000, 1700000000)",
        vec![],
    )
    .await;
    let type_id = gt_db_i64(
        &env.ctx,
        "SELECT id FROM group_types WHERE code = 'arm_gt41'",
        vec![],
    )
    .await;
    gt_db_exec(
        &env.ctx,
        "INSERT INTO group_type_properties (type_id, name, data_type, created_at_utc, \
         updated_at_utc) VALUES (?1, 'Пользователи', 'users', 1700000000, 1700000000)",
        vec![gt_int(type_id)],
    )
    .await;
    let prop_id = gt_db_i64(
        &env.ctx,
        "SELECT id FROM group_type_properties WHERE type_id = ?1",
        vec![gt_int(type_id)],
    )
    .await;
    gt_db_exec(
        &env.ctx,
        "INSERT INTO groups (type_id, name, seq, version, created_at_utc, updated_at_utc) \
         VALUES (?1, 'АРМ сотрудника', 1, 1, 1700000000, 1700000000)",
        vec![gt_int(type_id)],
    )
    .await;
    let group_id = gt_db_i64(
        &env.ctx,
        "SELECT id FROM groups WHERE type_id = ?1",
        vec![gt_int(type_id)],
    )
    .await;
    gt_db_exec(
        &env.ctx,
        "INSERT INTO group_devices (device_id, group_id, added_at_utc) \
         VALUES (?1, ?2, 1700000000)",
        vec![gt_int(device_id), gt_int(group_id)],
    )
    .await;
    gt_db_exec(
        &env.ctx,
        "INSERT INTO group_property_values (group_id, property_id, value_ref, updated_at_utc) \
         VALUES (?1, ?2, ?3, 1700000000)",
        vec![gt_int(group_id), gt_int(prop_id), gt_int(employee_id)],
    )
    .await;
    device_id
}

/// Сотрудник по HTTP: создание ремонта, карточка, отмена, поглощённая и удалённая
/// заявки. Отдельная функция (а не кейс монолита), см. `device_statuses_role_matrix`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn employee_repair_ui_flow_http() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let env = gt_env().await;
        let emp = env.employee_cookie.clone();
        let dev = gt_seed_employee_device(&env, "ПК-1", "INV-GT41-1").await;
        let dev2 = gt_seed_employee_device_extra(&env, "ПК-2", "INV-GT41-2").await;

        // Что видит сотрудник при создании.
        let (st, body) = gt_post(&env, &emp, "repairs_device_options", json!({})).await;
        assert_eq!(st, StatusCode::OK, "repairs_device_options: {body}");

        // Ремонт на устройство своей группы АРМ.
        let (st, created) = gt_post(
            &env,
            &emp,
            "repairs_create",
            json!({ "dto": { "deviceId": dev, "description": "Не включается" } }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "repairs_create(device): {created}");
        let rid = created["request"]["id"].as_i64().expect("request id");
        let ver = created["request"]["version"].as_i64().expect("version");

        let (st, body) = gt_post(&env, &emp, "requests_get", json!({ "id": rid })).await;
        assert_eq!(st, StatusCode::OK, "requests_get: {body}");
        let (st, body) = gt_post(&env, &emp, "requests_get_history", json!({ "id": rid })).await;
        assert_eq!(st, StatusCode::OK, "requests_get_history: {body}");

        // Карточка: подпись статуса приходит в DTO (устройство засеяно статусом id=1).
        let (st, state) =
            gt_post(&env, &emp, "repairs_get_state", json!({ "requestId": rid })).await;
        assert_eq!(st, StatusCode::OK, "repairs_get_state: {state}");
        let expected = gt_db_string(
            &env.ctx,
            "SELECT ds.name FROM devices d JOIN device_statuses ds ON ds.id = d.status_id \
             WHERE d.id = ?1",
            vec![gt_int(dev)],
        )
        .await;
        assert!(!expected.is_empty());
        assert_eq!(
            state["deviceStatusName"].as_str(),
            Some(expected.as_str()),
            "deviceStatusName должен совпасть с device_statuses.name: {state}"
        );

        for kind_name in ["attachments_list", "attachments_history"] {
            let (st, body) = gt_post(
                &env,
                &emp,
                kind_name,
                json!({ "parentKind": "request", "parentId": rid }),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{kind_name}: {body}");
        }
        let (st, body) = gt_post(&env, &emp, "requests_counts", json!({})).await;
        assert_eq!(st, StatusCode::OK, "requests_counts: {body}");
        let (st, body) = gt_post(&env, &emp, "requests_list_categories", json!({})).await;
        assert_eq!(st, StatusCode::OK, "requests_list_categories: {body}");
        let (st, body) = gt_post(&env, &emp, "request_printer_options", json!({})).await;
        assert_eq!(st, StatusCode::OK, "request_printer_options: {body}");

        // Отмена автором: заявка остаётся доступной.
        let (st, cancelled) = gt_post(
            &env,
            &emp,
            "repairs_cancel_by_author",
            json!({ "dto": { "requestId": rid, "version": ver } }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "repairs_cancel_by_author: {cancelled}");
        let (st, body) = gt_post(&env, &emp, "requests_get", json!({ "id": rid })).await;
        assert_eq!(st, StatusCode::OK, "requests_get после отмены: {body}");
        assert_eq!(body["status"], "cancelled");
        let (st, body) =
            gt_post(&env, &emp, "repairs_get_state", json!({ "requestId": rid })).await;
        assert_eq!(st, StatusCode::OK, "repairs_get_state после отмены: {body}");

        // «Другое» сотрудника, поглощённое персоналом в открытую заявку устройства.
        let (st, staff_req) = gt_post(
            &env,
            &env.admin_cookie,
            "repairs_create",
            json!({ "dto": { "deviceId": dev2, "description": "Греется" } }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "admin repairs_create: {staff_req}");
        let target_id = staff_req["request"]["id"].as_i64().unwrap();
        let (st, body) = gt_post(
            &env,
            &env.admin_cookie,
            "repairs_accept",
            json!({
                "requestId": target_id,
                "version": staff_req["request"]["version"],
                "choice": { "kind": "stay" }
            }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "admin repairs_accept target: {body}");

        let (st, other) = gt_post(
            &env,
            &emp,
            "repairs_create",
            json!({ "dto": { "deviceId": null, "description": "Шумит и греется" } }),
        )
        .await;
        assert_eq!(
            st,
            StatusCode::OK,
            "employee repairs_create(другое): {other}"
        );
        let oid = other["request"]["id"].as_i64().unwrap();
        let (st, acc) = gt_post(
            &env,
            &env.admin_cookie,
            "repairs_accept",
            json!({
                "requestId": oid,
                "version": other["request"]["version"],
                "choice": { "kind": "stay" }
            }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "admin repairs_accept другое: {acc}");
        let (st, merged) = gt_post(
            &env,
            &env.admin_cookie,
            "repairs_merge_into_open",
            json!({ "dto": {
                "requestId": oid,
                "version": acc["request"]["version"],
                "deviceId": dev2
            } }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "repairs_merge_into_open: {merged}");
        let (st, body) = gt_post(&env, &emp, "requests_get", json!({ "id": oid })).await;
        assert_eq!(st, StatusCode::OK, "requests_get поглощённой: {body}");
        let (st, hist) = gt_post(&env, &emp, "requests_get_history", json!({ "id": oid })).await;
        assert_eq!(
            st,
            StatusCode::OK,
            "requests_get_history поглощённой: {hist}"
        );
        assert!(
            hist.as_array()
                .expect("history array")
                .iter()
                .any(|h| h["relatedRequestId"].as_i64() == Some(target_id)),
            "в истории поглощённой нет relatedRequestId цели: {hist}"
        );
        let (st, body) =
            gt_post(&env, &emp, "repairs_get_state", json!({ "requestId": oid })).await;
        assert_eq!(st, StatusCode::OK, "repairs_get_state поглощённой: {body}");

        // Удалённая персоналом (обычная заявка: ремонтную requests_delete не удаляет):
        // сотрудник получает 404 с кодом NOT_FOUND.
        let (st, third) = gt_post(
            &env,
            &emp,
            "requests_create",
            json!({ "dto": {
                "requestType": "free_form", "printerDeviceId": null,
                "cartridgeModelId": null, "categoryId": null, "description": "Скрипит"
            } }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "requests_create(для удаления): {third}");
        let tid = third["id"].as_i64().unwrap();
        let (st, body) = gt_post(
            &env,
            &env.admin_cookie,
            "requests_delete",
            json!({ "id": tid, "version": third["version"] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "requests_delete: {body}");
        let (st, body) = gt_post(&env, &emp, "requests_get", json!({ "id": tid })).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "requests_get удалённой: {body}");
        assert_eq!(body["code"], "NOT_FOUND", "{body}");

        // Закрытое сотруднику остаётся закрытым: UI не может на это рассчитывать.
        for (name, payload) in [
            ("device_statuses_list", json!({})),
            ("repairs_last_places", json!({})),
            ("repairs_open_for_devices", json!({ "deviceIds": [dev] })),
            ("repairs_device_history", json!({ "deviceId": dev })),
        ] {
            let (st, body) = gt_post(&env, &emp, name, payload).await;
            assert_eq!(st, StatusCode::FORBIDDEN, "employee -> {name}: {body}");
        }
        env.ctx.shutdown.cancel();
    })
    .await
    .expect("employee_repair_ui_flow_http exceeded 60s");
}

/// Второе устройство без новой группы (группа и сотрудник уже заведены).
async fn gt_seed_employee_device_extra(env: &GtEnv, name: &str, inv: &str) -> i64 {
    gt_db_exec(
        &env.ctx,
        "INSERT INTO devices (type_id, name, inventory_number, place_id, status_id, \
         created_at_utc, updated_at_utc, version) \
         VALUES (1, ?1, ?2, NULL, 1, 1700000000, 1700000000, 1)",
        vec![gt_text(name), gt_text(inv)],
    )
    .await;
    let device_id = gt_db_i64(
        &env.ctx,
        "SELECT id FROM devices WHERE inventory_number = ?1",
        vec![gt_text(inv)],
    )
    .await;
    gt_db_exec(
        &env.ctx,
        "INSERT INTO group_devices (device_id, group_id, added_at_utc) \
         SELECT ?1, id, 1700000000 FROM groups WHERE name = 'АРМ сотрудника'",
        vec![gt_int(device_id)],
    )
    .await;
    device_id
}

/// HTTP: `employee_devices_list` отвечает JSON-объектом (а не index.html из spa_fallback).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn employee_devices_role_matrix_http() {
    let env = gt_env().await;
    let status = post_with_cookie(
        gt_app(&env.ctx),
        "/api/v1/employee_devices_list",
        json!({}),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "без сессии");

    for (who, cookie) in [
        ("Employee", &env.employee_cookie),
        ("Admin", &env.admin_cookie),
        ("Manager", &env.manager_cookie),
    ] {
        let (status, body) = gt_post(&env, cookie, "employee_devices_list", json!({})).await;
        assert_eq!(status, StatusCode::OK, "{who}: {body}");
        assert!(body.is_object(), "{who}: ответ не JSON-объект: {body}");
        assert!(
            body.get("hasGroups").is_some_and(|v| v.is_boolean()),
            "{who}: {body}"
        );
        let items = body.get("items").and_then(|v| v.as_array());
        assert!(items.is_some(), "{who}: нет items: {body}");
        if who != "Employee" {
            // Персонал по своему user_id: своих групп нет — пусто.
            assert!(
                items.unwrap().is_empty(),
                "{who}: ожидали пустой список: {body}"
            );
        }
    }
    env.ctx.shutdown.cancel();
}

/// Tauri-путь: `build_employee_devices_list` с Identity каждой роли.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn employee_devices_role_matrix_tauri_path() {
    use trackly_app::tauri_cmds::employee_devices::build_employee_devices_list;

    let env = gt_env().await;
    for (who, caller) in [
        ("Employee", &env.employee),
        ("Manager", &env.manager),
        ("Admin", &env.admin),
    ] {
        let r = build_employee_devices_list(&env.ctx, caller).await;
        assert!(r.is_ok(), "{who}: {r:?}");
    }
    for role in [Role::Employee, Role::Manager, Role::Admin] {
        let anon = Identity {
            user_id: None,
            role: role.clone(),
        };
        let r = build_employee_devices_list(&env.ctx, &anon).await;
        assert!(
            matches!(r, Err(AppError::Forbidden)),
            "{role:?} без user_id: {r:?}"
        );
    }
    env.ctx.shutdown.cancel();
}

/// Команды, которые сотрудник вызывает из своего UI (имя + валидный payload).
/// Единственный источник для `ui/scripts/fixtures/employee-allowed-commands.json`.
fn employee_ui_commands() -> Vec<(&'static str, serde_json::Value)> {
    vec![
        (
            "attachments_history",
            json!({ "parentKind": "request", "parentId": 1 }),
        ),
        (
            "attachments_list",
            json!({ "parentKind": "request", "parentId": 1 }),
        ),
        ("auth_logout", json!({})),
        ("avatar_crop_get", json!({})),
        ("avatar_crop_set", avatar_crop_set_payload()),
        ("avatar_delete", json!({})),
        ("avatar_notice_take", json!({})),
        ("avatar_snapshot", json!({})),
        ("dashboard_get_all_widgets", json!({ "period": null })),
        ("employee_devices_list", json!({})),
        (
            "im_delete",
            json!({ "conversationId": 999999, "messageId": 999998 }),
        ),
        ("im_draft_list", json!({})),
        (
            "im_draft_put",
            json!({ "conversationId": 999999, "body": "Черновик", "format": null }),
        ),
        (
            "im_edit",
            json!({ "conversationId": 999999, "messageId": 999998, "text": "Правка" }),
        ),
        ("im_emoji_recent_list", json!({})),
        ("im_emoji_use", json!({ "emoji": "🙂" })),
        ("im_everyone_overview", json!({ "query": "Общая" })),
        (
            "im_forward",
            json!({ "sourceConversationId": 999999, "messageId": 999998,
                    "targets": [{ "conversationId": 999997, "clientMsgId": "f-0001" }] }),
        ),
        ("im_hide", json!({ "conversationId": 999999 })),
        (
            "im_history",
            json!({ "conversationId": 999999, "limit": 50 }),
        ),
        ("im_leave", json!({ "conversationId": 999999 })),
        ("im_list", json!({})),
        (
            "im_mark_read",
            json!({ "conversationId": 999999, "upToSeq": 1 }),
        ),
        (
            "im_member_remove",
            json!({ "conversationId": 999999, "userId": 999998 }),
        ),
        (
            "im_members_add",
            json!({ "conversationId": 999999, "userIds": [999998] }),
        ),
        ("im_members_list", json!({ "conversationId": 999999 })),
        (
            "im_mention_notice_hide",
            json!({ "conversationId": 999999, "messageId": 999998 }),
        ),
        ("im_mention_notices", json!({ "conversationId": 999999 })),
        ("im_mentions_seen", json!({ "conversationId": 999999 })),
        (
            "im_message_info",
            json!({ "conversationId": 999999, "messageId": 999998 }),
        ),
        (
            "im_message_pin",
            json!({ "conversationId": 999999, "messageId": 999998 }),
        ),
        (
            "im_mute",
            json!({ "conversationId": 999999, "muted": true }),
        ),
        ("im_open_dialog", json!({ "peerUserId": 999998 })),
        (
            "im_people_search",
            json!({ "query": "Иванов", "limit": 20 }),
        ),
        (
            "im_pin",
            json!({ "conversationId": 999999, "pinned": true }),
        ),
        ("im_presence_snapshot", json!({})),
        (
            "im_react",
            json!({ "conversationId": 999999, "messageId": 999998, "emoji": "🙂", "present": true }),
        ),
        (
            "im_reactions_seen",
            json!({ "conversationId": 999999, "messageIds": [999998] }),
        ),
        ("im_reactions_unread", json!({})),
        (
            "im_room_create",
            json!({ "title": "Отдел закупок", "memberUserIds": [] }),
        ),
        ("im_room_open_to_all", json!({ "conversationId": 999999 })),
        ("im_room_return", json!({ "conversationId": 999999 })),
        ("im_search", json!({ "query": "тонер" })),
        (
            "im_send",
            json!({ "conversationId": 999999, "clientMsgId": "c0ffee00-0000-4000-8000-000000000001", "text": "Здравствуйте" }),
        ),
        ("im_sync", json!({ "cursors": [], "limit": 20 })),
        (
            "im_transfer_author",
            json!({ "conversationId": 999999, "userId": 999998 }),
        ),
        (
            "im_typing",
            json!({ "conversationId": 999999, "state": "typing" }),
        ),
        ("link_prefs_get", json!({})),
        (
            "repairs_cancel_by_author",
            json!({ "dto": { "requestId": 1, "version": 1 } }),
        ),
        (
            "repairs_create",
            json!({ "dto": { "deviceId": null, "description": "Шумит" } }),
        ),
        ("repairs_device_options", json!({})),
        ("repairs_get_state", json!({ "requestId": 1 })),
        ("request_chat_events", json!({ "requestId": 1 })),
        (
            "request_chat_events_read",
            json!({ "requestId": 1, "upToAuditId": 1 }),
        ),
        (
            "request_chat_mute",
            json!({ "requestId": 1, "muted": true }),
        ),
        ("request_chat_open", json!({ "requestId": 1 })),
        ("request_chat_people", json!({ "requestId": 1 })),
        ("request_chat_search", json!({ "query": "тонер" })),
        ("request_chat_unread", json!({})),
        ("request_printer_options", json!({})),
        ("requests_cancel", json!({ "id": 1, "version": 1 })),
        ("requests_counts", json!({})),
        (
            "requests_create",
            json!({ "dto": {
                "requestType": "free_form", "printerDeviceId": null,
                "cartridgeModelId": null, "categoryId": null, "description": "Шумит"
            } }),
        ),
        ("requests_feed", json!({ "group": "active" })),
        ("requests_get", json!({ "id": 1 })),
        ("requests_get_history", json!({ "id": 1 })),
        (
            "requests_list",
            json!({
                "filter": { "status": null, "requestType": null,
                            "assignedToUserId": null, "requestedByUserId": null },
                "pagination": { "offset": 0, "limit": 20 }
            }),
        ),
        ("requests_list_categories", json!({})),
        ("requests_search", json!({ "query": "тонер" })),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn employee_allowed_fixture_sound() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let env = gt_env().await;
        let cmds = employee_ui_commands();
        let mut names: Vec<&str> = cmds.iter().map(|(n, _)| *n).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted, "EMPLOYEE_UI_COMMANDS должен быть отсортирован");
        names.dedup();
        assert_eq!(names.len(), cmds.len(), "дубликаты в списке команд");

        // Ни одна команда списка не отказана сотруднику по правам. Ответ при
        // не-2xx обязан быть структурированной ошибкой приложения ({code}), а не
        // отказом разбора payload (иначе проба не дошла до authorize).
        for (name, payload) in &cmds {
            // Выход сбрасывает сессию (последующие вызовы дали бы 401) и authorize не вызывает.
            if *name == "auth_logout" {
                continue;
            }
            let (st, body) = gt_post(&env, &env.employee_cookie, name, payload.clone()).await;
            assert!(
                st != StatusCode::UNAUTHORIZED && st != StatusCode::FORBIDDEN,
                "employee -> {name}: {st} ({body}); уберите команду из списка или откройте её"
            );
            if !st.is_success() {
                assert!(
                    body.get("code").is_some(),
                    "employee -> {name}: {st} без кода ошибки приложения (payload не разобран?): {body}"
                );
            }
        }

        let expected: Vec<String> = names.iter().map(|s| (*s).to_string()).collect();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ui/scripts/fixtures/employee-allowed-commands.json");
        let rendered = format!("{}\n", serde_json::to_string_pretty(&expected).unwrap());
        if std::env::var("TRACKLY_UPDATE_FIXTURES").as_deref() == Ok("1") {
            std::fs::write(&path, &rendered).expect("write fixture");
        }
        let on_disk = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            on_disk, rendered,
            "пересоздайте ui/scripts/fixtures/employee-allowed-commands.json \
             (TRACKLY_UPDATE_FIXTURES=1 cargo test -p trackly-app --test app_auth \
             role_endpoint_matrix::employee_allowed_fixture_sound); ожидаемое содержимое файла — выше (right)"
        );
        env.ctx.shutdown.cancel();
    })
    .await
    .expect("employee_allowed_fixture_sound exceeded 60s");
}

// ===========================================================================
// Quick 261121-57x (INT-29): маршруты вне роль-матрицы. Принтеры (discover /
// admit / refresh / acknowledge_alert), вложения (delete / set_limit /
// get_limit / upload) и превью разбиения групп при возврате. Данные вымышленные.
// ===========================================================================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Int29Roles {
    /// Admin и Manager допущены, Employee — 403.
    Staff,
    /// Только Admin (`Action::ManageSettings`); Manager и Employee — 403.
    AdminOnly,
}

fn int29_return_dto() -> serde_json::Value {
    json!({
        "bulk_condition": null, "bulk_place_id": null, "apply_to_all": true, "items": []
    })
}

fn int29_update_return_dto() -> serde_json::Value {
    json!({
        "id": 999999, "expected_version": 1,
        "giver_name": "Иванов И.И.", "receiver_name": "Петров П.П.",
        "place_id": null, "notes": null, "deadline_utc": null,
        "handover_date_utc": 1700000000,
        "bulk_condition": null, "bulk_place_id": null, "apply_to_all": true, "items": []
    })
}

/// (имя маршрута, допущенные роли, payload). `attachments_delete` и
/// `attachments_upload` строятся отдельно: им нужен существующий родитель.
fn int29_cases(attachment_id: i64) -> Vec<(&'static str, Int29Roles, serde_json::Value)> {
    vec![
        (
            "printers_discover",
            Int29Roles::Staff,
            json!({ "ipStart": "192.0.2.1", "ipEnd": "192.0.2.2", "community": "public" }),
        ),
        (
            "printers_admit",
            Int29Roles::Staff,
            json!({ "selectedIps": [], "community": "public" }),
        ),
        // ReadPrinters (Admin|Manager): refresh отправляет опрос, но не пишет.
        (
            "printers_refresh",
            Int29Roles::Staff,
            json!({ "id": 999999 }),
        ),
        (
            "printers_acknowledge_alert",
            Int29Roles::Staff,
            json!({ "printerId": 999999 }),
        ),
        // Родитель — устройство: Employee его не читает, отказ детерминирован (403).
        (
            "attachments_delete",
            Int29Roles::Staff,
            json!({ "id": attachment_id }),
        ),
        (
            "attachments_set_limit",
            Int29Roles::AdminOnly,
            json!({ "bytes": 5 * 1024 * 1024 }),
        ),
        (
            "attachments_set_video_limit",
            Int29Roles::AdminOnly,
            json!({ "bytes": 50 * 1024 * 1024 }),
        ),
        ("attachments_get_limit", Int29Roles::AdminOnly, json!({})),
        (
            "acts_return_group_split_preview",
            Int29Roles::Staff,
            json!({ "actId": 999999, "payload": int29_return_dto() }),
        ),
        (
            "acts_update_return_group_split_preview",
            Int29Roles::Staff,
            json!({ "payload": int29_update_return_dto() }),
        ),
    ]
}

fn int29_not_gate_or_shape_error(status: StatusCode) -> bool {
    ![
        StatusCode::UNAUTHORIZED,
        StatusCode::FORBIDDEN,
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        StatusCode::UNPROCESSABLE_ENTITY,
    ]
    .contains(&status)
}

/// Устройство-родитель и вложение к нему: для Employee отказ детерминирован.
async fn int29_seed_device_attachment(env: &GtEnv) -> (i64, i64) {
    use trackly_core::domain::attachments::ParentKind;
    use trackly_infra::repos::attachments_sqlite::{AttachmentNew, SqliteAttachmentRepository};
    let device_id = gt_seed_device_i29(env).await;
    let h = "ab".repeat(32);
    let path = env.ctx.attachments.store().blob_path(&h).unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"x").unwrap();
    let id = env
        .ctx
        .writer
        .execute(move |conn| {
            SqliteAttachmentRepository.insert_on(
                conn,
                &AttachmentNew {
                    parent_kind: ParentKind::Device.as_str(),
                    parent_id: device_id,
                    original_name: "scan.png",
                    mime: "image/png",
                    size_bytes: 1,
                    content_hash: &h,
                    uploaded_by_user_id: None,
                    created_at_utc: 1_700_000_000,
                    message_id: None,
                },
            )
        })
        .await
        .expect("seed attachment");
    (device_id, id)
}

async fn gt_seed_device_i29(env: &GtEnv) -> i64 {
    gt_db_exec(
        &env.ctx,
        "INSERT INTO devices (type_id, name, inventory_number, place_id, status_id, \
         created_at_utc, updated_at_utc, version) \
         VALUES (1, 'Тест-устройство', 'I29-001', NULL, 1, 1700000000, 1700000000, 1)",
        vec![],
    )
    .await;
    gt_db_i64(
        &env.ctx,
        "SELECT id FROM devices WHERE inventory_number = 'I29-001'",
        vec![],
    )
    .await
}

/// gsd-fast 2026-11-21 (находка quick 261121-57x): HTTP-версии `read_file_bytes` /
/// `write_file_bytes` удалены — они не проверяли ни сессию, ни роль, и любой в LAN
/// читал/писал `.csv` на сервере. Клиент зовёт их только под `isTauri`; Tauri-команды
/// остаются. Маршрут не должен вернуться: ни без сессии, ни под Admin — JSON 404.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn fs_helpers_not_exposed_over_http() {
    let env = gt_env().await;
    for name in ["read_file_bytes", "write_file_bytes"] {
        let payload = serde_json::json!({ "path": "/tmp/x.csv", "content": "a" });
        let status = post_with_cookie(
            gt_app(&env.ctx),
            &format!("/api/v1/{name}"),
            payload.clone(),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{name} без сессии");
        let (status, _) = gt_post(&env, &env.admin_cookie, name, payload).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{name} под Admin");
    }
}

/// Прогон таблицы кейсов: без сессии 401, Employee 403, Manager по роли,
/// Admin — гейт пропущен и форма payload'а принята.
async fn int29_check_cases(env: &GtEnv, cases: Vec<(&'static str, Int29Roles, serde_json::Value)>) {
    for (name, roles, payload) in cases {
        // Без сессии — 401.
        let status = post_with_cookie(
            gt_app(&env.ctx),
            &format!("/api/v1/{name}"),
            payload.clone(),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "INT-29: {name} без сессии"
        );

        // Employee — 403 всегда (проверяем ДО мутирующих вызовов допущенных ролей).
        let (status, _) = gt_post(env, &env.employee_cookie, name, payload.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "INT-29: Employee → {name}");

        // Manager.
        let (status, body) = gt_post(env, &env.manager_cookie, name, payload.clone()).await;
        match roles {
            Int29Roles::Staff => assert!(
                int29_not_gate_or_shape_error(status),
                "INT-29: Manager → {name} → получил {status} ({body})"
            ),
            Int29Roles::AdminOnly => assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "INT-29: Manager → {name} (ManageSettings/ManageUsers) → ожидали 403"
            ),
        }

        // Admin: гейт пропускает, форма payload'а принята (иначе проверки отказа вакуумны).
        let (status, body) = gt_post(env, &env.admin_cookie, name, payload.clone()).await;
        assert!(
            int29_not_gate_or_shape_error(status),
            "INT-29: Admin → {name} → получил {status} ({body})"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn int29_role_matrix_http() {
    let env = gt_env().await;
    let (_device_id, attachment_id) = int29_seed_device_attachment(&env).await;
    int29_check_cases(&env, int29_cases(attachment_id)).await;
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn int29_attachments_upload_role_gate() {
    const BOUNDARY: &str = "----trackly-int29-boundary";
    let env = gt_env().await;
    let (device_id, _) = int29_seed_device_attachment(&env).await;
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; \
             filename=\"scan.bin\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(b"data");
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());

    let upload = |cookie: Option<String>| {
        let app = gt_app(&env.ctx);
        let body = body.clone();
        async move {
            let mut b = Request::builder()
                .method("POST")
                .uri(format!(
                    "/api/v1/attachments_upload?parent_kind=device&parent_id={device_id}"
                ))
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={BOUNDARY}"),
                )
                .header("content-length", body.len().to_string());
            if let Some(c) = cookie {
                b = b.header("cookie", c);
            }
            app.oneshot(b.body(Body::from(body)).unwrap())
                .await
                .unwrap()
                .status()
        }
    };

    assert_eq!(upload(None).await, StatusCode::UNAUTHORIZED, "без сессии");
    // Родитель — устройство: Employee его не читает (employee_can_read_device = false).
    assert_eq!(
        upload(Some(env.employee_cookie.clone())).await,
        StatusCode::FORBIDDEN,
        "Employee"
    );
    for (who, cookie) in [
        ("Admin", &env.admin_cookie),
        ("Manager", &env.manager_cookie),
    ] {
        let st = upload(Some(cookie.clone())).await;
        assert!(
            int29_not_gate_or_shape_error(st),
            "INT-29: {who} → attachments_upload → {st}"
        );
    }
    env.ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// Quick 261121-fdw (INT-29, долг): 23 мутирующих маршрута + 14 чтений без Action-гейта.
// Все цели вымышленные (id 999999, «Орлов О.О.»), побочные эффекты — только во временной БД.
// ---------------------------------------------------------------------------

fn int29_org_patch() -> serde_json::Value {
    json!({
        "org_name": "Тест-организация", "inn": "", "kpp": "", "address": "",
        "phone": "", "fax": "", "email": "", "okpo": "", "ogrn": "",
        "address_line2": "", "full_name": ""
    })
}

/// Мутирующие маршруты (группа «ДОЛГ» quick 261121-57x) с ролями по `Action` из кода.
///
/// Успешный путь НЕ проверяется (только гейт, форма payload'а и отказ после гейта):
/// - `settings_set_network` — port 0 отбивается валидацией ПОСЛЕ гейта (смена порта/хоста
///   сервера процессное состояние; настоящая запись не делается);
/// - `backup_run_manual` — папка бэкапа не задана → 400 после гейта (запись вне tempdir исключена);
/// - `settings_save_org_logo`, `devices_import_csv_commit` — пустой/заведомо неверный payload
///   (никаких файловых путей сервера);
/// - `server_toggle` исполняется с `enable:false` (на тестовом ctx сервера нет — безопасно).
fn int29_debt_mutation_cases() -> Vec<(&'static str, Int29Roles, serde_json::Value)> {
    use Int29Roles::{AdminOnly, Staff};
    let model_create = json!({ "brand": "Тест-бренд", "model": "Т-1", "kind_id": 1, "color": null, "notes": null, "compatibility": [] });
    let model_patch = json!({
        "id": 999999, "version": 1, "brand": "Тест-бренд", "model": "Т-2", "kind_id": 1,
        "color": null, "notes": null, "compatibility": []
    });
    vec![
        // MutateCartridges (Admin|Manager)
        (
            "cartridge_models_create",
            Staff,
            json!({ "payload": model_create }),
        ),
        (
            "cartridge_models_update",
            Staff,
            json!({ "payload": model_patch }),
        ),
        (
            "cartridge_models_delete",
            Staff,
            json!({ "id": 999999, "version": 1 }),
        ),
        (
            "cartridges_update",
            Staff,
            json!({ "id": 999999, "version": 1, "placeId": null, "notes": null }),
        ),
        (
            "cartridges_delete",
            Staff,
            json!({ "id": 999999, "version": 1 }),
        ),
        // MutateDevices (Admin|Manager)
        (
            "devices_bulk_create",
            Staff,
            json!({ "device": {
                "type_id": 1, "name": "Тест-устройство", "inventory_no": null, "serial_no": null,
                "model": null, "specs": null, "kit": null, "state": null, "place_id": null,
                "status_id": 1 }, "count": 0 }),
        ),
        (
            "devices_delete",
            Staff,
            json!({ "id": 999999, "version": 1 }),
        ),
        (
            "devices_import_csv_commit",
            Staff,
            json!({ "token": "no-such-token", "mapping": {} }),
        ),
        // ManageUsers (Admin only)
        (
            "requests_approve_ad_register",
            AdminOnly,
            json!({ "payload": { "requestId": 999999, "version": 1, "role": "employee" } }),
        ),
        (
            "users_update",
            AdminOnly,
            json!({ "id": 999999, "version": 1, "patch": { "full_name": "Орлов О.О." } }),
        ),
        (
            "users_delete",
            AdminOnly,
            json!({ "id": 999999, "version": 1 }),
        ),
        // ManageSettings (Admin only)
        (
            "settings_save_org_fields",
            AdminOnly,
            json!({ "patch": int29_org_patch() }),
        ),
        (
            "settings_save_org_logo",
            AdminOnly,
            json!({ "logoBytes": [], "logoMime": "image/png" }),
        ),
        ("settings_remove_org_logo", AdminOnly, json!({})),
        (
            "settings_set_low_stock_threshold",
            AdminOnly,
            json!({ "threshold": 3 }),
        ),
        (
            "settings_save_backup_config",
            AdminOnly,
            json!({ "patch": { "backup_folder": null, "schedule": null, "retention": null } }),
        ),
        (
            "templates_update_body",
            AdminOnly,
            json!({ "kind": "nonexistent_kind", "body": "x" }),
        ),
        (
            "templates_reset_to_default",
            AdminOnly,
            json!({ "kind": "nonexistent_kind" }),
        ),
        ("backup_run_manual", AdminOnly, json!({})),
        ("server_toggle", AdminOnly, json!({ "enable": false })),
        (
            "settings_set_network",
            AdminOnly,
            json!({ "patch": { "host": "127.0.0.1", "port": 0, "cert_path": "" } }),
        ),
        ("desktop_set_lock", AdminOnly, json!({ "enabled": false })),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn int29_debt_mutations_role_matrix_http() {
    let env = gt_env().await;
    let cases = int29_debt_mutation_cases();
    assert_eq!(
        cases.len(),
        22,
        "группа ДОЛГ — ровно 22 мутирующих маршрута (users_reset_password удалён quick 261121-hei)"
    );
    int29_check_cases(&env, cases).await;
    env.ctx.shutdown.cancel();
}

/// Чтения, у которых раньше не было Action-гейта (часть B). Фактическая проба 2026-11-21
/// показала: БЕЗ сессии отвечали 200 `server_status`, `organization_get`,
/// `templates_get_active` (и `templates_render_preview` рендерил реальный акт по id).
/// Теперь все 401 без сессии (драйвер) и недоступны Employee.
///
/// Потребители в ui/src (grep по `apiCall('<имя>')`):
/// settings_get_* и templates_list_for_editor — только страницы раздела «Настройки»
/// (роль admin в sidebar-config), devices_import_csv_preview — DevicesPage (Admin|Manager);
/// organization_get / templates_get_active / templates_render_preview —
/// UI-вызовов нет вовсе (в lib/api остались неиспользуемые обёртки). Маршрут server_status
/// удалён quick 261121-hei (INT-11/INT-24); reports_get_report_counts добавлен там же (INT-04).
fn int29_read_cases() -> Vec<(&'static str, Int29Roles, serde_json::Value)> {
    use Int29Roles::{AdminOnly, Staff};
    vec![
        ("organization_get", Staff, json!({})),
        ("settings_get_org", AdminOnly, json!({})),
        ("settings_get_org_logo", AdminOnly, json!({})),
        ("settings_get_db_path", AdminOnly, json!({})),
        ("settings_get_backup_config", AdminOnly, json!({})),
        ("settings_get_low_stock_basis", AdminOnly, json!({})),
        ("settings_get_low_stock_threshold", AdminOnly, json!({})),
        ("settings_get_place_path_defaults", AdminOnly, json!({})),
        ("templates_list_for_editor", AdminOnly, json!({})),
        (
            "templates_get_active",
            AdminOnly,
            json!({ "kind": "act_handover" }),
        ),
        (
            "templates_render_preview",
            AdminOnly,
            json!({ "kind": "act_handover", "sampleActId": 999999 }),
        ),
        ("devices_import_csv_preview", Staff, json!({ "bytes": [] })),
        // INT-04 (quick 261121-hei): счётчики вкладок «Отчётов» по LAN, гейт ReadData.
        (
            "reports_get_report_counts",
            Staff,
            json!({
                "domain": "devices",
                "filter": {},
                "period": { "mode": "year", "year": 2026, "month": null, "date_from": null, "date_to": null }
            }),
        ),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn int29_ungated_reads_role_matrix_http() {
    let env = gt_env().await;
    int29_check_cases(&env, int29_read_cases()).await;
    env.ctx.shutdown.cancel();
}

/// Phase 55.3 (D-05): запрет менять своё фото читает и меняет только Администратор.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn avatar_settings_admin_only_http() {
    use Int29Roles::AdminOnly;
    let env = gt_env().await;
    int29_check_cases(
        &env,
        vec![
            ("settings_get_avatars", AdminOnly, json!({})),
            (
                "settings_set_avatars",
                AdminOnly,
                json!({ "allowed": false }),
            ),
        ],
    )
    .await;
    // Проверка ролей оставила запрет включённым: это сделал только Администратор.
    for allowed in [false, true] {
        let (status, _) = gt_post(
            &env,
            &env.admin_cookie,
            "settings_set_avatars",
            json!({ "allowed": allowed }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (status, body) =
            gt_post(&env, &env.admin_cookie, "settings_get_avatars", json!({})).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "userChangeAllowed": allowed }));
    }
    env.ctx.shutdown.cancel();
}

/// Кадр фото, которого нет: ответ — код `source_missing`, а не отказ по правам.
fn avatar_crop_set_payload() -> serde_json::Value {
    json!({ "version": "0".repeat(32), "cx": 0.5, "cy": 0.5, "size": 0.8, "rotation": 0 })
}

/// Phase 55.3 (D-04, D-07): своё фото доступно любой роли, чужое — только
/// Администратору. Без сессии — 401.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn avatar_role_matrix_http() {
    let env = gt_env().await;
    let owner = gt_db_i64(
        &env.ctx,
        "SELECT id FROM users WHERE login = 'gt_admin'",
        vec![],
    )
    .await;
    let (_, stranger) = gt_make_user(&env.ctx, "gt_other", "Орлов О.О.", Role::Employee).await;
    // (маршрут, payload, принимает ли `userId`).
    let cases = [
        ("avatar_snapshot", json!({}), false),
        ("avatar_crop_get", json!({}), true),
        ("avatar_crop_set", avatar_crop_set_payload(), true),
        ("avatar_delete", json!({}), true),
        ("avatar_notice_take", json!({}), false),
    ];
    for (name, payload, targeted) in cases {
        let uri = format!("/api/v1/{name}");
        let (status, body) =
            post_with_cookie_json(gt_app(&env.ctx), &uri, payload.clone(), None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{name} без сессии");
        assert_eq!(body["code"], "UNAUTHORIZED", "{name}: {body}");

        for (who, cookie, foreign_allowed) in [
            ("Admin", &env.admin_cookie, true),
            ("Manager", &env.manager_cookie, false),
            ("Employee", &env.employee_cookie, false),
        ] {
            let (status, body) = gt_post(&env, cookie, name, payload.clone()).await;
            assert_eq!(status, StatusCode::OK, "{who} -> {name}, своё: {body}");
            if !targeted {
                continue;
            }
            for target in [owner, stranger] {
                let mut foreign = payload.clone();
                foreign["userId"] = json!(target);
                let (status, body) = gt_post(&env, cookie, name, foreign).await;
                if foreign_allowed {
                    assert_eq!(status, StatusCode::OK, "{who} -> {name}, чужое: {body}");
                } else {
                    assert_eq!(status, StatusCode::FORBIDDEN, "{who} -> {name}, чужое");
                }
            }
        }
    }
    env.ctx.shutdown.cancel();
}

/// Загрузка фото и перевод HEIC: те же роли. Вместо файла — GIF, поэтому
/// допущенная роль получает код `gif`, а база не меняется.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn avatar_upload_role_matrix_http() {
    const BOUNDARY: &str = "----trackly-avatar-boundary";
    let env = gt_env().await;
    let (_, stranger) = gt_make_user(&env.ctx, "gt_other", "Орлов О.О.", Role::Employee).await;
    let mut body = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; \
         filename=\"photo.jpg\"\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(b"GIF89a\x01\x00\x01\x00\x00\x00\x00;");
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    let send = |uri: String, cookie: Option<String>| {
        let (app, body) = (gt_app(&env.ctx), body.clone());
        async move {
            let mut b = Request::builder().method("POST").uri(uri).header(
                "content-type",
                format!("multipart/form-data; boundary={BOUNDARY}"),
            );
            if let Some(c) = cookie {
                b = b.header("cookie", c);
            }
            let res = app.oneshot(b.body(Body::from(body)).unwrap()).await;
            let res = res.unwrap();
            let status = res.status();
            let bytes = axum::body::to_bytes(res.into_body(), 1024 * 1024)
                .await
                .unwrap();
            let v: serde_json::Value = serde_json::from_slice(&bytes).expect("JSON");
            (status, v)
        }
    };
    let own = "/api/v1/avatar_upload?cx=0.5&cy=0.5&size=0.8&rotation=0".to_string();
    let foreign = format!("{own}&user_id={stranger}");
    let heic = "/api/v1/avatar_heic_convert".to_string();
    for uri in [&own, &foreign, &heic] {
        let (status, body) = send(uri.clone(), None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri} без сессии: {body}");
    }
    for (who, cookie, foreign_allowed) in [
        ("Admin", &env.admin_cookie, true),
        ("Manager", &env.manager_cookie, false),
        ("Employee", &env.employee_cookie, false),
    ] {
        for uri in [&own, &foreign, &heic] {
            let (status, body) = send(uri.clone(), Some(cookie.clone())).await;
            if uri == &foreign && !foreign_allowed {
                assert_eq!(status, StatusCode::FORBIDDEN, "{who} -> {uri}: {body}");
            } else {
                assert_eq!(status, StatusCode::OK, "{who} -> {uri}: {body}");
                assert_eq!(body["rejectCode"], "gif", "{who} -> {uri}: {body}");
            }
        }
    }
    env.ctx.shutdown.cancel();
}

// ===========================================================================
// Quick 261121-57x (INT-29): инвентарь маршрутов роутера (ratchet).
// Каждый маршрут `/api/v1/<имя>` из src/http/*.rs обязан либо встречаться в тексте
// этой матрицы (вне комментариев и вне массива EXEMPT), либо стоять в
// `ROUTE_MATRIX_EXEMPT` с причиной. Группы «ДОЛГ» больше нет (quick 261121-fdw):
// каждая запись ниже — read-only/публичная/самообслуживание с конкретной причиной.
// ===========================================================================

// ROUTE-MATRIX-EXEMPT-BEGIN
const ROUTE_MATRIX_EXEMPT: &[(&str, &str)] = &[
    // read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет
    ("acts_counts", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("acts_get", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("acts_search", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("acts_suggest_person", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("cartridge_models_get", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("cartridge_models_list", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("cartridge_storage_place_ids", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("cartridges_get", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("cartridges_get_history", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("cartridges_low_stock", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("cartridges_search", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("cartridges_status_counts", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("cartridges_suggest_brand", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("cartridges_suggest_compat_printer", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("cartridges_suggest_model", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("devices_autocomplete", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("devices_get", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("devices_list_by_ids", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("devices_list_grouped", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("devices_search", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("devices_state_hints", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("devices_status_counts", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("printers_get", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("reports_list_cartridge_consumption", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("reports_list_cartridge_in_stock", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("reports_list_cartridge_in_use", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("reports_list_cartridge_refills", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("reports_list_device_in_stock", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("reports_list_device_in_use", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("reports_list_device_returns", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("reports_list_requests_all", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("reports_list_requests_completed", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("reports_list_requests_in_progress", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    ("reports_list_requests_open", "read-only: build_* → authorize(ReadData) (Admin|Manager), ничего не пишет"),
    // read-only: build_* → authorize(ReadPlaces) (Admin|Manager), ничего не пишет
    ("places_contents", "read-only: build_* → authorize(ReadPlaces) (Admin|Manager), ничего не пишет"),
    ("places_list_children", "read-only: build_* → authorize(ReadPlaces) (Admin|Manager), ничего не пишет"),
    ("places_search", "read-only: build_* → authorize(ReadPlaces) (Admin|Manager), ничего не пишет"),
    ("places_subtree_stats", "read-only: build_* → authorize(ReadPlaces) (Admin|Manager), ничего не пишет"),
    // read-only рендер HTML (возвращает строку, ничего не пишет), гейт MutateActs в build_*
    ("acts_render_pdf", "read-only рендер HTML (возвращает строку, ничего не пишет), гейт MutateActs в build_*"),
    ("devices_render_acceptance_pdf", "read-only рендер HTML (возвращает строку, ничего не пишет), гейт MutateActs в build_*"),
    // read-only: гейт ManageSettings (Admin) в handler/build_*, ничего не пишет
    ("number_templates_preview_mask", "read-only: гейт ManageSettings (Admin) в handler/build_*, ничего не пишет"),
    ("settings_get_ad", "read-only: гейт ManageSettings (Admin) в handler/build_*, ничего не пишет"),
    ("settings_get_network", "read-only: гейт ManageSettings (Admin) в handler/build_*, ничего не пишет"),
    ("templates_status", "read-only: гейт ManageSettings (Admin) в handler/build_*, ничего не пишет"),
    ("templates_validate_preview", "read-only: гейт ManageSettings (Admin) в handler/build_*, ничего не пишет"),
    // публичный маршрут аутентификации (вне session-гейта; login/bootstrap/restore лимитируются Governor)
    ("auth_login", "публичный маршрут аутентификации (вне session-гейта; login/bootstrap/restore лимитируются Governor)"),
    ("auth_bootstrap", "публичный маршрут аутентификации (вне session-гейта; login/bootstrap/restore лимитируются Governor)"),
    ("auth_status", "публичный маршрут аутентификации (вне session-гейта; login/bootstrap/restore лимитируются Governor)"),
    ("request_ad_restore", "публичный маршрут аутентификации (вне session-гейта; login/bootstrap/restore лимитируются Governor)"),
    ("auth_ad_sso", "публичный маршрут аутентификации (вне session-гейта; login/bootstrap/restore лимитируются Governor)"),
    ("link_enroll", "публичный маршрут аутентификации Link (вне session-гейта; link_* защищены проверкой устройства, не ролью; enroll/login лимитируются Governor)"),
    ("link_auth_login", "публичный маршрут аутентификации Link (вне session-гейта; link_* защищены проверкой устройства, не ролью; enroll/login лимитируются Governor)"),
    ("link_auth_sso", "публичный маршрут аутентификации Link (вне session-гейта; link_* защищены проверкой устройства, не ролью; enroll/login лимитируются Governor)"),
    ("link_resume", "публичный маршрут аутентификации Link (вне session-гейта; link_* защищены проверкой устройства, не ролью; enroll/login лимитируются Governor)"),
    ("link_device_status", "публичный маршрут аутентификации Link (вне session-гейта; защищён проверкой устройства, не ролью; лимитируется Governor)"),
    ("link_update_check", "публичный маршрут Link (вне session-гейта; защищён проверкой устройства, не ролью; лимитируется Governor)"),
    ("link_device_ws", "публичный маршрут Link (WS связи устройства; вне session-гейта; защищён проверкой устройства до апгрейда, не ролью; лимитируется Governor)"),
    ("link_update_download", "публичный маршрут Link (вне session-гейта; защищён проверкой устройства, не ролью; лимитируется Governor)"),
    ("link_logout", "публичный маршрут аутентификации Link (вне session-гейта; link_* защищены проверкой устройства, не ролью; enroll/login лимитируются Governor)"),
    // Phase 44-16: админ-API Link, все 9 маршрутов закрыты ролью Admin (ManageUsers)
    ("link_invites_create", "мутирующий, роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_*)"),
    ("link_invites_list", "read-only: гейт ManageUsers (Admin) в build_link_*; роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403)"),
    ("link_invites_revoke", "мутирующий, роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_*)"),
    ("link_logins_list", "read-only: гейт ManageUsers (Admin) в build_link_*; роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403)"),
    ("link_logins_revoke", "мутирующий, роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_*)"),
    ("link_devices_list", "read-only: гейт ManageUsers (Admin) в build_link_*; роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403)"),
    ("link_devices_allow", "мутирующий, роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_*)"),
    ("link_devices_all", "read-only: гейт ManageUsers (Admin) в build_link_*; роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403)"),
    ("link_devices_ban", "мутирующий, роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_*)"),
    ("link_devices_update_now", "мутирующий, роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_*)"),
    ("link_devices_update_lagging", "мутирующий, роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_*)"),
    ("link_devices_hide", "мутирующий, роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_*)"),
    ("link_devices_show", "мутирующий, роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_*)"),
    ("link_devices_delete", "мутирующий, роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_*)"),
    ("link_builds_list", "read-only: гейт ManageUsers (Admin) в build_link_builds_*; роль-тест в профильном файле tests/: link_builds_admin.rs (без сессии → 401, Manager/Employee → 403)"),
    ("link_builds_assign", "мутирующий, роль-тест в профильном файле tests/: link_builds_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_builds_*)"),
    ("link_builds_delete", "мутирующий, роль-тест в профильном файле tests/: link_builds_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_builds_*)"),
    ("link_builds_test_members", "read-only: гейт ManageUsers (Admin) в build_link_builds_*; роль-тест в профильном файле tests/: link_builds_admin.rs (без сессии → 401, Manager/Employee → 403)"),
    ("link_builds_member_add", "мутирующий, роль-тест в профильном файле tests/: link_builds_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_builds_*)"),
    ("link_builds_member_remove", "мутирующий, роль-тест в профильном файле tests/: link_builds_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_builds_*)"),
    ("link_builds_device_pin", "мутирующий, роль-тест в профильном файле tests/: link_builds_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_builds_*)"),
    ("link_builds_upload", "мутирующий, роль-тест в профильном файле tests/: link_builds_admin.rs (без сессии → 401, Manager/Employee → 403 ДО чтения тела; require_admin в хендлере)"),
    ("link_builds_download", "read-only: гейт ManageUsers (Admin) в хендлере; роль-тест в профильном файле tests/: link_builds_admin.rs (без сессии → 401, Manager/Employee → 403)"),
    ("users_link_status", "read-only: гейт ManageUsers (Admin) в build_link_*; роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403)"),
    ("users_revoke_link", "мутирующий, роль-тест в профильном файле tests/: link_admin.rs (без сессии → 401, Manager/Employee → 403, гейт ManageUsers в build_link_*)"),
    ("health", "служебный пинг: build_health без данных пользователя и без записи (health.rs)"),
    ("ws", "поток WebSocket (GET-upgrade): ws_auth_middleware требует сессию (401 без неё), мутаций нет"),
    // мутирующий, роль-тест в профильном файле tests/: acts_delete_choice_http.rs
    ("acts_delete", "мутирующий, роль-тест в профильном файле tests/: acts_delete_choice_http.rs"),
    // мутирующий, роль-тест в профильном файле tests/: acts_return_split_http.rs
    ("acts_return", "мутирующий, роль-тест в профильном файле tests/: acts_return_split_http.rs"),
    // мутирующий, роль-тест в профильном файле tests/: settings_ad.rs (Employee → 403)
    ("settings_set_ad", "мутирующий, роль-тест в профильном файле tests/: settings_ad.rs (Employee → 403)"),
    ("ad_test_connection", "мутирующий, роль-тест в профильном файле tests/: settings_ad.rs (Employee → 403)"),
];
// ROUTE-MATRIX-EXEMPT-END

/// Файлы `src/http/*.rs`, намеренно не входящие в список источников матрицы (имя, причина).
const HTTP_SOURCES_EXEMPT: &[(&str, &str)] = &[];

/// Закрывает класс «забыли файл»: каждый файл каталога `src/http/` обязан быть в списке
/// источников `http_routes_covered_by_role_matrix` либо освобождён с причиной.
#[test]
fn http_sources_list_covers_every_file_of_the_directory() {
    let me = include_str!("role_endpoint_matrix.rs");
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/http");
    let mut missing = Vec::new();
    let mut seen = 0usize;
    for e in std::fs::read_dir(&dir).expect("src/http читается") {
        let name = e.unwrap().file_name().to_string_lossy().to_string();
        if !name.ends_with(".rs") {
            continue;
        }
        seen += 1;
        let needle = format!("include_str!(\"../src/http/{name}\")");
        let listed = me
            .lines()
            .any(|l| !l.trim_start().starts_with("//") && l.contains(&needle));
        let exempt = HTTP_SOURCES_EXEMPT
            .iter()
            .any(|(n, why)| *n == name && !why.trim().is_empty());
        if !listed && !exempt {
            missing.push(name);
        }
    }
    assert!(seen >= 30, "каталог src/http прочитан не полностью: {seen}");
    assert!(
        missing.is_empty(),
        "файлы src/http вне списка источников роль-матрицы: {missing:?}"
    );
}

#[test]
fn http_routes_covered_by_role_matrix() {
    let sources: &[&str] = &[
        include_str!("../src/http/mod.rs"),
        include_str!("../src/http/acts.rs"),
        include_str!("../src/http/attachments.rs"),
        include_str!("../src/http/auth.rs"),
        include_str!("../src/http/avatars.rs"),
        include_str!("../src/http/cartridges.rs"),
        include_str!("../src/http/chat_moderation.rs"),
        include_str!("../src/http/dashboard.rs"),
        include_str!("../src/http/devices.rs"),
        include_str!("../src/http/employee_devices.rs"),
        include_str!("../src/http/group_types.rs"),
        include_str!("../src/http/groups.rs"),
        include_str!("../src/http/health.rs"),
        include_str!("../src/http/history.rs"),
        include_str!("../src/http/im.rs"),
        include_str!("../src/http/link.rs"),
        include_str!("../src/http/link_builds.rs"),
        include_str!("../src/http/link_device_ws.rs"),
        include_str!("../src/http/number_templates.rs"),
        include_str!("../src/http/organization.rs"),
        include_str!("../src/http/places.rs"),
        include_str!("../src/http/printers.rs"),
        include_str!("../src/http/repairs.rs"),
        include_str!("../src/http/reports.rs"),
        include_str!("../src/http/request_chat.rs"),
        include_str!("../src/http/requests.rs"),
        include_str!("../src/http/settings.rs"),
        include_str!("../src/http/settings_org.rs"),
        include_str!("../src/http/sso.rs"),
        include_str!("../src/http/templates.rs"),
        include_str!("../src/http/users.rs"),
        include_str!("../src/http/ws.rs"),
    ];
    let re = regex::Regex::new(r#""/api/v1/(\w+)""#).unwrap();
    let mut routes: std::collections::BTreeSet<String> = sources
        .iter()
        .flat_map(|s| {
            re.captures_iter(s)
                .map(|c| c[1].to_string())
                .collect::<Vec<_>>()
        })
        .collect();
    // Пути Link (52-23, W-1) заданы константами `link_proto::PATH_*`: имя константы
    // раскрываем в значение, иначе маршруты Link выпали бы из инвентаря матрицы.
    let re_const = regex::Regex::new(r"\.route\(\s*link_proto::(PATH_\w+)").unwrap();
    for s in sources {
        for c in re_const.captures_iter(s) {
            use link_proto as p;
            let value = match &c[1] {
                "PATH_ENROLL" => p::PATH_ENROLL,
                "PATH_AUTH_LOGIN" => p::PATH_AUTH_LOGIN,
                "PATH_AUTH_SSO" => p::PATH_AUTH_SSO,
                "PATH_RESUME" => p::PATH_RESUME,
                "PATH_LOGOUT" => p::PATH_LOGOUT,
                "PATH_DEVICE_STATUS" => p::PATH_DEVICE_STATUS,
                "PATH_PREFS_GET" => p::PATH_PREFS_GET,
                "PATH_UPDATE_CHECK" => p::PATH_UPDATE_CHECK,
                "PATH_UPDATE_DOWNLOAD" => p::PATH_UPDATE_DOWNLOAD,
                "PATH_DEVICE_WS" => p::PATH_DEVICE_WS,
                other => panic!("константа link_proto::{other} не раскрыта в роль-матрице"),
            };
            // Вложенные пути (`…/{id}/…`) регулярка литералов тоже не берёт: только `\w+`.
            let name = value.trim_start_matches("/api/v1/");
            if name.chars().all(|ch| ch.is_alphanumeric() || ch == '_') {
                routes.insert(name.to_string());
            }
        }
    }

    // Текст матрицы без массива EXEMPT и без строк-комментариев.
    let me = include_str!("role_endpoint_matrix.rs");
    let begin = me
        .find(concat!("// ROUTE-MATRIX-EXEMPT", "-BEGIN"))
        .unwrap();
    let end_marker = concat!("// ROUTE-MATRIX-EXEMPT", "-END");
    let end = me.find(end_marker).unwrap() + end_marker.len();
    let text: String = format!("{}{}", &me[..begin], &me[end..])
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let mentioned = |name: &str| {
        // Имя как строковый литерал ("имя") либо как путь /api/v1/имя.
        let n = regex::escape(name);
        regex::Regex::new(&format!(r#""{n}"|/api/v1/{n}\b"#))
            .unwrap()
            .is_match(&text)
    };

    let exempt: std::collections::BTreeMap<&str, &str> =
        ROUTE_MATRIX_EXEMPT.iter().copied().collect();
    assert_eq!(
        exempt.len(),
        ROUTE_MATRIX_EXEMPT.len(),
        "дубликат в ROUTE_MATRIX_EXEMPT"
    );

    let uncovered: Vec<&String> = routes
        .iter()
        .filter(|r| !exempt.contains_key(r.as_str()) && !mentioned(r))
        .collect();
    assert!(
        uncovered.is_empty(),
        "маршруты роутера вне роль-матрицы: {uncovered:?} — добавь кейс в матрицу или внеси в ROUTE_MATRIX_EXEMPT с причиной"
    );

    for (name, reason) in ROUTE_MATRIX_EXEMPT {
        assert!(
            routes.contains(*name),
            "ROUTE_MATRIX_EXEMPT: «{name}» нет в роутере — запись устарела ({reason})"
        );
        assert!(
            !mentioned(name),
            "ROUTE_MATRIX_EXEMPT: «{name}» уже есть в матрице — убери из EXEMPT"
        );
    }
}

/// Лента истории (Phase 41.10, HST-05, D-02): `Action::ReadPlaces`, оба транспорта.
/// Отдельная функция, а не кейс монолита. Ответ разбирается как JSON-массив:
/// `spa_fallback` на отсутствующий маршрут отдаёт index.html с 200, и тест краснеет.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn history_get_timeline_role_matrix() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let env = gt_env().await;
        let payload = json!({ "entityType": "device", "entityId": 999_999 });

        // HTTP: без сессии 401, Employee 403.
        let (status, _) = post_with_cookie_json(
            gt_app(&env.ctx),
            "/api/v1/history_get_timeline",
            payload.clone(),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "без сессии → history_get_timeline → ожидался 401, получен {status}"
        );
        let (status, _) = gt_post(
            &env,
            &env.employee_cookie,
            "history_get_timeline",
            payload.clone(),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "employee → history_get_timeline → ожидался 403, получен {status}"
        );

        // HTTP: Admin и Manager — 200 и JSON-массив.
        for (who, cookie) in [
            ("manager", &env.manager_cookie),
            ("admin", &env.admin_cookie),
        ] {
            let (status, body) =
                gt_post(&env, cookie, "history_get_timeline", payload.clone()).await;
            assert_eq!(
                status,
                StatusCode::OK,
                "{who} → history_get_timeline → ожидался 200, получен {status} ({body})"
            );
            assert!(
                body.is_array(),
                "{who}: ответ не массив (spa_fallback вместо роута?): {body}"
            );
        }

        // HTTP: неизвестный entityType — 4xx, не пустая лента.
        let (status, body) = gt_post(
            &env,
            &env.manager_cookie,
            "history_get_timeline",
            json!({ "entityType": "unknown_kind", "entityId": 1 }),
        )
        .await;
        assert!(
            status.is_client_error(),
            "неизвестный entityType → ожидался 4xx, получен {status} ({body})"
        );

        // Tauri-путь: Manager и Admin Ok, Employee Forbidden.
        for (who, id) in [("manager", &env.manager), ("admin", &env.admin)] {
            let res = build_history_get_timeline(&env.ctx, id, "device".to_string(), 999_999).await;
            assert!(res.is_ok(), "{who} (Tauri) → ожидали Ok, получили {res:?}");
        }
        let res =
            build_history_get_timeline(&env.ctx, &env.employee, "device".to_string(), 999_999)
                .await;
        assert!(
            matches!(res, Err(AppError::Forbidden)),
            "employee (Tauri) → ожидали Forbidden, получили {res:?}"
        );
        let res =
            build_history_get_timeline(&env.ctx, &env.manager, "unknown_kind".to_string(), 1).await;
        assert!(
            matches!(res, Err(AppError::Validation { .. })),
            "неизвестный entityType (Tauri) → ожидали Validation, получили {res:?}"
        );
        env.ctx.shutdown.cancel();
    })
    .await
    .expect("history_get_timeline_role_matrix exceeded 60s");
}

/// Оформление Link/чата (Phase 48, CHT-07): самообслуживание для любой аутентифицированной
/// роли, пишется только в строку пользователя из сессии. Отдельная функция, а не кейс
/// монолита: Admin и Manager ходят так же, как Employee. Ответ разбирается как JSON с
/// полем `icon`; `spa_fallback` на отсутствующий маршрут отдаёт index.html, тест краснеет.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_prefs_set_role_matrix() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let env = gt_env().await;
        let name = "link_prefs_set";
        let payload = json!({ "icon": 2 });

        // HTTP: без сессии 401.
        let (status, _) = post_with_cookie_json(
            gt_app(&env.ctx),
            "/api/v1/link_prefs_set",
            payload.clone(),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "без сессии → {name} → ожидался 401, получен {status}"
        );

        // HTTP: любая аутентифицированная роль — 200 и записанное значение.
        for (who, cookie) in [
            ("employee", &env.employee_cookie),
            ("manager", &env.manager_cookie),
            ("admin", &env.admin_cookie),
        ] {
            let (status, body) = gt_post(&env, cookie, "link_prefs_set", payload.clone()).await;
            assert_eq!(
                status,
                StatusCode::OK,
                "{who} → {name} → ожидался 200, получен {status} ({body})"
            );
            assert_eq!(
                body["icon"],
                json!(2),
                "{who}: ответ без icon=2 (spa_fallback вместо роута?): {body}"
            );
        }

        // HTTP: пустой патч — 4xx с JSON-кодом ошибки, не index.html.
        let (status, body) = gt_post(&env, &env.manager_cookie, "link_prefs_set", json!({})).await;
        assert!(
            status.is_client_error(),
            "пустой патч → ожидался 4xx, получен {status} ({body})"
        );
        assert!(
            body["code"].is_string(),
            "пустой патч: в ответе нет кода ошибки: {body}"
        );

        // Tauri-путь: без пользователя в идентичности — Forbidden.
        let anon = Identity {
            user_id: None,
            role: Role::Admin,
        };
        let req: trackly_app::dto::im::LinkPrefsSetRequestDto =
            serde_json::from_value(payload.clone()).expect("LinkPrefsSetRequestDto");
        let res = env.ctx.im.link_prefs_set(&anon, &req).await;
        assert!(
            matches!(res, Err(AppError::Forbidden)),
            "без user_id (Tauri) → ожидали Forbidden, получили {res:?}"
        );
        env.ctx.shutdown.cancel();
    })
    .await
    .expect("link_prefs_set_role_matrix exceeded 60s");
}

/// Фаза 52 (ADM-04): маршруты режима и журнала модерации закрыты ролью Admin.
/// Без сессии 401, Employee и Manager 403, Admin 200 с полем DTO в теле (иначе
/// `spa_fallback` отдал бы index.html с ложным 200).
async fn chatmod_role_matrix(name: &'static str, payload: serde_json::Value, field: &'static str) {
    let env = gt_env().await;
    let (status, _) = post_with_cookie_json(
        gt_app(&env.ctx),
        &format!("/api/v1/{name}"),
        payload.clone(),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "без сессии → {name} → ожидался 401, получен {status}"
    );
    for (who, cookie) in [
        ("employee", &env.employee_cookie),
        ("manager", &env.manager_cookie),
    ] {
        let (status, body) = gt_post(&env, cookie, name, payload.clone()).await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "{who} → {name} → ожидался 403, получен {status} ({body})"
        );
    }
    let (status, body) = gt_post(&env, &env.admin_cookie, name, payload).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "admin → {name} → ожидался 200, получен {status} ({body})"
    );
    assert!(
        body.get(field).is_some(),
        "admin → {name}: в ответе нет поля {field} (spa_fallback вместо роута?): {body}"
    );
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_get_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_role_matrix("chatmod_mode_get", json!({}), "active"),
    )
    .await
    .expect("chatmod_mode_get_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_mode_set_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_role_matrix("chatmod_mode_set", json!({ "enabled": true }), "active"),
    )
    .await
    .expect("chatmod_mode_set_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_log_list_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_role_matrix("chatmod_log_list", json!({}), "rows"),
    )
    .await
    .expect("chatmod_log_list_role_matrix exceeded 60s");
}

/// Фаза 52 (ADM-03): стирание навсегда и удаление чужого сообщения закрыты ролью Admin.
/// Сообщение сидится серверным путём; для удаления чужого режим включается по HTTP.
async fn chatmod_message_role_matrix(name: &'static str, delete_first: bool) {
    let env = gt_env().await;
    let author = env.employee.clone();
    let peer = env.manager.user_id.expect("manager id");
    let conv = env
        .ctx
        .im
        .room_create(&author, "Отдел снабжения", &[peer], false)
        .await
        .expect("room")
        .id;
    let sent = env
        .ctx
        .im
        .send(&author, conv, "c-1", "тестовое сообщение")
        .await
        .expect("send");
    let mid = sent.message.id;
    if delete_first {
        env.ctx
            .im
            .delete(
                &author,
                &trackly_app::dto::im::ImDeleteRequestDto {
                    conversation_id: conv,
                    message_id: mid,
                },
            )
            .await
            .expect("delete by author");
    }
    let payload = json!({ "conversationId": conv, "messageId": mid });
    let (status, _) = post_with_cookie_json(
        gt_app(&env.ctx),
        &format!("/api/v1/{name}"),
        payload.clone(),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "без сессии → {name} → ожидался 401, получен {status}"
    );
    for (who, cookie) in [
        ("employee", &env.employee_cookie),
        ("manager", &env.manager_cookie),
    ] {
        let (status, body) = gt_post(&env, cookie, name, payload.clone()).await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "{who} → {name} → ожидался 403, получен {status} ({body})"
        );
    }
    if !delete_first {
        // Удаление чужого без режима: 409 INVESTIGATION_OFF.
        let (status, body) = gt_post(&env, &env.admin_cookie, name, payload.clone()).await;
        assert_eq!(
            status,
            StatusCode::CONFLICT,
            "admin без режима → {name} → ожидался 409, получен {status} ({body})"
        );
        assert_eq!(body["code"], json!("INVESTIGATION_OFF"), "{body}");
        let (status, body) = gt_post(
            &env,
            &env.admin_cookie,
            "chatmod_mode_set",
            json!({ "enabled": true }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    let (status, body) = gt_post(&env, &env.admin_cookie, name, payload).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "admin → {name} → ожидался 200, получен {status} ({body})"
    );
    assert!(
        body.get("changed").is_some(),
        "admin → {name}: в ответе нет поля changed (spa_fallback вместо роута?): {body}"
    );
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_message_purge_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_message_role_matrix("chatmod_message_purge", true),
    )
    .await
    .expect("chatmod_message_purge_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_message_delete_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_message_role_matrix("chatmod_message_delete", false),
    )
    .await
    .expect("chatmod_message_delete_role_matrix exceeded 60s");
}

/// ADM-03, D-09: список удалённых виден администратору без режима; «Показать» - только
/// в режиме. 401 без сессии, 403 Manager и Employee, 200 Admin.
async fn chatmod_deleted_role_matrix(name: &'static str) {
    let env = gt_env().await;
    let author = env.employee.clone();
    let peer = env.manager.user_id.expect("manager id");
    let conv = env
        .ctx
        .im
        .room_create(&author, "Отдел снабжения", &[peer], false)
        .await
        .expect("room")
        .id;
    let sent = env
        .ctx
        .im
        .send(&author, conv, "c-1", "тестовое сообщение")
        .await
        .expect("send");
    let mid = sent.message.id;
    env.ctx
        .im
        .delete(
            &author,
            &trackly_app::dto::im::ImDeleteRequestDto {
                conversation_id: conv,
                message_id: mid,
            },
        )
        .await
        .expect("delete by author");
    let payload = if name == "chatmod_deleted_list" {
        json!({})
    } else {
        json!({ "conversationId": conv, "messageId": mid })
    };
    let (status, _) = post_with_cookie_json(
        gt_app(&env.ctx),
        &format!("/api/v1/{name}"),
        payload.clone(),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "без сессии → {name} → ожидался 401, получен {status}"
    );
    for (who, cookie) in [
        ("employee", &env.employee_cookie),
        ("manager", &env.manager_cookie),
    ] {
        let (status, body) = gt_post(&env, cookie, name, payload.clone()).await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "{who} → {name} → ожидался 403, получен {status} ({body})"
        );
    }
    if name == "chatmod_deleted_show" {
        let (status, body) = gt_post(&env, &env.admin_cookie, name, payload.clone()).await;
        assert_eq!(
            status,
            StatusCode::CONFLICT,
            "admin без режима → {name} → ожидался 409, получен {status} ({body})"
        );
        assert_eq!(body["code"], json!("INVESTIGATION_OFF"), "{body}");
        let (status, body) = gt_post(
            &env,
            &env.admin_cookie,
            "chatmod_mode_set",
            json!({ "enabled": true }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    let (status, body) = gt_post(&env, &env.admin_cookie, name, payload).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "admin → {name} → ожидался 200, получен {status} ({body})"
    );
    let marker = if name == "chatmod_deleted_list" {
        "rows"
    } else {
        "bodyText"
    };
    assert!(
        body.get(marker).is_some(),
        "admin → {name}: в ответе нет поля {marker} (spa_fallback вместо роута?): {body}"
    );
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_deleted_list_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_deleted_role_matrix("chatmod_deleted_list"),
    )
    .await
    .expect("chatmod_deleted_list_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_deleted_show_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_deleted_role_matrix("chatmod_deleted_show"),
    )
    .await
    .expect("chatmod_deleted_show_role_matrix exceeded 60s");
}

/// Фаза 52 (ADM-04): чтение чужих бесед закрыто ролью Admin и режимом: 401 без сессии,
/// 403 Manager и Employee, 409 INVESTIGATION_OFF у администратора без режима (для всех
/// маршрутов чтения, включая списки), 200 в режиме.
async fn chatmod_foreign_read_role_matrix(name: &'static str) {
    let env = gt_env().await;
    let author = env.employee.clone();
    let peer = env.manager.user_id.expect("manager id");
    let conv = env
        .ctx
        .im
        .room_create(&author, "Отдел снабжения", &[peer], false)
        .await
        .expect("room")
        .id;
    let sent = env
        .ctx
        .im
        .send(&author, conv, "c-1", "тестовое сообщение")
        .await
        .expect("send");
    let mid = sent.message.id;
    let (payload, marker) = match name {
        "chatmod_conversations_list" => (json!({}), "rows"),
        "chatmod_requests_list" => (json!({}), "migrated"),
        "chatmod_conversation_open" | "chatmod_history" => {
            (json!({ "conversationId": conv }), "messages")
        }
        "chatmod_revisions" => (
            json!({ "conversationId": conv, "messageId": mid }),
            "revisions",
        ),
        "chatmod_file_download_log" => {
            // Файл сообщения чужой беседы: строку вложения заводим напрямую.
            let aid = env
                .ctx
                .writer
                .execute(move |c| {
                    c.execute(
                        "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, \
                         size_bytes, content_hash, created_at_utc) \
                         VALUES ('im_message', ?1, 'f.png', 'image/png', 1, 'aa', 1)",
                        [mid],
                    )
                    .map_err(trackly_infra::error_conversions::map_rusqlite)?;
                    Ok(c.last_insert_rowid())
                })
                .await
                .expect("attachment row");
            (json!({ "attachmentId": aid }), "changed")
        }
        _ => (json!({ "conversationId": conv, "messageId": mid }), "reads"),
    };
    let (status, _) = post_with_cookie_json(
        gt_app(&env.ctx),
        &format!("/api/v1/{name}"),
        payload.clone(),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "без сессии → {name} → ожидался 401, получен {status}"
    );
    for (who, cookie) in [
        ("employee", &env.employee_cookie),
        ("manager", &env.manager_cookie),
    ] {
        let (status, body) = gt_post(&env, cookie, name, payload.clone()).await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "{who} → {name} → ожидался 403, получен {status} ({body})"
        );
    }
    let (status, body) = gt_post(&env, &env.admin_cookie, name, payload.clone()).await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "admin без режима → {name} → ожидался 409, получен {status} ({body})"
    );
    assert_eq!(body["code"], json!("INVESTIGATION_OFF"), "{body}");
    let (status, body) = gt_post(
        &env,
        &env.admin_cookie,
        "chatmod_mode_set",
        json!({ "enabled": true }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = gt_post(&env, &env.admin_cookie, name, payload).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "admin → {name} → ожидался 200, получен {status} ({body})"
    );
    assert!(
        body.get(marker).is_some(),
        "admin → {name}: в ответе нет поля {marker} (spa_fallback вместо роута?): {body}"
    );
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_conversations_list_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_foreign_read_role_matrix("chatmod_conversations_list"),
    )
    .await
    .expect("chatmod_conversations_list_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_requests_list_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_foreign_read_role_matrix("chatmod_requests_list"),
    )
    .await
    .expect("chatmod_requests_list_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_conversation_open_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_foreign_read_role_matrix("chatmod_conversation_open"),
    )
    .await
    .expect("chatmod_conversation_open_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_history_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_foreign_read_role_matrix("chatmod_history"),
    )
    .await
    .expect("chatmod_history_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_message_info_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_foreign_read_role_matrix("chatmod_message_info"),
    )
    .await
    .expect("chatmod_message_info_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_revisions_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_foreign_read_role_matrix("chatmod_revisions"),
    )
    .await
    .expect("chatmod_revisions_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_file_download_log_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_foreign_read_role_matrix("chatmod_file_download_log"),
    )
    .await
    .expect("chatmod_file_download_log_role_matrix exceeded 60s");
}

/// Фаза 52 (ADM-06): список комнат, поиск людей, назначение Автора, архив и возврат
/// закрыты ролью Admin. Режим расследования не нужен: администратор получает 200 сразу.
async fn chatmod_rooms_role_matrix(name: &'static str) {
    use trackly_app::dto::chat_moderation::ModRoomArchiveRequestDto;
    use trackly_app::services::im_moderation_service::ModKey;
    let env = gt_env().await;
    let author = env.employee.clone();
    let peer = env.manager.user_id.expect("manager id");
    let conv = env
        .ctx
        .im
        .room_create(&author, "Отдел снабжения", &[peer], false)
        .await
        .expect("room")
        .id;
    if name == "chatmod_room_unarchive" {
        env.ctx
            .chatmod
            .room_archive(
                &env.admin,
                ModKey::Desktop,
                &ModRoomArchiveRequestDto {
                    conversation_id: conv,
                },
            )
            .await
            .expect("archive before unarchive");
    }
    let (payload, field) = match name {
        "chatmod_rooms_list" => (json!({}), "rows"),
        "chatmod_people_search" => (json!({ "conversationId": conv, "query": "" }), "people"),
        "chatmod_author_assign" => (
            json!({ "conversationId": conv, "authorUserId": peer }),
            "changed",
        ),
        _ => (json!({ "conversationId": conv }), "changed"),
    };
    let (status, _) = post_with_cookie_json(
        gt_app(&env.ctx),
        &format!("/api/v1/{name}"),
        payload.clone(),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "без сессии → {name} → ожидался 401, получен {status}"
    );
    for (who, cookie) in [
        ("employee", &env.employee_cookie),
        ("manager", &env.manager_cookie),
    ] {
        let (status, body) = gt_post(&env, cookie, name, payload.clone()).await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "{who} → {name} → ожидался 403, получен {status} ({body})"
        );
    }
    let (status, body) = gt_post(&env, &env.admin_cookie, name, payload).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "admin → {name} → ожидался 200, получен {status} ({body})"
    );
    assert!(
        body.get(field).is_some(),
        "admin → {name}: в ответе нет поля {field} (spa_fallback вместо роута?): {body}"
    );
    env.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_rooms_list_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_rooms_role_matrix("chatmod_rooms_list"),
    )
    .await
    .expect("chatmod_rooms_list_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_people_search_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_rooms_role_matrix("chatmod_people_search"),
    )
    .await
    .expect("chatmod_people_search_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_author_assign_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_rooms_role_matrix("chatmod_author_assign"),
    )
    .await
    .expect("chatmod_author_assign_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_room_archive_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_rooms_role_matrix("chatmod_room_archive"),
    )
    .await
    .expect("chatmod_room_archive_role_matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_room_open_to_all_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_rooms_role_matrix("chatmod_room_open_to_all"),
    )
    .await
    .expect("room_open_to_all role matrix exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_room_unarchive_role_matrix() {
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        chatmod_rooms_role_matrix("chatmod_room_unarchive"),
    )
    .await
    .expect("chatmod_room_unarchive_role_matrix exceeded 60s");
}

/// Фаза 52-18 (ADM-04): Tauri-путь модерации закрыт ролью так же, как HTTP. Хелперы
/// `build_chatmod_*` отказывают Employee и Manager (Forbidden) ДО обращения к сервису.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_tauri_helpers_role_matrix() {
    use trackly_app::dto::chat_moderation::{
        MessageRefDto, ModLogListRequestDto, ModRoomsListRequestDto,
    };
    use trackly_app::services::im_moderation_service::ModKey;
    use trackly_app::tauri_cmds::chat_moderation as cm;

    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let (ctx, _dir) = make_test_ctx().await.expect("ctx");
        for role in [Role::Employee, Role::Manager] {
            let label = format!("{role:?}");
            let who = Identity {
                user_id: Some(1),
                role,
            };
            let msg = MessageRefDto {
                conversation_id: 1,
                message_id: 1,
            };
            let r1 = cm::build_chatmod_mode_get(&ctx, &who, ModKey::Desktop).await;
            assert!(matches!(r1, Err(AppError::Forbidden)), "{label}: {r1:?}");
            let r2 = cm::build_chatmod_log_list(&ctx, &who, ModLogListRequestDto::default()).await;
            assert!(matches!(r2, Err(AppError::Forbidden)), "{label}: {r2:?}");
            let r3 =
                cm::build_chatmod_rooms_list(&ctx, &who, ModRoomsListRequestDto::default()).await;
            assert!(matches!(r3, Err(AppError::Forbidden)), "{label}: {r3:?}");
            let r4 = cm::build_chatmod_message_purge(&ctx, &who, ModKey::Desktop, msg).await;
            assert!(matches!(r4, Err(AppError::Forbidden)), "{label}: {r4:?}");
        }
        ctx.shutdown.cancel();
    })
    .await
    .expect("chatmod_tauri_helpers_role_matrix exceeded 60s");
}
