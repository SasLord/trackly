//! Старая база (версия 79) со всеми ловушками переноса переписки заявок
//! (Phase 56 Plan 03, RCH-03, Pitfall 4). Только вымышленные данные.
//!
//! Числа id нарочно пересекаются: в обычном диалоге уже лежат сообщения 1..5,
//! поэтому перенесённые получат номера, занятые в `chat_messages` другими.

#![allow(dead_code)]

use rusqlite::{params, Connection};
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;

pub const NOW: i64 = 1_700_000_000;

pub const ADMIN: i64 = 1;
pub const PETROV: i64 = 2;
pub const SIDOROV: i64 = 3;
pub const MANAGER: i64 = 4;
/// Специалист без единой отметки прочтения.
pub const NO_MARKS: i64 = 5;
/// Автора с таким id в `users` нет.
pub const GHOST: i64 = 999;

/// `repair`: в неё объединили [`REQ_SOURCE`], время сообщений перемежается.
pub const REQ_MERGED: i64 = 1;
/// Поглощённая заявка: сообщений не осталось.
pub const REQ_SOURCE: i64 = 2;
/// `cartridge_replace`: сообщения с файлами.
pub const REQ_FILES: i64 = 3;
/// `free_form`: странные авторы и тексты.
pub const REQ_TEXTS: i64 = 4;
pub const REQ_DELETED: i64 = 5;
pub const REQ_CLOSED: i64 = 6;
pub const REQ_AD: i64 = 7;
pub const REQ_EMPTY: i64 = 8;
/// Заявки с таким id нет.
pub const REQ_GHOST: i64 = 777;

/// 11 файлов, текст.
pub const MSG_11_FILES: i64 = 7;
pub const MSG_FILE_ONLY: i64 = 12;
/// Без текста, строк файлов уже нет.
pub const MSG_ERASED: i64 = 13;
/// Живой файл и мягко удалённый.
pub const MSG_SOFT_DELETED: i64 = 14;
pub const MSG_NULL_AUTHOR: i64 = 15;
pub const MSG_GHOST_AUTHOR: i64 = 16;
/// CRLF, невидимые и управляющие знаки.
pub const MSG_DIRTY: i64 = 17;
pub const MSG_YO: i64 = 18;
/// Из одних управляющих, невидимых и пробелов.
pub const MSG_BLANK: i64 = 19;
pub const MSG_AD: i64 = 22;
pub const MSG_ORPHAN: i64 = 23;

pub const DIRTY_BODY: &str =
    "\u{1} Первая\r\nвторая\u{7}\u{200B}\rтретья\tс табуляцией\u{202E} \u{1F}";
pub const DIRTY_CLEAN: &str = "Первая\nвторая\nтретья\tс табуляцией";

/// Обычный диалог, который был в базе до переноса.
pub const DIALOG: i64 = 1;

