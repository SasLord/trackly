//! SQLite adapter for `RequestRepository` + tx-helper methods used by the
//! service layer to compose multi-step write paths inside a single transaction.
//!
//! All SQL is parameterised through `rusqlite::params![...]`. No user input is
//! ever concatenated into query strings — SQL injection is structurally impossible.

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use trackly_core::domain::chat::can_post_status;
use trackly_core::domain::printers::RequestTransitionOp;
use trackly_core::domain::requests::{
    Pagination, RequestCounts, RequestFilter, RequestNew, RequestRow,
};
use trackly_core::error::AppError;
use trackly_core::ports::requests::RequestRepository;

use crate::repos::repairs_sqlite::request_visibility_clause;
use crate::repos::request_chat::clear_drafts_on;

use crate::error_conversions::map_rusqlite;

/// SQLite-backed request repository adapter (zero-sized).
#[derive(Debug, Default, Clone)]
pub struct SqliteRequestRepository;

/// SELECT with the column order expected by `map_row_request`.
///
/// Joins:
///   - `users u` for display_name (requester_name).
///   - `devices d` for printer name (for cartridge_replace requests).
///   - `place_full_paths pfp` for the printer device's resolved place path
///     via `devices.place_id` (D-05, Phase 12; migrated onto the place tree
///     in Phase 39).
///   - `request_categories rc` for category display name (D-CAT-01, free_form requests).
///
/// `category_name` (idx 18) and `printer_place` (idx 19) are appended
/// LAST, in append order — never insert mid-list, it would shift every
/// subsequent `row.get(n)` in `map_row_request`.
const SELECT_REQUESTS: &str = "
    SELECT r.id, r.request_type, r.status,
           r.requested_by_user_id, r.assigned_to_user_id,
           r.printer_device_id, r.cartridge_model_id,
           r.category_id, r.completed_cartridge_id,
           r.description, r.resolution_notes,
           u.full_name AS requester_name,
           d.name AS printer_name,
           r.created_at_utc, r.updated_at_utc, r.deleted_at_utc, r.version,
           r.ad_subtype,
           rc.name AS category_name,
           pfp.full_path AS printer_place
      FROM requests r
      LEFT JOIN users u ON u.id = r.requested_by_user_id
      LEFT JOIN devices d ON d.id = r.printer_device_id
      LEFT JOIN place_full_paths pfp ON pfp.place_id = d.place_id
      LEFT JOIN request_categories rc ON rc.id = r.category_id
";
// Note: users table uses `full_name` column (V002), not `display_name`.
// The SELECT alias `requester_name` maps to `RequestRow.requester_name`.

/// Maps a `SELECT_REQUESTS` row into `RequestRow`.
fn map_row_request(row: &rusqlite::Row<'_>) -> rusqlite::Result<RequestRow> {
    Ok(RequestRow {
        id: row.get(0)?,
        request_type: row.get(1)?,
        status: row.get(2)?,
        requested_by_user_id: row.get(3)?,
        assigned_to_user_id: row.get(4)?,
        printer_device_id: row.get(5)?,
        cartridge_model_id: row.get(6)?,
        category_id: row.get(7)?,
        completed_cartridge_id: row.get(8)?,
        description: row.get(9)?,
        resolution_notes: row.get(10)?,
        requester_name: row.get(11)?,
        printer_name: row.get(12)?,
        created_at_utc: row.get(13)?,
        updated_at_utc: row.get(14)?,
        deleted_at_utc: row.get(15)?,
        version: row.get(16)?,
        ad_subtype: row.get(17)?,
        category_name: row.get(18)?,
        printer_place: row.get(19)?,
    })
}

/// REQ-06 / T-09-11: canonical bare predicate — non-admin callers never see
/// `ad_register` rows. `alias`: the column-alias prefix in scope at the call
/// site's FROM clause ("r." for list()'s joined query and
/// dashboard_service's aliased `FROM requests r`, "" for counts()'s
/// unaliased `FROM requests`).
pub fn ad_register_predicate(alias: &str) -> String {
    format!("{alias}request_type != 'ad_register'")
}

