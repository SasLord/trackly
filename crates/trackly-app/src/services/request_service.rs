//! `RequestService` — application service for request lifecycle.
//!
//! Single-writer discipline: every mutation goes through
//! `WriterHandle::execute(closure)` with a `BEGIN IMMEDIATE` transaction.
//!
//! WS push (D-Notify-01):
//!   - After `create()` → broadcasts `WsEvent::NewRequest`.
//!   - After `transition()` → broadcasts `WsEvent::RequestStatusChanged`.
//!
//! Status transitions are validated via `RequestTransitionOp::validate_from_status()`
//! (domain rule D-Req-Lifecycle-01).

use std::sync::Arc;

use rusqlite::OptionalExtension;
use trackly_core::auth::{authorize, Action, Identity};
use trackly_core::domain::im::is_valid_client_id;
use trackly_core::domain::printers::RequestTransitionOp;
use trackly_core::domain::requests::{Pagination, RequestFilter, RequestNew};
use trackly_core::error::AppError;
use trackly_core::ports::cartridges::CartridgeRepository;
use trackly_core::ports::requests::RequestRepository;
use trackly_core::primitives::clock::Clock;
use trackly_infra::db::{pools::ReaderPool, writer_worker::WriterHandle};
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::audit_log_sqlite::{AuditEntry, SqliteAuditLogRepository};
use trackly_infra::repos::cartridges_sqlite::SqliteCartridgeRepository;
use trackly_infra::repos::repairs_sqlite::SqliteRepairRepository;
use trackly_infra::repos::request_chat;
use trackly_infra::repos::requests_sqlite::SqliteRequestRepository;

use crate::dto::printer::WsEvent;
use crate::dto::request::{
    ApproveAdRegisterDto, RequestCountsDto, RequestCreateDto, RequestDto, RequestHistoryEntryDto,
    RequestListResponse, RequestPrinterOptionDto, RequestTransitionPayload,
};
use crate::services::access_broadcast::{send_access_changed, send_request_removed};
use crate::services::link_service::revoke_user_logins_on;
use crate::services::repair_service::is_staff;

/// Application service for request lifecycle. `Arc`-fields keep `Clone` O(1).
#[derive(Clone)]
pub struct RequestService {
    pub writer: Arc<WriterHandle>,
    pub readers: Arc<ReaderPool>,
    pub(crate) clock: Arc<dyn Clock + Send + Sync>,
    pub(crate) request_repo: Arc<SqliteRequestRepository>,
    pub(crate) audit_repo: Arc<SqliteAuditLogRepository>,
    /// Read-only cartridge lookups for the history-snapshot enrichment
    /// (D-07) — reads the just-linked cartridge's code/model BEFORE the
    /// write transaction so `transition()` can fold a human-readable line
    /// into the audit `notes_json` without changing `get_history()`.
    pub(crate) cartridge_repo: Arc<SqliteCartridgeRepository>,
    /// WS broadcast sender (D-Notify-01).
    pub(crate) ws_tx: Arc<tokio::sync::broadcast::Sender<WsEvent>>,
    /// Link (Phase 44, D-12): отклонение уже принятой регистрации мягко удаляет
    /// пользователя — его входы Link отзываются. `None` = хук выключен.
    pub(crate) link: Option<Arc<crate::services::link_service::LinkService>>,
    /// Издатель сигналов чата: каскад отключения публикует im_changed после коммита (D-10).
    pub(crate) publisher: crate::services::im_publish::ImPublisher,
}

/// Linked request id from an audit payload (`into_request_id` / `merged_request_id`).
/// Shared by `get_history` and the chat feed so both read the payload the same way.
pub(crate) fn related_request_id_of(payload_json: Option<&str>) -> Option<i64> {
    let v = serde_json::from_str::<serde_json::Value>(payload_json?).ok()?;
    v.get("into_request_id")
        .and_then(|n| n.as_i64())
        .or_else(|| v.get("merged_request_id").and_then(|n| n.as_i64()))
}

/// `notes` text from an audit payload (reject/complete transitions).
pub(crate) fn notes_of(payload_json: Option<&str>) -> Option<String> {
    let v = serde_json::from_str::<serde_json::Value>(payload_json?).ok()?;
    v.get("notes")
        .and_then(|n| n.as_str())
        .map(|s| s.to_string())
}

impl RequestService {
    pub fn new(
        writer: Arc<WriterHandle>,
        readers: Arc<ReaderPool>,
        clock: Arc<dyn Clock + Send + Sync>,
        ws_tx: Arc<tokio::sync::broadcast::Sender<WsEvent>>,
    ) -> Self {
        Self {
            writer,
            readers,
            clock,
            request_repo: Arc::new(SqliteRequestRepository),
            audit_repo: Arc::new(SqliteAuditLogRepository),
            cartridge_repo: Arc::new(SqliteCartridgeRepository),
            ws_tx,
            link: None,
            publisher: Default::default(),
        }
    }

    /// Builder: подключить издателя чата — сигналы каскада отключения (D-10).
    #[must_use]
    pub fn with_publisher(mut self, publisher: crate::services::im_publish::ImPublisher) -> Self {
        self.publisher = publisher;
        self
    }

    /// Публикует эффекты каскада отключения ПОСЛЕ коммита писателя (D-10).
    fn publish_im_effects(&self, effects: &[trackly_infra::repos::im_ops::ImEffect]) {
        for e in effects {
            self.publisher.changed(e, None);
        }
    }

    /// Builder: подключить сервис Link (D-12).
    pub fn with_link(mut self, link: Arc<crate::services::link_service::LinkService>) -> Self {
        self.link = Some(link);
        self
    }

    // -----------------------------------------------------------------------
    // Read paths
    // -----------------------------------------------------------------------

