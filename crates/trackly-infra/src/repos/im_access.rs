//! Единый вычислитель доступа к беседе мессенджера (Phase 55, RCH-02).
//!
//! У диалога и комнаты доступ даёт строка `im_members`; у беседы заявки он на лету
//! вычисляется из родителя (D-01, D-02), и строка `im_members` не читается вовсе.
//! Объявления закрыты для всех (D-07). Ответ `None` означает «как нет»: каким
//! `entity` это назвать, решает вызывающий.

use rusqlite::{params, Connection, OptionalExtension};
use trackly_core::auth::Role;
use trackly_core::domain::chat::{can_post_status, request_chat_can_access, request_type_has_chat};
use trackly_core::domain::im::{can_post_in, ConversationKind};
use trackly_core::error::AppError;

use super::im_sqlite::{ImConversationRow, ImMemberRow};
use super::{SqliteImRepository, SqliteRepairRepository};
use crate::error_conversions::map_rusqlite;

/// Права пользователя на беседу.
#[derive(Debug, Clone)]
pub struct ConvAccess {
    pub conv: ImConversationRow,
    /// Dialog/Room: настоящая строка участника. Request: синтезированная из
    /// личного состояния `im_reader_state` - строки участника там нет.
    pub member: ImMemberRow,
    /// Можно ли писать сейчас. У беседы заявки это статус заявки
    /// ([`can_post_status`]): закрытая заявка запрещает не только новые сообщения,
    /// но и реакции, правку и удаление (допущение A2 фазы 55).
    pub can_write: bool,
}

/// Заявка-родитель, у которой есть переписка.
pub(super) struct RequestParent {
    pub(super) requested_by: Option<i64>,
    status: String,
    pub(super) participants: Vec<i64>,
}