/// Wraps the bare predicate in the "(?N = 0 OR ...)" conditional form used by
/// list()/counts(). `placeholder`: the positional SQL parameter (e.g. "?5")
/// already bound to the caller's exclude_ad_register_i64 flag at that call
/// site — this function does not manage or renumber parameters, callers own
/// their own placeholder numbering.
pub fn ad_register_exclude_clause(alias: &str, placeholder: &str) -> String {
    format!("({placeholder} = 0 OR {})", ad_register_predicate(alias))
}

impl SqliteRequestRepository {
    // -----------------------------------------------------------------------
    // Tx-helpers (NOT in trait — orchestrated by RequestService)
    // -----------------------------------------------------------------------

    /// INSERT a new request row inside a transaction.
    /// Returns the new request `id`.
    pub fn insert_in_tx(
        &self,
        tx: &Transaction<'_>,
        new: &RequestNew,
        now_utc: i64,
    ) -> Result<i64, AppError> {
        tx.execute(
            "INSERT INTO requests \
             (request_type, status, requested_by_user_id, printer_device_id, \
              cartridge_model_id, category_id, description, ad_subtype, \
              created_at_utc, updated_at_utc, version) \
             VALUES (?1, 'open', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, 1)",
            params![
                new.request_type,
                new.requested_by_user_id,
                new.printer_device_id,
                new.cartridge_model_id,
                new.category_id,
                new.description,
                new.ad_subtype,
                now_utc,
            ],
        )
        .map_err(map_rusqlite)?;
        Ok(tx.last_insert_rowid())
    }

