//! Композитные операции над составом, ролями и архивом комнат мессенджера
//! (Phase 47, D-02..D-15).
//!
//! Все функции — над `&Connection` (транзакцией управляет вызывающий: `&tx`
//! приводится к `&Connection`). Здесь НЕТ публикации сигналов: возвращается
//! [`ImEffect`], публикует вызывающий сервис после коммита. Один кодовый путь
//! для `ImService`, каскада отключения в `AuthService` и `RequestService`.

use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension};
use trackly_core::domain::attachments::ParentKind;
use trackly_core::domain::im::{
    dialog_key, normalize_room_title, pick_successor, preview_text, system_body_json, system_text,
    ConversationKind, ImSystemEvent, ADD_MEMBERS_MAX_PER_OP, REACTIONS_PER_USER_MAX,
};
use trackly_core::domain::im_doc::has_table;
use trackly_core::error::AppError;

use super::attachments_sqlite::AttachmentRow;
use super::im_access::{
    access_on, eligible_user_ids_on, is_eligible_user_on, recipients_on, request_parent_on,
    ConvAccess, ELIGIBLE_SQL,
};
use super::im_sqlite::{ImConversationRow, ImMessageNew};
use super::{SqliteAttachmentRepository, SqliteAuditLogRepository, SqliteImRepository};
use crate::error_conversions::map_rusqlite;

/// Результат операции: что опубликовать после коммита.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImEffect {
    pub conversation_id: i64,
    /// Ревизия последней записанной системной строки.
    pub rev: i64,
    /// Действующие участники ПОСЛЕ изменения.
    pub recipients: Vec<i64>,
    /// Беседа заявки: сигнал идёт через `WsEvent` этим адресатам, а не через `ImHub`
    /// (Phase 56). `None` - остальные виды.
    pub request: Option<RequestAudience>,
}

/// Кому виден сигнал беседы заявки, кроме персонала (Phase 56).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestAudience {
    pub request_id: i64,
    pub requested_by_user_id: Option<i64>,
    pub participant_user_ids: Vec<i64>,
}

/// Адресаты беседы заявки; читать в той же транзакции, что и изменение.
///
/// `None` - беседа другого вида либо у заявки нет доступного чата (удалена, `ad_register`).
/// Во втором случае пуст и [`recipients_on`], поэтому сигнал не получает никто.
pub fn request_audience_on(
    conn: &Connection,
    conversation_id: i64,
) -> Result<Option<RequestAudience>, AppError> {
    let Some(request_id) = SqliteImRepository
        .conversation_row_on(conn, conversation_id)?
        .and_then(|c| c.request_id)
    else {
        return Ok(None);
    };
    Ok(
        request_parent_on(conn, Some(request_id))?.map(|p| RequestAudience {
            request_id,
            requested_by_user_id: p.requested_by,
            participant_user_ids: p.participants,
        }),
    )
}

fn validation(field: &str, message: &str) -> AppError {
    AppError::Validation {
        field: field.to_string(),
        message: message.to_string(),
    }
}

fn user_not_found(id: i64) -> AppError {
    AppError::NotFound { entity: "user", id }
}

/// Эшелон 2 защиты CR-01: вызывающий должен быть активным и не удалённым
/// (системный пользователь активен и проходит). Иначе `Unauthorized`.
pub fn require_active_caller_on(conn: &Connection, user_id: i64) -> Result<(), AppError> {
    let active: Option<bool> = conn
        .query_row(
            "SELECT is_active = 1 AND deleted_at_utc IS NULL FROM users WHERE id = ?1",
            [user_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite)?;
    if active == Some(true) {
        Ok(())
    } else {
        Err(AppError::Unauthorized)
    }
}

/// Системная строка: bump seq/rev, kind='system', без автора и client_msg_id.
/// ФИО фиксируется в тексте на момент события.
fn push_system_on(
    conn: &Connection,
    conv: i64,
    event: ImSystemEvent,
    actor: Option<i64>,
    target: Option<i64>,
    now: i64,
) -> Result<i64, AppError> {
    let repo = SqliteImRepository;
    let title = repo
        .conversation_row_on(conn, conv)?
        .and_then(|c| c.title)
        .unwrap_or_default();
    let name = match target {
        Some(t) => repo.user_name_on(conn, t)?.unwrap_or_default(),
        None => String::new(),
    };
    let seq = repo.bump_last_seq_on(conn, conv)?;
    let text = system_text(event, &title, &name);
    let json = system_body_json(event, actor, target, Some(&title));
    repo.insert_message_on(
        conn,
        &ImMessageNew {
            conversation_id: conv,
            seq,
            rev: seq,
            kind: "system",
            author_user_id: None,
            client_msg_id: None,
            body_json: &json,
            body_text: &text,
            created_at_utc: now,
            fwd_author_user_id: None,
            fwd_author_name: None,
        },
    )?;
    Ok(seq)
}

fn effect_on(conn: &Connection, conv: i64) -> Result<ImEffect, AppError> {
    effect_at_on(conn, conv, SqliteImRepository.last_seq_on(conn, conv)?)
}

/// Эффект с известной ревизией (например, `rev` изменённого сообщения): получатели и
/// адресаты заявки читаются в транзакции вызывающего.
pub fn effect_at_on(conn: &Connection, conv: i64, rev: i64) -> Result<ImEffect, AppError> {
    Ok(ImEffect {
        conversation_id: conv,
        rev,
        recipients: recipients_on(conn, conv)?,
        request: request_audience_on(conn, conv)?,
    })
}

/// D-06, D-07: состав комнаты «для всех» вычисляется и вручную не меняется. Отказ
/// одинаков для Автора и любого другого, поэтому стоит до проверки роли; кто не имеет
/// доступа, отсеивается дальше, в [`require_author_on`].
fn reject_fixed_roster_on(conn: &Connection, actor: i64, conv: i64) -> Result<(), AppError> {
    let Some(access) = access_on(conn, conv, actor)? else {
        return Ok(());
    };
    match access.conv.kind {
        ConversationKind::Everyone => Err(fixed_roster()),
        ConversationKind::Dialog
        | ConversationKind::Room
        | ConversationKind::Request
        | ConversationKind::Announcement => Ok(()),
    }
}

fn fixed_roster() -> AppError {
    validation(
        "conversationId",
        "Состав комнаты для всех не меняется вручную",
    )
}

/// Беседа-комната, где `actor` — действующий Автор; иначе NotFound (чужая
/// беседа не раскрывается) / Forbidden.
fn require_author_on(
    conn: &Connection,
    actor: i64,
    conv: i64,
) -> Result<ImConversationRow, AppError> {
    // Сначала доступ: чужая беседа отвечает как несуществующая, каким бы ни был вид.
    let ConvAccess {
        conv: row, member, ..
    } = access_on(conn, conv, actor)?.ok_or(AppError::NotFound {
        entity: "conversation",
        id: conv,
    })?;
    // Вышедший знает о беседе, но прав Автора не имеет и вернуться сам не может (D-12).
    if member.left_at_utc.is_some() || member.hidden_at_utc.is_some() {
        return Err(AppError::Forbidden);
    }
    match row.kind {
        ConversationKind::Room | ConversationKind::Everyone => {}
        ConversationKind::Dialog | ConversationKind::Request => {
            return Err(validation(
                "conversationId",
                "Операция доступна только для комнат",
            ));
        }
        ConversationKind::Announcement => {
            return Err(AppError::NotFound {
                entity: "conversation",
                id: conv,
            });
        }
    }
    if member.role != "creator" {
        return Err(AppError::Forbidden);
    }
    if row.archived_at_utc.is_some() {
        return Err(AppError::Forbidden);
    }
    Ok(row)
}

/// S-WR-02 (D-24/D-31): системная установка курсора (создание комнаты, добавление,
/// возврат) - не чтение. На текущий курсор пишется строка продвижения без времени:
/// сообщения до входа получают «время неизвестно», а более позднее настоящее
/// продвижение их не «датирует». `user = None` - все участники беседы.
fn record_system_cursor_on(
    conn: &Connection,
    conv: i64,
    user: Option<i64>,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO im_read_advances (conversation_id, user_id, up_to_seq, at_utc, synthetic) \
         SELECT conversation_id, user_id, last_read_seq, NULL, 1 FROM im_members \
         WHERE conversation_id = ?1 AND (?2 IS NULL OR user_id = ?2) AND last_read_seq > 0",
        params![conv, user],
    )
    .map_err(map_rusqlite)?;
    Ok(())
}

/// Создание комнаты (D-14, D-15). Автор — `creator`; по строке на каждого
/// приглашённого; начальные системные строки не считаются непрочитанными.
pub fn create_room_on(
    conn: &Connection,
    creator: i64,
    raw_title: &str,
    member_user_ids: &[i64],
    now: i64,
) -> Result<(i64, ImEffect), AppError> {
    let repo = SqliteImRepository;
    let title = normalize_room_title(raw_title).map_err(|m| validation("title", m))?;
    if !is_eligible_user_on(conn, creator)? {
        return Err(validation("memberUserIds", "Автор недоступен"));
    }
    let mut members: Vec<i64> = Vec::new();
    for &id in member_user_ids {
        if id != creator && !members.contains(&id) {
            members.push(id);
        }
    }
    if members.len() > ADD_MEMBERS_MAX_PER_OP {
        return Err(validation(
            "memberUserIds",
            "Слишком много участников за одну операцию",
        ));
    }
    for &id in &members {
        if !is_eligible_user_on(conn, id)? {
            return Err(validation(
                "memberUserIds",
                "Нельзя добавить отключённого или несуществующего пользователя",
            ));
        }
    }
    let conv = repo.create_conversation_on(
        conn,
        ConversationKind::Room,
        Some(&title),
        None,
        creator,
        now,
    )?;
    repo.insert_member_joined_on(conn, conv, creator, "creator", now)?;
    push_system_on(
        conn,
        conv,
        ImSystemEvent::RoomCreated,
        Some(creator),
        Some(creator),
        now,
    )?;
    for &id in &members {
        repo.insert_member_joined_on(conn, conv, id, "member", now)?;
        let seq = push_system_on(
            conn,
            conv,
            ImSystemEvent::MemberAdded,
            Some(creator),
            Some(id),
            now,
        )?;
        // D-05: добавленный получает повод; добавивший (создатель) - нет.
        added_notice_insert_on(conn, conv, id, seq, creator, now)?;
    }
    conn.execute(
        "UPDATE im_members SET last_read_seq = \
         (SELECT last_seq FROM im_conversations WHERE id = ?1) WHERE conversation_id = ?1",
        [conv],
    )
    .map_err(map_rusqlite)?;
    record_system_cursor_on(conn, conv, None)?;
    Ok((conv, effect_on(conn, conv)?))
}

/// Комната «для всех» (55.1, D-01..D-03). Автор - `creator`; каждому годному
/// заводится личное состояние с курсором на конце (D-08). Строка доступа не даёт,
/// системных строк о составе нет (D-20), поводов «вас добавили» тоже (D-19).
pub fn create_everyone_room_on(
    conn: &Connection,
    creator: i64,
    raw_title: &str,
    now: i64,
) -> Result<(i64, ImEffect), AppError> {
    let repo = SqliteImRepository;
    let title = normalize_room_title(raw_title).map_err(|m| validation("title", m))?;
    if !is_eligible_user_on(conn, creator)? {
        return Err(validation("memberUserIds", "Автор недоступен"));
    }
    let conv = repo.create_conversation_on(
        conn,
        ConversationKind::Everyone,
        Some(&title),
        None,
        creator,
        now,
    )?;
    repo.insert_member_joined_on(conn, conv, creator, "creator", now)?;
    push_system_on(
        conn,
        conv,
        ImSystemEvent::RoomCreatedEveryone,
        Some(creator),
        Some(creator),
        now,
    )?;
    for id in eligible_user_ids_on(conn)? {
        if id != creator {
            repo.insert_member_joined_on(conn, conv, id, "member", now)?;
        }
    }
    conn.execute(
        "UPDATE im_members SET last_read_seq = \
         (SELECT last_seq FROM im_conversations WHERE id = ?1) WHERE conversation_id = ?1",
        [conv],
    )
    .map_err(map_rusqlite)?;
    record_system_cursor_on(conn, conv, None)?;
    Ok((conv, effect_on(conn, conv)?))
}

/// Диалог 1:1, идемпотентно по `dialog_key`; системных строк нет (D-09).
/// Возвращает (id, created).
pub fn open_dialog_on(
    conn: &Connection,
    caller: i64,
    peer: i64,
    now: i64,
) -> Result<(i64, bool), AppError> {
    let repo = SqliteImRepository;
    if caller == peer {
        return Err(validation(
            "peerUserId",
            "Нельзя начать диалог с самим собой",
        ));
    }
    require_active_caller_on(conn, caller)?;
    // GIN-01: системный «Администратор» не собеседник (как и в `create_room_on`).
    if !is_eligible_user_on(conn, caller)? {
        return Err(user_not_found(caller));
    }
    let key = dialog_key(caller, peer);
    if let Some(id) = repo.find_dialog_by_key_on(conn, &key)? {
        return Ok((id, false));
    }
    if !is_eligible_user_on(conn, peer)? {
        return Err(user_not_found(peer));
    }
    let conv = repo.create_conversation_on(
        conn,
        ConversationKind::Dialog,
        None,
        Some(&key),
        caller,
        now,
    )?;
    repo.insert_member_on(conn, conv, caller, "member", now, 0)?;
    repo.insert_member_on(conn, conv, peer, "member", now, 0)?;
    Ok((conv, true))
}

/// Добавление ОДНОГО участника (новая строка либо возврат вышедшего): проверка
/// допустимости, системная строка «добавлен участник», метка «вас добавили»,
/// курсор. Вызывающий отсёк уже действующих участников. Возвращает seq строки.
pub fn add_one_member_on(
    conn: &Connection,
    conv: i64,
    actor: i64,
    target: i64,
    now: i64,
) -> Result<i64, AppError> {
    let repo = SqliteImRepository;
    let id = target;
    let existing = repo.member_row_on(conn, conv, id)?;
    if !is_eligible_user_on(conn, id)? {
        return Err(validation(
            "userIds",
            "Нельзя добавить отключённого или несуществующего пользователя",
        ));
    }
    if existing.is_some() {
        repo.rejoin_member_on(conn, conv, id, now)?;
    } else {
        repo.insert_member_joined_on(conn, conv, id, "member", now)?;
    }
    let seq = push_system_on(
        conn,
        conv,
        ImSystemEvent::MemberAdded,
        Some(actor),
        Some(id),
        now,
    )?;
    added_notice_insert_on(conn, conv, id, seq, actor, now)?;
    // Строка о собственном входе не считается непрочитанной.
    conn.execute(
        "UPDATE im_members SET last_read_seq = ?3 WHERE conversation_id = ?1 AND user_id = ?2",
        params![conv, id, seq],
    )
    .map_err(map_rusqlite)?;
    record_system_cursor_on(conn, conv, Some(id))?;
    Ok(seq)
}

