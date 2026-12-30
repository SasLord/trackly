//! Матрица «вид беседы x операция» (Фаза 55-09, RCH-02, D-09).
//!
//! Строки - операции (маршруты `im_*` и `chatmod_*` с беседой), столбцы -
//! `ConversationKind::ALL`. Каждая ячейка идёт по настоящему HTTP-маршруту на свежей
//! беседе. Ожидания перечислены `match` без `_`: новый вид или новая операция ломает
//! компиляцию. Инвентарь маршрутов читается из `src/http/*.rs`: новый маршрут без строки
//! матрицы и без вердикта в `NOT_CONVERSATION_SCOPED` красит тест. Имена вымышленные.

use std::collections::BTreeSet;
use std::time::Duration;

use axum::http::StatusCode;
use rusqlite::types::Value as Sql;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_core::domain::im::ConversationKind;
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::request_chat;

mod chat_support;
mod im_support;
use chat_support::{add_participant, seed_request};
use im_support::http::post;
use im_support::{
    build_ctx, cookie, create_announcement_conversation, create_conversation,
    create_request_conversation, remove_member, seed_everyone, seed_room, seed_user,
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    Send,
    SendMention,
    SendMentionAll,
    History,
    MessageInfo,
    Edit,
    Delete,
    React,
    MessagePin,
    ForwardFrom,
    ForwardInto,
    MarkRead,
    Mute,
    Pin,
    Hide,
    ReactionsSeen,
    MentionsSeen,
    MentionNotices,
    MentionNoticeHide,
    DraftPut,
    DraftList,
    ReactionsUnread,
    List,
    Sync,
    Search,
    Typing,
    MembersAdd,
    MemberRemove,
    Leave,
    Return,
    TransferAuthor,
    MembersList,
    ModConversationsList,
    ModRequestsList,
    ModConversationOpen,
    ModHistory,
    ModMessageInfo,
    ModRevisions,
    ModFileDownloadLog,
    ModMessageDelete,
    ModMessagePurge,
    ModDeletedList,
    ModDeletedShow,
    ModRoomsList,
    ModPeopleSearch,
    ModAuthorAssign,
    ModRoomArchive,
    ModRoomUnarchive,
    OpenToAll,
    ModRoomOpenToAll,
}

const MESSAGE_OPS: &[Op] = &[
    Op::Send,
    Op::SendMention,
    Op::SendMentionAll,
    Op::History,
    Op::MessageInfo,
    Op::Edit,
    Op::Delete,
    Op::React,
    Op::MessagePin,
    Op::ForwardFrom,
    Op::ForwardInto,
];
const STATE_OPS: &[Op] = &[
    Op::MarkRead,
    Op::Mute,
    Op::Pin,
    Op::Hide,
    Op::ReactionsSeen,
    Op::MentionsSeen,
    Op::MentionNotices,
    Op::MentionNoticeHide,
    Op::DraftPut,
    Op::DraftList,
    Op::ReactionsUnread,
    Op::List,
    Op::Sync,
    Op::Search,
    Op::Typing,
];
const ROSTER_OPS: &[Op] = &[
    Op::MembersAdd,
    Op::MemberRemove,
    Op::Leave,
    Op::Return,
    Op::TransferAuthor,
    Op::MembersList,
    Op::OpenToAll,
];
const MODERATION_OPS: &[Op] = &[
    Op::ModConversationsList,
    Op::ModRequestsList,
    Op::ModConversationOpen,
    Op::ModHistory,
    Op::ModMessageInfo,
    Op::ModRevisions,
    Op::ModFileDownloadLog,
    Op::ModMessageDelete,
    Op::ModMessagePurge,
    Op::ModDeletedList,
    Op::ModDeletedShow,
    Op::ModRoomsList,
    Op::ModPeopleSearch,
    Op::ModAuthorAssign,
    Op::ModRoomArchive,
    Op::ModRoomUnarchive,
    Op::ModRoomOpenToAll,
];

fn all_ops() -> Vec<Op> {
    [MESSAGE_OPS, STATE_OPS, ROSTER_OPS, MODERATION_OPS].concat()
}

fn route(op: Op) -> &'static str {
    match op {
        Op::Send | Op::SendMention | Op::SendMentionAll => "im_send",
        Op::History => "im_history",
        Op::MessageInfo => "im_message_info",
        Op::Edit => "im_edit",
        Op::Delete => "im_delete",
        Op::React => "im_react",
        Op::MessagePin => "im_message_pin",
        Op::ForwardFrom | Op::ForwardInto => "im_forward",
        Op::MarkRead => "im_mark_read",
        Op::Mute => "im_mute",
        Op::Pin => "im_pin",
        Op::Hide => "im_hide",
        Op::ReactionsSeen => "im_reactions_seen",
        Op::MentionsSeen => "im_mentions_seen",
        Op::MentionNotices => "im_mention_notices",
        Op::MentionNoticeHide => "im_mention_notice_hide",
        Op::DraftPut => "im_draft_put",
        Op::DraftList => "im_draft_list",
        Op::ReactionsUnread => "im_reactions_unread",
        Op::List => "im_list",
        Op::Sync => "im_sync",
        Op::Search => "im_search",
        Op::Typing => "im_typing",
        Op::MembersAdd => "im_members_add",
        Op::MemberRemove => "im_member_remove",
        Op::Leave => "im_leave",
        Op::Return => "im_room_return",
        Op::TransferAuthor => "im_transfer_author",
        Op::MembersList => "im_members_list",
        Op::ModConversationsList => "chatmod_conversations_list",
        Op::ModRequestsList => "chatmod_requests_list",
        Op::ModConversationOpen => "chatmod_conversation_open",
        Op::ModHistory => "chatmod_history",
        Op::ModMessageInfo => "chatmod_message_info",
        Op::ModRevisions => "chatmod_revisions",
        Op::ModFileDownloadLog => "chatmod_file_download_log",
        Op::ModMessageDelete => "chatmod_message_delete",
        Op::ModMessagePurge => "chatmod_message_purge",
        Op::ModDeletedList => "chatmod_deleted_list",
        Op::ModDeletedShow => "chatmod_deleted_show",
        Op::ModRoomsList => "chatmod_rooms_list",
        Op::ModPeopleSearch => "chatmod_people_search",
        Op::ModAuthorAssign => "chatmod_author_assign",
        Op::ModRoomArchive => "chatmod_room_archive",
        Op::ModRoomUnarchive => "chatmod_room_unarchive",
        Op::OpenToAll => "im_room_open_to_all",
        Op::ModRoomOpenToAll => "chatmod_room_open_to_all",
    }
}