    /// D-11: заявка автора по клиентскому id (повтор создания).
    pub fn find_by_client_request_id_on(
        &self,
        conn: &Connection,
        requested_by_user_id: i64,
        client_request_id: &str,
    ) -> Result<Option<i64>, AppError> {
        conn.query_row(
            "SELECT id FROM requests WHERE requested_by_user_id = ?1 AND client_request_id = ?2",
            params![requested_by_user_id, client_request_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite)
    }

    /// D-11: проставляет клиентский id только что вставленной заявке (та же
    /// транзакция). Конфликт UNIQUE приходит как `AppError::Conflict`.
    pub fn set_client_request_id_on(
        &self,
        conn: &Connection,
        request_id: i64,
        client_request_id: &str,
    ) -> Result<(), AppError> {
        conn.execute(
            "UPDATE requests SET client_request_id = ?2 WHERE id = ?1",
            params![request_id, client_request_id],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    }

    /// Apply a lifecycle transition inside a transaction.
    ///
    /// Steps:
    ///   1. Fetch current row for optimistic lock + status validation.
    ///   2. Validate the op is allowed from the current status (domain rule).
    ///   3. UPDATE requests (status, resolution_notes, assigned_to, version).
    ///   4. Заявка закрылась - стереть черновики её чата (D-20).
    ///
    /// Возвращает тех, чьи черновики стёрты: им нужен сигнал после коммита.
    #[allow(clippy::too_many_arguments)]
    pub fn transition_in_tx(
        &self,
        tx: &Transaction<'_>,
        request_id: i64,
        version: i64,
        op: &RequestTransitionOp,
        assigned_to: Option<i64>,
        linked_cartridge_id: Option<i64>,
        now_utc: i64,
    ) -> Result<Vec<i64>, AppError> {
        // Fetch current row to check optimistic lock + current status.
        let current = self.fetch_in_tx(tx, request_id)?;

        // Optimistic lock check.
        if current.version != version {
            return Err(AppError::OptimisticLockMismatch {
                entity: "request",
                id: request_id,
                expected: version,
                actual: current.version,
            });
        }

        // Domain rule: validate transition from current status.
        op.validate_from_status(&current.status)?;

        let new_status = op.target_status();
        let notes = match op {
            RequestTransitionOp::Reject { notes } => notes.as_deref(),
            RequestTransitionOp::Complete { notes, .. } => notes.as_deref(),
            RequestTransitionOp::Accept | RequestTransitionOp::Cancel => None,
        };

        let affected = tx
            .execute(
                "UPDATE requests \
                 SET status = ?1, resolution_notes = COALESCE(?2, resolution_notes), \
                     assigned_to_user_id = COALESCE(?3, assigned_to_user_id), \
                     completed_cartridge_id = COALESCE(?4, completed_cartridge_id), \
                     updated_at_utc = ?5, version = version + 1 \
                 WHERE id = ?6 AND version = ?7 AND deleted_at_utc IS NULL",
                params![
                    new_status,
                    notes,
                    assigned_to,
                    linked_cartridge_id,
                    now_utc,
                    request_id,
                    version,
                ],
            )
            .map_err(map_rusqlite)?;

        if affected == 0 {
            // WR-06: do NOT collapse every zero-row outcome into `NotFound` —
            // the UI special-cases `OptimisticLockMismatch` as "reload and
            // retry" but renders `NotFound` as "request gone", so misclassifying
            // a version conflict here misleads the operator. The early
            // `current.version != version` check above already returns
            // `OptimisticLockMismatch` for the common stale-version case, so in
            // single-writer mode this branch is normally unreachable; we still
            // disambiguate defensively (mirroring `request_service::delete()`):
            // re-read the row and report `NotFound` only when it is truly absent
            // (or soft-deleted), `OptimisticLockMismatch` when it exists but its
            // version has moved past the expected one.
            let actual: Option<i64> = tx
                .query_row(
                    "SELECT version FROM requests \
                     WHERE id = ?1 AND deleted_at_utc IS NULL",
                    params![request_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(map_rusqlite)?;
            return match actual {
                None => Err(AppError::NotFound {
                    entity: "request",
                    id: request_id,
                }),
                Some(actual) => Err(AppError::OptimisticLockMismatch {
                    entity: "request",
                    id: request_id,
                    expected: version,
                    actual,
                }),
            };
        }

        if can_post_status(new_status) {
            return Ok(Vec::new());
        }
        clear_drafts_on(tx, request_id)
    }

    /// Fetch a request row inside an open transaction.
    pub fn fetch_in_tx(&self, tx: &Transaction<'_>, id: i64) -> Result<RequestRow, AppError> {
        tx.query_row(
            &format!("{SELECT_REQUESTS} WHERE r.id = ?1 AND r.deleted_at_utc IS NULL"),
            params![id],
            map_row_request,
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AppError::NotFound {
                entity: "request",
                id,
            },
            other => map_rusqlite(other),
        })
    }
}

// ---------------------------------------------------------------------------
// RequestRepository trait impl
// ---------------------------------------------------------------------------

impl RequestRepository for SqliteRequestRepository {
    type Conn = Connection;

    fn get(&self, conn: &Self::Conn, id: i64) -> Result<RequestRow, AppError> {
        conn.query_row(
            &format!("{SELECT_REQUESTS} WHERE r.id = ?1 AND r.deleted_at_utc IS NULL"),
            params![id],
            map_row_request,
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AppError::NotFound {
                entity: "request",
                id,
            },
            other => map_rusqlite(other),
        })
    }

    fn list(
        &self,
        conn: &Self::Conn,
        filter: &RequestFilter,
        page: &Pagination,
        exclude_ad_register: bool,
    ) -> Result<(Vec<RequestRow>, u64), AppError> {
        let limit = page.limit.min(200) as i64;
        let offset = page.offset as i64;
        // REQ-06 / T-09-11: non-admin callers never see ad_register rows —
        // enforced here at the SQL level, not row-hidden client-side.
        let exclude_ad_register_i64: i64 = if exclude_ad_register { 1 } else { 0 };
        let ad_register_clause = ad_register_exclude_clause("r.", "?5");
        // D-20: «видимо пользователю» = автор или присоединившийся участник.
        let visibility_clause = request_visibility_clause("?4");

        let total: i64 = conn
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM requests r \
                 WHERE r.deleted_at_utc IS NULL \
                   AND (?1 IS NULL OR r.status = ?1) \
                   AND (?2 IS NULL OR r.request_type = ?2) \
                   AND (?3 IS NULL OR r.assigned_to_user_id = ?3) \
                   AND (?4 IS NULL OR {visibility_clause}) \
                   AND {ad_register_clause}"
                ),
                params![
                    filter.status.as_deref(),
                    filter.request_type.as_deref(),
                    filter.assigned_to_user_id,
                    filter.requested_by_user_id,
                    exclude_ad_register_i64,
                ],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;

        let mut stmt = conn
            .prepare(&format!(
                "{SELECT_REQUESTS} \
                 WHERE r.deleted_at_utc IS NULL \
                   AND (?1 IS NULL OR r.status = ?1) \
                   AND (?2 IS NULL OR r.request_type = ?2) \
                   AND (?3 IS NULL OR r.assigned_to_user_id = ?3) \
                   AND (?4 IS NULL OR {visibility_clause}) \
                   AND {ad_register_clause} \
                 ORDER BY r.created_at_utc DESC, r.id DESC \
                 LIMIT ?6 OFFSET ?7"
            ))
            .map_err(map_rusqlite)?;

        let rows = stmt
            .query_map(
                params![
                    filter.status.as_deref(),
                    filter.request_type.as_deref(),
                    filter.assigned_to_user_id,
                    filter.requested_by_user_id,
                    exclude_ad_register_i64,
                    limit,
                    offset,
                ],
                map_row_request,
            )
            .map_err(map_rusqlite)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_rusqlite)?);
        }
        Ok((out, total as u64))
    }

    fn counts(
        &self,
        conn: &Self::Conn,
        requested_by_user_id: Option<i64>,
        exclude_ad_register: bool,
    ) -> Result<RequestCounts, AppError> {
        // REQ-06: non-admin callers never see ad_register rows in counts,
        // mirroring the exclusion already enforced in list().
        let exclude_ad_register_i64: i64 = if exclude_ad_register { 1 } else { 0 };
        let ad_register_clause = ad_register_exclude_clause("r.", "?2");
        let visibility_clause = request_visibility_clause("?1");

        let all: i64 = conn
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM requests r \
                 WHERE r.deleted_at_utc IS NULL \
                   AND (?1 IS NULL OR {visibility_clause}) \
                   AND {ad_register_clause}"
                ),
                params![requested_by_user_id, exclude_ad_register_i64],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;

        let open: i64 = conn
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM requests r \
                 WHERE r.status = 'open' AND r.deleted_at_utc IS NULL \
                   AND (?1 IS NULL OR {visibility_clause}) \
                   AND {ad_register_clause}"
                ),
                params![requested_by_user_id, exclude_ad_register_i64],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;

        let in_progress: i64 = conn
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM requests r \
                 WHERE r.status = 'in_progress' AND r.deleted_at_utc IS NULL \
                   AND (?1 IS NULL OR {visibility_clause}) \
                   AND {ad_register_clause}"
                ),
                params![requested_by_user_id, exclude_ad_register_i64],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;

        let in_repair: i64 = conn
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM requests r \
                 WHERE r.status = 'in_repair' AND r.deleted_at_utc IS NULL \
                   AND (?1 IS NULL OR {visibility_clause}) \
                   AND {ad_register_clause}"
                ),
                params![requested_by_user_id, exclude_ad_register_i64],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;

        let completed: i64 = conn
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM requests r \
                 WHERE r.status = 'completed' AND r.deleted_at_utc IS NULL \
                   AND (?1 IS NULL OR {visibility_clause}) \
                   AND {ad_register_clause}"
                ),
                params![requested_by_user_id, exclude_ad_register_i64],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;

        let rejected: i64 = conn
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM requests r \
                 WHERE r.status = 'rejected' AND r.deleted_at_utc IS NULL \
                   AND (?1 IS NULL OR {visibility_clause}) \
                   AND {ad_register_clause}"
                ),
                params![requested_by_user_id, exclude_ad_register_i64],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;

        let cancelled: i64 = conn
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM requests r \
                 WHERE r.status = 'cancelled' AND r.deleted_at_utc IS NULL \
                   AND (?1 IS NULL OR {visibility_clause}) \
                   AND {ad_register_clause}"
                ),
                params![requested_by_user_id, exclude_ad_register_i64],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;

        Ok(RequestCounts {
            all,
            open,
            in_progress,
            in_repair,
            completed,
            rejected,
            cancelled,
        })
    }
}