/// Добавление/возврат участников — только Автор (D-12). `None` — изменений нет.
pub fn add_members_on(
    conn: &Connection,
    actor: i64,
    conv: i64,
    user_ids: &[i64],
    now: i64,
) -> Result<Option<ImEffect>, AppError> {
    let repo = SqliteImRepository;
    reject_fixed_roster_on(conn, actor, conv)?;
    require_author_on(conn, actor, conv)?;
    let mut ids: Vec<i64> = Vec::new();
    for &id in user_ids {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if ids.len() > ADD_MEMBERS_MAX_PER_OP {
        return Err(validation(
            "userIds",
            "Слишком много участников за одну операцию",
        ));
    }
    let mut changed = false;
    for id in ids {
        let existing = repo.member_row_on(conn, conv, id)?;
        if matches!(&existing, Some(m) if m.left_at_utc.is_none()) {
            continue;
        }
        add_one_member_on(conn, conv, actor, id, now)?;
        changed = true;
    }
    if changed {
        Ok(Some(effect_on(conn, conv)?))
    } else {
        Ok(None)
    }
}

/// Выбытие участника: строка события ПЕРВОЙ, затем `left_seq` = её seq;
/// затем (для Автора) автопередача роли или автоархив.
fn depart_on(
    conn: &Connection,
    conv: i64,
    user: i64,
    event: ImSystemEvent,
    actor: Option<i64>,
    now: i64,
) -> Result<(), AppError> {
    let repo = SqliteImRepository;
    let was_author = repo
        .member_row_on(conn, conv, user)?
        .map(|m| m.role == "creator")
        .unwrap_or(false);
    let seq = push_system_on(conn, conv, event, actor, Some(user), now)?;
    repo.mark_left_on(conn, conv, user, now, seq)?;
    discard_user_drafts_files_on(conn, conv, user)?;
    if was_author {
        // Сначала понижаем прежнего Автора, затем повышаем преемника.
        repo.set_member_role_on(conn, conv, user, "member")?;
        let candidates = repo.successor_candidates_on(conn, conv, user)?;
        if let Some(next) = pick_successor(&candidates) {
            repo.set_member_role_on(conn, conv, next, "creator")?;
            push_system_on(
                conn,
                conv,
                ImSystemEvent::AuthorAuto,
                actor,
                Some(next),
                now,
            )?;
        }
    }
    archive_if_empty_on(conn, conv, now)?;
    Ok(())
}

/// Преемник Автора комнаты «для всех» (D-18): годный и не вышедший; сначала из
/// открывавших комнату, затем минимум (joined_at_utc, user_id). Единственный
/// источник и для передачи роли, и для подсказки клиенту.
pub fn everyone_successor_on(
    conn: &Connection,
    conv: i64,
    exclude: i64,
) -> Result<Option<i64>, AppError> {
    let all = SqliteImRepository.everyone_successor_candidates_on(conn, conv, exclude)?;
    let any_opened = all.iter().any(|c| c.2);
    let pool: Vec<(i64, i64)> = all
        .into_iter()
        .filter(|c| !any_opened || c.2)
        .map(|(id, joined, _)| (id, joined))
        .collect();
    Ok(pick_successor(&pool))
}

/// Передаёт роль Автора комнаты «для всех» преемнику, если уходящий её держал.
/// Без кандидатов роль остаётся за ним.
fn hand_over_everyone_author_on(
    conn: &Connection,
    conv: i64,
    user: i64,
    actor: Option<i64>,
    now: i64,
) -> Result<(), AppError> {
    if current_author_on(conn, conv)? != Some(user) {
        return Ok(());
    }
    let Some(next) = everyone_successor_on(conn, conv, user)? else {
        return Ok(());
    };
    let repo = SqliteImRepository;
    // Сначала понизить: уникальный индекс одного Автора.
    repo.set_member_role_on(conn, conv, user, "member")?;
    repo.set_member_role_on(conn, conv, next, "creator")?;
    push_system_on(
        conn,
        conv,
        ImSystemEvent::AuthorAuto,
        actor,
        Some(next),
        now,
    )?;
    Ok(())
}

/// Если действующих участников не осталось — комната уходит в архив (D-05).
pub fn archive_if_empty_on(
    conn: &Connection,
    conv: i64,
    now: i64,
) -> Result<Option<i64>, AppError> {
    let repo = SqliteImRepository;
    let Some(row) = repo.conversation_row_on(conn, conv)? else {
        return Ok(None);
    };
    match row.kind {
        ConversationKind::Room => {}
        ConversationKind::Dialog
        | ConversationKind::Request
        | ConversationKind::Announcement
        // Состав вычисляется: комната «для всех» не пустеет и сама не архивируется.
        | ConversationKind::Everyone => {
            return Ok(None);
        }
    }
    if row.archived_at_utc.is_some() {
        return Ok(None);
    }
    if !repo.active_member_ids_on(conn, conv)?.is_empty() {
        return Ok(None);
    }
    repo.set_archived_on(conn, conv, now)?;
    let seq = push_system_on(conn, conv, ImSystemEvent::RoomArchived, None, None, now)?;
    Ok(Some(seq))
}

/// Исключение участника Автором (не себя).
pub fn remove_member_on(
    conn: &Connection,
    actor: i64,
    conv: i64,
    target: i64,
    now: i64,
) -> Result<ImEffect, AppError> {
    let repo = SqliteImRepository;
    reject_fixed_roster_on(conn, actor, conv)?;
    require_author_on(conn, actor, conv)?;
    if target == actor {
        return Err(validation("userId", "Нельзя исключить самого себя"));
    }
    let active = repo
        .member_row_on(conn, conv, target)?
        .is_some_and(|m| m.left_at_utc.is_none());
    if !active {
        return Err(user_not_found(target));
    }
    depart_on(
        conn,
        conv,
        target,
        ImSystemEvent::MemberRemoved,
        Some(actor),
        now,
    )?;
    effect_on(conn, conv)
}

/// Выход участника из комнаты.
pub fn leave_on(conn: &Connection, user: i64, conv: i64, now: i64) -> Result<ImEffect, AppError> {
    let not_found = || AppError::NotFound {
        entity: "conversation",
        id: conv,
    };
    let access = access_on(conn, conv, user)?.ok_or_else(not_found)?;
    // Вышедшему выходить неоткуда: прежний ответ NotFound.
    if access.member.left_at_utc.is_some() {
        return Err(not_found());
    }
    match access.conv.kind {
        ConversationKind::Room => {}
        ConversationKind::Dialog => {
            return Err(validation("conversationId", "Из диалога выйти нельзя"));
        }
        ConversationKind::Request => {
            return Err(validation(
                "conversationId",
                "Из беседы заявки выйти нельзя",
            ));
        }
        ConversationKind::Announcement => {
            return Err(AppError::NotFound {
                entity: "conversation",
                id: conv,
            });
        }
        ConversationKind::Everyone => {
            // Повторный выход - как у комнаты: выходить неоткуда.
            if access.member.hidden_at_utc.is_some() {
                return Err(not_found());
            }
            leave_everyone_on(conn, user, conv, now)?;
            return effect_on(conn, conv);
        }
    }
    depart_on(conn, conv, user, ImSystemEvent::MemberLeft, Some(user), now)?;
    effect_on(conn, conv)
}

/// D-05: выход из комнаты «для всех» - личное состояние (`hidden_at_utc`). Доступ
/// остаётся, окно не замораживается (`left_at_utc` не ставится), системной строки
/// о выходе нет (D-20). Получатели эффекта вышедшего уже не содержат.
fn leave_everyone_on(conn: &Connection, user: i64, conv: i64, now: i64) -> Result<(), AppError> {
    let repo = SqliteImRepository;
    if repo.member_row_on(conn, conv, user)?.is_none() {
        repo.insert_member_joined_on(conn, conv, user, "member", now)?;
    }
    conn.execute(
        "UPDATE im_members SET hidden_at_utc = ?3 \
         WHERE conversation_id = ?1 AND user_id = ?2",
        params![conv, user, now],
    )
    .map_err(map_rusqlite)?;
    // Открепить скрытую негде: без этого она занимала бы место из PINS_MAX.
    repo.unpin_on(conn, user, conv)?;
    discard_user_drafts_files_on(conn, conv, user)?;
    hand_over_everyone_author_on(conn, conv, user, Some(user), now)
}

/// Возврат в комнату «для всех» (D-05, D-17): курсор на конце беседы, личные поводы
/// стёрты, заглушение и роль сохраняются. Только вид `everyone`: иначе исключённый из
/// обычной комнаты вернул бы себя сам. `false` - пользователь и не выходил.
/// Разблокировка этот путь не вызывает (D-10).
pub fn return_to_room_on(conn: &Connection, user: i64, conv: i64) -> Result<bool, AppError> {
    let not_found = || AppError::NotFound {
        entity: "conversation",
        id: conv,
    };
    let access = access_on(conn, conv, user)?.ok_or_else(not_found)?;
    match access.conv.kind {
        ConversationKind::Everyone => {}
        ConversationKind::Dialog
        | ConversationKind::Room
        | ConversationKind::Request
        | ConversationKind::Announcement => return Err(not_found()),
    }
    if access.member.hidden_at_utc.is_none() {
        return Ok(false);
    }
    conn.execute(
        "UPDATE im_members SET hidden_at_utc = NULL, last_read_seq = ?3 \
         WHERE conversation_id = ?1 AND user_id = ?2",
        params![conv, user, access.conv.last_seq],
    )
    .map_err(map_rusqlite)?;
    record_system_cursor_on(conn, conv, Some(user))?;
    conn.execute(
        "DELETE FROM im_mention_unread WHERE conversation_id = ?1 AND user_id = ?2",
        params![conv, user],
    )
    .map_err(map_rusqlite)?;
    conn.execute(
        "DELETE FROM im_reaction_unread WHERE conversation_id = ?1 AND owner_user_id = ?2",
        params![conv, user],
    )
    .map_err(map_rusqlite)?;
    Ok(true)
}

/// «Открыть для всех» (55.1, D-04) Автором или участником-администратором. Доступ
/// проверяется раньше прав (чужая беседа - NotFound), обратного перехода нет.
pub fn open_room_to_all_on(
    conn: &Connection,
    actor: i64,
    conv: i64,
    now: i64,
    actor_is_admin: bool,
) -> Result<ImEffect, AppError> {
    let access = access_on(conn, conv, actor)?.ok_or(AppError::NotFound {
        entity: "conversation",
        id: conv,
    })?;
    if access.member.left_at_utc.is_some() || access.member.hidden_at_utc.is_some() {
        return Err(AppError::Forbidden);
    }
    match access.conv.kind {
        ConversationKind::Room => {}
        ConversationKind::Everyone => {
            return Err(room_state_conflict("Комната уже открыта для всех"));
        }
        ConversationKind::Dialog | ConversationKind::Request => {
            return Err(validation(
                "conversationId",
                "Операция доступна только для комнат",
            ));
        }
        ConversationKind::Announcement => {
            return Err(AppError::NotFound {
                entity: "conversation",
                id: conv,
            });
        }
    }
    if access.conv.archived_at_utc.is_some() {
        return Err(room_state_conflict("Комната в архиве"));
    }
    if access.member.role != "creator" && !actor_is_admin {
        return Err(AppError::Forbidden);
    }
    // D-03: системная учётная запись в «всех» не входит и потеряла бы доступ.
    if !is_eligible_user_on(conn, actor)? {
        return Err(validation(
            "conversationId",
            "Открыть комнату для всех из чата эта учётная запись не может",
        ));
    }
    open_to_all_core_on(conn, actor, conv, now)?;
    effect_on(conn, conv)
}

/// Действующие участники беседы, не входящие во «всех» (D-03): системная, отключённые и
/// удалённые учётные записи. Звать ДО «Открыть для всех»: после смены вида
/// `recipients_on` их уже не вернёт, а комната у них в кэше осталась (WR-03).
pub fn ineligible_member_ids_on(conn: &Connection, conv: i64) -> Result<Vec<i64>, AppError> {
    let mut st = conn
        .prepare(&format!(
            "SELECT user_id FROM im_members WHERE conversation_id = ?1 \
             AND left_at_utc IS NULL \
             AND user_id NOT IN (SELECT id FROM users WHERE {ELIGIBLE_SQL}) \
             ORDER BY user_id"
        ))
        .map_err(map_rusqlite)?;
    let rows = st.query_map([conv], |r| r.get(0)).map_err(map_rusqlite)?;
    rows.collect::<Result<Vec<i64>, _>>().map_err(map_rusqlite)
}

/// То же из модерации: участие не нужно, права проверил сервис (`ModerateChat`).
pub fn open_room_to_all_as_admin_on(
    conn: &Connection,
    admin: i64,
    conv: i64,
    now: i64,
) -> Result<ImEffect, AppError> {
    let row = room_row_on(conn, conv)?;
    match row.kind {
        ConversationKind::Room => {}
        ConversationKind::Everyone => {
            return Err(room_state_conflict("Комната уже открыта для всех"));
        }
        ConversationKind::Dialog | ConversationKind::Request | ConversationKind::Announcement => {
            return Err(validation(
                "conversationId",
                "Операция доступна только для комнат",
            ));
        }
    }
    if row.archived_at_utc.is_some() {
        return Err(room_state_conflict("Комната в архиве"));
    }
    open_to_all_core_on(conn, admin, conv, now)?;
    effect_on(conn, conv)
}

/// Смена вида и личного состояния. Действующих участников не трогает. Получившие
/// доступ (без строки и бывшие участники, включая негодных) читают всю историю,
/// курсор на конце, поводов «вас добавили», упоминаний и реакций нет (D-08, D-19).
fn open_to_all_core_on(conn: &Connection, actor: i64, conv: i64, now: i64) -> Result<(), AppError> {
    let repo = SqliteImRepository;
    conn.execute(
        "UPDATE im_conversations SET kind = 'everyone' WHERE id = ?1",
        [conv],
    )
    .map_err(map_rusqlite)?;
    push_system_on(
        conn,
        conv,
        ImSystemEvent::RoomOpenedToAll,
        Some(actor),
        Some(actor),
        now,
    )?;
    // Сначала среди действующих участников, пока новички не стали кандидатами.
    hand_over_ineligible_author_on(conn, conv, actor, now)?;
    for id in eligible_user_ids_on(conn)? {
        if repo.member_row_on(conn, conv, id)?.is_none() {
            repo.insert_member_joined_on(conn, conv, id, "member", now)?;
            record_system_cursor_on(conn, conv, Some(id))?;
        }
    }
    let former: Vec<i64> = {
        let mut st = conn
            .prepare(
                "SELECT user_id FROM im_members \
                 WHERE conversation_id = ?1 AND left_at_utc IS NOT NULL",
            )
            .map_err(map_rusqlite)?;
        let rows = st.query_map([conv], |r| r.get(0)).map_err(map_rusqlite)?;
        rows.collect::<Result<_, _>>().map_err(map_rusqlite)?
    };
    for id in former {
        conn.execute(
            "UPDATE im_members SET left_at_utc = NULL, left_seq = NULL, hidden_at_utc = NULL, \
             role = 'member', visible_from_seq = 0, \
             last_read_seq = (SELECT last_seq FROM im_conversations WHERE id = ?1) \
             WHERE conversation_id = ?1 AND user_id = ?2",
            params![conv, id],
        )
        .map_err(map_rusqlite)?;
        record_system_cursor_on(conn, conv, Some(id))?;
        for text in [
            "DELETE FROM im_added_notice WHERE conversation_id = ?1 AND user_id = ?2",
            "DELETE FROM im_mention_unread WHERE conversation_id = ?1 AND user_id = ?2",
            "DELETE FROM im_reaction_unread WHERE conversation_id = ?1 AND owner_user_id = ?2",
        ] {
            conn.execute(text, params![conv, id])
                .map_err(map_rusqlite)?;
        }
    }
    // Среди участников никого не нашлось: преемник из получивших доступ.
    hand_over_ineligible_author_on(conn, conv, actor, now)
}

/// Автор вне «всех» (системная учётная запись) не должен держать роль.
fn hand_over_ineligible_author_on(
    conn: &Connection,
    conv: i64,
    actor: i64,
    now: i64,
) -> Result<(), AppError> {
    let Some(author) = current_author_on(conn, conv)? else {
        return Ok(());
    };
    if is_eligible_user_on(conn, author)? {
        return Ok(());
    }
    hand_over_everyone_author_on(conn, conv, author, Some(actor), now)
}

fn room_state_conflict(reason: &str) -> AppError {
    AppError::Conflict {
        reason: reason.to_string(),
    }
}

/// Комната (kind=room) без проверки прав: вызывающий сервис проверил Admin.
fn room_row_on(conn: &Connection, conv: i64) -> Result<ImConversationRow, AppError> {
    let row = SqliteImRepository
        .conversation_row_on(conn, conv)?
        .ok_or(AppError::NotFound {
            entity: "conversation",
            id: conv,
        })?;
    match row.kind {
        ConversationKind::Room | ConversationKind::Everyone => Ok(row),
        ConversationKind::Dialog => Err(validation(
            "conversationId",
            "Операция доступна только для комнат",
        )),
        ConversationKind::Request | ConversationKind::Announcement => Err(AppError::NotFound {
            entity: "conversation",
            id: conv,
        }),
    }
}

fn current_author_on(conn: &Connection, conv: i64) -> Result<Option<i64>, AppError> {
    conn.query_row(
        "SELECT user_id FROM im_members WHERE conversation_id = ?1 \
         AND role = 'creator' AND left_at_utc IS NULL",
        [conv],
        |r| r.get(0),
    )
    .optional()
    .map_err(map_rusqlite)
}

/// Назначение Автора без проверки архива. Порядок шагов диктует UNIQUE-индекс
/// `uq_im_members_one_creator`: добавить цель, понизить текущего, повысить цель.
fn assign_author_core_on(
    conn: &Connection,
    admin: i64,
    conv: i64,
    target: i64,
    now: i64,
) -> Result<(), AppError> {
    let repo = SqliteImRepository;
    if !is_eligible_user_on(conn, target)? {
        return Err(validation(
            "authorUserId",
            "Нельзя назначить отключённого или несуществующего пользователя",
        ));
    }
    let current = current_author_on(conn, conv)?;
    if current == Some(target) {
        return Err(room_state_conflict("Этот пользователь уже Автор комнаты"));
    }
    let kind = repo
        .conversation_row_on(conn, conv)?
        .map(|c| c.kind)
        .ok_or(AppError::NotFound {
            entity: "conversation",
            id: conv,
        })?;
    let row = repo.member_row_on(conn, conv, target)?;
    match kind {
        // Состав вычисляется: строк «добавлен участник» у вида нет (D-20). Вышедшему
        // назначение снимает отметку выхода.
        ConversationKind::Everyone => match row {
            None => repo.insert_member_joined_on(conn, conv, target, "member", now)?,
            Some(m) if m.hidden_at_utc.is_some() => {
                return_to_room_on(conn, target, conv)?;
            }
            Some(_) => {}
        },
        ConversationKind::Dialog
        | ConversationKind::Room
        | ConversationKind::Request
        | ConversationKind::Announcement => {
            if row.is_none_or(|m| m.left_at_utc.is_some()) {
                add_one_member_on(conn, conv, admin, target, now)?;
            }
        }
    }
    if let Some(prev) = current {
        repo.set_member_role_on(conn, conv, prev, "member")?;
    }
    repo.set_member_role_on(conn, conv, target, "creator")?;
    push_system_on(
        conn,
        conv,
        ImSystemEvent::AuthorAssignedByAdmin,
        Some(admin),
        Some(target),
        now,
    )?;
    Ok(())
}

/// Администратор назначает Автором любого активного пользователя (D-15).
pub fn assign_author_on(
    conn: &Connection,
    admin: i64,
    conv: i64,
    target: i64,
    now: i64,
) -> Result<ImEffect, AppError> {
    let row = room_row_on(conn, conv)?;
    if row.archived_at_utc.is_some() {
        return Err(room_state_conflict("Комната в архиве"));
    }
    assign_author_core_on(conn, admin, conv, target, now)?;
    effect_on(conn, conv)
}

/// Администратор переносит комнату в архив.
pub fn archive_room_on(
    conn: &Connection,
    admin: i64,
    conv: i64,
    now: i64,
) -> Result<ImEffect, AppError> {
    let repo = SqliteImRepository;
    let row = room_row_on(conn, conv)?;
    if row.archived_at_utc.is_some() {
        return Err(room_state_conflict("Комната уже в архиве"));
    }
    repo.set_archived_on(conn, conv, now)?;
    push_system_on(
        conn,
        conv,
        ImSystemEvent::RoomArchived,
        Some(admin),
        None,
        now,
    )?;
    effect_on(conn, conv)
}

/// Возврат из архива (D-16). Без действующего Автора нужен `author`: архив
/// снимается и Автор назначается в одной операции.
pub fn unarchive_room_on(
    conn: &Connection,
    admin: i64,
    conv: i64,
    author: Option<i64>,
    now: i64,
) -> Result<ImEffect, AppError> {
    let repo = SqliteImRepository;
    let row = room_row_on(conn, conv)?;
    if row.archived_at_utc.is_none() {
        return Err(room_state_conflict("Комната не в архиве"));
    }
    if author.is_none() && current_author_on(conn, conv)?.is_none() {
        return Err(validation("authorUserId", "AUTHOR_REQUIRED"));
    }
    repo.unset_archived_on(conn, conv)?;
    push_system_on(
        conn,
        conv,
        ImSystemEvent::RoomUnarchived,
        Some(admin),
        None,
        now,
    )?;
    if let Some(target) = author {
        assign_author_core_on(conn, admin, conv, target, now)?;
    }
    effect_on(conn, conv)
}

/// Ручная передача роли Автора активному участнику (D-04).
pub fn transfer_author_on(
    conn: &Connection,
    actor: i64,
    conv: i64,
    target: i64,
    now: i64,
) -> Result<ImEffect, AppError> {
    let repo = SqliteImRepository;
    require_author_on(conn, actor, conv)?;
    if target == actor {
        return Err(validation("userId", "Роль уже у вас"));
    }
    // Вышедший из комнаты «для всех» роль не получает (D-07).
    let active = repo
        .member_row_on(conn, conv, target)?
        .is_some_and(|m| m.left_at_utc.is_none() && m.hidden_at_utc.is_none());
    if !active {
        return Err(user_not_found(target));
    }
    if !is_eligible_user_on(conn, target)? {
        return Err(validation("userId", "Пользователь отключён"));
    }
    repo.set_member_role_on(conn, conv, actor, "member")?;
    repo.set_member_role_on(conn, conv, target, "creator")?;
    push_system_on(
        conn,
        conv,
        ImSystemEvent::AuthorTransferred,
        Some(actor),
        Some(target),
        now,
    )?;
    effect_on(conn, conv)
}

/// Отключение пользователя: выводит из ВСЕХ комнат (D-10). Диалоги не
/// затрагиваются (чтение продолжается, пишущего нет), автовозврата нет (D-03).
/// Вызывающий уже пометил пользователя is_active=0 в той же транзакции.
pub fn detach_user_on(
    conn: &Connection,
    user_id: i64,
    now: i64,
) -> Result<Vec<ImEffect>, AppError> {
    let repo = SqliteImRepository;
    let mut out = Vec::new();
    for conv in repo.active_rooms_of_user_on(conn, user_id)? {
        depart_on(
            conn,
            conv,
            user_id,
            ImSystemEvent::MemberDisabled,
            None,
            now,
        )?;
        out.push(effect_on(conn, conv)?);
    }
    // Комната «для всех»: состав и личное состояние не замораживаются и строки об
    // отключении нет (D-10, D-20); переходит только роль Автора (D-18). Эффект по
    // каждой такой комнате обновляет у остальных число участников.
    for conv in repo.everyone_conversation_ids_on(conn)? {
        hand_over_everyone_author_on(conn, conv, user_id, None, now)?;
        out.push(effect_on(conn, conv)?);
    }
    Ok(out)
}

/// Эффекты `Changed` по ДИАЛОГАМ пользователя (WR-01, D-10, CHT-12): состояние
/// диалога (read-only / peer_disabled) меняется при отключении и возврате
/// собеседника без новой записи. Только чтение: seq не растёт, строк нет,
/// `rev = last_seq`. Получатель — только собеседник, и только годный.
pub fn dialog_effects_of_user_on(
    conn: &Connection,
    user_id: i64,
) -> Result<Vec<ImEffect>, AppError> {
    let repo = SqliteImRepository;
    let mut out = Vec::new();
    for (conv, _member) in repo.conversations_of_user_on(conn, user_id)? {
        match conv.kind {
            ConversationKind::Dialog => {}
            ConversationKind::Room
            | ConversationKind::Request
            | ConversationKind::Announcement
            | ConversationKind::Everyone => continue,
        }
        let Some((peer_id, _name, _active)) = repo.dialog_peer_on(conn, conv.id, user_id)? else {
            continue;
        };
        if !is_eligible_user_on(conn, peer_id)? {
            continue;
        }
        out.push(ImEffect {
            conversation_id: conv.id,
            rev: conv.last_seq,
            recipients: vec![peer_id],
            // Выше отобраны только диалоги.
            request: None,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Phase 48: клиентское состояние (курсор прочтения, черновики, оформление, скрытие).
// ---------------------------------------------------------------------------

/// Допустимые направления оформления Link (D-10).
pub const PREF_DIRECTIONS: [&str; 3] = ["A", "B", "V"];

/// Серверный черновик (D-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImDraftRow {
    pub conversation_id: i64,
    pub body: String,
    pub format: String,
    pub updated_at_utc: i64,
}

/// Монотонное продвижение курсора прочтения. `up_to` усекается до `last_seq`
/// беседы; вышедший участник не меняется, у беседы заявки курсор живёт в
/// `im_reader_state` и требует доступа. `true` — курсор реально сдвинулся.
pub fn advance_read_on(
    conn: &Connection,
    conv: i64,
    user: i64,
    up_to: i64,
    now: i64,
) -> Result<bool, AppError> {
    let Some(row) = SqliteImRepository.conversation_row_on(conn, conv)? else {
        return Ok(false);
    };
    let advanced = match row.kind {
        ConversationKind::Dialog | ConversationKind::Room | ConversationKind::Everyone => {
            advance_member_read_on(conn, conv, user, up_to, now)?
        }
        ConversationKind::Request => {
            return super::request_chat::advance_request_read_on(conn, conv, user, up_to, now)
        }
        ConversationKind::Announcement => None,
    };
    let Some(after) = advanced else {
        return Ok(false);
    };
    // D-24: время продвижения курсора для «прочитано в ...».
    conn.execute(
        "INSERT INTO im_read_advances (conversation_id, user_id, up_to_seq, at_utc, synthetic) \
         VALUES (?1, ?2, ?3, ?4, 0)",
        params![conv, user, after, now],
    )
    .map_err(map_rusqlite)?;
    Ok(true)
}

/// Курсор участника диалога или комнаты; `Some(новое значение)` - сдвинулся.
fn advance_member_read_on(
    conn: &Connection,
    conv: i64,
    user: i64,
    up_to: i64,
    now: i64,
) -> Result<Option<i64>, AppError> {
    let before: Option<i64> = conn
        .query_row(
            "SELECT last_read_seq FROM im_members \
             WHERE conversation_id = ?1 AND user_id = ?2 AND left_at_utc IS NULL",
            params![conv, user],
            |r| r.get(0),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            e => Err(e),
        })
        .map_err(map_rusqlite)?;
    let Some(before) = before else {
        return Ok(None);
    };
    conn.execute(
        "UPDATE im_members SET \
           last_read_seq = MAX(last_read_seq, \
             MIN(?3, (SELECT last_seq FROM im_conversations WHERE id = ?1))), \
           last_read_at_utc = CASE WHEN MIN(?3, \
             (SELECT last_seq FROM im_conversations WHERE id = ?1)) > last_read_seq \
             THEN ?4 ELSE last_read_at_utc END \
         WHERE conversation_id = ?1 AND user_id = ?2 AND left_at_utc IS NULL",
        params![conv, user, up_to, now],
    )
    .map_err(map_rusqlite)?;
    let after: i64 = conn
        .query_row(
            "SELECT last_read_seq FROM im_members WHERE conversation_id = ?1 AND user_id = ?2",
            params![conv, user],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)?;
    Ok((after > before).then_some(after))
}

/// D-07: обновить поисковую строку сообщения в той же транзакции, что и правка тела.
pub fn fts_update_on(conn: &Connection, id: i64, body_text: &str) -> Result<(), AppError> {
    conn.execute(
        "UPDATE im_messages_fts SET body_norm = ?2 WHERE rowid = ?1",
        params![id, trackly_core::domain::im::norm_fts(body_text)],
    )
    .map_err(map_rusqlite)?;
    Ok(())
}

/// D-07: убрать сообщение из поискового индекса (удаление).
pub fn fts_delete_on(conn: &Connection, id: i64) -> Result<(), AppError> {
    conn.execute("DELETE FROM im_messages_fts WHERE rowid = ?1", [id])
        .map_err(map_rusqlite)?;
    Ok(())
}

/// Убрать из поискового индекса остатки удалённых и исправленных текстов. Удаление строки
/// FTS5 только помечает её: трёхбуквенные куски текста с позициями лежат в
/// `im_messages_fts_data` до слияния сегментов, и по ним текст можно собрать обратно.
/// Индекс переписывается целиком, поэтому зовёт это только стирание навсегда.
fn fts_compact_on(conn: &Connection) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO im_messages_fts(im_messages_fts) VALUES ('optimize')",
        [],
    )
    .map_err(map_rusqlite)?;
    Ok(())
}

/// Вставка/обновление черновика; `updated_at_utc` строго растёт.
pub fn upsert_draft_on(
    conn: &Connection,
    user: i64,
    conv: i64,
    body: &str,
    format: &str,
    now: i64,
) -> Result<(), AppError> {
    if format != "text" && format != "doc" {
        return Err(validation("format", "Недопустимый формат черновика"));
    }
    conn.execute(
        "INSERT INTO im_drafts (user_id, conversation_id, body, format, updated_at_utc) \
         VALUES (?1, ?2, ?3, ?4, ?5) \
         ON CONFLICT (user_id, conversation_id) DO UPDATE SET \
           body = excluded.body, format = excluded.format, \
           updated_at_utc = MAX(excluded.updated_at_utc, im_drafts.updated_at_utc + 1)",
        params![user, conv, body, format, now],
    )
    .map_err(map_rusqlite)?;
    Ok(())
}

/// WR-03: перенос файла черновика в сообщение. Один UPDATE с полным набором условий
/// (вид родителя, беседа, автор, не удалён); `false` — файл недоступен автору.
/// У `im_message` родитель — id сообщения; `message_id` остаётся NULL (он у чата заявок).
/// Файл чата заявки здесь же попадает в её «Историю»: через это место идут и отправка, и правка.
pub fn claim_draft_attachment_on(
    conn: &Connection,
    attachment_id: i64,
    conv: i64,
    user: i64,
    message_id: i64,
    now: i64,
) -> Result<bool, AppError> {
    let n = conn
        .execute(
            "UPDATE attachments SET parent_kind = 'im_message', parent_id = ?1 \
             WHERE id = ?2 AND parent_kind = 'im_draft' AND parent_id = ?3 \
               AND uploaded_by_user_id = ?4 AND deleted_at_utc IS NULL",
            params![message_id, attachment_id, conv, user],
        )
        .map_err(map_rusqlite)?;
    if n == 1 {
        SqliteAuditLogRepository.message_file_added_on(
            conn,
            attachment_id,
            conv,
            message_id,
            user,
            now,
        )?;
    }
    Ok(n == 1)
}

/// D-04: файлы черновика пользователя в беседе убираются (выход/исключение). Строки
/// удаляются совсем (55.4, T-55.4-11): открыть или вернуть их некому. Сами файлы, если на
/// них больше никто не ссылается, снимает проверка целостности хранилища.
pub fn discard_user_drafts_files_on(
    conn: &Connection,
    conv: i64,
    user: i64,
) -> Result<(), AppError> {
    conn.execute(
        "DELETE FROM attachments \
         WHERE parent_kind = 'im_draft' AND parent_id = ?1 AND uploaded_by_user_id = ?2",
        params![conv, user],
    )
    .map_err(map_rusqlite)?;
    delete_draft_on(conn, user, conv)?;
    Ok(())
}

/// Метаданные живого вложения сообщения чата (без пути и хэша содержимого).
#[derive(Debug, Clone)]
pub struct MessageAttachmentRow {
    pub message_id: i64,
    pub id: i64,
    pub name: String,
    pub mime: String,
    pub size_bytes: i64,
}

/// Живые вложения набора сообщений одним запросом `IN (...)` (без N+1).
/// Вызывающий передаёт только id сообщений, прошедших окно видимости читателя.
pub fn attachments_of_messages_on(
    conn: &Connection,
    message_ids: &[i64],
) -> Result<Vec<MessageAttachmentRow>, AppError> {
    if message_ids.is_empty() {
        return Ok(Vec::new());
    }
    let marks = vec!["?"; message_ids.len()].join(",");
    let sql = format!(
        "SELECT parent_id, id, original_name, mime, size_bytes FROM attachments \
         WHERE parent_kind = 'im_message' AND deleted_at_utc IS NULL \
           AND parent_id IN ({marks}) ORDER BY parent_id, id"
    );
    let mut st = conn.prepare(&sql).map_err(map_rusqlite)?;
    let rows = st
        .query_map(rusqlite::params_from_iter(message_ids.iter()), |r| {
            Ok(MessageAttachmentRow {
                message_id: r.get(0)?,
                id: r.get(1)?,
                name: r.get(2)?,
                mime: r.get(3)?,
                size_bytes: r.get(4)?,
            })
        })
        .map_err(map_rusqlite)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
}

/// Состояние файлов по id (только чтение): `(хеш содержимого, строка помечена удалённой)`.
/// Помечает и правка сообщения, и удаление из «Вложений» заявки (D-19).
/// Id без строки в таблице в результате отсутствуют.
pub fn attachment_state_on(
    conn: &Connection,
    ids: &[i64],
) -> Result<std::collections::HashMap<i64, (String, bool)>, AppError> {
    let mut out = std::collections::HashMap::new();
    let mut st = conn
        .prepare("SELECT content_hash, deleted_at_utc IS NOT NULL FROM attachments WHERE id = ?1")
        .map_err(map_rusqlite)?;
    for id in ids {
        if let Some(v) = st
            .query_row([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))
            .optional()
            .map_err(map_rusqlite)?
        {
            out.insert(*id, v);
        }
    }
    Ok(out)
}

/// Id файлов, на которые ссылается документ сообщения (порядок первого появления).
/// Невалидный или пустой документ (надгробие, системная строка) - без файлов.
pub fn doc_attachment_ids(body_json: &str) -> Vec<i64> {
    trackly_core::domain::im_doc::validate_doc(body_json)
        .map(|d| d.attachment_ids)
        .unwrap_or_default()
}

/// S-CR-01 (D-10/D-30): вложения сообщений по их ЭФФЕКТИВНЫМ документам - для окна
/// вышедшего участника, где строка уже подменена снимком на `left_seq`. Набор файлов
/// берётся из документа, а не из текущей таблицы: добавленный правкой после выхода
/// файл не попадает, убранный правкой после выхода (`deleted_at_utc` выставлен) -
/// остаётся, как в замороженной ленте. Пары `(id сообщения, body_json)`.
pub fn attachments_of_docs_on(
    conn: &Connection,
    docs: &[(i64, &str)],
) -> Result<Vec<MessageAttachmentRow>, AppError> {
    let mut out = Vec::new();
    for (message_id, body_json) in docs {
        let ids = doc_attachment_ids(body_json);
        if ids.is_empty() {
            continue;
        }
        let marks = vec!["?"; ids.len()].join(",");
        let sql = format!(
            "SELECT parent_id, id, original_name, mime, size_bytes FROM attachments \
             WHERE parent_kind = 'im_message' AND parent_id = ? AND id IN ({marks}) \
             ORDER BY id"
        );
        let mut vals: Vec<i64> = Vec::with_capacity(ids.len() + 1);
        vals.push(*message_id);
        vals.extend(ids);
        let mut st = conn.prepare(&sql).map_err(map_rusqlite)?;
        let rows = st
            .query_map(rusqlite::params_from_iter(vals.iter()), |r| {
                Ok(MessageAttachmentRow {
                    message_id: r.get(0)?,
                    id: r.get(1)?,
                    name: r.get(2)?,
                    mime: r.get(3)?,
                    size_bytes: r.get(4)?,
                })
            })
            .map_err(map_rusqlite)?;
        for r in rows {
            out.push(r.map_err(map_rusqlite)?);
        }
    }
    Ok(out)
}

/// Заявка беседы; `None` - беседа другого вида или её нет.
fn request_of_conversation_on(conn: &Connection, conv: i64) -> Result<Option<i64>, AppError> {
    Ok(SqliteImRepository
        .conversation_row_on(conn, conv)?
        .and_then(|c| c.request_id))
}

/// Файлы сообщения заявки, которые сейчас ему принадлежат (D-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestMessageFiles {
    pub request_id: i64,
    pub file_ids: Vec<i64>,
    /// Сообщение стёрто навсегда: его файлы не выдаются никому.
    pub purged: bool,
}

