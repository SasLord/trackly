//! ImService — ядро мессенджера (Phase 43, D-01/D-02/D-04/D-05/D-06/D-11).
//!
//! `send` и `sync` — то, что уходит наружу (маршруты — План 08);
//! `create_conversation`/`add_member`/`remove_member` — сервисные функции для
//! тестов, маршрутов у них нет (D-02). Членство строгое: ни администратор, ни
//! менеджер не получают доступа к чужой беседе.

use std::collections::HashMap;
use std::sync::Arc;

use trackly_core::auth::Identity;
use trackly_core::auth::Role;
use trackly_core::domain::chat::normalize_text;
use trackly_core::domain::im::{
    body_doc_json, can_post_in, clamp_page_limit, dialog_key, is_valid_client_id, member_window,
    name_matches, read_only_reason, ADD_MEMBERS_MAX_PER_OP, IM_MAX_TEXT_CHARS,
    PEOPLE_SEARCH_LIMIT_DEFAULT, PEOPLE_SEARCH_LIMIT_MAX, PINS_MAX, PIN_LIMIT_MESSAGE,
    SYNC_RELOAD_THRESHOLD,
};
use trackly_core::domain::im_doc::{relabel_mentions, validate_doc, MentionKind};
use trackly_core::error::AppError;
use trackly_core::primitives::clock::Clock;
use trackly_infra::db::{pools::ReaderPool, writer_worker::WriterHandle};
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::im_ops::{self, ImEffect};
use trackly_infra::repos::im_sqlite::{
    ImConversationRow, ImMemberRow, ImMessageNew, ImMessageRow, SqliteImRepository,
};

use super::im_hub::{ImHub, ImSignal};
use crate::dto::im::{
    ImConversationDto, ImLastMessageDto, ImListResponseDto, ImMemberDto, ImMessageDto, ImPersonDto,
    ImPinResponseDto, ImSendOutcomeDto, ImSendRequestDto, ImSyncConversationDto, ImSyncRequestDto,
    ImSyncResponseDto,
};

/// Не более стольких курсоров учитывается в одном sync (T-43-04-05).
const MAX_CURSORS: usize = 500;

fn internal(e: tokio::task::JoinError) -> AppError {
    AppError::Internal {
        source_chain: format!("spawn_blocking: {e}"),
    }
}

fn validation(field: &str, message: &str) -> AppError {
    AppError::Validation {
        field: field.to_string(),
        message: message.to_string(),
    }
}

enum Written {
    Sent(ImMessageRow, Vec<i64>),
    Replay(ImMessageRow),
}

fn to_dto(row: &ImMessageRow, caller: i64) -> ImMessageDto {
    let own = row.author_user_id == Some(caller);
    ImMessageDto {
        id: row.id,
        conversation_id: row.conversation_id,
        seq: row.seq,
        rev: row.rev,
        kind: row.kind.clone(),
        author_user_id: row.author_user_id,
        // client_msg_id — только автору (T-43-04-04).
        client_msg_id: if own { row.client_msg_id.clone() } else { None },
        is_own: own,
        body_json: row.body_json.clone(),
        body_text: row.body_text.clone(),
        created_at_utc: row.created_at_utc,
        reply_to_id: row.reply_to_id,
    }
}

/// Сборка сводки беседы для одного участника (общий путь `sync`, `list` и ответов мутаторов).
/// `read_only_window` — участник вышел (окно заморожено); итоговый `read_only`
/// включает и остальные причины (архив, отключённый собеседник).
fn build_conversation_dto(
    conv: &ImConversationRow,
    m: &ImMemberRow,
    peer: Option<&(i64, String, bool)>,
    pinned_at: Option<i64>,
    last_seq: i64,
    left_window: bool,
    last_message: Option<&ImMessageRow>,
) -> ImConversationDto {
    let is_dialog = conv.kind == "dialog";
    let reason = read_only_reason(
        m.left_at_utc,
        conv.archived_at_utc,
        is_dialog,
        peer.is_none_or(|p| p.2),
    );
    ImConversationDto {
        id: conv.id,
        kind: conv.kind.clone(),
        title: conv.title.clone(),
        last_seq,
        last_read_seq: m.last_read_seq,
        read_only: left_window || reason.is_some(),
        left_seq: if left_window { m.left_seq } else { None },
        my_role: Some(m.role.clone()),
        archived: conv.archived_at_utc.is_some(),
        read_only_reason: reason.map(|r| r.code().to_string()),
        pinned_at_utc: pinned_at,
        peer_user_id: peer.map(|p| p.0),
        peer_full_name: peer.map(|p| p.1.clone()),
        last_message: last_message.map(|r| ImLastMessageDto {
            kind: r.kind.clone(),
            author_user_id: r.author_user_id,
            body_text: r.body_text.clone(),
            created_at_utc: r.created_at_utc,
        }),
    }
}

