//! ImService — ядро мессенджера (Phase 43, D-01/D-02/D-04/D-05/D-06/D-11).
//!
//! `send` и `sync` — то, что уходит наружу (маршруты — План 08);
//! `create_conversation`/`add_member`/`remove_member` — сервисные функции для
//! тестов, маршрутов у них нет (D-02). Членство строгое: ни администратор, ни
//! менеджер не получают доступа к чужой беседе.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use trackly_core::auth::Identity;
use trackly_core::auth::Role;
use trackly_core::domain::attachments::has_thumbnail_mime;
use trackly_core::domain::chat::normalize_text;
use trackly_core::domain::im::{
    body_doc_json, canonical_emoji, clamp_page_limit, is_valid_client_id, media_preview,
    member_window, name_matches, preview_text, read_only_reason, validate_emoji, ConversationKind,
    ReadOnlyReason, VisibleWindow, ADD_MEMBERS_MAX_PER_OP, EMPTY_DOC_JSON, FORWARD_MAX_TARGETS,
    IM_MAX_TEXT_CHARS, MESSAGE_INFO_ROWS_MAX, PEOPLE_SEARCH_LIMIT_DEFAULT, PEOPLE_SEARCH_LIMIT_MAX,
    PINS_MAX, PIN_LIMIT_MESSAGE, ROOM_TITLE_MAX_CHARS, SYNC_RELOAD_THRESHOLD,
};
use trackly_core::domain::im::{fold_name, SEARCH_MIN_CHARS, SEARCH_PAGE};
use trackly_core::domain::im_doc::{self, relabel_mentions, validate_doc, MentionKind};
use trackly_core::error::AppError;
use trackly_core::primitives::clock::Clock;
use trackly_infra::db::{pools::ReaderPool, writer_worker::WriterHandle};
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::im_access::{self, ConvAccess};
use trackly_infra::repos::im_ops::{self, ImEffect};
use trackly_infra::repos::im_sqlite::{
    HistoryPointer, ImConversationRow, ImMemberRow, ImMessageNew, ImMessageRow, SqliteImRepository,
    HISTORY_PAGE_DEFAULT,
};

use trackly_infra::repos::request_chat;

use super::im_publish::{ImPublisher, StateScope};
use super::presence_hub::PresenceHub;
use super::typing_limiter::{Admit, TypingLimiter};

/// Потолок длины ключа устройства в `im_typing`.
const TYPING_DEVICE_MAX: usize = 64;
use crate::dto::im::{
    ImConversationDto, ImDeleteRequestDto, ImDraftDto, ImDraftListResponseDto,
    ImDraftPutRequestDto, ImDraftPutResponseDto, ImEditRequestDto, ImEmojiRecentDto,
    ImEmojiUseRequestDto, ImEveryoneLeftDto, ImEveryoneOverviewDto, ImForwardRequestDto,
    ImForwardResponseDto, ImForwardResultDto, ImForwardedFromDto, ImHistoryRequestDto,
    ImHistoryResponseDto, ImInfoPersonDto, ImInfoReactionDto, ImInfoReaderDto, ImLastMessageDto,
    ImListResponseDto, ImMemberDto, ImMentionNoticeDto, ImMentionNoticeHideRequestDto,
    ImMentionNoticesRequestDto, ImMentionNoticesResponseDto, ImMentionsSeenRequestDto,
    ImMessageAttachmentDto, ImMessageDto, ImMessageInfoDto, ImMessageInfoRequestDto,
    ImMessagePinRequestDto, ImPersonDto, ImPinResponseDto, ImPinnedMessageDto,
    ImPresenceSnapshotDto, ImPresenceUserDto, ImReactRequestDto, ImReactionUnreadDto,
    ImReactionsSeenRequestDto, ImReactionsUnreadRequestDto, ImReactionsUnreadResponseDto,
    ImReplyToDto, ImSearchItemDto, ImSearchRequestDto, ImSearchResponseDto, ImSendOutcomeDto,
    ImSendRequestDto, ImSyncConversationDto, ImSyncRequestDto, ImSyncResponseDto,
    ImTypingRequestDto, LinkPrefsDto, LinkPrefsSetRequestDto,
};

/// Не более стольких курсоров учитывается в одном sync (T-43-04-05).
const MAX_CURSORS: usize = 500;

/// Не более стольких вышедших комнат в обзоре «для всех» (T-55.1-14).
const EVERYONE_LEFT_MAX: usize = 200;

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
    Sent(ImMessageRow, ImEffect, bool),
    Replay(ImMessageRow),
}

/// Единственная точка слоя видимости удалённого (D-06): удалённая строка отдаётся
/// пустой обёрткой без текста, вложений и реакций; клиент определяет надгробие по `deleted`.
fn to_dto(
    row: &ImMessageRow,
    caller: i64,
    names: &HashMap<i64, String>,
    extras: &mut MsgExtras,
) -> ImMessageDto {
    let own = row.author_user_id == Some(caller);
    let deleted = row.deleted;
    let (body_json, body_text) = if deleted {
        (EMPTY_DOC_JSON.to_string(), String::new())
    } else {
        (row.body_json.clone(), row.body_text.clone())
    };
    // Вложения и реакции удалённого не отдаются даже при их наличии в сборщике.
    let attachments = extras.attachments.remove(&row.id).unwrap_or_default();
    let reactions = extras.reactions.remove(&row.id).unwrap_or_default();
    let attention = extras.attention.remove(&row.id);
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
        body_json,
        body_text,
        created_at_utc: row.created_at_utc,
        reply_to_id: row.reply_to_id,
        author_full_name: if row.kind == "text" {
            row.author_user_id.and_then(|a| names.get(&a).cloned())
        } else {
            None
        },
        reply_to: extras.reply.remove(&row.id),
        attachments: if deleted { Vec::new() } else { attachments },
        edited_at_utc: row.edited_at_utc,
        deleted,
        purged: row.purged,
        reactions: if deleted { Vec::new() } else { reactions },
        forwarded_from: row.fwd_author_name.as_ref().map(|n| ImForwardedFromDto {
            author_user_id: row.fwd_author_user_id,
            author_name: n.clone(),
        }),
        attention: attention.map(|(k, _)| k.to_string()),
        attention_rev: attention.map(|(_, r)| r),
        mention_unseen: !deleted && extras.mention_unseen.contains(&row.id),
        moved_from_request_id: row.moved_from_request_id.filter(|_| !row.purged),
        read_by_other: own && !deleted && extras.read_by_other.contains(&row.id),
    }
}

