//! Реакции im_react (Фаза 50-08, MOP-03, D-11, D-12, D-14). Имена вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, ident, seed_room, seed_user};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    ck_i: String,
    ck_p: String,
    petrov: i64,
    conv: i64,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let ivanov = seed_user(&ctx, "sr_ivanov", "Иванов И.И.", "employee").await;
    let petrov = seed_user(&ctx, "sr_petrov", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, ivanov, "Общая", &[petrov]).await;
    World {
        ck_i: cookie(&ctx, ivanov, Role::Employee).await,
        ck_p: cookie(&ctx, petrov, Role::Employee).await,
        ctx,
        _dir: dir,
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

async fn send(w: &World, ck: &str, cid: &str, text: &str) -> i64 {
    let (st, r) = post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": w.conv, "clientMsgId": cid, "text": text }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["message"]["id"].as_i64().unwrap()
}

async fn react(w: &World, ck: &str, mid: i64, emoji: &str, present: bool) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_react",
        ck,
        json!({ "conversationId": w.conv, "messageId": mid, "emoji": emoji, "present": present }),
    )
    .await
}

async fn sql_one(w: &World, sql: &'static str, id: i64) -> i64 {
    w.ctx
        .writer
        .execute(move |conn| {
            conn.query_row(sql, [id], |r| r.get(0))
                .map_err(map_rusqlite)
        })
        .await
        .expect("sql")
}

async fn exec(w: &World, sql: &'static str, id: i64) {
    w.ctx
        .writer
        .execute(move |conn| conn.execute(sql, [id]).map_err(map_rusqlite))
        .await
        .expect("exec");
}

fn emojis(dto: &Value) -> Vec<(String, i64, bool)> {
    dto["reactions"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|r| {
            (
                r["emoji"].as_str().unwrap().to_string(),
                r["count"].as_i64().unwrap(),
                r["mine"].as_bool().unwrap(),
            )
        })
        .collect()
}