/// Сводка одной беседы глазами `user_id`; участие обязательно (иначе NotFound).
/// Последнее сообщение для превью: исключённому — окно со снимком ревизии (D-13),
/// остальным — обычное окно.
fn preview_last_on(
    repo: &SqliteImRepository,
    conn: &rusqlite::Connection,
    conv_id: i64,
    w: &trackly_core::domain::im::VisibleWindow,
    left: bool,
) -> Result<Option<trackly_infra::repos::im_sqlite::ImMessageRow>, AppError> {
    let v = if left {
        repo.left_view_last_page_on(conn, conv_id, w, 1)?
    } else {
        repo.messages_last_page_on(conn, conv_id, w, 1)?
    };
    Ok(v.into_iter().next_back())
}

fn conversation_dto_on(
    conn: &rusqlite::Connection,
    user_id: i64,
    conv_id: i64,
) -> Result<ImConversationDto, AppError> {
    let repo = SqliteImRepository;
    let not_found = || AppError::NotFound {
        entity: "im_conversation",
        id: conv_id,
    };
    let conv = repo
        .conversation_row_on(conn, conv_id)?
        .ok_or_else(not_found)?;
    let m = repo
        .member_row_on(conn, conv_id, user_id)?
        .ok_or_else(not_found)?;
    let peer = if conv.kind == "dialog" {
        repo.dialog_peer_on(conn, conv_id, user_id)?
    } else {
        None
    };
    let left = m.left_at_utc.is_some() && m.left_seq.is_some();
    let w = member_window(m.visible_from_seq, if left { m.left_seq } else { None });
    let last = preview_last_on(&repo, conn, conv_id, &w, left)?;
    let pinned = repo.pins_of_user_on(conn, user_id)?.get(&conv_id).copied();
    let last_seq = if left {
        m.left_seq.unwrap_or(conv.last_seq)
    } else {
        conv.last_seq
    };
    Ok(build_conversation_dto(
        &conv,
        &m,
        peer.as_ref(),
        pinned,
        last_seq,
        left,
        last.as_ref(),
    ))
}

#[derive(Clone)]
pub struct ImService {
    pub writer: Arc<WriterHandle>,
    pub readers: Arc<ReaderPool>,
    clock: Arc<dyn Clock + Send + Sync>,
    repo: Arc<SqliteImRepository>,
    /// `None` в фикстурах без хаба: публикация тихо пропускается.
    hub: Option<Arc<ImHub>>,
}

impl ImService {
    pub fn new(
        writer: Arc<WriterHandle>,
        readers: Arc<ReaderPool>,
        clock: Arc<dyn Clock + Send + Sync>,
    ) -> Self {
        Self {
            writer,
            readers,
            clock,
            repo: Arc::new(SqliteImRepository),
            hub: None,
        }
    }

    #[must_use]
    pub fn with_im_hub(mut self, hub: Arc<ImHub>) -> Self {
        self.hub = Some(hub);
        self
    }

    /// Тонкая обёртка над [`Self::send_request`] для простого текста.
    pub async fn send(
        &self,
        caller: &Identity,
        conversation_id: i64,
        client_msg_id: &str,
        text: &str,
    ) -> Result<ImSendOutcomeDto, AppError> {
        self.send_request(
            caller,
            &ImSendRequestDto {
                conversation_id,
                client_msg_id: client_msg_id.to_string(),
                text: Some(text.to_string()),
                doc: None,
                reply_to_id: None,
            },
        )
        .await
    }

