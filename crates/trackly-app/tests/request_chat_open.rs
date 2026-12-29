//! `RequestChatService` (Фаза 56-08): доступ, состояние до переноса, события, прочтение
//! событий, непрочитанное, люди для «@», заглушение. Имена вымышленные.

use serde_json::{json, Value};
use tokio::sync::broadcast::Receiver;

use trackly_app::context::AppCtx;
use trackly_app::dto::printer::WsEvent;
use trackly_app::dto::request_chat::{
    RequestChatEventDto, RequestChatEventsReadRequestDto, RequestChatOpenState,
    RequestChatSearchRequestDto,
};
use trackly_core::auth::{Identity, Role};
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;

mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::{
    add_participant, audit, count, ident, seed_request, set_resolution, soft_delete_request,
};
use im_support::http::post;
use im_support::{drain, seed_user_with};
use request_chat_support::{request_conv, sent, set_status, world, World};

const NOTES: &str = "заменён ролик подачи";

fn manager(w: &World) -> Identity {
    ident(w.manager.id, Role::Manager)
}

fn author(w: &World) -> Identity {
    ident(w.author.id, Role::Employee)
}

fn outsider(w: &World) -> Identity {
    ident(w.outsider.id, Role::Employee)
}

async fn exec(ctx: &AppCtx, sql: String) {
    ctx.writer
        .execute(move |conn| conn.execute_batch(&sql).map_err(map_rusqlite))
        .await
        .expect("sql");
}

/// Состояние «перенос не прошёл»: признака нет, хотя беседа в базе уже есть.
async fn unmigrate(ctx: &AppCtx) {
    exec(
        ctx,
        "DELETE FROM app_settings WHERE key = 'request_chat_im_migrated'".into(),
    )
    .await;
}

/// Ошибки всех операций с номером заявки.
async fn all_errors(ctx: &AppCtx, who: &Identity, request: i64) -> Vec<(&'static str, AppError)> {
    let s = &ctx.request_chat;
    vec![
        ("open", s.open(who, request).await.map(|_| ()).unwrap_err()),
        (
            "events",
            s.events(who, request).await.map(|_| ()).unwrap_err(),
        ),
        (
            "events_read",
            s.events_read(who, request, 1).await.unwrap_err(),
        ),
        (
            "people",
            s.people(who, request).await.map(|_| ()).unwrap_err(),
        ),
        ("mute", s.mute(who, request, true).await.unwrap_err()),
    ]
}

async fn assert_all_404(ctx: &AppCtx, who: &Identity, request: i64, what: &str) {
    for (op, e) in all_errors(ctx, who, request).await {
        assert!(
            matches!(e, AppError::NotFound { entity: "request", id } if id == request),
            "{what}, {op}: {e:?}"
        );
        assert!(!format!("{e:?}{e}").contains(NOTES), "{what}, {op}");
    }
}

fn unread_of(
    items: &[trackly_app::dto::request_chat::RequestChatUnreadItemDto],
) -> Vec<(i64, i64)> {
    items.iter().map(|i| (i.request_id, i.count)).collect()
}

async fn unread(ctx: &AppCtx, who: &Identity) -> Vec<(i64, i64)> {
    unread_of(&ctx.request_chat.unread(who).await.expect("unread").items)
}

/// Ровно одно событие `RequestChatState`, видимое только владельцу; `ImHub` молчит.
async fn assert_personal(w: &World, rx: &mut Receiver<WsEvent>, scope: &str, owner: i64) {
    let e = rx.try_recv().expect("событие");
    assert!(rx.try_recv().is_err(), "лишнее событие");
    let v = serde_json::to_value(&e).unwrap();
    assert_eq!(v["type"], "request_chat_state", "{v}");
    assert_eq!(v["scope"], scope, "{v}");
    assert_eq!(v["requestId"], w.request, "{v}");
    assert_eq!(v["conversationId"], w.conv, "{v}");
    for (id, role) in [
        (w.admin.id, Role::Admin),
        (w.system.id, Role::Admin),
        (w.manager.id, Role::Manager),
        (w.author.id, Role::Employee),
        (w.participant.id, Role::Employee),
        (w.outsider.id, Role::Employee),
    ] {
        assert_eq!(e.is_visible_to(&ident(id, role)), id == owner, "{id}: {v}");
    }
}

