//! Нагрузочный тест чата (Phase 52-27, D-24): 300 одновременно подключённых
//! пользователей (настоящие WS-клиенты к `build_router`) и 50 000 сообщений в БД.
//!
//! Только вручную, только в `--release` (debug медленнее в 10-30 раз):
//! `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test -p trackly-app --test chatmod_load --release -- --ignored --nocapture`
//!
//! Таблица результатов печатается ДО проверки порогов, чтобы нарушение оставило цифры.
//! Все имена вымышленные (user000..user299); хостов и реальных данных нет.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use rusqlite::params;
use serde_json::Value;
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as TMessage;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use trackly_app::context::AppCtx;
use trackly_app::dto::im::{
    ImCursorDto, ImHistoryRequestDto, ImSearchRequestDto, ImSyncRequestDto,
};
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_core::auth::Role;
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::{cookie, create_conversation, ident, seed_user};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Число одновременно подключённых пользователей.
const USERS: usize = 300;
/// Число сообщений в БД перед замерами.
const MESSAGES: usize = 50_000;
/// Доля сообщений в «худшей» комнате на 300 участников.
const ROOM_A_SHARE: usize = 20_000;
/// Комнат «реалистичного» сценария и диалогов.
const SMALL_ROOMS: usize = 60;
const DIALOGS: usize = 40;
/// Выборки замеров.
const COLD_SAMPLES: usize = 200;
const FTS_SAMPLES: usize = 200;
const DELIVERY_ROUNDS: usize = 5;

/// Пороги (Q9).
const T_COLD_P95_MS: f64 = 150.0;
const T_FTS_P95_MS: f64 = 300.0;
const T_FTS_SHORT_P95_MS: f64 = 600.0;
const T_DELIVERY_P95_MS: f64 = 2000.0;
const T_BACKUP_S: f64 = 30.0;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Changed,
    Resync,
    Other,
}

#[derive(Clone, Copy)]
struct Ev {
    client: usize,
    at: Instant,
    kind: Kind,
    conv: i64,
    rev: i64,
}

type Events = Arc<Mutex<Vec<Ev>>>;

async fn serve(ctx: &AppCtx) -> SocketAddr {
    let app = build_router(
        ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = TcpListener::local_addr(&listener).unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await;
    });
    addr
}

/// Подключает клиента, ждёт hello и уводит чтение кадров в фоновую задачу.
async fn connect_reader(addr: SocketAddr, cookie: &str, idx: usize, events: Events) {
    let mut req = format!("ws://{addr}/api/v1/ws")
        .into_client_request()
        .unwrap();
    req.headers_mut().insert("cookie", cookie.parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req)
        .await
        .expect("ws connect");
    let first = next_text(&mut ws).await.expect("hello");
    let v: Value = serde_json::from_str(&first).unwrap();
    assert_eq!(v["type"], "hello", "первым кадром ждали hello: {first}");
    tokio::spawn(async move {
        while let Some(t) = next_text(&mut ws).await {
            let at = Instant::now();
            let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
            let kind = match v["type"].as_str() {
                Some("im_changed") => Kind::Changed,
                Some("resync_required") => Kind::Resync,
                _ => Kind::Other,
            };
            let ev = Ev {
                client: idx,
                at,
                kind,
                conv: v["conversationId"].as_i64().unwrap_or(0),
                rev: v["rev"].as_i64().unwrap_or(0),
            };
            events.lock().unwrap().push(ev);
        }
    });
}

async fn next_text(ws: &mut Ws) -> Option<String> {
    loop {
        let m = tokio::time::timeout(Duration::from_secs(60), ws.next())
            .await
            .ok()??
            .ok()?;
        if let TMessage::Text(t) = m {
            return Some(t.to_string());
        }
    }
}

struct Stats {
    p50: f64,
    p95: f64,
    max: f64,
}

fn stats(samples: &[Duration]) -> Stats {
    let mut v: Vec<f64> = samples.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if v.is_empty() {
        return Stats {
            p50: 0.0,
            p95: 0.0,
            max: 0.0,
        };
    }
    let at = |q: f64| v[(((v.len() - 1) as f64) * q).round() as usize];
    Stats {
        p50: at(0.50),
        p95: at(0.95),
        max: *v.last().unwrap(),
    }
}