fn open_79(dir: &TempDir) -> Connection {
    let mut conn = Connection::open(dir.path().join("legacy-chat.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    migrations::run_up_to(&mut conn, 79).expect("migrate to 79");
    conn
}

fn to_80(mut conn: Connection) -> Connection {
    migrations::run_up_to(&mut conn, 80).expect("migrate to 80");
    conn
}

/// База без единого сообщения (и без заявок).
pub fn legacy_empty_db(dir: &TempDir) -> Connection {
    to_80(open_79(dir))
}

/// Полная старая база, доведённая до версии 80; перенос ещё не запускался.
pub fn legacy_db(dir: &TempDir) -> Connection {
    let conn = open_79(dir);
    seed_people_and_requests(&conn);
    seed_dialog(&conn);
    seed_messages(&conn);
    seed_attachments(&conn);
    seed_state(&conn);
    to_80(conn)
}

fn seed_people_and_requests(c: &Connection) {
    c.execute_batch(&format!(
        "INSERT INTO users (id, login, full_name, role, created_at_utc, updated_at_utc) VALUES
           ({ADMIN}, 'ivanov', 'Иванов И.И.', 'admin', {NOW}, {NOW}),
           ({PETROV}, 'petrov', 'Петров П.П.', 'employee', {NOW}, {NOW}),
           ({SIDOROV}, 'sidorov', 'Сидоров С.С.', 'employee', {NOW}, {NOW}),
           ({MANAGER}, 'smirnov', 'Смирнов С.С.', 'manager', {NOW}, {NOW}),
           ({NO_MARKS}, 'kuznetsov', 'Кузнецов К.К.', 'manager', {NOW}, {NOW});
         INSERT INTO requests (id, request_type, status, requested_by_user_id, description,
                               created_at_utc, updated_at_utc, deleted_at_utc) VALUES
           ({REQ_MERGED}, 'repair', 'in_progress', {PETROV}, 'не печатает', {NOW}, {NOW}, NULL),
           ({REQ_SOURCE}, 'repair', 'cancelled', {SIDOROV}, 'то же', {NOW} + 1, {NOW}, NULL),
           ({REQ_FILES}, 'cartridge_replace', 'open', {PETROV}, 'замена', {NOW} + 2, {NOW}, NULL),
           ({REQ_TEXTS}, 'free_form', 'open', {SIDOROV}, 'вопрос', {NOW} + 3, {NOW}, NULL),
           ({REQ_DELETED}, 'free_form', 'open', {PETROV}, 'удалена', {NOW} + 4, {NOW}, {NOW} + 90),
           ({REQ_CLOSED}, 'free_form', 'completed', {PETROV}, 'закрыта', {NOW} + 5, {NOW}, NULL),
           ({REQ_AD}, 'ad_register', 'open', {PETROV}, 'учётка', {NOW} + 6, {NOW}, NULL),
           ({REQ_EMPTY}, 'free_form', 'open', {SIDOROV}, 'без чата', {NOW} + 7, {NOW}, NULL);
         INSERT INTO request_participants (request_id, user_id, joined_at_utc)
           VALUES ({REQ_MERGED}, {SIDOROV}, {NOW});
         INSERT INTO audit_log (id, entity_type, entity_id, action, user_id, payload_json,
                                created_at_utc) VALUES
           (1, 'request', {REQ_MERGED}, 'create', {PETROV}, NULL, {NOW}),
           (2, 'request', {REQ_FILES}, 'create', {PETROV}, NULL, {NOW}),
           (3, 'request', {REQ_FILES}, 'custom:attachment_added', {PETROV},
              '{{\"message_id\":{MSG_11_FILES}}}', {NOW} + 10),
           (4, 'request', {REQ_MERGED}, 'update', {ADMIN}, NULL, {NOW} + 20),
           (5, 'request', {REQ_TEXTS}, 'create', {SIDOROV}, NULL, {NOW} + 30);"
    ))
    .expect("люди и заявки");
}

fn seed_dialog(c: &Connection) {
    c.execute_batch(&format!(
        "INSERT INTO im_conversations (id, kind, dialog_key, created_by_user_id, created_at_utc,
                                       last_seq) VALUES ({DIALOG}, 'dialog', '1:2', 1, {NOW}, 5);
         INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc)
           VALUES ({DIALOG}, 1, 'member', {NOW}), ({DIALOG}, 2, 'member', {NOW});"
    ))
    .expect("диалог");
    for n in 1..=5 {
        c.execute(
            "INSERT INTO im_messages (id, conversation_id, seq, rev, kind, author_user_id,
                                      body_json, body_text, created_at_utc)
             VALUES (?1, ?2, ?1, ?1, 'text', 1, ?3, 'в диалоге', ?4)",
            params![
                n,
                DIALOG,
                trackly_core::domain::im::body_doc_json("в диалоге"),
                NOW + n
            ],
        )
        .expect("сообщение диалога");
        c.execute(
            "INSERT INTO im_messages_fts (rowid, body_norm) VALUES (?1, 'в диалоге')",
            [n],
        )
        .expect("fts диалога");
    }
}

