//! Комнаты по маршрутам (Phase 47-10; CHT-03, CHT-06, CHT-13; D-01, D-06, D-11,
//! D-12, D-14, D-15): название, системные строки, лимиты, права Автора, возврат.
//! Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, ident, last_seq, seed_user, system_messages};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    a: i64,
    b: i64,
    c: i64,
    d: i64,
    ck_a: String,
    ck_b: String,
    ck_c: String,
    ck_d: String,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "rm_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "rm_b", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "rm_c", "Сидорова А.В.", "employee").await;
    let d = seed_user(&ctx, "rm_d", "Кузнецов К.К.", "employee").await;
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ck_b: cookie(&ctx, b, Role::Employee).await,
        ck_c: cookie(&ctx, c, Role::Employee).await,
        ck_d: cookie(&ctx, d, Role::Employee).await,
        ctx,
        _dir: dir,
        a,
        b,
        c,
        d,
    }
}

async fn create(w: &World, title: &str, members: &[i64]) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_room_create",
        &w.ck_a,
        json!({ "title": title, "memberUserIds": members }),
    )
    .await
}

/// Строки, которых не должно быть ни в одном тексте и DTO (D-01).
fn assert_no_old_role_word(what: &str, text: &str) {
    assert!(
        !text.to_lowercase().contains("создател"),
        "{what}: устаревшее название роли в {text:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_room_title_is_trimmed_and_creator_is_author() {
    let w = world().await;
    let (st, body) = create(&w, "  Отдел снабжения  ", &[w.b]).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["title"], json!("Отдел снабжения"));
    assert_eq!(body["kind"], json!("room"));
    assert_eq!(body["myRole"], json!("creator"));
    assert_eq!(body["archived"], json!(false));
    assert_eq!(body["readOnly"], json!(false));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_room_title_bounds() {
    let w = world().await;
    let (st, body) = create(&w, &"я".repeat(80), &[]).await;
    assert_eq!(st, StatusCode::OK, "80 знаков допустимо: {body}");
    let (st, body) = create(&w, &"я".repeat(81), &[]).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert!(body["code"].is_string(), "{body}");
    let (st, body) = create(&w, "   ", &[]).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    let (st, body) = create(&w, "", &[]).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_room_same_title_is_allowed_twice() {
    let w = world().await;
    let (s1, r1) = create(&w, "Склад", &[]).await;
    let (s2, r2) = create(&w, "Склад", &[]).await;
    assert_eq!((s1, s2), (StatusCode::OK, StatusCode::OK), "{r1} {r2}");
    assert_ne!(r1["id"], r2["id"], "это две разные комнаты");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_room_system_lines_match_d06_verbatim_in_order() {
    let w = world().await;
    let (st, room) = create(&w, "Отдел снабжения", &[w.b, w.c]).await;
    assert_eq!(st, StatusCode::OK, "{room}");
    let conv = room["id"].as_i64().unwrap();

    let step = |name: &'static str, body: Value| {
        let (ctx, ck) = (&w.ctx, &w.ck_a);
        async move {
            let (st, r) = post(ctx, name, ck, body).await;
            assert_eq!(st, StatusCode::OK, "{name}: {r}");
        }
    };
    step(
        "im_member_remove",
        json!({ "conversationId": conv, "userId": w.c }),
    )
    .await;
    step(
        "im_members_add",
        json!({ "conversationId": conv, "userIds": [w.c] }),
    )
    .await;
    step(
        "im_transfer_author",
        json!({ "conversationId": conv, "userId": w.b }),
    )
    .await;

    let lines = system_messages(&w.ctx, conv).await;
    let expected = [
        "Комната «Отдел снабжения» создана · Автор: Иванов И.И.",
        "В комнату добавлен участник: Петров П.П.",
        "В комнату добавлен участник: Сидорова А.В.",
        "Из комнаты исключён участник: Сидорова А.В.",
        "В комнату добавлен участник: Сидорова А.В.",
        "Роль Автора передана: Петров П.П.",
    ];
    assert_eq!(lines.len(), expected.len(), "{lines:?}");
    for (i, (kind, text)) in lines.iter().enumerate() {
        assert_eq!(kind, "system", "строка {i}");
        assert_eq!(text, expected[i], "строка {i}");
        assert_no_old_role_word("системная строка", text);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_room_no_old_role_word_in_any_response() {
    let w = world().await;
    let (_, room) = create(&w, "Комната", &[w.b]).await;
    let conv = room["id"].as_i64().unwrap();
    assert_no_old_role_word("im_room_create", &room.to_string());
    let (_, members) = post(
        &w.ctx,
        "im_members_list",
        &w.ck_a,
        json!({ "conversationId": conv }),
    )
    .await;
    assert_no_old_role_word("im_members_list", &members.to_string());
    let (_, list) = post(&w.ctx, "im_list", &w.ck_a, json!({})).await;
    assert_no_old_role_word("im_list", &list.to_string());
    let (_, sync) = post(&w.ctx, "im_sync", &w.ck_a, json!({ "cursors": [] })).await;
    assert_no_old_role_word("im_sync", &sync.to_string());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_room_member_limits() {
    let w = world().await;
    // Потолок одной операции — 200: 201 запрещено, 200 допустимо.
    let mut ids = Vec::new();
    for i in 0..200 {
        ids.push(
            seed_user(
                &w.ctx,
                &format!("rm_m{i}"),
                &format!("Участник {i}"),
                "employee",
            )
            .await,
        );
    }
    let mut over = ids.clone();
    over.push(w.b);
    let (st, body) = create(&w, "Слишком много", &over).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert!(body["code"].is_string(), "{body}");

    let (st, room) = create(&w, "Ровно потолок", &ids).await;
    assert_eq!(st, StatusCode::OK, "{room}");
    let conv = room["id"].as_i64().unwrap();
    // Общего лимита состава нет (D-14): сверх 200 доходим добавлением отдельной операцией.
    let (st, body) = post(
        &w.ctx,
        "im_members_add",
        &w.ck_a,
        json!({ "conversationId": conv, "userIds": [w.b, w.c, w.d] }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let (st, members) = post(
        &w.ctx,
        "im_members_list",
        &w.ck_a,
        json!({ "conversationId": conv }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(members.as_array().unwrap().len(), 204, "автор + 200 + 3");

    // Добавление 201 за раз — 400 и ничего не меняется.
    let (st, room2) = create(&w, "Пустая", &[]).await;
    assert_eq!(st, StatusCode::OK);
    let conv2 = room2["id"].as_i64().unwrap();
    let before = last_seq(&w.ctx, conv2).await;
    let mut too_many = ids.clone();
    too_many.push(w.b);
    let (st, body) = post(
        &w.ctx,
        "im_members_add",
        &w.ck_a,
        json!({ "conversationId": conv2, "userIds": too_many }),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(last_seq(&w.ctx, conv2).await, before);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_room_150_members_is_fine() {
    let w = world().await;
    let mut ids = Vec::new();
    for i in 0..150 {
        ids.push(
            seed_user(
                &w.ctx,
                &format!("rm_k{i}"),
                &format!("Сотрудник {i}"),
                "employee",
            )
            .await,
        );
    }
    let (st, room) = create(&w, "Вся организация", &ids).await;
    assert_eq!(st, StatusCode::OK, "{room}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_room_only_author_manages_membership() {
    let w = world().await;
    let (_, room) = create(&w, "Закупки", &[w.b]).await;
    let conv = room["id"].as_i64().unwrap();
    let before = last_seq(&w.ctx, conv).await;

    // Рядовой участник.
    let (st, body) = post(
        &w.ctx,
        "im_members_add",
        &w.ck_b,
        json!({ "conversationId": conv, "userIds": [w.c] }),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{body}");
    let (st, body) = post(
        &w.ctx,
        "im_member_remove",
        &w.ck_b,
        json!({ "conversationId": conv, "userId": w.a }),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{body}");
    // Чужой не знает о комнате вовсе.
    let (st, body) = post(
        &w.ctx,
        "im_members_add",
        &w.ck_d,
        json!({ "conversationId": conv, "userIds": [w.c] }),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(
        last_seq(&w.ctx, conv).await,
        before,
        "отказы не пишут строк"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_room_excluded_cannot_return_themselves() {
    let w = world().await;
    let (_, room) = create(&w, "Закупки", &[w.b]).await;
    let conv = room["id"].as_i64().unwrap();
    let (st, _) = post(
        &w.ctx,
        "im_member_remove",
        &w.ck_a,
        json!({ "conversationId": conv, "userId": w.b }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, body) = post(
        &w.ctx,
        "im_members_add",
        &w.ck_b,
        json!({ "conversationId": conv, "userIds": [w.b] }),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{body}");
    let (st, body) = post(
        &w.ctx,
        "im_members_add",
        &w.ck_b,
        json!({ "conversationId": conv, "userIds": [w.c] }),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::FORBIDDEN,
        "вышедший не управляет составом: {body}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_room_returned_member_sees_full_history_and_no_unread() {
    let w = world().await;
    let (_, room) = create(&w, "Закупки", &[w.b, w.c]).await;
    let conv = room["id"].as_i64().unwrap();
    let a = ident(w.a, Role::Employee);
    w.ctx
        .im
        .send(&a, conv, "h1", "до исключения")
        .await
        .unwrap();
    let (st, _) = post(
        &w.ctx,
        "im_member_remove",
        &w.ck_a,
        json!({ "conversationId": conv, "userId": w.c }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    w.ctx
        .im
        .send(&a, conv, "h2", "пока вас не было")
        .await
        .unwrap();
    let (st, body) = post(
        &w.ctx,
        "im_members_add",
        &w.ck_a,
        json!({ "conversationId": conv, "userIds": [w.c] }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");

    let (st, sync) = post(&w.ctx, "im_sync", &w.ck_c, json!({ "cursors": [] })).await;
    assert_eq!(st, StatusCode::OK, "{sync}");
    let item = sync["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["conversation"]["id"] == json!(conv))
        .expect("комната в sync вернувшегося");
    let texts: Vec<&str> = item["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["bodyText"].as_str().unwrap())
        .collect();
    assert!(texts.contains(&"до исключения"), "{texts:?}");
    assert!(
        texts.contains(&"пока вас не было"),
        "вернувшийся видит всю историю, включая время отсутствия: {texts:?}"
    );
    let conversation = &item["conversation"];
    assert_eq!(conversation["readOnly"], json!(false), "{conversation}");
    assert_eq!(conversation["leftSeq"], Value::Null, "{conversation}");
    assert_eq!(
        conversation["lastReadSeq"], conversation["lastSeq"],
        "непрочитанных до возврата нет: {conversation}"
    );
    assert_eq!(
        conversation["myRole"],
        json!("member"),
        "вернувшийся — рядовой участник"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_room_dialog_is_not_a_room_for_membership_ops() {
    let w = world().await;
    let (_, dialog) = post(
        &w.ctx,
        "im_open_dialog",
        &w.ck_a,
        json!({ "peerUserId": w.b }),
    )
    .await;
    let conv = dialog["id"].as_i64().unwrap();
    let (st, body) = post(
        &w.ctx,
        "im_members_add",
        &w.ck_a,
        json!({ "conversationId": conv, "userIds": [w.c] }),
    )
    .await;
    assert!(
        st == StatusCode::BAD_REQUEST || st == StatusCode::FORBIDDEN,
        "в диалог людей не добавляют: {st} {body}"
    );
    let (st, body) = post(
        &w.ctx,
        "im_leave",
        &w.ck_a,
        json!({ "conversationId": conv }),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_room_add_to_archived_is_forbidden() {
    let w = world().await;
    let (_, room) = create(&w, "Одноразовая", &[]).await;
    let conv = room["id"].as_i64().unwrap();
    let (st, left) = post(
        &w.ctx,
        "im_leave",
        &w.ck_a,
        json!({ "conversationId": conv }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{left}");
    assert_eq!(left["archived"], json!(true), "{left}");
    let (st, body) = post(
        &w.ctx,
        "im_members_add",
        &w.ck_a,
        json!({ "conversationId": conv, "userIds": [w.b] }),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{body}");
}