fn rss_kb() -> u64 {
    std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

fn fd_limit() -> u64 {
    std::process::Command::new("sh")
        .args(["-c", "ulimit -n"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

fn file_size(p: &std::path::Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

const WORDS: [&str; 10] = [
    "накладная",
    "картридж",
    "заявка",
    "принтер",
    "договор",
    "склад",
    "монитор",
    "ремонт",
    "поставка",
    "инвентаризация",
];

/// Заливка одним writer.execute с подготовленными INSERT (сообщение + FTS).
/// Возвращает число записанных сообщений.
async fn bulk_load(ctx: &AppCtx, rooms: Vec<(i64, Vec<i64>, usize)>) -> usize {
    ctx.writer
        .execute(move |conn| {
            let tx = conn.transaction().map_err(map_rusqlite)?;
            let mut total = 0usize;
            {
                let mut ins = tx
                    .prepare(
                        "INSERT INTO im_messages (conversation_id, seq, rev, kind, \
                         author_user_id, client_msg_id, body_json, body_text, created_at_utc) \
                         VALUES (?1, ?2, ?2, 'text', ?3, ?4, ?5, ?6, ?7)",
                    )
                    .map_err(map_rusqlite)?;
                let mut fts = tx
                    .prepare("INSERT INTO im_messages_fts(rowid, body_norm) VALUES (?1, ?2)")
                    .map_err(map_rusqlite)?;
                for (conv, members, count) in &rooms {
                    for seq in 1..=*count {
                        let author = members[seq % members.len()];
                        let w1 = WORDS[seq % WORDS.len()];
                        let w2 = WORDS[(seq / 7) % WORDS.len()];
                        let text = format!("Сообщение {seq} про {w1} и {w2}, номер {}", seq * 13);
                        let json = trackly_core::domain::im::body_doc_json(&text);
                        ins.execute(params![
                            conv,
                            seq as i64,
                            author,
                            format!("L{seq}"),
                            json,
                            text,
                            1_700_000_000i64 + seq as i64
                        ])
                        .map_err(map_rusqlite)?;
                        let id = tx.last_insert_rowid();
                        fts.execute(params![id, trackly_core::domain::im::norm_fts(&text)])
                            .map_err(map_rusqlite)?;
                        total += 1;
                    }
                    tx.execute(
                        "UPDATE im_conversations SET last_seq = ?2 WHERE id = ?1",
                        params![conv, *count as i64],
                    )
                    .map_err(map_rusqlite)?;
                }
            }
            tx.commit().map_err(map_rusqlite)?;
            Ok(total)
        })
        .await
        .expect("bulk load")
}

struct Row {
    name: &'static str,
    value: String,
    threshold: String,
    ok: bool,
}

fn row(name: &'static str, value: String, threshold: &str, ok: bool) -> Row {
    Row {
        name,
        value,
        threshold: threshold.to_string(),
        ok,
    }
}

fn fmt_stats(s: &Stats) -> String {
    format!("p50 {:.1} / p95 {:.1} / max {:.1} мс", s.p50, s.p95, s.max)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
#[ignore = "нагрузка D-24: запускать вручную -- --ignored --release"]
async fn chatmod_load() {
    let nofile = fd_limit();
    assert!(
        nofile == 0 || nofile >= (USERS as u64) * 3,
        "ulimit -n = {nofile}: для {USERS} WS нужно >= {} дескрипторов; поднимите `ulimit -n 4096`",
        USERS * 3
    );
    if cfg!(debug_assertions) {
        eprintln!("ВНИМАНИЕ: debug-сборка, цифры недостоверны; запускайте с --release");
    }

    // --- Сидирование ---------------------------------------------------------
    let (ctx, dir) = im_support::build_ctx().await;
    let mut users: Vec<i64> = Vec::with_capacity(USERS);
    for i in 0..USERS {
        users.push(
            seed_user(
                &ctx,
                &format!("user{i:03}"),
                &format!("Тестов Т.{i}"),
                "employee",
            )
            .await,
        );
    }
    let admin = seed_user(&ctx, "load_admin", "Иванов И.И.", "admin").await;
    let _ = admin;

    // A: одна комната на 300 участников.
    let room_a = create_conversation(&ctx, users[0], "room", Some("Все"), &users[1..])
        .await
        .unwrap();
    let mut rooms: Vec<(i64, Vec<i64>, usize)> = vec![(room_a, users.clone(), ROOM_A_SHARE)];
    // B: ~60 комнат по 5-10 участников + диалоги.
    let per_small = (MESSAGES - ROOM_A_SHARE) / (SMALL_ROOMS + DIALOGS);
    for r in 0..SMALL_ROOMS {
        let size = 5 + (r % 6);
        let start = (r * 7) % (USERS - size);
        let m: Vec<i64> = users[start..start + size].to_vec();
        let id = create_conversation(&ctx, m[0], "room", Some(&format!("Комната {r}")), &m[1..])
            .await
            .unwrap();
        rooms.push((id, m, per_small));
    }
    for d in 0..DIALOGS {
        let (a, b) = (users[d], users[USERS - 1 - d]);
        let id = create_conversation(&ctx, a, "dialog", None, &[b])
            .await
            .unwrap();
        rooms.push((id, vec![a, b], per_small));
    }
    let planned: usize = rooms.iter().map(|r| r.2).sum();
    let t_load = Instant::now();
    let loaded = bulk_load(&ctx, rooms.clone()).await;
    let load_time = t_load.elapsed();
    assert_eq!(loaded, planned);
    eprintln!(
        "залито {loaded} сообщений за {:.1} с",
        load_time.as_secs_f64()
    );

    // --- Размер БД и -wal ------------------------------------------------------
    let db_path: String = ctx
        .writer
        .execute(|c| {
            c.query_row(
                "SELECT file FROM pragma_database_list WHERE name = 'main'",
                [],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)
        })
        .await
        .unwrap();
    let db_path = std::path::PathBuf::from(db_path);
    let wal_path = std::path::PathBuf::from(format!("{}-wal", db_path.display()));
    let db_bytes = file_size(&db_path);
    let wal_bytes = file_size(&wal_path);

    let mut table: Vec<Row> = Vec::new();

    // --- (1) Холодное открытие комнаты ----------------------------------------
    let mut cold = Vec::new();
    for i in 0..COLD_SAMPLES {
        let (conv, members, _) = &rooms[i % rooms.len()];
        let u = members[(i * 11) % members.len()];
        let t = Instant::now();
        let h = ctx
            .im
            .history(
                &ident(u, Role::Employee),
                &ImHistoryRequestDto {
                    conversation_id: *conv,
                    before_seq: None,
                    after_seq: None,
                    around_seq: None,
                    limit: None,
                },
            )
            .await
            .expect("history");
        cold.push(t.elapsed());
        assert!(!h.messages.is_empty(), "пустая история {conv}");
    }
    let cold_s = stats(&cold);
    table.push(row(
        "cold_open (im_history, последняя страница)",
        fmt_stats(&cold_s),
        &format!("p95 < {T_COLD_P95_MS} мс"),
        cold_s.p95 < T_COLD_P95_MS,
    ));

    // --- (2) FTS ---------------------------------------------------------------
    let u0 = ident(users[0], Role::Employee);
    let mut fts_long = Vec::new();
    let mut fts_short = Vec::new();
    for i in 0..FTS_SAMPLES {
        let q = WORDS[i % WORDS.len()];
        let t = Instant::now();
        ctx.im
            .search(
                &u0,
                &ImSearchRequestDto {
                    query: q.to_string(),
                    before_id: None,
                },
            )
            .await
            .expect("search");
        fts_long.push(t.elapsed());
    }
    let shorts = ["по", "на", "ск", "ре", "ин", "до", "ка", "за"];
    for i in 0..FTS_SAMPLES {
        let q = shorts[i % shorts.len()];
        let t = Instant::now();
        ctx.im
            .search(
                &u0,
                &ImSearchRequestDto {
                    query: q.to_string(),
                    before_id: None,
                },
            )
            .await
            .expect("search short");
        fts_short.push(t.elapsed());
    }
    let fl = stats(&fts_long);
    let fs = stats(&fts_short);
    table.push(row(
        "fts (>= 3 знаков)",
        fmt_stats(&fl),
        &format!("p95 < {T_FTS_P95_MS} мс"),
        fl.p95 < T_FTS_P95_MS,
    ));
    table.push(row(
        "fts (короткий, 2 знака)",
        fmt_stats(&fs),
        &format!("p95 < {T_FTS_SHORT_P95_MS} мс"),
        fs.p95 < T_FTS_SHORT_P95_MS,
    ));

    // --- WS-клиенты ------------------------------------------------------------
    let addr = serve(&ctx).await;
    let events: Events = Arc::new(Mutex::new(Vec::new()));
    for (i, u) in users.iter().enumerate() {
        let ck = cookie(&ctx, *u, Role::Employee).await;
        connect_reader(addr, &ck, i, events.clone()).await;
    }
    eprintln!("подключено {USERS} WS-клиентов");

    // --- (3) delivery: im_send -> im_changed у всех 300, затем im_sync у всех ---
    let mut deliver = Vec::new();
    let mut sync_times = Vec::new();
    let mut missing = 0usize;
    let sender = ident(users[0], Role::Employee);
    for round in 0..DELIVERY_ROUNDS {
        events.lock().unwrap().clear();
        let t0 = Instant::now();
        let out = ctx
            .im
            .send(
                &sender,
                room_a,
                &format!("dlv-{round}"),
                "доставка проверка",
            )
            .await
            .expect("send");
        let rev = out.message.rev;
        let mut got = vec![None::<Instant>; USERS];
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            {
                let ev = events.lock().unwrap();
                for e in ev.iter() {
                    if e.kind == Kind::Changed && e.conv == room_a && e.rev >= rev {
                        got[e.client].get_or_insert(e.at);
                    }
                }
            }
            if got.iter().all(Option::is_some) || Instant::now() > deadline {
                break;
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        for g in &got {
            match g {
                Some(at) => deliver.push(at.saturating_duration_since(t0)),
                None => missing += 1,
            }
        }
        // im_sync у всех 300 одновременно.
        let mut handles = Vec::new();
        for u in users.iter() {
            let im = ctx.im.clone();
            let id = ident(*u, Role::Employee);
            handles.push(tokio::spawn(async move {
                let t = Instant::now();
                im.sync(
                    &id,
                    &ImSyncRequestDto {
                        cursors: vec![ImCursorDto {
                            conversation_id: room_a,
                            rev: rev - 1,
                        }],
                        limit: None,
                        conversation_ids: Some(vec![room_a]),
                    },
                )
                .await
                .expect("sync");
                t.elapsed()
            }));
        }
        let sync_start = Instant::now();
        for h in handles {
            sync_times.push(h.await.unwrap());
        }
        let _ = sync_start;
    }
    let dl = stats(&deliver);
    let sy = stats(&sync_times);
    table.push(row(
        "delivery (im_send -> im_changed, 300 клиентов)",
        format!("{}; не получили: {missing}", fmt_stats(&dl)),
        &format!("p95 < {T_DELIVERY_P95_MS} мс; потерь 0"),
        dl.p95 < T_DELIVERY_P95_MS && missing == 0,
    ));
    table.push(row(
        "delivery_sync (300 одновременных im_sync)",
        fmt_stats(&sy),
        "p95 < 2000 мс",
        sy.p95 < T_DELIVERY_P95_MS,
    ));

    // --- (4) 300 одновременных im_send ----------------------------------------
    events.lock().unwrap().clear();
    let mut handles = Vec::new();
    for (i, u) in users.iter().enumerate() {
        let im = ctx.im.clone();
        let id = ident(*u, Role::Employee);
        handles.push(tokio::spawn(async move {
            let t = Instant::now();
            let r = im
                .send(&id, room_a, &format!("burst-{i}"), "одновременная отправка")
                .await;
            (r.map(|_| ()), t.elapsed())
        }));
    }
    let mut busy = 0usize;
    let mut other_err = 0usize;
    let mut send_times = Vec::new();
    for h in handles {
        let (r, d) = h.await.unwrap();
        send_times.push(d);
        match r {
            Ok(()) => {}
            Err(AppError::WriteQueueBusy) => busy += 1,
            Err(_) => other_err += 1,
        }
    }
    let ss = stats(&send_times);
    table.push(row(
        "write_queue_busy (300 одновременных im_send)",
        format!(
            "WriteQueueBusy {busy}, прочих ошибок {other_err}; время отправки {}",
            fmt_stats(&ss)
        ),
        "WriteQueueBusy = 0",
        busy == 0 && other_err == 0,
    ));

    // Дать кадрам дойти: ждём 3 с тишины.
    let mut last_len = 0usize;
    let mut quiet_since = Instant::now();
    let settle_deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < settle_deadline {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let n = events.lock().unwrap().len();
        if n != last_len {
            last_len = n;
            quiet_since = Instant::now();
        } else if quiet_since.elapsed() > Duration::from_secs(3) {
            break;
        }
    }
    let mut changed = vec![0usize; USERS];
    let mut resync = vec![0usize; USERS];
    for e in events.lock().unwrap().iter() {
        match e.kind {
            Kind::Changed if e.conv == room_a => changed[e.client] += 1,
            Kind::Resync => resync[e.client] += 1,
            _ => {}
        }
    }
    let resync_total: usize = resync.iter().sum();
    let resync_clients = resync.iter().filter(|c| **c > 0).count();
    // Потеря кадров без resync_required = потеря «молча».
    let silent_loss = (0..USERS)
        .filter(|i| changed[*i] < USERS - busy - other_err && resync[*i] == 0)
        .count();
    let min_changed = changed.iter().min().copied().unwrap_or(0);
    table.push(row(
        "lagged / resync_required (после всплеска из 300 отправок)",
        format!(
            "клиентов с resync_required: {resync_clients}, кадров resync: {resync_total}, \
             мин. im_changed у клиента: {min_changed}/{USERS}, молчаливых потерь: {silent_loss}"
        ),
        "молчаливых потерь = 0",
        silent_loss == 0,
    ));

    // --- (5) Размер БД ----------------------------------------------------------
    table.push(row(
        "db_size (после заливки 50k)",
        format!(
            "БД {:.1} МиБ, -wal {:.1} МиБ ({} сообщений; заливка {:.1} с)",
            db_bytes as f64 / 1048576.0,
            wal_bytes as f64 / 1048576.0,
            loaded,
            load_time.as_secs_f64()
        ),
        "информативно",
        true,
    ));

    // --- (6) Резервная копия -----------------------------------------------------
    let backup_dest = dir.path().join("load_backup.db");
    let t = Instant::now();
    ctx.backup
        .backup_to_path(&backup_dest)
        .await
        .expect("backup_to_path");
    let backup_s = t.elapsed().as_secs_f64();
    table.push(row(
        "backup (BackupService::backup_to_path)",
        format!(
            "{backup_s:.2} с, файл {:.1} МиБ",
            file_size(&backup_dest) as f64 / 1048576.0
        ),
        &format!("< {T_BACKUP_S} с"),
        backup_s < T_BACKUP_S,
    ));

    // --- (7) RSS -------------------------------------------------------------------
    table.push(row(
        "rss (процесс теста: сервер + 300 клиентов)",
        format!("{:.0} МиБ", rss_kb() as f64 / 1024.0),
        "информативно",
        true,
    ));

    // --- Таблица ДО проверки порогов ------------------------------------------------
    println!("\n=== chatmod_load: результаты ({USERS} WS, {loaded} сообщений) ===");
    println!(
        "профиль: {}; ulimit -n: {nofile}",
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    );
    println!("| Замер | Значение | Порог | Вердикт |");
    println!("|---|---|---|---|");
    for r in &table {
        println!(
            "| {} | {} | {} | {} |",
            r.name,
            r.value,
            r.threshold,
            if r.ok {
                "пройден"
            } else {
                "НАРУШЕН"
            }
        );
    }
    println!("=== конец таблицы ===\n");

    ctx.shutdown.cancel();
    for r in &table {
        assert!(
            r.ok,
            "порог нарушен: {} -> {} (порог {})",
            r.name, r.value, r.threshold
        );
    }
}
