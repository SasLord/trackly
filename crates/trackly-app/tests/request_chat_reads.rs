//! Чтение беседы заявки (Фаза 56-09, RCH-05): сводка и `im_sync` по явному id, ✓✓ «другой
//! стороны» (D-08), «Информация» (D-07, D-27, D-30). Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_infra::error_conversions::map_rusqlite;

mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::{add_participant, audit, message, seed_request, soft_delete_request};
use im_support::http::post;
use im_support::{build_ctx, cookie, seed_user};
use request_chat_support::{
    delete, migrate_seeded, react, request_conv, sent, set_status, unmigrate, world, Person, World,
};
use trackly_core::auth::Role;

async fn exec(ctx: &AppCtx, sql: String) {
    ctx.writer
        .execute(move |conn| conn.execute_batch(&sql).map_err(map_rusqlite))
        .await
        .expect("sql");
}

async fn ok(ctx: &AppCtx, name: &str, ck: &str, body: Value) -> Value {
    let (st, r) = post(ctx, name, ck, body).await;
    assert_eq!(st, StatusCode::OK, "{name}: {r}");
    r
}

async fn sync(ctx: &AppCtx, ck: &str, body: Value) -> Vec<Value> {
    ok(ctx, "im_sync", ck, body).await["conversations"]
        .as_array()
        .expect("conversations")
        .clone()
}

/// Беседа заявки из `im_sync` по явному id.
async fn synced(ctx: &AppCtx, ck: &str, conv: i64) -> Value {
    let mut got = sync(ctx, ck, json!({ "conversationIds": [conv] })).await;
    assert_eq!(got.len(), 1, "{got:?}");
    got.remove(0)
}

async fn summary(ctx: &AppCtx, ck: &str, conv: i64) -> Value {
    synced(ctx, ck, conv).await["conversation"].clone()
}

async fn mark(ctx: &AppCtx, ck: &str, conv: i64, up_to: i64) -> Value {
    ok(
        ctx,
        "im_mark_read",
        ck,
        json!({ "conversationId": conv, "upToSeq": up_to }),
    )
    .await
}

async fn info(ctx: &AppCtx, ck: &str, conv: i64, mid: i64) -> Value {
    ok(
        ctx,
        "im_message_info",
        ck,
        json!({ "conversationId": conv, "messageId": mid }),
    )
    .await
}

async fn history(ctx: &AppCtx, ck: &str, conv: i64) -> Vec<Value> {
    ok(ctx, "im_history", ck, json!({ "conversationId": conv })).await["messages"]
        .as_array()
        .expect("messages")
        .clone()
}

fn names(v: &Value) -> Vec<&str> {
    v.as_array()
        .expect("массив")
        .iter()
        .map(|x| x["fullName"].as_str().expect("ФИО"))
        .collect()
}

fn seq_of(ctx: &AppCtx, mid: i64) -> i64 {
    ctx.readers
        .acquire()
        .query_row("SELECT seq FROM im_messages WHERE id = ?1", [mid], |r| {
            r.get(0)
        })
        .expect("seq")
}