/// Другого вида беседы у этих маршрутов не бывает; доступ проверяет
/// `role_endpoint_matrix::request_chat_role_matrix_http`.
const BY_REQUEST: &str = "принимает номер заявки, а не id беседы";

/// Маршруты, не принимающие id беседы: строки матрицы им не нужны.
const NOT_CONVERSATION_SCOPED: &[(&str, &str)] = &[
    ("im_people_search", "поиск людей, беседа не участвует"),
    (
        "im_open_dialog",
        "создаёт или открывает диалог по собеседнику, id беседы не принимает",
    ),
    ("im_room_create", "создаёт новую комнату"),
    (
        "im_everyone_overview",
        "число «всех» и вышедшие комнаты самого вызывающего, id беседы не принимает",
    ),
    ("im_emoji_recent_list", "личный список эмодзи"),
    ("im_emoji_use", "личный список эмодзи"),
    (
        "im_presence_snapshot",
        "снимок присутствия пользователей, id беседы не принимает",
    ),
    ("link_prefs_get", "личные настройки клиента Link"),
    ("link_prefs_set", "личные настройки клиента Link"),
    ("chatmod_mode_get", "режим расследования сеанса"),
    ("chatmod_mode_set", "режим расследования сеанса"),
    (
        "chatmod_log_list",
        "журнал действий: id беседы не принимает, отказ в доступе записей не создаёт",
    ),
    ("request_chat_open", BY_REQUEST),
    ("request_chat_events", BY_REQUEST),
    ("request_chat_events_read", BY_REQUEST),
    ("request_chat_people", BY_REQUEST),
    ("request_chat_mute", BY_REQUEST),
    (
        "request_chat_unread",
        "счётчики заявок самого вызывающего, id беседы не принимает",
    ),
    (
        "request_chat_search",
        "поиск по заявкам, доступным вызывающему, id беседы не принимает",
    ),
    (
        "requests_feed",
        "лента заявок, доступных вызывающему, id беседы не принимает",
    ),
    (
        "requests_search",
        "поиск по данным заявок, доступных вызывающему, id беседы не принимает",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Out {
    Ok,
    /// Список содержит беседу (или участника беседы).
    Present,
    /// Список её не содержит.
    Absent,
    Validation,
    Forbidden,
    NotFound,
    Conflict,
}

/// Ожидание ячейки для имеющего доступ (для расследования - Администратор в режиме).
fn expected(op: Op, kind: ConversationKind, caller: Caller) -> Out {
    match kind {
        ConversationKind::Dialog => dialog_cell(op),
        ConversationKind::Room => room_cell(op),
        ConversationKind::Request => request_cell(op, caller),
        ConversationKind::Announcement => announcement_cell(op),
        ConversationKind::Everyone => everyone_cell(op),
    }
}

/// Комната «для всех» (55.1) для её Автора.
fn everyone_cell(op: Op) -> Out {
    match op {
        // D-06, D-07: состав вычисляется.
        Op::MembersAdd | Op::MemberRemove | Op::Hide => Out::Validation,
        // D-04: обратного перехода и повторного открытия нет.
        Op::OpenToAll | Op::ModRoomOpenToAll => Out::Conflict,
        Op::Send
        | Op::SendMention
        | Op::SendMentionAll
        | Op::History
        | Op::MessageInfo
        | Op::Edit
        | Op::Delete
        | Op::React
        | Op::MessagePin
        | Op::ForwardFrom
        | Op::ForwardInto
        | Op::MarkRead
        | Op::Mute
        | Op::Pin
        | Op::ReactionsSeen
        | Op::MentionsSeen
        | Op::MentionNotices
        | Op::MentionNoticeHide
        | Op::DraftPut
        | Op::Typing
        | Op::MembersList
        | Op::Leave
        | Op::Return
        | Op::TransferAuthor => Out::Ok,
        Op::DraftList | Op::ReactionsUnread | Op::List | Op::Sync | Op::Search => Out::Present,
        Op::ModConversationOpen
        | Op::ModHistory
        | Op::ModMessageInfo
        | Op::ModRevisions
        | Op::ModFileDownloadLog
        | Op::ModMessageDelete
        | Op::ModMessagePurge
        | Op::ModDeletedShow
        | Op::ModAuthorAssign
        | Op::ModRoomArchive
        | Op::ModRoomUnarchive => Out::Ok,
        Op::ModConversationsList | Op::ModDeletedList | Op::ModPeopleSearch | Op::ModRoomsList => {
            Out::Present
        }
        // D-22 ф.56: список заявок других бесед не показывает.
        Op::ModRequestsList => Out::Absent,
    }
}

/// Не приглашённый сотрудник в комнате «для всех»: доступ есть (D-03), прав Автора
/// и Администратора нет.
fn everyone_uninvited_cell(op: Op) -> Out {
    if is_moderation(op) {
        return Out::Forbidden;
    }
    match op {
        Op::SendMentionAll | Op::MessagePin | Op::TransferAuthor => Out::Forbidden,
        _ => everyone_cell(op),
    }
}

fn dialog_cell(op: Op) -> Out {
    match op {
        Op::Send
        | Op::SendMention
        | Op::History
        | Op::MessageInfo
        | Op::Edit
        | Op::Delete
        | Op::React
        | Op::MessagePin
        | Op::ForwardFrom
        | Op::ForwardInto
        | Op::MarkRead
        | Op::Mute
        | Op::Pin
        | Op::Hide
        | Op::ReactionsSeen
        | Op::MentionsSeen
        | Op::MentionNotices
        | Op::MentionNoticeHide
        | Op::DraftPut
        | Op::Typing
        | Op::MembersList => Out::Ok,
        // «@все» - только Автор комнаты и администратор.
        Op::SendMentionAll => Out::Forbidden,
        Op::DraftList | Op::ReactionsUnread | Op::List | Op::Sync | Op::Search => Out::Present,
        Op::MembersAdd | Op::MemberRemove | Op::Leave | Op::TransferAuthor => Out::Validation,
        Op::ModConversationOpen
        | Op::ModHistory
        | Op::ModMessageInfo
        | Op::ModRevisions
        | Op::ModFileDownloadLog
        | Op::ModMessageDelete
        | Op::ModMessagePurge
        | Op::ModDeletedShow => Out::Ok,
        Op::ModConversationsList | Op::ModDeletedList | Op::ModPeopleSearch => Out::Present,
        // Возврат есть только у комнаты «для всех»: остальным 404.
        Op::Return => Out::NotFound,
        Op::ModRoomsList | Op::ModRequestsList => Out::Absent,
        Op::ModAuthorAssign | Op::ModRoomArchive | Op::ModRoomUnarchive => Out::Validation,
        Op::OpenToAll | Op::ModRoomOpenToAll => Out::Validation,
    }
}

fn room_cell(op: Op) -> Out {
    match op {
        Op::Send
        | Op::SendMention
        | Op::SendMentionAll
        | Op::History
        | Op::MessageInfo
        | Op::Edit
        | Op::Delete
        | Op::React
        | Op::MessagePin
        | Op::ForwardFrom
        | Op::ForwardInto
        | Op::MarkRead
        | Op::Mute
        | Op::Pin
        | Op::Hide
        | Op::ReactionsSeen
        | Op::MentionsSeen
        | Op::MentionNotices
        | Op::MentionNoticeHide
        | Op::DraftPut
        | Op::Typing
        | Op::MembersList
        | Op::MembersAdd
        | Op::MemberRemove
        | Op::Leave
        | Op::TransferAuthor
        | Op::OpenToAll
        | Op::ModRoomOpenToAll => Out::Ok,
        Op::Return => Out::NotFound,
        Op::DraftList | Op::ReactionsUnread | Op::List | Op::Sync | Op::Search => Out::Present,
        Op::ModConversationOpen
        | Op::ModHistory
        | Op::ModMessageInfo
        | Op::ModRevisions
        | Op::ModFileDownloadLog
        | Op::ModMessageDelete
        | Op::ModMessagePurge
        | Op::ModDeletedShow
        | Op::ModAuthorAssign
        | Op::ModRoomArchive
        | Op::ModRoomUnarchive => Out::Ok,
        Op::ModConversationsList | Op::ModDeletedList | Op::ModPeopleSearch | Op::ModRoomsList => {
            Out::Present
        }
        // D-22 ф.56: список заявок других бесед не показывает.
        Op::ModRequestsList => Out::Absent,
    }
}

fn request_cell(op: Op, caller: Caller) -> Out {
    match op {
        Op::Send
        | Op::SendMention
        | Op::History
        | Op::MessageInfo
        | Op::Edit
        | Op::Delete
        | Op::React
        | Op::ForwardFrom
        | Op::MarkRead
        | Op::Mute
        | Op::ReactionsSeen
        | Op::MentionsSeen
        | Op::MentionNotices
        | Op::MentionNoticeHide
        | Op::DraftPut
        | Op::Typing => Out::Ok,
        Op::Return => Out::NotFound,
        // Заявку отдают только по явному id - он в запросе ячейки есть.
        Op::Sync | Op::ReactionsUnread => Out::Present,
        // D-12: «@все» в заявке нет ни у кого.
        Op::SendMentionAll => Out::Validation,
        // D-14: закрепляют Менеджер и Администратор.
        Op::MessagePin => match caller {
            Caller::Manager | Caller::Admin => Out::Ok,
            Caller::Author | Caller::Participant | Caller::Outsider => Out::Forbidden,
        },
        // D-15: в заявку не пересылают; личного pin и hide у неё нет.
        Op::Pin | Op::Hide | Op::ForwardInto => Out::Forbidden,
        // В списках бесед и черновиков (его отдаёт `request_chat_open`) и в поиске её нет.
        Op::DraftList | Op::List | Op::Search => Out::Absent,
        // Операции комнаты: имеющему доступ - явный отказ.
        Op::MembersAdd
        | Op::MemberRemove
        | Op::Leave
        | Op::TransferAuthor
        | Op::MembersList
        | Op::OpenToAll => Out::Validation,
        // D-21: расследование открывает заявку по id.
        Op::ModConversationOpen
        | Op::ModHistory
        | Op::ModMessageInfo
        | Op::ModRevisions
        | Op::ModFileDownloadLog
        | Op::ModMessageDelete
        | Op::ModMessagePurge
        | Op::ModDeletedShow => Out::Ok,
        // Управление комнатами заявок не видит.
        Op::ModAuthorAssign | Op::ModRoomArchive | Op::ModRoomUnarchive | Op::ModRoomOpenToAll => {
            Out::NotFound
        }
        // D-25: удалённые сообщения заявок - в общем списке; D-22: свой список заявок.
        Op::ModDeletedList | Op::ModRequestsList => Out::Present,
        // D-22: в списке «Беседы» заявок нет, у них свой. Поиск людей: собеседник ячейки
        // доступа к заявке не имеет.
        Op::ModConversationsList | Op::ModPeopleSearch | Op::ModRoomsList => Out::Absent,
    }
}

/// D-07: до Фазы 59 объявление закрыто всем.
fn announcement_cell(op: Op) -> Out {
    match op {
        Op::Send
        | Op::SendMention
        | Op::SendMentionAll
        | Op::History
        | Op::MessageInfo
        | Op::Edit
        | Op::Delete
        | Op::React
        | Op::MessagePin
        | Op::ForwardFrom
        | Op::ForwardInto
        | Op::MarkRead
        | Op::Mute
        | Op::Pin
        | Op::Hide
        | Op::ReactionsSeen
        | Op::MentionsSeen
        | Op::MentionNotices
        | Op::MentionNoticeHide
        | Op::DraftPut
        | Op::Typing
        | Op::MembersList
        | Op::MembersAdd
        | Op::MemberRemove
        | Op::Leave
        | Op::Return
        | Op::TransferAuthor
        | Op::ModConversationOpen
        | Op::ModHistory
        | Op::ModMessageInfo
        | Op::ModRevisions
        | Op::ModFileDownloadLog
        | Op::ModMessageDelete
        | Op::ModMessagePurge
        | Op::ModDeletedShow
        | Op::ModAuthorAssign
        | Op::ModRoomArchive
        | Op::ModRoomUnarchive
        | Op::OpenToAll
        | Op::ModRoomOpenToAll => Out::NotFound,
        Op::DraftList
        | Op::ReactionsUnread
        | Op::List
        | Op::Sync
        | Op::Search
        | Op::ModConversationsList
        | Op::ModRequestsList
        | Op::ModDeletedList
        | Op::ModPeopleSearch
        | Op::ModRoomsList => Out::Absent,
    }
}

/// Постороннему (D-04): `NotFound` или пустой список. Маршруты расследования
/// не-администратору отвечают 403 по роли, одинаково для любой и отсутствующей беседы.
fn outsider_cell(op: Op) -> Out {
    match op {
        Op::Send
        | Op::SendMention
        | Op::SendMentionAll
        | Op::History
        | Op::MessageInfo
        | Op::Edit
        | Op::Delete
        | Op::React
        | Op::MessagePin
        | Op::ForwardFrom
        | Op::ForwardInto
        | Op::MarkRead
        | Op::Mute
        | Op::Pin
        | Op::Hide
        | Op::ReactionsSeen
        | Op::MentionsSeen
        | Op::MentionNotices
        | Op::MentionNoticeHide
        | Op::DraftPut
        | Op::Typing
        | Op::MembersList
        | Op::MembersAdd
        | Op::MemberRemove
        | Op::Leave
        | Op::Return
        | Op::TransferAuthor
        | Op::OpenToAll => Out::NotFound,
        Op::DraftList | Op::ReactionsUnread | Op::List | Op::Sync | Op::Search => Out::Absent,
        Op::ModConversationsList
        | Op::ModRequestsList
        | Op::ModConversationOpen
        | Op::ModHistory
        | Op::ModMessageInfo
        | Op::ModRevisions
        | Op::ModFileDownloadLog
        | Op::ModMessageDelete
        | Op::ModMessagePurge
        | Op::ModDeletedList
        | Op::ModDeletedShow
        | Op::ModRoomsList
        | Op::ModPeopleSearch
        | Op::ModAuthorAssign
        | Op::ModRoomArchive
        | Op::ModRoomUnarchive
        | Op::ModRoomOpenToAll => Out::Forbidden,
    }
}

fn is_moderation(op: Op) -> bool {
    MODERATION_OPS.contains(&op)
}

// ---- Инвентарь маршрутов ----

/// Пути всех `.route(` исходника. Неизвестная константа вместо литерала - паника:
/// маршрут не должен выпадать из инвентаря молча.
fn routes_of(src: &str) -> Vec<String> {
    src.split(".route(")
        .skip(1)
        .map(|rest| {
            let first = rest.split(',').next().unwrap_or("").trim();
            let path = match first.strip_prefix('"') {
                Some(lit) => lit.trim_end_matches('"').to_string(),
                None if first == "link_proto::PATH_PREFS_GET" => {
                    link_proto::PATH_PREFS_GET.to_string()
                }
                None => panic!("маршрут с неизвестным путём: {first}"),
            };
            path.strip_prefix("/api/v1/")
                .unwrap_or_else(|| panic!("путь вне /api/v1/: {path}"))
                .to_string()
        })
        .collect()
}

/// Маршруты чата из репозитория: всё из `im.rs`, `chat_moderation.rs` и `request_chat.rs`
/// плюс любые пути `im_*`/`chatmod_*`/`request_chat_*`, объявленные в других файлах `src/http`.
fn source_routes() -> BTreeSet<String> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/http");
    let mut out = BTreeSet::new();
    let mut files = 0;
    for entry in std::fs::read_dir(&dir).expect("src/http") {
        let path = entry.expect("entry").path();
        let src = std::fs::read_to_string(&path).expect("read http source");
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if ["im.rs", "chat_moderation.rs", "request_chat.rs"].contains(&name) {
            files += 1;
            out.extend(routes_of(&src));
        }
        for part in src.split("\"/api/v1/").skip(1) {
            let r = part.split('"').next().unwrap_or("");
            if ["im_", "chatmod_", "request_chat_"]
                .iter()
                .any(|p| r.starts_with(p))
            {
                out.insert(r.to_string());
            }
        }
    }
    assert_eq!(files, 3, "исходники маршрутов не найдены");
    out
}

fn check_inventory(source: &BTreeSet<String>, ops: &[Op]) -> Result<(), String> {
    let rows: BTreeSet<&str> = ops.iter().map(|o| route(*o)).collect();
    let exempt: BTreeSet<&str> = NOT_CONVERSATION_SCOPED.iter().map(|(r, _)| *r).collect();
    let mut v = Vec::new();
    for r in source {
        match (rows.contains(r.as_str()), exempt.contains(r.as_str())) {
            (false, false) => v.push(format!("{r}: нет строки матрицы и нет вердикта")),
            (true, true) => v.push(format!("{r}: и в матрице, и в исключениях")),
            (true, false) | (false, true) => {}
        }
    }
    for r in rows.iter().chain(exempt.iter()) {
        if !source.contains(*r) {
            v.push(format!("{r}: такого маршрута в исходниках нет"));
        }
    }
    if v.is_empty() {
        Ok(())
    } else {
        Err(v.join("; "))
    }
}

#[test]
fn every_chat_route_has_a_row_or_a_verdict() {
    check_inventory(&source_routes(), &all_ops()).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn route_inventory_is_load_bearing() {
    let source = source_routes();
    // Убранная строка матрицы.
    let without: Vec<Op> = all_ops().into_iter().filter(|o| *o != Op::Mute).collect();
    let e = check_inventory(&source, &without).expect_err("инвентарь обязан краснеть");
    assert!(e.contains("im_mute: нет строки матрицы"), "{e}");
    // Новый маршрут в исходнике, в том числе многострочный.
    let added = routes_of(
        "Router::new().route(\n            \"/api/v1/im_new_thing\",\n            post(h),\n        )",
    );
    let mut more = source.clone();
    more.extend(added);
    let e = check_inventory(&more, &all_ops()).expect_err("инвентарь обязан краснеть");
    assert!(e.contains("im_new_thing"), "{e}");
}

// ---- Прогон ячеек ----

#[derive(Clone, Copy, Debug, PartialEq)]
enum Caller {
    /// Автор заявки / создатель комнаты / сторона диалога / создатель объявления.
    Author,
    Participant,
    Manager,
    Admin,
    Outsider,
}

struct Shared {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    participant: (i64, String),
    manager: (i64, String),
    admin: (i64, String),
    outsider: (i64, String),
}

async fn shared() -> Shared {
    let (ctx, dir) = build_ctx().await;
    // Рабочее состояние: переписка заявок перенесена. Без признака список заявок пуст.
    let now = ctx.clock.unix_seconds();
    ctx.writer
        .execute(move |conn| request_chat::set_migrated_flag_on(conn, now))
        .await
        .expect("признак переноса");
    let participant = seed_user(&ctx, "km_part", "Орлов О.О.", "employee").await;
    let manager = seed_user(&ctx, "km_manager", "Петров П.П.", "manager").await;
    let admin = seed_user(&ctx, "km_admin", "Иванов И.И.", "admin").await;
    let outsider = seed_user(&ctx, "km_out", "Белов Б.Б.", "employee").await;
    let participant = (participant, cookie(&ctx, participant, Role::Employee).await);
    let manager = (manager, cookie(&ctx, manager, Role::Manager).await);
    let admin = (admin, cookie(&ctx, admin, Role::Admin).await);
    let outsider = (outsider, cookie(&ctx, outsider, Role::Employee).await);
    Shared {
        ctx,
        _dir: dir,
        participant,
        manager,
        admin,
        outsider,
    }
}

async fn exec(ctx: &AppCtx, sql: &'static str, params: Vec<Sql>) {
    ctx.writer
        .execute(move |conn| {
            conn.execute(sql, rusqlite::params_from_iter(params))
                .map_err(map_rusqlite)
        })
        .await
        .expect("exec");
}

/// Сообщение прямо в БД, вместе с поисковой записью: (id, seq).
async fn raw_message(ctx: &AppCtx, conv: i64, author: i64) -> (i64, i64) {
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE im_conversations SET last_seq = last_seq + 1 WHERE id = ?1",
                [conv],
            )
            .map_err(map_rusqlite)?;
            conn.execute(
                "INSERT INTO im_messages (conversation_id, seq, rev, kind, author_user_id, \
                 body_json, body_text, created_at_utc) \
                 SELECT id, last_seq, last_seq, 'text', ?2, ?3, 'квитанция', 1700000000 \
                 FROM im_conversations WHERE id = ?1",
                rusqlite::params![
                    conv,
                    author,
                    r#"{"v":1,"doc":{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"квитанция"}]}]}}"#
                ],
            )
            .map_err(map_rusqlite)?;
            let id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO im_messages_fts(rowid, body_norm) VALUES (?1, 'квитанция')",
                [id],
            )
            .map_err(map_rusqlite)?;
            let seq = conn
                .query_row("SELECT seq FROM im_messages WHERE id = ?1", [id], |r| r.get(0))
                .map_err(map_rusqlite)?;
            Ok((id, seq))
        })
        .await
        .expect("raw message")
}

