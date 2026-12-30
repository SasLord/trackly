//! Чат заявки из десктопа (Фаза 56-12, D-30): личность даёт `resolve_tauri_identity`,
//! операции идут через `build_im_*` и `build_request_chat_*` - то же, что зовут команды Tauri.
//! Пока блокировка десктопа выключена, это общая системная запись «Администратор».
//! Имена вымышленные.

use tokio::sync::broadcast::Receiver;

use trackly_app::context::AppCtx;
use trackly_app::desktop_event_bridge::desktop_event_visible;
use trackly_app::dto::im::{
    ImDeleteRequestDto, ImDraftPutRequestDto, ImEditRequestDto, ImHistoryRequestDto,
    ImMarkReadRequestDto, ImMessageDto, ImMessageInfoRequestDto, ImMessagePinRequestDto,
    ImReactRequestDto, ImSendRequestDto, ImTypingRequestDto, TypingState,
};
use trackly_app::dto::printer::WsEvent;
use trackly_app::dto::request_chat::{
    RequestChatMuteRequestDto, RequestChatOpenDto, RequestChatOpenState, RequestChatRefDto,
    RequestChatSearchRequestDto,
};
use trackly_app::tauri_cmds::im as cmds;
use trackly_app::tauri_cmds::request_chat as rc;
use trackly_app::tauri_cmds::users::resolve_tauri_identity;
use trackly_core::auth::{Identity, Role};
use trackly_core::error::AppError;

mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::{audit, ident};
use request_chat_support::{sent, world, World};

const DESKTOP_LABEL: &str = "Администратор (десктоп)";

/// Личность десктопа; блокировка выключена, поэтому это системная запись.
async fn desktop(w: &World) -> Identity {
    let who = resolve_tauri_identity(&w.ctx).await.expect("identity");
    assert_eq!(who.user_id, Some(w.system.id));
    who
}

fn author(w: &World) -> Identity {
    ident(w.author.id, Role::Employee)
}

fn send_req(w: &World, cid: &str, text: &str, reply_to_id: Option<i64>) -> ImSendRequestDto {
    ImSendRequestDto {
        conversation_id: w.conv,
        client_msg_id: cid.into(),
        text: Some(text.into()),
        doc: None,
        reply_to_id,
    }
}

async fn send(w: &World, who: &Identity, cid: &str, text: &str) -> ImMessageDto {
    cmds::build_im_send(&w.ctx, who, send_req(w, cid, text, None))
        .await
        .expect("im_send")
        .message
}

fn edit_req(w: &World, message_id: i64, text: &str) -> ImEditRequestDto {
    ImEditRequestDto {
        conversation_id: w.conv,
        message_id,
        text: Some(text.into()),
        doc: None,
        tables_supported: true,
    }
}

fn delete_req(w: &World, message_id: i64) -> ImDeleteRequestDto {
    ImDeleteRequestDto {
        conversation_id: w.conv,
        message_id,
    }
}

async fn open(w: &World, who: &Identity) -> RequestChatOpenDto {
    let req = RequestChatRefDto {
        request_id: w.request,
    };
    let r = rc::build_request_chat_open(&w.ctx, who, req)
        .await
        .expect("request_chat_open");
    assert_eq!(r.state, RequestChatOpenState::Ok);
    r
}

async fn mark_read(w: &World, who: &Identity, up_to_seq: i64) {
    let req = ImMarkReadRequestDto {
        conversation_id: w.conv,
        up_to_seq,
    };
    let c = cmds::build_im_mark_read(&w.ctx, who, req)
        .await
        .expect("im_mark_read");
    assert_eq!(c.last_read_seq, up_to_seq);
}

/// Сообщение глазами читателя.
async fn seen(w: &World, who: &Identity, mid: i64) -> ImMessageDto {
    let req = ImHistoryRequestDto {
        conversation_id: w.conv,
        ..Default::default()
    };
    cmds::build_im_history(&w.ctx, who, req)
        .await
        .expect("im_history")
        .messages
        .into_iter()
        .find(|m| m.id == mid)
        .expect("сообщение в истории")
}

/// Все накопившиеся события; порядок сохранён.
fn events(rx: &mut Receiver<WsEvent>) -> Vec<WsEvent> {
    std::iter::from_fn(|| rx.try_recv().ok()).collect()
}