// ----------------------------------------------------------------- синхронизация

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sync_gives_a_request_only_by_explicit_id() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "op-0001", "не печатает").await;
    for p in [&w.admin, &w.manager, &w.author, &w.participant, &w.system] {
        assert!(
            sync(&w.ctx, &p.ck, json!({})).await.is_empty(),
            "{}",
            p.name
        );
        // Курсор - не явный запрос.
        let cursors = json!([{ "conversationId": w.conv, "rev": 0 }]);
        assert!(
            sync(&w.ctx, &p.ck, json!({ "cursors": cursors }))
                .await
                .is_empty(),
            "{}",
            p.name
        );
        let got = synced(&w.ctx, &p.ck, w.conv).await;
        let c = &got["conversation"];
        assert_eq!(c["kind"], "request");
        assert_eq!(c["title"], format!("Заявка №{}", w.request));
        assert_eq!(c["requestId"], w.request);
        assert_eq!(c["readOnly"], false);
        assert_eq!(c["readOnlyReason"], Value::Null);
        assert_eq!(got["messages"][0]["id"], mid);
        let staff = [w.admin.id, w.manager.id, w.system.id].contains(&p.id);
        assert_eq!(c["canPin"], staff, "{}", p.name);
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn outsider_cannot_tell_a_foreign_request_from_a_missing_one() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "op-0001", "секрет").await;
    let deleted = seed_request(&w.ctx, w.outsider.id, "repair", "open").await;
    let deleted_conv = request_conv(&w.ctx, deleted).await;
    soft_delete_request(&w.ctx, deleted).await;
    for conv in [w.conv, deleted_conv, 999_999] {
        let body = json!({
            "conversationIds": [conv],
            "cursors": [{ "conversationId": conv, "rev": 0 }],
        });
        assert_eq!(
            sync(&w.ctx, &w.outsider.ck, body).await,
            Vec::<Value>::new()
        );
        for (name, body) in [
            ("im_history", json!({ "conversationId": conv })),
            (
                "im_message_info",
                json!({ "conversationId": conv, "messageId": mid }),
            ),
            (
                "im_mark_read",
                json!({ "conversationId": conv, "upToSeq": 1 }),
            ),
        ] {
            let (st, r) = post(&w.ctx, name, &w.outsider.ck, body).await;
            assert_eq!(st, StatusCode::NOT_FOUND, "{name} {conv}: {r}");
        }
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn closing_reaches_the_next_sync_with_the_same_cursor() {
    let w = world().await;
    sent(&w.ctx, &w.author.ck, w.conv, "op-0001", "не печатает").await;
    let rev = summary(&w.ctx, &w.manager.ck, w.conv).await["lastRev"].clone();
    let body = json!({
        "conversationIds": [w.conv],
        "cursors": [{ "conversationId": w.conv, "rev": rev }],
    });
    let before = sync(&w.ctx, &w.manager.ck, body.clone()).await;
    assert_eq!(before.len(), 1, "сводка приходит и без новых сообщений");
    assert_eq!(before[0]["messages"], json!([]));
    assert_eq!(before[0]["conversation"]["readOnly"], false);
    assert_eq!(before[0]["conversation"]["canPin"], true);

    set_status(&w.ctx, w.request, "completed").await;
    let after = sync(&w.ctx, &w.manager.ck, body).await;
    let c = &after[0]["conversation"];
    assert_eq!(after[0]["messages"], json!([]));
    assert_eq!(after[0]["reload"], false);
    assert_eq!(c["readOnly"], true);
    assert_eq!(c["readOnlyReason"], "request_closed");
    assert_eq!(c["canPin"], false, "в закрытой заявке закреплять нельзя");
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sync_delta_starts_after_the_cursor() {
    let w = world().await;
    sent(&w.ctx, &w.author.ck, w.conv, "op-0001", "первое").await;
    let rev = summary(&w.ctx, &w.manager.ck, w.conv).await["lastRev"].clone();
    let second = sent(&w.ctx, &w.author.ck, w.conv, "op-0002", "второе").await;
    let got = sync(
        &w.ctx,
        &w.manager.ck,
        json!({
            "conversationIds": [w.conv],
            "cursors": [{ "conversationId": w.conv, "rev": rev }],
        }),
    )
    .await;
    let ids: Vec<_> = got[0]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_i64().unwrap())
        .collect();
    assert_eq!(ids, [second]);
    assert_eq!(got[0]["conversation"]["unreadCount"], 2);
    w.ctx.shutdown.cancel();
}

// ----------------------------------------------------------------------- галочки

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ticks_wait_for_the_other_side() {
    let w = world().await;
    let peer = |ck: String| {
        let (ctx, conv) = (w.ctx.clone(), w.conv);
        async move { summary(&ctx, &ck, conv).await["peerLastReadSeq"].clone() }
    };
    let a = sent(&w.ctx, &w.author.ck, w.conv, "op-0001", "вопрос").await;
    let a = seq_of(&w.ctx, a);
    mark(&w.ctx, &w.participant.ck, w.conv, a).await;
    assert_eq!(peer(w.author.ck.clone()).await, Value::Null, "своя сторона");
    mark(&w.ctx, &w.system.ck, w.conv, a).await;
    assert_eq!(peer(w.author.ck.clone()).await, a, "системный - специалист");

    let m = sent(&w.ctx, &w.manager.ck, w.conv, "op-0002", "ответ").await;
    let m = seq_of(&w.ctx, m);
    mark(&w.ctx, &w.manager2.ck, w.conv, m).await;
    assert_eq!(
        peer(w.manager.ck.clone()).await,
        a,
        "другой специалист не в счёт, участник дочитал только до вопроса"
    );
    // Менеджер стал участником: чтение другого специалиста теперь засчитано.
    add_participant(&w.ctx, w.request, w.manager.id).await;
    assert_eq!(peer(w.manager.ck.clone()).await, m);
    w.ctx.shutdown.cancel();
}

// -------------------------------------------------------------------- «Информация»

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn info_names_any_reader_and_only_involved_non_readers() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "op-0001", "не печатает").await;
    let seq = seq_of(&w.ctx, mid);
    let r = info(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(names(&r["readers"]), Vec::<&str>::new());
    assert_eq!(names(&r["unread"]), ["Орлов О.О."], "Менеджеры не заняты");
    assert_eq!(r["legend"], "employee");

    // Менеджер принял заявку: участвует. Системный тоже действовал, но не числится.
    for id in [w.manager.id, w.system.id] {
        audit(&w.ctx, w.request, "custom:accept", Some(id), None, 100).await;
    }
    let r = info(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(names(&r["unread"]), ["Орлов О.О.", "Петров П.П."]);

    // Прочитать может и тот, кто заявкой не занимался.
    mark(&w.ctx, &w.manager2.ck, w.conv, seq).await;
    mark(&w.ctx, &w.manager.ck, w.conv, seq).await;
    mark(&w.ctx, &w.system.ck, w.conv, seq).await;
    let r = info(&w.ctx, &w.author.ck, w.conv, mid).await;
    let mut readers = names(&r["readers"]);
    readers.sort_unstable();
    assert_eq!(
        readers,
        ["Администратор (десктоп)", "Волков В.В.", "Петров П.П."]
    );
    assert_eq!(names(&r["unread"]), ["Орлов О.О."]);
    for p in r["readers"].as_array().unwrap() {
        assert_eq!(p["isDesktopAdmin"], p["userId"] == w.system.id, "{p}");
        assert!(p["readAtUtc"].is_i64(), "{p}");
        assert_eq!(p["timeUnknown"], false);
    }
    assert_eq!(r["frozen"], false);

    // Чужое сообщение: списки те же, пояснения к галочкам нет.
    let foreign = info(&w.ctx, &w.manager.ck, w.conv, mid).await;
    assert_eq!(foreign["legend"], Value::Null);
    assert_eq!(foreign["readers"], r["readers"]);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn info_legend_follows_the_side_of_the_author() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.manager.ck, w.conv, "op-0001", "ответ").await;
    let legend = |r: Value| r["legend"].clone();
    let r = info(&w.ctx, &w.manager.ck, w.conv, mid).await;
    // Автора сообщения среди непрочитавших нет, хотя он писал в чат.
    assert_eq!(names(&r["unread"]), ["Орлов О.О.", "Сидоров С.С."]);
    assert_eq!(legend(r), "specialist");
    add_participant(&w.ctx, w.request, w.manager.id).await;
    let r = info(&w.ctx, &w.manager.ck, w.conv, mid).await;
    assert_eq!(legend(r), "specialistParty");
    w.ctx.shutdown.cancel();
}