async fn history_msg(w: &World, ck: &str, mid: i64) -> Value {
    let (st, r) = post(
        &w.ctx,
        "im_history",
        ck,
        json!({ "conversationId": w.conv, "limit": 200 }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"].as_i64() == Some(mid))
        .cloned()
        .expect("сообщение в истории")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_react_set_is_idempotent_and_does_not_bump_rev_on_repeat() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "r-0001", "привет").await;
        let (st, r) = react(&w, &w.ck_p, mid, "👍", true).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(emojis(&r), vec![("👍".to_string(), 1, true)]);
        let rev1 = r["rev"].as_i64().unwrap();
        assert!(rev1 > r["seq"].as_i64().unwrap() - 1);
        let snaps = sql_one(
            &w,
            "SELECT COUNT(*) FROM im_message_revisions WHERE message_id = ?1",
            mid,
        )
        .await;
        let (st, r2) = react(&w, &w.ck_p, mid, "👍", true).await;
        assert_eq!(st, StatusCode::OK, "{r2}");
        assert_eq!(r2["rev"].as_i64().unwrap(), rev1, "повтор не бампит rev");
        assert_eq!(emojis(&r2), vec![("👍".to_string(), 1, true)]);
        assert_eq!(
            sql_one(
                &w,
                "SELECT COUNT(*) FROM im_message_revisions WHERE message_id = ?1",
                mid
            )
            .await,
            snaps,
            "повтор не делает снимок"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_react_fourth_reaction_silently_removes_the_oldest() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "r-0002", "привет").await;
        let mut last_rev = 0;
        for e in ["👍", "🎉", "❤️", "😂"] {
            let (st, r) = react(&w, &w.ck_p, mid, e, true).await;
            assert_eq!(st, StatusCode::OK, "{r}");
            let rev = r["rev"].as_i64().unwrap();
            assert!(rev > last_rev, "каждое изменение бампит rev");
            last_rev = rev;
        }
        let m = history_msg(&w, &w.ck_p, mid).await;
        let got: Vec<String> = emojis(&m).into_iter().map(|(e, _, _)| e).collect();
        assert_eq!(got, vec!["🎉", "❤️", "😂"], "самая старая снята");
        // Снимок у каждого из четырёх изменений (ключ - прежний rev, поэтому не меньше 4 разных).
        assert!(
            sql_one(
                &w,
                "SELECT COUNT(*) FROM im_message_revisions WHERE message_id = ?1",
                mid
            )
            .await
                >= 4
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_react_parallel_reactions_never_exceed_limit() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "r-0003", "привет").await;
        let (a, b, c, d, e) = tokio::join!(
            react(&w, &w.ck_p, mid, "👍", true),
            react(&w, &w.ck_p, mid, "🎉", true),
            react(&w, &w.ck_p, mid, "❤️", true),
            react(&w, &w.ck_p, mid, "😂", true),
            react(&w, &w.ck_p, mid, "🔥", true),
        );
        for (st, r) in [a, b, c, d, e] {
            assert_eq!(st, StatusCode::OK, "{r}");
        }
        let n = sql_one(
            &w,
            "SELECT COUNT(*) FROM im_reactions WHERE message_id = ?1",
            mid,
        )
        .await;
        assert_eq!(n, 3);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_react_two_users_share_count_and_mine_is_per_viewer() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "r-0004", "привет").await;
        let (_, _) = react(&w, &w.ck_i, mid, "👍", true).await;
        let (st, r) = react(&w, &w.ck_p, mid, "👍", true).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(emojis(&r), vec![("👍".to_string(), 2, true)]);
        let mi = history_msg(&w, &w.ck_i, mid).await;
        assert_eq!(emojis(&mi), vec![("👍".to_string(), 2, true)]);
        // Снятие своей: у другого остаётся.
        let (st, r) = react(&w, &w.ck_p, mid, "👍", false).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(emojis(&r), vec![("👍".to_string(), 1, false)]);
        // Снятие отсутствующей - no-op без бампа.
        let rev = r["rev"].as_i64().unwrap();
        let (st, r2) = react(&w, &w.ck_p, mid, "👍", false).await;
        assert_eq!(st, StatusCode::OK, "{r2}");
        assert_eq!(r2["rev"].as_i64().unwrap(), rev);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_react_counts_emoji_recent_only_on_real_insert() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "r-0005", "привет").await;
        react(&w, &w.ck_p, mid, "🎉", true).await;
        react(&w, &w.ck_p, mid, "🎉", true).await;
        let uses = sql_one(
            &w,
            "SELECT uses FROM im_emoji_recent WHERE user_id = ?1 AND emoji = '🎉'",
            w.petrov,
        )
        .await;
        assert_eq!(uses, 1);
        let (st, r) = post(&w.ctx, "im_emoji_recent_list", &w.ck_p, json!({})).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(r.to_string().contains("🎉"), "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_react_read_only_conversation_is_forbidden() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "r-0006", "привет").await;
        // Архив.
        exec(
            &w,
            "UPDATE im_conversations SET archived_at_utc = 1700000100 WHERE id = ?1",
            w.conv,
        )
        .await;
        let (st, r) = react(&w, &w.ck_i, mid, "👍", true).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{r}");
        exec(
            &w,
            "UPDATE im_conversations SET archived_at_utc = NULL WHERE id = ?1",
            w.conv,
        )
        .await;
        // Вышедший.
        w.ctx
            .im
            .leave(&ident(w.petrov, Role::Employee), w.conv)
            .await
            .unwrap();
        let (st, r) = react(&w, &w.ck_p, mid, "👍", true).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_react_rejects_deleted_system_and_out_of_window_messages() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "r-0007", "будет удалено").await;
        let (st, _) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": mid }),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let (st, r) = react(&w, &w.ck_p, mid, "👍", true).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
        let sys = sql_one(
            &w,
            "SELECT id FROM im_messages WHERE conversation_id = ?1 AND kind <> 'text' LIMIT 1",
            w.conv,
        )
        .await;
        let (st, r) = react(&w, &w.ck_p, sys, "👍", true).await;
        assert!(
            st == StatusCode::FORBIDDEN || st == StatusCode::NOT_FOUND,
            "{st} {r}"
        );
        // Вне окна видимости участника.
        let live = send(&w, &w.ck_i, "r-0008", "живое").await;
        exec(
            &w,
            "UPDATE im_members SET visible_from_seq = 100000 WHERE user_id = ?1",
            w.petrov,
        )
        .await;
        let (st, r) = react(&w, &w.ck_p, live, "👍", true).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_react_rejects_junk_emoji() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "r-0009", "привет").await;
        for bad in [
            "",
            "<b>",
            "a\u{202E}b",
            "😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀",
        ] {
            let (st, r) = react(&w, &w.ck_p, mid, bad, true).await;
            assert_eq!(st, StatusCode::BAD_REQUEST, "{bad:?}: {r}");
        }
        assert_eq!(
            sql_one(
                &w,
                "SELECT COUNT(*) FROM im_reactions WHERE message_id = ?1",
                mid
            )
            .await,
            0
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_react_left_member_sees_only_reactions_before_leaving_and_message_stays_live() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "r-0010", "текст до выхода").await;
        react(&w, &w.ck_p, mid, "👍", true).await;
        w.ctx
            .im
            .leave(&ident(w.petrov, Role::Employee), w.conv)
            .await
            .unwrap();
        let (st, r) = react(&w, &w.ck_i, mid, "🎉", true).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let seen = history_msg(&w, &w.ck_p, mid).await;
        assert_eq!(seen["deleted"], json!(false), "{seen}");
        assert_eq!(seen["bodyText"], json!("текст до выхода"), "{seen}");
        assert_eq!(emojis(&seen), vec![("👍".to_string(), 1, true)]);
        let own = history_msg(&w, &w.ck_i, mid).await;
        assert_eq!(emojis(&own).len(), 2);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_react_message_delete_erases_reactions() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "r-0011", "привет").await;
        react(&w, &w.ck_p, mid, "👍", true).await;
        let (st, _) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": mid }),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let m = history_msg(&w, &w.ck_p, mid).await;
        assert_eq!(emojis(&m), vec![]);
    })
}