/// Тело последнего живого снимка удалённого сообщения. Именно `deleted = 0`: подъём
/// `rev` уже удалённого пишет снимок с пустым документом ([`touch_message_on`]).
fn last_live_body_on(
    conn: &Connection,
    message_id: i64,
) -> Result<Option<(String, String)>, AppError> {
    conn.query_row(
        "SELECT body_json, body_text FROM im_message_revisions \
         WHERE message_id = ?1 AND deleted = 0 ORDER BY rev DESC LIMIT 1",
        [message_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(map_rusqlite)
}

/// Состав файлов сообщения заявки: у живого - по документу, у удалённого - по последнему
/// живому снимку, у стёртого навсегда пусто. Файл вне состава убран правкой: его видит
/// только Администратор в «Удалённых» ([`request_files_view_on`]). `None` - сообщения нет
/// или беседа другого вида.
pub fn request_message_files_on(
    conn: &Connection,
    message_id: i64,
) -> Result<Option<RequestMessageFiles>, AppError> {
    let Some(row) = SqliteImRepository.get_message_on(conn, message_id)? else {
        return Ok(None);
    };
    let Some(request_id) = request_of_conversation_on(conn, row.conversation_id)? else {
        return Ok(None);
    };
    let file_ids = if row.purged {
        Vec::new()
    } else if row.deleted {
        last_live_body_on(conn, message_id)?
            .map(|(body, _)| doc_attachment_ids(&body))
            .unwrap_or_default()
    } else {
        doc_attachment_ids(&row.body_json)
    };
    Ok(Some(RequestMessageFiles {
        request_id,
        file_ids,
        purged: row.purged,
    }))
}

/// Убирает файлы сообщений заявки, на которые сообщение больше не ссылается. Остальные
/// строки не трогает.
pub fn keep_referenced_files_on(
    conn: &Connection,
    rows: Vec<AttachmentRow>,
) -> Result<Vec<AttachmentRow>, AppError> {
    let rows = request_files_view_on(conn, rows, false)?;
    Ok(rows.into_iter().map(|(row, _)| row).collect())
}

/// Строки «Вложений» с признаком «убран правкой сообщения»: восстановить такой файл нельзя,
/// сообщение на него не ссылается. С `manage_deleted` (Администратор) такие файлы остаются в
/// списке, без него убираются. Признак получает и исходная строка у заявки, объединённой до
/// Фазы 56 ([`source_removed_by_edit_on`]).
pub fn request_files_view_on(
    conn: &Connection,
    rows: Vec<AttachmentRow>,
    manage_deleted: bool,
) -> Result<Vec<(AttachmentRow, bool)>, AppError> {
    let mut by_message = std::collections::HashMap::new();
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        if row.parent_kind == ParentKind::ImMessage.as_str() {
            let files = match by_message.entry(row.parent_id) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert(request_message_files_on(conn, row.parent_id)?)
                }
            };
            if let Some(f) = files.as_ref().filter(|f| !f.file_ids.contains(&row.id)) {
                if manage_deleted && !f.purged && row.deleted_at_utc.is_some() {
                    out.push((row, true));
                }
                continue;
            }
        }
        let by_edit = manage_deleted
            && row.deleted_at_utc.is_some()
            && row.parent_kind == ParentKind::Request.as_str()
            && source_removed_by_edit_on(conn, row.id)?.is_some();
        out.push((row, by_edit));
    }
    Ok(out)
}