/// Сборщик вложений и цитат страницы сообщений: единственное место, через которое
/// проходят history, sync и ответ на отправку (RTE-06, D-06).
#[derive(Default)]
struct MsgExtras {
    reply: HashMap<i64, ImReplyToDto>,
    attachments: HashMap<i64, Vec<ImMessageAttachmentDto>>,
    /// Реакции наполняет сборка реакций (Фаза 50, план 08).
    reactions: HashMap<i64, Vec<crate::dto::im::ImReactionDto>>,
    /// Повод внимания читателя (Фаза 51): id -> (вид, ревизия).
    attention: HashMap<i64, (&'static str, i64)>,
    /// Сообщения страницы с непросмотренным упоминанием от правки (Фаза 52, R-WR-04).
    mention_unseen: std::collections::HashSet<i64>,
    /// Свои сообщения заявки, прочитанные другой стороной выше её курсора (Фаза 56, D-08).
    read_by_other: std::collections::HashSet<i64>,
}

/// Первая непустая строка текста, не длиннее 120 знаков.
fn first_line_preview(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    if line.chars().count() > 120 {
        let cut: String = line.chars().take(120).collect();
        format!("{cut}…")
    } else {
        line.to_string()
    }
}

/// Превью сообщения: текст (для таблицы - по D-15), а без текста - правило D-06 по вложениям.
fn message_preview(body_json: &str, body_text: &str, atts: &[ImMessageAttachmentDto]) -> String {
    let t = first_line_preview(&preview_text(body_json, body_text));
    if !t.is_empty() {
        return t;
    }
    if !atts.is_empty() && atts.iter().all(|a| a.deleted) {
        return "Файл удалён".to_string();
    }
    let items: Vec<(String, String)> = atts
        .iter()
        .filter(|a| !a.deleted)
        .map(|a| (a.mime.clone(), a.name.clone()))
        .collect();
    media_preview(&items)
}

/// Строки вложений в DTO с разбивкой по id сообщения.
fn attachments_by_message(
    rows: Vec<im_ops::MessageAttachmentRow>,
) -> HashMap<i64, Vec<ImMessageAttachmentDto>> {
    let mut out: HashMap<i64, Vec<ImMessageAttachmentDto>> = HashMap::new();
    for a in rows {
        out.entry(a.message_id)
            .or_default()
            .push(ImMessageAttachmentDto {
                id: a.id,
                has_thumb: has_thumbnail_mime(&a.mime),
                name: a.name,
                mime: a.mime,
                size: a.size_bytes,
                deleted: false,
            });
    }
    out
}

/// D-19: в сообщении заявки на месте удалённых файлов остаются отметки, порядок прежний.
fn mark_gone_files_on(
    conn: &rusqlite::Connection,
    rows: &[&ImMessageRow],
    out: &mut HashMap<i64, Vec<ImMessageAttachmentDto>>,
) -> Result<(), AppError> {
    for r in rows {
        let live: Vec<i64> = out
            .get(&r.id)
            .map(|list| list.iter().map(|a| a.id).collect())
            .unwrap_or_default();
        let gone = im_ops::request_gone_files_on(conn, r, &live)?;
        if gone.is_empty() {
            continue;
        }
        let mut marks = attachments_by_message(gone)
            .remove(&r.id)
            .unwrap_or_default();
        for m in &mut marks {
            m.deleted = true;
            m.has_thumb = false;
        }
        let list = out.entry(r.id).or_default();
        list.append(&mut marks);
        list.sort_unstable_by_key(|a| a.id);
    }
    Ok(())
}

/// Вложения набора сообщений (один запрос) с разбивкой по id сообщения.
fn attachments_map_on(
    conn: &rusqlite::Connection,
    ids: &[i64],
) -> Result<HashMap<i64, Vec<ImMessageAttachmentDto>>, AppError> {
    Ok(attachments_by_message(im_ops::attachments_of_messages_on(
        conn, ids,
    )?))
}

/// Вложения строк глазами читателя. Текущему участнику - живые файлы сообщений;
/// вышедшему (`left`) - файлы ЭФФЕКТИВНОГО документа строки (снимок на `left_seq`,
/// D-30, S-CR-01): правка после выхода не открывает ему новые файлы и не прячет
/// прежние. Строки вышедшего вызывающий обязан передать уже подменёнными.
fn window_attachments_map_on(
    conn: &rusqlite::Connection,
    left: bool,
    rows: &[&ImMessageRow],
) -> Result<HashMap<i64, Vec<ImMessageAttachmentDto>>, AppError> {
    let mut live: Vec<&ImMessageRow> = rows.iter().copied().filter(|r| !r.deleted).collect();
    live.sort_unstable_by_key(|r| r.id);
    live.dedup_by_key(|r| r.id);
    if left {
        let docs: Vec<(i64, &str)> = live.iter().map(|r| (r.id, r.body_json.as_str())).collect();
        Ok(attachments_by_message(im_ops::attachments_of_docs_on(
            conn, &docs,
        )?))
    } else {
        let ids: Vec<i64> = live.iter().map(|r| r.id).collect();
        let mut out = attachments_map_on(conn, &ids)?;
        mark_gone_files_on(conn, &live, &mut out)?;
        Ok(out)
    }
}

/// Оригинал виден читателю: тот же диалог, seq и ревизия внутри окна (T-49-06-1).
fn in_window(o: &ImMessageRow, conv_id: i64, w: &VisibleWindow) -> bool {
    o.conversation_id == conv_id
        && o.seq >= w.lo_seq
        && w.hi_seq.is_none_or(|h| o.seq <= h)
        && w.max_rev.is_none_or(|m| o.rev <= m)
}

/// Оригинал цитаты глазами читателя. Вышедший читает его как на момент выхода:
/// окно проверяется без `max_rev`, затем подставляется снимок на `left_seq` (D-30),
/// и решение об удалённом принимается по строке ПОСЛЕ подстановки.
fn visible_original(
    repo: &SqliteImRepository,
    conn: &rusqlite::Connection,
    rid: i64,
    conv_id: i64,
    w: &VisibleWindow,
) -> Result<Option<ImMessageRow>, AppError> {
    let Some(o) = repo.get_message_on(conn, rid)? else {
        return Ok(None);
    };
    match w.hi_seq {
        Some(hi) => {
            let outer = VisibleWindow {
                lo_seq: w.lo_seq,
                hi_seq: w.hi_seq,
                max_rev: None,
            };
            if !in_window(&o, conv_id, &outer) {
                return Ok(None);
            }
            Ok(Some(repo.left_effective_on(conn, o, hi)?))
        }
        None => Ok(Some(o).filter(|o| in_window(o, conv_id, w))),
    }
}

/// Все DTO страницы: имена авторов, вложения (один IN-запрос) и цитаты по окну читателя.
fn build_dtos_on(
    repo: &SqliteImRepository,
    conn: &rusqlite::Connection,
    user_id: i64,
    w: &VisibleWindow,
    rows: &[&ImMessageRow],
) -> Result<Vec<ImMessageDto>, AppError> {
    // Оригиналы цитат: в пределах окна, остальные помечаются недоступными.
    let mut originals: HashMap<i64, Option<ImMessageRow>> = HashMap::new();
    for r in rows {
        if let Some(rid) = r.reply_to_id {
            if let std::collections::hash_map::Entry::Vacant(e) = originals.entry(rid) {
                e.insert(visible_original(repo, conn, rid, r.conversation_id, w)?);
            }
        }
    }
    // Вложения: неудалённые сообщения страницы + видимые неудалённые оригиналы,
    // одним запросом (решение по строке после подстановки снимка, D-30).
    let mut att_rows: Vec<&ImMessageRow> = rows.to_vec();
    att_rows.extend(originals.values().flatten());
    let atts = window_attachments_map_on(conn, w.hi_seq.is_some(), &att_rows)?;
    // Имена: авторы страницы и видимых оригиналов.
    let mut author_ids: Vec<i64> = rows.iter().filter_map(|r| r.author_user_id).collect();
    author_ids.extend(
        originals
            .values()
            .flatten()
            .filter(|o| !o.deleted)
            .filter_map(|o| o.author_user_id),
    );
    author_ids.sort_unstable();
    author_ids.dedup();
    let names = repo.user_names_on(conn, &author_ids)?;

    let mut extras = MsgExtras::default();
    for r in rows {
        let Some(rid) = r.reply_to_id else { continue };
        let dto = match originals.get(&rid).and_then(|o| o.as_ref()) {
            // D-04: цитата удалённого — без автора и превью.
            Some(o) if o.deleted => ImReplyToDto {
                id: o.id,
                seq: o.seq,
                available: false,
                author_full_name: None,
                preview: None,
                deleted: true,
            },
            Some(o) => ImReplyToDto {
                id: o.id,
                seq: o.seq,
                available: true,
                author_full_name: if o.kind == "text" {
                    o.author_user_id.and_then(|a| names.get(&a).cloned())
                } else {
                    None
                },
                preview: Some(message_preview(
                    &o.body_json,
                    &o.body_text,
                    atts.get(&o.id).map(Vec::as_slice).unwrap_or(&[]),
                )),
                deleted: false,
            },
            None => ImReplyToDto {
                id: rid,
                seq: 0,
                available: false,
                author_full_name: None,
                preview: None,
                deleted: false,
            },
        };
        extras.reply.insert(r.id, dto);
    }
    extras.attachments = rows
        .iter()
        .filter_map(|r| atts.get(&r.id).map(|v| (r.id, v.clone())))
        .collect();
    // Реакции живых сообщений страницы одним запросом; для вышедшего - до его выхода.
    let live_ids: Vec<i64> = rows.iter().filter(|r| !r.deleted).map(|r| r.id).collect();
    extras.reactions = repo
        .reactions_of_messages_on(conn, &live_ids, user_id, w.max_rev)?
        .into_iter()
        .map(|(id, v)| {
            (
                id,
                v.into_iter()
                    .map(|(emoji, count, mine)| crate::dto::im::ImReactionDto {
                        emoji,
                        count,
                        mine,
                    })
                    .collect(),
            )
        })
        .collect();
    extras.attention = repo.attention_for_page_on(conn, user_id, rows)?;
    extras.mention_unseen = repo.mention_unseen_for_page_on(conn, user_id, rows)?;
    // Страница всегда из одной беседы.
    if let Some(first) = rows.first() {
        let own: Vec<i64> = rows
            .iter()
            .filter(|r| r.author_user_id == Some(user_id) && !r.deleted)
            .map(|r| r.id)
            .collect();
        extras.read_by_other =
            request_chat::read_by_other_on(conn, first.conversation_id, user_id, &own)?;
    }
    Ok(rows
        .iter()
        .map(|r| to_dto(r, user_id, &names, &mut extras))
        .collect())
}

/// Серверные добавки сводки беседы (Фаза 48): счётчик, прочитанность собеседника,
/// имена участников и автор превью.
#[derive(Default)]
struct ConvExtras {
    unread_count: i64,
    unread_mention_count: i64,
    unread_reaction_count: i64,
    last_rev: i64,
    peer_last_read_seq: Option<i64>,
    member_names: Vec<String>,
    /// Только у вида `everyone`; заполняется через `member_count_on`.
    member_count: Option<i64>,
    last_author_name: Option<String>,
    pinned_message: Option<ImPinnedMessageDto>,
    /// Только у заявки; заполняет `conversation_dto_on`.
    request: Option<RequestRights>,
}

/// Права читателя в чате заявки (Фаза 56).
struct RequestRights {
    /// Заявка открыта (D-17).
    can_write: bool,
    /// Закрепляют Менеджеры и Администраторы, пока заявка открыта (D-14).
    can_pin: bool,
}

fn conv_extras_on(
    repo: &SqliteImRepository,
    conn: &rusqlite::Connection,
    user_id: i64,
    conv: &ImConversationRow,
    m: &ImMemberRow,
    peer: Option<&(i64, String, bool)>,
    last: Option<&ImMessageRow>,
) -> Result<ConvExtras, AppError> {
    let left = m.left_at_utc.is_some();
    // У вышедшего счётчик 0 без запроса (D-07).
    let unread_count = match conv.kind {
        // Своё условие: автор NULL считается чужим, части одного старого сообщения - одним.
        ConversationKind::Request => request_chat::request_unread_count_on(conn, conv.id, user_id)?,
        ConversationKind::Dialog
        | ConversationKind::Room
        | ConversationKind::Announcement
        | ConversationKind::Everyone => {
            if left {
                0
            } else {
                repo.unread_count_on(conn, conv.id, user_id, m.last_read_seq, m.visible_from_seq)?
            }
        }
    };
    let unread_mention_count = if left {
        0
    } else {
        repo.unread_mention_count_on(conn, conv.id, user_id, m.last_read_seq, m.visible_from_seq)?
    };
    let unread_reaction_count = if left {
        0
    } else {
        im_ops::reaction_unread_count_on(conn, user_id, conv.id, m.visible_from_seq)?
    };
    // У вышедшего окно заморожено на left_seq: дальше изменений он не увидит.
    let last_rev = match (left, m.left_seq) {
        (true, Some(ls)) => ls,
        _ => repo.last_rev_on(conn, conv.id, m.visible_from_seq)?,
    };
    let peer_last_read_seq = match (conv.kind, peer) {
        (ConversationKind::Dialog, Some(p)) => repo.member_last_read_on(conn, conv.id, p.0)?,
        (ConversationKind::Request, _) => match conv.request_id {
            Some(r) => request_chat::other_side_read_seq_on(conn, conv.id, r, user_id)?,
            None => None,
        },
        (ConversationKind::Dialog, None)
        | (
            ConversationKind::Room | ConversationKind::Announcement | ConversationKind::Everyone,
            _,
        ) => None,
    };
    let member_names = match conv.kind {
        ConversationKind::Room if !left => repo.member_names_on(conn, conv.id)?,
        ConversationKind::Room
        | ConversationKind::Dialog
        | ConversationKind::Request
        | ConversationKind::Announcement
        // Состав вычисляется: имён для мозаики у вида нет.
        | ConversationKind::Everyone => Vec::new(),
    };
    let last_author_name = match last {
        Some(r) if r.kind == "text" => match r.author_user_id {
            Some(a) => repo.user_names_on(conn, &[a])?.remove(&a),
            None => None,
        },
        _ => None,
    };
    Ok(ConvExtras {
        unread_count,
        unread_mention_count,
        unread_reaction_count,
        last_rev,
        peer_last_read_seq,
        member_names,
        member_count: None,
        last_author_name,
        pinned_message: pinned_message_on(repo, conn, conv.id, m)?,
        request: None,
    })
}

/// Число «всех» для сводки (55.1): только у вида `everyone`; `cache` держит значение,
/// чтобы список бесед считал его один раз, а не на каждую комнату.
fn member_count_on(
    conn: &rusqlite::Connection,
    kind: ConversationKind,
    cache: &mut Option<i64>,
) -> Result<Option<i64>, AppError> {
    match kind {
        ConversationKind::Everyone => {
            if cache.is_none() {
                *cache = Some(im_access::eligible_user_count_on(conn)?);
            }
            Ok(*cache)
        }
        ConversationKind::Dialog
        | ConversationKind::Room
        | ConversationKind::Request
        | ConversationKind::Announcement => Ok(None),
    }
}

/// Плашка закрепа глазами участника (D-32): только если закреплённое сообщение входит
/// в его окно видимости; для вышедшего содержимое - на момент выхода (`left_effective_on`).
/// Текст - текущая версия (после правки новая), не длиннее 100 знаков.
fn pinned_message_on(
    repo: &SqliteImRepository,
    conn: &rusqlite::Connection,
    conv_id: i64,
    m: &ImMemberRow,
) -> Result<Option<ImPinnedMessageDto>, AppError> {
    let Some((msg_id, _, _)) = repo.pinned_of_on(conn, conv_id)? else {
        return Ok(None);
    };
    let Some(mut row) = repo.get_message_on(conn, msg_id)? else {
        return Ok(None);
    };
    if row.conversation_id != conv_id || row.seq < m.visible_from_seq {
        return Ok(None);
    }
    if m.left_at_utc.is_some() {
        let Some(hi) = m.left_seq else {
            return Ok(None);
        };
        if row.seq > hi {
            return Ok(None);
        }
        row = repo.left_effective_on(conn, row, hi)?;
    }
    if row.deleted || row.kind != "text" {
        return Ok(None);
    }
    let atts = window_attachments_map_on(conn, m.left_at_utc.is_some(), &[&row])?;
    let full = message_preview(
        &row.body_json,
        &row.body_text,
        atts.get(&row.id).map(Vec::as_slice).unwrap_or(&[]),
    );
    let preview = if full.chars().count() > 100 {
        let cut: String = full.chars().take(100).collect();
        format!("{cut}…")
    } else {
        full
    };
    let author_full_name = match row.author_user_id {
        Some(a) => repo.user_names_on(conn, &[a])?.remove(&a),
        None => None,
    };
    Ok(Some(ImPinnedMessageDto {
        id: row.id,
        seq: row.seq,
        author_full_name,
        preview,
    }))
}

fn prefs_dto(r: im_ops::LinkPrefsRow) -> LinkPrefsDto {
    LinkPrefsDto {
        direction: r.direction,
        icon: r.icon,
        theme: r.theme,
        notif_enabled: r.notif_enabled,
        notif_kind: r.notif_kind,
        notif_mode: r.notif_mode,
        notif_sound: r.notif_sound,
        notif_reactions: r.notif_chat_reactions,
        notif_sound_set: r.notif_sound_set,
        notif_chat_messages: r.notif_chat_messages,
        notif_chat_mentions: r.notif_chat_mentions,
        notif_chat_reactions: r.notif_chat_reactions,
        notif_req_messages: r.notif_req_messages,
        notif_req_mentions: r.notif_req_mentions,
        notif_req_reactions: r.notif_req_reactions,
        notif_req_new: r.notif_req_new,
        notif_req_status: r.notif_req_status,
        notif_req_other: r.notif_req_other,
    }
}

/// Сборка сводки беседы для одного участника (общий путь `sync`, `list` и ответов мутаторов).
/// `read_only_window` — участник вышел (окно заморожено); итоговый `read_only`
/// включает и остальные причины (архив, отключённый собеседник).
#[allow(clippy::too_many_arguments)]
fn build_conversation_dto(
    conv: &ImConversationRow,
    m: &ImMemberRow,
    peer: Option<&(i64, String, bool)>,
    pinned_at: Option<i64>,
    last_seq: i64,
    left_window: bool,
    last_message: Option<&ImMessageRow>,
    extras: ConvExtras,
) -> ImConversationDto {
    let is_dialog = match conv.kind {
        ConversationKind::Dialog => true,
        ConversationKind::Room
        | ConversationKind::Request
        | ConversationKind::Announcement
        | ConversationKind::Everyone => false,
    };
    // У комнаты «для всех» выход - `hidden_at_utc`: `left_at_utc` там не ставится.
    let left_at = match conv.kind {
        ConversationKind::Everyone => m.hidden_at_utc,
        ConversationKind::Dialog
        | ConversationKind::Room
        | ConversationKind::Request
        | ConversationKind::Announcement => m.left_at_utc,
    };
    let reason = read_only_reason(
        left_at,
        conv.archived_at_utc,
        is_dialog,
        peer.is_none_or(|p| p.2),
    )
    .or_else(|| {
        extras
            .request
            .as_ref()
            .filter(|r| !r.can_write)
            .map(|_| ReadOnlyReason::RequestClosed)
    });
    ImConversationDto {
        id: conv.id,
        kind: conv.kind.as_str().to_string(),
        title: match conv.request_id {
            Some(id) => Some(format!("Заявка №{id}")),
            None => conv.title.clone(),
        },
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
            body_text: if r.deleted {
                String::new()
            } else {
                r.body_text.clone()
            },
            created_at_utc: r.created_at_utc,
            author_full_name: if r.deleted {
                None
            } else {
                extras.last_author_name.clone()
            },
            deleted: r.deleted,
        }),
        pinned_message: extras.pinned_message,
        muted: m.muted,
        unread_count: extras.unread_count,
        unread_mention_count: extras.unread_mention_count,
        unread_reaction_count: extras.unread_reaction_count,
        last_rev: extras.last_rev,
        peer_last_read_seq: extras.peer_last_read_seq,
        member_names: extras.member_names,
        member_count: extras.member_count,
        request_id: conv.request_id,
        can_pin: extras.request.as_ref().is_some_and(|r| r.can_pin),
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
    let mut last = v.into_iter().next_back();
    // Превью сайдбара (на копии строки; у вышедшего это уже снимок на left_seq):
    // таблица - по D-15, сообщение без текста - по вложениям (D-06).
    if let Some(r) = last.as_mut() {
        if !r.deleted {
            r.body_text = preview_text(&r.body_json, &r.body_text);
            if r.body_text.trim().is_empty() {
                let atts = window_attachments_map_on(conn, left, &[&*r])?;
                if let Some(list) = atts.get(&r.id) {
                    r.body_text = message_preview("", "", list);
                }
            }
        }
    }
    Ok(last)
}