/// One row of request history — audit_log joined with the actor's name.
///
/// `actor_name` comes from a LEFT JOIN on `users` so a deleted/system actor
/// yields `None` rather than failing the query. `notes` is carried in
/// `payload_json` (e.g. `{"notes": "..."}`) for reject/complete transitions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestHistoryRow {
    pub id: i64,
    pub action: String,
    pub actor_name: Option<String>,
    pub payload_json: Option<String>,
    pub created_at_utc: i64,
}

impl SqliteRequestRepository {
    /// Request history from audit_log (REQ-07).
    ///
    /// Returns audit entries for `entity_type = 'request'` and the given
    /// `request_id`, excluding trivial read-ops, ordered newest-first.
    /// Joins `users` to surface the actor's display name.
    pub fn get_history(
        &self,
        conn: &Connection,
        request_id: i64,
    ) -> Result<Vec<RequestHistoryRow>, AppError> {
        let mut stmt = conn
            .prepare(
                "SELECT a.id, a.action, u.full_name, a.payload_json, a.created_at_utc \
                   FROM audit_log a \
                   LEFT JOIN users u ON u.id = a.user_id \
                  WHERE a.entity_type = 'request' \
                    AND a.entity_id = ?1 \
                    AND a.action NOT IN ('list', 'get') \
                  ORDER BY a.created_at_utc DESC, a.id DESC",
            )
            .map_err(map_rusqlite)?;

        let rows = stmt
            .query_map(params![request_id], |r| {
                Ok(RequestHistoryRow {
                    id: r.get(0)?,
                    action: r.get(1)?,
                    actor_name: r.get(2)?,
                    payload_json: r.get(3)?,
                    created_at_utc: r.get(4)?,
                })
            })
            .map_err(map_rusqlite)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_rusqlite)?);
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::migrations;
    use crate::db::pragmas::apply_writer_pragmas;
    use tempfile::TempDir;

    fn fresh_conn() -> (Connection, TempDir) {
        let dir = TempDir::new().expect("tempdir");
        let path = dir.path().join("request-repo-test.db");
        let mut conn = Connection::open(&path).expect("open");
        apply_writer_pragmas(&conn).expect("writer pragmas");
        migrations::run(&mut conn).expect("migrations");
        (conn, dir)
    }

    /// Seed a user row, return its id.
    fn seed_user(conn: &mut Connection, full_name: &str) -> i64 {
        let now = 1_700_000_000_i64;
        conn.execute(
            "INSERT INTO users (login, full_name, password_hash, role, created_at_utc, updated_at_utc, version) \
             VALUES (?1, ?2, 'hash', 'employee', ?3, ?3, 1)",
            params![format!("u{}", conn.last_insert_rowid() + 1), full_name, now],
        )
        .expect("insert user");
        conn.last_insert_rowid()
    }

    #[test]
    fn test_request_repo_create() {
        let (mut conn, _g) = fresh_conn();
        let user_id = seed_user(&mut conn, "Иванов Иван");
        let repo = SqliteRequestRepository;
        let now = 1_700_000_000_i64;

        let new = RequestNew {
            request_type: "free_form".to_string(),
            requested_by_user_id: user_id,
            printer_device_id: None,
            cartridge_model_id: None,
            category_id: None,
            description: Some("Нужна помощь".to_string()),
            ad_subtype: None,
        };

        let request_id = {
            let tx = conn.transaction().expect("tx");
            let id = repo.insert_in_tx(&tx, &new, now).expect("insert");
            tx.commit().expect("commit");
            id
        };

        let row = repo.get(&conn, request_id).expect("get");
        assert_eq!(row.request_type, "free_form");
        assert_eq!(row.status, "open");
        assert_eq!(row.requested_by_user_id, user_id);
        assert_eq!(row.description.as_deref(), Some("Нужна помощь"));
        // D-CAT-01: no category set → category_name is None.
        assert_eq!(row.category_name, None);

        // D-CAT-01: a request seeded with category_id = Some(3) ("Программное
        // обеспечение", V024 seed order) must read back with the joined name.
        let with_category = RequestNew {
            request_type: "free_form".to_string(),
            requested_by_user_id: user_id,
            printer_device_id: None,
            cartridge_model_id: None,
            category_id: Some(3),
            description: Some("Нужно ПО".to_string()),
            ad_subtype: None,
        };
        let with_category_id = {
            let tx = conn.transaction().expect("tx");
            let id = repo.insert_in_tx(&tx, &with_category, now).expect("insert");
            tx.commit().expect("commit");
            id
        };
        let category_row = repo.get(&conn, with_category_id).expect("get");
        assert_eq!(
            category_row.category_name,
            Some("Программное обеспечение".to_string())
        );

        // list returns both rows
        let (rows, total) = repo
            .list(
                &conn,
                &RequestFilter::default(),
                &Pagination::default(),
                false,
            )
            .expect("list");
        assert_eq!(total, 2);
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().any(|r| r.id == request_id));
        assert!(rows.iter().any(|r| r.id == with_category_id));
    }

    /// D-CAT-01: the categories-list query must expose `{ id, name }`, not a
    /// bare list of names — every row must carry a nonzero id and a non-empty
    /// name (V024 seeds 4 RU category names).
    #[test]
    fn test_request_categories_list_has_id_and_name() {
        let (conn, _g) = fresh_conn();
        let mut stmt = conn
            .prepare("SELECT id, name FROM request_categories ORDER BY name")
            .expect("prepare");
        let rows: Vec<(i64, String)> = stmt
            .query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .expect("query")
            .filter_map(|r| r.ok())
            .collect();

        assert!(!rows.is_empty(), "request_categories must be seeded");
        for (id, name) in &rows {
            assert!(*id > 0, "category id must be nonzero, got {id}");
            assert!(!name.is_empty(), "category name must not be empty");
        }
    }

    #[test]
    fn test_request_transition_lifecycle() {
        let (mut conn, _g) = fresh_conn();
        let user_id = seed_user(&mut conn, "Петров Пётр");
        let repo = SqliteRequestRepository;
        let now = 1_700_000_000_i64;

        let new = RequestNew {
            request_type: "free_form".to_string(),
            requested_by_user_id: user_id,
            printer_device_id: None,
            cartridge_model_id: None,
            category_id: None,
            description: None,
            ad_subtype: None,
        };

        let request_id = {
            let tx = conn.transaction().expect("tx");
            let id = repo.insert_in_tx(&tx, &new, now).expect("insert");
            tx.commit().expect("commit");
            id
        };

        // Accept: open → in_progress
        {
            let tx = conn.transaction().expect("tx");
            repo.transition_in_tx(
                &tx,
                request_id,
                1,
                &RequestTransitionOp::Accept,
                None,
                None,
                now + 1,
            )
            .expect("accept");
            tx.commit().expect("commit");
        }

        let row = repo.get(&conn, request_id).expect("get after accept");
        assert_eq!(row.status, "in_progress");

        // Complete from in_progress (version=2 after accept)
        {
            let tx = conn.transaction().expect("tx");
            repo.transition_in_tx(
                &tx,
                request_id,
                2, // version after accept
                &RequestTransitionOp::Complete {
                    notes: None,
                    linked_cartridge_id: None,
                },
                None,
                None,
                now + 2,
            )
            .expect("complete from in_progress should succeed");
            tx.commit().expect("commit complete");
        }

        let row2 = repo.get(&conn, request_id).expect("get after complete");
        assert_eq!(row2.status, "completed");
    }

    /// WR-06 regression: a transition with a stale `version` must surface as
    /// `OptimisticLockMismatch` (UI: "reload and retry"), never as `NotFound`
    /// (UI: "request gone"). Guards both the early version-check and the
    /// disambiguated `affected == 0` branch — the two paths must agree that a
    /// version conflict on an existing row is a lock mismatch.
    #[test]
    fn test_request_transition_stale_version_is_optimistic_lock_mismatch() {
        let (mut conn, _g) = fresh_conn();
        let user_id = seed_user(&mut conn, "Волков");
        let repo = SqliteRequestRepository;
        let now = 1_700_000_000_i64;

        let new = RequestNew {
            request_type: "free_form".to_string(),
            requested_by_user_id: user_id,
            printer_device_id: None,
            cartridge_model_id: None,
            category_id: None,
            description: None,
            ad_subtype: None,
        };

        let request_id = {
            let tx = conn.transaction().expect("tx");
            let id = repo.insert_in_tx(&tx, &new, now).expect("insert");
            tx.commit().expect("commit");
            id
        };

        // Row is at version 1; pass a stale version 99.
        let tx = conn.transaction().expect("tx");
        let err = repo
            .transition_in_tx(
                &tx,
                request_id,
                99,
                &RequestTransitionOp::Accept,
                None,
                None,
                now + 1,
            )
            .expect_err("stale version must fail");
        assert!(
            matches!(
                err,
                AppError::OptimisticLockMismatch {
                    actual: 1,
                    expected: 99,
                    ..
                }
            ),
            "expected OptimisticLockMismatch (not NotFound), got: {err:?}"
        );
    }

    #[test]
    fn test_request_wrong_transition_returns_validation_error() {
        let (mut conn, _g) = fresh_conn();
        let user_id = seed_user(&mut conn, "Сидоров");
        let repo = SqliteRequestRepository;
        let now = 1_700_000_000_i64;

        let new = RequestNew {
            request_type: "free_form".to_string(),
            requested_by_user_id: user_id,
            printer_device_id: None,
            cartridge_model_id: None,
            category_id: None,
            description: None,
            ad_subtype: None,
        };

        let request_id = {
            let tx = conn.transaction().expect("tx");
            let id = repo.insert_in_tx(&tx, &new, now).expect("insert");
            tx.commit().expect("commit");
            id
        };

        // Try Complete from open → should be AppError::Validation
        let tx = conn.transaction().expect("tx");
        let err = repo
            .transition_in_tx(
                &tx,
                request_id,
                1,
                &RequestTransitionOp::Complete {
                    notes: None,
                    linked_cartridge_id: None,
                },
                None,
                None,
                now + 1,
            )
            .expect_err("complete from open should fail");
        assert!(
            matches!(err, AppError::Validation { .. }),
            "expected Validation error, got: {err:?}"
        );
    }

    #[test]
    fn test_request_get_history_returns_create_entry() {
        let (mut conn, _g) = fresh_conn();
        let user_id = seed_user(&mut conn, "Козлов");
        let repo = SqliteRequestRepository;
        let now = 1_700_000_000_i64;

        let new = RequestNew {
            request_type: "free_form".to_string(),
            requested_by_user_id: user_id,
            printer_device_id: None,
            cartridge_model_id: None,
            category_id: None,
            description: Some("Тест истории".to_string()),
            ad_subtype: None,
        };

        let request_id = {
            let tx = conn.transaction().expect("tx");
            let id = repo.insert_in_tx(&tx, &new, now).expect("insert");
            // Manually insert an audit log entry (mirrors RequestService::create).
            tx.execute(
                "INSERT INTO audit_log \
                 (entity_type, entity_id, action, user_id, before_json, after_json, \
                  payload_json, created_at_utc) \
                 VALUES ('request', ?1, 'create', ?2, NULL, NULL, NULL, ?3)",
                params![id, user_id, now],
            )
            .expect("audit insert");
            tx.commit().expect("commit");
            id
        };

        let history = repo.get_history(&conn, request_id).expect("get_history");
        assert!(!history.is_empty(), "history should have ≥1 entry");
        assert_eq!(history[0].action, "create");
        // LEFT JOIN users surfaces the actor's display name (REQ-07).
        assert_eq!(history[0].actor_name.as_deref(), Some("Козлов"));
        assert_eq!(history[0].created_at_utc, now);
        // create rows carry no notes payload.
        assert!(history[0].payload_json.is_none());
    }

    #[test]
    fn test_request_get_history_carries_notes_payload() {
        let (mut conn, _g) = fresh_conn();
        let user_id = seed_user(&mut conn, "Орлова");
        let repo = SqliteRequestRepository;
        let now = 1_700_000_000_i64;

        let new = RequestNew {
            request_type: "free_form".to_string(),
            requested_by_user_id: user_id,
            printer_device_id: None,
            cartridge_model_id: None,
            category_id: None,
            description: Some("Тест notes".to_string()),
            ad_subtype: None,
        };

        let request_id = {
            let tx = conn.transaction().expect("tx");
            let id = repo.insert_in_tx(&tx, &new, now).expect("insert");
            // Reject transition stores its reason in payload_json (mirrors
            // RequestService::transition) so History can show it (REQ-07).
            tx.execute(
                "INSERT INTO audit_log \
                 (entity_type, entity_id, action, user_id, before_json, after_json, \
                  payload_json, created_at_utc) \
                 VALUES ('request', ?1, 'reject', ?2, NULL, NULL, ?3, ?4)",
                params![id, user_id, r#"{"notes":"нет картриджа"}"#, now + 10],
            )
            .expect("audit insert");
            tx.commit().expect("commit");
            id
        };

        let history = repo.get_history(&conn, request_id).expect("get_history");
        // Newest-first: reject row is first.
        assert_eq!(history[0].action, "reject");
        assert_eq!(
            history[0].payload_json.as_deref(),
            Some(r#"{"notes":"нет картриджа"}"#)
        );
    }
}