// ---------------------------------------------------------- перенесённая переписка

struct Legacy {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    author: String,
    manager_id: i64,
    manager: String,
    manager2: String,
    request: i64,
    conv: i64,
}

/// Старая переписка: текст автора, прочитанный Менеджером, и сообщение автора с 11
/// файлами, которого не прочитал никто.
async fn legacy() -> Legacy {
    let (ctx, dir) = build_ctx().await;
    let author = seed_user(&ctx, "rl_author", "Сидоров С.С.", "employee").await;
    let manager = seed_user(&ctx, "rl_manager", "Петров П.П.", "manager").await;
    let manager2 = seed_user(&ctx, "rl_manager2", "Волков В.В.", "manager").await;
    let request = seed_request(&ctx, author, "repair", "open").await;
    let first = message(
        &ctx,
        request,
        Some(author),
        "не печатает",
        1_700_000_010,
        None,
    )
    .await;
    let files = message(&ctx, request, Some(author), "фото", 1_700_000_020, None).await;
    let mut sql = format!(
        "INSERT INTO chat_reads (user_id, request_id, last_message_id, last_audit_id,
                                 updated_at_utc)
           VALUES ({manager}, {request}, {first}, 0, 1700000015);"
    );
    for n in 0..11 {
        sql.push_str(&format!(
            "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes,
                                      content_hash, created_at_utc, message_id)
               VALUES ('request', {request}, 'фото-{n}.png', 'image/png', 10,
                       '{n:064x}', 1700000020, {files});"
        ));
    }
    exec(&ctx, sql).await;
    migrate_seeded(&ctx).await;
    let conv = request_conv(&ctx, request).await;
    Legacy {
        author: cookie(&ctx, author, Role::Employee).await,
        manager: cookie(&ctx, manager, Role::Manager).await,
        manager2: cookie(&ctx, manager2, Role::Manager).await,
        manager_id: manager,
        ctx,
        _dir: dir,
        request,
        conv,
    }
}

