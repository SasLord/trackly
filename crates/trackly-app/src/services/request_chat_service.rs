//! Операции, которые есть только у чата заявки (Phase 56): открыть, события и их
//! прочтение, непрочитанное, лента, поиск, люди для «@», заглушение. Сообщения идут через
//! `ImService`.
//!
//! Доступ проверяется раньше признака переноса, а несуществующая, чужая, удалённая и
//! `ad_register` заявки отвечают одним и тем же `NotFound`: ни одно состояние чата не
//! подтверждает постороннему, что заявка есть.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::Arc;

use rusqlite::Connection;
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::im::{fold_name, SEARCH_MIN_CHARS, SEARCH_PAGE};
use trackly_core::error::AppError;
use trackly_infra::db::{pools::ReaderPool, writer_worker::WriterHandle};
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::im_access::active_role_on;
use trackly_infra::repos::im_ops;
use trackly_infra::repos::request_chat::{
    self, AttachmentAuditRow, LastEvent, RequestEventRow, RequestViewer,
};
use trackly_infra::repos::request_feed::{
    self, FeedCursor, FeedGroup, FeedLast, FeedRow, RequestSearch, SearchField, SearchHit,
};

use super::im_publish::{ImPublisher, StateScope};
use super::im_service::{build_snippet, conversation_dto_on, SEARCH_QUERY_MAX_CHARS};
use super::request_service::{notes_of, related_request_id_of};
use crate::dto::im::{ImConversationDto, ImDraftDto};
use crate::dto::request_chat::{
    RequestChatEventDto, RequestChatEventFileDto, RequestChatEventsDto, RequestChatOpenDto,
    RequestChatOpenState, RequestChatPeopleDto, RequestChatPersonDto, RequestChatSearchItemDto,
    RequestChatSearchRequestDto, RequestChatSearchResponseDto, RequestChatUnreadDto,
    RequestChatUnreadItemDto, RequestFeedFileDto, RequestFeedLastDto, RequestFeedLastKind,
    RequestFeedRowDto, RequestSearchField, RequestSearchHitDto, RequestsFeedCursorDto,
    RequestsFeedDto, RequestsFeedRequestDto, RequestsSearchDto, RequestsSearchRequestDto,
};

/// Наибольшая страница ленты и наибольшее число заявок, запрошенных по номерам.
const FEED_PAGE_MAX: i64 = 50;
const FEED_IDS_MAX: usize = 50;
/// Наибольшая страница поиска заявок по данным.
const SEARCH_REQUESTS_MAX: i64 = 20;
/// Совпадение дальше от начала фрагмента в узкой строке списка не видно.
const SNIPPET_LEAD_CHARS: i64 = 10;

fn internal(e: tokio::task::JoinError) -> AppError {
    AppError::Internal {
        source_chain: format!("spawn_blocking: {e}"),
    }
}

fn not_found(request_id: i64) -> AppError {
    AppError::NotFound {
        entity: "request",
        id: request_id,
    }
}

/// Персонал видит все заявки. Роль из БД, а не из сеанса: понижение действует сразу.
fn is_staff_on(conn: &Connection, user_id: i64) -> Result<bool, AppError> {
    Ok(match active_role_on(conn, user_id)? {
        Some(Role::Admin | Role::Manager) => true,
        Some(Role::Employee) | None => false,
    })
}

fn require_viewer_on(
    conn: &Connection,
    request_id: i64,
    user_id: i64,
) -> Result<RequestViewer, AppError> {
    request_chat::request_viewer_on(conn, request_id, user_id)?.ok_or_else(|| not_found(request_id))
}

/// Беседа заявки, к которой доступ уже проверен; `None` - перенос ещё не прошёл.
fn conversation_of_on(conn: &Connection, request_id: i64) -> Result<Option<i64>, AppError> {
    if !request_chat::migrated_flag_on(conn)? {
        return Ok(None);
    }
    match request_chat::conversation_id_on(conn, request_id)? {
        Some(id) => Ok(Some(id)),
        None => {
            tracing::error!(request_id, "request_chat: у заявки нет беседы");
            Err(not_found(request_id))
        }
    }
}