pub(crate) fn conversation_dto_on(
    conn: &rusqlite::Connection,
    user_id: i64,
    conv_id: i64,
) -> Result<ImConversationDto, AppError> {
    let repo = SqliteImRepository;
    let not_found = || AppError::NotFound {
        entity: "im_conversation",
        id: conv_id,
    };
    let ConvAccess {
        conv,
        member: m,
        can_write,
    } = im_access::access_on(conn, conv_id, user_id)?.ok_or_else(not_found)?;
    let peer = dialog_peer_of_on(&repo, conn, &conv, user_id)?;
    let left = m.left_at_utc.is_some() && m.left_seq.is_some();
    let w = member_window(m.visible_from_seq, if left { m.left_seq } else { None });
    let last = preview_last_on(&repo, conn, conv_id, &w, left)?;
    let pinned = repo.pins_of_user_on(conn, user_id)?.get(&conv_id).copied();
    let last_seq = if left {
        m.left_seq.unwrap_or(conv.last_seq)
    } else {
        conv.last_seq
    };
    let mut extras = conv_extras_on(
        &repo,
        conn,
        user_id,
        &conv,
        &m,
        peer.as_ref(),
        last.as_ref(),
    )?;
    extras.member_count = member_count_on(conn, conv.kind, &mut None)?;
    extras.request = match conv.request_id {
        Some(r) => Some(RequestRights {
            can_write,
            can_pin: can_write && request_chat::side_on(conn, r, user_id)?.is_staff(),
        }),
        None => None,
    };
    let mut dto = build_conversation_dto(
        &conv,
        &m,
        peer.as_ref(),
        pinned,
        last_seq,
        left,
        last.as_ref(),
        extras,
    );
    // Право записи может пропасть и без причины, которую знает сводка.
    dto.read_only |= !can_write;
    Ok(dto)
}

/// Подпись системной учётной записи среди прочитавших (D-30 ф.56). ФИО в базе не меняется.
const DESKTOP_ADMIN_NAME: &str = "Администратор (десктоп)";

/// «Информация» о сообщении заявки: прочитавшие, непрочитавшие, пояснение к галочкам.
fn request_info_on(
    repo: &SqliteImRepository,
    conn: &rusqlite::Connection,
    request_id: i64,
    caller: i64,
    row: &ImMessageRow,
    out: &mut ImMessageInfoDto,
) -> Result<(), AppError> {
    let cap = MESSAGE_INFO_ROWS_MAX as usize;
    let mut readers = request_chat::message_readers_on(
        conn,
        row.conversation_id,
        row.id,
        row.seq,
        row.author_user_id,
    )?;
    let read: std::collections::HashSet<i64> = readers.iter().map(|r| r.user_id).collect();
    readers.sort_by_key(|r| (r.read_at_utc.is_none(), r.read_at_utc));
    out.readers_more = readers.len() > cap;
    readers.truncate(cap);
    out.readers = readers
        .into_iter()
        .map(|r| ImInfoReaderDto {
            user_id: r.user_id,
            full_name: if r.is_system {
                DESKTOP_ADMIN_NAME.to_string()
            } else {
                r.full_name
            },
            read_at_utc: r.read_at_utc,
            time_unknown: r.read_at_utc.is_none(),
            is_desktop_admin: r.is_system,
        })
        .collect();

    let waiting: Vec<i64> = request_chat::involved_user_ids_on(conn, request_id)?
        .into_iter()
        .filter(|id| Some(*id) != row.author_user_id && !read.contains(id))
        .collect();
    let mut unread: Vec<ImInfoPersonDto> = repo
        .user_names_on(conn, &waiting)?
        .into_iter()
        .map(|(user_id, full_name)| ImInfoPersonDto { user_id, full_name })
        .collect();
    unread.sort_by(|a, b| (&a.full_name, a.user_id).cmp(&(&b.full_name, b.user_id)));
    out.unread_more = unread.len() > cap;
    unread.truncate(cap);
    out.unread = unread;

    if row.author_user_id == Some(caller) {
        let side = request_chat::side_on(conn, request_id, caller)?;
        out.legend = Some(side.code().to_string());
    }
    Ok(())
}

/// Новое для действующего читателя: без курсора - последняя страница, дальше дельта по
/// `rev`, а если изменилось слишком много - снова страница с признаком `reload`.
fn live_messages_on(
    repo: &SqliteImRepository,
    conn: &rusqlite::Connection,
    conv: &ImConversationRow,
    cursor: Option<i64>,
    w: &VisibleWindow,
    limit: i64,
) -> Result<(Vec<ImMessageRow>, bool), AppError> {
    let Some(c) = cursor else {
        return Ok((repo.messages_last_page_on(conn, conv.id, w, limit)?, false));
    };
    if c >= conv.last_seq {
        return Ok((Vec::new(), false));
    }
    if repo.count_after_rev_on(conn, conv.id, c, w)? > SYNC_RELOAD_THRESHOLD {
        return Ok((repo.messages_last_page_on(conn, conv.id, w, limit)?, true));
    }
    // Дельта целиком, без усечения `limit`.
    let delta = repo.messages_after_rev_on(conn, conv.id, c, w, SYNC_RELOAD_THRESHOLD)?;
    Ok((delta, false))
}

/// Подготовка документа к записи: общая для send и edit, чтобы условия не расходились
/// (D-02, GWR-03/04). Ровно одно из `text` / `doc`; текст: CRLF и CR -> LF, вычистка
/// невидимых управляющих, нормализация, лимит длины; затем `validate_doc`.
/// Используют send, edit (react, pin, delete документа не готовят).
fn prepare_doc(
    text: Option<&str>,
    doc: Option<&str>,
    conversation_id: i64,
) -> Result<im_doc::ValidDoc, AppError> {
    let is_text_branch = text.is_some() && doc.is_none();
    let raw_doc = match (text, doc) {
        (Some(text), None) => {
            // WR-02: CRLF и одиночный CR (Windows, API) приводятся к LF до
            // проверки длины и валидации; в хранилище только LF.
            let unified = text.replace("\r\n", "\n").replace('\r', "\n");
            // GWR-03: невидимые управляющие символы вычищаются, а не отклоняют
            // всю вставку; пустой результат — тот же отказ, что у пустого текста.
            let cleaned = trackly_core::domain::im_doc::strip_spoofing(&unified);
            let body = normalize_text(&cleaned);
            if body.is_empty() {
                return Err(validation("text", "пустое сообщение"));
            }
            if body.chars().count() > IM_MAX_TEXT_CHARS {
                return Err(validation("text", "сообщение слишком длинное"));
            }
            body_doc_json(&body)
        }
        (None, Some(doc)) => doc.to_string(),
        _ => return Err(validation("body", "нужно ровно одно из полей text или doc")),
    };
    validate_doc(&raw_doc).map_err(|e| {
        // Код причины только в журнал (без содержимого сообщения); пользователю — русский текст.
        tracing::debug!(conversation_id, code = e.code, "im: документ отклонён");
        validation(if is_text_branch { "text" } else { "doc" }, &e.message)
    })
}

/// Адресаты упоминаний документа: id пользователя, `0` = «@все» (таблица `im_mentions`).
fn mention_targets(mentions: &[im_doc::Mention]) -> Vec<i64> {
    mentions
        .iter()
        .map(|m| match m.kind {
            MentionKind::User(u) => u,
            MentionKind::All => 0,
        })
        .collect()
}

/// Отказ на неизвестного, негодного или (в заявке) не имеющего доступа адресата: ответ
/// один, чтобы по разнице не перебирались id.
fn unknown_mention() -> AppError {
    validation("doc", "упомянут неизвестный пользователь")
}

/// Проверка упоминаний и подпись из `users` в транзакции писателя: «@все» только
/// создателю беседы и администратору, а в беседе заявки никому (D-12 ф.56); подпись не доверяется клиенту (WR-04, D-17),
/// документ перевалидируется. Упомянутый, которого сейчас нет в беседе, не причина
/// отказа (G2): он возвращается третьим значением, доставлять ему упоминание нельзя.
/// Беседа заявки строже: упомянуть можно только имеющего доступ и не системного
/// «Администратора» (D-12, D-30 ф.56), иначе упоминание раскрыло бы заявку постороннему.
/// Неизвестный id и отсутствующий негодный (удалённый, отключённый, системный) - один и
/// тот же отказ (WR-01). Используют send и edit; `saved` - упомянутые в сохранённой версии
/// ([`saved_mentions_on`]), при отправке пусто.
#[allow(clippy::too_many_arguments)]
fn resolve_mentions_on(
    conn: &rusqlite::Connection,
    repo: &SqliteImRepository,
    conv: &ImConversationRow,
    member: &ImMemberRow,
    caller_is_admin: bool,
    mentions: &[im_doc::Mention],
    saved: &[i64],
    pre_body_json: String,
    pre_body: String,
) -> Result<(String, String, Vec<i64>), AppError> {
    if !mentions.is_empty() && !conv.kind.allows_mentions() {
        return Err(validation("doc", "в этой беседе упоминания недоступны"));
    }
    let mut absent = Vec::new();
    for m in mentions {
        match m.kind {
            MentionKind::All => {
                // Политика вида раньше роли: в заявке отказ и Администратору.
                if !conv.kind.allows_mention_all() {
                    return Err(validation("doc", "в этой беседе нельзя упомянуть всех"));
                }
                if member.role != "creator" && !caller_is_admin {
                    return Err(AppError::Forbidden);
                }
            }
            MentionKind::User(uid) => {
                let row = repo.member_row_on(conn, conv.id, uid)?;
                let present = match conv.kind {
                    // Состав вычисляется: годный без строки состояния тоже в комнате,
                    // выход - это `hidden_at_utc`.
                    ConversationKind::Everyone => {
                        im_access::is_eligible_user_on(conn, uid)?
                            && row.is_none_or(|mm| mm.hidden_at_utc.is_none())
                    }
                    ConversationKind::Dialog | ConversationKind::Room => {
                        row.is_some_and(|mm| mm.left_at_utc.is_none())
                    }
                    ConversationKind::Request => {
                        let present = im_access::is_eligible_user_on(conn, uid)?
                            && im_access::access_on(conn, conv.id, uid)?.is_some();
                        if !present && saved.contains(&uid) {
                            // BE-WR-03: правке не мешает; доставленное прежде остаётся, нового нет.
                            absent.push(uid);
                            continue;
                        }
                        if !present {
                            return Err(unknown_mention());
                        }
                        true
                    }
                    ConversationKind::Announcement => {
                        im_access::access_on(conn, conv.id, uid)?.is_some()
                    }
                };
                if !present {
                    // WR-01: отсутствующим может быть только тот, кого видно в поиске
                    // людей (D-03). Удалённый, отключённый и системный отвечают тем же
                    // отказом, что несуществующий id: иначе по подписи в теле и в пометке
                    // узнаётся ФИО, а по разнице ответов перебираются id.
                    if !im_access::is_eligible_user_on(conn, uid)? {
                        return Err(unknown_mention());
                    }
                    absent.push(uid);
                }
            }
        }
    }
    if mentions.is_empty() {
        return Ok((pre_body_json, pre_body, absent));
    }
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
        let mut stmt = conn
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
    if ids.iter().any(|id| !names.contains_key(id)) {
        return Err(unknown_mention());
    }
    let relabeled =
        relabel_mentions(&pre_body_json, &|id| names.get(&id).cloned()).map_err(|e| {
            tracing::debug!(code = e.code, "im: подпись упоминания");
            validation("doc", &e.message)
        })?;
    Ok((relabeled.canonical_json, relabeled.plain_text, absent))
}

/// Кого своё сообщение упоминает сейчас, до правки; чужое и сообщение другой беседы ничего не
/// дают. Учитывается только в заявке: в комнатах и диалогах проверка упоминаний прежняя.
fn saved_mentions_on(
    conn: &rusqlite::Connection,
    repo: &SqliteImRepository,
    conv: i64,
    message_id: i64,
    author: i64,
) -> Result<Vec<i64>, AppError> {
    let Some(row) = repo
        .get_message_on(conn, message_id)?
        .filter(|m| m.conversation_id == conv && m.author_user_id == Some(author) && !m.deleted)
    else {
        return Ok(Vec::new());
    };
    let doc = validate_doc(&row.body_json);
    Ok(doc.map_or_else(|_| Vec::new(), |d| mention_targets(&d.mentions)))
}

/// Собеседник `user_id` в диалоге; у остальных видов беседы собеседника нет.
fn dialog_peer_of_on(
    repo: &SqliteImRepository,
    conn: &rusqlite::Connection,
    conv: &ImConversationRow,
    user_id: i64,
) -> Result<Option<(i64, String, bool)>, AppError> {
    match conv.kind {
        ConversationKind::Dialog => repo.dialog_peer_on(conn, conv.id, user_id),
        ConversationKind::Room
        | ConversationKind::Request
        | ConversationKind::Announcement
        | ConversationKind::Everyone => Ok(None),
    }
}

/// Доступ вызывающего к беседе; нет доступа - `NotFound` с `entity`/`id` пути, тот же
/// ответ, что и для несуществующей беседы (D-04).
fn require_access_on(
    conn: &rusqlite::Connection,
    conversation_id: i64,
    user_id: i64,
    entity: &'static str,
    id: i64,
) -> Result<ConvAccess, AppError> {
    im_access::access_on(conn, conversation_id, user_id)?.ok_or(AppError::NotFound { entity, id })
}