    /// Отправка сообщения с идемпотентностью по (беседа, автор, client_msg_id).
    /// Документ проходит `validate_doc` до писателя (D-17); в БД идут
    /// канонический JSON и серверная проекция текста (D-21).
    pub async fn send_request(
        &self,
        caller: &Identity,
        req: &ImSendRequestDto,
    ) -> Result<ImSendOutcomeDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let conversation_id = req.conversation_id;
        let client_msg_id = req.client_msg_id.as_str();
        if !is_valid_client_id(client_msg_id) {
            return Err(validation("client_msg_id", "недопустимый идентификатор"));
        }
        let is_text_branch = req.text.is_some() && req.doc.is_none();
        let raw_doc = match (&req.text, &req.doc) {
            (Some(text), None) => {
                // WR-02: CRLF и одиночный CR (Windows, API) приводятся к LF до
                // проверки длины и валидации; в хранилище только LF.
                let unified = text.replace("\r\n", "\n").replace('\r', "\n");
                let body = normalize_text(&unified);
                if body.is_empty() {
                    return Err(validation("text", "пустое сообщение"));
                }
                if body.chars().count() > IM_MAX_TEXT_CHARS {
                    return Err(validation("text", "сообщение слишком длинное"));
                }
                body_doc_json(&body)
            }
            (None, Some(doc)) => doc.clone(),
            _ => return Err(validation("body", "нужно ровно одно из полей text или doc")),
        };
        let valid = validate_doc(&raw_doc).map_err(|e| {
            // Код причины только в журнал (без содержимого сообщения); пользователю — русский текст.
            tracing::debug!(conversation_id, code = e.code, "im_send: документ отклонён");
            validation(if is_text_branch { "text" } else { "doc" }, &e.message)
        })?;
        let pre_body_json = valid.canonical_json;
        let pre_body = valid.plain_text;
        let mentions = valid.mentions;
        let reply_to_id = req.reply_to_id;
        let caller_is_admin = caller.role == Role::Admin;
        let client_id = client_msg_id.to_string();
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();