async fn member_row(ctx: &AppCtx, conv: i64, user: i64, role: &str) {
    exec(
        ctx,
        "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc, visible_from_seq) \
         VALUES (?1, ?2, ?3, 1700000000, 0)",
        vec![conv.into(), user.into(), role.to_string().into()],
    )
    .await;
}

fn has_id(list: &Value, key: &str, id: i64) -> bool {
    list.as_array()
        .unwrap_or_else(|| panic!("не массив: {list}"))
        .iter()
        .any(|v| v.pointer(key).and_then(Value::as_i64) == Some(id))
}

fn listed(found: bool) -> Out {
    if found {
        Out::Present
    } else {
        Out::Absent
    }
}

fn classify(op: Op, conv: i64, peer: i64, st: StatusCode, body: &Value) -> Out {
    match st {
        StatusCode::BAD_REQUEST => return Out::Validation,
        StatusCode::FORBIDDEN => return Out::Forbidden,
        StatusCode::NOT_FOUND => return Out::NotFound,
        StatusCode::CONFLICT => return Out::Conflict,
        StatusCode::OK => {}
        other => panic!("{op:?}: неожиданный статус {other}: {body}"),
    }
    match op {
        Op::ForwardFrom | Op::ForwardInto => {
            let r = &body["results"][0];
            if r["ok"] == json!(true) {
                Out::Ok
            } else if r["error"] == json!("Беседа не найдена") {
                Out::NotFound
            } else if r["error"] == json!("В эту беседу нельзя писать") {
                Out::Forbidden
            } else {
                Out::Validation
            }
        }
        Op::DraftList => listed(has_id(&body["drafts"], "/conversationId", conv)),
        Op::ReactionsUnread | Op::Search => listed(has_id(&body["items"], "/conversationId", conv)),
        Op::List => listed(has_id(&body["conversations"], "/id", conv)),
        Op::Sync => listed(has_id(&body["conversations"], "/conversation/id", conv)),
        Op::ModConversationsList => listed(has_id(&body["rows"], "/id", conv)),
        Op::ModDeletedList | Op::ModRoomsList | Op::ModRequestsList => {
            listed(has_id(&body["rows"], "/conversationId", conv))
        }
        Op::ModPeopleSearch => {
            let people = body["people"].as_array().expect("people");
            let person = people
                .iter()
                .find(|p| p["userId"] == json!(peer))
                .unwrap_or_else(|| panic!("собеседник не найден поиском: {body}"));
            listed(person["isMember"] == json!(true))
        }
        Op::Send
        | Op::SendMention
        | Op::SendMentionAll
        | Op::History
        | Op::MessageInfo
        | Op::Edit
        | Op::Delete
        | Op::React
        | Op::MessagePin
        | Op::MarkRead
        | Op::Mute
        | Op::Pin
        | Op::Hide
        | Op::ReactionsSeen
        | Op::MentionsSeen
        | Op::MentionNotices
        | Op::MentionNoticeHide
        | Op::DraftPut
        | Op::Typing
        | Op::MembersAdd
        | Op::MemberRemove
        | Op::Leave
        | Op::Return
        | Op::TransferAuthor
        | Op::MembersList
        | Op::ModConversationOpen
        | Op::ModHistory
        | Op::ModMessageInfo
        | Op::ModRevisions
        | Op::ModFileDownloadLog
        | Op::ModMessageDelete
        | Op::ModMessagePurge
        | Op::ModDeletedShow
        | Op::ModAuthorAssign
        | Op::ModRoomArchive
        | Op::ModRoomUnarchive
        | Op::OpenToAll
        | Op::ModRoomOpenToAll => Out::Ok,
    }
}