/// Сообщение, из которого правкой убрали файл с исходной строкой `attachment_id` у заявки,
/// объединённой до Фазы 56; `None` - обычный файл или он ещё в сообщении.
///
/// Обратный ход [`merge_sources_on`]: от исходной строки по копиям к файлу сообщения. Если
/// его строку уже стёрли, номер сообщения хранит запись о стирании.
pub fn source_removed_by_edit_on(
    conn: &Connection,
    attachment_id: i64,
) -> Result<Option<i64>, AppError> {
    let Some(moved_at) = super::request_chat::migrated_at_on(conn)? else {
        return Ok(None);
    };
    let copies: Vec<(i64, Option<i64>)> = {
        let mut st = conn
            .prepare_cached(
                "WITH RECURSIVE copied(id, source) AS MATERIALIZED ( \
                   SELECT json_extract(payload_json, '$.attachment_id'), \
                          json_extract(payload_json, '$.source_attachment_id') \
                     FROM audit_log \
                    WHERE entity_type = 'request' AND action = 'custom:attachment_added' \
                      AND CASE WHEN json_valid(payload_json) \
                               THEN json_extract(payload_json, '$.source_attachment_id') END \
                          IS NOT NULL), \
                 chain(id) AS ( \
                   SELECT id FROM copied WHERE source = ?1 \
                   UNION SELECT c.id FROM copied c JOIN chain ON c.source = chain.id) \
                 SELECT chain.id, COALESCE( \
                   (SELECT parent_id FROM attachments \
                     WHERE id = chain.id AND parent_kind = 'im_message'), \
                   (SELECT json_extract(l.payload_json, '$.message_id') FROM audit_log l \
                     WHERE l.entity_type = 'request' AND l.action = 'custom:attachment_purged' \
                       AND l.created_at_utc >= ?2 \
                       AND CASE WHEN json_valid(l.payload_json) \
                                THEN json_extract(l.payload_json, '$.attachment_id') END \
                           = chain.id)) \
                   FROM chain",
            )
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map(params![attachment_id, moved_at], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(map_rusqlite)?;
        rows.collect::<Result<_, _>>().map_err(map_rusqlite)?
    };
    for (copy, message) in copies {
        let Some(mid) = message else { continue };
        if request_message_files_on(conn, mid)?.is_some_and(|f| !f.file_ids.contains(&copy)) {
            return Ok(Some(mid));
        }
    }
    Ok(None)
}

/// D-19: файлы живого сообщения заявки, которых больше нет: удалены из «Вложений» или
/// стёрты (тогда имя пустое). У остальных видов бесед пусто: там файл из документа
/// убирает только правка.
pub fn request_gone_files_on(
    conn: &Connection,
    row: &super::im_sqlite::ImMessageRow,
    live_ids: &[i64],
) -> Result<Vec<MessageAttachmentRow>, AppError> {
    let mut gone = doc_attachment_ids(&row.body_json);
    gone.retain(|id| !live_ids.contains(id));
    if gone.is_empty() || request_of_conversation_on(conn, row.conversation_id)?.is_none() {
        return Ok(Vec::new());
    }
    let known = attachments_of_docs_on(conn, &[(row.id, row.body_json.as_str())])?;
    Ok(gone
        .into_iter()
        .map(|id| {
            known
                .iter()
                .find(|a| a.id == id)
                .cloned()
                .unwrap_or(MessageAttachmentRow {
                    message_id: row.id,
                    id,
                    name: String::new(),
                    mime: String::new(),
                    size_bytes: 0,
                })
        })
        .collect())
}

/// Состояние файла сообщения изменилось: новый `rev`, чтобы `im_sync` принёс сообщение.
/// Текст, `edited_at_utc` и прочтение прежние.
pub fn touch_message_on(
    conn: &Connection,
    message_id: i64,
    now: i64,
) -> Result<ImEffect, AppError> {
    let repo = SqliteImRepository;
    let row = repo
        .get_message_on(conn, message_id)?
        .ok_or(AppError::NotFound {
            entity: "im_message",
            id: message_id,
        })?;
    repo.snapshot_message_revision_on(conn, message_id, now)?;
    let rev = repo.bump_last_seq_on(conn, row.conversation_id)?;
    conn.execute(
        "UPDATE im_messages SET rev = ?1 WHERE id = ?2",
        params![rev, message_id],
    )
    .map_err(map_rusqlite)?;
    effect_at_on(conn, row.conversation_id, rev)
}

/// Число удалённых строк.
pub fn delete_draft_on(conn: &Connection, user: i64, conv: i64) -> Result<usize, AppError> {
    conn.execute(
        "DELETE FROM im_drafts WHERE user_id = ?1 AND conversation_id = ?2",
        params![user, conv],
    )
    .map_err(map_rusqlite)
}

fn draft_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ImDraftRow> {
    Ok(ImDraftRow {
        conversation_id: r.get(0)?,
        body: r.get(1)?,
        format: r.get(2)?,
        updated_at_utc: r.get(3)?,
    })
}

/// Черновик пользователя в одной беседе любого вида. Право писать проверяет вызывающий.
pub fn draft_on(conn: &Connection, user: i64, conv: i64) -> Result<Option<ImDraftRow>, AppError> {
    conn.query_row(
        "SELECT conversation_id, body, format, updated_at_utc FROM im_drafts \
         WHERE user_id = ?1 AND conversation_id = ?2",
        params![user, conv],
        draft_row,
    )
    .optional()
    .map_err(map_rusqlite)
}

/// Черновики одного пользователя, кроме бесед заявок: список читают Link и раздел «Чат»,
/// где таких бесед нет. Черновик заявки берут через [`draft_on`].
pub fn list_drafts_on(conn: &Connection, user: i64) -> Result<Vec<ImDraftRow>, AppError> {
    let mut st = conn
        .prepare(
            "SELECT d.conversation_id, d.body, d.format, d.updated_at_utc FROM im_drafts d \
             JOIN im_conversations c ON c.id = d.conversation_id AND c.kind <> 'request' \
             WHERE d.user_id = ?1 ORDER BY d.conversation_id",
        )
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map([user], draft_row)
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
    Ok(rows)
}

/// Допустимые темы Link (D-20); те же значения, что CHECK в V068.
pub const PREF_THEMES: [&str; 3] = ["system", "light", "dark"];
/// Какие уведомления показывать (D-19).
pub const PREF_NOTIF_KINDS: [&str; 2] = ["own", "system"];
/// Режим показа уведомления (D-19).
pub const PREF_NOTIF_MODES: [&str; 2] = ["timed", "sticky"];
/// Набор звуков уведомлений (V071); те же значения в `prefs.ts` и `link-app/src/sound.rs`.
pub const PREF_SOUND_SETS: [&str; 3] = ["bright", "soft", "bell"];

/// Оформление и настройки уведомлений Link одного пользователя.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkPrefsRow {
    pub direction: String,
    pub icon: i64,
    pub theme: String,
    pub notif_enabled: bool,
    pub notif_kind: String,
    pub notif_mode: String,
    pub notif_sound: bool,
    /// Прежнее общее поле реакций (старый Link); равно `notif_chat_reactions`.
    pub notif_reactions: bool,
    pub notif_sound_set: String,
    // Поводы по группам «Чат» и «Заявки» (V081, D-18).
    pub notif_chat_messages: bool,
    pub notif_chat_mentions: bool,
    pub notif_chat_reactions: bool,
    pub notif_req_messages: bool,
    pub notif_req_mentions: bool,
    pub notif_req_reactions: bool,
    pub notif_req_new: bool,
    pub notif_req_status: bool,
    pub notif_req_other: bool,
}

impl Default for LinkPrefsRow {
    fn default() -> Self {
        Self {
            direction: "A".to_string(),
            icon: 3,
            theme: "system".to_string(),
            notif_enabled: true,
            notif_kind: "own".to_string(),
            notif_mode: "sticky".to_string(),
            notif_sound: true,
            notif_reactions: true,
            notif_sound_set: "bright".to_string(),
            notif_chat_messages: true,
            notif_chat_mentions: true,
            notif_chat_reactions: true,
            notif_req_messages: true,
            notif_req_mentions: true,
            notif_req_reactions: true,
            notif_req_new: true,
            notif_req_status: true,
            notif_req_other: true,
        }
    }
}

/// Частичная запись настроек: пишутся только `Some`-поля.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrefsPatch {
    pub direction: Option<String>,
    pub icon: Option<i64>,
    pub theme: Option<String>,
    pub notif_enabled: Option<bool>,
    pub notif_kind: Option<String>,
    pub notif_mode: Option<String>,
    pub notif_sound: Option<bool>,
    /// Прежнее поле: ставит реакции обеих групп, если у группы нет своего значения.
    pub notif_reactions: Option<bool>,
    pub notif_sound_set: Option<String>,
    pub notif_chat_messages: Option<bool>,
    pub notif_chat_mentions: Option<bool>,
    pub notif_chat_reactions: Option<bool>,
    pub notif_req_messages: Option<bool>,
    pub notif_req_mentions: Option<bool>,
    pub notif_req_reactions: Option<bool>,
    pub notif_req_new: Option<bool>,
    pub notif_req_status: Option<bool>,
    pub notif_req_other: Option<bool>,
}

impl PrefsPatch {
    pub fn is_empty(&self) -> bool {
        *self == PrefsPatch::default()
    }
}

/// Настройки; без строки — умолчания.
pub fn prefs_get_on(conn: &Connection, user: i64) -> Result<LinkPrefsRow, AppError> {
    match conn.query_row(
        "SELECT direction, icon, theme, notif_enabled, notif_kind, notif_mode, notif_sound, \
         notif_reactions, notif_sound_set, \
         notif_chat_messages, notif_chat_mentions, notif_chat_reactions, \
         notif_req_messages, notif_req_mentions, notif_req_reactions, \
         notif_req_new, notif_req_status, notif_req_other \
         FROM link_user_prefs WHERE user_id = ?1",
        [user],
        |r| {
            Ok(LinkPrefsRow {
                direction: r.get(0)?,
                icon: r.get(1)?,
                theme: r.get(2)?,
                notif_enabled: r.get::<_, i64>(3)? != 0,
                notif_kind: r.get(4)?,
                notif_mode: r.get(5)?,
                notif_sound: r.get::<_, i64>(6)? != 0,
                notif_reactions: r.get::<_, i64>(7)? != 0,
                notif_sound_set: r.get(8)?,
                notif_chat_messages: r.get::<_, i64>(9)? != 0,
                notif_chat_mentions: r.get::<_, i64>(10)? != 0,
                notif_chat_reactions: r.get::<_, i64>(11)? != 0,
                notif_req_messages: r.get::<_, i64>(12)? != 0,
                notif_req_mentions: r.get::<_, i64>(13)? != 0,
                notif_req_reactions: r.get::<_, i64>(14)? != 0,
                notif_req_new: r.get::<_, i64>(15)? != 0,
                notif_req_status: r.get::<_, i64>(16)? != 0,
                notif_req_other: r.get::<_, i64>(17)? != 0,
            })
        },
    ) {
        Ok(v) => Ok(v),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(LinkPrefsRow::default()),
        Err(e) => Err(map_rusqlite(e)),
    }
}