/// Право записи прямо сейчас (D-11), уже вычисленное доступом; отказ - `Forbidden`.
fn require_can_write(access: &ConvAccess) -> Result<(), AppError> {
    if access.can_write {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// DTO сохранённого сообщения глазами вызывающего после коммита: доступ
/// перепроверяется, без него ответ - `NotFound` пути (D-02).
fn saved_dto_on(
    repo: &SqliteImRepository,
    conn: &rusqlite::Connection,
    user_id: i64,
    row: &ImMessageRow,
    entity: &'static str,
    id: i64,
) -> Result<ImMessageDto, AppError> {
    let m = require_access_on(conn, row.conversation_id, user_id, entity, id)?.member;
    let left = m.left_seq.filter(|_| m.left_at_utc.is_some());
    let w = member_window(m.visible_from_seq, left);
    let mut v = build_dtos_on(repo, conn, user_id, &w, &[row])?;
    Ok(v.remove(0))
}

/// Текст отказа цели пересылки: без содержимого и внутренних деталей.
fn forward_error_text(e: &AppError) -> &'static str {
    match e {
        AppError::Forbidden => "В эту беседу нельзя писать",
        AppError::NotFound { .. } => "Беседа не найдена",
        AppError::Validation { .. } => "Сообщение нельзя переслать",
        _ => "Не удалось переслать",
    }
}

#[derive(Clone)]
pub struct ImService {
    pub writer: Arc<WriterHandle>,
    pub readers: Arc<ReaderPool>,
    clock: Arc<dyn Clock + Send + Sync>,
    repo: Arc<SqliteImRepository>,
    /// В фикстурах без каналов молчит.
    publisher: ImPublisher,
    /// `None` в фикстурах без хаба присутствия: снимок пуст.
    presence_hub: Option<Arc<PresenceHub>>,
    /// Частота сигналов набора; общая для всех клонов сервиса.
    typing_limiter: Arc<TypingLimiter>,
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
            publisher: ImPublisher::default(),
            presence_hub: None,
            typing_limiter: Arc::default(),
        }
    }

    /// Издатель сигналов; без него сервис молчит.
    #[must_use]
    pub fn with_publisher(mut self, publisher: ImPublisher) -> Self {
        self.publisher = publisher;
        self
    }

    #[must_use]
    pub fn with_presence_hub(mut self, hub: Arc<PresenceHub>) -> Self {
        self.presence_hub = Some(hub);
        self
    }

    /// Снимок присутствия годных пользователей, включая offline (ONL-01, D-02).
    /// Системный, отключённые и удалённые в него не входят (D-03, D-12).
    pub async fn presence_snapshot(
        &self,
        caller: &Identity,
    ) -> Result<ImPresenceSnapshotDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let readers = self.readers.clone();
        let hub = self.presence_hub.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let eligible = im_access::eligible_user_ids_on(&conn)?;
            let users = hub
                .map(|hub| hub.snapshot(Instant::now(), &eligible))
                .unwrap_or_default()
                .into_iter()
                .map(|(user_id, state)| ImPresenceUserDto { user_id, state })
                .collect();
            Ok(ImPresenceSnapshotDto { users })
        })
        .await
        .map_err(internal)?
    }

    /// Сигнал набора (ONL-02, ONL-04, D-16, D-17): ничего не сохраняется. Получают
    /// все с доступом к беседе сейчас, кроме самого отправителя. Без права писать -
    /// успех без рассылки: `Forbidden` вызвал бы у клиента тост.
    pub async fn typing(&self, caller: &Identity, dto: ImTypingRequestDto) -> Result<(), AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let ImTypingRequestDto {
            conversation_id,
            state,
            device,
        } = dto;
        // Ключ устройства не длиннее TYPING_DEVICE_MAX символов; длиннее - чужой ввод.
        if device.chars().count() > TYPING_DEVICE_MAX {
            return Err(validation("device", "Слишком длинный ключ устройства"));
        }
        let limiter = self.typing_limiter.clone();
        if limiter.would_drop(user_id, conversation_id, &device, state, Instant::now()) {
            return Ok(());
        }
        let readers = self.readers.clone();
        let publisher = self.publisher.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let access = require_access_on(
                &conn,
                conversation_id,
                user_id,
                "im_conversation",
                conversation_id,
            )?;
            let admitted = limiter.admit(user_id, conversation_id, &device, state, Instant::now());
            if admitted != Admit::Publish || !access.can_write {
                return Ok(());
            }
            let user_name = SqliteImRepository
                .user_name_on(&conn, user_id)?
                .ok_or(AppError::Unauthorized)?;
            // Адресаты заявки раньше получателей: если заявку удалят между чтениями,
            // получателей уже не будет и сигнал не уйдёт в `ImHub`.
            let request = im_ops::request_audience_on(&conn, conversation_id)?;
            let mut recipients = im_access::recipients_on(&conn, conversation_id)?;
            recipients.retain(|id| *id != user_id);
            publisher.typing(
                conversation_id,
                user_id,
                user_name,
                state,
                &recipients,
                request.as_ref(),
            );
            Ok(())
        })
        .await
        .map_err(internal)?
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
        let valid = prepare_doc(req.text.as_deref(), req.doc.as_deref(), conversation_id)?;
        let pre_body_json = valid.canonical_json;
        let pre_body = valid.plain_text;
        let mentions = valid.mentions;
        let attachment_ids = valid.attachment_ids;
        let has_files = !attachment_ids.is_empty();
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
                let access = require_access_on(
                    &tx,
                    conversation_id,
                    user_id,
                    "im_conversation",
                    conversation_id,
                )?;
                // D-11: replay раньше can_post — повтор уже сохранённого сообщения
                // отвечает оригиналом и после исключения автора; новая отправка
                // исключённого по-прежнему 403.
                if let Some(existing) =
                    repo.find_by_client_id_on(&tx, conversation_id, user_id, &client_id)?
                {
                    return Ok(Written::Replay(existing));
                }
                // BE-IN-01: до повтора заявку объединили, и сообщение ушло в целевую.
                if let Some(request_id) = access.conv.request_id.filter(|_| !access.can_write) {
                    let moved = request_chat::find_moved_by_client_id_on(
                        &tx, request_id, user_id, &client_id,
                    )?;
                    if let Some(m) = moved {
                        if im_access::access_on(&tx, m.conversation_id, user_id)?.is_some() {
                            return Ok(Written::Replay(m));
                        }
                    }
                }
                require_can_write(&access)?;
                if let Some(rid) = reply_to_id {
                    let w = member_window(access.member.visible_from_seq, None);
                    if !repo.message_live_in_window_on(&tx, conversation_id, rid, &w)? {
                        return Err(validation("replyToId", "сообщение не найдено в беседе"));
                    }
                }
                let (body_json, body, absent) = resolve_mentions_on(
                    &tx,
                    &repo,
                    &access.conv,
                    &access.member,
                    caller_is_admin,
                    &mentions,
                    &[],
                    pre_body_json,
                    pre_body,
                )?;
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
                        fwd_author_user_id: None,
                        fwd_author_name: None,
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
                // Упоминания пишутся в той же транзакции, что и сообщение (ALR-05).
                // G2: отсутствующим не доставляются, но запоминаются.
                let mut targets = mention_targets(&mentions);
                targets.retain(|uid| !absent.contains(uid));
                im_ops::mentions_replace_on(&tx, id, conversation_id, seq, seq, &targets, now)?;
                im_ops::mention_absent_replace_on(&tx, id, conversation_id, &absent)?;
                // WR-03/D-03: каждый attachmentId привязывается к живому файлу черновика
                // этого автора в этой беседе; иначе откат всей отправки.
                for aid in &attachment_ids {
                    if !im_ops::claim_draft_attachment_on(
                        &tx,
                        *aid,
                        conversation_id,
                        user_id,
                        id,
                        now,
                    )? {
                        tracing::debug!(conversation_id, "im_send: вложение недоступно");
                        return Err(validation("doc", "вложение недоступно"));
                    }
                }
                let row = repo.get_message_on(&tx, id)?.ok_or(AppError::NotFound {
                    entity: "im_message",
                    id,
                })?;
                let effect = im_ops::effect_at_on(&tx, conversation_id, row.rev)?;
                // D-02: отправка стирает черновик беседы в той же транзакции.
                let had_draft = im_ops::delete_draft_on(&tx, user_id, conversation_id)? > 0;
                tx.commit().map_err(map_rusqlite)?;
                Ok(Written::Sent(row, effect, had_draft))
            })
            .await?;

        // DTO собирается тем же сборщиком, что history и sync (окно читателя, вложения, цитата).
        let row_ref = match &written {
            Written::Replay(r) | Written::Sent(r, _, _) => r.clone(),
        };
        let dto = {
            let repo = self.repo.clone();
            let readers = self.readers.clone();
            tokio::task::spawn_blocking(move || {
                let conn = readers.acquire();
                saved_dto_on(
                    &repo,
                    &conn,
                    user_id,
                    &row_ref,
                    "im_conversation",
                    conversation_id,
                )
            })
            .await
            .map_err(internal)?
        };
        match written {
            Written::Replay(_) => Ok(ImSendOutcomeDto {
                message: dto?,
                replay: true,
            }),
            Written::Sent(_, effect, had_draft) => {
                // D-04: только после коммита, вне замыкания писателя; при replay — нет.
                if had_draft {
                    self.publisher.state(
                        StateScope::Draft,
                        Some(conversation_id),
                        Some(user_id),
                        &[user_id],
                        effect.request.as_ref(),
                    );
                }
                self.publisher.changed(&effect, Some(user_id));
                if has_files {
                    self.publisher.attachments_changed(effect.request.as_ref());
                }
                Ok(ImSendOutcomeDto {
                    message: dto?,
                    replay: false,
                })
            }
        }
    }

    /// MOP-01: правка своего сообщения (D-01: без ограничения по времени). Документ
    /// готовится теми же помощниками, что и в `send_request` (D-02); снимок прежней
    /// версии, FTS и вложения - в `im_ops::edit_message_on`, в одной транзакции писателя.
    /// Сигнал - только после коммита и только если `rev` изменился.
    pub async fn edit(
        &self,
        caller: &Identity,
        req: &ImEditRequestDto,
    ) -> Result<ImMessageDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let conversation_id = req.conversation_id;
        let message_id = req.message_id;
        let valid = prepare_doc(req.text.as_deref(), req.doc.as_deref(), conversation_id)?;
        let pre_body_json = valid.canonical_json;
        let pre_body = valid.plain_text;
        let mentions = valid.mentions;
        let attachment_ids = valid.attachment_ids;
        let tables_supported = req.tables_supported;
        let caller_is_admin = caller.role == Role::Admin;
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();

        let (outcome, effect) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let access = require_access_on(
                    &tx,
                    conversation_id,
                    user_id,
                    "im_conversation",
                    conversation_id,
                )?;
                require_can_write(&access)?;
                let saved = saved_mentions_on(&tx, &repo, conversation_id, message_id, user_id)?;
                let (body_json, body, mut absent) = resolve_mentions_on(
                    &tx,
                    &repo,
                    &access.conv,
                    &access.member,
                    caller_is_admin,
                    &mentions,
                    &saved,
                    pre_body_json,
                    pre_body,
                )?;
                let outcome = im_ops::edit_message_on(
                    &tx,
                    conversation_id,
                    message_id,
                    user_id,
                    &body_json,
                    &body,
                    &attachment_ids,
                    tables_supported,
                    now,
                )?;
                if outcome.changed {
                    // G2: доставленное до выхода адресата остаётся доставленным.
                    let delivered = im_ops::mention_user_ids_on(&tx, message_id)?;
                    absent.retain(|uid| !delivered.contains(uid));
                    let mut targets = mention_targets(&mentions);
                    targets.retain(|uid| !absent.contains(uid));
                    im_ops::mention_absent_replace_on(&tx, message_id, conversation_id, &absent)?;
                    // D-05/A8: новое упоминание получает rev правки, снятое исчезает.
                    let added = im_ops::mentions_replace_on(
                        &tx,
                        message_id,
                        conversation_id,
                        outcome.row.seq,
                        outcome.row.rev,
                        &targets,
                        now,
                    )?;
                    // R-WR-04: упоминание прочитанного сообщения, добавленное правкой.
                    im_ops::mention_unread_record_on(
                        &tx,
                        conversation_id,
                        message_id,
                        outcome.row.seq,
                        outcome.row.rev,
                        outcome.row.author_user_id,
                        &added,
                    )?;
                }
                let effect = im_ops::effect_at_on(&tx, conversation_id, outcome.row.rev)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((outcome, effect))
            })
            .await?;

        let row = outcome.row;
        let dto = {
            let repo = self.repo.clone();
            let readers = self.readers.clone();
            let row_ref = row.clone();
            tokio::task::spawn_blocking(move || {
                let conn = readers.acquire();
                saved_dto_on(
                    &repo,
                    &conn,
                    user_id,
                    &row_ref,
                    "im_conversation",
                    conversation_id,
                )
            })
            .await
            .map_err(internal)?
        };
        if outcome.changed {
            self.publisher.changed(&effect, Some(user_id));
            if outcome.files_changed {
                // Своя заявка и те, из чьих «Вложений» ушла исходная строка файла.
                for request in effect.request.iter().chain(&outcome.sources) {
                    self.publisher.attachments_changed(Some(request));
                }
            }
        }
        dto
    }

    /// MOP-02: удаление своего сообщения (D-05: без ограничения по времени; D-11: в
    /// read-only беседе нельзя). Затирание тела, FTS, реакции и закреп - в
    /// `im_ops::delete_message_on`, в одной транзакции писателя. Сигнал - только после
    /// коммита и только при реальном изменении.
    pub async fn delete(
        &self,
        caller: &Identity,
        req: &ImDeleteRequestDto,
    ) -> Result<ImMessageDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let conversation_id = req.conversation_id;
        let message_id = req.message_id;
        let now = self.clock.unix_seconds();

        let (outcome, effect) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let access = require_access_on(
                    &tx,
                    conversation_id,
                    user_id,
                    "im_conversation",
                    conversation_id,
                )?;
                require_can_write(&access)?;
                let outcome =
                    im_ops::delete_message_on(&tx, conversation_id, message_id, user_id, now)?;
                let effect = im_ops::effect_at_on(&tx, conversation_id, outcome.row.rev)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((outcome, effect))
            })
            .await?;

        let row = outcome.row;
        let dto = {
            let repo = self.repo.clone();
            let readers = self.readers.clone();
            let row_ref = row.clone();
            tokio::task::spawn_blocking(move || {
                let conn = readers.acquire();
                saved_dto_on(
                    &repo,
                    &conn,
                    user_id,
                    &row_ref,
                    "im_conversation",
                    conversation_id,
                )
            })
            .await
            .map_err(internal)?
        };
        if outcome.changed {
            self.publisher.changed(&effect, Some(user_id));
        }
        dto
    }

    /// MOP-03: реакция - идемпотентный set (`present`). D-11: в read-only беседе нельзя;
    /// D-12: счётчик «частых» и D-14: лимит - в `im_ops::react_on`, в одной транзакции
    /// писателя. Сигнал - после коммита и только при реальном изменении.
    pub async fn react(
        &self,
        caller: &Identity,
        req: &ImReactRequestDto,
    ) -> Result<ImMessageDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        // S-WR-03: только эмодзи набора чата, в канонической форме (U+FE0F не плодит дублей).
        let emoji = canonical_emoji(&req.emoji).map_err(|m| validation("emoji", m))?;
        let conversation_id = req.conversation_id;
        let message_id = req.message_id;
        let present = req.present;
        let now = self.clock.unix_seconds();

        let (outcome, effect) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let access = require_access_on(
                    &tx,
                    conversation_id,
                    user_id,
                    "im_conversation",
                    conversation_id,
                )?;
                require_can_write(&access)?;
                let w = member_window(access.member.visible_from_seq, None);
                let outcome = im_ops::react_on(
                    &tx,
                    conversation_id,
                    message_id,
                    user_id,
                    &emoji,
                    present,
                    &w,
                    now,
                )?;
                let effect = im_ops::effect_at_on(&tx, conversation_id, outcome.row.rev)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((outcome, effect))
            })
            .await?;

        let row = outcome.row;
        // D-07: владельцу сообщения - отдельный адресный сигнал scope=reaction (после коммита).
        let reaction_owner = row
            .author_user_id
            .filter(|o| *o != user_id && outcome.changed && effect.recipients.contains(o));
        let dto = {
            let repo = self.repo.clone();
            let readers = self.readers.clone();
            let row_ref = row.clone();
            tokio::task::spawn_blocking(move || {
                let conn = readers.acquire();
                saved_dto_on(
                    &repo,
                    &conn,
                    user_id,
                    &row_ref,
                    "im_conversation",
                    conversation_id,
                )
            })
            .await
            .map_err(internal)?
        };
        if outcome.changed {
            self.publisher.changed(&effect, Some(user_id));
            if let Some(owner) = reaction_owner {
                self.publisher.state(
                    StateScope::Reaction,
                    Some(conversation_id),
                    Some(owner),
                    &[owner],
                    effect.request.as_ref(),
                );
            }
        }
        dto
    }

    /// Phase 51 (D-08): непрочитанные реакции на сообщения вызывающего. Чтение; владелец -
    /// только сессия, чужих строк и вне окна видимости не отдаётся.
    pub async fn reactions_unread(
        &self,
        caller: &Identity,
        req: &ImReactionsUnreadRequestDto,
    ) -> Result<ImReactionsUnreadResponseDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let conversation_id = req.conversation_id;
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let rows = im_ops::reactions_unread_list_on(&conn, user_id, conversation_id)?;
            Ok(ImReactionsUnreadResponseDto {
                items: rows
                    .into_iter()
                    .map(|r| ImReactionUnreadDto {
                        message_id: r.message_id,
                        conversation_id: r.conversation_id,
                        seq: r.seq,
                        reactor_user_id: r.reactor_user_id,
                        reactor_full_name: r.reactor_name,
                        emoji: r.emoji,
                        created_at_utc: r.created_at_utc,
                        message_preview: r.preview,
                    })
                    .collect(),
            })
        })
        .await
        .map_err(internal)?
    }

    /// Phase 51 (D-08): реакции на перечисленные сообщения просмотрены. Стираются только
    /// строки вызывающего в этой беседе (T-51-10-01); сигнал scope=reaction - только ему,
    /// после коммита и только при реально стёртых строках.
    pub async fn reactions_seen(
        &self,
        caller: &Identity,
        req: &ImReactionsSeenRequestDto,
    ) -> Result<(), AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        if req.message_ids.len() > im_ops::REACTIONS_SEEN_MAX {
            return Err(validation(
                "messageIds",
                "слишком много сообщений за один вызов",
            ));
        }
        let conversation_id = req.conversation_id;
        let ids = req.message_ids.clone();
        let (erased, request) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                require_access_on(
                    &tx,
                    conversation_id,
                    user_id,
                    "im_conversation",
                    conversation_id,
                )?;
                let n = im_ops::reactions_seen_on(&tx, user_id, conversation_id, &ids)?;
                let request = im_ops::request_audience_on(&tx, conversation_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((n, request))
            })
            .await?;
        if erased > 0 {
            self.publisher.state(
                StateScope::Reaction,
                Some(conversation_id),
                Some(user_id),
                &[user_id],
                request.as_ref(),
            );
        }
        Ok(())
    }

    /// Фаза 52 (R-WR-04): упоминания от правок беседы просмотрены. Стираются только строки
    /// вызывающего в этой беседе; сигнал scope=read (счётчик обращений изменился; клиенты перечитывают сводку) - только ему, после коммита и только
    /// при реально стёртых строках.
    pub async fn mentions_seen(
        &self,
        caller: &Identity,
        req: &ImMentionsSeenRequestDto,
    ) -> Result<(), AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let conversation_id = req.conversation_id;
        let (erased, request) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                require_access_on(
                    &tx,
                    conversation_id,
                    user_id,
                    "im_conversation",
                    conversation_id,
                )?;
                let n = im_ops::mentions_seen_on(&tx, user_id, conversation_id)?;
                let request = im_ops::request_audience_on(&tx, conversation_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((n, request))
            })
            .await?;
        if erased > 0 {
            self.publisher.state(
                StateScope::Read,
                Some(conversation_id),
                Some(user_id),
                &[user_id],
                request.as_ref(),
            );
        }
        Ok(())
    }

    /// G2: пометки об отсутствующих в сообщениях самого вызывающего; чужих пометок
    /// не видит никто, вышедшему из беседы - пустой список.
    pub async fn mention_notices(
        &self,
        caller: &Identity,
        req: &ImMentionNoticesRequestDto,
    ) -> Result<ImMentionNoticesResponseDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let conversation_id = req.conversation_id;
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let access = require_access_on(
                &tx,
                conversation_id,
                user_id,
                "im_conversation",
                conversation_id,
            )?;
            let notices =
                if access.member.left_at_utc.is_some() || access.member.hidden_at_utc.is_some() {
                    Vec::new()
                } else {
                    im_ops::mention_absent_notices_on(&tx, user_id, conversation_id)?
                };
            Ok(ImMentionNoticesResponseDto {
                notices: notices
                    .into_iter()
                    .map(|(message_id, full_names)| ImMentionNoticeDto {
                        message_id,
                        full_names,
                    })
                    .collect(),
            })
        })
        .await
        .map_err(internal)?
    }

    /// G2 «Скрыть»: только своё сообщение этой беседы (иначе `NotFound`). Сигнал
    /// scope=mention_notice - только автору, после коммита и при изменённых строках.
    pub async fn mention_notice_hide(
        &self,
        caller: &Identity,
        req: &ImMentionNoticeHideRequestDto,
    ) -> Result<(), AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let conversation_id = req.conversation_id;
        let message_id = req.message_id;
        let now = self.clock.unix_seconds();
        let (changed, request) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                require_access_on(
                    &tx,
                    conversation_id,
                    user_id,
                    "im_conversation",
                    conversation_id,
                )?;
                let changed = im_ops::mention_absent_dismiss_on(
                    &tx,
                    user_id,
                    conversation_id,
                    message_id,
                    now,
                )?;
                let request = im_ops::request_audience_on(&tx, conversation_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((changed, request))
            })
            .await?;
        if changed {
            self.publisher.state(
                StateScope::MentionNotice,
                Some(conversation_id),
                Some(user_id),
                &[user_id],
                request.as_ref(),
            );
        }
        Ok(())
    }

    /// MOP-07: закрепить (`message_id`) или открепить (`None`) сообщение беседы.
    /// D-16: в комнате - Автор (creator) или администратор-участник; в диалоге - оба;
    /// в беседе заявки - Менеджер и Администратор по роли из БД (D-14 ф.56).
    /// D-11: в read-only беседе нельзя. Сигнал - после коммита и только при изменении.
    pub async fn message_pin(
        &self,
        caller: &Identity,
        req: &ImMessagePinRequestDto,
    ) -> Result<Option<ImPinnedMessageDto>, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let conversation_id = req.conversation_id;
        let message_id = req.message_id;
        let caller_is_admin = caller.role == Role::Admin;
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();

        let (changed, pinned, effect) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let access = require_access_on(
                    &tx,
                    conversation_id,
                    user_id,
                    "im_conversation",
                    conversation_id,
                )?;
                // Политика вида раньше права записи.
                match access.conv.kind {
                    ConversationKind::Dialog => {}
                    ConversationKind::Room | ConversationKind::Everyone => {
                        if access.member.role != "creator" && !caller_is_admin {
                            return Err(AppError::Forbidden);
                        }
                    }
                    ConversationKind::Request => match im_access::active_role_on(&tx, user_id)? {
                        Some(Role::Admin | Role::Manager) => {}
                        Some(_) | None => return Err(AppError::Forbidden),
                    },
                    ConversationKind::Announcement => return Err(AppError::Forbidden),
                }
                require_can_write(&access)?;
                let member = access.member;
                let w = member_window(member.visible_from_seq, None);
                let outcome =
                    im_ops::pin_message_on(&tx, conversation_id, message_id, user_id, &w, now)?;
                let rev = repo.last_seq_on(&tx, conversation_id)?;
                let pinned = pinned_message_on(&repo, &tx, conversation_id, &member)?;
                let effect = im_ops::effect_at_on(&tx, conversation_id, rev)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((outcome.changed, pinned, effect))
            })
            .await?;
        if changed {
            self.publisher.changed(&effect, Some(user_id));
        }
        Ok(pinned)
    }

    /// MOP-06: пересылка сообщения в несколько бесед (D-18..D-23). Источник читается как
    /// эффективное для вызывающего содержимое; право записи в источнике не требуется
    /// (D-23). Каждая цель - в своём SAVEPOINT: отказ одной не откатывает остальные.
    /// Сигнал - по одному на каждую успешную не-replay цель, после коммита.
    pub async fn forward(
        &self,
        caller: &Identity,
        req: &ImForwardRequestDto,
    ) -> Result<ImForwardResponseDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        if req.targets.is_empty() || req.targets.len() > FORWARD_MAX_TARGETS * 10 {
            return Err(validation("targets", "недопустимое число бесед"));
        }
        let mut targets: Vec<(i64, String)> = Vec::new();
        for t in &req.targets {
            if !targets.iter().any(|(c, _)| *c == t.conversation_id) {
                targets.push((t.conversation_id, t.client_msg_id.clone()));
            }
        }
        if targets.len() > FORWARD_MAX_TARGETS {
            return Err(validation("targets", "слишком много бесед"));
        }
        let source_conv = req.source_conversation_id;
        let message_id = req.message_id;
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();

        type Done = (i64, Result<(ImMessageRow, bool, ImEffect), AppError>);
        let done: Vec<Done> = self
            .writer
            .execute(move |conn| {
                let mut tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let not_found = || AppError::NotFound {
                    entity: "im_message",
                    id: message_id,
                };
                let source =
                    require_access_on(&tx, source_conv, user_id, "im_message", message_id)?;
                if !source.conv.kind.allows_forward_from() {
                    return Err(AppError::Forbidden);
                }
                let src_member = source.member;
                let left = src_member
                    .left_seq
                    .filter(|_| src_member.left_at_utc.is_some());
                let w = member_window(src_member.visible_from_seq, left);
                let src = visible_original(&repo, &tx, message_id, source_conv, &w)?
                    .ok_or_else(not_found)?;
                if src.deleted {
                    return Err(not_found());
                }
                if src.kind != "text" {
                    return Err(AppError::Forbidden);
                }
                let author_name = match src.author_user_id {
                    Some(a) => repo.user_names_on(&tx, &[a])?.remove(&a),
                    None => None,
                }
                .unwrap_or_default();
                let mut out: Vec<Done> = Vec::new();
                for (target, client_id) in &targets {
                    let sp = tx.savepoint().map_err(map_rusqlite)?;
                    let step = (|| -> Result<(ImMessageRow, bool, ImEffect), AppError> {
                        if !is_valid_client_id(client_id) {
                            return Err(validation("client_msg_id", "недопустимый идентификатор"));
                        }
                        let access =
                            require_access_on(&sp, *target, user_id, "im_conversation", *target)?;
                        if !access.conv.kind.allows_forward_to() {
                            return Err(AppError::Forbidden);
                        }
                        // Replay раньше права записи, как в send_request (D-11).
                        if repo
                            .find_by_client_id_on(&sp, *target, user_id, client_id)?
                            .is_none()
                        {
                            require_can_write(&access)?;
                        }
                        let copy = im_ops::forward_copy_on(
                            &sp,
                            &src,
                            &author_name,
                            *target,
                            user_id,
                            client_id,
                            now,
                        )?;
                        let effect = im_ops::effect_at_on(&sp, *target, copy.row.rev)?;
                        Ok((copy.row, copy.replay, effect))
                    })();
                    match step {
                        Ok(v) => {
                            sp.commit().map_err(map_rusqlite)?;
                            out.push((*target, Ok(v)));
                        }
                        Err(e) => {
                            drop(sp);
                            out.push((*target, Err(e)));
                        }
                    }
                }
                tx.commit().map_err(map_rusqlite)?;
                Ok(out)
            })
            .await?;

        let dtos = {
            let repo = self.repo.clone();
            let readers = self.readers.clone();
            let ok_rows: Vec<ImMessageRow> = done
                .iter()
                .filter_map(|(_, r)| r.as_ref().ok().map(|(row, _, _)| row.clone()))
                .collect();
            tokio::task::spawn_blocking(move || {
                let conn = readers.acquire();
                let mut out: HashMap<i64, ImMessageDto> = HashMap::new();
                for row in &ok_rows {
                    // Доступ снят после коммита: копия сохранена и сигнал уходит,
                    // но сама строка вызывающему не отдаётся.
                    match saved_dto_on(
                        &repo,
                        &conn,
                        user_id,
                        row,
                        "im_conversation",
                        row.conversation_id,
                    ) {
                        Ok(dto) => {
                            out.insert(row.conversation_id, dto);
                        }
                        Err(AppError::NotFound { .. }) => {}
                        Err(e) => return Err(e),
                    }
                }
                Ok::<_, AppError>(out)
            })
            .await
            .map_err(internal)??
        };
        let mut results = Vec::with_capacity(done.len());
        for (target, r) in done {
            match r {
                Ok((_, replay, effect)) => {
                    if !replay {
                        self.publisher.changed(&effect, Some(user_id));
                    }
                    results.push(ImForwardResultDto {
                        conversation_id: target,
                        ok: true,
                        replay,
                        message: dtos.get(&target).cloned(),
                        error: None,
                    });
                }
                Err(e) => results.push(ImForwardResultDto {
                    conversation_id: target,
                    ok: false,
                    replay: false,
                    message: None,
                    error: Some(forward_error_text(&e).to_string()),
                }),
            }
        }
        Ok(ImForwardResponseDto { results })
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

    /// Число «всех» и комнаты «для всех», из которых вызывающий вышел (D-05, D-15):
    /// только его строки, без архивных, свежие первыми.
    pub async fn everyone_overview(
        &self,
        caller: &Identity,
        query: Option<&str>,
    ) -> Result<ImEveryoneOverviewDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let query: String = query
            .unwrap_or_default()
            .chars()
            .take(ROOM_TITLE_MAX_CHARS)
            .collect();
        let repo = self.repo.clone();
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let mut left = Vec::new();
            for (conv, m) in repo.conversations_of_user_on(&tx, user_id)? {
                match conv.kind {
                    ConversationKind::Everyone => {}
                    ConversationKind::Dialog
                    | ConversationKind::Room
                    | ConversationKind::Request
                    | ConversationKind::Announcement => continue,
                }
                if m.hidden_at_utc.is_none()
                    || conv.archived_at_utc.is_some()
                    || !name_matches(conv.title.as_deref().unwrap_or_default(), &query)
                {
                    continue;
                }
                let w = member_window(0, None);
                let last = preview_last_on(&repo, &tx, conv.id, &w, false)?;
                left.push(ImEveryoneLeftDto {
                    conversation_id: conv.id,
                    last_activity_at_utc: last.map_or(conv.created_at_utc, |r| r.created_at_utc),
                    title: conv.title.unwrap_or_default(),
                });
            }
            left.sort_by(|a, b| {
                b.last_activity_at_utc
                    .cmp(&a.last_activity_at_utc)
                    .then(b.conversation_id.cmp(&a.conversation_id))
            });
            left.truncate(EVERYONE_LEFT_MAX);
            Ok::<_, AppError>(ImEveryoneOverviewDto {
                member_count: im_access::eligible_user_count_on(&tx)?,
                left,
                eligible: im_access::is_eligible_user_on(&tx, user_id)?,
            })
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
        everyone: bool,
    ) -> Result<ImConversationDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        // T-55.1-12: состав комнаты «для всех» вычисляется, присланный список отвергается.
        if everyone && !member_user_ids.is_empty() {
            return Err(validation(
                "memberUserIds",
                "Состав комнаты для всех не меняется вручную",
            ));
        }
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
                let (conv, effect) = if everyone {
                    im_ops::create_everyone_room_on(&tx, user_id, &title, now)?
                } else {
                    im_ops::create_room_on(&tx, user_id, &title, &ids, now)?
                };
                let dto = conversation_dto_on(&tx, user_id, conv)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((dto, effect))
            })
            .await?;
        self.publisher.changed(&effect, Some(user_id));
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
            self.publisher.changed(e, Some(user_id));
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
        self.publisher.changed(&effect, Some(user_id));
        Ok(dto)
    }

    /// Личный список пользователя изменился: сигнал всем его местам, без тела.
    fn publish_own_list(&self, user_id: i64, conversation_id: i64) {
        self.publisher.state(
            StateScope::List,
            Some(conversation_id),
            None,
            &[user_id],
            None,
        );
    }

    /// Возврат в комнату «для всех» после выхода (55.1, D-05, D-17).
    pub async fn room_return(
        &self,
        caller: &Identity,
        conversation_id: i64,
    ) -> Result<ImConversationDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let repo = self.repo.clone();
        let (dto, others) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let changed = im_ops::return_to_room_on(&tx, user_id, conversation_id)?;
                let dto = conversation_dto_on(&tx, user_id, conversation_id)?;
                // Остальным: вернувшийся снова виден в составе (D-05).
                let others = if changed {
                    let mut recipients = im_access::recipients_on(&tx, conversation_id)?;
                    recipients.retain(|&id| id != user_id);
                    Some(ImEffect {
                        conversation_id,
                        rev: repo.last_seq_on(&tx, conversation_id)?,
                        recipients,
                        // Вернуться можно только в комнату «для всех».
                        request: None,
                    })
                } else {
                    None
                };
                tx.commit().map_err(map_rusqlite)?;
                Ok((dto, others))
            })
            .await?;
        if let Some(effect) = others {
            self.publisher.changed(&effect, Some(user_id));
            self.publish_own_list(user_id, conversation_id);
        }
        Ok(dto)
    }

    /// «Открыть для всех» (55.1, D-04): Автор комнаты или участник-администратор.
    pub async fn room_open_to_all(
        &self,
        caller: &Identity,
        conversation_id: i64,
    ) -> Result<ImConversationDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let now = self.clock.unix_seconds();
        let caller_is_admin = caller.role == Role::Admin;
        let (dto, effect, dropped) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                // WR-03: негодные участники после смены вида в получателях не значатся.
                let dropped = im_ops::ineligible_member_ids_on(&tx, conversation_id)?;
                let effect = im_ops::open_room_to_all_on(
                    &tx,
                    user_id,
                    conversation_id,
                    now,
                    caller_is_admin,
                )?;
                let dto = conversation_dto_on(&tx, user_id, conversation_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((dto, effect, dropped))
            })
            .await?;
        self.publisher.changed(&effect, Some(user_id));
        // Комната у них в кэше: сигнал списка, как у вышедшего (`publish_own_list`).
        for id in dropped {
            self.publish_own_list(id, conversation_id);
        }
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
        self.publisher.changed(&effect, Some(user_id));
        // Вышедшего из комнаты «для всех» среди получателей уже нет, а остальные его
        // устройства обязаны убрать строку (D-05).
        if dto.kind == ConversationKind::Everyone.as_str() {
            self.publish_own_list(user_id, conversation_id);
        }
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
        self.publisher.changed(&effect, Some(user_id));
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
            let access = require_access_on(
                &tx,
                conversation_id,
                user_id,
                "im_conversation",
                conversation_id,
            )?;
            if access.member.left_at_utc.is_some() || access.member.hidden_at_utc.is_some() {
                return Err(AppError::Forbidden);
            }
            match access.conv.kind {
                ConversationKind::Dialog | ConversationKind::Room | ConversationKind::Everyone => {}
                ConversationKind::Request => {
                    return Err(validation(
                        "conversationId",
                        "Операция доступна только для комнат",
                    ));
                }
                ConversationKind::Announcement => {
                    return Err(AppError::NotFound {
                        entity: "im_conversation",
                        id: conversation_id,
                    });
                }
            }
            // Преемника знает только сервер; подсказка - одному Автору (D-18).
            let successor = match access.conv.kind {
                ConversationKind::Everyone if access.member.role == "creator" => {
                    im_ops::everyone_successor_on(&tx, conversation_id, user_id)?
                }
                ConversationKind::Everyone
                | ConversationKind::Dialog
                | ConversationKind::Room
                | ConversationKind::Request
                | ConversationKind::Announcement => None,
            };
            Ok(repo
                .member_list_on(&tx, conversation_id)?
                .into_iter()
                .map(|r| ImMemberDto {
                    is_successor: successor == Some(r.user_id),
                    user_id: r.user_id,
                    full_name: r.full_name,
                    role: r.role,
                    joined_at_utc: r.joined_at_utc,
                    left: r.left,
                })
                .collect())
        })
        .await
        .map_err(internal)?
    }

    /// «Информация о сообщении» (MOP-05): прочитавшие со временем, непрочитавшие,
    /// реакции с ФИО; в диалоге - время прочтения собеседником. Чтение по окну
    /// видимости вызывающего; без доступа, вне окна и удалённое - NotFound.
    /// В заявке прочитавшие - любые, непрочитавшие - только участвующие (D-07 ф.56).
    pub async fn message_info(
        &self,
        caller: &Identity,
        req: &ImMessageInfoRequestDto,
    ) -> Result<ImMessageInfoDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let conv = req.conversation_id;
        let message_id = req.message_id;
        let repo = self.repo.clone();
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let not_found = || AppError::NotFound {
                entity: "im_message",
                id: message_id,
            };
            let access = require_access_on(&tx, conv, user_id, "im_message", message_id)?;
            let m = access.member;
            let left = m.left_seq.filter(|_| m.left_at_utc.is_some());
            let w = member_window(m.visible_from_seq, left);
            let row = repo
                .get_message_on(&tx, message_id)?
                .ok_or_else(not_found)?;
            // S-WR-01: вышедшему окно проверяется без `max_rev` (реакция или правка после
            // выхода бампит rev, но сообщение в его ленте есть), удалённость - по снимку
            // на `left_seq` (D-30), как в `authorize_im`.
            let visible = match left {
                Some(hi) => {
                    let outer = VisibleWindow {
                        lo_seq: w.lo_seq,
                        hi_seq: w.hi_seq,
                        max_rev: None,
                    };
                    repo.message_in_window_on(&tx, conv, message_id, &outer)?
                        && !repo.left_effective_on(&tx, row.clone(), hi)?.deleted
                }
                None => repo.message_live_in_window_on(&tx, conv, message_id, &w)?,
            };
            if row.conversation_id != conv || row.kind != "text" || !visible {
                return Err(not_found());
            }
            let mut out = ImMessageInfoDto {
                frozen: left.is_some(),
                ..Default::default()
            };
            // S-CR-04: вышедшему ответ заморожен на момент выхода - прочтения не позже
            // `left_at_utc`, без текущего состава («Ещё не прочитали» пусто).
            let frozen_at = m.left_at_utc.filter(|_| left.is_some());
            let cap = MESSAGE_INFO_ROWS_MAX as usize;

            match access.conv.kind {
                ConversationKind::Dialog => {
                    if let Some((peer_id, _, _)) = repo.dialog_peer_on(&tx, conv, user_id)? {
                        if row.author_user_id != Some(peer_id) {
                            if let Some(until) = frozen_at {
                                let frozen = repo.message_readers_until_on(
                                    &tx,
                                    conv,
                                    row.seq,
                                    row.author_user_id,
                                    until,
                                )?;
                                out.peer_read_at_utc = frozen
                                    .into_iter()
                                    .find(|(id, _, _)| *id == peer_id)
                                    .map(|(_, _, at)| at);
                            } else {
                                let peer_read = repo
                                    .member_last_read_on(&tx, conv, peer_id)?
                                    .is_some_and(|l| l >= row.seq);
                                if peer_read {
                                    let t = repo.read_times_on(&tx, conv, row.seq, &[peer_id])?;
                                    match t.get(&peer_id).copied().flatten() {
                                        Some(at) => out.peer_read_at_utc = Some(at),
                                        None => out.peer_read_time_unknown = true,
                                    }
                                }
                            }
                        }
                    }
                }
                ConversationKind::Room | ConversationKind::Everyone => {
                    if let Some(until) = frozen_at {
                        let mut items: Vec<ImInfoReaderDto> = repo
                            .message_readers_until_on(
                                &tx,
                                conv,
                                row.seq,
                                row.author_user_id,
                                until,
                            )?
                            .into_iter()
                            .map(|(id, name, at)| ImInfoReaderDto {
                                user_id: id,
                                full_name: name,
                                read_at_utc: Some(at),
                                time_unknown: false,
                                is_desktop_admin: false,
                            })
                            .collect();
                        items.sort_by_key(|r| r.read_at_utc);
                        if items.len() > cap {
                            items.truncate(cap);
                            out.readers_more = true;
                        }
                        out.readers = items;
                    } else {
                        let all =
                            repo.message_readers_on(&tx, conv, row.seq, row.author_user_id)?;
                        let ids: Vec<i64> = all.iter().map(|(i, _)| *i).collect();
                        let times = repo.read_times_on(&tx, conv, row.seq, &ids)?;
                        let mut items: Vec<ImInfoReaderDto> = all
                            .into_iter()
                            .map(|(id, name)| {
                                let at = times.get(&id).copied().flatten();
                                ImInfoReaderDto {
                                    user_id: id,
                                    full_name: name,
                                    read_at_utc: at,
                                    time_unknown: at.is_none(),
                                    is_desktop_admin: false,
                                }
                            })
                            .collect();
                        // Сначала с известным временем (по возрастанию), затем без времени; ФИО - порядок запроса.
                        items.sort_by_key(|r| (r.read_at_utc.is_none(), r.read_at_utc));
                        if items.len() > cap {
                            items.truncate(cap);
                            out.readers_more = true;
                        }
                        out.readers = items;

                        let mut unread = repo.message_unread_on(
                            &tx,
                            conv,
                            row.seq,
                            row.author_user_id,
                            MESSAGE_INFO_ROWS_MAX + 1,
                        )?;
                        if unread.len() > cap {
                            unread.truncate(cap);
                            out.unread_more = true;
                        }
                        out.unread = unread
                            .into_iter()
                            .map(|(user_id, full_name)| ImInfoPersonDto { user_id, full_name })
                            .collect();
                    }
                }
                ConversationKind::Request => {
                    if let Some(request_id) = access.conv.request_id {
                        request_info_on(&repo, &tx, request_id, user_id, &row, &mut out)?;
                    }
                }
                ConversationKind::Announcement => {}
            }

            let mut groups: Vec<ImInfoReactionDto> = Vec::new();
            for (emoji, uid, name) in repo.reaction_users_on(&tx, message_id, w.max_rev)? {
                let person = ImInfoPersonDto {
                    user_id: uid,
                    full_name: name,
                };
                match groups.iter_mut().find(|g| g.emoji == emoji) {
                    Some(g) => g.users.push(person),
                    None => groups.push(ImInfoReactionDto {
                        emoji,
                        users: vec![person],
                    }),
                }
            }
            out.reactions = groups;
            Ok(out)
        })
        .await
        .map_err(internal)?
    }

    /// Поиск по сообщениям (MOP-08, D-27, D-29): членство и окно видимости - в SQL
    /// репозитория. Короче `SEARCH_MIN_CHARS` знаков - пустой ответ. Сниппет и позиция
    /// совпадения считаются по оригинальному тексту.
    pub async fn search(
        &self,
        caller: &Identity,
        req: &ImSearchRequestDto,
    ) -> Result<ImSearchResponseDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let query = req.query.trim().to_string();
        let qlen = query.chars().count();
        if qlen > SEARCH_QUERY_MAX_CHARS {
            return Err(validation("query", "Запрос слишком длинный"));
        }
        if qlen < SEARCH_MIN_CHARS {
            return Ok(ImSearchResponseDto::default());
        }
        let before_id = req.before_id;
        let repo = self.repo.clone();
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let (mut hits, scan_exhausted) =
                repo.search_messages_scan_on(&conn, user_id, &query, before_id, SEARCH_PAGE + 1)?;
            // S-IN-04: короткий поиск упёрся в потолок скана - «Показать ещё» остаётся.
            let has_more = hits.len() as i64 > SEARCH_PAGE || scan_exhausted;
            hits.truncate(SEARCH_PAGE as usize);
            let mut items = Vec::with_capacity(hits.len());
            for h in hits {
                let author_full_name = match h.author_user_id {
                    Some(a) => repo.user_name_on(&conn, a)?,
                    None => None,
                };
                let conversation_title = match repo.conversation_row_on(&conn, h.conversation_id)? {
                    Some(c) => match c.kind {
                        ConversationKind::Dialog => repo
                            .dialog_peer_on(&conn, h.conversation_id, user_id)?
                            .map(|(_, name, _)| name),
                        ConversationKind::Room
                        | ConversationKind::Request
                        | ConversationKind::Announcement
                        | ConversationKind::Everyone => c.title,
                    },
                    None => None,
                };
                let (snippet, match_start, match_len) = build_snippet(&h.body_text, &query);
                items.push(ImSearchItemDto {
                    message_id: h.message_id,
                    conversation_id: h.conversation_id,
                    seq: h.seq,
                    created_at_utc: h.created_at_utc,
                    author_full_name,
                    conversation_title,
                    snippet,
                    match_start,
                    match_len,
                });
            }
            Ok::<_, AppError>(ImSearchResponseDto { items, has_more })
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
                let access = require_access_on(
                    &tx,
                    conversation_id,
                    user_id,
                    "im_conversation",
                    conversation_id,
                )?;
                if !access.conv.kind.allows_personal_pin() {
                    return Err(AppError::Forbidden);
                }
                // WR-04: выход из комнаты «для всех» её открепляет (`leave_everyone_on`),
                // иначе невидимая беседа занимала бы место из PINS_MAX. Закрепить её снова
                // можно только после возврата; открепить - всегда.
                if pinned
                    && matches!(access.conv.kind, ConversationKind::Everyone)
                    && access.member.hidden_at_utc.is_some()
                {
                    return Err(validation("conversationId", "Вы вышли из этой комнаты"));
                }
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

    /// «Часто используемые» эмодзи пользователя (D-18, RTE-07).
    pub async fn emoji_recent_list(&self, caller: &Identity) -> Result<ImEmojiRecentDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let items = im_ops::emoji_recent_list_on(&conn, user_id)?;
            Ok(ImEmojiRecentDto { items })
        })
        .await
        .map_err(internal)?
    }

    /// Учёт использования эмодзи вызывающим; строка проверяется, набор эмодзи на
    /// сервере не сверяется. Сигнал не публикуется: клиент перечитывает список сам.
    pub async fn emoji_use(
        &self,
        caller: &Identity,
        req: &ImEmojiUseRequestDto,
    ) -> Result<ImEmojiRecentDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        // Эмодзи набора - в канонической форме реакций (один ключ в «частых»); прочее -
        // прежняя проверка D-12 (список личный, всем не показывается).
        let emoji = canonical_emoji(&req.emoji)
            .or_else(|_| validate_emoji(&req.emoji).map(|()| req.emoji.clone()))
            .map_err(|m| validation("emoji", m))?;
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                im_ops::emoji_use_on(&tx, user_id, &emoji, now)?;
                let items = im_ops::emoji_recent_list_on(&tx, user_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(ImEmojiRecentDto { items })
            })
            .await
    }

    /// Оформление пользователя (D-08/D-10): направление и значок; без строки — `A` и 3.
    pub async fn link_prefs_get(&self, caller: &Identity) -> Result<LinkPrefsDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            Ok(prefs_dto(im_ops::prefs_get_on(&conn, user_id)?))
        })
        .await
        .map_err(internal)?
    }

    /// Запись оформления только в строку пользователя из сессии; значения по белому
    /// списку. Сигнал `scope=prefs` уходит только самому пользователю.
    pub async fn link_prefs_set(
        &self,
        caller: &Identity,
        req: &LinkPrefsSetRequestDto,
    ) -> Result<LinkPrefsDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let patch = im_ops::PrefsPatch {
            direction: req.direction.clone(),
            icon: req.icon,
            theme: req.theme.clone(),
            notif_enabled: req.notif_enabled,
            notif_kind: req.notif_kind.clone(),
            notif_mode: req.notif_mode.clone(),
            notif_sound: req.notif_sound,
            notif_reactions: req.notif_reactions,
            notif_sound_set: req.notif_sound_set.clone(),
            notif_chat_messages: req.notif_chat_messages,
            notif_chat_mentions: req.notif_chat_mentions,
            notif_chat_reactions: req.notif_chat_reactions,
            notif_req_messages: req.notif_req_messages,
            notif_req_mentions: req.notif_req_mentions,
            notif_req_reactions: req.notif_req_reactions,
            notif_req_new: req.notif_req_new,
            notif_req_status: req.notif_req_status,
            notif_req_other: req.notif_req_other,
        };
        if patch.is_empty() {
            return Err(validation("direction", "Не указано, что менять"));
        }
        let now = self.clock.unix_seconds();
        let out = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                im_ops::prefs_set_on(&tx, user_id, &patch, now)?;
                let row = im_ops::prefs_get_on(&tx, user_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(prefs_dto(row))
            })
            .await?;
        self.publisher
            .state(StateScope::Prefs, None, None, &[user_id], None);
        Ok(out)
    }

    /// Заглушение беседы (Phase 51, D-01): бессрочное, пишется только строка вызывающего.
    /// Сигнал `scope=mute` уходит только ему (все его места) и только после коммита.
    pub async fn mute(
        &self,
        caller: &Identity,
        conversation_id: i64,
        muted: bool,
    ) -> Result<(), AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let request = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                require_access_on(
                    &tx,
                    conversation_id,
                    user_id,
                    "im_conversation",
                    conversation_id,
                )?;
                im_ops::mute_set_on(&tx, user_id, conversation_id, muted)?;
                let request = im_ops::request_audience_on(&tx, conversation_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(request)
            })
            .await?;
        self.publisher.state(
            StateScope::Mute,
            Some(conversation_id),
            Some(user_id),
            &[user_id],
            request.as_ref(),
        );
        Ok(())
    }

    /// «Убрать из списка» (D-14): только для вышедшего/исключённого участника.
    /// Сигнал `scope=list` — только самому пользователю и только при реальной метке.
    pub async fn hide(&self, caller: &Identity, conversation_id: i64) -> Result<(), AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let repo = self.repo.clone();
        let now = self.clock.unix_seconds();
        let marked = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let access = require_access_on(
                    &tx,
                    conversation_id,
                    user_id,
                    "im_conversation",
                    conversation_id,
                )?;
                match access.conv.kind {
                    ConversationKind::Dialog | ConversationKind::Room => {}
                    ConversationKind::Request | ConversationKind::Announcement => {
                        return Err(AppError::Forbidden);
                    }
                    // D-05: из списка эту комнату убирает выход, а не «Убрать из списка».
                    ConversationKind::Everyone => {
                        return Err(validation(
                            "conversationId",
                            "Состав комнаты для всех не меняется вручную",
                        ));
                    }
                }
                if access.member.left_at_utc.is_none() {
                    return Err(validation(
                        "conversationId",
                        "Убрать из списка можно только беседу, из которой вы вышли",
                    ));
                }
                let marked = im_ops::hide_on(&tx, conversation_id, user_id, now)?;
                // Открепить скрытую негде: без этого она занимала бы место из PINS_MAX навсегда.
                repo.unpin_on(&tx, user_id, conversation_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(marked)
            })
            .await?;
        if marked {
            self.publisher.state(
                StateScope::List,
                Some(conversation_id),
                None,
                &[user_id],
                None,
            );
        }
        Ok(())
    }

    /// Черновик (D-01/D-02): одна строка на (пользователь, беседа); пустое тело удаляет.
    /// Сигнал `scope=draft` — только самому пользователю, без текста (D-13).
    pub async fn draft_put(
        &self,
        caller: &Identity,
        req: &ImDraftPutRequestDto,
    ) -> Result<ImDraftPutResponseDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let format = req.format.as_deref().unwrap_or("text");
        if format != "text" && format != "doc" {
            return Err(validation("format", "Недопустимый формат черновика"));
        }
        let is_doc = format == "doc";
        let (store_body, draft_empty) = if is_doc {
            // Лимиты те же, что при отправке; привязка файлов проверяется только при отправке.
            match validate_doc(&req.body) {
                Ok(valid) => (valid.canonical_json, false),
                // Пустой документ без медиа - это «нет черновика» (строка удаляется).
                Err(e) if e.code == "empty_doc" => (String::new(), true),
                Err(e) => {
                    tracing::debug!(code = e.code, "im_draft_put: документ отклонён");
                    return Err(validation("body", &e.message));
                }
            }
        } else {
            if req.body.chars().count() > IM_MAX_TEXT_CHARS {
                return Err(validation("body", "черновик слишком длинный"));
            }
            (req.body.clone(), req.body.is_empty())
        };
        let draft_format: &'static str = if is_doc { "doc" } else { "text" };
        let conversation_id = req.conversation_id;
        let body = store_body;
        let now = self.clock.unix_seconds();
        let (updated, request) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                require_can_write(&require_access_on(
                    &tx,
                    conversation_id,
                    user_id,
                    "im_conversation",
                    conversation_id,
                )?)?;
                let updated = if draft_empty {
                    im_ops::delete_draft_on(&tx, user_id, conversation_id)?;
                    now
                } else {
                    im_ops::upsert_draft_on(
                        &tx,
                        user_id,
                        conversation_id,
                        &body,
                        draft_format,
                        now,
                    )?;
                    tx.query_row(
                        "SELECT updated_at_utc FROM im_drafts \
                         WHERE user_id = ?1 AND conversation_id = ?2",
                        [user_id, conversation_id],
                        |r| r.get::<_, i64>(0),
                    )
                    .map_err(map_rusqlite)?
                };
                let request = im_ops::request_audience_on(&tx, conversation_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((updated, request))
            })
            .await?;
        self.publisher.state(
            StateScope::Draft,
            Some(conversation_id),
            Some(user_id),
            &[user_id],
            request.as_ref(),
        );
        Ok(ImDraftPutResponseDto {
            updated_at_utc: updated,
        })
    }

    /// Все черновики пользователя, кроме бесед, где писать уже нельзя. Черновики заявок
    /// отдаёт `request_chat_open` (D-20 ф.56).
    pub async fn draft_list(&self, caller: &Identity) -> Result<ImDraftListResponseDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let mut drafts = Vec::new();
            for d in im_ops::list_drafts_on(&tx, user_id)? {
                if !im_access::access_on(&tx, d.conversation_id, user_id)?
                    .is_some_and(|a| a.can_write)
                {
                    continue;
                }
                drafts.push(ImDraftDto {
                    conversation_id: d.conversation_id,
                    body: d.body,
                    format: d.format,
                    updated_at_utc: d.updated_at_utc,
                });
            }
            Ok(ImDraftListResponseDto { drafts })
        })
        .await
        .map_err(internal)?
    }

    /// Отметка прочтения (Phase 48 D-07): курсор монотонен и не выходит за `last_seq`.
    /// Сигнал `im_state_changed` — только при реальном продвижении, после коммита:
    /// себе (все места) и, в диалоге, собеседнику (для ✓✓). В заявке - один сигнал без
    /// владельца всем с доступом: ✓✓ меняется у авторов сообщений (D-08 ф.56).
    pub async fn mark_read(
        &self,
        caller: &Identity,
        conversation_id: i64,
        up_to_seq: i64,
    ) -> Result<ImConversationDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        if up_to_seq <= 0 {
            return Err(validation("upToSeq", "должен быть положительным"));
        }
        let now = self.clock.unix_seconds();
        let (dto, advanced, recipients, request) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                im_ops::require_active_caller_on(&tx, user_id)?;
                let repo = SqliteImRepository;
                let conv = require_access_on(
                    &tx,
                    conversation_id,
                    user_id,
                    "im_conversation",
                    conversation_id,
                )?
                .conv;
                let advanced = match conv.kind {
                    ConversationKind::Request => request_chat::advance_request_read_on(
                        &tx,
                        conversation_id,
                        user_id,
                        up_to_seq,
                        now,
                    )?,
                    ConversationKind::Dialog
                    | ConversationKind::Room
                    | ConversationKind::Announcement
                    | ConversationKind::Everyone => {
                        im_ops::advance_read_on(&tx, conversation_id, user_id, up_to_seq, now)?
                    }
                };
                let mut recipients = vec![user_id];
                if let Some(peer) = dialog_peer_of_on(&repo, &tx, &conv, user_id)? {
                    recipients.push(peer.0);
                }
                let dto = conversation_dto_on(&tx, user_id, conversation_id)?;
                let request = im_ops::request_audience_on(&tx, conversation_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((dto, advanced, recipients, request))
            })
            .await?;
        if advanced {
            self.publisher.state(
                StateScope::Read,
                Some(conversation_id),
                None,
                &recipients,
                request.as_ref(),
            );
        }
        Ok(dto)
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
            let mut everyone_count = None;
            let hidden = repo.hidden_conversation_ids_on(&tx, user_id)?;
            for (conv, m) in repo.conversations_of_user_on(&tx, user_id)? {
                if hidden.contains(&conv.id) {
                    continue;
                }
                let peer = dialog_peer_of_on(&repo, &tx, &conv, user_id)?;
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
                let mut extras =
                    conv_extras_on(&repo, &tx, user_id, &conv, &m, peer.as_ref(), last.as_ref())?;
                extras.member_count = member_count_on(&tx, conv.kind, &mut everyone_count)?;
                let dto = build_conversation_dto(
                    &conv,
                    &m,
                    peer.as_ref(),
                    pins.get(&conv.id).copied(),
                    last_seq,
                    left,
                    last.as_ref(),
                    extras,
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

    /// Страница истории беседы (Фаза 48, CHT-08): до, после или вокруг `seq`,
    /// либо последняя; границы окна видимости участника режутся в SQL.
    pub async fn history(
        &self,
        caller: &Identity,
        req: &ImHistoryRequestDto,
    ) -> Result<ImHistoryResponseDto, AppError> {
        let Some(user_id) = caller.user_id else {
            return Err(AppError::Forbidden);
        };
        let pointer = match (req.before_seq, req.after_seq, req.around_seq) {
            (None, None, None) => HistoryPointer::Last,
            (Some(s), None, None) => HistoryPointer::Before(s),
            (None, Some(s), None) => HistoryPointer::After(s),
            (None, None, Some(s)) => HistoryPointer::Around(s),
            _ => {
                return Err(validation(
                    "pointer",
                    "Укажите не более одного из beforeSeq, afterSeq, aroundSeq",
                ))
            }
        };
        let limit = req.limit.unwrap_or(HISTORY_PAGE_DEFAULT);
        let conversation_id = req.conversation_id;
        let repo = self.repo.clone();
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            // T-48-05-01: доступ до чтения; без него - NotFound.
            let m = require_access_on(
                &tx,
                conversation_id,
                user_id,
                "im_conversation",
                conversation_id,
            )?
            .member;
            let left = match (m.left_at_utc, m.left_seq) {
                (None, _) => None,
                // Вышедший без границы окна действующим не становится (отказ закрытый).
                (Some(_), None) => return Err(AppError::Forbidden),
                (Some(_), seq) => seq,
            };
            let w = member_window(m.visible_from_seq, left);
            // T-48-06-03: ветка выбирается по состоянию участника, не по запросу.
            let (rows, has_older, has_newer) = if left.is_some() {
                repo.left_view_page_on(&tx, conversation_id, &w, pointer, limit)?
            } else {
                repo.history_page_on(&tx, conversation_id, &w, pointer, limit)?
            };
            let refs: Vec<&ImMessageRow> = rows.iter().collect();
            let messages = build_dtos_on(&repo, &tx, user_id, &w, &refs)?;
            Ok::<_, AppError>(ImHistoryResponseDto {
                messages,
                has_older,
                has_newer,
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
        // T-48-03-01/03: фильтр недоверенный, потолок как у курсоров; чужие id
        // отсекаются тем же путём (список строится от членства), id заявок - доступом.
        let only: Option<std::collections::HashSet<i64>> = req
            .conversation_ids
            .as_ref()
            .map(|v| v.iter().copied().take(MAX_CURSORS).collect());
        let repo = self.repo.clone();
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || {
            let conn = readers.acquire();
            im_ops::require_active_caller_on(&conn, user_id)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            let mut out = Vec::new();
            let mut everyone_count = None;
            let hidden = repo.hidden_conversation_ids_on(&tx, user_id)?;
            let pins = repo.pins_of_user_on(&tx, user_id)?;
            // Чужие беседы сюда не попадают вовсе: список строится от членства,
            // id из cursors без членства игнорируются молча.
            for (conv, m) in repo.conversations_of_user_on(&tx, user_id)? {
                if hidden.contains(&conv.id) {
                    continue;
                }
                if m.left_at_utc.is_some() && m.left_seq.is_none() {
                    continue; // вышедший без границы окна: отказ закрытый
                }
                let cursor = cursors.get(&conv.id).copied();
                if cursor.is_none() && only.as_ref().is_some_and(|o| !o.contains(&conv.id)) {
                    continue;
                }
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
                            // WR-01: сводка диалога отдаётся всегда — состояние
                            // read-only (peer_disabled) меняется без новых сообщений.
                            Some(c) if c >= conv.last_seq => match conv.kind {
                                ConversationKind::Dialog => {
                                    (Vec::new(), false, conv.last_seq, false)
                                }
                                ConversationKind::Room
                                | ConversationKind::Request
                                | ConversationKind::Announcement
                                | ConversationKind::Everyone => continue,
                            },
                            _ => {
                                let (messages, reload) =
                                    live_messages_on(&repo, &tx, &conv, cursor, &w, limit)?;
                                (messages, reload, conv.last_seq, false)
                            }
                        }
                    }
                };
                let peer = dialog_peer_of_on(&repo, &tx, &conv, user_id)?;
                let w = member_window(
                    m.visible_from_seq,
                    if read_only { m.left_seq } else { None },
                );
                let left_now = m.left_at_utc.is_some() && m.left_seq.is_some();
                let last = preview_last_on(&repo, &tx, conv.id, &w, left_now)?;
                let mut extras =
                    conv_extras_on(&repo, &tx, user_id, &conv, &m, peer.as_ref(), last.as_ref())?;
                extras.member_count = member_count_on(&tx, conv.kind, &mut everyone_count)?;
                let refs: Vec<&ImMessageRow> = messages.iter().collect();
                let messages_dto = build_dtos_on(&repo, &tx, user_id, &w, &refs)?;
                out.push(ImSyncConversationDto {
                    conversation: build_conversation_dto(
                        &conv,
                        &m,
                        peer.as_ref(),
                        pins.get(&conv.id).copied(),
                        last_seq,
                        read_only,
                        last.as_ref(),
                        extras,
                    ),
                    messages: messages_dto,
                    reload,
                });
            }
            // Заявки: только по явному id и только с доступом (T-56-09-01). Недоступная и
            // несуществующая беседа пропускаются одинаково. Сводка отдаётся всегда: закрытие
            // заявки меняет `readOnly` без новых сообщений.
            let mut asked: Vec<i64> = only.into_iter().flatten().collect();
            asked.sort_unstable();
            for id in asked {
                let Some(access) = im_access::access_on(&tx, id, user_id)? else {
                    continue;
                };
                match access.conv.kind {
                    ConversationKind::Request => {}
                    ConversationKind::Dialog
                    | ConversationKind::Room
                    | ConversationKind::Announcement
                    | ConversationKind::Everyone => continue,
                }
                let w = member_window(access.member.visible_from_seq, None);
                let (messages, reload) = live_messages_on(
                    &repo,
                    &tx,
                    &access.conv,
                    cursors.get(&id).copied(),
                    &w,
                    limit,
                )?;
                let refs: Vec<&ImMessageRow> = messages.iter().collect();
                out.push(ImSyncConversationDto {
                    conversation: conversation_dto_on(&tx, user_id, id)?,
                    messages: build_dtos_on(&repo, &tx, user_id, &w, &refs)?,
                    reload,
                });
            }
            Ok::<_, AppError>(ImSyncResponseDto { conversations: out })
        })
        .await
        .map_err(internal)?
    }
}