/// Второй десктоп: другой `AppCtx` над той же базой.
async fn second_desktop(w: &World) -> AppCtx {
    let paths = trackly_infra::Paths::resolve_for_exe_dir(w._dir.path().to_path_buf()).unwrap();
    let (_nb, guard) = tracing_appender::non_blocking(std::io::sink());
    AppCtx::build(paths, trackly_infra::AppConfig::default(), guard)
        .await
        .expect("второй AppCtx")
}

// ---- Операции: по проверке на каждую из одиннадцати ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn open_and_send() {
    let w = world().await;
    let who = desktop(&w).await;
    let c = open(&w, &who).await.conversation.expect("беседа");
    assert_eq!((c.id, c.request_id), (w.conv, Some(w.request)));
    assert!(!c.read_only && c.can_pin);

    let m = send(&w, &who, "de-0001", "принято").await;
    assert!(m.is_own);
    assert_eq!(m.author_user_id, Some(w.system.id));
    let got = seen(&w, &author(&w), m.id).await;
    assert_eq!((got.body_text.as_str(), got.is_own), ("принято", false));
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reply_and_react() {
    let w = world().await;
    let who = desktop(&w).await;
    let q = send(&w, &author(&w), "de-0001", "вопрос").await;

    let r = cmds::build_im_send(&w.ctx, &who, send_req(&w, "de-0002", "ответ", Some(q.id)))
        .await
        .expect("ответ");
    let quote = seen(&w, &author(&w), r.message.id).await.reply_to;
    assert_eq!(quote.expect("цитата").id, q.id);

    for present in [true, false] {
        let req = ImReactRequestDto {
            conversation_id: w.conv,
            message_id: q.id,
            emoji: "👍".into(),
            present,
        };
        cmds::build_im_react(&w.ctx, &who, req)
            .await
            .expect("im_react");
        let got = seen(&w, &author(&w), q.id).await.reactions;
        assert_eq!(got.iter().any(|r| r.emoji == "👍"), present, "{got:?}");
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn edit_and_delete() {
    let w = world().await;
    let who = desktop(&w).await;
    let m = send(&w, &who, "de-0001", "черновой ответ").await;

    cmds::build_im_edit(&w.ctx, &who, edit_req(&w, m.id, "исправлено"))
        .await
        .expect("im_edit");
    let got = seen(&w, &author(&w), m.id).await;
    assert_eq!(got.body_text, "исправлено");
    assert!(got.edited_at_utc.is_some());

    cmds::build_im_delete(&w.ctx, &who, delete_req(&w, m.id))
        .await
        .expect("im_delete");
    let got = seen(&w, &author(&w), m.id).await;
    assert_eq!((got.deleted, got.body_text.as_str()), (true, ""));

    // Чужое не правит и не удаляет даже Администратор.
    let foreign = send(&w, &author(&w), "de-0002", "чужое").await;
    let r = cmds::build_im_edit(&w.ctx, &who, edit_req(&w, foreign.id, "подмена")).await;
    assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
    let r = cmds::build_im_delete(&w.ctx, &who, delete_req(&w, foreign.id)).await;
    assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
    assert_eq!(seen(&w, &who, foreign.id).await.body_text, "чужое");
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pin_and_unpin() {
    let w = world().await;
    let who = desktop(&w).await;
    let m = send(&w, &author(&w), "de-0001", "важное").await;
    for message_id in [Some(m.id), None] {
        let req = ImMessagePinRequestDto {
            conversation_id: w.conv,
            message_id,
        };
        let r = cmds::build_im_message_pin(&w.ctx, &who, req)
            .await
            .expect("im_message_pin");
        assert_eq!(r.is_some(), message_id.is_some());
        let c = open(&w, &author(&w)).await.conversation.expect("беседа");
        assert_eq!(c.pinned_message.is_some(), message_id.is_some());
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn draft_and_mute() {
    let w = world().await;
    let who = desktop(&w).await;
    for body in ["недописанное", ""] {
        let req = ImDraftPutRequestDto {
            conversation_id: w.conv,
            body: body.into(),
            format: Some("text".into()),
        };
        cmds::build_im_draft_put(&w.ctx, &who, req)
            .await
            .expect("im_draft_put");
        let got = open(&w, &who).await.draft.map(|d| d.body);
        assert_eq!(got.as_deref(), Some(body).filter(|b| !b.is_empty()));
        assert!(
            open(&w, &author(&w)).await.draft.is_none(),
            "черновик личный"
        );
    }

    for muted in [true, false] {
        let req = RequestChatMuteRequestDto {
            request_id: w.request,
            muted,
        };
        rc::build_request_chat_mute(&w.ctx, &who, req)
            .await
            .expect("request_chat_mute");
        let u = rc::build_request_chat_unread(&w.ctx, &who).await.unwrap();
        assert_eq!(u.muted_request_ids.contains(&w.request), muted);
        let u = rc::build_request_chat_unread(&w.ctx, &author(&w))
            .await
            .unwrap();
        assert!(u.muted_request_ids.is_empty(), "заглушение личное");
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn typing_reaches_the_author() {
    let w = world().await;
    let who = desktop(&w).await;
    let mut ws = w.ctx.ws_broadcast.subscribe();
    let req = ImTypingRequestDto {
        conversation_id: w.conv,
        state: TypingState::Typing,
        device: "desktop-1".into(),
    };
    cmds::build_im_typing(&w.ctx, &who, req)
        .await
        .expect("im_typing");
    let got = events(&mut ws);
    let [e @ WsEvent::RequestChatTyping { .. }] = got.as_slice() else {
        panic!("{got:?}");
    };
    assert!(e.is_visible_to(&author(&w)));
    assert!(
        !desktop_event_visible(&w.ctx, e).await,
        "свой набор десктопу не нужен"
    );
    w.ctx.shutdown.cancel();
}

/// Поиск по сообщениям (Фаза 57, D-12): десктоп получает то же, что HTTP.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn search_matches_http() {
    let w = world().await;
    let who = desktop(&w).await;
    let mut ids = Vec::new();
    for (cid, text) in [("de-0001", "Тонер привезли"), ("de-0002", "нужен тонер")]
    {
        ids.insert(0, send(&w, &author(&w), cid, text).await.id);
    }
    send(&w, &author(&w), "de-0003", "другое").await;
    // Полный запрос, короткий и вторая страница.
    for (query, before_id, limit, want) in [
        ("тонер", None, None, vec![ids[0], ids[1]]),
        ("то", None, Some(1), vec![ids[0]]),
        ("тонер", Some(ids[0]), Some(1), vec![ids[1]]),
    ] {
        let req = RequestChatSearchRequestDto {
            query: query.into(),
            before_id,
            limit,
        };
        let body = serde_json::to_value(&req).unwrap();
        let got = rc::build_request_chat_search(&w.ctx, &who, req)
            .await
            .expect("request_chat_search");
        let found: Vec<_> = got.items.iter().map(|i| i.message_id).collect();
        assert_eq!(found, want, "{query}");
        assert!(got.items.iter().all(|i| i.request_id == w.request));
        let (st, http) =
            im_support::http::post(&w.ctx, "request_chat_search", &w.admin.ck, body).await;
        assert_eq!(st, axum::http::StatusCode::OK, "{http}");
        assert_eq!(serde_json::to_value(&got).unwrap(), http, "{query}");
    }
    w.ctx.shutdown.cancel();
}

// ---- Прочтение и подпись (D-30) ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn system_read_gives_double_tick() {
    let w = world().await;
    let who = desktop(&w).await;
    let m = send(&w, &author(&w), "de-0001", "не печатает").await;
    let peer = || async {
        let c = open(&w, &author(&w)).await.conversation.expect("беседа");
        c.peer_last_read_seq
    };
    assert_eq!(peer().await, None);
    mark_read(&w, &who, m.seq).await;
    assert_eq!(peer().await, Some(m.seq));
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn system_labelled_desktop() {
    let w = world().await;
    let who = desktop(&w).await;
    let m = send(&w, &author(&w), "de-0001", "не печатает").await;
    // Системный принял заявку, то есть участвует: в «Ещё не прочитали» его всё равно нет.
    audit(&w.ctx, w.request, "custom:accept", who.user_id, None, 100).await;
    let info = || async {
        let req = ImMessageInfoRequestDto {
            conversation_id: w.conv,
            message_id: m.id,
        };
        cmds::build_im_message_info(&w.ctx, &author(&w), req)
            .await
            .expect("im_message_info")
    };
    let before = info().await;
    assert!(before.readers.is_empty());
    let unread: Vec<_> = before.unread.iter().map(|p| p.user_id).collect();
    assert_eq!(unread, [w.participant.id]);

    mark_read(&w, &who, m.seq).await;
    let after = info().await;
    let [r] = after.readers.as_slice() else {
        panic!("{:?}", after.readers);
    };
    assert_eq!(r.user_id, w.system.id);
    assert_eq!(r.full_name, DESKTOP_LABEL);
    assert!(r.is_desktop_admin);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn system_not_mentionable() {
    let w = world().await;
    let who = desktop(&w).await;
    // Писал в чат и действовал в заявке, но в списке людей не появляется.
    send(&w, &who, "de-0001", "принято").await;
    audit(&w.ctx, w.request, "custom:accept", who.user_id, None, 100).await;
    let mention = |id: i64| ImSendRequestDto {
        text: None,
        doc: Some(
            serde_json::json!({"v": 1, "doc": {"type": "doc", "content": [
                {"type": "paragraph", "content": [{"type": "mention",
                    "attrs": {"kind": "user", "userId": id, "label": "x"}}]}]}})
            .to_string(),
        ),
        ..send_req(&w, &format!("de-m{id}"), "", None)
    };
    for caller in [&author(&w), &who] {
        let req = RequestChatRefDto {
            request_id: w.request,
        };
        let people = rc::build_request_chat_people(&w.ctx, caller, req)
            .await
            .expect("request_chat_people");
        assert!(people.items.iter().any(|p| p.user_id == w.manager.id));
        assert!(people.items.iter().all(|p| p.user_id != w.system.id));

        let r = cmds::build_im_send(&w.ctx, caller, mention(w.system.id)).await;
        assert!(matches!(r, Err(AppError::Validation { .. })), "{r:?}");
        // Тот же документ с человеком проходит: отказ именно из-за системной записи.
        cmds::build_im_send(&w.ctx, caller, mention(w.manager.id))
            .await
            .expect("упоминание Менеджера");
    }
    w.ctx.shutdown.cancel();
}

// ---- Общая запись десктопов и блокировка ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn second_desktop_edits_message_of_the_first() {
    let w = world().await;
    let who = desktop(&w).await;
    let m = send(&w, &who, "de-0001", "с первого").await;

    let other = second_desktop(&w).await;
    let who2 = resolve_tauri_identity(&other).await.expect("identity");
    assert_eq!(who2.user_id, who.user_id);
    cmds::build_im_edit(&other, &who2, edit_req(&w, m.id, "со второго"))
        .await
        .expect("правка со второго десктопа");
    let got = seen(&w, &who, m.id).await;
    assert_eq!((got.body_text.as_str(), got.is_own), ("со второго", true));
    cmds::build_im_delete(&other, &who2, delete_req(&w, m.id))
        .await
        .expect("удаление со второго десктопа");
    assert!(seen(&w, &who, m.id).await.deleted);
    other.shutdown.cancel();
    w.ctx.shutdown.cancel();
}

/// Блокировка включена: действует вошедший человек, а не системная запись.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn lock_mode_identity() {
    let w = world().await;
    let system = desktop(&w).await;
    let of_system = send(&w, &system, "de-0001", "от десктопа").await;

    w.ctx
        .auth
        .set_desktop_lock_enabled(true, &system)
        .await
        .expect("блокировка");
    let who = resolve_tauri_identity(&w.ctx).await.expect("identity");
    assert_eq!(who.user_id, Some(w.admin.id));

    let own = send(&w, &who, "de-0002", "от человека").await;
    assert_eq!(own.author_user_id, Some(w.admin.id));
    let r = cmds::build_im_edit(&w.ctx, &who, edit_req(&w, of_system.id, "подмена")).await;
    assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
    let r = cmds::build_im_delete(&w.ctx, &who, delete_req(&w, of_system.id)).await;
    assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
    let got = seen(&w, &who, of_system.id).await;
    assert_eq!((got.body_text.as_str(), got.is_own), ("от десктопа", false));
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn request_chat_changed_reaches_the_desktop() {
    let w = world().await;
    desktop(&w).await;
    let mut ws = w.ctx.ws_broadcast.subscribe();
    sent(&w.ctx, &w.author.ck, w.conv, "de-0001", "вопрос").await;
    let got = events(&mut ws);
    let changed = got
        .iter()
        .find(|e| matches!(e, WsEvent::RequestChatChanged { .. }))
        .unwrap_or_else(|| panic!("{got:?}"));
    assert!(desktop_event_visible(&w.ctx, changed).await);
    w.ctx.shutdown.cancel();
}
