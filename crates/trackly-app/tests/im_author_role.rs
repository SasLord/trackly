//! Роль «Автор» по маршрутам (Phase 47-10; CHT-04; D-02, D-04, D-05): автопередача
//! самому давнему, ручная передача, один Автор на комнату, архив после ухода
//! последнего. Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::http::{post, set_joined};
use im_support::{build_ctx, cookie, seed_room, seed_user};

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
    let a = seed_user(&ctx, "ar_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "ar_b", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "ar_c", "Сидорова А.В.", "employee").await;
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

/// (роль, действующий ли) каждого участника комнаты из БД.
async fn roles(ctx: &AppCtx, conv: i64) -> Vec<(i64, String, bool)> {
    ctx.writer
        .execute(move |conn| {
            let mut st = conn
                .prepare(
                    "SELECT user_id, role, left_at_utc IS NULL FROM im_members \
                     WHERE conversation_id = ?1 ORDER BY user_id",
                )
                .map_err(map_rusqlite)?;
            let rows = st
                .query_map([conv], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(map_rusqlite)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
        })
        .await
        .unwrap()
}

/// Инвариант: у комнаты с действующими участниками ровно один действующий Автор.
async fn assert_one_author(ctx: &AppCtx, conv: i64, ctxmsg: &str) -> Option<i64> {
    let rs = roles(ctx, conv).await;
    let active = rs.iter().filter(|(_, _, act)| *act).count();
    let authors: Vec<i64> = rs
        .iter()
        .filter(|(_, role, act)| role == "creator" && *act)
        .map(|(u, _, _)| *u)
        .collect();
    if active > 0 {
        assert_eq!(authors.len(), 1, "{ctxmsg}: {rs:?}");
    } else {
        assert!(authors.is_empty(), "{ctxmsg}: {rs:?}");
    }
    authors.first().copied()
}

async fn call(w: &World, ck: &str, name: &str, body: Value) -> (StatusCode, Value) {
    post(&w.ctx, name, ck, body).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_author_leaving_passes_role_to_longest_member() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Закупки", &[w.b, w.c]).await;
    set_joined(&w.ctx, conv, w.b, 2_000).await;
    set_joined(&w.ctx, conv, w.c, 1_000).await;
    let (st, left) = call(&w, &w.ck_a, "im_leave", json!({ "conversationId": conv })).await;
    assert_eq!(st, StatusCode::OK, "{left}");
    assert_eq!(left["readOnly"], json!(true));
    assert_eq!(
        assert_one_author(&w.ctx, conv, "после выхода Автора").await,
        Some(w.c),
        "роль у самого давнего"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_author_tie_goes_to_smaller_user_id() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Закупки", &[w.c, w.b]).await;
    set_joined(&w.ctx, conv, w.b, 1_000).await;
    set_joined(&w.ctx, conv, w.c, 1_000).await;
    let (st, _) = call(&w, &w.ck_a, "im_leave", json!({ "conversationId": conv })).await;
    assert_eq!(st, StatusCode::OK);
    assert!(w.b < w.c);
    assert_eq!(
        assert_one_author(&w.ctx, conv, "ничья").await,
        Some(w.b),
        "при равенстве — меньший user_id"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_author_returned_member_counts_as_newcomer() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Закупки", &[w.b, w.c]).await;
    set_joined(&w.ctx, conv, w.b, 500).await;
    set_joined(&w.ctx, conv, w.c, 1_000).await;
    // B (меньший id и самый давний по записи) исключён и возвращён: теперь он новичок.
    let (st, body) = call(
        &w,
        &w.ck_a,
        "im_member_remove",
        json!({ "conversationId": conv, "userId": w.b }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let (st, body) = call(
        &w,
        &w.ck_a,
        "im_members_add",
        json!({ "conversationId": conv, "userIds": [w.b] }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let (st, _) = call(&w, &w.ck_a, "im_leave", json!({ "conversationId": conv })).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        assert_one_author(&w.ctx, conv, "после возврата").await,
        Some(w.c),
        "вернувшийся не обгоняет тех, кто остался"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_author_manual_transfer_keeps_former_author_as_member() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Закупки", &[w.b, w.c]).await;
    let (st, body) = call(
        &w,
        &w.ck_a,
        "im_transfer_author",
        json!({ "conversationId": conv, "userId": w.b }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["myRole"], json!("member"), "бывший Автор — участник");
    assert_eq!(body["readOnly"], json!(false), "и остаётся в комнате");
    assert_eq!(
        assert_one_author(&w.ctx, conv, "после передачи").await,
        Some(w.b)
    );
    let rs = roles(&w.ctx, conv).await;
    assert!(
        rs.iter()
            .any(|(u, r, act)| *u == w.a && r == "member" && *act),
        "{rs:?}"
    );
    // Новый Автор управляет составом, прежний уже нет.
    let (st, _) = call(
        &w,
        &w.ck_a,
        "im_member_remove",
        json!({ "conversationId": conv, "userId": w.c }),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, _) = call(
        &w,
        &w.ck_b,
        "im_member_remove",
        json!({ "conversationId": conv, "userId": w.c }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_one_author(&w.ctx, conv, "после исключения").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_author_transfer_rejects_bad_targets_and_non_author() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Закупки", &[w.b, w.c]).await;
    // Самому себе.
    let (st, body) = call(
        &w,
        &w.ck_a,
        "im_transfer_author",
        json!({ "conversationId": conv, "userId": w.a }),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    // Не Автор.
    let (st, body) = call(
        &w,
        &w.ck_b,
        "im_transfer_author",
        json!({ "conversationId": conv, "userId": w.c }),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{body}");
    // Вышедшему.
    let (st, _) = call(&w, &w.ck_c, "im_leave", json!({ "conversationId": conv })).await;
    assert_eq!(st, StatusCode::OK);
    let (st, body) = call(
        &w,
        &w.ck_a,
        "im_transfer_author",
        json!({ "conversationId": conv, "userId": w.c }),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{body}");
    // Отключённому (пока ещё числящемуся участником).
    let b = w.b;
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute("UPDATE users SET is_active = 0 WHERE id = ?1", [b])
                .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
    let (st, body) = call(
        &w,
        &w.ck_a,
        "im_transfer_author",
        json!({ "conversationId": conv, "userId": w.b }),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(
        assert_one_author(&w.ctx, conv, "после отказов").await,
        Some(w.a),
        "отказы не меняют Автора"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_author_last_member_leaving_archives_room() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Закупки", &[w.b]).await;
    let (st, _) = call(&w, &w.ck_b, "im_leave", json!({ "conversationId": conv })).await;
    assert_eq!(st, StatusCode::OK);
    let (_, list) = call(&w, &w.ck_a, "im_list", json!({})).await;
    assert_eq!(list["conversations"][0]["archived"], json!(false), "{list}");

    let (st, left) = call(&w, &w.ck_a, "im_leave", json!({ "conversationId": conv })).await;
    assert_eq!(st, StatusCode::OK, "{left}");
    assert_eq!(left["archived"], json!(true), "{left}");
    assert_one_author(&w.ctx, conv, "архив").await;

    // Оба вышедших видят «только чтение» с причиной left (приоритет над archived).
    for ck in [&w.ck_a, &w.ck_b] {
        let (_, list) = call(&w, ck, "im_list", json!({})).await;
        let item = &list["conversations"][0];
        assert_eq!(item["archived"], json!(true), "{item}");
        assert_eq!(item["readOnly"], json!(true), "{item}");
        assert_eq!(item["readOnlyReason"], json!("left"), "{item}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_author_members_list_shows_roles_of_active_only() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Закупки", &[w.b, w.c]).await;
    let (st, _) = call(&w, &w.ck_c, "im_leave", json!({ "conversationId": conv })).await;
    assert_eq!(st, StatusCode::OK);
    let (st, members) = call(
        &w,
        &w.ck_b,
        "im_members_list",
        json!({ "conversationId": conv }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{members}");
    let arr = members.as_array().unwrap();
    assert_eq!(arr.len(), 2, "{members}");
    let role_of = |id: i64| {
        arr.iter()
            .find(|m| m["userId"] == json!(id))
            .map(|m| m["role"].clone())
    };
    assert_eq!(role_of(w.a), Some(json!("creator")));
    assert_eq!(role_of(w.b), Some(json!("member")));
    assert_eq!(role_of(w.c), None, "вышедший не в списке");
    // Вышедшему список состава недоступен.
    let (st, body) = call(
        &w,
        &w.ck_c,
        "im_members_list",
        json!({ "conversationId": conv }),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{body}");
    // myRole в im_list.
    let (_, list) = call(&w, &w.ck_a, "im_list", json!({})).await;
    assert_eq!(list["conversations"][0]["myRole"], json!("creator"));
    let (_, list) = call(&w, &w.ck_b, "im_list", json!({})).await;
    assert_eq!(list["conversations"][0]["myRole"], json!("member"));
}