/// Максимальная длина запроса поиска в знаках.
pub(super) const SEARCH_QUERY_MAX_CHARS: usize = 200;
/// Длина сниппета в знаках (без многоточий).
const SNIPPET_CHARS: usize = 120;

/// Свёртка одного знака для поиска позиции: регистр и `ё=е`, ровно один знак на знак
/// (у `İ` нижний регистр из двух знаков - берётся первый), чтобы позиции в свёртке и в
/// оригинале совпадали.
fn fold_char(c: char) -> char {
    fold_name(&c.to_string()).chars().next().unwrap_or(c)
}

/// Сниппет вокруг первого совпадения и позиция совпадения в знаках сниппета.
/// Совпадение ищется по посимвольной свёртке ([`fold_char`]) и текста, и запроса
/// (S-WR-05: целиковая свёртка запроса расходилась с текстом на знаках вроде `İ`),
/// а сниппет режется по ОРИГИНАЛЬНОМУ тексту. Подсветка не выходит за сниппет:
/// при запросе длиннее сниппета `match_len` обрезается до его конца.
pub(super) fn build_snippet(body: &str, query: &str) -> (String, i64, i64) {
    let chars: Vec<char> = body.chars().collect();
    let folded: Vec<char> = chars.iter().map(|c| fold_char(*c)).collect();
    let needle: Vec<char> = query.chars().map(fold_char).collect();
    let pos = if needle.is_empty() || needle.len() > folded.len() {
        None
    } else {
        (0..=folded.len() - needle.len()).find(|&i| folded[i..i + needle.len()] == needle[..])
    };
    let (start, len) = pos.map_or((0, 0), |p| (p, needle.len()));
    let from = if chars.len() <= SNIPPET_CHARS {
        0
    } else {
        start
            .saturating_sub((SNIPPET_CHARS.saturating_sub(len)) / 2)
            .min(chars.len() - SNIPPET_CHARS)
    };
    let to = (from + SNIPPET_CHARS).min(chars.len());
    let mut snippet = String::new();
    let mut offset = start - from;
    if from > 0 {
        snippet.push('…');
        offset += 1;
    }
    snippet.extend(&chars[from..to]);
    if to < chars.len() {
        snippet.push('…');
    }
    if pos.is_none() {
        return (snippet, 0, 0);
    }
    let shown = len.min(to.saturating_sub(start));
    (snippet, offset as i64, shown as i64)
}