fn seed_messages(c: &Connection) {
    // Один client_msg_id у одного автора в одной заявке живая база не допускает;
    // индекс снят, чтобы проверить и такую (повреждённую) базу.
    c.execute_batch("DROP INDEX uq_chat_messages_client")
        .expect("индекс");
    type Row = (
        i64,
        i64,
        Option<i64>,
        &'static str,
        i64,
        Option<i64>,
        Option<&'static str>,
    );
    let src = Some(REQ_SOURCE);
    // (id, заявка, автор, текст, время, из заявки, client_msg_id).
    // По времени в REQ_MERGED: 3 1 4 2 6 5 8 10 11.
    let rows: [Row; 23] = [
        (1, REQ_MERGED, Some(PETROV), "м1", 10, None, Some("c-1")),
        (2, REQ_MERGED, Some(ADMIN), "м2", 40, None, Some("dup")),
        (3, REQ_MERGED, Some(SIDOROV), "м3", 5, src, None),
        (4, REQ_MERGED, Some(ADMIN), "м4", 20, src, Some("dup")),
        (5, REQ_MERGED, Some(PETROV), "м5", 60, None, None),
        (6, REQ_MERGED, Some(SIDOROV), "м6", 50, src, None),
        (
            MSG_11_FILES,
            REQ_FILES,
            Some(PETROV),
            "много файлов",
            10,
            None,
            Some("c-7"),
        ),
        (8, REQ_MERGED, Some(MANAGER), "м8", 70, src, None),
        (9, REQ_FILES, Some(ADMIN), "принято", 20, None, None),
        // Одинаковое время: порядок решает id. Автор NULL стоит сразу за последним
        // прочитанным: сочти его своим - и курсор уедет на непрочитанное.
        (10, REQ_MERGED, None, "м10", 80, None, None),
        (11, REQ_MERGED, Some(PETROV), "м11", 80, None, None),
        (MSG_FILE_ONLY, REQ_FILES, Some(PETROV), "", 30, None, None),
        (MSG_ERASED, REQ_FILES, Some(ADMIN), "", 40, None, None),
        (
            MSG_SOFT_DELETED,
            REQ_FILES,
            Some(PETROV),
            "один файл убран",
            50,
            None,
            None,
        ),
        (
            MSG_NULL_AUTHOR,
            REQ_TEXTS,
            None,
            "без автора",
            10,
            None,
            None,
        ),
        (
            MSG_GHOST_AUTHOR,
            REQ_TEXTS,
            Some(GHOST),
            "автора нет",
            20,
            None,
            None,
        ),
        (
            MSG_DIRTY,
            REQ_TEXTS,
            Some(SIDOROV),
            DIRTY_BODY,
            30,
            None,
            None,
        ),
        (
            MSG_YO,
            REQ_TEXTS,
            Some(SIDOROV),
            "привезли зелёный тонер",
            40,
            None,
            None,
        ),
        (
            MSG_BLANK,
            REQ_TEXTS,
            Some(SIDOROV),
            "\u{1} \u{200B}\u{2}",
            50,
            None,
            None,
        ),
        (20, REQ_DELETED, Some(PETROV), "в удалённой", 10, None, None),
        (21, REQ_CLOSED, Some(ADMIN), "в закрытой", 10, None, None),
        (MSG_AD, REQ_AD, Some(PETROV), "в учётке", 10, None, None),
        (
            MSG_ORPHAN,
            REQ_GHOST,
            Some(PETROV),
            "сирота",
            10,
            None,
            None,
        ),
    ];
    for (id, req, author, body, at, moved, cid) in rows {
        c.execute(
            "INSERT INTO chat_messages (id, request_id, author_user_id, body, created_at_utc,
                                        moved_from_request_id, client_msg_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, req, author, body, NOW + at, moved, cid],
        )
        .expect("старое сообщение");
    }
}

/// Файл; возвращает id.
pub fn file(
    c: &Connection,
    kind: &str,
    parent: i64,
    message: Option<i64>,
    mime: &str,
    deleted: bool,
) -> i64 {
    c.execute(
        "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes,
                                  content_hash, uploaded_by_user_id, created_at_utc,
                                  deleted_at_utc, message_id)
         VALUES (?1, ?2, 'файл', ?3, 10, 'hash-' || (SELECT COUNT(*) FROM attachments), 2, ?4,
                 ?5, ?6)",
        params![
            kind,
            parent,
            mime,
            NOW,
            deleted.then_some(NOW + 95),
            message
        ],
    )
    .expect("файл");
    c.last_insert_rowid()
}

