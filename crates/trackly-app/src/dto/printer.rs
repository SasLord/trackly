//! Printer DTOs — shared between Tauri command handlers and axum HTTP handlers.
//!
//! Snake_case JSON (S-2). All `i64` fields carry `#[specta(type = i32)]`.
//! community NEVER appears in PrinterDto (Pitfall 4 from RESEARCH.md) —
//! only `community_configured: bool` is exposed as a safe indicator.

use serde::{Deserialize, Serialize};
use specta::Type;
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::printers::{PrinterReadingRow, PrinterRow};

use crate::dto::im::TypingState;

/// Public printer DTO — what the UI receives.
///
/// `community` is deliberately absent — only `community_configured: bool`
/// indicates that a community string has been set (T-06-07-I).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PrinterDto {
    #[specta(type = i32)]
    pub id: i64,
    #[specta(type = i32)]
    pub device_id: i64,
    pub ip_address: Option<String>,
    pub snmp_version: String,
    pub vendor: Option<String>,
    #[specta(type = Option<i32>)]
    pub oid_profile_id: Option<i64>,
    #[specta(type = Option<i32>)]
    pub last_seen_utc: Option<i64>,
    /// community deliberately absent — never serialize to frontend (Pitfall 4).
    pub community_configured: bool,
    pub device_name: Option<String>,
    pub device_place: Option<String>,
    /// Raw `devices.place_id` (not a resolved path) — needed to prefill a
    /// `PlacePicker` selection by id when a printer is chosen for an Install
    /// operation (Plan 16, `OperationModal.svelte`).
    #[specta(type = Option<i32>)]
    pub device_place_id: Option<i64>,
    #[specta(type = Option<i32>)]
    pub usb_host_device_id: Option<i64>,
    /// Название устройства-USB-хоста (D-08: показывать имя, а не id).
    /// None, если хоста нет; для мягко удалённого хоста имя остаётся (D-37).
    pub usb_host_name: Option<String>,
    /// Инвентарный номер USB-хоста; None, если хоста нет или номера нет.
    pub usb_host_inventory_no: Option<String>,
    /// USB-хост мягко удалён — карточка помечает подпись «(удалён)»
    /// (quick 261121-heg, INT-36в). Без хоста — false.
    pub usb_host_deleted: bool,
    /// Latest reading fields (denormalized for card display).
    /// Parsed from toner_levels JSON; None if no reading yet.
    pub toner_levels: Option<serde_json::Value>,
    #[specta(type = Option<i32>)]
    pub page_count: Option<i64>,
    pub status: Option<String>,
    /// Alert indicator (true if an un-acknowledged alert exists).
    pub has_alert: bool,
    pub alert_type: Option<String>,
    /// Current cartridge installed in this printer (D-PRN07-01).
    #[specta(type = Option<i32>)]
    pub current_cartridge_id: Option<i64>,
    #[specta(type = i32)]
    pub version: i64,
}

/// Адрес, по которому пакетная приёмка не завела принтер (D-14).
///
/// Community сюда не попадает; внутренние ошибки заменены общим текстом (T-53-13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PrinterAdmitFailure {
    /// Адрес из запроса.
    pub ip: String,
    /// `Duplicate` или код варианта AppError (как в `RowError`).
    pub error_code: String,
    /// Причина по-русски.
    pub error_message: String,
}

/// Итог `printers_admit`: общей транзакции на пакет нет, каждый принтер
/// создаётся атомарно, поэтому часть адресов может не пройти (D-14).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct PrinterAdmitReport {
    pub created: Vec<PrinterDto>,
    pub failed: Vec<PrinterAdmitFailure>,
}

impl From<PrinterRow> for PrinterDto {
    fn from(r: PrinterRow) -> Self {
        Self {
            id: r.id,
            device_id: r.device_id,
            ip_address: r.ip_address,
            snmp_version: r.snmp_version,
            vendor: r.vendor,
            oid_profile_id: r.oid_profile_id,
            last_seen_utc: r.last_seen_utc,
            // WR-04: derived in the repository SELECT as `community <> 'public'`
            // (the raw secret community never leaves the repo — only this safe
            // boolean is carried on PrinterRow). True only when a non-default
            // community was configured.
            community_configured: r.community_configured,
            device_name: r.device_name,
            device_place: r.device_place,
            device_place_id: r.device_place_id,
            usb_host_device_id: r.usb_host_device_id,
            usb_host_name: r.usb_host_name,
            usb_host_inventory_no: r.usb_host_inventory_no,
            usb_host_deleted: r.usb_host_deleted,
            // Reading fields populated by service (get_last_reading).
            toner_levels: None,
            page_count: None,
            status: None,
            has_alert: false,
            alert_type: None,
            // current_cartridge_id populated by service (current_cartridge_for_printer).
            current_cartridge_id: None,
            version: r.version,
        }
    }
}

/// Одна строка истории опросов принтера (quick 261121-heg, N2) — лента
/// «Журнал опросов» в карточке. Форма совпадает с ручным типом
/// `PrinterReadingDto` в `ui/src/bindings-phase6.ts`.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PrinterReadingDto {
    #[specta(type = i32)]
    pub id: i64,
    #[specta(type = i32)]
    pub printer_id: i64,
    #[specta(type = i32)]
    pub ts_utc: i64,
    /// Сырой JSON уровней тонера; неудачный опрос — `"{}"`.
    pub toner_levels_json: String,
    #[specta(type = Option<i32>)]
    pub page_count: Option<i64>,
    /// "ok" | "warning" | "error" | "offline" | "unknown"
    pub status: String,
}

impl From<PrinterReadingRow> for PrinterReadingDto {
    fn from(r: PrinterReadingRow) -> Self {
        Self {
            id: r.id,
            printer_id: r.printer_id,
            ts_utc: r.ts_utc,
            toner_levels_json: r.toner_levels_json,
            page_count: r.page_count,
            status: r.status,
        }
    }
}

/// Filter parameters for printer list queries.
///
/// Used by Tauri commands and axum HTTP handlers.
/// Converts to domain `PrinterFilter` for service calls.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PrinterFilter {
    /// "ok" | "warning" | "error" | "offline" | "unknown" | null (all)
    pub status: Option<String>,
    pub search: Option<String>,
}

impl From<PrinterFilter> for trackly_core::domain::printers::PrinterFilter {
    fn from(f: PrinterFilter) -> Self {
        Self {
            status: f.status,
            search: f.search,
        }
    }
}