/// Обновляет только переданные поля; значения проверяются по белому списку.
pub fn prefs_set_on(
    conn: &Connection,
    user: i64,
    patch: &PrefsPatch,
    now: i64,
) -> Result<(), AppError> {
    if let Some(d) = patch.direction.as_deref() {
        if !PREF_DIRECTIONS.contains(&d) {
            return Err(validation("direction", "Недопустимое направление"));
        }
    }
    if let Some(i) = patch.icon {
        if !(1..=3).contains(&i) {
            return Err(validation("icon", "Недопустимый значок"));
        }
    }
    if let Some(t) = patch.theme.as_deref() {
        if !PREF_THEMES.contains(&t) {
            return Err(validation("theme", "Недопустимая тема"));
        }
    }
    if let Some(k) = patch.notif_kind.as_deref() {
        if !PREF_NOTIF_KINDS.contains(&k) {
            return Err(validation("notifKind", "Недопустимый вид уведомлений"));
        }
    }
    if let Some(m) = patch.notif_mode.as_deref() {
        if !PREF_NOTIF_MODES.contains(&m) {
            return Err(validation("notifMode", "Недопустимый режим уведомлений"));
        }
    }
    if let Some(v) = patch.notif_sound_set.as_deref() {
        if !PREF_SOUND_SETS.contains(&v) {
            return Err(validation("notifSoundSet", "Недопустимый набор звуков"));
        }
    }
    let cur = prefs_get_on(conn, user)?;
    // Старый Link шлёт только notif_reactions: значение действует на обе группы. Запись группы
    // «Чат» ставит и старый столбец, чтобы старый Link видел тот же выбор (D-19).
    let chat_reactions = patch.notif_chat_reactions.or(patch.notif_reactions);
    let req_reactions = patch.notif_req_reactions.or(patch.notif_reactions);
    conn.execute(
        "INSERT INTO link_user_prefs (user_id, direction, icon, theme, notif_enabled, \
           notif_kind, notif_mode, notif_sound, notif_reactions, notif_sound_set, updated_at_utc, \
           notif_chat_messages, notif_chat_mentions, notif_chat_reactions, \
           notif_req_messages, notif_req_mentions, notif_req_reactions, \
           notif_req_new, notif_req_status, notif_req_other) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, \
           ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20) \
         ON CONFLICT (user_id) DO UPDATE SET direction = excluded.direction, \
           icon = excluded.icon, theme = excluded.theme, \
           notif_enabled = excluded.notif_enabled, notif_kind = excluded.notif_kind, \
           notif_mode = excluded.notif_mode, notif_sound = excluded.notif_sound, \
           notif_reactions = excluded.notif_reactions, \
           notif_sound_set = excluded.notif_sound_set, \
           notif_chat_messages = excluded.notif_chat_messages, \
           notif_chat_mentions = excluded.notif_chat_mentions, \
           notif_chat_reactions = excluded.notif_chat_reactions, \
           notif_req_messages = excluded.notif_req_messages, \
           notif_req_mentions = excluded.notif_req_mentions, \
           notif_req_reactions = excluded.notif_req_reactions, \
           notif_req_new = excluded.notif_req_new, \
           notif_req_status = excluded.notif_req_status, \
           notif_req_other = excluded.notif_req_other, \
           updated_at_utc = excluded.updated_at_utc",
        params![
            user,
            patch.direction.as_deref().unwrap_or(&cur.direction),
            patch.icon.unwrap_or(cur.icon),
            patch.theme.as_deref().unwrap_or(&cur.theme),
            i64::from(patch.notif_enabled.unwrap_or(cur.notif_enabled)),
            patch.notif_kind.as_deref().unwrap_or(&cur.notif_kind),
            patch.notif_mode.as_deref().unwrap_or(&cur.notif_mode),
            i64::from(patch.notif_sound.unwrap_or(cur.notif_sound)),
            i64::from(chat_reactions.unwrap_or(cur.notif_reactions)),
            patch
                .notif_sound_set
                .as_deref()
                .unwrap_or(&cur.notif_sound_set),
            now,
            i64::from(patch.notif_chat_messages.unwrap_or(cur.notif_chat_messages)),
            i64::from(patch.notif_chat_mentions.unwrap_or(cur.notif_chat_mentions)),
            i64::from(chat_reactions.unwrap_or(cur.notif_chat_reactions)),
            i64::from(patch.notif_req_messages.unwrap_or(cur.notif_req_messages)),
            i64::from(patch.notif_req_mentions.unwrap_or(cur.notif_req_mentions)),
            i64::from(req_reactions.unwrap_or(cur.notif_req_reactions)),
            i64::from(patch.notif_req_new.unwrap_or(cur.notif_req_new)),
            i64::from(patch.notif_req_status.unwrap_or(cur.notif_req_status)),
            i64::from(patch.notif_req_other.unwrap_or(cur.notif_req_other)),
        ],
    )
    .map_err(map_rusqlite)?;
    Ok(())
}

/// Заглушение беседы (D-01): у диалога и комнаты пишет `im_members.muted`, у беседы
/// заявки - `im_reader_state.muted`. Нет доступа — NotFound; повтор того же значения
/// безвреден.
pub fn mute_set_on(
    conn: &Connection,
    user: i64,
    conversation_id: i64,
    muted: bool,
) -> Result<(), AppError> {
    let kind = SqliteImRepository
        .conversation_row_on(conn, conversation_id)?
        .map(|c| c.kind);
    let n = match kind {
        Some(ConversationKind::Dialog | ConversationKind::Room | ConversationKind::Everyone) => {
            conn.execute(
                "UPDATE im_members SET muted = ?3 WHERE conversation_id = ?1 AND user_id = ?2",
                params![conversation_id, user, i64::from(muted)],
            )
            .map_err(map_rusqlite)?
        }
        Some(ConversationKind::Request) => {
            if access_on(conn, conversation_id, user)?.is_some() {
                conn.execute(
                    "INSERT INTO im_reader_state (conversation_id, user_id, muted) \
                     VALUES (?1, ?2, ?3) \
                     ON CONFLICT (conversation_id, user_id) DO UPDATE SET muted = excluded.muted",
                    params![conversation_id, user, i64::from(muted)],
                )
                .map_err(map_rusqlite)?
            } else {
                0
            }
        }
        Some(ConversationKind::Announcement) | None => 0,
    };
    if n == 0 {
        return Err(AppError::NotFound {
            entity: "im_conversation",
            id: conversation_id,
        });
    }
    Ok(())
}

/// D-18: предел «часто используемых» эмодзи на пользователя.
pub const EMOJI_RECENT_LIMIT: i64 = 24;

/// Учитывает использование эмодзи и обрезает список до `EMOJI_RECENT_LIMIT`.
///
/// Вытеснение — в том же порядке, что и список (IN-01): уходят наименее используемые, при
/// равенстве — давние. Только что использованное эмодзи не вытесняется никогда: иначе новое
/// (uses = 1) не могло бы попасть в заполненный список часто используемых и копить счёт.
pub fn emoji_use_on(conn: &Connection, user: i64, emoji: &str, now: i64) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO im_emoji_recent (user_id, emoji, uses, last_used_at_utc) \
         VALUES (?1, ?2, 1, ?3) \
         ON CONFLICT (user_id, emoji) DO UPDATE SET uses = uses + 1, \
           last_used_at_utc = excluded.last_used_at_utc",
        params![user, emoji, now],
    )
    .map_err(map_rusqlite)?;
    conn.execute(
        "DELETE FROM im_emoji_recent WHERE user_id = ?1 AND emoji IN ( \
           SELECT emoji FROM im_emoji_recent WHERE user_id = ?1 AND emoji <> ?3 \
           ORDER BY uses DESC, last_used_at_utc DESC, emoji LIMIT -1 OFFSET ?2)",
        params![user, EMOJI_RECENT_LIMIT - 1, emoji],
    )
    .map_err(map_rusqlite)?;
    Ok(())
}

/// Список по убыванию `uses`, затем `last_used_at_utc`; до `EMOJI_RECENT_LIMIT`.
pub fn emoji_recent_list_on(conn: &Connection, user: i64) -> Result<Vec<String>, AppError> {
    let mut st = conn
        .prepare(
            "SELECT emoji FROM im_emoji_recent WHERE user_id = ?1 \
             ORDER BY uses DESC, last_used_at_utc DESC, emoji LIMIT ?2",
        )
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map(params![user, EMOJI_RECENT_LIMIT], |r| r.get::<_, String>(0))
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
    Ok(rows)
}

/// D-14: «Убрать из списка» — только для вышедшего участника. `true`, если
/// метка поставлена этим вызовом; повтор метку не меняет.
pub fn hide_on(conn: &Connection, conv: i64, user: i64, now: i64) -> Result<bool, AppError> {
    let n = conn
        .execute(
            "UPDATE im_members SET hidden_at_utc = ?3 \
             WHERE conversation_id = ?1 AND user_id = ?2 \
               AND left_at_utc IS NOT NULL AND hidden_at_utc IS NULL",
            params![conv, user, now],
        )
        .map_err(map_rusqlite)?;
    Ok(n > 0)
}

/// Итог правки сообщения.
#[derive(Debug, Clone)]
pub struct EditOutcome {
    /// Строка после правки (при no-op - прежняя).
    pub row: super::im_sqlite::ImMessageRow,
    /// `false` - тело и вложения не изменились, `rev` не бампался.
    pub changed: bool,
    /// Набор файлов сообщения стал другим.
    pub files_changed: bool,
    /// Заявки, объединённые до Фазы 56, у которых исходная строка файла ушла в «Удалённые».
    pub sources: Vec<RequestAudience>,
}