fn mention_doc(attrs: &str) -> String {
    format!(
        r#"{{"v":1,"doc":{{"type":"doc","content":[{{"type":"paragraph","content":[{{"type":"mention","attrs":{attrs}}}]}}]}}}}"#
    )
}

/// Одна ячейка на свежей беседе. `stray` - подброшенные строки `im_members` (D-02).
async fn cell(
    s: &Shared,
    n: usize,
    op: Op,
    kind: ConversationKind,
    caller: Caller,
    stray: bool,
) -> Out {
    let ctx = &s.ctx;
    let author = seed_user(
        ctx,
        &format!("km_a{n}"),
        &format!("Сидоров С.С. {n}"),
        "employee",
    )
    .await;
    let peer_name = format!("Зайцев З.З. {n}");
    let peer = seed_user(ctx, &format!("km_p{n}"), &peer_name, "employee").await;
    let third = seed_user(
        ctx,
        &format!("km_t{n}"),
        &format!("Волков В.В. {n}"),
        "employee",
    )
    .await;

    let (conv, has_members) = match kind {
        ConversationKind::Dialog => (
            create_conversation(ctx, author, "dialog", None, &[peer])
                .await
                .expect("dialog"),
            true,
        ),
        ConversationKind::Room => (
            create_conversation(ctx, author, "room", Some(&format!("Комната {n}")), &[peer])
                .await
                .expect("room"),
            true,
        ),
        ConversationKind::Request => {
            let request = seed_request(ctx, author, "repair", "open").await;
            add_participant(ctx, request, s.participant.0).await;
            (
                create_request_conversation(ctx, request, author).await,
                false,
            )
        }
        ConversationKind::Announcement => {
            (create_announcement_conversation(ctx, author).await, false)
        }
        ConversationKind::Everyone => (
            seed_everyone(ctx, author, &format!("Общая {n}")).await,
            false,
        ),
    };

    let (who, ck) = match caller {
        Caller::Author => (author, cookie(ctx, author, Role::Employee).await),
        Caller::Participant => s.participant.clone(),
        Caller::Manager => s.manager.clone(),
        Caller::Admin => s.admin.clone(),
        Caller::Outsider => s.outsider.clone(),
    };
    if stray {
        member_row(ctx, conv, who, "creator").await;
        if peer != who {
            member_row(ctx, conv, peer, "member").await;
        }
    }

    let message_author = if is_moderation(op) { author } else { who };
    let (mid, seq) = raw_message(ctx, conv, message_author).await;

    match op {
        Op::Hide => {
            if has_members && caller == Caller::Author {
                remove_member(ctx, conv, who).await.expect("leave");
            }
        }
        Op::DraftList => {
            exec(
                ctx,
                "INSERT INTO im_drafts (user_id, conversation_id, body, format, updated_at_utc) \
                 VALUES (?1, ?2, 'заготовка', 'text', 1700000000)",
                vec![who.into(), conv.into()],
            )
            .await;
        }
        Op::ReactionsUnread => {
            exec(
                ctx,
                "INSERT INTO im_reaction_unread (message_id, owner_user_id, conversation_id, seq, \
                 reactor_user_id, emoji, created_at_utc) VALUES (?1, ?2, ?3, ?4, ?5, '👍', 1700000000)",
                vec![mid.into(), who.into(), conv.into(), seq.into(), peer.into()],
            )
            .await;
        }
        Op::ModMessagePurge | Op::ModDeletedShow | Op::ModDeletedList => {
            exec(
                ctx,
                "UPDATE im_messages SET deleted_at_utc = 1700000001, deleted_by_user_id = ?2 \
                 WHERE id = ?1",
                vec![mid.into(), author.into()],
            )
            .await;
        }
        Op::ModFileDownloadLog => {
            exec(
                ctx,
                "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes, \
                 content_hash, uploaded_by_user_id, created_at_utc) \
                 VALUES ('im_message', ?1, 'файл.txt', 'text/plain', 1, 'aa', ?2, 1700000000)",
                vec![mid.into(), author.into()],
            )
            .await;
        }
        Op::ModRoomUnarchive => {
            exec(
                ctx,
                "UPDATE im_conversations SET archived_at_utc = 1700000001 WHERE id = ?1",
                vec![conv.into()],
            )
            .await;
        }
        _ => {}
    }

    let cid = format!("km-{n:06}");
    let by_conv = json!({ "conversationId": conv });
    let by_message = json!({ "conversationId": conv, "messageId": mid });
    let target = if has_members { peer } else { third };
    let body = match op {
        Op::Send => json!({ "conversationId": conv, "clientMsgId": cid, "text": "ответ" }),
        Op::SendMention => {
            // D-12: в заявке упомянуть можно только имеющего доступ.
            let (uid, label) = match kind {
                ConversationKind::Request => (s.participant.0, "Орлов О.О."),
                ConversationKind::Dialog
                | ConversationKind::Room
                | ConversationKind::Announcement
                | ConversationKind::Everyone => (peer, peer_name.as_str()),
            };
            let attrs = format!(r#"{{"kind":"user","userId":{uid},"label":"{label}"}}"#);
            json!({ "conversationId": conv, "clientMsgId": cid, "doc": mention_doc(&attrs) })
        }
        Op::SendMentionAll => {
            let doc = mention_doc(r#"{"kind":"all","label":"все"}"#);
            json!({ "conversationId": conv, "clientMsgId": cid, "doc": doc })
        }
        Op::History
        | Op::Leave
        | Op::Return
        | Op::MembersList
        | Op::Hide
        | Op::MentionsSeen
        | Op::MentionNotices
        | Op::ModConversationOpen
        | Op::ModHistory
        | Op::ModRoomArchive
        | Op::ModRoomUnarchive
        | Op::OpenToAll
        | Op::ModRoomOpenToAll => by_conv,
        Op::MessageInfo
        | Op::Delete
        | Op::MessagePin
        | Op::MentionNoticeHide
        | Op::ModMessageInfo
        | Op::ModRevisions
        | Op::ModMessageDelete
        | Op::ModMessagePurge
        | Op::ModDeletedShow => by_message,
        Op::Edit => json!({ "conversationId": conv, "messageId": mid, "text": "правка" }),
        Op::React => {
            json!({ "conversationId": conv, "messageId": mid, "emoji": "👍", "present": true })
        }
        Op::ForwardFrom => {
            let own = seed_room(ctx, who, &format!("Своя {n}"), &[peer]).await;
            json!({
                "sourceConversationId": conv,
                "messageId": mid,
                "targets": [{ "conversationId": own, "clientMsgId": cid }],
            })
        }
        Op::ForwardInto => {
            let own = seed_room(ctx, who, &format!("Своя {n}"), &[peer]).await;
            let (source, _) = raw_message(ctx, own, who).await;
            json!({
                "sourceConversationId": own,
                "messageId": source,
                "targets": [{ "conversationId": conv, "clientMsgId": cid }],
            })
        }
        Op::MarkRead => json!({ "conversationId": conv, "upToSeq": seq }),
        Op::Mute => json!({ "conversationId": conv, "muted": true }),
        Op::Pin => json!({ "conversationId": conv, "pinned": true }),
        Op::ReactionsSeen => json!({ "conversationId": conv, "messageIds": [mid] }),
        Op::DraftPut => json!({ "conversationId": conv, "body": "заготовка" }),
        Op::Typing => json!({ "conversationId": conv, "state": "typing" }),
        Op::DraftList | Op::List => json!({}),
        Op::ReactionsUnread => json!({ "conversationId": conv }),
        Op::Sync => json!({ "cursors": [], "conversationIds": [conv] }),
        Op::Search => json!({ "query": "квитанция" }),
        Op::MembersAdd => json!({ "conversationId": conv, "userIds": [third] }),
        Op::MemberRemove | Op::TransferAuthor => {
            json!({ "conversationId": conv, "userId": target })
        }
        Op::ModConversationsList | Op::ModRequestsList => json!({ "limit": 200 }),
        Op::ModDeletedList => json!({ "limit": 200 }),
        Op::ModRoomsList => json!({ "limit": 200 }),
        Op::ModPeopleSearch => json!({ "conversationId": conv, "query": peer_name }),
        Op::ModAuthorAssign => json!({ "conversationId": conv, "authorUserId": peer }),
        Op::ModFileDownloadLog => {
            let attachment: i64 = ctx
                .readers
                .acquire()
                .query_row(
                    "SELECT id FROM attachments WHERE parent_id = ?1",
                    [mid],
                    |r| r.get(0),
                )
                .expect("attachment");
            json!({ "attachmentId": attachment })
        }
    };

    let (st, r) = post(ctx, route(op), &ck, body).await;
    classify(op, conv, peer, st, &r)
}

async fn run(ops: &[Op]) {
    let mut wrong = Vec::new();
    for &op in ops {
        let s = shared().await;
        if is_moderation(op) {
            let (st, r) = post(
                &s.ctx,
                "chatmod_mode_set",
                &s.admin.1,
                json!({ "enabled": true }),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{r}");
        }
        let mut n = 0;
        for kind in ConversationKind::ALL {
            let (insiders, strays): (&[Caller], &[bool]) = match kind {
                ConversationKind::Dialog | ConversationKind::Room | ConversationKind::Everyone => {
                    (&[Caller::Author], &[false])
                }
                ConversationKind::Request => (
                    &[Caller::Author, Caller::Participant, Caller::Manager],
                    &[false, true],
                ),
                // D-07: отказ для всех вызывающих.
                ConversationKind::Announcement => (
                    &[Caller::Author, Caller::Admin, Caller::Manager],
                    &[false, true],
                ),
            };
            // Расследование ведёт только Администратор.
            let insiders: &[Caller] = if is_moderation(op) {
                &[Caller::Admin]
            } else {
                insiders
            };
            for &stray in strays {
                for &caller in insiders.iter().chain(&[Caller::Outsider]) {
                    n += 1;
                    let got = cell(&s, n, op, kind, caller, stray).await;
                    let want = match caller {
                        Caller::Outsider => match kind {
                            ConversationKind::Everyone => everyone_uninvited_cell(op),
                            ConversationKind::Dialog
                            | ConversationKind::Room
                            | ConversationKind::Request
                            | ConversationKind::Announcement => outsider_cell(op),
                        },
                        Caller::Author | Caller::Participant | Caller::Manager | Caller::Admin => {
                            expected(op, kind, caller)
                        }
                    };
                    if got != want {
                        wrong.push(format!(
                            "{op:?} x {} [{caller:?}, stray={stray}]: {got:?}, ожидалось {want:?}",
                            kind.as_str()
                        ));
                    }
                }
            }
        }
        s.ctx.shutdown.cancel();
    }
    assert!(
        wrong.is_empty(),
        "расхождения матрицы:\n{}",
        wrong.join("\n")
    );
}

async fn run_bounded(ops: &[Op]) {
    tokio::time::timeout(Duration::from_secs(600), run(ops))
        .await
        .expect("матрица не уложилась в 600 с");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn matrix_message_operations() {
    run_bounded(MESSAGE_OPS).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn matrix_state_and_list_operations() {
    run_bounded(STATE_OPS).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn matrix_roster_operations() {
    run_bounded(ROSTER_OPS).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn matrix_moderation_operations() {
    run_bounded(MODERATION_OPS).await;
}