/// Pagination for printer list.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Pagination {
    #[specta(type = u32)]
    pub offset: u64,
    #[specta(type = u32)]
    pub limit: u64,
}

impl Default for Pagination {
    fn default() -> Self {
        Self {
            offset: 0,
            limit: 50,
        }
    }
}

impl From<Pagination> for trackly_core::domain::printers::Pagination {
    fn from(p: Pagination) -> Self {
        Self {
            offset: p.offset,
            limit: p.limit,
        }
    }
}

/// Optional printer block (IP + SNMP community + USB host) carried by the
/// interactive single-device/printer create path
/// (`create_single_with_number_check_with_printer`, Phase 40.3 Plan 04,
/// NUM-06/NUM-08). `None` preserves today's defaults (`ip_address = None`,
/// `community = "public"`, no USB host) written by `sync_printer_row_in_tx`.
///
/// Phase 41.13 Plan 03 (D-01): `usb_host_device_id` is the explicit choice of
/// the device the USB printer is plugged into. Absent key in an old request
/// body deserialises to `None`. Phase 41.13 D-15: the IP address and the USB
/// host are independent — a printer can be USB-connected and networked at the
/// same time — so the server accepts both together and the form sends both.
/// There is no mutual exclusion anywhere, neither on the server nor in the form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PrinterCreateBlockDto {
    pub ip_address: Option<String>,
    pub community: Option<String>,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub usb_host_device_id: Option<i64>,
}

/// A printer found during SNMP discovery scan (D-Discovery-01).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredPrinterDto {
    pub ip: String,
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub sys_name: String,
    #[specta(type = Option<i32>)]
    pub oid_profile_id: Option<i64>,
    /// True if a printer with this IP already exists in the DB.
    pub is_duplicate: bool,
}

/// Paginated printer list response.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PrinterListResponse {
    pub items: Vec<PrinterDto>,
    #[specta(type = i32)]
    pub total: i64,
}

/// Per-model aggregate (by cartridge status) for the printer-card "Совместимые
/// модели картриджей" widget (R4, Phase 13). Mirrors
/// `trackly_core::domain::cartridges::CompatibleModelAggregate` — does NOT
/// pass through when a model has no compatibility rows (D-07); a model is
/// simply absent from the list when it doesn't match this printer's name.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CompatibleModelAggregateDto {
    #[specta(type = i32)]
    pub model_id: i64,
    pub brand: String,
    pub model: String,
    #[specta(type = i32)]
    pub in_stock: i64,
    #[specta(type = i32)]
    pub at_refill: i64,
    #[specta(type = i32)]
    pub in_use: i64,
}

impl From<trackly_core::domain::cartridges::CompatibleModelAggregate>
    for CompatibleModelAggregateDto
{
    fn from(a: trackly_core::domain::cartridges::CompatibleModelAggregate) -> Self {
        Self {
            model_id: a.model_id,
            brand: a.brand,
            model: a.model,
            in_stock: a.in_stock,
            at_refill: a.at_refill,
            in_use: a.in_use,
        }
    }
}

/// Response for `printers_get_compatible_aggregates` (R4) — read-only
/// replacement for the deleted V029 per-device junction commands.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PrinterCompatibleAggregatesDto {
    #[specta(type = i32)]
    pub device_id: i64,
    pub models: Vec<CompatibleModelAggregateDto>,
}