/// MOP-01, D-01/D-02/D-07: правка своего текстового сообщения.
///
/// Порядок строго: проверки -> снимок прежней версии -> новый seq/rev -> запись тела
/// -> FTS -> вложения. `attachment_ids` - итоговый набор файлов документа: живые
/// вложения сообщения, которых в нём нет, помечаются удалёнными этим автором; новые берутся
/// из черновика этого автора в этой беседе (WR-03). Без ограничения по времени (D-01).
/// Убранный файл уходит и из «Вложений» заявок, объединённых до переноса
/// ([`merge_sources_on`]). В «Историю» каждой заявки пишется удаление; файл, удалённый из
/// «Вложений» раньше, второй записи не получает. Содержимое остаётся на диске до «Удалить
/// навсегда» (D-18, уточнение 2026-12-30).
#[allow(clippy::too_many_arguments)]
pub fn edit_message_on(
    conn: &Connection,
    conv: i64,
    message_id: i64,
    user_id: i64,
    body_json: &str,
    body_text: &str,
    attachment_ids: &[i64],
    tables_supported: bool,
    now: i64,
) -> Result<EditOutcome, AppError> {
    let repo = SqliteImRepository;
    let not_found = || AppError::NotFound {
        entity: "im_message",
        id: message_id,
    };
    let row = repo
        .get_message_on(conn, message_id)?
        .ok_or_else(not_found)?;
    // T-50-12: сообщение другой беседы неотличимо от несуществующего.
    if row.conversation_id != conv || row.deleted {
        return Err(not_found());
    }
    if row.kind != "text" || row.author_user_id != Some(user_id) {
        return Err(AppError::Forbidden);
    }
    // D-33 (S-CR-03): пересланная копия - снимок чужого содержимого (D-20) под подписью
    // «Переслано · автор: X»; правка подделала бы авторство. Удалить копию можно.
    if row.fwd_author_name.is_some() || row.fwd_author_user_id.is_some() {
        return Err(AppError::Forbidden);
    }
    // Ревью 54, WR-01: редактор клиента без поддержки таблиц молча отбрасывает узел `table`,
    // и сохранение стёрло бы таблицу автора. Такой правке отказ; клиент с признаком удалять
    // таблицу вправе.
    if !tables_supported && has_table(&row.body_json) && !has_table(body_json) {
        return Err(validation(
            "doc",
            "Сообщение с таблицей нельзя изменить в этой версии Link — обновите приложение",
        ));
    }
    let current: Vec<i64> = attachments_of_messages_on(conn, &[message_id])?
        .into_iter()
        .map(|a| a.id)
        .collect();
    let mut wanted: Vec<i64> = attachment_ids.to_vec();
    wanted.sort_unstable();
    wanted.dedup();
    // D-19: файл, удалённый из «Вложений» заявки, остаётся в документе плиткой «Файл
    // удалён». Заново его не берут из черновика, и правке текста он не мешает.
    let mut have = current.clone();
    have.extend(
        doc_attachment_ids(&row.body_json)
            .into_iter()
            .filter(|id| !current.contains(id)),
    );
    have.sort_unstable();
    if row.body_json == body_json && row.body_text == body_text && wanted == have {
        return Ok(EditOutcome {
            row,
            changed: false,
            files_changed: false,
            sources: Vec::new(),
        });
    }
    repo.snapshot_message_revision_on(conn, message_id, now)?;
    let rev = repo.bump_last_seq_on(conn, conv)?;
    conn.execute(
        "UPDATE im_messages SET body_json = ?2, body_text = ?3, rev = ?4, edited_at_utc = ?5 \
         WHERE id = ?1",
        params![message_id, body_json, body_text, rev, now],
    )
    .map_err(map_rusqlite)?;
    fts_update_on(conn, message_id, body_text)?;
    for aid in &wanted {
        if have.contains(aid) {
            continue;
        }
        if !claim_draft_attachment_on(conn, *aid, conv, user_id, message_id, now)? {
            return Err(validation("doc", "вложение недоступно"));
        }
    }
    let request_id = request_of_conversation_on(conn, conv)?;
    for aid in &current {
        if !wanted.contains(aid) {
            remove_file_by_edit_on(conn, *aid, request_id, message_id, user_id, now)?;
        }
    }
    // `have`, а не `current`: плитку файла, удалённого из «Вложений» раньше, тоже убрали правкой.
    let mut source_requests = BTreeSet::new();
    for aid in have.iter().filter(|id| !wanted.contains(id)) {
        let hash: Option<String> = conn
            .query_row(
                "SELECT content_hash FROM attachments \
                 WHERE id = ?1 AND parent_kind = 'im_message' AND parent_id = ?2",
                params![aid, message_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_rusqlite)?;
        if let Some(hash) = hash {
            for s in merge_sources_on(conn, *aid, Some(&hash))? {
                let request = Some(s.request_id);
                remove_file_by_edit_on(conn, s.id, request, message_id, user_id, now)?;
                source_requests.insert(s.request_id);
            }
        }
    }
    let row = repo
        .get_message_on(conn, message_id)?
        .ok_or_else(not_found)?;
    Ok(EditOutcome {
        row,
        changed: true,
        files_changed: wanted != have,
        sources: audiences_on(conn, source_requests)?,
    })
}

/// Файл убран правкой сообщения: строка помечается удалённой автором правки, в «Историю»
/// заявки `request_id` идёт запись (у беседы без заявки её нет). Уже удалённую строку не
/// трогает: кто и когда удалил, остаётся прежним.
fn remove_file_by_edit_on(
    conn: &Connection,
    attachment_id: i64,
    request_id: Option<i64>,
    message_id: i64,
    user_id: i64,
    now: i64,
) -> Result<(), AppError> {
    let removed =
        SqliteAttachmentRepository.soft_delete_on(conn, attachment_id, Some(user_id), now)?;
    if let Some(request_id) = request_id.filter(|_| removed) {
        SqliteAuditLogRepository.message_file_removed_on(
            conn,
            attachment_id,
            request_id,
            message_id,
            user_id,
            now,
        )?;
    }
    Ok(())
}

/// Итог удаления сообщения.
#[derive(Debug, Clone)]
pub struct DeleteOutcome {
    /// Строка после удаления (при повторе - прежняя, уже удалённая).
    pub row: super::im_sqlite::ImMessageRow,
    /// `false` - сообщение уже было удалено, `rev` не бампался.
    pub changed: bool,
}

/// MOP-02, D-05..D-09: удаление своего текстового сообщения.
///
/// Порядок строго: проверки -> снимок прежней версии -> новый seq/rev -> затирание
/// тела -> FTS -> реакции -> закреп. Вложения не трогаются (D-08). Повторное удаление
/// идемпотентно. Без ограничения по времени (D-05).
pub fn delete_message_on(
    conn: &Connection,
    conv: i64,
    message_id: i64,
    user_id: i64,
    now: i64,
) -> Result<DeleteOutcome, AppError> {
    let repo = SqliteImRepository;
    let not_found = || AppError::NotFound {
        entity: "im_message",
        id: message_id,
    };
    let row = repo
        .get_message_on(conn, message_id)?
        .ok_or_else(not_found)?;
    // T-50-19: сообщение другой беседы неотличимо от несуществующего.
    if row.conversation_id != conv {
        return Err(not_found());
    }
    if row.kind != "text" || row.author_user_id != Some(user_id) {
        return Err(AppError::Forbidden);
    }
    if row.deleted {
        return Ok(DeleteOutcome {
            row,
            changed: false,
        });
    }
    delete_message_core_on(conn, conv, message_id, user_id, now)
}

/// Общее ядро удаления: снимок прежней версии, новый seq/rev, затирание тела, FTS,
/// упоминания, реакции, закреп. Предусловия (беседа, вид, авторство или режим
/// расследования, «ещё не удалено») проверяет вызывающая обёртка. `deleted_by` пишется
/// в `deleted_by_user_id`: автор или администратор (Фаза 52, D-12).
fn delete_message_core_on(
    conn: &Connection,
    conv: i64,
    message_id: i64,
    deleted_by: i64,
    now: i64,
) -> Result<DeleteOutcome, AppError> {
    let repo = SqliteImRepository;
    let not_found = || AppError::NotFound {
        entity: "im_message",
        id: message_id,
    };
    repo.snapshot_message_revision_on(conn, message_id, now)?;
    let rev = repo.bump_last_seq_on(conn, conv)?;
    conn.execute(
        "UPDATE im_messages SET deleted_at_utc = ?2, deleted_by_user_id = ?3, rev = ?4, \
         body_json = ?5, body_text = '' WHERE id = ?1",
        params![
            message_id,
            now,
            deleted_by,
            rev,
            trackly_core::domain::im::EMPTY_DOC_JSON
        ],
    )
    .map_err(map_rusqlite)?;
    fts_delete_on(conn, message_id)?;
    // D-13: упоминания удалённого сообщения стираются, счётчики считаются без него.
    mentions_clear_on(conn, message_id)?;
    // D-13: непрочитанные реакции удалённого сообщения стираются.
    reactions_unread_clear_message_on(conn, message_id)?;
    conn.execute(
        "DELETE FROM im_reactions WHERE message_id = ?1",
        params![message_id],
    )
    .map_err(map_rusqlite)?;
    conn.execute(
        "UPDATE im_conversations SET pinned_message_id = NULL, pinned_by_user_id = NULL, \
         pinned_at_utc = NULL WHERE id = ?1 AND pinned_message_id = ?2",
        params![conv, message_id],
    )
    .map_err(map_rusqlite)?;
    let row = repo
        .get_message_on(conn, message_id)?
        .ok_or_else(not_found)?;
    Ok(DeleteOutcome { row, changed: true })
}

/// ADM-03, D-12: удаление чужого (или любого) неудалённого текстового сообщения
/// администратором в режиме расследования (режим проверяет сервис). Обычное мягкое
/// удаление: `deleted_by_user_id` - администратор. Автор и право писать в беседу НЕ
/// проверяются: работает в архивной комнате и в диалоге с отключённым собеседником.
pub fn delete_message_as_admin_on(
    conn: &Connection,
    conv: i64,
    message_id: i64,
    admin_user_id: i64,
    now: i64,
) -> Result<DeleteOutcome, AppError> {
    let repo = SqliteImRepository;
    let not_found = || AppError::NotFound {
        entity: "im_message",
        id: message_id,
    };
    let row = repo
        .get_message_on(conn, message_id)?
        .ok_or_else(not_found)?;
    // T-50-19: сообщение другой беседы неотличимо от несуществующего.
    if row.conversation_id != conv {
        return Err(not_found());
    }
    if row.kind != "text" {
        return Err(AppError::Forbidden);
    }
    if row.deleted {
        return Err(validation("message_id", "сообщение уже удалено"));
    }
    delete_message_core_on(conn, conv, message_id, admin_user_id, now)
}

/// Итог стирания сообщения навсегда.
#[derive(Debug, Clone)]
pub struct PurgeOutcome {
    /// Хеши файлов, на которые не осталось ни одной ссылки: вызывающий удаляет blob
    /// ПОСЛЕ коммита (при ошибке файла строки уже стёрты, остаток уберёт чистка сирот).
    pub hashes_to_remove: Vec<String>,
    /// У сообщения были файлы (в том числе убранные правкой) или записи «Истории» о них.
    pub had_files: bool,
    /// Другие заявки, у которых стёрта исходная строка файла или его имя в «Истории».
    pub sources: Vec<RequestAudience>,
    /// Сигнал членам беседы: исчезновение доходит дельтой по `rev`.
    pub effect: ImEffect,
}

/// Исходная строка файла сообщения у заявки, объединённой до Фазы 56.
struct MergeSource {
    id: i64,
    request_id: i64,
    hash: String,
}

/// Исходные строки файла сообщения у заявок, объединённых до Фазы 56.
///
/// Тогда объединение копировало файл новой строкой, а прежняя оставалась у поглощённой заявки.
/// Связь доказывает только журнал: запись о копии хранит `source_attachment_id`. Совпадения
/// содержимого мало: тот же файл человек мог приложить отдельно. Объединений могло быть
/// несколько, поэтому связь проходится до конца, даже если промежуточной строки уже нет.
/// `hash` - содержимое файла; `None`, если строка самого файла уже стёрта.
fn merge_sources_on(
    conn: &Connection,
    attachment_id: i64,
    hash: Option<&str>,
) -> Result<Vec<MergeSource>, AppError> {
    let mut st = conn
        .prepare_cached(
            "WITH RECURSIVE copied(id, source) AS MATERIALIZED ( \
               SELECT json_extract(payload_json, '$.attachment_id'), \
                      json_extract(payload_json, '$.source_attachment_id') \
                 FROM audit_log \
                WHERE entity_type = 'request' AND action = 'custom:attachment_added' \
                  AND CASE WHEN json_valid(payload_json) \
                           THEN json_extract(payload_json, '$.source_attachment_id') END \
                      IS NOT NULL), \
             chain(id) AS ( \
               SELECT source FROM copied WHERE id = ?1 \
               UNION SELECT c.source FROM copied c JOIN chain ON c.id = chain.id) \
             SELECT a.id, a.parent_id, a.content_hash \
               FROM attachments a JOIN chain ON chain.id = a.id \
              WHERE a.parent_kind = 'request' AND (?2 IS NULL OR a.content_hash = ?2) \
              ORDER BY a.id",
        )
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map(params![attachment_id, hash], |r| {
            Ok(MergeSource {
                id: r.get(0)?,
                request_id: r.get(1)?,
                hash: r.get(2)?,
            })
        })
        .map_err(map_rusqlite)?;
    rows.collect::<Result<_, _>>().map_err(map_rusqlite)
}

/// Стирает исходные строки файла ([`merge_sources_on`]), в том числе помеченные удалёнными;
/// возвращает стёртое.
fn drop_merge_sources_on(
    conn: &Connection,
    attachment_id: i64,
    hash: Option<&str>,
) -> Result<Vec<MergeSource>, AppError> {
    let sources = merge_sources_on(conn, attachment_id, hash)?;
    for s in &sources {
        SqliteAttachmentRepository.delete_row_on(conn, s.id)?;
    }
    Ok(sources)
}

/// Файлы сообщения заявки, убранные правкой и уже стёртые Администратором из «Удалённых»: их
/// строк нет, а исходные у объединённых заявок могли остаться.
fn edited_out_and_purged_on(conn: &Connection, message_id: i64) -> Result<Vec<i64>, AppError> {
    let Some(files) = request_message_files_on(conn, message_id)? else {
        return Ok(Vec::new());
    };
    let Some(moved_at) = super::request_chat::migrated_at_on(conn)? else {
        return Ok(Vec::new());
    };
    let mut st = conn
        .prepare_cached(
            "SELECT json_extract(payload_json, '$.attachment_id') FROM audit_log \
              WHERE entity_type = 'request' AND action = 'custom:attachment_purged' \
                AND created_at_utc >= ?2 \
                AND CASE WHEN json_valid(payload_json) \
                         THEN json_extract(payload_json, '$.message_id') END = ?1",
        )
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map(params![message_id, moved_at], |r| r.get(0))
        .map_err(map_rusqlite)?;
    let mut ids: Vec<i64> = rows.collect::<Result<_, _>>().map_err(map_rusqlite)?;
    ids.retain(|id| !files.file_ids.contains(id));
    Ok(ids)
}

/// Адресаты сигнала о «Вложениях» этих заявок; у удалённой заявки их нет.
fn audiences_on(
    conn: &Connection,
    requests: BTreeSet<i64>,
) -> Result<Vec<RequestAudience>, AppError> {
    let mut out = Vec::new();
    for request_id in requests {
        if let Some(p) = request_parent_on(conn, Some(request_id))? {
            out.push(RequestAudience {
                request_id,
                requested_by_user_id: p.requested_by,
                participant_user_ids: p.participants,
            });
        }
    }
    Ok(out)
}

/// ADM-03, D-10, D-11, D-13: стирание уже удалённого сообщения навсегда.
///
/// Строка остаётся надгробием (`purged_at_utc`, новый `rev`, обнулённые автор, клиентский
/// id, пересылка и ответ), чтобы исчезновение дошло до клиентов дельтой. Снимок ревизии
/// здесь НЕ делается: он сохранил бы текст. Версии сообщения, поисковая запись и все
/// строки вложений (живые и убранные правкой) удаляются безвозвратно; копии пересылки
/// живут своими строками, поэтому файл подлежит удалению только при нуле ссылок. Вместе с
/// файлом уходят его исходные строки у заявок, объединённых до переноса ([`merge_sources_on`]).
/// Имена файлов сообщения стираются из «Истории» заявок, сами записи остаются
/// (`SqliteAuditLogRepository::erase_message_file_names_on`).
///
/// У перенесённого сообщения заявки текст стирается и в исходной строке `chat_messages`
/// (Фаза 56, D-31): это единственная запись в старые таблицы после переноса. Если старое
/// сообщение было разделено на части, исходный текст стирает любая из них.
/// Без собственной транзакции: вызывается внутри транзакции единственного писателя.
pub fn purge_message_on(
    conn: &Connection,
    conv: i64,
    mid: i64,
    now: i64,
) -> Result<PurgeOutcome, AppError> {
    let repo = SqliteImRepository;
    let not_found = || AppError::NotFound {
        entity: "im_message",
        id: mid,
    };
    let row = repo.get_message_on(conn, mid)?.ok_or_else(not_found)?;
    // T-50-19: сообщение другой беседы неотличимо от несуществующего.
    if row.conversation_id != conv {
        return Err(not_found());
    }
    if !row.deleted {
        return Err(validation(
            "message_id",
            "стереть навсегда можно только удалённое сообщение",
        ));
    }
    if row.purged {
        return Err(validation("message_id", "сообщение уже стёрто"));
    }
    let files: Vec<(i64, String)> = {
        let mut st = conn
            .prepare(
                "SELECT id, content_hash FROM attachments \
                 WHERE parent_kind = 'im_message' AND parent_id = ?1 ORDER BY content_hash",
            )
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map([mid], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)?
    };
    // Состав сообщения читается, пока целы его версии.
    let purged_before = edited_out_and_purged_on(conn, mid)?;
    let rev = repo.bump_last_seq_on(conn, conv)?;
    conn.execute(
        "UPDATE im_messages SET purged_at_utc = ?2, author_user_id = NULL, \
         client_msg_id = NULL, fwd_author_user_id = NULL, fwd_author_name = NULL, \
         reply_to_id = NULL, rev = ?3 WHERE id = ?1",
        params![mid, now, rev],
    )
    .map_err(map_rusqlite)?;
    conn.execute(
        "DELETE FROM im_message_revisions WHERE message_id = ?1",
        params![mid],
    )
    .map_err(map_rusqlite)?;
    fts_delete_on(conn, mid)?;
    fts_compact_on(conn)?;
    conn.execute(
        "DELETE FROM im_message_reads WHERE message_id = ?1",
        params![mid],
    )
    .map_err(map_rusqlite)?;
    // D-31. Номера старых и новых сообщений пересекаются: только через legacy_chat_id.
    conn.execute(
        "UPDATE chat_messages SET body = '' \
         WHERE id = (SELECT legacy_chat_id FROM im_messages WHERE id = ?1)",
        params![mid],
    )
    .map_err(map_rusqlite)?;
    let mut sources = Vec::new();
    for (id, hash) in &files {
        SqliteAuditLogRepository.mark_message_file_on(conn, *id, mid)?;
        sources.extend(drop_merge_sources_on(conn, *id, Some(hash))?);
    }
    for id in purged_before {
        sources.extend(drop_merge_sources_on(conn, id, None)?);
    }
    let mut source_requests: BTreeSet<i64> = sources.iter().map(|s| s.request_id).collect();
    conn.execute(
        "DELETE FROM attachments WHERE parent_kind = 'im_message' AND parent_id = ?1",
        params![mid],
    )
    .map_err(map_rusqlite)?;
    let mut had_files = !files.is_empty();
    // У бесед без заявки записей «Истории» нет.
    if let Some(request_id) = repo
        .conversation_row_on(conn, conv)?
        .and_then(|c| c.request_id)
    {
        let ids: Vec<i64> = files.iter().map(|(id, _)| *id).collect();
        let mut erased = SqliteAuditLogRepository.erase_message_file_names_on(conn, mid, &ids)?;
        had_files |= erased.remove(&request_id);
        source_requests.extend(erased);
        source_requests.remove(&request_id);
    }
    let hashes: BTreeSet<String> = files
        .into_iter()
        .map(|(_, hash)| hash)
        .chain(sources.into_iter().map(|s| s.hash))
        .collect();
    let mut hashes_to_remove = Vec::new();
    for h in hashes {
        if SqliteAttachmentRepository.count_by_hash_on(conn, &h, None)? == 0 {
            hashes_to_remove.push(h);
        }
    }
    Ok(PurgeOutcome {
        hashes_to_remove,
        had_files,
        sources: audiences_on(conn, source_requests)?,
        effect: effect_on(conn, conv)?,
    })
}

/// Итог установки реакции.
#[derive(Debug, Clone)]
pub struct ReactOutcome {
    /// Строка сообщения после операции.
    pub row: super::im_sqlite::ImMessageRow,
    /// `false` - состояние уже было нужным, `rev` не бампался.
    pub changed: bool,
}

/// MOP-03, D-11, D-12, D-14: идемпотентная установка/снятие реакции.
///
/// Порядок: проверки -> (при реальном изменении) снимок -> новый seq/rev ->
/// `rev` сообщения -> строка реакции -> лимит D-14 -> счётчик «частых» (D-12).
/// Всё в транзакции единственного писателя, поэтому лимит не гонится.
#[allow(clippy::too_many_arguments)] // раскладка параметров одной операции записи, как у соседей
pub fn react_on(
    conn: &Connection,
    conv: i64,
    message_id: i64,
    user_id: i64,
    emoji: &str,
    present: bool,
    window: &trackly_core::domain::im::VisibleWindow,
    now: i64,
) -> Result<ReactOutcome, AppError> {
    let repo = SqliteImRepository;
    let not_found = || AppError::NotFound {
        entity: "im_message",
        id: message_id,
    };
    let row = repo
        .get_message_on(conn, message_id)?
        .ok_or_else(not_found)?;
    if row.conversation_id != conv
        || !repo.message_live_in_window_on(conn, conv, message_id, window)?
    {
        return Err(not_found());
    }
    if row.kind != "text" {
        return Err(AppError::Forbidden);
    }
    let exists: bool = conn
        .query_row(
            "SELECT 1 FROM im_reactions WHERE message_id = ?1 AND user_id = ?2 AND emoji = ?3",
            params![message_id, user_id, emoji],
            |_| Ok(()),
        )
        .map(|_| true)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(false),
            e => Err(map_rusqlite(e)),
        })?;
    if exists == present {
        return Ok(ReactOutcome {
            row,
            changed: false,
        });
    }
    repo.snapshot_message_revision_on(conn, message_id, now)?;
    let rev = repo.bump_last_seq_on(conn, conv)?;
    conn.execute(
        "UPDATE im_messages SET rev = ?2 WHERE id = ?1",
        params![message_id, rev],
    )
    .map_err(map_rusqlite)?;
    if present {
        conn.execute(
            "INSERT INTO im_reactions (message_id, user_id, emoji, rev, created_at_utc) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![message_id, user_id, emoji, rev, now],
        )
        .map_err(map_rusqlite)?;
        // D-14: сверх лимита молча снимаются самые старые (минимальный id).
        conn.execute(
            "DELETE FROM im_reactions WHERE id IN ( \
               SELECT id FROM im_reactions WHERE message_id = ?1 AND user_id = ?2 \
               ORDER BY id DESC LIMIT -1 OFFSET ?3)",
            params![message_id, user_id, REACTIONS_PER_USER_MAX],
        )
        .map_err(map_rusqlite)?;
        emoji_use_on(conn, user_id, emoji, now)?;
        // D-07: чужая реакция на сообщение владельца - непрочитанная реакция владельцу.
        // Учёт не зависит от настройки «Уведомлять о реакциях» (D-10, D-31).
        let allowed = personal_allowed_on(conn, conv)?;
        if let Some(owner) = row.author_user_id.filter(|o| {
            *o != user_id && !row.deleted && allowed.as_ref().is_none_or(|a| a.contains(o))
        }) {
            conn.execute(
                "INSERT OR IGNORE INTO im_reaction_unread \
                 (message_id, owner_user_id, conversation_id, seq, reactor_user_id, emoji, created_at_utc) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![message_id, owner, conv, row.seq, user_id, emoji, now],
            )
            .map_err(map_rusqlite)?;
        }
        // D-14: сверх лимита снятые реакции уносят и свои строки непрочитанных.
        conn.execute(
            "DELETE FROM im_reaction_unread WHERE message_id = ?1 AND reactor_user_id = ?2 \
             AND emoji NOT IN (SELECT emoji FROM im_reactions WHERE message_id = ?1 AND user_id = ?2)",
            params![message_id, user_id],
        )
        .map_err(map_rusqlite)?;
    } else {
        conn.execute(
            "DELETE FROM im_reactions WHERE message_id = ?1 AND user_id = ?2 AND emoji = ?3",
            params![message_id, user_id, emoji],
        )
        .map_err(map_rusqlite)?;
        // D-13: снятие реакции стирает её строку непрочитанных.
        conn.execute(
            "DELETE FROM im_reaction_unread WHERE message_id = ?1 AND reactor_user_id = ?2 AND emoji = ?3",
            params![message_id, user_id, emoji],
        )
        .map_err(map_rusqlite)?;
    }
    let row = repo
        .get_message_on(conn, message_id)?
        .ok_or_else(not_found)?;
    Ok(ReactOutcome { row, changed: true })
}

/// Итог закрепления/открепления сообщения.
#[derive(Debug, Clone, Copy)]
pub struct PinOutcome {
    /// `false` - состояние уже было нужным, seq не бампался.
    pub changed: bool,
}