/// `None` - заявки нет, она удалена или у её типа нет переписки (D-03).
pub(super) fn request_parent_on(
    conn: &Connection,
    request_id: Option<i64>,
) -> Result<Option<RequestParent>, AppError> {
    let Some(request_id) = request_id else {
        return Ok(None);
    };
    let row: Option<(Option<i64>, String, String)> = conn
        .query_row(
            "SELECT requested_by_user_id, request_type, status FROM requests \
             WHERE id = ?1 AND deleted_at_utc IS NULL",
            [request_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(map_rusqlite)?;
    let Some((requested_by, request_type, status)) = row else {
        return Ok(None);
    };
    if !request_type_has_chat(&request_type) {
        return Ok(None);
    }
    Ok(Some(RequestParent {
        requested_by,
        status,
        participants: SqliteRepairRepository.participant_user_ids(conn, request_id)?,
    }))
}

/// D-03: кто входит во «всех» - активный, не удалённый, не системный; роль не важна.
/// Единственный Rust-источник этого условия.
pub(super) const ELIGIBLE_SQL: &str = "is_active = 1 AND deleted_at_utc IS NULL AND is_system = 0";

/// Входит ли учётная запись во «всех» (D-03).
pub fn is_eligible_user_on(conn: &Connection, id: i64) -> Result<bool, AppError> {
    let n: i64 = conn
        .query_row(
            &format!("SELECT COUNT(*) FROM users WHERE id = ?1 AND {ELIGIBLE_SQL}"),
            [id],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)?;
    Ok(n > 0)
}

/// Все годные учётные записи по возрастанию id (D-03).
pub fn eligible_user_ids_on(conn: &Connection) -> Result<Vec<i64>, AppError> {
    let mut st = conn
        .prepare(&format!(
            "SELECT id FROM users WHERE {ELIGIBLE_SQL} ORDER BY id"
        ))
        .map_err(map_rusqlite)?;
    let rows = st.query_map([], |r| r.get(0)).map_err(map_rusqlite)?;
    rows.collect::<Result<Vec<i64>, _>>().map_err(map_rusqlite)
}

/// Число годных учётных записей (подпись «Для всех · N», Фаза 59).
pub fn eligible_user_count_on(conn: &Connection) -> Result<i64, AppError> {
    conn.query_row(
        &format!("SELECT COUNT(*) FROM users WHERE {ELIGIBLE_SQL}"),
        [],
        |r| r.get(0),
    )
    .map_err(map_rusqlite)
}

/// Комната «для всех»: доступ даёт только годность по `users`, строка `im_members` -
/// личное состояние (курсор, заглушение, роль Автора, выход). Вышедший
/// (`hidden_at_utc`) сохраняет доступ на чтение, но не пишет (D-05).
fn everyone_access_on(
    conn: &Connection,
    conv: ImConversationRow,
    user_id: i64,
) -> Result<Option<ConvAccess>, AppError> {
    if !is_eligible_user_on(conn, user_id)? {
        return Ok(None);
    }
    let member = match SqliteImRepository.member_row_on(conn, conv.id, user_id)? {
        // Окно не замораживается: история видна целиком всем годным.
        Some(row) => ImMemberRow {
            left_at_utc: None,
            left_seq: None,
            visible_from_seq: 0,
            ..row
        },
        None => ImMemberRow {
            role: "member".to_string(),
            left_at_utc: None,
            left_seq: None,
            visible_from_seq: 0,
            last_read_seq: conv.last_seq,
            muted: false,
            hidden_at_utc: None,
        },
    };
    let can_write = member.hidden_at_utc.is_none() && conv.archived_at_utc.is_none();
    Ok(Some(ConvAccess {
        conv,
        member,
        can_write,
    }))
}

/// Все годные, кроме вышедших.
fn everyone_recipients_on(conn: &Connection, conversation_id: i64) -> Result<Vec<i64>, AppError> {
    let mut st = conn
        .prepare(&format!(
            "SELECT id FROM users WHERE {ELIGIBLE_SQL} AND id NOT IN \
             (SELECT user_id FROM im_members WHERE conversation_id = ?1 \
              AND hidden_at_utc IS NOT NULL) ORDER BY id"
        ))
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map([conversation_id], |r| r.get(0))
        .map_err(map_rusqlite)?;
    rows.collect::<Result<Vec<i64>, _>>().map_err(map_rusqlite)
}

/// Роль действующей учётной записи из БД, а не из сессии (D-02).
pub fn active_role_on(conn: &Connection, user_id: i64) -> Result<Option<Role>, AppError> {
    let role: Option<String> = conn
        .query_row(
            "SELECT role FROM users WHERE id = ?1 AND is_active = 1 \
             AND deleted_at_utc IS NULL",
            [user_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite)?;
    role.as_deref().map(Role::from_str).transpose()
}

/// Курсор прочтения и заглушение беседы без членства.
fn reader_state_on(
    conn: &Connection,
    conversation_id: i64,
    user_id: i64,
) -> Result<(i64, bool), AppError> {
    let row: Option<(i64, i64)> = conn
        .query_row(
            "SELECT last_read_seq, muted FROM im_reader_state \
             WHERE conversation_id = ?1 AND user_id = ?2",
            params![conversation_id, user_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(map_rusqlite)?;
    Ok(row.map_or((0, false), |(seq, muted)| (seq, muted != 0)))
}

/// Право записи участника диалога или комнаты. Диалог с отключённым закрыт в обе
/// стороны: и собеседник, и сам пользователь.
fn member_can_write_on(
    conn: &Connection,
    conv: &ImConversationRow,
    member: &ImMemberRow,
    user_id: i64,
    is_dialog: bool,
) -> Result<bool, AppError> {
    let peer_active = !is_dialog
        || (active_role_on(conn, user_id)?.is_some()
            && SqliteImRepository
                .dialog_peer_on(conn, conv.id, user_id)?
                .is_none_or(|p| p.2));
    Ok(can_post_in(
        member.left_at_utc,
        conv.archived_at_utc,
        is_dialog,
        peer_active,
    ))
}

/// Доступ пользователя к беседе; `None` - для него беседы нет.
pub fn access_on(
    conn: &Connection,
    conversation_id: i64,
    user_id: i64,
) -> Result<Option<ConvAccess>, AppError> {
    let repo = SqliteImRepository;
    let Some(conv) = repo.conversation_row_on(conn, conversation_id)? else {
        return Ok(None);
    };
    let is_dialog = match conv.kind {
        ConversationKind::Dialog => true,
        ConversationKind::Room => false,
        ConversationKind::Request => return request_access_on(conn, conv, user_id),
        ConversationKind::Announcement => return Ok(None),
        ConversationKind::Everyone => return everyone_access_on(conn, conv, user_id),
    };
    let Some(member) = repo.member_row_on(conn, conversation_id, user_id)? else {
        return Ok(None);
    };
    let can_write = member_can_write_on(conn, &conv, &member, user_id, is_dialog)?;
    Ok(Some(ConvAccess {
        conv,
        member,
        can_write,
    }))
}

/// Заявка и роль пользователя из БД, если чат заявки ему открыт. Беседа не нужна:
/// до переноса переписки её ещё нет (Phase 56, D-26).
pub(super) fn request_parent_for_on(
    conn: &Connection,
    request_id: Option<i64>,
    user_id: i64,
) -> Result<Option<(RequestParent, Role)>, AppError> {
    let Some(parent) = request_parent_on(conn, request_id)? else {
        return Ok(None);
    };
    let Some(role) = active_role_on(conn, user_id)? else {
        return Ok(None);
    };
    let allowed = request_chat_can_access(
        &role,
        Some(user_id),
        parent.requested_by,
        &parent.participants,
    );
    Ok(allowed.then_some((parent, role)))
}

fn request_access_on(
    conn: &Connection,
    conv: ImConversationRow,
    user_id: i64,
) -> Result<Option<ConvAccess>, AppError> {
    let Some((parent, _)) = request_parent_for_on(conn, conv.request_id, user_id)? else {
        return Ok(None);
    };
    let (last_read_seq, muted) = reader_state_on(conn, conv.id, user_id)?;
    Ok(Some(ConvAccess {
        member: ImMemberRow {
            role: "member".to_string(),
            left_at_utc: None,
            left_seq: None,
            visible_from_seq: 0,
            last_read_seq,
            muted,
            hidden_at_utc: None,
        },
        can_write: can_post_status(&parent.status),
        conv,
    }))
}

/// Кому доставлять события беседы: те же правила, что у [`access_on`].
pub fn recipients_on(conn: &Connection, conversation_id: i64) -> Result<Vec<i64>, AppError> {
    let repo = SqliteImRepository;
    let Some(conv) = repo.conversation_row_on(conn, conversation_id)? else {
        return Ok(Vec::new());
    };
    match conv.kind {
        ConversationKind::Dialog | ConversationKind::Room => {
            repo.active_member_ids_on(conn, conversation_id)
        }
        ConversationKind::Request => request_recipients_on(conn, conv.request_id),
        ConversationKind::Announcement => Ok(Vec::new()),
        ConversationKind::Everyone => everyone_recipients_on(conn, conversation_id),
    }
}

/// Все действующие учётные записи с доступом к чату заявки, включая системную.
pub(super) fn request_recipients_on(
    conn: &Connection,
    request_id: Option<i64>,
) -> Result<Vec<i64>, AppError> {
    let Some(parent) = request_parent_on(conn, request_id)? else {
        return Ok(Vec::new());
    };
    let mut st = conn
        .prepare(
            "SELECT id, role FROM users WHERE is_active = 1 AND deleted_at_utc IS NULL \
             ORDER BY id",
        )
        .map_err(map_rusqlite)?;
    let users = st
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
    let mut out = Vec::new();
    for (id, role) in users {
        let role = Role::from_str(&role)?;
        if request_chat_can_access(&role, Some(id), parent.requested_by, &parent.participants) {
            out.push(id);
        }
    }
    Ok(out)
}

/// Беседа, доступная расследованию; `None` - нет такой или вид не модерируется.
pub fn moderated_conversation_on(
    conn: &Connection,
    conversation_id: i64,
) -> Result<Option<ImConversationRow>, AppError> {
    Ok(SqliteImRepository
        .conversation_row_on(conn, conversation_id)?
        .filter(|c| c.kind.is_moderated()))
}
