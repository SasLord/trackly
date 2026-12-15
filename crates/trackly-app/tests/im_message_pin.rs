//! Закрепление сообщения im_message_pin (Фаза 50-10, MOP-07, D-09, D-11, D-15..D-17, D-32).
//! Имена вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::http::post;
use im_support::{
    add_member, build_ctx, cookie, create_conversation, last_seq, seed_room, seed_user,
    system_messages,
};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    ck_i: String,
    ck_p: String,
    ck_a: String,
    ivanov: i64,
    petrov: i64,
    conv: i64,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let ivanov = seed_user(&ctx, "mp_ivanov", "Иванов И.И.", "employee").await;
    let petrov = seed_user(&ctx, "mp_petrov", "Петров П.П.", "employee").await;
    let sidorov = seed_user(&ctx, "mp_sidorov", "Сидоров С.С.", "admin").await;
    let conv = seed_room(&ctx, ivanov, "Общая", &[petrov]).await;
    add_member(&ctx, conv, sidorov).await.unwrap();
    World {
        ck_i: cookie(&ctx, ivanov, Role::Employee).await,
        ck_p: cookie(&ctx, petrov, Role::Employee).await,
        ck_a: cookie(&ctx, sidorov, Role::Admin).await,
        ctx,
        _dir: dir,
        ivanov,
        petrov,
        conv,
    }
}

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

async fn send_to(w: &World, conv: i64, ck: &str, cid: &str, text: &str) -> i64 {
    let (st, r) = post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": conv, "clientMsgId": cid, "text": text }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["message"]["id"].as_i64().unwrap()
}

async fn send(w: &World, ck: &str, cid: &str, text: &str) -> i64 {
    send_to(w, w.conv, ck, cid, text).await
}

async fn pin_in(w: &World, conv: i64, ck: &str, mid: Option<i64>) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_message_pin",
        ck,
        json!({ "conversationId": conv, "messageId": mid }),
    )
    .await
}

async fn pin(w: &World, ck: &str, mid: Option<i64>) -> (StatusCode, Value) {
    pin_in(w, w.conv, ck, mid).await
}

async fn exec(w: &World, sql: &'static str, params: Vec<i64>) {
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(sql, rusqlite::params_from_iter(params))
                .map_err(map_rusqlite)
        })
        .await
        .expect("exec");
}