#[cfg(test)]
mod search_snippet_tests {
    use super::build_snippet;

    #[test]
    fn short_text_keeps_whole_and_marks_match() {
        let (s, st, len) = build_snippet("Заменить ТОНЕР в кабинете", "тонер");
        assert_eq!(s, "Заменить ТОНЕР в кабинете");
        assert_eq!((st, len), (9, 5));
    }

    #[test]
    fn long_text_is_cut_with_ellipses() {
        let body = format!("{}тонер{}", "а".repeat(300), "б".repeat(300));
        let (s, st, len) = build_snippet(&body, "тонер");
        assert!(s.starts_with('…') && s.ends_with('…'));
        let m: String = s.chars().skip(st as usize).take(len as usize).collect();
        assert_eq!(m, "тонер");
    }

    #[test]
    fn query_longer_than_snippet_is_clamped_to_snippet() {
        let q = "в".repeat(150);
        let body = format!("{}{}{}", "а".repeat(300), q, "б".repeat(300));
        let (s, st, len) = build_snippet(&body, &q);
        assert!(len > 0);
        assert!(st + len <= s.chars().count() as i64, "{st}+{len}");
    }

    #[test]
    fn dotted_capital_i_is_found_per_char() {
        let (s, st, len) = build_snippet("Город İstanbul", "İstanbul");
        assert_eq!((s.as_str(), st, len), ("Город İstanbul", 6, 8));
        let (_, st, len) = build_snippet("Город İstanbul", "istanbul");
        assert_eq!((st, len), (6, 8));
    }

    #[test]
    fn yo_matches_ye_and_unfound_is_zero() {
        let (s, st, len) = build_snippet("серый ёж", "еж");
        assert_eq!((s.as_str(), st, len), ("серый ёж", 6, 2));
        assert_eq!(build_snippet("абв", "ъъ").1, 0);
    }
}