/// WebSocket broadcast event — fan-out to all connected clients (D-Notify-01).
///
/// `#[serde(tag = "type", rename_all = "snake_case")]` controls ONLY the
/// `type` tag's value (e.g. `"request_status_changed"`) — it does NOT cascade
/// to each variant's field names (this is documented serde behavior, the same
/// root cause already fixed once for `RequestTransitionPayload` in
/// `dto/request.rs`, see `09-ad-gaps-defects`/Defect 2). Each variant below
/// therefore carries its OWN `#[serde(rename_all = "camelCase")]` so fields
/// serialize as `requestId`/`newStatus`/`requestedByUserId` etc. Without the
/// per-variant attribute, fields serialized as `request_id`/`new_status`
/// (snake_case) and `EmployeeLayout.svelte`'s `event.newStatus` read
/// `undefined`, always falling into the `default` branch of
/// `statusToastText()` (GAP-12-04/A1).
///
/// Wire format: `{ "type": "request_status_changed", "requestId": 7, ... }`
///
/// Role-based visibility is enforced by `is_visible_to` — server-side filter
/// before forwarding over WS (T-06-06-I).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsEvent {
    /// A new request has been submitted.
    #[serde(rename_all = "camelCase")]
    NewRequest {
        #[specta(type = i32)]
        request_id: i64,
        request_type: String,
        requester_name: String,
    },
    /// A request has changed status (Accept/Reject/Complete).
    /// NOTE: must be `RequestStatusChanged` — NOT `RequestUpdated` (06-CONTEXT sync).
    /// `requested_by_user_id` (D-WS-01) carries the request's author so
    /// `is_visible_to` can let the employee-author see their own status
    /// change, without opening the event to every employee (BOLA guard).
    #[serde(rename_all = "camelCase")]
    RequestStatusChanged {
        #[specta(type = i32)]
        request_id: i64,
        new_status: String,
        #[specta(type = i32)]
        requested_by_user_id: i64,
        /// D-20: participants of a shared repair request.
        #[serde(default)]
        #[specta(type = Vec<i32>)]
        participant_user_ids: Vec<i64>,
    },
    /// A printer has an active alert (error or offline).
    #[serde(rename_all = "camelCase")]
    PrinterAlert {
        #[specta(type = i32)]
        printer_id: i64,
        printer_name: String,
        alert_type: String,
    },
    /// A numbering template's physical space changed in a way that may
    /// invalidate a client's live occupied-check/preview (D-14, Phase 40.2
    /// Plan 05 — contract only, nothing sends this variant yet).
    ///
    /// `contexts` carries the READY list of affected
    /// `TemplateContext::as_str()` values (`"device_create"` /
    /// `"printer_create"` / `"act_create"` / `"cartridge_create"` /
    /// `"drum_create"`) — NOT a "space"/template-type string the client
    /// would have to map back to contexts itself (W6, memory
    /// `js_rust_mirror_needs_fixture_gate`: a Rust↔JS mirrored mapping
    /// function is exactly the duplicated-logic pattern this project
    /// forbids). The SENDER (Plans 06/07/08, inside
    /// `act_service`/`cartridge_service`/`device_service`) knows its own
    /// "table → contexts" mapping directly — acts affect only
    /// `["act_create"]`; devices affect `["device_create",
    /// "printer_create"]` (both read `devices.inventory_number`);
    /// cartridges/drums affect `["cartridge_create", "drum_create"]` (both
    /// read `cartridges.code`) — three literal cases, not a shared
    /// helper function, so there is nothing to keep in sync across
    /// languages. The client (Plan 12) does only
    /// `event.contexts.includes(myContext)` — pure membership check, no
    /// mapping logic.
    ///
    /// Real dispatch (`ctx.ws_broadcast(...)`) is added in Plans 06/07/08
    /// after each mutation that touches a numbered column — this plan only
    /// introduces the variant, its payload shape, and its visibility rule.
    #[serde(rename_all = "camelCase")]
    NumberSpaceChanged { contexts: Vec<String> },
    /// Aggregated "entities changed" invalidation signal (Phase 41.7 INT-01,
    /// D-01): ONE event per mutation carrying three id lists, so a bulk
    /// operation (e.g. moving 200 devices) never floods the capacity-128
    /// broadcast channel (`Lagged`).
    ///
    /// Contract:
    /// 1. `device_ids` and `group_ids` are a forward-compat slot for Phases
    ///    43-45; today's client does not read them.
    /// 2. An empty list means "not determined / not affected", NOT "nothing
    ///    changed". An empty `place_ids` is read by the client as "reload
    ///    everything" (D-17).
    /// 3. The event is sent AFTER the mutation committed (D-04), never from
    ///    inside the writer closure - a rolled-back mutation sends nothing.
    /// 4. Where no device id is at hand `device_ids` stays empty (Q4). The
    ///    exceptions are named explicitly: subtree content move
    ///    (`move_subtree_contents` returns only a `usize` count), whole-group
    ///    move (`GroupMoveOutcome.moved_devices: i32`) AND ALL act mutations
    ///    (the writer closures of `create` / `update` / `do_return` /
    ///    `update_return` / `delete_soft` return only places; device ids never
    ///    leave the closure). Without naming acts here a reader would assume
    ///    acts fill `device_ids` - CONTEXT Q4 lists them among the filling
    ///    ones, and that discrepancy is legitimised only by the code fact.
    ///
    /// Wire format:
    /// `{ "type": "entities_changed", "placeIds": [..], "deviceIds": [..], "groupIds": [..] }`
    #[serde(rename_all = "camelCase")]
    EntitiesChanged {
        #[specta(type = Vec<i32>)]
        place_ids: Vec<i64>,
        #[specta(type = Vec<i32>)]
        device_ids: Vec<i64>,
        #[specta(type = Vec<i32>)]
        group_ids: Vec<i64>,
    },
    /// Phase 41.6 D-19: payload-less signal "re-read your devices". Visible
    /// ONLY to Employee; carries no ids so nothing about foreign places,
    /// devices or groups leaks. Sent from `send_entities_changed` next to
    /// `EntitiesChanged` (whose visibility is deliberately NOT widened).
    ///
    /// Wire format: `{ "type": "employee_scope_changed" }`
    EmployeeScopeChanged {},
    /// Phase 44-16: payload-less signal "re-read the Link section" (active
    /// logins, invite codes, banned computers). Visible ONLY to Admin; carries
    /// no ids so nothing about users or computers leaks. Sent from
    /// `LinkService` after commit.
    ///
    /// Wire format: `{ "type": "link_changed" }`
    LinkChanged {},
    /// Attachments of a parent changed (Phase 41.3, D-25). NOT
    /// `EntitiesChanged`: Employee must see it for their own request.
    /// Sent after commit and outside `writer.execute` (D-15).
    #[serde(rename_all = "camelCase")]
    AttachmentsChanged {
        parent_kind: String,
        #[specta(type = i32)]
        parent_id: i64,
        #[specta(type = Option<i32>)]
        requested_by_user_id: Option<i64>,
        /// D-20: participants of a shared repair request.
        #[serde(default)]
        #[specta(type = Vec<i32>)]
        participant_user_ids: Vec<i64>,
    },
    /// New chat message on a request (Phase 41.5, D-23). Carries ids and the
    /// author name only, never the message text. Visibility mirrors
    /// `AttachmentsChanged` (Admin | Manager, author, participants).
    #[serde(rename_all = "camelCase")]
    ChatMessage {
        #[specta(type = i32)]
        request_id: i64,
        #[specta(type = i32)]
        message_id: i64,
        #[specta(type = Option<i32>)]
        actor_user_id: Option<i64>,
        actor_name: Option<String>,
        #[specta(type = Option<i32>)]
        requested_by_user_id: Option<i64>,
        #[serde(default)]
        #[specta(type = Vec<i32>)]
        participant_user_ids: Vec<i64>,
    },
    /// Read marker of a user changed (Phase 41.5, D-19). Visible only to the
    /// marker owner: even Admin does not see other users' markers.
    #[serde(rename_all = "camelCase")]
    ChatReadChanged {
        #[specta(type = i32)]
        user_id: i64,
    },
    /// Role, activity or deletion state of a user changed (Phase 55 D-02):
    /// the client re-reads its session and request access. Visible only to
    /// that user; carries nothing but the own id.
    ///
    /// Wire format: `{ "type": "access_changed", "userId": 3 }`
    #[serde(rename_all = "camelCase")]
    AccessChanged {
        #[specta(type = i32)]
        user_id: i64,
    },
    /// A request was soft-deleted (Phase 55 D-03). Ids only, no request text;
    /// visibility mirrors `RequestStatusChanged`, which is not reused because
    /// it would show the employee a status-change toast.
    #[serde(rename_all = "camelCase")]
    RequestRemoved {
        #[specta(type = i32)]
        request_id: i64,
        #[specta(type = i32)]
        requested_by_user_id: i64,
        #[serde(default)]
        #[specta(type = Vec<i32>)]
        participant_user_ids: Vec<i64>,
        /// The removed request was `ad_register` (REQ-06). Routing only,
        /// never serialized.
        #[serde(skip)]
        admin_only: bool,
    },
    /// Фото пользователя поставлено, изменено или удалено (Phase 55.3, D-16).
    /// Отправляется после коммита. Видно всем вошедшим: версия кадра не секрет,
    /// кадр доступен любому вошедшему, а исходник закрыт отдельной проверкой.
    ///
    /// `{ "type": "avatar_changed", "userId": 3, "rev": 2, "version": null }`
    #[serde(rename_all = "camelCase")]
    AvatarChanged {
        #[specta(type = i32)]
        user_id: i64,
        #[specta(type = i32)]
        rev: i64,
        /// `None` — фото удалено.
        version: Option<String>,
    },
    /// Переключён запрет менять своё фото (Phase 55.3, D-05): клиент
    /// перечитывает снимок аватарок. Видно всем вошедшим.
    ///
    /// `{ "type": "avatar_policy_changed" }`
    AvatarPolicyChanged {},
    /// Лента чата заявки изменилась (Phase 56): новое сообщение, правка,
    /// удаление, закреп. Только id и `rev`, текста сообщения здесь нет:
    /// клиент дочитывает ленту сам. Видно персоналу, автору и участникам.
    #[serde(rename_all = "camelCase")]
    RequestChatChanged {
        #[specta(type = i32)]
        request_id: i64,
        #[specta(type = i32)]
        conversation_id: i64,
        #[specta(type = i32)]
        rev: i64,
        #[specta(type = Option<i32>)]
        actor_user_id: Option<i64>,
        #[specta(type = Option<i32>)]
        requested_by_user_id: Option<i64>,
        #[serde(default)]
        #[specta(type = Vec<i32>)]
        participant_user_ids: Vec<i64>,
    },
    /// Состояние чата заявки изменилось, лента та же (Phase 56). С `user_id`
    /// событие личное: его видит только этот пользователь, даже не
    /// Администратор. Без `user_id` - те же, кто видит `RequestChatChanged`,
    /// но только для `read` и `reaction` (см. `RequestChatScope::is_personal`).
    #[serde(rename_all = "camelCase")]
    RequestChatState {
        #[specta(type = i32)]
        request_id: i64,
        #[specta(type = i32)]
        conversation_id: i64,
        scope: RequestChatScope,
        #[specta(type = Option<i32>)]
        user_id: Option<i64>,
        #[specta(type = Option<i32>)]
        requested_by_user_id: Option<i64>,
        #[serde(default)]
        #[specta(type = Vec<i32>)]
        participant_user_ids: Vec<i64>,
    },
    /// Кто-то набирает текст в чате заявки (Phase 56). Видно тем же, кроме
    /// самого пишущего.
    #[serde(rename_all = "camelCase")]
    RequestChatTyping {
        #[specta(type = i32)]
        request_id: i64,
        #[specta(type = i32)]
        conversation_id: i64,
        #[specta(type = i32)]
        user_id: i64,
        user_name: String,
        state: TypingState,
        #[specta(type = Option<i32>)]
        requested_by_user_id: Option<i64>,
        #[serde(default)]
        #[specta(type = Vec<i32>)]
        participant_user_ids: Vec<i64>,
    },
}