/// MOP-07, D-15, D-17: закрепление (`Some`) или открепление (`None`) сообщения.
///
/// Закрепить можно живое текстовое сообщение из окна `window`; новое заменяет прежнее,
/// повтор того же - без изменений и без второй системной строки. Открепление строки
/// не порождает, но бампит `last_seq`, чтобы `im_sync` доставил сводку без плашки.
pub fn pin_message_on(
    conn: &Connection,
    conv: i64,
    message_id: Option<i64>,
    actor_id: i64,
    window: &trackly_core::domain::im::VisibleWindow,
    now: i64,
) -> Result<PinOutcome, AppError> {
    let repo = SqliteImRepository;
    let current = repo.pinned_of_on(conn, conv)?.map(|p| p.0);
    let Some(message_id) = message_id else {
        if current.is_none() {
            return Ok(PinOutcome { changed: false });
        }
        repo.bump_last_seq_on(conn, conv)?;
        conn.execute(
            "UPDATE im_conversations SET pinned_message_id = NULL, pinned_by_user_id = NULL, \
             pinned_at_utc = NULL WHERE id = ?1",
            params![conv],
        )
        .map_err(map_rusqlite)?;
        return Ok(PinOutcome { changed: true });
    };
    let not_found = || AppError::NotFound {
        entity: "im_message",
        id: message_id,
    };
    let row = repo
        .get_message_on(conn, message_id)?
        .ok_or_else(not_found)?;
    // T-50-32: сообщение другой беседы неотличимо от несуществующего.
    if row.conversation_id != conv
        || !repo.message_live_in_window_on(conn, conv, message_id, window)?
    {
        return Err(not_found());
    }
    if row.kind != "text" {
        return Err(AppError::Forbidden);
    }
    if current == Some(message_id) {
        return Ok(PinOutcome { changed: false });
    }
    conn.execute(
        "UPDATE im_conversations SET pinned_message_id = ?2, pinned_by_user_id = ?3, \
         pinned_at_utc = ?4 WHERE id = ?1",
        params![conv, message_id, actor_id, now],
    )
    .map_err(map_rusqlite)?;
    push_system_on(
        conn,
        conv,
        ImSystemEvent::MessagePinned,
        Some(actor_id),
        Some(actor_id),
        now,
    )?;
    Ok(PinOutcome { changed: true })
}

/// Итог пересылки в одну беседу.
#[derive(Debug, Clone)]
pub struct ForwardCopy {
    /// Строка копии (или прежняя при повторе).
    pub row: super::im_sqlite::ImMessageRow,
    /// `true` - копия с таким `client_msg_id` уже была, ничего не записано.
    pub replay: bool,
}

/// Вложения ЭФФЕКТИВНОГО документа источника копируются новыми строками `attachments`
/// с тем же `content_hash` (D-21). Набор - из документа, а не из текущей таблицы
/// (S-CR-02, D-30): у вышедшего документ - снимок на `left_seq`, поэтому файл,
/// добавленный правкой после выхода, в копию не попадает, а убранный правкой позже
/// (строка с `deleted_at_utc`) - копируется. Родитель ставится позже, когда известен
/// id копии. Возвращает карту «старый id -> новый id».
fn copy_attachments_on(
    conn: &Connection,
    src: &super::im_sqlite::ImMessageRow,
    caller: i64,
    now: i64,
) -> Result<std::collections::HashMap<i64, i64>, AppError> {
    let wanted = doc_attachment_ids(&src.body_json);
    let mut map = std::collections::HashMap::new();
    if wanted.is_empty() {
        return Ok(map);
    }
    let marks = vec!["?"; wanted.len()].join(",");
    // У заявки `deleted_at_utc` при живой ссылке в документе значит «удалён из «Вложений»»
    // (D-19): пересылка не должна его воскресить.
    let live_only = if request_of_conversation_on(conn, src.conversation_id)?.is_some() {
        " AND deleted_at_utc IS NULL"
    } else {
        ""
    };
    let mut st = conn
        .prepare(&format!(
            "SELECT id, original_name, mime, size_bytes, content_hash FROM attachments \
             WHERE parent_kind = 'im_message' AND parent_id = ? AND id IN ({marks}){live_only} \
             ORDER BY id"
        ))
        .map_err(map_rusqlite)?;
    let mut vals: Vec<i64> = Vec::with_capacity(wanted.len() + 1);
    vals.push(src.id);
    vals.extend(wanted);
    let src: Vec<(i64, String, String, i64, String)> = st
        .query_map(rusqlite::params_from_iter(vals.iter()), |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .map_err(map_rusqlite)?
        .collect::<Result<_, _>>()
        .map_err(map_rusqlite)?;
    for (old, name, mime, size, hash) in src {
        conn.execute(
            "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes, \
             content_hash, uploaded_by_user_id, created_at_utc) \
             VALUES ('im_message', 0, ?1, ?2, ?3, ?4, ?5, ?6)",
            params![name, mime, size, hash, caller, now],
        )
        .map_err(map_rusqlite)?;
        map.insert(old, conn.last_insert_rowid());
    }
    Ok(map)
}

/// MOP-06, D-19..D-22: независимая копия сообщения в беседу `target_conv`.
///
/// `src` - ЭФФЕКТИВНОЕ для вызывающего содержимое источника (окно и снимок на
/// `left_seq` уже применены сервисом). `fwd_author_*` - исходный автор: у уже
/// пересланного сообщения остаётся прежним, вложенности нет. Упоминания не
/// пересчитываются и права на «@все» не проверяются: копия инертна (D-22), признак -
/// `fwd_author_user_id IS NOT NULL` либо непустое `fwd_author_name`.
/// Проверка права записи в цель - на вызывающем.
#[allow(clippy::too_many_arguments)]
pub fn forward_copy_on(
    conn: &Connection,
    src: &super::im_sqlite::ImMessageRow,
    src_author_name: &str,
    target_conv: i64,
    caller_id: i64,
    client_msg_id: &str,
    now: i64,
) -> Result<ForwardCopy, AppError> {
    let repo = SqliteImRepository;
    let new_row = |id: i64| -> Result<super::im_sqlite::ImMessageRow, AppError> {
        repo.get_message_on(conn, id)?.ok_or(AppError::NotFound {
            entity: "im_message",
            id,
        })
    };
    let (fwd_user, fwd_name): (Option<i64>, String) = match &src.fwd_author_name {
        Some(n) => (src.fwd_author_user_id, n.clone()),
        None => (src.author_user_id, src_author_name.to_string()),
    };
    if let Some(existing) =
        repo.find_by_client_id_on(conn, target_conv, caller_id, client_msg_id)?
    {
        // S-WR-04: повтор - только копия ЭТОГО источника: та же подпись исходного
        // автора, тот же текст и число файлов (у удалённой копии - только подпись).
        // Обычное сообщение или копия другого источника с тем же id - отказ, а не
        // молчаливый `replay` с чужой строкой. Изменение источника между отправкой и
        // повтором тоже даёт отказ: копия уже есть, второй она не станет.
        let same_source = existing.fwd_author_name.as_deref() == Some(fwd_name.as_str())
            && existing.fwd_author_user_id == fwd_user
            && (existing.deleted
                || (existing.body_text == src.body_text
                    && doc_attachment_ids(&existing.body_json).len()
                        == doc_attachment_ids(&src.body_json).len()));
        if !same_source {
            return Err(validation("client_msg_id", "идентификатор уже использован"));
        }
        return Ok(ForwardCopy {
            row: existing,
            replay: true,
        });
    }
    let map = copy_attachments_on(conn, src, caller_id, now)?;
    let remapped = trackly_core::domain::im_doc::remap_attachment_ids(&src.body_json, &|id| {
        map.get(&id).copied()
    })
    .map_err(|_| validation("doc", "вложение недоступно"))?;
    let seq = repo.bump_last_seq_on(conn, target_conv)?;
    let id = repo.insert_message_on(
        conn,
        &ImMessageNew {
            conversation_id: target_conv,
            seq,
            rev: seq,
            kind: "text",
            author_user_id: Some(caller_id),
            client_msg_id: Some(client_msg_id),
            body_json: &remapped.canonical_json,
            body_text: &remapped.plain_text,
            created_at_utc: now,
            fwd_author_user_id: fwd_user,
            fwd_author_name: Some(&fwd_name),
        },
    )?;
    for new_id in map.values() {
        conn.execute(
            "UPDATE attachments SET parent_id = ?1 \
             WHERE id = ?2 AND parent_kind = 'im_message' AND parent_id = 0",
            params![id, new_id],
        )
        .map_err(map_rusqlite)?;
    }
    Ok(ForwardCopy {
        row: new_row(id)?,
        replay: false,
    })
}

/// Кому доставлены упоминания сообщения (`0` = «@все»).
pub fn mention_user_ids_on(conn: &Connection, message_id: i64) -> Result<Vec<i64>, AppError> {
    let mut st = conn
        .prepare("SELECT user_id FROM im_mentions WHERE message_id = ?1")
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map([message_id], |r| r.get(0))
        .map_err(map_rusqlite)?;
    rows.collect::<Result<_, _>>().map_err(map_rusqlite)
}

/// G2: приводит список отсутствующих упомянутых сообщения к `absent`. Оставшиеся
/// строки не трогаются (отметка «скрыто» сохраняется), лишние удаляются.
pub fn mention_absent_replace_on(
    conn: &Connection,
    message_id: i64,
    conversation_id: i64,
    absent: &[i64],
) -> Result<(), AppError> {
    let mut st = conn
        .prepare("SELECT user_id FROM im_mention_absent WHERE message_id = ?1")
        .map_err(map_rusqlite)?;
    let have: Vec<i64> = st
        .query_map([message_id], |r| r.get(0))
        .map_err(map_rusqlite)?
        .collect::<Result<_, _>>()
        .map_err(map_rusqlite)?;
    for uid in have.iter().filter(|u| !absent.contains(u)) {
        conn.execute(
            "DELETE FROM im_mention_absent WHERE message_id = ?1 AND user_id = ?2",
            params![message_id, uid],
        )
        .map_err(map_rusqlite)?;
    }
    for uid in absent {
        conn.execute(
            "INSERT INTO im_mention_absent (message_id, conversation_id, user_id) \
             VALUES (?1, ?2, ?3) ON CONFLICT (message_id, user_id) DO NOTHING",
            params![message_id, conversation_id, uid],
        )
        .map_err(map_rusqlite)?;
    }
    Ok(())
}

/// G2: сколько новейших сообщений с пометкой отдаётся отправителю (T-55.1-38).
pub const MENTION_NOTICES_MAX: i64 = 500;

/// G2: пометки отправителя в беседе - `(message_id, ФИО отсутствующих)`, сообщения по
/// возрастанию seq. Сообщение видно, пока хоть одна его строка не скрыта; тогда
/// отдаётся весь список, ФИО по алфавиту. Только живые сообщения самого `author`.
pub fn mention_absent_notices_on(
    conn: &Connection,
    author: i64,
    conversation_id: i64,
) -> Result<Vec<(i64, Vec<String>)>, AppError> {
    let mut st = conn
        .prepare(
            "SELECT a.message_id, u.full_name FROM \
             (SELECT m.id AS id, m.seq AS seq FROM im_messages m \
               WHERE m.conversation_id = ?1 AND m.author_user_id = ?2 \
                 AND m.deleted_at_utc IS NULL \
                 AND EXISTS (SELECT 1 FROM im_mention_absent v \
                              WHERE v.message_id = m.id AND v.hidden_at_utc IS NULL) \
               ORDER BY m.seq DESC LIMIT ?3) s \
             JOIN im_mention_absent a ON a.message_id = s.id \
             JOIN users u ON u.id = a.user_id \
             ORDER BY s.seq, u.full_name, u.id",
        )
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map(params![conversation_id, author, MENTION_NOTICES_MAX], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(map_rusqlite)?;
    let mut out: Vec<(i64, Vec<String>)> = Vec::new();
    for row in rows {
        let (message_id, name) = row.map_err(map_rusqlite)?;
        match out.last_mut() {
            Some((id, names)) if *id == message_id => names.push(name),
            _ => out.push((message_id, vec![name])),
        }
    }
    Ok(out)
}

/// G2 «Скрыть»: отмечает все строки пометки сообщения. Сообщение обязано быть живым
/// сообщением `author` в этой беседе, иначе `NotFound`. `true`, если строки изменились.
pub fn mention_absent_dismiss_on(
    conn: &Connection,
    author: i64,
    conversation_id: i64,
    message_id: i64,
    now: i64,
) -> Result<bool, AppError> {
    let own: Option<i64> = conn
        .query_row(
            "SELECT id FROM im_messages WHERE id = ?1 AND conversation_id = ?2 \
             AND author_user_id = ?3 AND deleted_at_utc IS NULL",
            params![message_id, conversation_id, author],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite)?;
    if own.is_none() {
        return Err(AppError::NotFound {
            entity: "im_message",
            id: message_id,
        });
    }
    let n = conn
        .execute(
            "UPDATE im_mention_absent SET hidden_at_utc = ?2 \
             WHERE message_id = ?1 AND hidden_at_utc IS NULL",
            params![message_id, now],
        )
        .map_err(map_rusqlite)?;
    Ok(n > 0)
}

/// Phase 51 (ALR-05, D-06): приводит упоминания сообщения к `desired`
/// (`0` = «@все»). Новые строки получают `rev`, исчезнувшие удаляются,
/// неизменные не трогаются. Возвращает ровно добавленных.
pub fn mentions_replace_on(
    conn: &Connection,
    message_id: i64,
    conversation_id: i64,
    seq: i64,
    rev: i64,
    desired: &[i64],
    now: i64,
) -> Result<Vec<i64>, AppError> {
    let mut want: Vec<i64> = desired.to_vec();
    want.sort_unstable();
    want.dedup();
    let have = mention_user_ids_on(conn, message_id)?;
    for uid in &have {
        if !want.contains(uid) {
            conn.execute(
                "DELETE FROM im_mentions WHERE message_id = ?1 AND user_id = ?2",
                params![message_id, uid],
            )
            .map_err(map_rusqlite)?;
            // R-WR-04: упоминание снято правкой - непросмотренная метка исчезает вместе с ним.
            conn.execute(
                "DELETE FROM im_mention_unread WHERE message_id = ?1 AND user_id = ?2",
                params![message_id, uid],
            )
            .map_err(map_rusqlite)?;
        }
    }
    let mut added = Vec::new();
    for uid in want {
        if have.contains(&uid) {
            continue;
        }
        conn.execute(
            "INSERT INTO im_mentions (message_id, conversation_id, seq, user_id, rev, created_at_utc) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![message_id, conversation_id, seq, uid, rev, now],
        )
        .map_err(map_rusqlite)?;
        added.push(uid);
    }
    Ok(added)
}

/// Удаляет все упоминания сообщения (D-13).
pub fn mentions_clear_on(conn: &Connection, message_id: i64) -> Result<(), AppError> {
    conn.execute(
        "DELETE FROM im_mentions WHERE message_id = ?1",
        params![message_id],
    )
    .map_err(map_rusqlite)?;
    conn.execute(
        "DELETE FROM im_mention_unread WHERE message_id = ?1",
        params![message_id],
    )
    .map_err(map_rusqlite)?;
    conn.execute(
        "DELETE FROM im_mention_absent WHERE message_id = ?1",
        params![message_id],
    )
    .map_err(map_rusqlite)?;
    Ok(())
}

/// Где строка участника членства не означает (комната «для всех») или её нет вовсе
/// (заявка), личные поводы (упоминание, реакция) пишутся только тем, кому доставляются
/// события: вышедшему, негодному и потерявшему доступ они не заводятся. `None` -
/// ограничения нет.
fn personal_allowed_on(conn: &Connection, conv: i64) -> Result<Option<Vec<i64>>, AppError> {
    let kind = SqliteImRepository
        .conversation_row_on(conn, conv)?
        .map(|c| c.kind);
    match kind {
        Some(ConversationKind::Everyone | ConversationKind::Request) => {
            Ok(Some(recipients_on(conn, conv)?))
        }
        Some(
            ConversationKind::Dialog | ConversationKind::Room | ConversationKind::Announcement,
        )
        | None => Ok(None),
    }
}

/// Фаза 52 (R-WR-04): правка добавила упоминание пользователей `added` (id > 0, «@все»
/// не учитывается). Тем из них, кто активный участник беседы, не автор и уже прочитал
/// сообщение (`seq <= last_read_seq`, `seq >= visible_from_seq`), пишется строка
/// `im_mention_unread`; остальным обычный счёт по seq работает сам. В заявке вместо
/// членства - доступ, а прочитано либо по курсору `im_reader_state`, либо поимённо
/// (`im_message_reads`). Возвращает число записанных строк.
pub fn mention_unread_record_on(
    conn: &Connection,
    conversation_id: i64,
    message_id: i64,
    seq: i64,
    rev: i64,
    author_user_id: Option<i64>,
    added: &[i64],
) -> Result<usize, AppError> {
    let kind = SqliteImRepository
        .conversation_row_on(conn, conversation_id)?
        .map(|c| c.kind);
    let already_read = match kind {
        Some(ConversationKind::Request) => {
            "INSERT OR IGNORE INTO im_mention_unread \
             (conversation_id, user_id, message_id, rev) \
             SELECT ?1, ?2, ?3, ?4 \
              WHERE EXISTS (SELECT 1 FROM im_reader_state \
                             WHERE conversation_id = ?1 AND user_id = ?2 \
                               AND last_read_seq >= ?5) \
                 OR EXISTS (SELECT 1 FROM im_message_reads \
                             WHERE message_id = ?3 AND user_id = ?2)"
        }
        Some(
            ConversationKind::Dialog
            | ConversationKind::Room
            | ConversationKind::Everyone
            | ConversationKind::Announcement,
        )
        | None => {
            "INSERT OR IGNORE INTO im_mention_unread \
             (conversation_id, user_id, message_id, rev) \
             SELECT ?1, ?2, ?3, ?4 FROM im_members \
              WHERE conversation_id = ?1 AND user_id = ?2 AND left_at_utc IS NULL \
                AND last_read_seq >= ?5 AND visible_from_seq <= ?5"
        }
    };
    let allowed = personal_allowed_on(conn, conversation_id)?;
    let mut n = 0;
    for uid in added {
        if *uid <= 0 || Some(*uid) == author_user_id {
            continue;
        }
        if allowed.as_ref().is_some_and(|a| !a.contains(uid)) {
            continue;
        }
        n += conn
            .execute(
                already_read,
                params![conversation_id, uid, message_id, rev, seq],
            )
            .map_err(map_rusqlite)?;
    }
    Ok(n)
}

/// Фаза 52 (R-WR-04): `im_mentions_seen` - читатель увидел упоминания от правок беседы;
/// стираются только его строки в этой беседе. Возвращает число стёртых строк.
pub fn mentions_seen_on(
    conn: &Connection,
    user_id: i64,
    conversation_id: i64,
) -> Result<usize, AppError> {
    conn.execute(
        "DELETE FROM im_mention_unread WHERE user_id = ?1 AND conversation_id = ?2",
        params![user_id, conversation_id],
    )
    .map_err(map_rusqlite)
}

/// Удаляет все непрочитанные реакции сообщения (D-13).
pub fn reactions_unread_clear_message_on(
    conn: &Connection,
    message_id: i64,
) -> Result<(), AppError> {
    conn.execute(
        "DELETE FROM im_reaction_unread WHERE message_id = ?1",
        params![message_id],
    )
    .map_err(map_rusqlite)?;
    Ok(())
}

/// Потолок messageIds одного вызова `im_reactions_seen` (T-51-10-02).
pub const REACTIONS_SEEN_MAX: usize = 200;

/// Phase 51 (D-08): владелец увидел реакции на свои сообщения беседы - стираются
/// только его строки в этой беседе. Возвращает число стёртых строк.
pub fn reactions_seen_on(
    conn: &Connection,
    owner: i64,
    conversation_id: i64,
    message_ids: &[i64],
) -> Result<usize, AppError> {
    if message_ids.len() > REACTIONS_SEEN_MAX {
        return Err(validation(
            "messageIds",
            "слишком много сообщений за один вызов",
        ));
    }
    let mut n = 0;
    for id in message_ids {
        // T-51-10-01: чужое сообщение и сообщение другой беседы неотличимы от несуществующего.
        let own: bool = conn
            .query_row(
                "SELECT 1 FROM im_messages WHERE id = ?1 AND conversation_id = ?2 \
                 AND author_user_id = ?3",
                params![id, conversation_id, owner],
                |_| Ok(()),
            )
            .map(|_| true)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(false),
                e => Err(map_rusqlite(e)),
            })?;
        if !own {
            return Err(AppError::NotFound {
                entity: "im_message",
                id: *id,
            });
        }
        n += conn
            .execute(
                "DELETE FROM im_reaction_unread \
                 WHERE message_id = ?1 AND owner_user_id = ?2 AND conversation_id = ?3",
                params![id, owner, conversation_id],
            )
            .map_err(map_rusqlite)?;
    }
    Ok(n)
}