/// Место в payload лежит в `notes`: сервис ремонта пишет туда полный путь на момент события.
fn is_place_event(action: &str) -> bool {
    matches!(
        request_chat::bare_action(action),
        "repair_accept" | "repair_move" | "repair_send"
    )
}

fn request_event_dto(e: RequestEventRow) -> RequestChatEventDto {
    let payload = e.payload_json.as_deref();
    let text = notes_of(payload);
    let (notes, place_path) = if is_place_event(&e.action) {
        (None, text)
    } else {
        (text, None)
    };
    RequestChatEventDto {
        audit_id: Some(e.audit_id),
        at_utc: e.created_at_utc,
        actor_user_id: e.user_id,
        actor_name: e.user_name,
        notes,
        related_request_id: related_request_id_of(payload),
        place_path,
        show_notes: false,
        resolution_notes: None,
        attachment: None,
        action: e.action,
    }
}

fn file_event_dto(a: AttachmentAuditRow) -> RequestChatEventDto {
    let payload = a
        .payload_json
        .as_deref()
        .and_then(|p| serde_json::from_str::<serde_json::Value>(p).ok())
        .unwrap_or_default();
    let attachment = payload["attachment_id"]
        .as_i64()
        .map(|id| RequestChatEventFileDto {
            id,
            name: payload["name"].as_str().unwrap_or_default().to_string(),
            available: a.file.as_ref().is_some_and(|f| !f.deleted),
            mime: a.file.map(|f| f.mime).unwrap_or_default(),
        });
    RequestChatEventDto {
        audit_id: a.audit_id,
        action: a.action,
        at_utc: a.created_at_utc,
        actor_user_id: a.user_id,
        actor_name: a.user_name,
        notes: None,
        related_request_id: None,
        place_path: None,
        show_notes: false,
        resolution_notes: None,
        attachment,
    }
}