/// Что изменилось в `WsEvent::RequestChatState` (Phase 56).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RequestChatScope {
    /// Отметки прочтения сообщений.
    Read,
    Reaction,
    /// Черновик на сервере.
    Draft,
    /// Заглушение заявки.
    Mute,
    /// Курсор прочитанных событий заявки.
    Events,
}

impl RequestChatScope {
    /// Бывает только личным: событие без `user_id` - ошибка публикации, его
    /// не видит никто.
    fn is_personal(self) -> bool {
        match self {
            Self::Draft | Self::Mute | Self::Events => true,
            Self::Read | Self::Reaction => false,
        }
    }
}

/// Кому виден чат заявки: персонал, автор, участники.
fn sees_request_chat(
    identity: &Identity,
    requested_by_user_id: Option<i64>,
    participant_user_ids: &[i64],
) -> bool {
    matches!(identity.role, Role::Admin | Role::Manager)
        || identity
            .user_id
            .is_some_and(|u| requested_by_user_id == Some(u) || participant_user_ids.contains(&u))
}

impl WsEvent {
    /// Returns true if this event should be forwarded to `identity`.
    ///
    /// - `PrinterAlert` → Admin | Manager only (T-06-06-I).
    /// - `NewRequest` → Admin | Manager only (сотрудник не должен видеть чужие
    ///   новые заявки — только админ/менеджер обрабатывают входящие); по
    ///   `ad_register` только Admin (REQ-06).
    /// - `RequestStatusChanged` (D-WS-01) → Admin | Manager (видят все, как и
    ///   раньше) OR the employee who authored the request
    ///   (`identity.user_id == Some(requested_by_user_id)`) — split arm so the
    ///   author gets realtime status updates on their OWN request without
    ///   leaking other employees' request statuses (BOLA guard, T-11-03-I).
    /// - `NumberSpaceChanged` (Phase 40.2 Plan 05) → Admin | Manager only —
    ///   the same two roles that can ever open a "Вставка"/create popup that
    ///   consumes a numbering template; Employee never opens those popups.
    /// - `EntitiesChanged` (Phase 41.7, D-02) → Admin | Manager only — the
    ///   roles that can open the places/groups trees; no field inspection and
    ///   no author branching (do NOT model this on `RequestStatusChanged`).
    /// - `EmployeeScopeChanged` (Phase 41.6, D-19) → Employee only; no payload,
    ///   the client re-reads its own devices.
    /// - `LinkChanged` (Phase 44-16) → Admin only; no payload.
    /// - `AttachmentsChanged` (Phase 41.3) / `ChatMessage` (Phase 41.5, D-23) →
    ///   Admin | Manager, request author, or participant.
    /// - `ChatReadChanged` (Phase 41.5, D-19) → only the marker owner.
    /// - `AccessChanged` (Phase 55, D-02) → only the user it names.
    /// - `RequestRemoved` (Phase 55, D-03) → Admin | Manager, request author,
    ///   or participant; with `admin_only` (an `ad_register` request) only
    ///   Admin, author and participants included (REQ-06).
    /// - `AvatarChanged` / `AvatarPolicyChanged` (Phase 55.3) → все вошедшие.
    /// - `RequestChatChanged` (Phase 56) → персонал, автор, участники.
    /// - `RequestChatState` (Phase 56) → с `user_id` только он; без него как
    ///   `RequestChatChanged`, а `draft | mute | events` не видит никто.
    /// - `RequestChatTyping` (Phase 56) → как `RequestChatChanged`, кроме
    ///   самого пишущего.
    pub fn is_visible_to(&self, identity: &Identity) -> bool {
        match self {
            WsEvent::PrinterAlert { .. } => {
                matches!(identity.role, Role::Admin | Role::Manager)
            }
            WsEvent::NewRequest { request_type, .. } => {
                matches!(identity.role, Role::Admin | Role::Manager)
                    && !(request_type == "ad_register"
                        && trackly_core::auth::excludes_ad_register(&identity.role))
            }
            WsEvent::RequestStatusChanged {
                requested_by_user_id,
                participant_user_ids,
                ..
            } => {
                matches!(identity.role, Role::Admin | Role::Manager)
                    || identity.user_id == Some(*requested_by_user_id)
                    || identity
                        .user_id
                        .is_some_and(|u| participant_user_ids.contains(&u))
            }
            WsEvent::NumberSpaceChanged { .. } => {
                matches!(identity.role, Role::Admin | Role::Manager)
            }
            WsEvent::EntitiesChanged { .. } => {
                matches!(identity.role, Role::Admin | Role::Manager)
            }
            WsEvent::EmployeeScopeChanged {} => matches!(identity.role, Role::Employee),
            WsEvent::LinkChanged {} => matches!(identity.role, Role::Admin),
            WsEvent::AttachmentsChanged {
                requested_by_user_id,
                participant_user_ids,
                ..
            } => {
                matches!(identity.role, Role::Admin | Role::Manager)
                    || (requested_by_user_id.is_some() && identity.user_id == *requested_by_user_id)
                    || identity
                        .user_id
                        .is_some_and(|u| participant_user_ids.contains(&u))
            }
            WsEvent::ChatMessage {
                requested_by_user_id,
                participant_user_ids,
                ..
            } => {
                matches!(identity.role, Role::Admin | Role::Manager)
                    || (requested_by_user_id.is_some() && identity.user_id == *requested_by_user_id)
                    || identity
                        .user_id
                        .is_some_and(|u| participant_user_ids.contains(&u))
            }
            WsEvent::ChatReadChanged { user_id } => identity.user_id == Some(*user_id),
            WsEvent::AccessChanged { user_id } => identity.user_id == Some(*user_id),
            WsEvent::AvatarChanged { .. } | WsEvent::AvatarPolicyChanged {} => true,
            WsEvent::RequestChatChanged {
                requested_by_user_id,
                participant_user_ids,
                ..
            } => sees_request_chat(identity, *requested_by_user_id, participant_user_ids),
            // Личное проверяется первым: роль здесь ничего не даёт.
            WsEvent::RequestChatState {
                user_id: Some(owner),
                ..
            } => identity.user_id == Some(*owner),
            WsEvent::RequestChatState {
                user_id: None,
                scope,
                requested_by_user_id,
                participant_user_ids,
                ..
            } => {
                !scope.is_personal()
                    && sees_request_chat(identity, *requested_by_user_id, participant_user_ids)
            }
            WsEvent::RequestChatTyping {
                user_id,
                requested_by_user_id,
                participant_user_ids,
                ..
            } => {
                identity.user_id != Some(*user_id)
                    && sees_request_chat(identity, *requested_by_user_id, participant_user_ids)
            }
            WsEvent::RequestRemoved {
                admin_only: true, ..
            } if trackly_core::auth::excludes_ad_register(&identity.role) => false,
            WsEvent::RequestRemoved {
                requested_by_user_id,
                participant_user_ids,
                ..
            } => {
                matches!(identity.role, Role::Admin | Role::Manager)
                    || identity.user_id == Some(*requested_by_user_id)
                    || identity
                        .user_id
                        .is_some_and(|u| participant_user_ids.contains(&u))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(user_id: Option<i64>, role: Role) -> Identity {
        Identity { user_id, role }
    }

    #[test]
    fn request_status_changed_visible_to_author_employee() {
        let event = WsEvent::RequestStatusChanged {
            request_id: 1,
            new_status: "in_progress".to_string(),
            requested_by_user_id: 42,
            participant_user_ids: vec![],
        };
        assert!(event.is_visible_to(&identity(Some(42), Role::Employee)));
    }

    #[test]
    fn request_status_changed_not_visible_to_other_employee() {
        let event = WsEvent::RequestStatusChanged {
            request_id: 1,
            new_status: "in_progress".to_string(),
            requested_by_user_id: 42,
            participant_user_ids: vec![],
        };
        assert!(!event.is_visible_to(&identity(Some(7), Role::Employee)));
    }

    #[test]
    fn request_status_changed_visible_to_admin_and_manager() {
        let event = WsEvent::RequestStatusChanged {
            request_id: 1,
            new_status: "completed".to_string(),
            requested_by_user_id: 42,
            participant_user_ids: vec![],
        };
        assert!(event.is_visible_to(&identity(None, Role::Admin)));
        assert!(event.is_visible_to(&identity(Some(99), Role::Manager)));
    }

    #[test]
    fn request_status_changed_visible_to_participant_not_outsider() {
        let event = WsEvent::RequestStatusChanged {
            request_id: 1,
            new_status: "in_repair".to_string(),
            requested_by_user_id: 42,
            participant_user_ids: vec![8],
        };
        assert!(event.is_visible_to(&identity(Some(8), Role::Employee)));
        assert!(!event.is_visible_to(&identity(Some(7), Role::Employee)));
        assert!(!event.is_visible_to(&identity(None, Role::Employee)));
    }

    #[test]
    fn attachments_changed_visible_to_participant_not_outsider() {
        let event = WsEvent::AttachmentsChanged {
            parent_kind: "request".to_string(),
            parent_id: 5,
            requested_by_user_id: Some(42),
            participant_user_ids: vec![8],
        };
        assert!(event.is_visible_to(&identity(Some(8), Role::Employee)));
        assert!(!event.is_visible_to(&identity(Some(7), Role::Employee)));
    }

    #[test]
    fn old_json_without_participants_defaults_empty() {
        let v = serde_json::json!({"type":"request_status_changed","requestId":1,"newStatus":"x","requestedByUserId":2});
        let e: WsEvent = serde_json::from_value(v).unwrap();
        match e {
            WsEvent::RequestStatusChanged {
                participant_user_ids,
                ..
            } => assert!(participant_user_ids.is_empty()),
            _ => panic!(),
        }
    }

    #[test]
    fn new_request_still_admin_manager_only_after_split() {
        let event = WsEvent::NewRequest {
            request_id: 1,
            request_type: "free_form".to_string(),
            requester_name: "Иванов И.И.".to_string(),
        };
        assert!(!event.is_visible_to(&identity(Some(42), Role::Employee)));
        assert!(event.is_visible_to(&identity(None, Role::Admin)));
        assert!(event.is_visible_to(&identity(Some(99), Role::Manager)));
    }

    // GAP-12-04/A1: per-variant `rename_all = "camelCase"` must serialize
    // each variant's FIELDS in camelCase while the outer tag stays
    // snake_case. Without the per-variant attribute, fields previously
    // serialized as `request_id`/`new_status`/`requested_by_user_id`
    // (snake_case) and `EmployeeLayout.svelte`'s `event.newStatus` read as
    // `undefined`, always hitting the `default` branch of `statusToastText`.

    #[test]
    fn request_status_changed_serializes_camel_case_fields_snake_case_tag() {
        let event = WsEvent::RequestStatusChanged {
            request_id: 7,
            new_status: "completed".to_string(),
            requested_by_user_id: 3,
            participant_user_ids: vec![],
        };
        let value = serde_json::to_value(&event).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "type": "request_status_changed",
                "requestId": 7,
                "newStatus": "completed",
                "requestedByUserId": 3,
                "participantUserIds": []
            })
        );
    }