        let written = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                // Состояние, от которого зависит решение, читается здесь, в писателе (TOCTOU).
                let member = repo.member_row_on(&tx, conversation_id, user_id)?.ok_or(
                    AppError::NotFound {
                        entity: "im_conversation",
                        id: conversation_id,
                    },
                )?;
                // D-11: replay раньше can_post — повтор уже сохранённого сообщения
                // отвечает оригиналом и после исключения автора; новая отправка
                // исключённого по-прежнему 403.
                if let Some(existing) =
                    repo.find_by_client_id_on(&tx, conversation_id, user_id, &client_id)?
                {
                    return Ok(Written::Replay(existing));
                }
                let conv = repo.conversation_row_on(&tx, conversation_id)?.ok_or(
                    AppError::NotFound {
                        entity: "im_conversation",
                        id: conversation_id,
                    },
                )?;
                let is_dialog = conv.kind == "dialog";
                let peer_active = if is_dialog {
                    // Диалог с отключённым закрыт в обе стороны: и собеседник, и сам автор.
                    let self_active: bool = tx
                        .query_row(
                            "SELECT is_active = 1 AND deleted_at_utc IS NULL FROM users WHERE id = ?1",
                            [user_id],
                            |r| r.get(0),
                        )
                        .map_err(map_rusqlite)?;
                    self_active
                        && repo
                            .dialog_peer_on(&tx, conversation_id, user_id)?
                            .is_none_or(|p| p.2)
                } else {
                    true
                };
                if !can_post_in(
                    member.left_at_utc,
                    conv.archived_at_utc,
                    is_dialog,
                    peer_active,
                ) {
                    return Err(AppError::Forbidden);
                }
                if let Some(rid) = reply_to_id {
                    let w = member_window(member.visible_from_seq, None);
                    if !repo.message_in_window_on(&tx, conversation_id, rid, &w)? {
                        return Err(validation("replyToId", "сообщение не найдено в беседе"));
                    }
                }
                for m in &mentions {
                    match m.kind {
                        MentionKind::All => {
                            if member.role != "creator" && !caller_is_admin {
                                return Err(AppError::Forbidden);
                            }
                        }
                        MentionKind::User(uid) => {
                            let ok = repo
                                .member_row_on(&tx, conversation_id, uid)?
                                .is_some_and(|mm| mm.left_at_utc.is_none());
                            if !ok {
                                return Err(validation(
                                    "doc",
                                    "упомянут не участник беседы",
                                ));
                            }
                        }
                    }
                }
                // WR-04 (D-17): подпись упоминания не доверяется клиенту — имя берётся
                // из users в той же транзакции; документ перевалидируется.
                let (body_json, body) = if mentions.is_empty() {
                    (pre_body_json, pre_body)
                } else {
                    let ids: Vec<i64> = mentions
                        .iter()
                        .filter_map(|m| match m.kind {
                            MentionKind::User(u) => Some(u),
                            MentionKind::All => None,
                        })
                        .collect();
                    let mut names: HashMap<i64, String> = HashMap::new();
                    if !ids.is_empty() {
                        let marks = vec!["?"; ids.len()].join(",");
                        let mut stmt = tx
                            .prepare(&format!(
                                "SELECT id, full_name FROM users WHERE id IN ({marks})"
                            ))
                            .map_err(map_rusqlite)?;
                        let rows = stmt
                            .query_map(rusqlite::params_from_iter(ids.iter()), |r| {
                                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                            })
                            .map_err(map_rusqlite)?;
                        for row in rows {
                            let (id, name) = row.map_err(map_rusqlite)?;
                            names.insert(id, name);
                        }
                    }
                    let relabeled = relabel_mentions(&pre_body_json, &|id| names.get(&id).cloned())
                        .map_err(|e| {
                            tracing::debug!(code = e.code, "im_send: подпись упоминания");
                            validation("doc", &e.message)
                        })?;
                    (relabeled.canonical_json, relabeled.plain_text)
                };
                let seq = repo.bump_last_seq_on(&tx, conversation_id)?;
                let inserted = repo.insert_message_on(
                    &tx,
                    &ImMessageNew {
                        conversation_id,
                        seq,
                        rev: seq,
                        kind: "text",
                        author_user_id: Some(user_id),
                        client_msg_id: Some(&client_id),
                        body_json: &body_json,
                        body_text: &body,
                        created_at_utc: now,
                    },
                );
                let id = match inserted {
                    Ok(id) => id,
                    Err(e) if SqliteImRepository::is_constraint_conflict(&e) => {
                        // Страховка (defence-in-depth): при единственном писателе
                        // ветка недостижима. Гонка повтора: откатываем счётчик и отдаём оригинал.
                        drop(tx);
                        let existing = repo
                            .find_by_client_id_on(conn, conversation_id, user_id, &client_id)?
                            .ok_or(e)?;
                        return Ok(Written::Replay(existing));
                    }
                    Err(e) => return Err(e),
                };
                if let Some(rid) = reply_to_id {
                    repo.set_reply_to_on(&tx, id, rid)?;
                }
                let recipients = repo.active_member_ids_on(&tx, conversation_id)?;
                let row = repo.get_message_on(&tx, id)?.ok_or(AppError::NotFound {
                    entity: "im_message",
                    id,
                })?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(Written::Sent(row, recipients))
            })
            .await?;

        match written {
            Written::Replay(row) => Ok(ImSendOutcomeDto {
                message: to_dto(&row, user_id),
                replay: true,
            }),
            Written::Sent(row, recipients) => {
                // D-04: только после коммита, вне замыкания писателя; при replay — нет.
                if let Some(hub) = &self.hub {
                    hub.publish(
                        &recipients,
                        ImSignal::Changed {
                            conversation_id,
                            rev: row.rev,
                        },
                    );
                }
                Ok(ImSendOutcomeDto {
                    message: to_dto(&row, user_id),
                    replay: false,
                })
            }
        }
    }

    /// Только для тестов (D-02). dialog — ровно двое, идемпотентно по dialog_key.
    pub async fn create_conversation(
        &self,
        creator_user_id: i64,
        kind: &str,
        title: Option<&str>,
        member_user_ids: &[i64],
    ) -> Result<i64, AppError> {
        let mut all: Vec<i64> = vec![creator_user_id];
        for m in member_user_ids {
            if !all.contains(m) {
                all.push(*m);
            }
        }
        let is_dialog = match kind {
            "dialog" => true,
            "room" => false,
            _ => return Err(validation("kind", "dialog или room")),
        };
        if is_dialog && all.len() != 2 {
            return Err(validation("members", "диалог — ровно двое"));
        }
        let key = is_dialog.then(|| dialog_key(all[0], all[1]));
        let title = title.map(str::to_string);
        let kind = kind.to_string();
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                if let Some(k) = &key {
                    use rusqlite::OptionalExtension;
                    let existing: Option<i64> = tx
                        .query_row(
                            "SELECT id FROM im_conversations WHERE dialog_key = ?1",
                            [k],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(map_rusqlite)?;
                    if let Some(id) = existing {
                        return Ok(id);
                    }
                }
                let id = repo.create_conversation_on(
                    &tx,
                    &kind,
                    title.as_deref(),
                    key.as_deref(),
                    creator_user_id,
                    now,
                )?;
                for u in &all {
                    let role = if !is_dialog && *u == creator_user_id {
                        "creator"
                    } else {
                        "member"
                    };
                    repo.insert_member_on(&tx, id, *u, role, now, 0)?;
                }
                tx.commit().map_err(map_rusqlite)?;
                Ok(id)
            })
            .await
    }

    /// Только для тестов (D-02). Новый участник и вернувшийся видят всю
    /// историю беседы, включая время отсутствия (D-11).
    pub async fn add_member(&self, conversation_id: i64, user_id: i64) -> Result<(), AppError> {
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                match repo.member_row_on(&tx, conversation_id, user_id)? {
                    None => {
                        repo.insert_member_joined_on(&tx, conversation_id, user_id, "member", now)?
                    }
                    Some(m) if m.left_at_utc.is_some() => {
                        repo.rejoin_member_on(&tx, conversation_id, user_id, now)?
                    }
                    Some(_) => {}
                }
                tx.commit().map_err(map_rusqlite)?;
                Ok(())
            })
            .await
    }

    /// Только для тестов (D-02). Исключённому сигнал не посылается — он узнает
    /// при следующем sync/реконнекте. Точка расширения Фазы 47: системное
    /// сообщение о составе беседы.
    pub async fn remove_member(&self, conversation_id: i64, user_id: i64) -> Result<(), AppError> {
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                let m = repo.member_row_on(&tx, conversation_id, user_id)?.ok_or(
                    AppError::NotFound {
                        entity: "im_member",
                        id: user_id,
                    },
                )?;
                if m.left_at_utc.is_none() {
                    let last = repo.last_seq_on(&tx, conversation_id)?;
                    repo.mark_left_on(&tx, conversation_id, user_id, now, last)?;
                }
                tx.commit().map_err(map_rusqlite)?;
                Ok(())
            })
            .await
    }

    /// Единственное место публикации сигналов мутаторов состава: вызывать только
    /// ПОСЛЕ коммита писателя и вне его замыкания.
    fn publish_effect(&self, e: &ImEffect) {
        if let Some(hub) = &self.hub {
            hub.publish(
                &e.recipients,
                ImSignal::Changed {
                    conversation_id: e.conversation_id,
                    rev: e.rev,
                },
            );
        }
    }

    /// Поиск людей: все активные пользователи любой роли, кроме системного,
    /// отключённых, удалённых и самого ищущего (D-07). Только ФИО, фильтр в Rust (D-08).
    pub async fn people_search(
        &self,
        caller: &Identity,
        query: &str,
        limit: Option<i64>,
    ) -> Result<Vec<ImPersonDto>, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let limit = limit
            .unwrap_or(PEOPLE_SEARCH_LIMIT_DEFAULT)
            .clamp(1, PEOPLE_SEARCH_LIMIT_MAX) as usize;
        let query = query.to_string();
        let repo = self.repo.clone();
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let all = repo.active_users_on(&conn, user_id)?;
            Ok::<_, AppError>(
                all.into_iter()
                    .filter(|(_, name)| name_matches(name, &query))
                    .take(limit)
                    .map(|(id, full_name)| ImPersonDto {
                        user_id: id,
                        full_name,
                    })
                    .collect(),
            )
        })
        .await
        .map_err(internal)?
    }

    /// Диалог 1:1, идемпотентно по `dialog_key`; сигнала нет (seq не растёт).
    pub async fn open_dialog(
        &self,
        caller: &Identity,
        peer_user_id: i64,
    ) -> Result<ImConversationDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let (id, _created) = im_ops::open_dialog_on(&tx, user_id, peer_user_id, now)?;
                let dto = conversation_dto_on(&tx, user_id, id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(dto)
            })
            .await
    }

    pub async fn room_create(
        &self,
        caller: &Identity,
        title: &str,
        member_user_ids: &[i64],
    ) -> Result<ImConversationDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        if member_user_ids.len() > ADD_MEMBERS_MAX_PER_OP {
            return Err(validation(
                "memberUserIds",
                "Слишком много участников за одну операцию",
            ));
        }
        let title = title.to_string();
        let ids = member_user_ids.to_vec();
        let now = self.clock.unix_seconds();
        let (dto, effect) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let (conv, effect) = im_ops::create_room_on(&tx, user_id, &title, &ids, now)?;
                let dto = conversation_dto_on(&tx, user_id, conv)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((dto, effect))
            })
            .await?;
        self.publish_effect(&effect);
        Ok(dto)
    }

    /// Добавление/возврат участников — только Автор. Без реальных изменений сигнала нет.
    pub async fn members_add(
        &self,
        caller: &Identity,
        conversation_id: i64,
        user_ids: &[i64],
    ) -> Result<ImConversationDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        if user_ids.len() > ADD_MEMBERS_MAX_PER_OP {
            return Err(validation(
                "userIds",
                "Слишком много участников за одну операцию",
            ));
        }
        let ids = user_ids.to_vec();
        let now = self.clock.unix_seconds();
        let (dto, effect) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let effect = im_ops::add_members_on(&tx, user_id, conversation_id, &ids, now)?;
                let dto = conversation_dto_on(&tx, user_id, conversation_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((dto, effect))
            })
            .await?;
        if let Some(e) = &effect {
            self.publish_effect(e);
        }
        Ok(dto)
    }

    pub async fn member_remove(
        &self,
        caller: &Identity,
        conversation_id: i64,
        target_user_id: i64,
    ) -> Result<ImConversationDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let now = self.clock.unix_seconds();
        let (dto, effect) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let effect =
                    im_ops::remove_member_on(&tx, user_id, conversation_id, target_user_id, now)?;
                let dto = conversation_dto_on(&tx, user_id, conversation_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((dto, effect))
            })
            .await?;
        self.publish_effect(&effect);
        Ok(dto)
    }

    /// Выход из комнаты (любой участник); ответ — сводка уже вышедшего (read-only).
    pub async fn leave(
        &self,
        caller: &Identity,
        conversation_id: i64,
    ) -> Result<ImConversationDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let now = self.clock.unix_seconds();
        let (dto, effect) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let effect = im_ops::leave_on(&tx, user_id, conversation_id, now)?;
                let dto = conversation_dto_on(&tx, user_id, conversation_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((dto, effect))
            })
            .await?;
        self.publish_effect(&effect);
        Ok(dto)
    }

    /// Ручная передача роли Автора (D-04).
    pub async fn transfer_author(
        &self,
        caller: &Identity,
        conversation_id: i64,
        target_user_id: i64,
    ) -> Result<ImConversationDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let now = self.clock.unix_seconds();
        let (dto, effect) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let effect =
                    im_ops::transfer_author_on(&tx, user_id, conversation_id, target_user_id, now)?;
                let dto = conversation_dto_on(&tx, user_id, conversation_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((dto, effect))
            })
            .await?;
        self.publish_effect(&effect);
        Ok(dto)
    }

    /// Действующие участники; не участник — NotFound, вышедший — Forbidden.
    pub async fn members_list(
        &self,
        caller: &Identity,
        conversation_id: i64,
    ) -> Result<Vec<ImMemberDto>, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let repo = self.repo.clone();
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let m =
                repo.member_row_on(&tx, conversation_id, user_id)?
                    .ok_or(AppError::NotFound {
                        entity: "im_conversation",
                        id: conversation_id,
                    })?;
            if m.left_at_utc.is_some() {
                return Err(AppError::Forbidden);
            }
            Ok(repo
                .member_list_on(&tx, conversation_id)?
                .into_iter()
                .map(|r| ImMemberDto {
                    user_id: r.user_id,
                    full_name: r.full_name,
                    role: r.role,
                    joined_at_utc: r.joined_at_utc,
                })
                .collect())
        })
        .await
        .map_err(internal)?
    }

    /// Личное закрепление, не более `PINS_MAX`. Счёт и вставка — в одной транзакции писателя.
    /// Сигнала нет: seq не меняется, клиент забирает `im_list`.
    pub async fn pin(
        &self,
        caller: &Identity,
        conversation_id: i64,
        pinned: bool,
    ) -> Result<ImPinResponseDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                repo.member_row_on(&tx, conversation_id, user_id)?
                    .ok_or(AppError::NotFound {
                        entity: "im_conversation",
                        id: conversation_id,
                    })?;
                if pinned {
                    if !repo.is_pinned_on(&tx, user_id, conversation_id)?
                        && repo.pin_count_on(&tx, user_id)? >= PINS_MAX
                    {
                        return Err(validation("conversationId", PIN_LIMIT_MESSAGE));
                    }
                    repo.pin_on(&tx, user_id, conversation_id, now)?;
                } else {
                    repo.unpin_on(&tx, user_id, conversation_id)?;
                }
                let pinned_count = repo.pin_count_on(&tx, user_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(ImPinResponseDto { pinned_count })
            })
            .await
    }

    /// Список бесед: сначала закреплённые, затем по последнему сообщению (D-16).
    pub async fn list(&self, caller: &Identity) -> Result<ImListResponseDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let repo = self.repo.clone();
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let pins = repo.pins_of_user_on(&tx, user_id)?;
            let mut items: Vec<(i64, ImConversationDto)> = Vec::new();
            for (conv, m) in repo.conversations_of_user_on(&tx, user_id)? {
                let peer = if conv.kind == "dialog" {
                    repo.dialog_peer_on(&tx, conv.id, user_id)?
                } else {
                    None
                };
                let left = m.left_at_utc.is_some() && m.left_seq.is_some();
                let w = member_window(m.visible_from_seq, if left { m.left_seq } else { None });
                let last = preview_last_on(&repo, &tx, conv.id, &w, left)?;
                let last_seq = if left {
                    m.left_seq.unwrap_or(conv.last_seq)
                } else {
                    conv.last_seq
                };
                let sort_ts = last
                    .as_ref()
                    .map_or(conv.created_at_utc, |r| r.created_at_utc);
                let dto = build_conversation_dto(
                    &conv,
                    &m,
                    peer.as_ref(),
                    pins.get(&conv.id).copied(),
                    last_seq,
                    left,
                    last.as_ref(),
                );
                items.push((sort_ts, dto));
            }
            items.sort_by(|a, b| {
                let (pa, pb) = (a.1.pinned_at_utc.is_some(), b.1.pinned_at_utc.is_some());
                pb.cmp(&pa).then(b.0.cmp(&a.0)).then(b.1.id.cmp(&a.1.id))
            });
            Ok::<_, AppError>(ImListResponseDto {
                conversations: items.into_iter().map(|(_, d)| d).collect(),
            })
        })
        .await
        .map_err(internal)?
    }

    /// Курсорная синхронизация по rev; чтение — одна согласованная транзакция.
    pub async fn sync(
        &self,
        caller: &Identity,
        req: &ImSyncRequestDto,
    ) -> Result<ImSyncResponseDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let limit = clamp_page_limit(req.limit);
        let mut cursors: HashMap<i64, i64> = HashMap::new();
        for c in req.cursors.iter().take(MAX_CURSORS) {
            let e = cursors.entry(c.conversation_id).or_insert(c.rev);
            *e = (*e).max(c.rev);
        }
        let repo = self.repo.clone();
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let mut out = Vec::new();
            let pins = repo.pins_of_user_on(&tx, user_id)?;
            // Чужие беседы сюда не попадают вовсе: список строится от членства,
            // id из cursors без членства игнорируются молча.
            for (conv, m) in repo.conversations_of_user_on(&tx, user_id)? {
                let cursor = cursors.get(&conv.id).copied();
                let (messages, reload, last_seq, read_only) = match m.left_seq {
                    // D-06: исключённый видит только окно [visible_from, left_seq].
                    // Окно строится left_view_*: сообщения после выхода не отдаются
                    // (D-05), а сообщение, изменённое после выхода, приходит снимком
                    // ревизии на left_seq либо надгробием (D-13, ADR 0003 §8).
                    // CR-01: сводка read_only отдаётся на каждый sync, признак
                    // «знаю о выходе» в курсор не вводится (контракт Link).
                    Some(left_seq) if m.left_at_utc.is_some() => {
                        let w = member_window(m.visible_from_seq, Some(left_seq));
                        match cursor {
                            Some(c) if c >= left_seq => (Vec::new(), false, left_seq, true),
                            Some(c) => {
                                let delta = repo.left_view_after_rev_on(
                                    &tx,
                                    conv.id,
                                    c,
                                    &w,
                                    SYNC_RELOAD_THRESHOLD + 1,
                                )?;
                                if delta.len() as i64 > SYNC_RELOAD_THRESHOLD {
                                    (
                                        repo.left_view_last_page_on(&tx, conv.id, &w, limit)?,
                                        true,
                                        left_seq,
                                        true,
                                    )
                                } else {
                                    (delta, false, left_seq, true)
                                }
                            }
                            None => (
                                repo.left_view_last_page_on(&tx, conv.id, &w, limit)?,
                                true,
                                left_seq,
                                true,
                            ),
                        }
                    }
                    _ => {
                        let w = member_window(m.visible_from_seq, None);
                        match cursor {
                            None => (
                                repo.messages_last_page_on(&tx, conv.id, &w, limit)?,
                                false,
                                conv.last_seq,
                                false,
                            ),
                            Some(c) if c >= conv.last_seq => continue,
                            Some(c) => {
                                let n = repo.count_after_rev_on(&tx, conv.id, c, &w)?;
                                if n > SYNC_RELOAD_THRESHOLD {
                                    (
                                        repo.messages_last_page_on(&tx, conv.id, &w, limit)?,
                                        true,
                                        conv.last_seq,
                                        false,
                                    )
                                } else {
                                    // n <= порога: дельта целиком, без усечения limit.
                                    (
                                        repo.messages_after_rev_on(
                                            &tx,
                                            conv.id,
                                            c,
                                            &w,
                                            SYNC_RELOAD_THRESHOLD,
                                        )?,
                                        false,
                                        conv.last_seq,
                                        false,
                                    )
                                }
                            }
                        }
                    }
                };
                let peer = if conv.kind == "dialog" {
                    repo.dialog_peer_on(&tx, conv.id, user_id)?
                } else {
                    None
                };
                let w = member_window(
                    m.visible_from_seq,
                    if read_only { m.left_seq } else { None },
                );
                let left_now = m.left_at_utc.is_some() && m.left_seq.is_some();
                let last = preview_last_on(&repo, &tx, conv.id, &w, left_now)?;
                out.push(ImSyncConversationDto {
                    conversation: build_conversation_dto(
                        &conv,
                        &m,
                        peer.as_ref(),
                        pins.get(&conv.id).copied(),
                        last_seq,
                        read_only,
                        last.as_ref(),
                    ),
                    messages: messages.iter().map(|r| to_dto(r, user_id)).collect(),
                    reload,
                });
            }
            Ok::<_, AppError>(ImSyncResponseDto { conversations: out })
        })
        .await
        .map_err(internal)?
    }
}