async fn plate(w: &World, ck: &str, conv: i64) -> Value {
    let (st, list) = post(&w.ctx, "im_list", ck, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{list}");
    list["conversations"]
        .as_array()
        .and_then(|a| a.iter().find(|c| c["id"] == json!(conv)))
        .cloned()
        .expect("беседа в списке")["pinnedMessage"]
        .clone()
}

fn pinned_lines(rows: &[(String, String)]) -> usize {
    rows.iter()
        .filter(|(k, t)| k == "system" && t.starts_with("Закреплено сообщение"))
        .count()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_pin_room_rights_creator_admin_member() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_p, "p-0001", "важное").await;
        let (st, _) = pin(&w, &w.ck_p, Some(mid)).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "обычный участник комнаты");
        let (st, _) = pin(&w, &w.ck_p, None).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "и открепить нельзя");
        let (st, r) = pin(&w, &w.ck_i, Some(mid)).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["id"], json!(mid));
        let (st, r) = pin(&w, &w.ck_a, None).await;
        assert_eq!(st, StatusCode::OK, "админ-участник открепляет: {r}");
        let (st, r) = pin(&w, &w.ck_a, Some(mid)).await;
        assert_eq!(st, StatusCode::OK, "админ-участник закрепляет: {r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_pin_admin_not_member_is_not_found() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "p-0002", "текст").await;
        let other = seed_user(&w.ctx, "mp_boss", "Громов Г.Г.", "admin").await;
        let ck = cookie(&w.ctx, other, Role::Admin).await;
        let (st, _) = pin(&w, &ck, Some(mid)).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_pin_dialog_both_participants_can_pin() {
    timed!(async {
        let w = world().await;
        let dlg = create_conversation(&w.ctx, w.ivanov, "dialog", None, &[w.petrov])
            .await
            .unwrap();
        let m1 = send_to(&w, dlg, &w.ck_i, "d-0001", "из диалога").await;
        let (st, r) = pin_in(&w, dlg, &w.ck_p, Some(m1)).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let m2 = send_to(&w, dlg, &w.ck_p, "d-0002", "второе").await;
        let (st, r) = pin_in(&w, dlg, &w.ck_i, Some(m2)).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(plate(&w, &w.ck_p, dlg).await["id"], json!(m2));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_pin_replaces_previous_one() {
    timed!(async {
        let w = world().await;
        let m1 = send(&w, &w.ck_i, "p-0003", "первое").await;
        let m2 = send(&w, &w.ck_i, "p-0004", "второе").await;
        pin(&w, &w.ck_i, Some(m1)).await;
        let (st, r) = pin(&w, &w.ck_i, Some(m2)).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let p = plate(&w, &w.ck_p, w.conv).await;
        assert_eq!(p["id"], json!(m2), "{p}");
        assert_eq!(p["preview"], json!("второе"));
        assert_eq!(p["authorFullName"], json!("Иванов И.И."));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_pin_repeat_is_idempotent_without_second_system_line() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "p-0005", "текст").await;
        pin(&w, &w.ck_i, Some(mid)).await;
        let seq = last_seq(&w.ctx, w.conv).await;
        let (st, r) = pin(&w, &w.ck_i, Some(mid)).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(last_seq(&w.ctx, w.conv).await, seq, "seq не растёт");
        let rows = system_messages(&w.ctx, w.conv).await;
        assert_eq!(pinned_lines(&rows), 1, "{rows:?}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_pin_system_line_names_the_pinner() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "p-0006", "текст").await;
        pin(&w, &w.ck_a, Some(mid)).await;
        let rows = system_messages(&w.ctx, w.conv).await;
        assert!(
            rows.iter()
                .any(|(k, t)| k == "system" && t == "Закреплено сообщение: Сидоров С.С."),
            "{rows:?}"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_pin_unpin_bumps_seq_without_line_and_sync_delivers_summary() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "p-0007", "текст").await;
        pin(&w, &w.ck_i, Some(mid)).await;
        let seq = last_seq(&w.ctx, w.conv).await;
        let lines = pinned_lines(&system_messages(&w.ctx, w.conv).await);
        let (st, r) = pin(&w, &w.ck_i, None).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(r.is_null(), "{r}");
        assert!(last_seq(&w.ctx, w.conv).await > seq, "last_seq вырос");
        assert_eq!(pinned_lines(&system_messages(&w.ctx, w.conv).await), lines);
        let (st, sync) = post(
            &w.ctx,
            "im_sync",
            &w.ck_p,
            json!({ "cursors": [{ "conversationId": w.conv, "rev": seq }] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{sync}");
        let c = &sync["conversations"][0]["conversation"];
        assert_eq!(c["id"], json!(w.conv), "{sync}");
        assert!(c["pinnedMessage"].is_null(), "{c}");
        assert_eq!(
            c["lastSeq"].as_i64().unwrap(),
            last_seq(&w.ctx, w.conv).await
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_pin_delete_of_pinned_clears_pin() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "p-0008", "текст").await;
        pin(&w, &w.ck_i, Some(mid)).await;
        assert!(!plate(&w, &w.ck_p, w.conv).await.is_null());
        let (st, r) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": mid }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(plate(&w, &w.ck_p, w.conv).await.is_null());
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_pin_edit_shows_new_text_in_plate() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "p-0009", "старый текст").await;
        pin(&w, &w.ck_i, Some(mid)).await;
        let (st, r) = post(
            &w.ctx,
            "im_edit",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": mid, "text": "новый текст" }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let p = plate(&w, &w.ck_p, w.conv).await;
        assert_eq!(p["preview"], json!("новый текст"), "{p}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_pin_hidden_from_member_who_joined_after_message() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "p-0010", "до вступления").await;
        pin(&w, &w.ck_i, Some(mid)).await;
        assert!(!plate(&w, &w.ck_p, w.conv).await.is_null(), "контроль");
        exec(
            &w,
            "UPDATE im_members SET visible_from_seq = \
             (SELECT seq FROM im_messages WHERE id = ?3) + 1 \
             WHERE conversation_id = ?1 AND user_id = ?2",
            vec![w.conv, w.petrov, mid],
        )
        .await;
        assert!(
            plate(&w, &w.ck_p, w.conv).await.is_null(),
            "вне окна плашки нет"
        );
        assert!(!plate(&w, &w.ck_i, w.conv).await.is_null());
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_pin_hidden_from_member_who_left_before_message() {
    timed!(async {
        let w = world().await;
        let _ = send(&w, &w.ck_i, "p-0011", "пока был").await;
        let (st, r) = post(
            &w.ctx,
            "im_leave",
            &w.ck_p,
            json!({ "conversationId": w.conv }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let after = send(&w, &w.ck_i, "p-0012", "после ухода").await;
        pin(&w, &w.ck_i, Some(after)).await;
        assert!(plate(&w, &w.ck_p, w.conv).await.is_null());
        assert!(!plate(&w, &w.ck_i, w.conv).await.is_null(), "контроль");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_pin_rejected_in_read_only_conversation() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "p-0013", "текст").await;
        exec(
            &w,
            "UPDATE im_conversations SET archived_at_utc = 1 WHERE id = ?1",
            vec![w.conv],
        )
        .await;
        let (st, _) = pin(&w, &w.ck_i, Some(mid)).await;
        assert_eq!(st, StatusCode::FORBIDDEN);
        let (st, _) = pin(&w, &w.ck_i, None).await;
        assert_eq!(st, StatusCode::FORBIDDEN);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_pin_rejects_deleted_system_and_foreign_messages() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "p-0014", "будет удалено").await;
        let (st, _) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": mid }),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let (st, _) = pin(&w, &w.ck_i, Some(mid)).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "удалённое");

        let sys: i64 = w
            .ctx
            .writer
            .execute({
                let conv = w.conv;
                move |conn| {
                    conn.query_row(
                        "SELECT id FROM im_messages WHERE conversation_id = ?1 \
                         AND kind = 'system' LIMIT 1",
                        [conv],
                        |r| r.get(0),
                    )
                    .map_err(map_rusqlite)
                }
            })
            .await
            .unwrap();
        let (st, _) = pin(&w, &w.ck_i, Some(sys)).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "системное");

        let other = seed_room(&w.ctx, w.petrov, "Чужая", &[]).await;
        let foreign = send_to(&w, other, &w.ck_p, "p-0015", "чужое").await;
        let (st, _) = pin(&w, &w.ck_i, Some(foreign)).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "сообщение другой беседы");
        assert!(plate(&w, &w.ck_i, w.conv).await.is_null());
    })
}