    #[test]
    fn attachments_changed_visibility() {
        let own = WsEvent::AttachmentsChanged {
            parent_kind: "request".to_string(),
            parent_id: 5,
            requested_by_user_id: Some(42),
            participant_user_ids: vec![],
        };
        assert!(own.is_visible_to(&identity(None, Role::Admin)));
        assert!(own.is_visible_to(&identity(Some(9), Role::Manager)));
        assert!(own.is_visible_to(&identity(Some(42), Role::Employee)));
        assert!(!own.is_visible_to(&identity(Some(7), Role::Employee)));
        let none = WsEvent::AttachmentsChanged {
            parent_kind: "device".to_string(),
            parent_id: 5,
            requested_by_user_id: None,
            participant_user_ids: vec![],
        };
        assert!(!none.is_visible_to(&identity(Some(42), Role::Employee)));
        assert!(!none.is_visible_to(&identity(None, Role::Employee)));
        assert!(none.is_visible_to(&identity(None, Role::Admin)));
    }

    #[test]
    fn chat_message_visibility() {
        let e = WsEvent::ChatMessage {
            request_id: 5,
            message_id: 9,
            actor_user_id: Some(8),
            actor_name: Some("Петров П.П.".to_string()),
            requested_by_user_id: Some(42),
            participant_user_ids: vec![8],
        };
        assert!(e.is_visible_to(&identity(None, Role::Admin)));
        assert!(e.is_visible_to(&identity(Some(9), Role::Manager)));
        assert!(e.is_visible_to(&identity(Some(42), Role::Employee)));
        assert!(e.is_visible_to(&identity(Some(8), Role::Employee)));
        assert!(!e.is_visible_to(&identity(Some(7), Role::Employee)));
        assert!(!e.is_visible_to(&identity(None, Role::Employee)));
    }

