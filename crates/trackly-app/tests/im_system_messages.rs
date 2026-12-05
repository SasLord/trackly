//! Системные строки комнаты (Phase 47-10; CHT-05; D-06, Pitfall 2): тексты
//! пришпилены ЛИТЕРАЛАМИ (не через `system_text`, иначе тест круговой), порядок,
//! рост seq, доставка через im_sync и сигнал im_changed. Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_app::dto::auth::UserPatch;
use trackly_app::services::im_hub::ImSignal;
use trackly_core::auth::{Identity, Role};

mod im_support;
use im_support::http::post;
use im_support::{
    build_ctx, cookie, drain, ident, last_seq, seed_room, seed_user, system_messages,
};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    a: i64,
    b: i64,
    c: i64,
    ck_a: String,
    ck_b: String,
    ck_c: String,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "sm_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "sm_b", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "sm_c", "Сидорова А.В.", "employee").await;
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ck_b: cookie(&ctx, b, Role::Employee).await,
        ck_c: cookie(&ctx, c, Role::Employee).await,
        ctx,
        _dir: dir,
        a,
        b,
        c,
    }
}

async fn ok(w: &World, ck: &str, name: &str, body: Value) -> Value {
    let (st, r) = post(&w.ctx, name, ck, body).await;
    assert_eq!(st, StatusCode::OK, "{name}: {r}");
    r
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_system_chain_matches_d06_literals_in_order() {
    let w = world().await;
    let room = ok(
        &w,
        &w.ck_a,
        "im_room_create",
        json!({ "title": "Отдел снабжения", "memberUserIds": [w.b] }),
    )
    .await;
    let conv = room["id"].as_i64().unwrap();
    ok(
        &w,
        &w.ck_a,
        "im_members_add",
        json!({ "conversationId": conv, "userIds": [w.c] }),
    )
    .await;
    ok(
        &w,
        &w.ck_a,
        "im_member_remove",
        json!({ "conversationId": conv, "userId": w.c }),
    )
    .await;
    ok(
        &w,
        &w.ck_a,
        "im_members_add",
        json!({ "conversationId": conv, "userIds": [w.c] }),
    )
    .await;
    ok(&w, &w.ck_c, "im_leave", json!({ "conversationId": conv })).await;
    ok(
        &w,
        &w.ck_a,
        "im_transfer_author",
        json!({ "conversationId": conv, "userId": w.b }),
    )
    .await;
    ok(&w, &w.ck_b, "im_leave", json!({ "conversationId": conv })).await;
    ok(&w, &w.ck_a, "im_leave", json!({ "conversationId": conv })).await;

    let expected = [
        "Комната «Отдел снабжения» создана · Автор: Иванов И.И.",
        "В комнату добавлен участник: Петров П.П.",
        "В комнату добавлен участник: Сидорова А.В.",
        "Из комнаты исключён участник: Сидорова А.В.",
        "В комнату добавлен участник: Сидорова А.В.",
        "Комнату покинул участник: Сидорова А.В.",
        "Роль Автора передана: Петров П.П.",
        "Комнату покинул участник: Петров П.П.",
        "Новый Автор: Иванов И.И.",
        "Комнату покинул участник: Иванов И.И.",
        "Комната перенесена в архив",
    ];
    let lines = system_messages(&w.ctx, conv).await;
    assert_eq!(lines.len(), expected.len(), "{lines:?}");
    for (i, (kind, text)) in lines.iter().enumerate() {
        assert_eq!(kind, "system", "строка {i}");
        assert_eq!(text, expected[i], "строка {i}");
    }
    assert_eq!(
        last_seq(&w.ctx, conv).await,
        expected.len() as i64,
        "каждая строка растит seq на 1"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_system_rows_have_no_author_and_are_not_own() {
    let w = world().await;
    let room = ok(
        &w,
        &w.ck_a,
        "im_room_create",
        json!({ "title": "Закупки", "memberUserIds": [w.b] }),
    )
    .await;
    let conv = room["id"].as_i64().unwrap();
    let sync = ok(&w, &w.ck_a, "im_sync", json!({ "cursors": [] })).await;
    let item = &sync["conversations"][0];
    let msgs = item["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 2, "{item}");
    for m in msgs {
        assert_eq!(m["kind"], json!("system"), "{m}");
        assert_eq!(m["authorUserId"], Value::Null, "{m}");
        assert_eq!(m["clientMsgId"], Value::Null, "{m}");
        assert_eq!(m["isOwn"], json!(false), "{m}");
        assert_eq!(m["conversationId"], json!(conv));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_system_excluded_sees_own_exclusion_line_but_nothing_after() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Закупки", &[w.b, w.c]).await;
    ok(
        &w,
        &w.ck_a,
        "im_member_remove",
        json!({ "conversationId": conv, "userId": w.c }),
    )
    .await;
    let removed_seq = last_seq(&w.ctx, conv).await;
    w.ctx
        .im
        .send(&ident(w.a, Role::Employee), conv, "p1", "после исключения")
        .await
        .unwrap();

    let sync = ok(&w, &w.ck_c, "im_sync", json!({ "cursors": [] })).await;
    let item = &sync["conversations"][0];
    assert_eq!(
        item["conversation"]["leftSeq"],
        json!(removed_seq),
        "{item}"
    );
    assert_eq!(item["conversation"]["readOnly"], json!(true));
    let texts: Vec<&str> = item["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["bodyText"].as_str().unwrap())
        .collect();
    assert_eq!(
        texts.last().copied(),
        Some("Из комнаты исключён участник: Сидорова А.В."),
        "{texts:?}"
    );
    assert!(!texts.contains(&"после исключения"), "{texts:?}");
    let max_seq = item["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["seq"].as_i64().unwrap())
        .max()
        .unwrap();
    assert_eq!(max_seq, removed_seq, "окно закрыто на строке исключения");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_system_membership_change_grows_seq_syncs_and_signals_remaining_members() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Закупки", &[w.b, w.c]).await;
    let mut rx_a = w.ctx.im_hub.subscribe(w.a);
    let mut rx_b = w.ctx.im_hub.subscribe(w.b);
    let mut rx_c = w.ctx.im_hub.subscribe(w.c);
    let before = last_seq(&w.ctx, conv).await;

    ok(
        &w,
        &w.ck_a,
        "im_member_remove",
        json!({ "conversationId": conv, "userId": w.c }),
    )
    .await;
    let after = last_seq(&w.ctx, conv).await;
    assert_eq!(after, before + 1, "изменение состава растит last_seq");

    let expect = ImSignal::Changed {
        conversation_id: conv,
        rev: after,
    };
    assert_eq!(drain(&mut rx_a), vec![expect.clone()], "Автору");
    assert_eq!(drain(&mut rx_b), vec![expect], "оставшемуся участнику");
    assert!(drain(&mut rx_c).is_empty(), "исключённому сигнал не шлётся");

    // Pitfall 2: оставшийся участник добирает строку по sync с курсором before.
    let sync = ok(
        &w,
        &w.ck_b,
        "im_sync",
        json!({ "cursors": [{ "conversationId": conv, "rev": before }] }),
    )
    .await;
    let msgs = sync["conversations"][0]["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 1, "{sync}");
    assert_eq!(
        msgs[0]["bodyText"],
        json!("Из комнаты исключён участник: Сидорова А.В.")
    );
    assert_eq!(msgs[0]["seq"], json!(after));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_system_disabled_member_line_and_signal() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Закупки", &[w.b, w.c]).await;
    let mut rx_a = w.ctx.im_hub.subscribe(w.a);
    let v = w.ctx.auth.get_user_by_id(w.c).await.unwrap().version;
    let admin = Identity {
        user_id: None,
        role: Role::Admin,
    };
    w.ctx
        .auth
        .update_user(
            w.c,
            v,
            UserPatch {
                full_name: None,
                role: None,
                email: None,
                is_active: Some(false),
                password: None,
            },
            &admin,
        )
        .await
        .expect("disable");
    let lines = system_messages(&w.ctx, conv).await;
    assert_eq!(
        lines.last().map(|(_, t)| t.as_str()),
        Some("Участник отключён: Сидорова А.В."),
        "{lines:?}"
    );
    let signals = drain(&mut rx_a);
    assert!(
        signals.contains(&ImSignal::Changed {
            conversation_id: conv,
            rev: last_seq(&w.ctx, conv).await,
        }),
        "{signals:?}"
    );
}
