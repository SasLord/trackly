//! Single owner of the two access signals of requests (Phase 55, D-02/D-03):
//! `WsEvent::AccessChanged` and `WsEvent::RequestRemoved`. No other place in
//! `src` constructs these variants.
//!
//! Contract for callers: send ONLY after the writer closure's `.await?` and
//! OUTSIDE the closure, so a rolled-back mutation sends nothing. The gate
//! `tests/request_access_signal_gate.rs` holds the inventory of mutations.

use tokio::sync::broadcast::Sender;

use crate::dto::printer::WsEvent;

/// Role, activity or deletion state of `user_id` changed. Best-effort: a
/// channel without subscribers is not an error.
pub(crate) fn send_access_changed(ws_tx: &Sender<WsEvent>, user_id: i64) {
    let _ = ws_tx.send(WsEvent::AccessChanged { user_id });
}

/// The request was soft-deleted. Best-effort, as above. `admin_only` is set
/// for an `ad_register` request (REQ-06).
pub(crate) fn send_request_removed(
    ws_tx: &Sender<WsEvent>,
    request_id: i64,
    requested_by_user_id: i64,
    participant_user_ids: Vec<i64>,
    admin_only: bool,
) {
    let _ = ws_tx.send(WsEvent::RequestRemoved {
        request_id,
        requested_by_user_id,
        participant_user_ids,
        admin_only,
    });
}