/// Строка списка непрочитанных реакций владельца.
#[derive(Debug, Clone)]
pub struct ReactionUnreadRow {
    pub message_id: i64,
    pub conversation_id: i64,
    pub seq: i64,
    pub reactor_user_id: i64,
    pub reactor_name: String,
    pub emoji: String,
    pub created_at_utc: i64,
    /// Первые 120 символов текста превью неудалённого сообщения (таблица - по D-15).
    pub preview: String,
}

/// Phase 51 (D-08): непрочитанные реакции владельца; при `conversation_id = None` -
/// по всем беседам, где он ещё участник и сообщение входит в его окно видимости
/// (`seq >= visible_from_seq`). Удалённые и вышедшие беседы не попадают. Беседа заявки
/// отдаётся только по явному id и только с доступом: в общем списке клиент получил бы
/// значок без беседы.
pub fn reactions_unread_list_on(
    conn: &Connection,
    owner: i64,
    conversation_id: Option<i64>,
) -> Result<Vec<ReactionUnreadRow>, AppError> {
    let kind = match conversation_id {
        Some(id) => SqliteImRepository
            .conversation_row_on(conn, id)?
            .map(|c| c.kind),
        None => None,
    };
    let scope = match (kind, conversation_id) {
        (Some(ConversationKind::Request), Some(id)) => {
            if access_on(conn, id, owner)?.is_none() {
                return Ok(Vec::new());
            }
            "WHERE u.owner_user_id = ?1 AND u.conversation_id = ?2".to_string()
        }
        (
            Some(
                ConversationKind::Dialog
                | ConversationKind::Room
                | ConversationKind::Everyone
                | ConversationKind::Announcement
                | ConversationKind::Request,
            )
            | None,
            _,
        ) => format!(
            "JOIN im_members mb ON mb.conversation_id = u.conversation_id \
                  AND mb.user_id = u.owner_user_id AND mb.left_at_utc IS NULL \
             JOIN im_conversations c ON c.id = u.conversation_id \
                  AND c.kind IN ('dialog', 'room', 'everyone') \
             WHERE u.owner_user_id = ?1 AND (?2 IS NULL OR u.conversation_id = ?2) \
               AND u.seq >= mb.visible_from_seq \
               AND (c.kind <> 'everyone' OR mb.hidden_at_utc IS NULL) \
               AND (c.kind <> 'everyone' \
                    OR mb.user_id IN (SELECT id FROM users WHERE {ELIGIBLE_SQL}))"
        ),
    };
    let mut st = conn
        .prepare(&format!(
            "SELECT u.message_id, u.conversation_id, u.seq, u.reactor_user_id, \
                    COALESCE(r.full_name, ''), u.emoji, u.created_at_utc, m.body_text, \
                    m.body_json \
             FROM im_reaction_unread u \
             JOIN im_messages m ON m.id = u.message_id AND m.deleted_at_utc IS NULL \
             LEFT JOIN users r ON r.id = u.reactor_user_id \
             {scope} \
             ORDER BY u.created_at_utc, u.message_id, u.reactor_user_id, u.emoji"
        ))
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map(params![owner, conversation_id], |r| {
            let body: String = r.get(7)?;
            let body_json: String = r.get(8)?;
            Ok(ReactionUnreadRow {
                message_id: r.get(0)?,
                conversation_id: r.get(1)?,
                seq: r.get(2)?,
                reactor_user_id: r.get(3)?,
                reactor_name: r.get(4)?,
                emoji: r.get(5)?,
                created_at_utc: r.get(6)?,
                preview: preview_text(&body_json, &body).chars().take(120).collect(),
            })
        })
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
    Ok(rows)
}

/// Число сообщений беседы с непрочитанными реакциями владельца (различные `message_id`).
pub fn reaction_unread_count_on(
    conn: &Connection,
    owner: i64,
    conversation_id: i64,
    visible_from_seq: i64,
) -> Result<i64, AppError> {
    // Из кэша соединения: зовётся на каждую заявку ленты и счётчиков.
    conn.prepare_cached(
        "SELECT COUNT(DISTINCT u.message_id) FROM im_reaction_unread u \
         JOIN im_messages m ON m.id = u.message_id AND m.deleted_at_utc IS NULL \
         WHERE u.owner_user_id = ?1 AND u.conversation_id = ?2 AND u.seq >= ?3",
    )
    .and_then(|mut s| {
        s.query_row(params![owner, conversation_id, visible_from_seq], |r| {
            r.get(0)
        })
    })
    .map_err(map_rusqlite)
}

/// Phase 51 (D-05): метка «вас добавили» для системной строки `seq`.
pub fn added_notice_insert_on(
    conn: &Connection,
    conversation_id: i64,
    user_id: i64,
    seq: i64,
    added_by: i64,
    now: i64,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT OR IGNORE INTO im_added_notice \
         (conversation_id, user_id, seq, added_by_user_id, created_at_utc) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![conversation_id, user_id, seq, added_by, now],
    )
    .map_err(map_rusqlite)?;
    Ok(())
}

/// Строка списка удалённых сообщений (ADM-03, D-09): только метаданные, без тела.
#[derive(Debug, Clone)]
pub struct DeletedListRow {
    pub conversation_id: i64,
    pub message_id: i64,
    /// Имя автора на момент чтения; пусто, если учётной записи уже нет.
    pub author_name: String,
    pub deleted_at_utc: i64,
    /// Удалил не автор сообщения (удаление администратором, D-12).
    pub deleted_by_admin: bool,
    /// Все строки вложений сообщения, включая убранные правкой.
    pub attachment_count: i64,
    /// Заявка беседы; `None` - беседа другого вида.
    pub request_id: Option<i64>,
    pub request_deleted: bool,
}

/// Страница списка удалённых; `next_before_id` - id последней строки, если страница полна.
#[derive(Debug, Clone)]
pub struct DeletedPage {
    pub rows: Vec<DeletedListRow>,
    pub next_before_id: Option<i64>,
}

/// Список удалённых, но не стёртых навсегда текстовых сообщений: новые удалённые сверху,
/// курсор по `(deleted_at_utc, id)` (передаётся id последней строки прошлой страницы),
/// фильтр по названию беседы, участникам диалога и имени автора, у заявки - по началу
/// номера и участвующим (D-25). Только чтение; тело
/// сообщения не выбирается (T-52-09-02).
pub fn deleted_list_on(
    conn: &Connection,
    query: Option<&str>,
    before_id: Option<i64>,
    limit: i64,
) -> Result<DeletedPage, AppError> {
    let cursor = match before_id {
        Some(id) => {
            let at: Option<i64> = conn
                .query_row(
                    "SELECT deleted_at_utc FROM im_messages WHERE id = ?1",
                    [id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(map_rusqlite)?
                .flatten();
            match at {
                Some(at) => Some((at, id)),
                None => {
                    return Ok(DeletedPage {
                        rows: Vec::new(),
                        next_before_id: None,
                    })
                }
            }
        }
        None => None,
    };
    let like: Option<String> = query.map(|q| {
        let mut like = String::from("%");
        for c in trackly_core::domain::im::fold_name(q).chars() {
            if matches!(c, '\\' | '%' | '_') {
                like.push('\\');
            }
            like.push(c);
        }
        like.push('%');
        like
    });
    let number = query.and_then(super::request_chat::number_pattern);
    let (cur_at, cur_id) = match cursor {
        Some((a, i)) => (Some(a), Some(i)),
        None => (None, None),
    };
    let mut st = conn
        .prepare(&format!(
            "SELECT m.conversation_id, m.id, COALESCE(u.full_name, ''), m.deleted_at_utc, \
                    (m.deleted_by_user_id IS NOT NULL AND m.author_user_id IS NOT NULL \
                     AND m.deleted_by_user_id <> m.author_user_id), \
                    (SELECT COUNT(*) FROM attachments a \
                      WHERE a.parent_kind = 'im_message' AND a.parent_id = m.id), \
                    c.request_id, r.deleted_at_utc IS NOT NULL \
               FROM im_messages m \
               JOIN im_conversations c ON c.id = m.conversation_id \
               LEFT JOIN requests r ON r.id = c.request_id \
               LEFT JOIN users u ON u.id = m.author_user_id \
              WHERE m.kind = 'text' AND m.deleted_at_utc IS NOT NULL \
                AND m.purged_at_utc IS NULL \
                AND c.kind IN ('dialog', 'room', 'everyone', 'request') \
                AND (?1 IS NULL \
                     OR tr_fold(c.title) LIKE ?1 ESCAPE '\\' \
                     OR tr_fold(u.full_name) LIKE ?1 ESCAPE '\\' \
                     OR EXISTS (SELECT 1 FROM im_members mm JOIN users uu ON uu.id = mm.user_id \
                                 WHERE mm.conversation_id = c.id \
                                   AND tr_fold(uu.full_name) LIKE ?1 ESCAPE '\\') \
                     OR (r.id IS NOT NULL AND {})) \
                AND (?2 IS NULL OR m.deleted_at_utc < ?2 \
                     OR (m.deleted_at_utc = ?2 AND m.id < ?3)) \
              ORDER BY m.deleted_at_utc DESC, m.id DESC \
              LIMIT ?4",
            super::request_chat::mod_match_sql("?5", "?1")
        ))
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map(params![like, cur_at, cur_id, limit, number], |r| {
            Ok(DeletedListRow {
                conversation_id: r.get(0)?,
                message_id: r.get(1)?,
                author_name: r.get(2)?,
                deleted_at_utc: r.get(3)?,
                deleted_by_admin: r.get(4)?,
                attachment_count: r.get(5)?,
                request_id: r.get(6)?,
                request_deleted: r.get(7)?,
            })
        })
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
    let next_before_id = if rows.len() as i64 == limit {
        rows.last().map(|r| r.message_id)
    } else {
        None
    };
    Ok(DeletedPage {
        rows,
        next_before_id,
    })
}

/// Вложение в теле удалённого сообщения.
#[derive(Debug, Clone)]
pub struct DeletedBodyAttachment {
    pub id: i64,
    pub name: String,
    pub mime: String,
    pub size_bytes: i64,
    /// Хеш содержимого; `None`, если строки вложения уже нет (файла не показать).
    pub content_hash: Option<String>,
    /// Строка помечена удалённой: файл убран правкой, а в заявке - удалён из «Вложений».
    pub removed_by_edit: bool,
}

/// Тело удалённого сообщения для «Показать» (ADM-03, D-04).
#[derive(Debug, Clone)]
pub struct DeletedBody {
    pub body_json: String,
    pub body_text: String,
    pub attachments: Vec<DeletedBodyAttachment>,
    /// Время создания и автор нужны журналу «Показать»; автор может быть неизвестен.
    pub created_at_utc: i64,
    pub author_user_id: Option<i64>,
}

/// Тело удалённого сообщения: последний ЖИВОЙ снимок (`deleted = 0`, максимальный `rev`).
/// Нет снимка - пустой документ. Вложения по документу снимка через
/// `attachments_of_docs_on`, включая убранные правкой. Чужая беседа, неудалённое и стёртое
/// навсегда сообщения неотличимы от несуществующего (`NotFound`, T-52-09-04). Только чтение;
/// режим проверяет сервис.
pub fn deleted_body_on(conn: &Connection, conv: i64, mid: i64) -> Result<DeletedBody, AppError> {
    let not_found = || AppError::NotFound {
        entity: "im_message",
        id: mid,
    };
    let row = SqliteImRepository
        .get_message_on(conn, mid)?
        .ok_or_else(not_found)?;
    if row.conversation_id != conv || row.kind != "text" || !row.deleted || row.purged {
        return Err(not_found());
    }
    let (body_json, body_text) = last_live_body_on(conn, mid)?.unwrap_or_else(|| {
        (
            trackly_core::domain::im::EMPTY_DOC_JSON.to_string(),
            String::new(),
        )
    });
    let rows = attachments_of_docs_on(conn, &[(mid, body_json.as_str())])?;
    let mut meta = conn
        .prepare("SELECT content_hash, deleted_at_utc IS NOT NULL FROM attachments WHERE id = ?1")
        .map_err(map_rusqlite)?;
    let mut attachments = Vec::new();
    let mut seen = Vec::new();
    for a in rows {
        let (hash, removed): (Option<String>, bool) = meta
            .query_row([a.id], |r| Ok((Some(r.get(0)?), r.get(1)?)))
            .map_err(map_rusqlite)?;
        seen.push(a.id);
        attachments.push(DeletedBodyAttachment {
            id: a.id,
            name: a.name,
            mime: a.mime,
            size_bytes: a.size_bytes,
            content_hash: hash,
            removed_by_edit: removed,
        });
    }
    // Документ ссылается на файл, строки которого нет: показываем как недоступный.
    for id in doc_attachment_ids(&body_json) {
        if !seen.contains(&id) {
            attachments.push(DeletedBodyAttachment {
                id,
                name: String::new(),
                mime: String::new(),
                size_bytes: 0,
                content_hash: None,
                removed_by_edit: false,
            });
        }
    }
    Ok(DeletedBody {
        body_json,
        body_text,
        attachments,
        created_at_utc: row.created_at_utc,
        author_user_id: row.author_user_id,
    })
}