    #[test]
    fn chat_read_changed_visible_only_to_owner() {
        let e = WsEvent::ChatReadChanged { user_id: 42 };
        assert!(e.is_visible_to(&identity(Some(42), Role::Employee)));
        assert!(!e.is_visible_to(&identity(Some(1), Role::Admin)));
        assert!(!e.is_visible_to(&identity(None, Role::Admin)));
    }

    #[test]
    fn chat_events_serialize_camel_case() {
        let e = WsEvent::ChatMessage {
            request_id: 5,
            message_id: 9,
            actor_user_id: Some(8),
            actor_name: Some("Петров П.П.".to_string()),
            requested_by_user_id: Some(42),
            participant_user_ids: vec![8],
        };
        assert_eq!(
            serde_json::to_value(&e).unwrap(),
            serde_json::json!({
                "type": "chat_message",
                "requestId": 5,
                "messageId": 9,
                "actorUserId": 8,
                "actorName": "Петров П.П.",
                "requestedByUserId": 42,
                "participantUserIds": [8]
            })
        );
        assert_eq!(
            serde_json::to_value(WsEvent::ChatReadChanged { user_id: 3 }).unwrap(),
            serde_json::json!({"type": "chat_read_changed", "userId": 3})
        );
    }

    #[test]
    fn attachments_changed_serializes_camel_case() {
        let event = WsEvent::AttachmentsChanged {
            parent_kind: "request".to_string(),
            parent_id: 5,
            requested_by_user_id: Some(3),
            participant_user_ids: vec![],
        };
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            serde_json::json!({
                "type": "attachments_changed",
                "parentKind": "request",
                "parentId": 5,
                "requestedByUserId": 3,
                "participantUserIds": []
            })
        );
    }

    #[test]
    fn new_request_serializes_camel_case_fields_snake_case_tag() {
        let event = WsEvent::NewRequest {
            request_id: 1,
            request_type: "cartridge_replace".to_string(),
            requester_name: "Иванов И.И.".to_string(),
        };
        let value = serde_json::to_value(&event).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "type": "new_request",
                "requestId": 1,
                "requestType": "cartridge_replace",
                "requesterName": "Иванов И.И."
            })
        );
    }

    // NumberSpaceChanged (Phase 40.2 Plan 05, D-14) — visibility + serialization.

    #[test]
    fn number_space_changed_visible_to_admin_and_manager_only() {
        let event = WsEvent::NumberSpaceChanged {
            contexts: vec!["act_create".to_string()],
        };
        assert!(event.is_visible_to(&identity(None, Role::Admin)));
        assert!(event.is_visible_to(&identity(Some(99), Role::Manager)));
        assert!(!event.is_visible_to(&identity(Some(42), Role::Employee)));
    }

    #[test]
    fn number_space_changed_serializes_contexts_as_string_array() {
        let event = WsEvent::NumberSpaceChanged {
            contexts: vec!["act_create".to_string()],
        };
        let value = serde_json::to_value(&event).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "type": "number_space_changed",
                "contexts": ["act_create"]
            })
        );
    }

    // EntitiesChanged (Phase 41.7, D-01/D-02) — serialization + visibility.

    #[test]
    fn entities_changed_serializes_camel_case_fields_snake_case_tag() {
        let event = WsEvent::EntitiesChanged {
            place_ids: vec![1],
            device_ids: vec![],
            group_ids: vec![2],
        };
        let value = serde_json::to_value(&event).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "type": "entities_changed",
                "placeIds": [1],
                "deviceIds": [],
                "groupIds": [2]
            })
        );
        let back: WsEvent = serde_json::from_value(value).unwrap();
        match back {
            WsEvent::EntitiesChanged {
                place_ids,
                device_ids,
                group_ids,
            } => {
                assert_eq!(place_ids, vec![1]);
                assert!(device_ids.is_empty());
                assert_eq!(group_ids, vec![2]);
            }
            other => panic!("unexpected variant: {other:?}"),
        }
    }

    #[test]
    fn link_changed_wire_format_and_admin_only_visibility() {
        let event = WsEvent::LinkChanged {};
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            serde_json::json!({ "type": "link_changed" })
        );
        assert!(event.is_visible_to(&identity(Some(1), Role::Admin)));
        assert!(!event.is_visible_to(&identity(Some(2), Role::Manager)));
        assert!(!event.is_visible_to(&identity(Some(3), Role::Employee)));
    }

    #[test]
    fn entities_changed_visible_to_admin_manager_not_employee() {
        let event = WsEvent::EntitiesChanged {
            place_ids: vec![1],
            device_ids: vec![],
            group_ids: vec![],
        };
        assert!(event.is_visible_to(&identity(None, Role::Admin)));
        assert!(event.is_visible_to(&identity(Some(99), Role::Manager)));
        assert!(!event.is_visible_to(&identity(Some(42), Role::Employee)));
    }

    #[test]
    fn employee_scope_changed_visible_only_to_employee() {
        let event = WsEvent::EmployeeScopeChanged {};
        assert!(event.is_visible_to(&identity(Some(42), Role::Employee)));
        assert!(!event.is_visible_to(&identity(None, Role::Admin)));
        assert!(!event.is_visible_to(&identity(Some(99), Role::Manager)));
    }

    #[test]
    fn employee_scope_changed_wire_has_no_ids() {
        let json = serde_json::to_string(&WsEvent::EmployeeScopeChanged {}).unwrap();
        assert_eq!(json, r#"{"type":"employee_scope_changed"}"#);
    }

    #[test]
    fn printer_alert_serializes_camel_case_fields_snake_case_tag() {
        let event = WsEvent::PrinterAlert {
            printer_id: 5,
            printer_name: "Pantum BM5100ADN".to_string(),
            alert_type: "offline".to_string(),
        };
        let value = serde_json::to_value(&event).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "type": "printer_alert",
                "printerId": 5,
                "printerName": "Pantum BM5100ADN",
                "alertType": "offline"
            })
        );
    }

    // Фаза 56: чат заявки.

    const AUTHOR: i64 = 42;
    const PARTICIPANT: i64 = 8;

    fn chat_state(scope: RequestChatScope, user_id: Option<i64>) -> WsEvent {
        WsEvent::RequestChatState {
            request_id: 5,
            conversation_id: 11,
            scope,
            user_id,
            requested_by_user_id: Some(AUTHOR),
            participant_user_ids: vec![PARTICIPANT],
        }
    }

    fn chat_typing(user_id: i64) -> WsEvent {
        WsEvent::RequestChatTyping {
            request_id: 5,
            conversation_id: 11,
            user_id,
            user_name: "Петров П.П.".to_string(),
            state: TypingState::Typing,
            requested_by_user_id: Some(AUTHOR),
            participant_user_ids: vec![PARTICIPANT],
        }
    }

    fn chat_changed(requested_by_user_id: Option<i64>) -> WsEvent {
        WsEvent::RequestChatChanged {
            request_id: 5,
            conversation_id: 11,
            rev: 17,
            actor_user_id: Some(PARTICIPANT),
            requested_by_user_id,
            participant_user_ids: vec![PARTICIPANT],
        }
    }

    /// Порядок столбцов: Администратор, Менеджер, автор, участник,
    /// посторонний сотрудник, Администратор без id, сотрудник без id.
    fn seen_by(event: &WsEvent) -> [bool; 7] {
        [
            (Some(1), Role::Admin),
            (Some(9), Role::Manager),
            (Some(AUTHOR), Role::Employee),
            (Some(PARTICIPANT), Role::Employee),
            (Some(7), Role::Employee),
            (None, Role::Admin),
            (None, Role::Employee),
        ]
        .map(|(id, role)| event.is_visible_to(&identity(id, role)))
    }

    #[test]
    fn request_chat_visibility_table() {
        use RequestChatScope::*;
        const T: bool = true;
        const F: bool = false;
        let nobody = [F; 7];
        let everyone_with_access = [T, T, T, T, F, T, F];
        let rows = [
            (chat_changed(Some(AUTHOR)), everyone_with_access),
            // Автор заявки неизвестен: сотрудник без id автором не считается.
            (chat_changed(None), [T, T, F, T, F, T, F]),
            (chat_state(Read, None), everyone_with_access),
            (chat_state(Reaction, None), everyone_with_access),
            // Личное без владельца - ошибка публикации.
            (chat_state(Draft, None), nobody),
            (chat_state(Mute, None), nobody),
            (chat_state(Events, None), nobody),
            // Пишет посторонний для таблицы id: видят все с доступом.
            (chat_typing(100), everyone_with_access),
            // Самому пишущему событие не идёт, какая бы роль у него ни была.
            (chat_typing(1), [F, T, T, T, F, T, F]),
            (chat_typing(9), [T, F, T, T, F, T, F]),
            (chat_typing(AUTHOR), [T, T, F, T, F, T, F]),
            (chat_typing(PARTICIPANT), [T, T, T, F, F, T, F]),
        ];
        for (event, expected) in rows {
            assert_eq!(seen_by(&event), expected, "{event:?}");
        }
    }

    #[test]
    fn request_chat_personal_state_visible_only_to_owner() {
        use RequestChatScope::*;
        for scope in [Read, Reaction, Draft, Mute, Events] {
            // Владелец по очереди - каждый из первых пяти столбцов таблицы.
            for (i, owner) in [1, 9, AUTHOR, PARTICIPANT, 7].into_iter().enumerate() {
                let mut expected = [false; 7];
                expected[i] = true;
                let event = chat_state(scope, Some(owner));
                assert_eq!(seen_by(&event), expected, "{event:?}");
            }
        }
    }

    #[test]
    fn request_chat_events_serialize_without_message_text() {
        let changed = serde_json::to_value(chat_changed(Some(AUTHOR))).unwrap();
        assert_eq!(
            changed,
            serde_json::json!({
                "type": "request_chat_changed",
                "requestId": 5,
                "conversationId": 11,
                "rev": 17,
                "actorUserId": 8,
                "requestedByUserId": 42,
                "participantUserIds": [8]
            })
        );
        for key in ["text", "body"] {
            assert!(changed.get(key).is_none(), "{key}");
        }
        assert_eq!(
            serde_json::to_value(chat_typing(3)).unwrap(),
            serde_json::json!({
                "type": "request_chat_typing",
                "requestId": 5,
                "conversationId": 11,
                "userId": 3,
                "userName": "Петров П.П.",
                "state": "typing",
                "requestedByUserId": 42,
                "participantUserIds": [8]
            })
        );
        for (scope, name) in [
            (RequestChatScope::Read, "read"),
            (RequestChatScope::Reaction, "reaction"),
            (RequestChatScope::Draft, "draft"),
            (RequestChatScope::Mute, "mute"),
            (RequestChatScope::Events, "events"),
        ] {
            assert_eq!(
                serde_json::to_value(chat_state(scope, None)).unwrap(),
                serde_json::json!({
                    "type": "request_chat_state",
                    "requestId": 5,
                    "conversationId": 11,
                    "scope": name,
                    "userId": null,
                    "requestedByUserId": 42,
                    "participantUserIds": [8]
                })
            );
        }
    }

    // Фаза 55-11: сигналы об изменении доступа к заявкам.

    #[test]
    fn access_changed_visible_only_to_its_user() {
        let e = WsEvent::AccessChanged { user_id: 42 };
        assert!(e.is_visible_to(&identity(Some(42), Role::Employee)));
        assert!(e.is_visible_to(&identity(Some(42), Role::Manager)));
        assert!(!e.is_visible_to(&identity(Some(1), Role::Admin)));
        assert!(!e.is_visible_to(&identity(Some(2), Role::Manager)));
        assert!(!e.is_visible_to(&identity(Some(7), Role::Employee)));
        assert!(!e.is_visible_to(&identity(None, Role::Admin)));
        assert!(!e.is_visible_to(&identity(None, Role::Employee)));
    }

    #[test]
    fn request_removed_visible_to_staff_author_and_participant() {
        let e = WsEvent::RequestRemoved {
            request_id: 5,
            requested_by_user_id: 42,
            participant_user_ids: vec![8],
            admin_only: false,
        };
        assert!(e.is_visible_to(&identity(None, Role::Admin)));
        assert!(e.is_visible_to(&identity(Some(9), Role::Manager)));
        assert!(e.is_visible_to(&identity(Some(42), Role::Employee)));
        assert!(e.is_visible_to(&identity(Some(8), Role::Employee)));
        assert!(!e.is_visible_to(&identity(Some(7), Role::Employee)));
        assert!(!e.is_visible_to(&identity(None, Role::Employee)));
    }

    #[test]
    fn request_removed_admin_only_visible_to_admin_alone() {
        let e = WsEvent::RequestRemoved {
            request_id: 5,
            requested_by_user_id: 42,
            participant_user_ids: vec![8],
            admin_only: true,
        };
        assert!(e.is_visible_to(&identity(None, Role::Admin)));
        assert!(!e.is_visible_to(&identity(Some(9), Role::Manager)));
        assert!(!e.is_visible_to(&identity(Some(42), Role::Employee)));
        assert!(!e.is_visible_to(&identity(Some(8), Role::Employee)));
    }

    #[test]
    fn new_request_ad_register_visible_to_admin_alone() {
        let new_request = |request_type: &str| WsEvent::NewRequest {
            request_id: 1,
            request_type: request_type.to_string(),
            requester_name: "Иванов И.И.".to_string(),
        };
        let admin = identity(None, Role::Admin);
        let manager = identity(Some(9), Role::Manager);
        assert!(new_request("ad_register").is_visible_to(&admin));
        assert!(!new_request("ad_register").is_visible_to(&manager));
        assert!(new_request("free_form").is_visible_to(&admin));
        assert!(new_request("free_form").is_visible_to(&manager));
    }

    // Фаза 55.3: аватарки.

    #[test]
    fn avatar_events_visible_to_every_role() {
        let changed = WsEvent::AvatarChanged {
            user_id: 42,
            rev: 1,
            version: None,
        };
        for role in [Role::Admin, Role::Manager, Role::Employee] {
            let who = identity(Some(7), role);
            assert!(changed.is_visible_to(&who));
            assert!(WsEvent::AvatarPolicyChanged {}.is_visible_to(&who));
        }
    }

    #[test]
    fn avatar_events_serialize_camel_case_and_null_version() {
        let changed = |version: Option<&str>| {
            serde_json::to_value(WsEvent::AvatarChanged {
                user_id: 3,
                rev: 2,
                version: version.map(str::to_string),
            })
            .unwrap()
        };
        assert_eq!(
            changed(None),
            serde_json::json!({"type": "avatar_changed", "userId": 3, "rev": 2, "version": null})
        );
        assert_eq!(changed(Some("abc"))["version"], "abc");
        assert_eq!(
            serde_json::to_value(WsEvent::AvatarPolicyChanged {}).unwrap(),
            serde_json::json!({"type": "avatar_policy_changed"})
        );
    }

    #[test]
    fn access_events_serialize_camel_case() {
        assert_eq!(
            serde_json::to_value(WsEvent::AccessChanged { user_id: 3 }).unwrap(),
            serde_json::json!({"type": "access_changed", "userId": 3})
        );
        assert_eq!(
            serde_json::to_value(WsEvent::RequestRemoved {
                request_id: 5,
                requested_by_user_id: 42,
                participant_user_ids: vec![8],
                admin_only: true,
            })
            .unwrap(),
            serde_json::json!({
                "type": "request_removed",
                "requestId": 5,
                "requestedByUserId": 42,
                "participantUserIds": [8]
            })
        );
    }
}