/// Счётчик сводки обязан равняться строке `request_chat_unread` той же заявки.
async fn unread_both(l: &Legacy, ck: &str) -> i64 {
    let one = summary(&l.ctx, ck, l.conv).await["unreadCount"]
        .as_i64()
        .unwrap();
    let all = ok(&l.ctx, "request_chat_unread", ck, json!({})).await;
    let row = all["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["requestId"] == l.request)
        .map_or(0, |i| i["count"].as_i64().expect("count"));
    assert_eq!(one, row, "{all}");
    one
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn moved_message_with_eleven_files_counts_once() {
    let l = legacy().await;
    let msgs = history(&l.ctx, &l.manager, l.conv).await;
    assert_eq!(msgs.len(), 3, "11 файлов - две части: {msgs:?}");
    assert_eq!(unread_both(&l, &l.manager).await, 1);
    assert_eq!(unread_both(&l, &l.manager2).await, 2);
    // Прочитана первая часть: сообщение ещё не дочитано.
    mark(&l.ctx, &l.manager, l.conv, msgs[1]["seq"].as_i64().unwrap()).await;
    assert_eq!(unread_both(&l, &l.manager).await, 1);
    mark(&l.ctx, &l.manager, l.conv, msgs[2]["seq"].as_i64().unwrap()).await;
    assert_eq!(unread_both(&l, &l.manager).await, 0);
    assert!(
        !json!(msgs).to_string().to_lowercase().contains("legacy"),
        "старый номер наружу не отдаётся"
    );
    l.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn moved_reading_has_no_time_and_never_gets_one() {
    let l = legacy().await;
    let msgs = history(&l.ctx, &l.author, l.conv).await;
    let id = |n: usize| msgs[n]["id"].as_i64().unwrap();
    let last = msgs[2]["seq"].as_i64().unwrap();
    let r = info(&l.ctx, &l.author, l.conv, id(0)).await;
    assert_eq!(names(&r["readers"]), ["Петров П.П."]);
    assert_eq!(r["readers"][0]["readAtUtc"], Value::Null);
    assert_eq!(r["readers"][0]["timeUnknown"], true);
    // Перенесённое чтение ставит ✓✓, а сообщение выше него - ещё нет.
    let c = summary(&l.ctx, &l.author, l.conv).await;
    assert_eq!(c["peerLastReadSeq"], msgs[0]["seq"]);
    assert_eq!(msgs[2]["readByOther"], false);

    // После объединения прочтение бывает поимённым, выше курсора.
    exec(
        &l.ctx,
        format!(
            "INSERT INTO im_message_reads (message_id, user_id, at_utc) VALUES ({}, {}, NULL)",
            id(2),
            l.manager_id
        ),
    )
    .await;
    let again = history(&l.ctx, &l.author, l.conv).await;
    assert_eq!(again[1]["readByOther"], false);
    assert_eq!(again[2]["readByOther"], true);
    let theirs = history(&l.ctx, &l.manager2, l.conv).await;
    assert_eq!(theirs[2]["readByOther"], false, "только у своих");

    // Менеджер дочитал до конца: у нового чтения время есть, у прежних не появилось.
    mark(&l.ctx, &l.manager, l.conv, last).await;
    for (n, known) in [(0, false), (1, true), (2, false)] {
        let r = info(&l.ctx, &l.author, l.conv, id(n)).await;
        assert_eq!(names(&r["readers"]), ["Петров П.П."], "{n}");
        assert_eq!(r["readers"][0]["readAtUtc"].is_i64(), known, "{n}: {r}");
        assert_eq!(r["readers"][0]["timeUnknown"], !known, "{n}");
    }
    let c = summary(&l.ctx, &l.author, l.conv).await;
    assert_eq!(c["peerLastReadSeq"], last);
    l.ctx.shutdown.cancel();
}

// ------------------------------------------- непрочитанное заявок (Фаза 57-06, D-15)

async fn unread_all(w: &World, p: &Person) -> Value {
    ok(&w.ctx, "request_chat_unread", &p.ck, json!({})).await
}

/// Строка заявки в `request_chat_unread`; `Null` - её там нет.
async fn unread_row(w: &World, p: &Person, request: i64) -> Value {
    let all = unread_all(w, p).await;
    let items = all["items"].as_array().expect("items");
    let mut rows = items.iter().filter(|i| i["requestId"] == request);
    let row = rows.next().cloned().unwrap_or(Value::Null);
    assert!(rows.next().is_none(), "заявка повторена: {all}");
    row
}

/// Документ сообщения с упоминанием человека.
fn mention_doc(text: &str, who: &Person) -> String {
    json!({ "v": 1, "doc": { "type": "doc", "content": [{ "type": "paragraph", "content": [
        { "type": "text", "text": text },
        { "type": "mention", "attrs": { "kind": "user", "userId": who.id, "label": who.name } },
    ] }] } })
    .to_string()
}

async fn mention(w: &World, from: &Person, conv: i64, cid: &str, whom: &Person) -> i64 {
    let body = json!({ "conversationId": conv, "clientMsgId": cid,
                       "doc": mention_doc("посмотрите ", whom) });
    let r = ok(&w.ctx, "im_send", &from.ck, body).await;
    r["message"]["id"].as_i64().expect("id сообщения")
}

async fn reply(w: &World, from: &Person, conv: i64, cid: &str, to: i64) -> i64 {
    let body = json!({ "conversationId": conv, "clientMsgId": cid, "text": "ответ",
                       "replyToId": to });
    let r = ok(&w.ctx, "im_send", &from.ck, body).await;
    r["message"]["id"].as_i64().expect("id сообщения")
}

/// Правка сообщения `mid`, добавляющая упоминание `whom`.
async fn edit_in_mention(w: &World, from: &Person, conv: i64, mid: i64, whom: &Person) {
    let body = json!({ "conversationId": conv, "messageId": mid,
                       "doc": mention_doc("правка ", whom) });
    ok(&w.ctx, "im_edit", &from.ck, body).await;
}

async fn like(w: &World, from: &Person, conv: i64, mid: i64) {
    let (st, r) = react(&w.ctx, &from.ck, conv, mid, "👍", true).await;
    assert_eq!(st, StatusCode::OK, "{r}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unread_counts_a_mention_and_a_reply_to_me() {
    let w = world().await;
    let me = &w.participant;
    let mine = sent(&w.ctx, &me.ck, w.conv, "op-0001", "моё").await;
    sent(&w.ctx, &w.author.ck, w.conv, "op-0002", "просто текст").await;
    let mentioned = mention(&w, &w.author, w.conv, "op-0003", me).await;
    let last = reply(&w, &w.manager, w.conv, "op-0004", mine).await;
    let r = unread_row(&w, me, w.request).await;
    let want = json!({
        "requestId": w.request, "count": 3, "requestType": "repair", "involved": true,
        "mentions": 2, "reactions": 0, "lastSeq": seq_of(&w.ctx, last), "lastAuditId": 0,
    });
    assert_eq!(r, want);
    // Не упомянутый и не участвующий: те же сообщения, но без «@».
    let r = unread_row(&w, &w.manager2, w.request).await;
    assert_eq!((&r["count"], &r["mentions"]), (&json!(4), &json!(0)), "{r}");
    assert_eq!(r["involved"], false, "{r}");
    // Упоминание прочитано, остался ответ.
    mark(&w.ctx, &me.ck, w.conv, seq_of(&w.ctx, mentioned)).await;
    let r = unread_row(&w, me, w.request).await;
    assert_eq!((&r["count"], &r["mentions"]), (&json!(1), &json!(1)), "{r}");
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mention_edited_into_a_read_message_gives_a_row_without_count() {
    let w = world().await;
    let me = &w.participant;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "op-0001", "текст").await;
    mark(&w.ctx, &me.ck, w.conv, seq_of(&w.ctx, mid)).await;
    assert_eq!(unread_row(&w, me, w.request).await, Value::Null);
    edit_in_mention(&w, &w.author, w.conv, mid, me).await;
    let r = unread_row(&w, me, w.request).await;
    assert_eq!((&r["count"], &r["mentions"]), (&json!(0), &json!(1)), "{r}");
    assert_eq!(
        (&r["lastSeq"], &r["lastAuditId"]),
        (&json!(0), &json!(0)),
        "{r}"
    );
    let body = json!({ "conversationId": w.conv });
    ok(&w.ctx, "im_mentions_seen", &me.ck, body).await;
    assert_eq!(unread_row(&w, me, w.request).await, Value::Null);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reaction_to_my_message_gives_a_row_without_count() {
    let w = world().await;
    let me = &w.participant;
    let mine = sent(&w.ctx, &me.ck, w.conv, "op-0001", "моё").await;
    like(&w, &w.author, w.conv, mine).await;
    like(&w, &w.manager, w.conv, mine).await;
    let r = unread_row(&w, me, w.request).await;
    assert_eq!(r["reactions"], 1, "считаются сообщения, а не люди: {r}");
    assert_eq!(
        (&r["count"], &r["mentions"], &r["lastSeq"]),
        (&json!(0), &json!(0), &json!(0)),
        "{r}"
    );
    assert_eq!(unread_row(&w, &w.author, w.request).await["reactions"], 0);
    let body = json!({ "conversationId": w.conv, "messageIds": [mine] });
    ok(&w.ctx, "im_reactions_seen", &me.ck, body).await;
    assert_eq!(unread_row(&w, me, w.request).await, Value::Null);

    // Метка, оставшаяся у удалённого сообщения, пустой строки не даёт.
    let mine = sent(&w.ctx, &me.ck, w.conv, "op-0002", "второе").await;
    like(&w, &w.author, w.conv, mine).await;
    assert_eq!(unread_row(&w, me, w.request).await["reactions"], 1);
    let sql = format!("UPDATE im_messages SET deleted_at_utc = 1 WHERE id = {mine}");
    exec(&w.ctx, sql).await;
    assert_eq!(unread_row(&w, me, w.request).await, Value::Null);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn own_message_and_event_do_not_move_the_bounds() {
    let w = world().await;
    let me = &w.manager;
    let event = |who: i64| audit(&w.ctx, w.request, "custom:accept", Some(who), None, 100);
    sent(&w.ctx, &w.author.ck, w.conv, "op-0001", "раз").await;
    let theirs = sent(&w.ctx, &w.author.ck, w.conv, "op-0002", "два").await;
    event(w.manager2.id).await;
    let their_event = event(w.manager2.id).await;
    sent(&w.ctx, &me.ck, w.conv, "op-0003", "моё").await;
    let my_event = event(me.id).await;
    assert!(my_event > their_event);

    let r = unread_row(&w, me, w.request).await;
    assert_eq!(r["count"], 4, "{r}");
    assert_eq!(r["lastSeq"], seq_of(&w.ctx, theirs), "{r}");
    assert_eq!(r["lastAuditId"], their_event, "{r}");

    let events_read = |up_to: i64| {
        let body = json!({ "requestId": w.request, "upToAuditId": up_to });
        ok(&w.ctx, "request_chat_events_read", &me.ck, body)
    };
    // События прочитаны: осталась граница сообщений.
    events_read(my_event).await;
    let r = unread_row(&w, me, w.request).await;
    assert_eq!(r["count"], 2, "{r}");
    assert_eq!(r["lastSeq"], seq_of(&w.ctx, theirs), "{r}");
    assert_eq!(r["lastAuditId"], 0, "{r}");
    // Сообщения прочитаны, пришло новое событие: осталась граница событий.
    let fresh = event(w.manager2.id).await;
    mark(&w.ctx, &me.ck, w.conv, 3).await;
    let r = unread_row(&w, me, w.request).await;
    assert_eq!((&r["count"], &r["lastSeq"]), (&json!(1), &json!(0)), "{r}");
    assert_eq!(r["lastAuditId"], fresh, "{r}");
    events_read(fresh).await;
    assert_eq!(unread_row(&w, me, w.request).await, Value::Null);
    w.ctx.shutdown.cancel();
}

/// Один и тот же значок строится и из ленты, и из `request_chat_unread`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unread_agrees_with_the_feed() {
    let w = world().await;
    let me = &w.participant;
    // Вторая заявка - без участника: у него её нет ни там, ни там.
    let other = seed_request(&w.ctx, w.author.id, "free_form", "open").await;
    let other_conv = request_conv(&w.ctx, other).await;
    // Третья - только реакция и упоминание правкой, `count` 0.
    let quiet = seed_request(&w.ctx, me.id, "free_form", "open").await;
    let quiet_conv = request_conv(&w.ctx, quiet).await;

    let mine = sent(&w.ctx, &me.ck, w.conv, "op-0001", "моё").await;
    mention(&w, &w.author, w.conv, "op-0002", me).await;
    reply(&w, &w.manager, w.conv, "op-0003", mine).await;
    like(&w, &w.author, w.conv, mine).await;
    audit(
        &w.ctx,
        w.request,
        "custom:accept",
        Some(w.manager.id),
        None,
        100,
    )
    .await;
    mention(&w, &w.manager, other_conv, "op-0004", &w.author).await;
    let mine = sent(&w.ctx, &me.ck, quiet_conv, "op-0005", "моё").await;
    let theirs = sent(&w.ctx, &w.manager.ck, quiet_conv, "op-0006", "текст").await;
    mark(&w.ctx, &me.ck, quiet_conv, seq_of(&w.ctx, theirs)).await;
    edit_in_mention(&w, &w.manager, quiet_conv, theirs, me).await;
    like(&w, &w.manager, quiet_conv, mine).await;

    let mut quiet_rows = 0;
    for p in [&w.admin, &w.manager, &w.author, me, &w.outsider, &w.system] {
        let feed = ok(&w.ctx, "requests_feed", &p.ck, json!({ "group": "all" })).await;
        let mut want: Vec<Value> = Vec::new();
        for r in feed["items"].as_array().expect("items") {
            if ["unread", "mentions", "reactions"]
                .iter()
                .any(|k| r[k] != 0)
            {
                want.push(json!([
                    r["request"]["id"],
                    r["request"]["requestType"],
                    r["involved"],
                    r["unread"],
                    r["mentions"],
                    r["reactions"],
                ]));
            }
        }
        want.sort_by_key(|r| r[0].as_i64());
        let all = unread_all(&w, p).await;
        let got: Vec<Value> = all["items"]
            .as_array()
            .expect("items")
            .iter()
            .map(|i| {
                quiet_rows += i64::from(i["count"] == 0);
                json!([
                    i["requestId"],
                    i["requestType"],
                    i["involved"],
                    i["count"],
                    i["mentions"],
                    i["reactions"],
                ])
            })
            .collect();
        assert_eq!(got, want, "{}", p.name);
    }
    assert_eq!(quiet_rows, 1, "строка с count 0 одна, у участника");
    let r = unread_row(&w, me, w.request).await;
    assert_eq!(
        (&r["count"], &r["mentions"], &r["reactions"]),
        (&json!(3), &json!(2), &json!(1)),
        "сверка не пустая: {r}"
    );
    w.ctx.shutdown.cancel();
}

/// T-57-06-01: метки, оставшиеся после потери доступа, строку не возвращают.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unread_skips_foreign_and_ad_register_requests() {
    let w = world().await;
    let me = &w.participant;
    let ad = seed_request(&w.ctx, w.author.id, "ad_register", "open").await;
    audit(&w.ctx, ad, "create", Some(w.author.id), None, 100).await;
    let mine = sent(&w.ctx, &me.ck, w.conv, "op-0001", "моё").await;
    let theirs = sent(&w.ctx, &w.author.ck, w.conv, "op-0002", "текст").await;
    mark(&w.ctx, &me.ck, w.conv, seq_of(&w.ctx, theirs)).await;
    edit_in_mention(&w, &w.author, w.conv, theirs, me).await;
    like(&w, &w.author, w.conv, mine).await;
    let r = unread_row(&w, me, w.request).await;
    assert_eq!((&r["mentions"], &r["reactions"]), (&json!(1), &json!(1)));
    assert_eq!(unread_all(&w, &w.outsider).await["items"], json!([]));
    for p in [&w.admin, &w.manager, &w.author, &w.system] {
        assert_eq!(unread_row(&w, p, ad).await, Value::Null, "{}", p.name);
    }
    // Метки есть, но тип заявки без чата: строки нет.
    for (kind, shown) in [("ad_register", false), ("repair", true)] {
        let sql = format!(
            "UPDATE requests SET request_type = '{kind}' WHERE id = {}",
            w.request
        );
        exec(&w.ctx, sql).await;
        let row = unread_row(&w, me, w.request).await;
        assert_eq!(row != Value::Null, shown, "{kind}: {row}");
    }
    exec(
        &w.ctx,
        format!(
            "DELETE FROM request_participants WHERE request_id = {} AND user_id = {}",
            w.request, me.id
        ),
    )
    .await;
    let marks: i64 = w
        .ctx
        .readers
        .acquire()
        .query_row(
            "SELECT (SELECT COUNT(*) FROM im_mention_unread WHERE user_id = ?1) \
                  + (SELECT COUNT(*) FROM im_reaction_unread WHERE owner_user_id = ?1)",
            [me.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(marks, 2, "метки на месте, скрывает именно доступ");
    assert_eq!(unread_all(&w, me).await["items"], json!([]));
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn max_audit_id_covers_every_event_and_works_before_the_move() {
    let w = world().await;
    let second = seed_request(&w.ctx, w.author.id, "free_form", "open").await;
    request_conv(&w.ctx, second).await;
    for request in [w.request, second] {
        audit(
            &w.ctx,
            request,
            "custom:accept",
            Some(w.manager2.id),
            None,
            100,
        )
        .await;
    }
    let all = unread_all(&w, &w.manager).await;
    let max = all["maxAuditId"].as_i64().expect("maxAuditId");
    let items = all["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{all}");
    for i in items {
        let last = i["lastAuditId"].as_i64().unwrap();
        assert!(last > 0 && last <= max, "{all}");
    }
    // Своё событие строк не меняет, а границу двигает: она одна на весь журнал.
    let mine = audit(
        &w.ctx,
        second,
        "custom:accept",
        Some(w.manager.id),
        None,
        100,
    )
    .await;
    let after = unread_all(&w, &w.manager).await;
    assert_eq!(after["maxAuditId"], mine, "{after}");
    assert_eq!(after["items"], all["items"]);
    assert_eq!(unread_all(&w, &w.outsider).await["maxAuditId"], mine);

    unmigrate(&w.ctx).await;
    let r = unread_all(&w, &w.manager).await;
    let want = json!({ "migrated": false, "items": [], "mutedRequestIds": [],
                       "maxAuditId": mine });
    assert_eq!(r, want);
    w.ctx.shutdown.cancel();
}

// ------------------------------------------------------------- что уходит наружу

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn origin_is_served_and_cannot_be_forged() {
    let w = world().await;
    let (st, r) = post(
        &w.ctx,
        "im_send",
        &w.author.ck,
        json!({
            "conversationId": w.conv, "clientMsgId": "op-0001", "text": "привет",
            "movedFromRequestId": 77, "legacyChatId": 5, "readByOther": true,
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["message"]["movedFromRequestId"], Value::Null);
    assert_eq!(r["message"]["readByOther"], false);
    let forged: i64 = w
        .ctx
        .readers
        .acquire()
        .query_row(
            "SELECT COUNT(*) FROM im_messages \
             WHERE moved_from_request_id IS NOT NULL OR legacy_chat_id IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(forged, 0);

    let mid = sent(&w.ctx, &w.author.ck, w.conv, "op-0002", "из другой").await;
    exec(
        &w.ctx,
        format!("UPDATE im_messages SET moved_from_request_id = 24 WHERE id = {mid}"),
    )
    .await;
    let msgs = history(&w.ctx, &w.manager.ck, w.conv).await;
    let m = msgs.iter().find(|m| m["id"] == mid).unwrap();
    assert_eq!(m["movedFromRequestId"], 24);
    w.ctx.shutdown.cancel();
}

/// T-56-09-02: Администратор вне режима расследования удалённого текста не получает.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deleted_text_is_not_served_to_an_admin() {
    let w: World = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "op-0001", "тайна").await;
    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let got = synced(&w.ctx, &w.admin.ck, w.conv).await;
    assert_eq!(got["messages"][0]["deleted"], true);
    assert_eq!(got["conversation"]["lastMessage"]["deleted"], true);
    let msgs = history(&w.ctx, &w.admin.ck, w.conv).await;
    assert_eq!(msgs[0]["deleted"], true);
    for v in [got, json!(msgs)] {
        assert!(!v.to_string().contains("тайна"), "{v}");
    }
    let (st, _) = post(
        &w.ctx,
        "im_message_info",
        &w.admin.ck,
        json!({ "conversationId": w.conv, "messageId": mid }),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    w.ctx.shutdown.cancel();
}