/// S-WR-03: реакция - только эмодзи из набора чата. Произвольный текст отклоняется
/// и не попадает ни в чипы, ни (через реакцию) в «Часто используемые»; `👍` и `👍` с U+FE0F - одна и
/// та же реакция (один чип, повтор не бампит rev), хранится каноническая форма набора.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_react_text_is_rejected_and_variation_selector_is_one_reaction() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_i, "r-0031", "привет").await;
        for bad in ["abc", "ДУРАК", "+100500", "admin", "👍👍", "\u{FE0F}"] {
            let (st, r) = react(&w, &w.ck_p, mid, bad, true).await;
            assert_eq!(st, StatusCode::BAD_REQUEST, "{bad:?}: {r}");
        }
        assert_eq!(
            sql_one(
                &w,
                "SELECT COUNT(*) FROM im_reactions WHERE message_id = ?1",
                mid
            )
            .await,
            0
        );
        let (st, r) = react(&w, &w.ck_p, mid, "👍", true).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let rev = r["rev"].as_i64().unwrap();
        let (st, r) = react(&w, &w.ck_p, mid, "👍\u{FE0F}", true).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["rev"].as_i64().unwrap(), rev, "та же реакция: {r}");
        assert_eq!(emojis(&r), vec![("👍".to_string(), 1, true)]);
        // Текстовая форма сердца без U+FE0F приводится к форме набора (с U+FE0F).
        let (st, r) = react(&w, &w.ck_p, mid, "\u{2764}", true).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let got: Vec<String> = emojis(&r).into_iter().map(|(e, _, _)| e).collect();
        assert_eq!(got, vec!["👍".to_string(), "\u{2764}\u{FE0F}".to_string()]);
    })
}