fn seed_attachments(c: &Connection) {
    let (png, pdf) = ("image/png", "application/pdf");
    // Файл диалога: parent_id совпадает с id старого сообщения 3.
    file(c, "im_message", 3, None, png, false);
    for n in 0..11 {
        let mime = if n % 2 == 0 { png } else { pdf };
        file(c, "request", REQ_FILES, Some(MSG_11_FILES), mime, false);
    }
    file(c, "request", REQ_FILES, Some(MSG_FILE_ONLY), pdf, false);
    file(c, "request", REQ_FILES, Some(MSG_SOFT_DELETED), png, false);
    file(c, "request", REQ_FILES, Some(MSG_SOFT_DELETED), pdf, true);
    // Мягко удалённый файл остался у поглощённой заявки, сообщение уехало.
    file(c, "request", REQ_SOURCE, Some(4), png, true);
    // Файл самой заявки: не из чата.
    file(c, "request", REQ_FILES, None, pdf, false);
    // Файл сироты и черновик.
    file(c, "request", REQ_GHOST, Some(MSG_ORPHAN), pdf, false);
    file(c, "message_draft", REQ_FILES, None, png, false);
}

fn seed_state(c: &Connection) {
    // Отметки: (пользователь, заявка, id сообщения, id события).
    // SIDOROV и MANAGER прочитали объединённую заявку частично: ниже
    // прочитанного по времени остаётся непрочитанное.
    for (user, req, msg, audit) in [
        (ADMIN, REQ_MERGED, 8, 1),
        (SIDOROV, REQ_MERGED, 3, 4),
        (MANAGER, REQ_MERGED, 2, 0),
        (ADMIN, REQ_FILES, MSG_11_FILES, 2),
        (PETROV, REQ_FILES, 0, 2),
        (MANAGER, REQ_TEXTS, MSG_BLANK, 5),
        (PETROV, REQ_DELETED, 20, 0),
    ] {
        c.execute(
            "INSERT INTO chat_reads (user_id, request_id, last_message_id, last_audit_id,
                                     updated_at_utc) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![user, req, msg, audit, NOW + 100],
        )
        .expect("отметка");
    }
    // NO_MARKS заглушил заявку, не открывая её.
    c.execute(
        "INSERT INTO chat_mutes (user_id, request_id, muted_at_utc)
         VALUES (?1, ?2, ?5), (?3, ?4, ?5)",
        params![NO_MARKS, REQ_TEXTS, SIDOROV, REQ_MERGED, NOW + 100],
    )
    .expect("заглушения");
}

// ------------------------------------------------------------- чтение и дамп

pub fn strings(c: &Connection, sql: &str) -> Vec<String> {
    c.prepare(sql)
        .expect("prepare")
        .query_map([], |r| r.get(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("rows")
}

pub fn dump(c: &Connection, table: &str) -> Vec<String> {
    let cols = strings(
        c,
        &format!("SELECT 'quote(\"' || name || '\")' FROM pragma_table_info('{table}')"),
    )
    .join(" || '|' || ");
    strings(c, &format!("SELECT {cols} FROM \"{table}\" ORDER BY 1"))
}

pub fn count(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |r| r.get(0)).expect("count")
}

pub fn ints(c: &Connection, sql: &str) -> Vec<i64> {
    c.prepare(sql)
        .expect("prepare")
        .query_map([], |r| r.get(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("rows")
}

/// Все таблицы базы целиком, включая служебные таблицы поиска и `sqlite_sequence`.
pub fn dump_all(c: &Connection) -> Vec<(String, Vec<String>)> {
    strings(
        c,
        "SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name",
    )
    .into_iter()
    .map(|t| {
        let rows = dump(c, &t);
        (t, rows)
    })
    .collect()
}
