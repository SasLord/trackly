//! «Информация о сообщении» im_message_info (Фаза 50-14, MOP-05, D-24, D-25, D-26, D-31).
//! Имена вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_core::domain::im::MESSAGE_INFO_ROWS_MAX;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, create_conversation, remove_member, seed_room, seed_user};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    ck_i: String,
    ck_p: String,
    ck_s: String,
    ivanov: i64,
    petrov: i64,
    sidorov: i64,
    conv: i64,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let ivanov = seed_user(&ctx, "mi_ivanov", "Иванов И.И.", "employee").await;
    let petrov = seed_user(&ctx, "mi_petrov", "Петров П.П.", "employee").await;
    let sidorov = seed_user(&ctx, "mi_sidorov", "Сидоров С.С.", "employee").await;
    let conv = seed_room(&ctx, ivanov, "Общая", &[petrov, sidorov]).await;
    World {
        ck_i: cookie(&ctx, ivanov, Role::Employee).await,
        ck_p: cookie(&ctx, petrov, Role::Employee).await,
        ck_s: cookie(&ctx, sidorov, Role::Employee).await,
        ctx,
        _dir: dir,
        ivanov,
        petrov,
        sidorov,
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

async fn send_in(w: &World, conv: i64, ck: &str, cid: &str, text: &str) -> Value {
    let (st, r) = post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": conv, "clientMsgId": cid, "text": text }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["message"].clone()
}

async fn mark(w: &World, conv: i64, ck: &str, up_to: i64) {
    let (st, r) = post(
        &w.ctx,
        "im_mark_read",
        ck,
        json!({ "conversationId": conv, "upToSeq": up_to }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
}

async fn info(w: &World, conv: i64, ck: &str, mid: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_message_info",
        ck,
        json!({ "conversationId": conv, "messageId": mid }),
    )
    .await
}

async fn exec_sql(w: &World, f: impl FnOnce(&rusqlite::Connection) + Send + 'static) {
    w.ctx
        .writer
        .execute(move |conn| {
            f(conn);
            Ok(())
        })
        .await
        .expect("sql");
}

fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x["fullName"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_info_room_lists_readers_and_unread_without_author() {
    timed!(async {
        let w = world().await;
        let m = send_in(&w, w.conv, &w.ck_i, "mi-0001", "привет").await;
        let (id, seq) = (m["id"].as_i64().unwrap(), m["seq"].as_i64().unwrap());
        mark(&w, w.conv, &w.ck_p, seq).await;
        let (st, r) = info(&w, w.conv, &w.ck_i, id).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(names(&r["readers"]), vec!["Петров П.П."], "{r}");
        assert_eq!(names(&r["unread"]), vec!["Сидоров С.С."], "{r}");
        assert_eq!(r["readersMore"], json!(false));
        assert_eq!(r["unreadMore"], json!(false));
        // Видят все участники беседы, имеющие сообщение в окне.
        let (st, r2) = info(&w, w.conv, &w.ck_s, id).await;
        assert_eq!(st, StatusCode::OK, "{r2}");
        assert_eq!(names(&r2["readers"]), vec!["Петров П.П."]);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_info_leaver_who_read_stays_reader_unread_leaver_is_nowhere() {
    timed!(async {
        let w = world().await;
        let m = send_in(&w, w.conv, &w.ck_i, "mi-0002", "текст").await;
        let (id, seq) = (m["id"].as_i64().unwrap(), m["seq"].as_i64().unwrap());
        mark(&w, w.conv, &w.ck_p, seq).await;
        remove_member(&w.ctx, w.conv, w.petrov).await.unwrap();
        remove_member(&w.ctx, w.conv, w.sidorov).await.unwrap();
        let (st, r) = info(&w, w.conv, &w.ck_i, id).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(names(&r["readers"]), vec!["Петров П.П."], "{r}");
        assert!(r["unread"].as_array().unwrap().is_empty(), "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_info_read_time_is_advance_moment_not_send_time() {
    timed!(async {
        let w = world().await;
        let m = send_in(&w, w.conv, &w.ck_i, "mi-0003", "текст").await;
        let (id, seq) = (m["id"].as_i64().unwrap(), m["seq"].as_i64().unwrap());
        mark(&w, w.conv, &w.ck_p, seq).await;
        let (_, r) = info(&w, w.conv, &w.ck_i, id).await;
        let rd = &r["readers"][0];
        assert_eq!(rd["timeUnknown"], json!(false), "{r}");
        assert!(rd["readAtUtc"].as_i64().unwrap() >= m["createdAtUtc"].as_i64().unwrap());
        // Время берётся из im_read_advances: подменяем и видим то же значение.
        let (conv, uid) = (w.conv, w.petrov);
        exec_sql(&w, move |c| {
            c.execute(
                "UPDATE im_read_advances SET at_utc = 1900000000 \
                 WHERE conversation_id = ?1 AND user_id = ?2",
                rusqlite::params![conv, uid],
            )
            .map_err(map_rusqlite)
            .unwrap();
        })
        .await;
        let (_, r) = info(&w, w.conv, &w.ck_i, id).await;
        assert_eq!(r["readers"][0]["readAtUtc"], json!(1_900_000_000), "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_info_takes_earliest_advance_covering_the_message() {
    timed!(async {
        let w = world().await;
        let m1 = send_in(&w, w.conv, &w.ck_i, "mi-0004", "первое").await;
        let m2 = send_in(&w, w.conv, &w.ck_i, "mi-0005", "второе").await;
        mark(&w, w.conv, &w.ck_p, m1["seq"].as_i64().unwrap()).await;
        mark(&w, w.conv, &w.ck_p, m2["seq"].as_i64().unwrap()).await;
        let (conv, uid, s1) = (w.conv, w.petrov, m1["seq"].as_i64().unwrap());
        exec_sql(&w, move |c| {
            c.execute(
                "UPDATE im_read_advances SET at_utc = 1800000000 \
                 WHERE conversation_id = ?1 AND user_id = ?2 AND up_to_seq = ?3",
                rusqlite::params![conv, uid, s1],
            )
            .map_err(map_rusqlite)
            .unwrap();
            c.execute(
                "UPDATE im_read_advances SET at_utc = 1800005000 \
                 WHERE conversation_id = ?1 AND user_id = ?2 AND up_to_seq > ?3",
                rusqlite::params![conv, uid, s1],
            )
            .map_err(map_rusqlite)
            .unwrap();
        })
        .await;
        let (_, r1) = info(&w, w.conv, &w.ck_i, m1["id"].as_i64().unwrap()).await;
        let (_, r2) = info(&w, w.conv, &w.ck_i, m2["id"].as_i64().unwrap()).await;
        assert_eq!(r1["readers"][0]["readAtUtc"], json!(1_800_000_000), "{r1}");
        assert_eq!(r2["readers"][0]["readAtUtc"], json!(1_800_005_000), "{r2}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_info_backfilled_read_has_unknown_time() {
    timed!(async {
        let w = world().await;
        let m = send_in(&w, w.conv, &w.ck_i, "mi-0006", "текст").await;
        let (id, seq) = (m["id"].as_i64().unwrap(), m["seq"].as_i64().unwrap());
        let (conv, uid) = (w.conv, w.petrov);
        // Как после бэкфилла: курсор есть, строка продвижения с at_utc NULL.
        exec_sql(&w, move |c| {
            c.execute(
                "UPDATE im_members SET last_read_seq = ?3 WHERE conversation_id = ?1 AND user_id = ?2",
                rusqlite::params![conv, uid, seq],
            )
            .map_err(map_rusqlite)
            .unwrap();
            c.execute(
                "INSERT INTO im_read_advances (conversation_id, user_id, up_to_seq, at_utc) \
                 VALUES (?1, ?2, ?3, NULL)",
                rusqlite::params![conv, uid, seq],
            )
            .map_err(map_rusqlite)
            .unwrap();
        })
        .await;
        let (st, r) = info(&w, w.conv, &w.ck_i, id).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["readers"][0]["readAtUtc"], Value::Null, "{r}");
        assert_eq!(r["readers"][0]["timeUnknown"], json!(true), "{r}");
        // Курсор вообще без строки продвижения - тоже «неизвестно», время не выдумывается.
        exec_sql(&w, move |c| {
            c.execute(
                "DELETE FROM im_read_advances WHERE conversation_id = ?1 AND user_id = ?2",
                rusqlite::params![conv, uid],
            )
            .map_err(map_rusqlite)
            .unwrap();
        })
        .await;
        let (_, r) = info(&w, w.conv, &w.ck_i, id).await;
        assert_eq!(r["readers"][0]["readAtUtc"], Value::Null, "{r}");
        assert_eq!(r["readers"][0]["timeUnknown"], json!(true), "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_info_dialog_reports_peer_read_time_or_not_yet() {
    timed!(async {
        let w = world().await;
        let dlg = create_conversation(&w.ctx, w.ivanov, "dialog", None, &[w.petrov])
            .await
            .unwrap();
        let m = send_in(&w, dlg, &w.ck_i, "mi-0007", "привет").await;
        let (id, seq) = (m["id"].as_i64().unwrap(), m["seq"].as_i64().unwrap());
        let (st, r) = info(&w, dlg, &w.ck_i, id).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["peerReadAtUtc"], Value::Null, "{r}");
        assert_eq!(r["peerReadTimeUnknown"], json!(false), "{r}");
        assert!(r["readers"].as_array().unwrap().is_empty());
        assert!(r["unread"].as_array().unwrap().is_empty());
        mark(&w, dlg, &w.ck_p, seq).await;
        let (_, r) = info(&w, dlg, &w.ck_i, id).await;
        assert!(r["peerReadAtUtc"].as_i64().is_some(), "{r}");
        assert_eq!(r["peerReadTimeUnknown"], json!(false), "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_info_non_member_deleted_and_out_of_window_are_not_found() {
    timed!(async {
        let w = world().await;
        let outsider = seed_user(&w.ctx, "mi_outsider", "Кузнецов К.К.", "employee").await;
        let ck_o = cookie(&w.ctx, outsider, Role::Employee).await;
        let m = send_in(&w, w.conv, &w.ck_i, "mi-0008", "до выхода").await;
        let id = m["id"].as_i64().unwrap();
        let (st, _) = info(&w, w.conv, &ck_o, id).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        // Не та беседа.
        let other = seed_room(&w.ctx, w.ivanov, "Другая", &[w.petrov]).await;
        let (st, _) = info(&w, other, &w.ck_i, id).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        // Вышедший не видит сообщение, написанное после выхода.
        remove_member(&w.ctx, w.conv, w.sidorov).await.unwrap();
        let later = send_in(&w, w.conv, &w.ck_i, "mi-0009", "после выхода").await;
        let (st, _) = info(&w, w.conv, &w.ck_s, later["id"].as_i64().unwrap()).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        let (st, _) = info(&w, w.conv, &w.ck_s, id).await;
        assert_eq!(st, StatusCode::OK);
        // Удалённое.
        let (st, d) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": id }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{d}");
        let (st, _) = info(&w, w.conv, &w.ck_i, id).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_info_reactions_grouped_by_emoji_with_names() {
    timed!(async {
        let w = world().await;
        let m = send_in(&w, w.conv, &w.ck_i, "mi-0010", "текст").await;
        let id = m["id"].as_i64().unwrap();
        for (ck, emoji) in [(&w.ck_p, "👍"), (&w.ck_s, "👍"), (&w.ck_i, "❤")] {
            let (st, r) = post(
                &w.ctx,
                "im_react",
                ck,
                json!({ "conversationId": w.conv, "messageId": id, "emoji": emoji, "present": true }),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{r}");
        }
        let (st, r) = info(&w, w.conv, &w.ck_i, id).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let rx = r["reactions"].as_array().unwrap();
        assert_eq!(rx.len(), 2, "{r}");
        assert_eq!(rx[0]["emoji"], json!("👍"));
        assert_eq!(names(&rx[0]["users"]), vec!["Петров П.П.", "Сидоров С.С."]);
        assert_eq!(names(&rx[1]["users"]), vec!["Иванов И.И."]);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_info_caps_rows_and_sets_more_flags() {
    timed!(async {
        let w = world().await;
        let m = send_in(&w, w.conv, &w.ck_i, "mi-0011", "текст").await;
        let (id, seq) = (m["id"].as_i64().unwrap(), m["seq"].as_i64().unwrap());
        let conv = w.conv;
        // Раздуваем обе секции: ещё по 2*cap участников.
        exec_sql(&w, move |c| {
            for i in 0..(2 * MESSAGE_INFO_ROWS_MAX + 2) {
                c.execute(
                    "INSERT INTO users (login, full_name, role, created_at_utc, updated_at_utc) \
                     VALUES (?1, ?2, 'employee', 1700000000, 1700000000)",
                    rusqlite::params![format!("mi_more_{i}"), format!("Добавочный {i:04}")],
                )
                .map_err(map_rusqlite)
                .unwrap();
                let uid = c.last_insert_rowid();
                let read = if i % 2 == 0 { seq } else { 0 };
                c.execute(
                    "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc, \
                     visible_from_seq, last_read_seq) VALUES (?1, ?2, 'member', 1700000000, 0, ?3)",
                    rusqlite::params![conv, uid, read],
                )
                .map_err(map_rusqlite)
                .unwrap();
            }
        })
        .await;
        let (st, r) = info(&w, w.conv, &w.ck_i, id).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(
            r["readers"].as_array().unwrap().len() as i64,
            MESSAGE_INFO_ROWS_MAX
        );
        assert_eq!(
            r["unread"].as_array().unwrap().len() as i64,
            MESSAGE_INFO_ROWS_MAX
        );
        assert_eq!(r["readersMore"], json!(true));
        assert_eq!(r["unreadMore"], json!(true));
    })
}

/// S-CR-04: вышедший видит «Информацию» замороженной на момент выхода. Участник,
/// добавленный после его выхода, и прочтения после выхода ему не видны; «Ещё не
/// прочитали» (текущий состав комнаты) не отдаётся. Текущий участник видит всё.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_info_leaver_sees_reads_frozen_at_leaving() {
    timed!(async {
        let w = world().await;
        let kozlov = seed_user(&w.ctx, "mi_kozlov", "Козлов К.К.", "employee").await;
        let ck_k = cookie(&w.ctx, kozlov, Role::Employee).await;
        let m = send_in(&w, w.conv, &w.ck_i, "mi-0031", "договор").await;
        let (id, seq) = (m["id"].as_i64().unwrap(), m["seq"].as_i64().unwrap());
        mark(&w, w.conv, &w.ck_p, seq).await;
        remove_member(&w.ctx, w.conv, w.sidorov).await.unwrap();
        // После выхода Сидорова: добавлен Козлов, он дочитывает до нового сообщения.
        im_support::add_member(&w.ctx, w.conv, kozlov)
            .await
            .unwrap();
        let m2 = send_in(&w, w.conv, &w.ck_i, "mi-0032", "после выхода").await;
        mark(&w, w.conv, &ck_k, m2["seq"].as_i64().unwrap()).await;
        // Время: Петров прочитал до выхода, Козлов - после.
        let (conv, p, s, k) = (w.conv, w.petrov, w.sidorov, kozlov);
        exec_sql(&w, move |c| {
            c.execute(
                "UPDATE im_members SET left_at_utc = 1700002000 \
                 WHERE conversation_id = ?1 AND user_id = ?2",
                rusqlite::params![conv, s],
            )
            .map_err(map_rusqlite)
            .unwrap();
            c.execute(
                "UPDATE im_read_advances SET at_utc = 1700001000 \
                 WHERE conversation_id = ?1 AND user_id = ?2",
                rusqlite::params![conv, p],
            )
            .map_err(map_rusqlite)
            .unwrap();
            c.execute(
                "UPDATE im_read_advances SET at_utc = 1700003000 \
                 WHERE conversation_id = ?1 AND user_id = ?2 AND at_utc IS NOT NULL",
                rusqlite::params![conv, k],
            )
            .map_err(map_rusqlite)
            .unwrap();
        })
        .await;
        let (st, r) = info(&w, w.conv, &w.ck_s, id).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(
            !r.to_string().contains("Козлов"),
            "вышедший узнал о составе после выхода: {r}"
        );
        assert_eq!(names(&r["readers"]), vec!["Петров П.П."], "{r}");
        assert_eq!(r["readers"][0]["readAtUtc"], json!(1_700_001_000), "{r}");
        assert!(r["unread"].as_array().unwrap().is_empty(), "{r}");
        // Текущий участник видит и Козлова.
        let (st, r) = info(&w, w.conv, &w.ck_i, id).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(r.to_string().contains("Козлов"), "{r}");
    })
}

/// S-WR-02 (D-24/D-31): курсор, поставленный системой при добавлении в комнату, не
/// продвижение чтения. Сообщение до входа не получает время более позднего настоящего
/// прочтения: участник показывается с «время неизвестно».
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_info_system_cursor_on_join_does_not_borrow_later_read_time() {
    timed!(async {
        let w = world().await;
        let kozlov = seed_user(&w.ctx, "mi_kozlov2", "Козлов К.К.", "employee").await;
        let ck_k = cookie(&w.ctx, kozlov, Role::Employee).await;
        let m = send_in(&w, w.conv, &w.ck_i, "mi-0041", "до входа").await;
        let id = m["id"].as_i64().unwrap();
        w.ctx
            .im
            .members_add(
                &im_support::ident(w.ivanov, Role::Employee),
                w.conv,
                &[kozlov],
            )
            .await
            .expect("добавление");
        let m2 = send_in(&w, w.conv, &w.ck_i, "mi-0042", "после входа").await;
        mark(&w, w.conv, &ck_k, m2["seq"].as_i64().unwrap()).await;
        let (st, r) = info(&w, w.conv, &w.ck_i, id).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let k = r["readers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["fullName"] == json!("Козлов К.К."))
            .cloned()
            .expect("Козлов в прочитавших");
        assert_eq!(k["readAtUtc"], Value::Null, "время выдумано: {r}");
        assert_eq!(k["timeUnknown"], json!(true), "{r}");
        // Новое сообщение - с настоящим временем прочтения.
        let (_, r2) = info(&w, w.conv, &w.ck_i, m2["id"].as_i64().unwrap()).await;
        let k2 = r2["readers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["fullName"] == json!("Козлов К.К."))
            .cloned()
            .expect("Козлов прочитал новое");
        assert!(k2["readAtUtc"].is_i64(), "{r2}");
    })
}

/// S-WR-02 (52-38): системная установка курсора пишет synthetic = 1, настоящий mark_read
/// - synthetic = 0; «время неизвестно» определяется признаком, а не только пустым at_utc.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_info_synthetic_flag_hides_time_and_real_mark_read_clears_it() {
    timed!(async {
        let w = world().await;
        let kozlov = seed_user(&w.ctx, "mi_kozlov3", "Козлов К.К.", "employee").await;
        let ck_k = cookie(&w.ctx, kozlov, Role::Employee).await;
        let m = send_in(&w, w.conv, &w.ck_i, "mi-0051", "до входа").await;
        let id = m["id"].as_i64().unwrap();
        w.ctx
            .im
            .members_add(
                &im_support::ident(w.ivanov, Role::Employee),
                w.conv,
                &[kozlov],
            )
            .await
            .expect("добавление");
        let (conv, uid) = (w.conv, kozlov);
        let count = move |c: &rusqlite::Connection, syn: i64| -> i64 {
            c.query_row(
                "SELECT COUNT(*) FROM im_read_advances \
                 WHERE conversation_id = ?1 AND user_id = ?2 AND synthetic = ?3",
                rusqlite::params![conv, uid, syn],
                |r| r.get(0),
            )
            .unwrap()
        };
        let n_syn: i64 = w
            .ctx
            .writer
            .execute(move |c| Ok(count(c, 1)))
            .await
            .unwrap();
        assert_eq!(n_syn, 1, "системная строка должна быть synthetic = 1");
        // Даже если у системной строки появится время, «Информация» его не показывает.
        exec_sql(&w, move |c| {
            c.execute(
                "UPDATE im_read_advances SET at_utc = 1900000000 \
                 WHERE conversation_id = ?1 AND user_id = ?2 AND synthetic = 1",
                rusqlite::params![conv, uid],
            )
            .map_err(map_rusqlite)
            .unwrap();
        })
        .await;
        let (_, r) = info(&w, w.conv, &w.ck_i, id).await;
        let k = r["readers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["fullName"] == json!("Козлов К.К."))
            .cloned()
            .expect("Козлов в прочитавших");
        assert_eq!(k["readAtUtc"], Value::Null, "{r}");
        assert_eq!(k["timeUnknown"], json!(true), "{r}");
        // Настоящее чтение пишет synthetic = 0.
        let m2 = send_in(&w, w.conv, &w.ck_i, "mi-0052", "после входа").await;
        mark(&w, w.conv, &ck_k, m2["seq"].as_i64().unwrap()).await;
        let n_real: i64 = w
            .ctx
            .writer
            .execute(move |c| Ok(count(c, 0)))
            .await
            .unwrap();
        assert_eq!(n_real, 1, "настоящий mark_read должен писать synthetic = 0");
    })
}