// ---- Доступ и состояние ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn open_is_ok_for_everyone_with_access() {
    let w = world().await;
    sent(&w.ctx, &w.author.ck, w.conv, "op-0001", "первое").await;
    for (who, role) in [
        (&w.admin, Role::Admin),
        (&w.manager, Role::Manager),
        (&w.author, Role::Employee),
        (&w.participant, Role::Employee),
        (&w.system, Role::Admin),
    ] {
        let r = w
            .ctx
            .request_chat
            .open(&ident(who.id, role), w.request)
            .await
            .unwrap_or_else(|e| panic!("{}: {e:?}", who.name));
        assert_eq!(r.state, RequestChatOpenState::Ok);
        let c = r.conversation.expect("беседа");
        assert_eq!((c.id, c.kind.as_str()), (w.conv, "request"));
        assert_eq!(c.request_id, Some(w.request));
        assert_eq!(c.last_seq, 1);
        assert!(!c.read_only);
        assert_eq!(r.draft, None);
        assert_eq!(r.merged_into_request_id, None);
    }
    assert_all_404(&w.ctx, &outsider(&w), w.request, "посторонний").await;
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn before_migration_events_are_served_without_a_conversation() {
    let w = world().await;
    sent(&w.ctx, &w.manager.ck, w.conv, "op-0001", "первое").await;
    let id = audit(&w.ctx, w.request, "create", Some(w.manager.id), None, 100).await;
    set_resolution(&w.ctx, w.request, NOTES).await;
    unmigrate(&w.ctx).await;

    let r = w
        .ctx
        .request_chat
        .open(&author(&w), w.request)
        .await
        .unwrap();
    assert_eq!(r.state, RequestChatOpenState::NotMigrated);
    assert_eq!(serde_json::to_value(r.state).unwrap(), "not_migrated");
    assert_eq!(r.conversation, None);
    assert_eq!(r.draft, None);
    assert_eq!(r.events.len(), 1);
    assert_eq!(r.read_audit_id, id, "до переноса непрочитанных событий нет");
    let again = w.ctx.request_chat.events(&author(&w), w.request).await;
    assert_eq!(again.unwrap().events, r.events);

    let u = w.ctx.request_chat.unread(&manager(&w)).await.unwrap();
    assert_eq!(
        serde_json::to_value(u).unwrap(),
        json!({ "migrated": false, "items": [], "mutedRequestIds": [] })
    );
    // Состояние переноса постороннему не раскрывается.
    assert_all_404(&w.ctx, &outsider(&w), w.request, "посторонний").await;
    // Своя заявка, но писать некуда.
    for r in [
        w.ctx.request_chat.mute(&author(&w), w.request, true).await,
        w.ctx
            .request_chat
            .events_read(&author(&w), w.request, id)
            .await,
    ] {
        assert!(matches!(r, Err(AppError::NotFound { .. })), "{r:?}");
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn missing_foreign_deleted_and_ad_register_are_the_same_404() {
    let w = world().await;
    let ad = seed_request(&w.ctx, w.author.id, "ad_register", "open").await;
    let deleted = seed_request(&w.ctx, w.author.id, "repair", "open").await;
    request_conv(&w.ctx, deleted).await;
    soft_delete_request(&w.ctx, deleted).await;
    for migrated in [true, false] {
        if !migrated {
            unmigrate(&w.ctx).await;
        }
        for who in [&ident(w.admin.id, Role::Admin), &author(&w)] {
            assert_all_404(&w.ctx, who, ad, "ad_register").await;
            assert_all_404(&w.ctx, who, deleted, "удалённая").await;
            assert_all_404(&w.ctx, who, 999_999, "несуществующая").await;
        }
        assert_all_404(&w.ctx, &outsider(&w), w.request, "чужая").await;
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn migrated_request_without_a_conversation_is_404() {
    let w = world().await;
    let r = seed_request(&w.ctx, w.author.id, "repair", "open").await;
    for (op, e) in [
        ("open", w.ctx.request_chat.open(&author(&w), r).await.err()),
        (
            "events",
            w.ctx.request_chat.events(&author(&w), r).await.err(),
        ),
        (
            "events_read",
            w.ctx
                .request_chat
                .events_read(&author(&w), r, 1)
                .await
                .err(),
        ),
        (
            "mute",
            w.ctx.request_chat.mute(&author(&w), r, true).await.err(),
        ),
    ] {
        assert!(
            matches!(e, Some(AppError::NotFound { entity: "request", id }) if id == r),
            "{op}: {e:?}"
        );
    }
    w.ctx.shutdown.cancel();
}

/// Роль берётся из БД: сеанс помнит Менеджера, а он уже сотрудник без доступа.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn role_and_activity_come_from_the_database() {
    let w = world().await;
    sent(&w.ctx, &w.author.ck, w.conv, "op-0001", "первое").await;
    let who = manager(&w);
    assert_eq!(unread(&w.ctx, &who).await, [(w.request, 1)]);
    exec(
        &w.ctx,
        format!(
            "UPDATE users SET role = 'employee' WHERE id = {}",
            who.user_id.unwrap()
        ),
    )
    .await;
    assert_all_404(&w.ctx, &who, w.request, "разжалованный").await;
    assert_eq!(unread(&w.ctx, &who).await, []);

    exec(
        &w.ctx,
        format!("UPDATE users SET is_active = 0 WHERE id = {}", w.author.id),
    )
    .await;
    for (op, e) in all_errors(&w.ctx, &author(&w), w.request).await {
        assert!(matches!(e, AppError::Unauthorized), "{op}: {e:?}");
    }
    let e = w.ctx.request_chat.unread(&author(&w)).await.unwrap_err();
    assert!(matches!(e, AppError::Unauthorized), "{e:?}");
    w.ctx.shutdown.cancel();
}

// ---- События ----

fn by_id(events: &[RequestChatEventDto], id: i64) -> &RequestChatEventDto {
    events
        .iter()
        .find(|e| e.audit_id == Some(id))
        .expect("событие")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn events_carry_place_link_file_and_order() {
    let w = world().await;
    let m = Some(w.manager.id);
    let add = |action: &'static str, payload: &'static str, at: i64| {
        audit(&w.ctx, w.request, action, m, Some(payload), at)
    };
    exec(
        &w.ctx,
        format!(
            "INSERT INTO attachments (id, parent_kind, parent_id, original_name, mime, \
             size_bytes, content_hash, created_at_utc, deleted_at_utc) VALUES \
             (71, 'request', {r}, 'акт.pdf', 'application/pdf', 1, 'h1', 1, NULL), \
             (72, 'request', {r}, 'скан.png', 'image/png', 1, 'h2', 1, 5)",
            r = w.request
        ),
    )
    .await;
    // Записано не по порядку времени.
    let sent_out = add(
        "custom:repair_send",
        r#"{"notes":"Город / Сервис-центр"}"#,
        300,
    )
    .await;
    let created = add("create", "{}", 100).await;
    let file = add(
        "custom:attachment_added",
        r#"{"attachment_id":71,"name":"акт.pdf"}"#,
        200,
    )
    .await;
    let gone = add(
        "custom:attachment_deleted",
        r#"{"attachment_id":72,"name":"скан.png"}"#,
        400,
    )
    .await;
    let purged = add(
        "custom:attachment_purged",
        r#"{"attachment_id":73,"name":"старый.png"}"#,
        400,
    )
    .await;
    let joined = add("repair_join", r#"{"notes":"тоже не печатает"}"#, 500).await;
    let merged = add(
        "custom:repair_merged_into",
        r#"{"into_request_id":23}"#,
        600,
    )
    .await;
    add("get", "{}", 650).await;
    add(
        "custom:attachment_added",
        r#"{"attachment_id":74,"name":"фото.png","message_id":5}"#,
        700,
    )
    .await;

    let r = w
        .ctx
        .request_chat
        .open(&author(&w), w.request)
        .await
        .unwrap();
    assert_eq!(r.merged_into_request_id, Some(23));
    assert_eq!(r.read_audit_id, 0);
    let ids: Vec<_> = r.events.iter().map(|e| e.audit_id.unwrap()).collect();
    assert_eq!(ids, [created, file, sent_out, gone, purged, joined, merged]);

    let e = by_id(&r.events, sent_out);
    assert_eq!(e.action, "custom:repair_send");
    assert_eq!(e.place_path.as_deref(), Some("Город / Сервис-центр"));
    assert_eq!(e.notes, None, "место не выдаётся за примечание");
    assert_eq!((e.actor_user_id, e.at_utc), (m, 300));
    assert_eq!(e.actor_name.as_deref(), Some(w.manager.name));
    let e = by_id(&r.events, joined);
    assert_eq!(e.notes.as_deref(), Some("тоже не печатает"));
    assert_eq!(e.place_path, None);
    assert_eq!(by_id(&r.events, merged).related_request_id, Some(23));
    let attachment = |id| serde_json::to_value(&by_id(&r.events, id).attachment).unwrap();
    assert_eq!(
        attachment(file),
        json!({"id": 71, "name": "акт.pdf", "mime": "application/pdf", "available": true})
    );
    assert_eq!(
        attachment(gone),
        json!({"id": 72, "name": "скан.png", "mime": "image/png", "available": false})
    );
    assert_eq!(
        attachment(purged),
        json!({"id": 73, "name": "старый.png", "mime": "", "available": false})
    );
    assert_eq!(attachment(created), Value::Null);
    assert!(r.events.iter().all(|e| !e.show_notes));
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn specialist_comment_is_on_the_last_result_only() {
    let w = world().await;
    let m = Some(w.manager.id);
    set_resolution(&w.ctx, w.request, NOTES).await;
    let mut at = 100;
    for action in ["custom:complete", "custom:reject", "custom:complete"] {
        at += 1;
        let last = audit(&w.ctx, w.request, action, m, None, at).await;
        // Позднее событие без результата комментарий не забирает.
        at += 1;
        audit(&w.ctx, w.request, "custom:accept", m, None, at).await;
        let r = w
            .ctx
            .request_chat
            .events(&author(&w), w.request)
            .await
            .unwrap();
        let shown: Vec<_> = r
            .events
            .iter()
            .filter(|e| e.show_notes || e.resolution_notes.is_some())
            .map(|e| (e.audit_id, e.show_notes, e.resolution_notes.as_deref()))
            .collect();
        assert_eq!(shown, [(Some(last), true, Some(NOTES))], "{action}");
    }
    assert_all_404(&w.ctx, &outsider(&w), w.request, "посторонний").await;
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn events_read_is_capped_monotonic_and_personal() {
    let w = world().await;
    let m = Some(w.manager.id);
    let foreign = seed_request(&w.ctx, w.outsider.id, "repair", "open").await;
    request_conv(&w.ctx, foreign).await;
    let first = audit(&w.ctx, w.request, "create", m, None, 100).await;
    let last = audit(&w.ctx, w.request, "custom:accept", m, None, 101).await;
    let foreign_event = audit(&w.ctx, foreign, "create", m, None, 102).await;
    assert!(foreign_event > last);
    let (s, who) = (&w.ctx.request_chat, author(&w));
    assert_eq!(unread(&w.ctx, &who).await, [(w.request, 2)]);

    let mut ws = w.ctx.ws_broadcast.subscribe();
    let mut hub = w.ctx.im_hub.subscribe(w.author.id);
    s.events_read(&who, w.request, first).await.unwrap();
    assert_personal(&w, &mut ws, "events", w.author.id).await;
    assert_eq!(unread(&w.ctx, &who).await, [(w.request, 1)]);

    // Номер события чужой заявки больше последнего своего: курсор встаёт на своё.
    s.events_read(&who, w.request, foreign_event).await.unwrap();
    assert_personal(&w, &mut ws, "events", w.author.id).await;
    let r = s.events(&who, w.request).await.unwrap();
    assert_eq!(r.read_audit_id, last);
    assert_eq!(unread(&w.ctx, &who).await, []);

    // Назад и на месте - без записи и без сигнала.
    for up_to in [first, last, foreign_event, 0, -5, i64::MAX] {
        s.events_read(&who, w.request, up_to).await.unwrap();
        assert!(ws.try_recv().is_err(), "{up_to}");
    }
    assert_eq!(s.events(&who, w.request).await.unwrap().read_audit_id, last);
    assert_eq!(drain(&mut hub), vec![]);
    // Чужой курсор на месте.
    let other = ident(w.participant.id, Role::Employee);
    assert_eq!(s.events(&other, w.request).await.unwrap().read_audit_id, 0);
    w.ctx.shutdown.cancel();
}

#[test]
fn request_dto_rejects_unknown_fields() {
    let ok = json!({ "requestId": 1, "upToAuditId": 2 });
    assert!(serde_json::from_value::<RequestChatEventsReadRequestDto>(ok).is_ok());
    let extra = json!({ "requestId": 1, "upToAuditId": 2, "userId": 3 });
    assert!(serde_json::from_value::<RequestChatEventsReadRequestDto>(extra).is_err());
}

// ---- Непрочитанное и заглушение ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unread_shows_all_requests_to_staff_and_own_to_employees() {
    let w = world().await;
    let foreign = seed_request(&w.ctx, w.outsider.id, "free_form", "open").await;
    let conv = request_conv(&w.ctx, foreign).await;
    sent(&w.ctx, &w.admin.ck, w.conv, "un-0001", "первое").await;
    sent(&w.ctx, &w.admin.ck, conv, "un-0002", "второе").await;
    audit(
        &w.ctx,
        foreign,
        "custom:accept",
        Some(w.admin.id),
        None,
        100,
    )
    .await;

    let both = [(w.request, 1), (foreign, 2)];
    assert_eq!(unread(&w.ctx, &manager(&w)).await, both);
    assert_eq!(unread(&w.ctx, &author(&w)).await, [(w.request, 1)]);
    assert_eq!(unread(&w.ctx, &outsider(&w)).await, [(foreign, 2)]);
    // Своё непрочитанным не бывает.
    assert_eq!(unread(&w.ctx, &ident(w.admin.id, Role::Admin)).await, []);
    add_participant(&w.ctx, foreign, w.author.id).await;
    assert_eq!(unread(&w.ctx, &author(&w)).await, both);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mute_is_personal_and_listed_without_unread() {
    let w = world().await;
    let (s, who) = (&w.ctx.request_chat, manager(&w));
    let mut ws = w.ctx.ws_broadcast.subscribe();
    let mut hub = w.ctx.im_hub.subscribe(w.manager.id);

    s.mute(&who, w.request, true).await.unwrap();
    assert_personal(&w, &mut ws, "mute", w.manager.id).await;
    let u = s.unread(&who).await.unwrap();
    assert!(u.migrated);
    assert_eq!(unread_of(&u.items), []);
    assert_eq!(u.muted_request_ids, [w.request]);
    let muted =
        |r: trackly_app::dto::request_chat::RequestChatOpenDto| r.conversation.unwrap().muted;
    assert!(muted(s.open(&who, w.request).await.unwrap()));
    assert!(!muted(s.open(&author(&w), w.request).await.unwrap()));
    let other = s.unread(&author(&w)).await.unwrap();
    assert_eq!(other.muted_request_ids, Vec::<i64>::new());

    // Непрочитанное заглушённой считается как обычно (D-11).
    sent(&w.ctx, &w.author.ck, w.conv, "mu-0001", "первое").await;
    assert_eq!(unread(&w.ctx, &who).await, [(w.request, 1)]);
    while ws.try_recv().is_ok() {}

    s.mute(&who, w.request, false).await.unwrap();
    assert_personal(&w, &mut ws, "mute", w.manager.id).await;
    let u = s.unread(&who).await.unwrap();
    assert_eq!(u.muted_request_ids, Vec::<i64>::new());
    assert_eq!(drain(&mut hub), vec![]);

    // Повтор не ошибка, закрытая заявка не мешает: заглушение - настройка человека.
    for status in ["completed", "rejected", "cancelled"] {
        set_status(&w.ctx, w.request, status).await;
        for muted in [true, true, false, false] {
            s.mute(&who, w.request, muted).await.expect(status);
            let u = s.unread(&who).await.unwrap();
            let want: &[i64] = if muted { &[w.request] } else { &[] };
            assert_eq!(u.muted_request_ids, want, "{status}");
        }
    }
    w.ctx.shutdown.cancel();
}

// ---- Вызов без пользователя, журнал ----

/// Без пользователя отказывают все операции, какая бы роль ни стояла в вызове.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn caller_without_a_user_is_forbidden_everywhere() {
    let w = world().await;
    let s = &w.ctx.request_chat;
    let nobody = Identity {
        user_id: None,
        role: Role::Employee,
    };
    for who in [Identity::trusted_admin(), nobody] {
        let mut errors = all_errors(&w.ctx, &who, w.request).await;
        errors.push(("unread", s.unread(&who).await.map(|_| ()).unwrap_err()));
        let query: RequestChatSearchRequestDto =
            serde_json::from_value(json!({ "query": "принтер" })).unwrap();
        errors.push((
            "search",
            s.search(&who, &query).await.map(|_| ()).unwrap_err(),
        ));
        assert_eq!(errors.len(), 7);
        for (op, e) in errors {
            assert!(
                matches!(e, AppError::Forbidden),
                "{:?} {op}: {e:?}",
                who.role
            );
        }
    }
    w.ctx.shutdown.cancel();
}

/// Переписка не попадает в журнал изменений, а комментарий специалиста - в сообщения.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn messages_and_audit_do_not_mix() {
    let w = world().await;
    let audit_rows = || count(&w.ctx, "SELECT COUNT(*) FROM audit_log");
    let messages = || count(&w.ctx, "SELECT COUNT(*) FROM im_messages");
    let before = audit_rows().await;
    sent(&w.ctx, &w.author.ck, w.conv, "au-0001", "первое").await;
    w.ctx
        .request_chat
        .events(&manager(&w), w.request)
        .await
        .unwrap();
    assert_eq!(audit_rows().await, before);

    set_resolution(&w.ctx, w.request, NOTES).await;
    audit(
        &w.ctx,
        w.request,
        "custom:complete",
        Some(w.manager.id),
        None,
        200,
    )
    .await;
    w.ctx
        .request_chat
        .open(&manager(&w), w.request)
        .await
        .unwrap();
    assert_eq!(messages().await, 1);
    w.ctx.shutdown.cancel();
}

// ---- Люди и черновик ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn people_are_author_then_involved_then_the_rest() {
    let w = world().await;
    let off = seed_user_with(&w.ctx, "rc_off", "Громов Г.Г.", "manager", false, false).await;
    sent(&w.ctx, &w.manager2.ck, w.conv, "pe-0001", "первое").await;
    audit(
        &w.ctx,
        w.request,
        "custom:accept",
        Some(w.system.id),
        None,
        100,
    )
    .await;
    audit(&w.ctx, w.request, "custom:accept", Some(off), None, 101).await;

    let r = w
        .ctx
        .request_chat
        .people(&author(&w), w.request)
        .await
        .unwrap();
    let got: Vec<_> = r
        .items
        .iter()
        .map(|p| (p.full_name.as_str(), p.involved, p.is_author))
        .collect();
    assert_eq!(
        got,
        [
            (w.author.name, true, true),
            (w.manager2.name, true, false),
            (w.participant.name, true, false),
            (w.admin.name, false, false),
            (w.manager.name, false, false),
        ]
    );
    assert_eq!(r.items[0].user_id, w.author.id);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn draft_belongs_to_the_user_and_the_request_while_it_is_open() {
    let w = world().await;
    let other = seed_request(&w.ctx, w.author.id, "repair", "open").await;
    let other_conv = request_conv(&w.ctx, other).await;
    for (conv, body) in [(w.conv, "черновик один"), (other_conv, "черновик два")]
    {
        let (st, r) = post(
            &w.ctx,
            "im_draft_put",
            &w.author.ck,
            json!({ "conversationId": conv, "body": body }),
        )
        .await;
        assert_eq!(st, axum::http::StatusCode::OK, "{r}");
    }
    let s = &w.ctx.request_chat;
    for (request, body) in [(w.request, "черновик один"), (other, "черновик два")]
    {
        let d = s.open(&author(&w), request).await.unwrap().draft;
        assert_eq!(d.expect("черновик").body, body);
    }
    let seen_by_other = s.open(&manager(&w), w.request).await.unwrap().draft;
    assert_eq!(seen_by_other, None);

    set_status(&w.ctx, w.request, "completed").await;
    let r = s.open(&author(&w), w.request).await.unwrap();
    assert_eq!(r.draft, None);
    assert!(r.conversation.unwrap().read_only);
    w.ctx.shutdown.cancel();
}