    /// D-20: participant ids for WS routing (read after commit; empty on error).
    async fn participants_of(&self, id: i64) -> Vec<i64> {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            trackly_infra::repos::repairs_sqlite::SqliteRepairRepository
                .participant_user_ids(&conn, id)
                .unwrap_or_default()
        })
        .await
        .unwrap_or_default()
    }

    /// Get a single request by ID.
    ///
    /// D-REQ-01 / BOLA closure: an Employee caller may only fetch a request
    /// they themselves own — `caller.user_id != dto.requested_by_user_id`
    /// returns `AppError::Forbidden` rather than the DTO. Admin/Manager
    /// callers pass through unchanged.
    ///
    /// REQ-06: an `ad_register` request is `Forbidden` for every non-admin,
    /// its author included. `get_history`, `cancel` and Reject go through
    /// here and inherit the refusal.
    pub async fn get(&self, id: i64, caller: &Identity) -> Result<RequestDto, AppError> {
        let readers = self.readers.clone();
        let repo = self.request_repo.clone();
        let (dto, participants) = tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            let row = repo.get(&conn, id)?;
            // D-20: сотрудник видит заявку, если он автор или присоединившийся участник.
            let participants = trackly_infra::repos::repairs_sqlite::SqliteRepairRepository
                .participant_user_ids(&conn, id)?;
            Ok::<_, AppError>((RequestDto::from(row), participants))
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking: {e}"),
        })??;

        if matches!(caller.role, trackly_core::auth::Role::Employee)
            && dto.requested_by_user_id != caller.user_id.unwrap_or(-1)
            && !participants.contains(&caller.user_id.unwrap_or(-1))
        {
            return Err(AppError::Forbidden);
        }
        if dto.request_type == "ad_register"
            && trackly_core::auth::excludes_ad_register(&caller.role)
        {
            return Err(AppError::Forbidden);
        }

        Ok(dto)
    }

    /// List requests (paginated), optionally filtered.
    ///
    /// REQ-06 / T-09-11: `ad_register` rows are excluded at the SQL level for
    /// non-admin callers — never row-hidden client-side.
    ///
    /// D-REQ-01: for an Employee caller, `filter.requested_by_user_id` is
    /// unconditionally overridden to `caller.user_id` — the client-supplied
    /// value (if any) is discarded, never merged or validated-then-trusted.
    /// An Employee identity with no `user_id` (should not occur in practice —
    /// `Identity::trusted_admin()` only ever produces `Role::Admin`) is
    /// rejected defensively rather than silently falling through to an
    /// unrestricted `None` filter.
    pub async fn list(
        &self,
        filter: RequestFilter,
        page: Pagination,
        caller: &Identity,
    ) -> Result<RequestListResponse, AppError> {
        let exclude_ad_register = trackly_core::auth::excludes_ad_register(&caller.role);

        let mut filter = filter;
        if matches!(caller.role, trackly_core::auth::Role::Employee) {
            if caller.user_id.is_none() {
                return Err(AppError::Forbidden);
            }
            filter.requested_by_user_id = caller.user_id;
        }

        let readers = self.readers.clone();
        let repo = self.request_repo.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            let (rows, total) = repo.list(&conn, &filter, &page, exclude_ad_register)?;
            let items = rows.into_iter().map(RequestDto::from).collect();
            Ok(RequestListResponse {
                items,
                total: total as i64,
            })
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking: {e}"),
        })?
    }

    /// Get aggregate counts for the status switch-bar.
    ///
    /// D-REQ-01: for an Employee caller, counts are scoped to
    /// `requested_by_user_id = caller.user_id` — never the org-wide totals.
    ///
    /// REQ-06: `ad_register` rows are excluded from every bucket for
    /// non-admin callers, mirroring `list()` — a caller's counts must never
    /// reflect rows they cannot see via `list()`/`get()`.
    pub async fn counts(&self, caller: &Identity) -> Result<RequestCountsDto, AppError> {
        let requested_by_user_id = if matches!(caller.role, trackly_core::auth::Role::Employee) {
            if caller.user_id.is_none() {
                return Err(AppError::Forbidden);
            }
            caller.user_id
        } else {
            None
        };
        let exclude_ad_register = trackly_core::auth::excludes_ad_register(&caller.role);

        let readers = self.readers.clone();
        let repo = self.request_repo.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            let c = repo.counts(&conn, requested_by_user_id, exclude_ad_register)?;
            Ok(RequestCountsDto {
                all: c.all,
                open: c.open,
                in_progress: c.in_progress,
                in_repair: c.in_repair,
                completed: c.completed,
                rejected: c.rejected,
                cancelled: c.cancelled,
            })
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking: {e}"),
        })?
    }

    /// Request audit history (REQ-07).
    ///
    /// D-REQ-01 / BOLA closure: reuses [`Self::get`]'s ownership check before
    /// touching `audit_log` — an Employee who does not own `request_id` gets
    /// `AppError::Forbidden` and the history query never runs.
    pub async fn get_history(
        &self,
        request_id: i64,
        caller: &Identity,
    ) -> Result<Vec<RequestHistoryEntryDto>, AppError> {
        let _ = self.get(request_id, caller).await?;

        let readers = self.readers.clone();
        let repo = self.request_repo.clone();
        tokio::task::spawn_blocking(move || -> Result<Vec<RequestHistoryEntryDto>, AppError> {
            let conn = readers.acquire();
            let rows = repo.get_history(&conn, request_id)?;
            Ok(rows
                .into_iter()
                .map(|r| RequestHistoryEntryDto {
                    related_request_id: related_request_id_of(r.payload_json.as_deref()),
                    id: r.id,
                    action: r.action,
                    created_at_utc: r.created_at_utc,
                    actor_name: r.actor_name,
                    // `notes` is carried in payload_json as {"notes": "..."} for
                    // reject/complete transitions; absent for create/accept.
                    notes: notes_of(r.payload_json.as_deref()),
                })
                .collect())
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking: {e}"),
        })?
    }

    /// Printer options for the create-request form's printer dropdown
    /// (D-PRN-01). Gated on `Action::CreateRequest` — every role has it
    /// (employee included), deliberately NOT `ReadData`/`ReadPrinters`
    /// (Phase 10 closed those for Employee — this endpoint must not
    /// regress that closure by reusing either gate).
    ///
    /// Returns only `{id, name, place}` — no SNMP/community/IP/serial
    /// fields leave the server (BOLA/BOPLA closure, T-11-02-I). Sorted by
    /// place (printers without a place sort last), then by name.
    pub async fn printer_options(
        &self,
        caller: &Identity,
    ) -> Result<Vec<RequestPrinterOptionDto>, AppError> {
        authorize(caller, &Action::CreateRequest)?;
        // D-41: персонал видит все принтеры, сотрудник — только принтеры своей области
        // (`employee_device_ids`, единая с формой «Ремонт»; фильтр только на сервере).
        let staff = is_staff(caller);
        let user_id = caller.user_id;
        if !staff && user_id.is_none() {
            return Err(AppError::Forbidden);
        }

        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || -> Result<Vec<RequestPrinterOptionDto>, AppError> {
            let conn = readers.acquire();
            let scope: Option<std::collections::HashSet<i64>> = if staff {
                None
            } else {
                Some(
                    SqliteRepairRepository
                        .employee_device_ids(&conn, user_id.unwrap_or(-1))?
                        .into_iter()
                        .collect(),
                )
            };
            // INT-31 (quick-261121-heh): признак принтера — `devices.type_id` =
            // PRINTER_TYPE_ID (id сида V001, единственное определение в
            // trackly-core). Прежний подзапрос по имени типа (WR-04) был ошибкой,
            // а не страховкой: подпись — данные справочника, переименование
            // типа молча обнуляло варианты. Тот же признак — `is_printer` в
            // списке сотрудника (NEW-5), иначе RequestFormModal не предзаполняет.
            // WR-06: `devices.name` is `NOT NULL` (migrations/V003), so mapping
            // it into the non-Option `RequestPrinterOptionDto.name: String` via
            // `row.get(1)` cannot hit a NULL-column type error.
            let mut stmt = conn
                .prepare(concat!(
                    "SELECT d.id, d.name, pfp.full_path AS place \
                     FROM devices d \
                     LEFT JOIN place_full_paths pfp ON pfp.place_id = d.place_id \
                     WHERE d.type_id = ",
                    trackly_core::printer_type_id_sql!(),
                    " AND d.deleted_at_utc IS NULL \
                     ORDER BY pfp.full_path IS NULL, pfp.full_path, d.name"
                ))
                .map_err(map_rusqlite)?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(RequestPrinterOptionDto {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        place: row.get(2)?,
                    })
                })
                .map_err(map_rusqlite)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_rusqlite)?;
            let mut rows = rows;
            if let Some(scope) = scope {
                rows.retain(|o| scope.contains(&o.id));
            }
            Ok(rows)
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking: {e}"),
        })?
    }

    // -----------------------------------------------------------------------
    // Write paths
    // -----------------------------------------------------------------------

    /// Create a new request. All roles can create (Action::CreateRequest).
    ///
    /// After successful write, broadcasts `WsEvent::NewRequest` to WS clients.
    pub async fn create(
        &self,
        payload: RequestCreateDto,
        caller: &Identity,
    ) -> Result<RequestDto, AppError> {
        authorize(caller, &Action::CreateRequest)?;

        // D-11: идемпотентность. Валидация id и replay-поиск идут ДО allowlist и
        // scope-проверок: повтор уже созданной заявки не должен зависеть от
        // того, что изменилось после (область принтеров и т.п.).
        let client_request_id = payload.client_request_id.clone();
        if let Some(cid) = client_request_id.as_deref() {
            if !is_valid_client_id(cid) {
                return Err(AppError::Validation {
                    field: "client_request_id".into(),
                    message: "invalid client id".into(),
                });
            }
            if let Some(uid) = caller.user_id {
                let readers = self.readers.clone();
                let repo = self.request_repo.clone();
                let cid_owned = cid.to_owned();
                let existing = tokio::task::spawn_blocking(move || {
                    let conn = readers.acquire();
                    repo.find_by_client_request_id_on(&conn, uid, &cid_owned)
                })
                .await
                .map_err(|e| AppError::Internal {
                    source_chain: format!("spawn_blocking: {e}"),
                })??;
                if let Some(id) = existing {
                    return self.get(id, caller).await;
                }
            }
        }

        // WR-01: the user-facing create endpoint may ONLY originate the two
        // self-service request types. `ad_register` requests are written
        // directly by `AuthService::on_ad_bind_success` and must never be
        // forgeable through this path — an `ad_register` row created here
        // would enter the admin AD-register approval queue and, if approved,
        // mutate the forger's own `users` row (is_active/role). The DB CHECK
        // constraint accepts `ad_register`, so this allowlist is the only
        // guard. The DTO doc comment already documents this invariant; this
        // enforces it.
        if !matches!(
            payload.request_type.as_str(),
            "cartridge_replace" | "free_form"
        ) {
            return Err(AppError::Validation {
                field: "request_type".into(),
                message: "request_type must be cartridge_replace or free_form".into(),
            });
        }

        // WR-02: the service is the security boundary — mirror the frontend
        // type-specific required-field checks here so a direct HTTP/Tauri
        // caller cannot create a structurally-incomplete request.
        match payload.request_type.as_str() {
            "cartridge_replace" => {
                if payload.printer_device_id.is_none() {
                    return Err(AppError::Validation {
                        field: "printer_device_id".into(),
                        message: "printer_device_id is required for cartridge_replace".into(),
                    });
                }
            }
            "free_form" => {
                if payload
                    .description
                    .as_deref()
                    .map(|d| d.trim().is_empty())
                    .unwrap_or(true)
                {
                    return Err(AppError::Validation {
                        field: "description".into(),
                        message: "description is required for free_form".into(),
                    });
                }
            }
            _ => unreachable!("request_type already validated against the allowlist above"),
        }

        // D-41: сотрудник создаёт заявку только на принтер своей области (BOLA); область
        // единая с формой «Ремонт» (`employee_device_ids`). Проверка до записи и не
        // зависит от типа заявки. Персонал создаёт на любой принтер. Не-персонал без
        // user_id отклоняется явно — отсутствие user_id ниже отклоняется
        // (десктоп несёт системного администратора).
        let staff = is_staff(caller);
        if !staff {
            let uid = caller.user_id.ok_or(AppError::Forbidden)?;
            if let Some(printer) = payload.printer_device_id {
                let printer = printer as i64;
                let readers = self.readers.clone();
                let allowed = tokio::task::spawn_blocking(move || -> Result<bool, AppError> {
                    let conn = readers.acquire();
                    Ok(SqliteRepairRepository
                        .employee_device_ids(&conn, uid)?
                        .contains(&printer))
                })
                .await
                .map_err(|e| AppError::Internal {
                    source_chain: format!("spawn_blocking: {e}"),
                })??;
                if !allowed {
                    return Err(AppError::Forbidden);
                }
            }
        }

        let now = self.clock.unix_seconds();
        let user_id = caller.user_id;
        let request_repo = self.request_repo.clone();
        let audit_repo = self.audit_repo.clone();

        // Автор заявки обязателен: десктоп действует от системного администратора
        // (resolve_tauri_identity), HTTP всегда несёт user_id. Подмены id=1 нет.
        let requested_by = user_id.ok_or_else(|| AppError::Validation {
            field: "requested_by".to_string(),
            message: "Не удалось определить автора заявки.".to_string(),
        })?;
        let new = RequestNew {
            request_type: payload.request_type.clone(),
            requested_by_user_id: requested_by,
            printer_device_id: payload.printer_device_id.map(|id| id as i64),
            cartridge_model_id: payload.cartridge_model_id.map(|id| id as i64),
            category_id: payload.category_id.map(|id| id as i64),
            description: payload.description.clone(),
            // User-facing `create()` never originates ad_register requests —
            // those are written directly by AuthService::on_ad_bind_success.
            ad_subtype: None,
        };

        let (request_id, created) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                // D-11: повторный поиск в писателе (гонка двух вкладок).
                if let Some(cid) = client_request_id.as_deref() {
                    if let Some(id) =
                        request_repo.find_by_client_request_id_on(&tx, requested_by, cid)?
                    {
                        return Ok((id, false));
                    }
                }
                let id = request_repo.insert_in_tx(&tx, &new, now)?;
                if let Some(cid) = client_request_id.as_deref() {
                    match request_repo.set_client_request_id_on(&tx, id, cid) {
                        Ok(()) => {}
                        Err(AppError::Conflict { .. }) => {
                            // Страховка UNIQUE (V059): конфликт = replay.
                            drop(tx);
                            return match request_repo.find_by_client_request_id_on(
                                &*conn,
                                requested_by,
                                cid,
                            )? {
                                Some(existing) => Ok((existing, false)),
                                None => Err(AppError::Conflict {
                                    reason: "client_request_id".into(),
                                }),
                            };
                        }
                        Err(e) => return Err(e),
                    }
                }
                request_chat::ensure_conversation_on(&tx, id, requested_by, now)?;
                audit_repo.insert(
                    &tx,
                    AuditEntry {
                        entity_type: "request",
                        entity_id: id,
                        action: "create",
                        user_id,
                        before_json: None,
                        after_json: None,
                        payload_json: None,
                        created_at_utc: now,
                    },
                )?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((id, true))
            })
            .await?;

        let dto = self.get(request_id, caller).await?;
        if !created {
            return Ok(dto);
        }

        // WS push after successful create (D-Notify-01).
        let _ = self.ws_tx.send(WsEvent::NewRequest {
            request_id,
            request_type: dto.request_type.clone(),
            requester_name: dto.requester_name.clone().unwrap_or_default(),
            requested_by_user_id: Some(dto.requested_by_user_id),
        });

        Ok(dto)
    }

    /// Apply a lifecycle transition to a request.
    ///
    /// - Admin/Manager can Accept, Reject, Complete.
    /// - Domain rule enforced: `validate_from_status()`.
    /// - After successful write, broadcasts `WsEvent::RequestStatusChanged`.
    ///
    /// `ad_register` requests being Rejected take a special path (T-09-12/
    /// T-09-14, D-REG-03): see [`Self::reject_ad_register`]. All other
    /// request types use the generic transition path below.
    pub async fn transition(
        &self,
        payload: RequestTransitionPayload,
        caller: &Identity,
    ) -> Result<RequestDto, AppError> {
        authorize(caller, &Action::TransitionRequests)?;

        if let RequestTransitionPayload::Reject {
            request_id,
            version,
            notes,
        } = &payload
        {
            let current = self.get(*request_id, caller).await?;
            if current.request_type == "ad_register" {
                return self
                    .reject_ad_register(*request_id, *version, notes.clone(), caller)
                    .await;
            }
        }

        let now = self.clock.unix_seconds();
        let user_id = caller.user_id;
        let request_repo = self.request_repo.clone();
        let audit_repo = self.audit_repo.clone();

        let (request_id, version, op, assigned_to, linked_cartridge_id) = match &payload {
            RequestTransitionPayload::Accept {
                request_id,
                version,
                // Assignee is resolved server-side from the caller (the acceptor) —
                // the client-supplied value is ignored. This mirrors the D-REQ-01
                // server-side-override pattern and prevents a bogus FK write: in
                // unlocked-desktop mode the UI sends id 0 ("Рабочий стол" sentinel),
                // which has no users row and previously failed the
                // requests.assigned_to_user_id → users(id) FK. caller.user_id is
                // None for trusted-desktop → COALESCE keeps the existing value.
                assigned_to_user_id: _,
            } => (
                *request_id,
                *version,
                RequestTransitionOp::Accept,
                caller.user_id,
                None,
            ),
            RequestTransitionPayload::Reject {
                request_id,
                version,
                notes,
            } => (
                *request_id,
                *version,
                RequestTransitionOp::Reject {
                    notes: notes.clone(),
                },
                None,
                None,
            ),
            RequestTransitionPayload::Complete {
                request_id,
                version,
                notes,
                linked_cartridge_id,
            } => (
                *request_id,
                *version,
                RequestTransitionOp::Complete {
                    notes: notes.clone(),
                    linked_cartridge_id: linked_cartridge_id.map(|id| id as i64),
                },
                None,
                linked_cartridge_id.map(|id| id as i64),
            ),
        };

        let new_status = op.target_status().to_string();

        // D-07: if this is a Complete with a linked cartridge, read the
        // cartridge's code + model BEFORE entering the writer transaction
        // (the cartridge_repo.get() reader path needs an async spawn_blocking
        // context — the writer closure below already runs blocking on its
        // own dedicated connection and has no access to the reader pool).
        // NULL-safe: model_brand/model_name may be absent if the model FK
        // was soft-deleted — never unwrap/expect on joined columns.
        let cartridge_line: Option<String> = if let Some(cid) = linked_cartridge_id {
            let readers = self.readers.clone();
            let cartridge_repo = self.cartridge_repo.clone();
            let row = tokio::task::spawn_blocking(move || {
                let conn = readers.acquire();
                cartridge_repo.get(&conn, cid)
            })
            .await
            .map_err(|e| AppError::Internal {
                source_chain: format!("spawn_blocking: {e}"),
            })??;
            let model_label = format!(
                "{} {}",
                row.model_brand.unwrap_or_default(),
                row.model_name.unwrap_or_default()
            );
            let model_label = model_label.trim();
            Some(format!("Установлен {} ({model_label})", row.code))
        } else {
            None
        };

        // Carry the transition notes into the audit payload so the History
        // block (REQ-07) can show the reject/complete reason. Create/accept
        // have no notes → payload stays NULL. D-07: when a cartridge was
        // linked, fold its human-readable line into the same `notes` JSON
        // key — combined with the operator's free-text notes if present —
        // rather than introducing a new JSON key (keeps `get_history()`
        // untouched).
        let plain_notes: Option<String> = match &op {
            RequestTransitionOp::Reject { notes } => notes.clone(),
            RequestTransitionOp::Complete { notes, .. } => notes.clone(),
            RequestTransitionOp::Accept => None,
            // `op` here is built exclusively from `RequestTransitionPayload`
            // (Accept/Reject/Complete) a few lines above — `Cancel` never
            // flows through this generic transition() dispatcher (it has its
            // own dedicated `Self::cancel()` method and authorization gate).
            RequestTransitionOp::Cancel => {
                unreachable!("Cancel never reaches transition() — see Self::cancel()")
            }
        };
        let notes_json: Option<String> = match (plain_notes, cartridge_line) {
            (Some(notes), Some(line)) => Some(format!("{notes}; {line}")),
            (Some(notes), None) => Some(notes),
            (None, Some(line)) => Some(line),
            (None, None) => None,
        }
        .map(|n| serde_json::json!({ "notes": n }).to_string());

        let exclude_ad_register = trackly_core::auth::excludes_ad_register(&caller.role);

        let drafts = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                // T-41.4-43: цикл ремонтной заявки ведёт RepairService.
                let req_type: Option<String> = tx
                    .query_row(
                        "SELECT request_type FROM requests WHERE id = ?1",
                        rusqlite::params![request_id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(map_rusqlite)?;
                if req_type.as_deref() == Some("repair") {
                    return Err(AppError::Validation {
                        field: "request_id".into(),
                        message: "Ремонтной заявкой управляет цикл ремонта.".into(),
                    });
                }
                // REQ-06: отказ до записи; `self.get` ниже отказал бы уже после коммита.
                if exclude_ad_register && req_type.as_deref() == Some("ad_register") {
                    return Err(AppError::Forbidden);
                }
                let cleared = request_repo.transition_in_tx(
                    &tx,
                    request_id,
                    version,
                    &op,
                    assigned_to,
                    linked_cartridge_id,
                    now,
                )?;
                let drafts = request_chat::cleared_drafts_on(&tx, request_id, cleared)?;
                audit_repo.insert(
                    &tx,
                    AuditEntry {
                        entity_type: "request",
                        entity_id: request_id,
                        action: op.audit_action(),
                        user_id,
                        before_json: None,
                        after_json: None,
                        payload_json: notes_json,
                        created_at_utc: now,
                    },
                )?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(drafts)
            })
            .await?;
        self.publisher.drafts_cleared(drafts.as_ref());

        let dto = self.get(request_id, caller).await?;

        // WS push after successful transition (D-Notify-01).
        // NOTE: RequestStatusChanged — NOT RequestUpdated (06-CONTEXT sync).
        let _ = self.ws_tx.send(WsEvent::RequestStatusChanged {
            request_id,
            new_status,
            status_changed: true,
            requested_by_user_id: dto.requested_by_user_id,
            participant_user_ids: self.participants_of(dto.id).await,
            actor_user_id: caller.user_id,
        });

        Ok(dto)
    }

    /// Soft-delete a request in ANY status (GAP-12-07/A4). Admin|Manager only
    /// (`Action::DeleteRequests`). Mirrors `CartridgeService::delete()`'s
    /// optimistic-lock UPDATE 1:1 — `affected == 0` distinguishes already-gone
    /// (NotFound) from a stale `version` (OptimisticLockMismatch).
    pub async fn delete(&self, id: i64, version: i64, caller: &Identity) -> Result<(), AppError> {
        authorize(caller, &Action::DeleteRequests)?;

        // WR-04 (revised — user decision): `ad_register` requests govern a linked
        // `users` row whose lifecycle is Admin-only (`Action::ManageUsers`). The
        // generic soft-delete is gated on `DeleteRequests` (Admin **or Manager**),
        // so allowing a Manager to delete an `ad_register` request would let them
        // remove the request governing an AD account they cannot otherwise
        // approve/reject. Require `ManageUsers` (Admin-only) to delete an
        // `ad_register` request. Per product decision the linked `users` row is
        // left untouched — only the request record is soft-deleted; the admin
        // manages the account separately. Non-`ad_register` requests keep their
        // Admin|Manager `DeleteRequests` gate.
        let caller_can_manage_users = authorize(caller, &Action::ManageUsers).is_ok();

        let now = self.clock.unix_seconds();
        let user_id = caller.user_id;
        let audit_repo = self.audit_repo.clone();

        let (requested_by_user_id, participant_user_ids, admin_only, drafts) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;

                // `request_type` is immutable after creation. Read it WITHOUT a
                // `deleted_at_utc` filter so the missing-vs-stale disambiguation
                // below keeps its established behavior.
                let req_type: Option<String> = tx
                    .query_row(
                        "SELECT request_type FROM requests WHERE id = ?1",
                        rusqlite::params![id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(map_rusqlite)?;
                if req_type.as_deref() == Some("ad_register") && !caller_can_manage_users {
                    return Err(AppError::Forbidden);
                }
                if req_type.as_deref() == Some("repair") {
                    let status: Option<String> = tx
                        .query_row(
                            "SELECT status FROM requests WHERE id = ?1 AND deleted_at_utc IS NULL",
                            rusqlite::params![id],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(map_rusqlite)?;
                    if matches!(
                        status.as_deref(),
                        Some("open") | Some("in_progress") | Some("in_repair")
                    ) {
                        return Err(AppError::Validation {
                            field: "request_id".into(),
                            message: "Ремонтной заявкой управляет цикл ремонта.".into(),
                        });
                    }
                }

                // До UPDATE: у удалённой заявки адресатов чата уже не прочитать. Отказ ниже
                // откатывает и стирание.
                let cleared = request_chat::clear_drafts_on(&tx, id)?;
                let drafts = request_chat::cleared_drafts_on(&tx, id, cleared)?;

                let affected = tx
                    .execute(
                        "UPDATE requests SET deleted_at_utc=?1, updated_at_utc=?1, \
                         version=version+1 \
                         WHERE id=?2 AND version=?3 AND deleted_at_utc IS NULL",
                        rusqlite::params![now, id, version],
                    )
                    .map_err(map_rusqlite)?;

                if affected == 0 {
                    let actual: Option<i64> = tx
                        .query_row(
                            "SELECT version FROM requests WHERE id = ?1",
                            rusqlite::params![id],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(map_rusqlite)?;
                    return match actual {
                        None => Err(AppError::NotFound {
                            entity: "request",
                            id,
                        }),
                        Some(actual) => Err(AppError::OptimisticLockMismatch {
                            entity: "request",
                            id,
                            expected: version,
                            actual,
                        }),
                    };
                }

                audit_repo.insert(
                    &tx,
                    AuditEntry {
                        entity_type: "request",
                        entity_id: id,
                        action: "custom:delete",
                        user_id,
                        before_json: None,
                        after_json: None,
                        payload_json: None,
                        created_at_utc: now,
                    },
                )?;

                // Адресаты request_removed читаются той же транзакцией: после
                // удаления строку штатным чтением уже не получить.
                let requested_by_user_id: i64 = tx
                    .query_row(
                        "SELECT requested_by_user_id FROM requests WHERE id = ?1",
                        rusqlite::params![id],
                        |r| r.get(0),
                    )
                    .map_err(map_rusqlite)?;
                let participant_user_ids =
                    trackly_infra::repos::repairs_sqlite::SqliteRepairRepository
                        .participant_user_ids(&tx, id)?;

                tx.commit().map_err(map_rusqlite)?;
                let admin_only = req_type.as_deref() == Some("ad_register");
                Ok((
                    requested_by_user_id,
                    participant_user_ids,
                    admin_only,
                    drafts,
                ))
            })
            .await?;
        self.publisher.drafts_cleared(drafts.as_ref());
        send_request_removed(
            &self.ws_tx,
            id,
            requested_by_user_id,
            participant_user_ids,
            admin_only,
        );
        Ok(())
    }

    /// Cancel the CALLER'S OWN request, only while it is still "open"
    /// (GAP-12-07/A4). Deliberately does NOT go through `Self::transition()`/
    /// `Action::TransitionRequests` (Admin|Manager only) — Employee callers
    /// must be able to reach this path. Instead:
    ///   1. `authorize(&Action::CancelOwnRequest)` — passes every role.
    ///   2. `Self::get(id, caller)` — reuses the existing BOLA-safe ownership
    ///      check (`dto.requested_by_user_id != caller.user_id` → Forbidden
    ///      for Employee callers) BEFORE any write is attempted.
    ///   3. `RequestTransitionOp::Cancel.validate_from_status(&current.status)`
    ///      — only "open" requests may be cancelled.
    pub async fn cancel(
        &self,
        id: i64,
        version: i64,
        caller: &Identity,
    ) -> Result<RequestDto, AppError> {
        authorize(caller, &Action::CancelOwnRequest)?;

        let current = self.get(id, caller).await?;
        if current.request_type == "repair" {
            return Err(AppError::Validation {
                field: "request_id".into(),
                message: "Ремонтной заявкой управляет цикл ремонта.".into(),
            });
        }
        RequestTransitionOp::Cancel.validate_from_status(&current.status)?;

        let now = self.clock.unix_seconds();
        let user_id = caller.user_id;
        let request_repo = self.request_repo.clone();
        let audit_repo = self.audit_repo.clone();

        let drafts = self
            .writer
            .execute(move |conn| {
                let op = RequestTransitionOp::Cancel;
                let tx = conn.transaction().map_err(map_rusqlite)?;
                let cleared =
                    request_repo.transition_in_tx(&tx, id, version, &op, None, None, now)?;
                let drafts = request_chat::cleared_drafts_on(&tx, id, cleared)?;
                audit_repo.insert(
                    &tx,
                    AuditEntry {
                        entity_type: "request",
                        entity_id: id,
                        action: op.audit_action(),
                        user_id,
                        before_json: None,
                        after_json: None,
                        payload_json: None,
                        created_at_utc: now,
                    },
                )?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(drafts)
            })
            .await?;
        self.publisher.drafts_cleared(drafts.as_ref());

        let dto = self.get(id, caller).await?;

        // WS push after successful cancel (D-Notify-01) — mirrors transition().
        let _ = self.ws_tx.send(WsEvent::RequestStatusChanged {
            request_id: id,
            new_status: RequestTransitionOp::Cancel.target_status().to_string(),
            status_changed: true,
            requested_by_user_id: dto.requested_by_user_id,
            participant_user_ids: self.participants_of(dto.id).await,
            actor_user_id: caller.user_id,
        });

        Ok(dto)
    }

    /// Approve an `ad_register` request (USR-09/USR-11, D-REG-02, T-09-12).
    ///
    /// Admin-only (`Action::ManageUsers` — role elevation is a privileged
    /// operation, Security V4). Validates `role` via `Role::from_str`,
    /// defaulting to "employee" if absent (D-REG-02). Branches on
    /// `ad_subtype`:
    /// - `"register"` (pending mode, user row `is_active=0`): activates the
    ///   user and sets the chosen role.
    /// - `"restore"` (blocked/soft-deleted, user row already exists):
    ///   revives the user (`deleted_at_utc = NULL, is_active = 1`) and sets
    ///   the chosen role.
    ///
    /// All in one writer transaction + audit_log entries for both the user
    /// mutation and the request completion (T-09-14).
    pub async fn approve_ad_register(
        &self,
        payload: ApproveAdRegisterDto,
        caller: &Identity,
    ) -> Result<RequestDto, AppError> {
        authorize(caller, &Action::ManageUsers)?;

        let role =
            trackly_core::auth::Role::from_str(payload.role.as_deref().unwrap_or("employee"))?;
        let role_str = role.as_str().to_string();

        let current = self.get(payload.request_id, caller).await?;
        if current.request_type != "ad_register" {
            return Err(AppError::Validation {
                field: "request_id".to_string(),
                message: "request is not an ad_register request".to_string(),
            });
        }
        let ad_subtype = current.ad_subtype.clone().unwrap_or_default();
        let target_user_id = current.requested_by_user_id;

        let now = self.clock.unix_seconds();
        let user_id = caller.user_id;
        let request_repo = self.request_repo.clone();
        let audit_repo = self.audit_repo.clone();
        let request_id = payload.request_id;
        let version = payload.version;
        let role_for_tx = role_str.clone();

        let effects = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;

                // Activate (register) or revive (restore) the target user,
                // setting the admin-selected role.
                if ad_subtype == "restore" {
                    tx.execute(
                        "UPDATE users SET role = ?1, is_active = 1, deleted_at_utc = NULL, \
                         updated_at_utc = ?2, version = version + 1 WHERE id = ?3",
                        rusqlite::params![role_for_tx, now, target_user_id],
                    )
                    .map_err(map_rusqlite)?;
                } else {
                    tx.execute(
                        "UPDATE users SET role = ?1, is_active = 1, \
                         updated_at_utc = ?2, version = version + 1 WHERE id = ?3",
                        rusqlite::params![role_for_tx, now, target_user_id],
                    )
                    .map_err(map_rusqlite)?;
                }

                tx.execute(
                    "INSERT INTO audit_log \
                     (entity_type, entity_id, action, user_id, before_json, after_json, \
                      payload_json, created_at_utc) \
                     VALUES ('user', ?1, 'ad_register_approve', ?2, NULL, NULL, ?3, ?4)",
                    rusqlite::params![
                        target_user_id,
                        user_id,
                        serde_json::json!({ "role": role_for_tx }).to_string(),
                        now
                    ],
                )
                .map_err(map_rusqlite)?;

                // Mark the request completed directly (open → completed).
                // NOT `transition_in_tx`/`RequestTransitionOp::Complete` — that
                // op's domain rule expects the cartridge/printer in_progress →
                // completed state machine (`validate_from_status`). The
                // ad_register approve flow is its own state machine: a single
                // admin decision moves "open" straight to "completed", with
                // the optimistic-lock check still enforced manually below.
                let affected = tx
                    .execute(
                        "UPDATE requests SET status = 'completed', updated_at_utc = ?1, \
                         version = version + 1 \
                         WHERE id = ?2 AND version = ?3 AND status = 'open' \
                           AND deleted_at_utc IS NULL",
                        rusqlite::params![now, request_id, version],
                    )
                    .map_err(map_rusqlite)?;
                if affected == 0 {
                    let current = request_repo.fetch_in_tx(&tx, request_id)?;
                    return Err(AppError::OptimisticLockMismatch {
                        entity: "request",
                        id: request_id,
                        expected: version,
                        actual: current.version,
                    });
                }
                audit_repo.insert(
                    &tx,
                    AuditEntry {
                        entity_type: "request",
                        entity_id: request_id,
                        action: "ad_register_approve",
                        user_id,
                        before_json: None,
                        after_json: None,
                        payload_json: None,
                        created_at_utc: now,
                    },
                )?;

                // WR-01: активация/ревайв возвращает диалоги собеседникам.
                let effects =
                    trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, target_user_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(effects)
            })
            .await?;
        self.publish_im_effects(&effects);
        send_access_changed(&self.ws_tx, target_user_id);

        let dto = self.get(request_id, caller).await?;

        let _ = self.ws_tx.send(WsEvent::RequestStatusChanged {
            request_id,
            new_status: "completed".to_string(),
            status_changed: true,
            requested_by_user_id: dto.requested_by_user_id,
            participant_user_ids: self.participants_of(dto.id).await,
            actor_user_id: caller.user_id,
        });

        Ok(dto)
    }

    /// Reject an `ad_register` request (D-REG-03, T-09-14).
    ///
    /// Three branches, keyed on `ad_subtype` + current user state:
    /// - `"register"` + pending mode (user `is_active=0`, never activated):
    ///   discard — request rejected, user stays inactive (no access granted).
    /// - `"register"` + auto-accept mode (user `is_active=1`, already has a
    ///   session-capable account): soft-delete the auto-created user on reject.
    /// - `"restore"`: request rejected, existing user stays blocked
    ///   (no mutation to the user row).
    ///
    /// All single-writer + audited.
    async fn reject_ad_register(
        &self,
        request_id: i64,
        version: i64,
        notes: Option<String>,
        caller: &Identity,
    ) -> Result<RequestDto, AppError> {
        authorize(caller, &Action::ManageUsers)?;

        let current = self.get(request_id, caller).await?;
        let ad_subtype = current.ad_subtype.clone().unwrap_or_default();
        let target_user_id = current.requested_by_user_id;

        // Determine whether the target user row is already active (auto-accept
        // path) or still inactive (pending path) — drives the soft-delete branch.
        let readers = self.readers.clone();
        let user_is_active: bool =
            tokio::task::spawn_blocking(move || -> Result<bool, AppError> {
                let conn = readers.acquire();
                let is_active: i64 = conn
                    .query_row(
                        "SELECT is_active FROM users WHERE id = ?1",
                        rusqlite::params![target_user_id],
                        |r| r.get(0),
                    )
                    .map_err(map_rusqlite)?;
                Ok(is_active != 0)
            })
            .await
            .map_err(|e| AppError::Internal {
                source_chain: format!("spawn_blocking: {e}"),
            })??;

        let now = self.clock.unix_seconds();
        let user_id = caller.user_id;
        let ad_subtype_was_register = ad_subtype == "register";
        let request_repo = self.request_repo.clone();
        let audit_repo = self.audit_repo.clone();
        let notes_json = notes
            .clone()
            .map(|n| serde_json::json!({ "notes": n }).to_string());

        let revoke_link = ad_subtype_was_register && user_is_active && self.link.is_some();

        let (effects, revoked, drafts) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                let mut effects = Vec::new();

                // "register" + already-active user = auto-accept path → soft-delete
                // on reject (T-09-14: revoke access that was already granted).
                if ad_subtype == "register" && user_is_active {
                    tx.execute(
                        "UPDATE users SET deleted_at_utc = ?1, is_active = 0, \
                         updated_at_utc = ?1, version = version + 1 WHERE id = ?2",
                        rusqlite::params![now, target_user_id],
                    )
                    .map_err(map_rusqlite)?;
                    effects = trackly_infra::repos::im_ops::detach_user_on(
                        &tx,
                        target_user_id,
                        now,
                    )?;
                    effects.extend(trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, target_user_id)?);
                    tx.execute(
                        "INSERT INTO audit_log \
                         (entity_type, entity_id, action, user_id, before_json, after_json, \
                          payload_json, created_at_utc) \
                         VALUES ('user', ?1, 'ad_register_reject_softdelete', ?2, NULL, NULL, NULL, ?3)",
                        rusqlite::params![target_user_id, user_id, now],
                    )
                    .map_err(map_rusqlite)?;
                }
                // "register" + pending (inactive) user: discard — no user mutation,
                // user stays inactive with no access.
                // "restore": no user mutation — user stays blocked as before.

                let cleared = request_repo.transition_in_tx(
                    &tx,
                    request_id,
                    version,
                    &RequestTransitionOp::Reject {
                        notes: notes.clone(),
                    },
                    None,
                    None,
                    now,
                )?;
                let drafts = request_chat::cleared_drafts_on(&tx, request_id, cleared)?;
                audit_repo.insert(
                    &tx,
                    AuditEntry {
                        entity_type: "request",
                        entity_id: request_id,
                        action: "custom:reject",
                        user_id,
                        before_json: None,
                        after_json: None,
                        payload_json: notes_json,
                        created_at_utc: now,
                    },
                )?;

                // DBT-02: пользователь мягко удалён отклонением — входы Link
                // отзываются той же транзакцией.
                let revoked = if revoke_link {
                    Some(revoke_user_logins_on(
                        &tx,
                        target_user_id,
                        user_id.unwrap_or(0),
                        false,
                        now,
                    )?)
                } else {
                    None
                };

                tx.commit().map_err(map_rusqlite)?;
                Ok((effects, revoked, drafts))
            })
            .await?;
        self.publish_im_effects(&effects);
        self.publisher.drafts_cleared(drafts.as_ref());

        // Разрыв соединений Link — только после успешного коммита.
        if let (Some(link), Some((_, devices))) = (&self.link, &revoked) {
            link.apply_user_revoke_effects(target_user_id, devices);
        }
        send_access_changed(&self.ws_tx, target_user_id);

        let dto = self.get(request_id, caller).await?;

        let _ = self.ws_tx.send(WsEvent::RequestStatusChanged {
            request_id,
            new_status: "rejected".to_string(),
            status_changed: true,
            requested_by_user_id: dto.requested_by_user_id,
            participant_user_ids: self.participants_of(dto.id).await,
            actor_user_id: caller.user_id,
        });

        Ok(dto)
    }
}