/// События заявки и её вложений по порядку. Доступ проверяет вызывающий: расследованию
/// нужны и события удалённой заявки (D-23, D-24).
pub(crate) fn events_dto_on(
    conn: &Connection,
    request_id: i64,
) -> Result<Vec<RequestChatEventDto>, AppError> {
    let rows = request_chat::list_events_on(conn, request_id)?;
    let resolution = request_chat::last_resolution_index(&rows);
    let mut events: Vec<_> = rows.into_iter().map(request_event_dto).collect();
    if let Some(i) = resolution {
        events[i].show_notes = true;
        events[i].resolution_notes = conn
            .query_row(
                "SELECT resolution_notes FROM requests WHERE id = ?1",
                [request_id],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;
    }
    events.extend(
        request_chat::list_attachment_audit_on(conn, request_id)?
            .into_iter()
            .map(file_event_dto),
    );
    events.sort_by_key(|e| (e.at_utc, e.audit_id));
    Ok(events)
}

/// Заявка, с которой объединили эту.
pub(crate) fn merged_into(events: &[RequestChatEventDto]) -> Option<i64> {
    events
        .iter()
        .rev()
        .find(|e| request_chat::bare_action(&e.action) == "repair_merged_into")
        .and_then(|e| e.related_request_id)
}

/// Курсор событий. До переноса беседы и отметок нет: непрочитанным не считается ничего,
/// как и в `unread`.
fn read_audit_id_on(
    conn: &Connection,
    request_id: i64,
    conversation_id: Option<i64>,
    user_id: i64,
) -> Result<i64, AppError> {
    match conversation_id {
        Some(conv) => request_chat::events_cursor_on(conn, conv, user_id),
        None => request_chat::max_audit_id_on(conn, request_id),
    }
}

/// Черновик заявки; у закрытой его нет (D-17, D-20).
fn draft_of_on(
    conn: &Connection,
    user_id: i64,
    conversation: &ImConversationDto,
) -> Result<Option<ImDraftDto>, AppError> {
    if conversation.read_only {
        return Ok(None);
    }
    Ok(im_ops::draft_on(conn, user_id, conversation.id)?.map(draft_dto))
}

fn draft_dto(d: im_ops::ImDraftRow) -> ImDraftDto {
    ImDraftDto {
        conversation_id: d.conversation_id,
        body: d.body,
        format: d.format,
        updated_at_utc: d.updated_at_utc,
    }
}

fn feed_group(group: &str) -> Result<FeedGroup, AppError> {
    match group {
        "active" => Ok(FeedGroup::Active),
        "closed" => Ok(FeedGroup::Closed),
        "all" => Ok(FeedGroup::All),
        _ => Err(AppError::Validation {
            field: "group".into(),
            message: "Неизвестная группа заявок".into(),
        }),
    }
}

/// `resolution_notes` - комментарий специалиста из самой заявки.
fn feed_last_dto(last: FeedLast, resolution_notes: Option<&str>) -> RequestFeedLastDto {
    let event = match last {
        FeedLast::Message(m) => {
            return RequestFeedLastDto {
                kind: RequestFeedLastKind::Message,
                author_user_id: m.author_user_id,
                author_name: m.author_name,
                at_utc: m.at_utc,
                body_text: m.text,
                deleted: m.deleted,
                files: m
                    .files
                    .into_iter()
                    .map(|f| RequestFeedFileDto {
                        name: f.name,
                        mime: f.mime,
                    })
                    .collect(),
                event: None,
            }
        }
        FeedLast::Event(LastEvent::File(f)) => file_event_dto(f),
        FeedLast::Event(LastEvent::Request(e)) => {
            // Последнее событие с результатом и есть последний результат заявки.
            let resolution = request_chat::last_resolution_index(std::slice::from_ref(&e));
            let mut dto = request_event_dto(e);
            if resolution.is_some() {
                dto.show_notes = true;
                dto.resolution_notes = resolution_notes.map(str::to_string);
            }
            dto
        }
    };
    RequestFeedLastDto {
        kind: RequestFeedLastKind::Event,
        author_user_id: event.actor_user_id,
        author_name: event.actor_name.clone(),
        at_utc: event.at_utc,
        body_text: String::new(),
        deleted: false,
        files: Vec::new(),
        event: Some(event),
    }
}

fn feed_row_dto(row: FeedRow) -> RequestFeedRowDto {
    let notes = row.request.resolution_notes.as_deref();
    RequestFeedRowDto {
        activity_at_utc: row.activity_at_utc,
        last: row.last.map(|l| feed_last_dto(l, notes)),
        unread: row.unread,
        mentions: row.mentions,
        reactions: row.reactions,
        muted: row.muted,
        involved: row.involved,
        draft: row.draft.map(draft_dto),
        request: row.request.into(),
    }
}

/// Фрагмент для строки списка: если до совпадения больше [`SNIPPET_LEAD_CHARS`] знаков,
/// начинается со слова с совпадением.
fn row_snippet(text: &str, needle: &str) -> (String, i64, i64) {
    let (snippet, start, len) = build_snippet(text, needle);
    if start <= SNIPPET_LEAD_CHARS {
        return (snippet, start, len);
    }
    let chars: Vec<char> = snippet.chars().collect();
    let Some(space) = chars[..start as usize]
        .iter()
        .rposition(|c| c.is_whitespace())
    else {
        return (snippet, start, len);
    };
    let word = space + 1;
    let cut = std::iter::once('…').chain(chars[word..].iter().copied());
    (cut.collect(), start - word as i64 + 1, len)
}

fn search_hit_dto(hit: SearchHit, needle: &str) -> RequestSearchHitDto {
    let (snippet, match_start, match_len) = row_snippet(&hit.text, needle);
    RequestSearchHitDto {
        row: feed_row_dto(hit.row),
        field: match hit.field {
            SearchField::Number => RequestSearchField::Number,
            SearchField::Subject => RequestSearchField::Subject,
            SearchField::Description => RequestSearchField::Description,
            SearchField::Inventory => RequestSearchField::Inventory,
            SearchField::Author => RequestSearchField::Author,
            SearchField::Category => RequestSearchField::Category,
            SearchField::Resolution => RequestSearchField::Resolution,
        },
        snippet,
        match_start,
        match_len,
    }
}

#[derive(Clone)]
pub struct RequestChatService {
    pub writer: Arc<WriterHandle>,
    pub readers: Arc<ReaderPool>,
    /// В фикстурах без каналов молчит.
    publisher: ImPublisher,
}

impl RequestChatService {
    pub fn new(writer: Arc<WriterHandle>, readers: Arc<ReaderPool>) -> Self {
        Self {
            writer,
            readers,
            publisher: ImPublisher::default(),
        }
    }

    #[must_use]
    pub fn with_publisher(mut self, publisher: ImPublisher) -> Self {
        self.publisher = publisher;
        self
    }

    /// Всё для вкладки «Чат»: сводка беседы, события, курсор событий, черновик.
    pub async fn open(
        &self,
        caller: &Identity,
        request_id: i64,
    ) -> Result<RequestChatOpenDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            require_viewer_on(&tx, request_id, user_id)?;
            let conv = conversation_of_on(&tx, request_id)?;
            let events = events_dto_on(&tx, request_id)?;
            let read_audit_id = read_audit_id_on(&tx, request_id, conv, user_id)?;
            let conversation = conv
                .map(|id| conversation_dto_on(&tx, user_id, id))
                .transpose()?;
            let draft = match &conversation {
                Some(c) => draft_of_on(&tx, user_id, c)?,
                None => None,
            };
            Ok(RequestChatOpenDto {
                state: match conversation {
                    Some(_) => RequestChatOpenState::Ok,
                    None => RequestChatOpenState::NotMigrated,
                },
                merged_into_request_id: merged_into(&events),
                conversation,
                events,
                read_audit_id,
                draft,
            })
        })
        .await
        .map_err(internal)?
    }

    /// Перечитать события: статус или вложения заявки изменились.
    pub async fn events(
        &self,
        caller: &Identity,
        request_id: i64,
    ) -> Result<RequestChatEventsDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            require_viewer_on(&tx, request_id, user_id)?;
            let conv = conversation_of_on(&tx, request_id)?;
            Ok(RequestChatEventsDto {
                events: events_dto_on(&tx, request_id)?,
                read_audit_id: read_audit_id_on(&tx, request_id, conv, user_id)?,
            })
        })
        .await
        .map_err(internal)?
    }

    /// События до `up_to_audit_id` увидены (D-09). Значение не выходит за последнее
    /// событие этой заявки; сигнал - только себе и только при реальном движении.
    pub async fn events_read(
        &self,
        caller: &Identity,
        request_id: i64,
        up_to_audit_id: i64,
    ) -> Result<(), AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let (conv, advanced, request) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                require_viewer_on(&tx, request_id, user_id)?;
                let conv =
                    conversation_of_on(&tx, request_id)?.ok_or_else(|| not_found(request_id))?;
                let advanced =
                    request_chat::advance_events_read_on(&tx, conv, user_id, up_to_audit_id)?;
                let request = im_ops::request_audience_on(&tx, conv)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((conv, advanced, request))
            })
            .await?;
        if advanced {
            self.publisher.state(
                StateScope::Events,
                Some(conv),
                Some(user_id),
                &[user_id],
                request.as_ref(),
            );
        }
        Ok(())
    }

    /// Непрочитанное по заявкам (D-11): персоналу по всем, сотруднику по своим.
    pub async fn unread(&self, caller: &Identity) -> Result<RequestChatUnreadDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let max_audit_id = request_chat::journal_max_id_on(&tx)?;
            if !request_chat::migrated_flag_on(&tx)? {
                return Ok(RequestChatUnreadDto {
                    max_audit_id,
                    ..Default::default()
                });
            }
            let staff = is_staff_on(&tx, user_id)?;
            Ok(RequestChatUnreadDto {
                migrated: true,
                items: request_chat::unread_items_on(&tx, user_id, staff)?
                    .into_iter()
                    .map(|i| RequestChatUnreadItemDto {
                        request_id: i.request_id,
                        count: i.count,
                        request_type: i.request_type,
                        involved: i.involved,
                        mentions: i.mentions,
                        reactions: i.reactions,
                        last_seq: i.last_seq,
                        last_audit_id: i.last_audit_id,
                    })
                    .collect(),
                muted_request_ids: request_chat::muted_request_ids_on(&tx, user_id, staff)?,
                max_audit_id,
            })
        })
        .await
        .map_err(internal)?
    }

    /// Лента заявок по активности (Phase 57): персоналу все, сотруднику свои и те, где он
    /// участник. До переноса переписки заявки отдаются тоже, пусты только данные чата.
    pub async fn feed(
        &self,
        caller: &Identity,
        req: RequestsFeedRequestDto,
    ) -> Result<RequestsFeedDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let group = feed_group(&req.group)?;
        let limit = req.limit.unwrap_or(FEED_PAGE_MAX);
        if !(1..=FEED_PAGE_MAX).contains(&limit) {
            return Err(AppError::Validation {
                field: "limit".into(),
                message: format!("Размер страницы - от 1 до {FEED_PAGE_MAX}"),
            });
        }
        if req
            .request_ids
            .as_ref()
            .is_some_and(|ids| ids.len() > FEED_IDS_MAX)
        {
            return Err(AppError::Validation {
                field: "requestIds".into(),
                message: format!("Не больше {FEED_IDS_MAX} заявок за раз"),
            });
        }
        let cursor = req.cursor.map(|c| FeedCursor {
            activity_at_utc: c.activity_at_utc,
            id: c.id,
        });
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            // Роль из БД, а не из сеанса: понижение действует сразу.
            let role = active_role_on(&tx, user_id)?.ok_or(AppError::Unauthorized)?;
            let staff = matches!(role, Role::Admin | Role::Manager);
            let (rows, has_more) = match &req.request_ids {
                Some(ids) => (
                    request_feed::feed_rows_by_ids_on(&tx, user_id, staff, ids)?,
                    false,
                ),
                None => request_feed::feed_page_on(&tx, user_id, staff, group, cursor, limit)?,
            };
            let next_cursor = rows
                .last()
                .filter(|_| has_more)
                .map(|r| RequestsFeedCursorDto {
                    activity_at_utc: r.activity_at_utc,
                    id: r.request.id,
                });
            Ok(RequestsFeedDto {
                role: role.as_str().to_string(),
                migrated: request_chat::migrated_flag_on(&tx)?,
                items: rows.into_iter().map(feed_row_dto).collect(),
                next_cursor,
            })
        })
        .await
        .map_err(internal)?
    }

    /// Поиск доступных заявок по их данным (Phase 57, D-10, D-13). От переноса переписки не
    /// зависит. `ad_register` видит только Администратор и только по своей просьбе.
    pub async fn search_requests(
        &self,
        caller: &Identity,
        req: RequestsSearchRequestDto,
    ) -> Result<RequestsSearchDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let query = req.query.trim().to_string();
        let query_len = query.chars().count();
        if query_len == 0 || query_len > SEARCH_QUERY_MAX_CHARS {
            let message = if query_len == 0 {
                "Введите запрос"
            } else {
                "Запрос слишком длинный"
            };
            return Err(AppError::Validation {
                field: "query".into(),
                message: message.into(),
            });
        }
        let limit = req.limit.unwrap_or(SEARCH_REQUESTS_MAX);
        if !(1..=SEARCH_REQUESTS_MAX).contains(&limit) {
            return Err(AppError::Validation {
                field: "limit".into(),
                message: format!("Размер страницы - от 1 до {SEARCH_REQUESTS_MAX}"),
            });
        }
        let cursor = req.cursor.map(|c| FeedCursor {
            activity_at_utc: c.activity_at_utc,
            id: c.id,
        });
        let wants_ad = req.include_ad_register.unwrap_or(false);
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            // Роль из БД, а не из сеанса: понижение действует сразу.
            let role = active_role_on(&tx, user_id)?.ok_or(AppError::Unauthorized)?;
            let page = request_feed::search_requests_on(
                &tx,
                RequestSearch {
                    user_id,
                    staff: matches!(role, Role::Admin | Role::Manager),
                    include_ad: wants_ad && role == Role::Admin,
                    query: &query,
                    cursor,
                    limit,
                },
            )?;
            // Текст запроса в журнал не пишется.
            tracing::debug!(query_len, found = page.hits.len(), "requests_search");
            Ok(RequestsSearchDto {
                items: page
                    .hits
                    .into_iter()
                    .map(|h| search_hit_dto(h, &page.needle))
                    .collect(),
                next_cursor: page.next.map(|c| RequestsFeedCursorDto {
                    activity_at_utc: c.activity_at_utc,
                    id: c.id,
                }),
            })
        })
        .await
        .map_err(internal)?
    }

    /// Поиск по сообщениям доступных заявок (D-16): персоналу по всем, сотруднику по своим.
    /// Правила запроса и страницы - как в `im_search`; до переноса ответ пустой.
    pub async fn search(
        &self,
        caller: &Identity,
        req: &RequestChatSearchRequestDto,
    ) -> Result<RequestChatSearchResponseDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let query = req.query.trim().to_string();
        let qlen = query.chars().count();
        if qlen > SEARCH_QUERY_MAX_CHARS {
            return Err(AppError::Validation {
                field: "query".into(),
                message: "Запрос слишком длинный".into(),
            });
        }
        if qlen < SEARCH_MIN_CHARS {
            return Ok(RequestChatSearchResponseDto::default());
        }
        let before_id = req.before_id;
        let limit = req.limit.unwrap_or(SEARCH_PAGE).clamp(1, SEARCH_PAGE);
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            if !request_chat::migrated_flag_on(&tx)? {
                return Ok(RequestChatSearchResponseDto::default());
            }
            let staff = is_staff_on(&tx, user_id)?;
            let (mut hits, scan_exhausted) =
                request_chat::search_on(&tx, user_id, staff, &query, before_id, limit + 1)?;
            let has_more = hits.len() as i64 > limit || scan_exhausted;
            hits.truncate(limit as usize);
            let items = hits
                .into_iter()
                .map(|h| {
                    let (snippet, match_start, match_len) = build_snippet(&h.body_text, &query);
                    RequestChatSearchItemDto {
                        message_id: h.message_id,
                        request_id: h.request_id,
                        request_type: h.request_type,
                        seq: h.seq,
                        author_name: h.author_name,
                        created_at_utc: h.created_at_utc,
                        snippet,
                        match_start,
                        match_len,
                    }
                })
                .collect();
            Ok(RequestChatSearchResponseDto { items, has_more })
        })
        .await
        .map_err(internal)?
    }

    /// Кого можно упомянуть (D-12): автор, остальные участвующие, прочие с доступом.
    pub async fn people(
        &self,
        caller: &Identity,
        request_id: i64,
    ) -> Result<RequestChatPeopleDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let viewer = require_viewer_on(&tx, request_id, user_id)?;
            let involved: HashSet<i64> = request_chat::involved_user_ids_on(&tx, request_id)?
                .into_iter()
                .collect();
            let mut items: Vec<_> = request_chat::people_with_access_on(&tx, request_id)?
                .into_iter()
                .map(|(id, full_name)| RequestChatPersonDto {
                    user_id: id,
                    full_name,
                    involved: involved.contains(&id),
                    is_author: viewer.requested_by == Some(id),
                })
                .collect();
            items.sort_by_cached_key(|p| {
                (
                    Reverse(p.is_author),
                    Reverse(p.involved),
                    fold_name(&p.full_name),
                    p.user_id,
                )
            });
            Ok(RequestChatPeopleDto { items })
        })
        .await
        .map_err(internal)?
    }

    /// Заглушение заявки: пишется строка вызывающего, сигнал уходит только ему.
    pub async fn mute(
        &self,
        caller: &Identity,
        request_id: i64,
        muted: bool,
    ) -> Result<(), AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let (conv, request) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                require_viewer_on(&tx, request_id, user_id)?;
                let conv =
                    conversation_of_on(&tx, request_id)?.ok_or_else(|| not_found(request_id))?;
                im_ops::mute_set_on(&tx, user_id, conv, muted)?;
                let request = im_ops::request_audience_on(&tx, conv)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((conv, request))
            })
            .await?;
        self.publisher.state(
            StateScope::Mute,
            Some(conv),
            Some(user_id),
            &[user_id],
            request.as_ref(),
        );
        Ok(())
    }
}
