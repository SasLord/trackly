//! Стенд чата заявок для просмотра в браузере (фаза 55, план 10; перенос - фаза 56, план 35).
//!
//! Временная база создаётся версии 79 (`run_up_to`), засевается ВЫМЫШЛЕННОЙ старой
//! перепиской (`chat_*`) и открывается настоящим `AppCtx::build`: миграции и перенос в
//! `im_*` идут тем же путём, что у пользователя. Дальше НАСТОЯЩИЙ `build_router` со
//! встроенным `ui/dist` на 127.0.0.1 (HTTPS, самоподписанный сертификат). Стенд проверяет
//! путь браузера; десктоп (WebView2, Tauri invoke) он не проверяет.
//!
//! Участников заявки приложение добавляет только само (при объединении ремонтных
//! заявок) и никогда не удаляет — в интерфейсе такой операции нет. Поэтому стенд
//! добавляет к роутеру ТОЛЬКО СВОИ адреса `/stand/participant/{add,remove,status}`;
//! в приложении их нет. После изменения состава стенд шлёт `access_changed`
//! тем же событием, каким обязан сообщать об этом сервер.
//!
//! Пароли - константы ниже: это засев временной БД, не секрет.
//!
//! Запуск (не входит в обычный прогон, `#[ignore]`), подробно - `docs/TESTING.md`:
//! `pnpm --dir ui build && TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 \
//!  cargo test -p trackly-app --test stand_chat_access -- --ignored --nocapture`
//! Переменные: STAND_PORT (18455), STAND_HOLD_FILE (флаг; удалить файл = остановка),
//! STAND_MAX_SECS (3600), STAND_BREAK_MIGRATION=1 (перенос срывается, вкладка «Чат»
//! отвечает «не перенесена»).

use std::io::Write;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use axum::routing::get;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use trackly_app::context::AppCtx;
use trackly_app::dto::printer::WsEvent;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::server::{presence_ticker, start_server_on_addr, tls};
use trackly_app::services::attachment_store::AttachmentStore;
use trackly_app::services::auth::hash_password;
use trackly_core::auth::Role;
use trackly_core::primitives::secret::Secret;
use trackly_infra::db::{migrations, pragmas::apply_writer_pragmas};
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::paths::resolve_attachments_dir;

mod attachments_support;
mod im_support;
use im_support::cookie;
use im_support::http::post;

const HOUR: i64 = 3600;
const DAY: i64 = 86_400;

// (id, логин, ФИО, пароль, роль). Имена вымышленные.
type Person = (i64, &'static str, &'static str, &'static str, Role);
const ADMIN: Person = (
    101,
    "uat_admin",
    "Образцов О.О.",
    "Stand-Admin-55",
    Role::Admin,
);
const MANAGER: Person = (
    102,
    "uat_manager",
    "Петров П.П.",
    "Stand-Manager-55",
    Role::Manager,
);
const MANAGER2: Person = (
    103,
    "uat_manager2",
    "Волков В.В.",
    "Stand-Manager2-55",
    Role::Manager,
);
/// Посторонний: к заявке `REQ_OPEN` его добавляет и убирает адрес стенда.
const EMPLOYEE: Person = (
    104,
    "uat_employee",
    "Сидорова А.А.",
    "Stand-Employee-55",
    Role::Employee,
);
const AUTHOR: Person = (
    105,
    "uat_author",
    "Иванов И.И.",
    "Stand-Author-55",
    Role::Employee,
);
const PARTICIPANT: Person = (
    106,
    "uat_participant",
    "Орлов О.О.",
    "Stand-Participant-55",
    Role::Employee,
);
const PEOPLE: [Person; 6] = [ADMIN, MANAGER, MANAGER2, EMPLOYEE, AUTHOR, PARTICIPANT];
/// Удалённый (мягко) сотрудник: имя у старых сообщений остаётся.
const GONE: i64 = 107;

/// Ремонтная в сервисе: два захода, длинная лента, частично прочитана.
const REQ_LONG: i64 = 1;
/// Объединена в `REQ_LONG`.
const REQ_MERGED: i64 = 2;
/// Выполнена, длинный комментарий специалиста.
const REQ_DONE: i64 = 3;
/// Открытая: сообщение без автора, удалённый сотрудник, файлы.
const REQ_OPEN: i64 = 4;
const REQ_DELETED: i64 = 5;
const REQ_REJECTED: i64 = 6;
/// Отменена автором, сообщений нет.
const REQ_CANCELLED: i64 = 7;
/// Открыта, сообщений нет.
const REQ_EMPTY: i64 = 8;
/// Выполнена, но журнал событий пуст (старая заявка).
const REQ_NO_EVENTS: i64 = 9;
/// Ремонт: «возвращено из сервиса» и «выполнена» в одну секунду.
const REQ_REPAIRED: i64 = 10;
/// Ремонт без устройства, в работе.
const REQ_NO_DEVICE: i64 = 11;
/// Открытые заявки под отдельные сценарии: чтобы они не мешали друг другу.
const REQ_SPARE: std::ops::RangeInclusive<i64> = 12..=16;
/// Ремонтные: в 17 устройство есть, в 18 нет; указав его в 18, их объединяют.
const REQ_JOIN: [i64; 2] = [17, 18];
/// Ещё открытые заявки под сценарии.
const REQ_SPARE_2: std::ops::RangeInclusive<i64> = 19..=22;
/// Ремонт отменён специалистом.
const REQ_REPAIR_CANCELLED: i64 = 23;

const PLACE_ROOM: i64 = 902;
const PLACE_SERVICE: i64 = 903;
const DEV_LONG: i64 = 901;
const DEV_JOIN: i64 = 902;

const LONG_NOTES: &str = "Лампа заменена, светильник собран и проверен.\n\
1. Снят плафон, найден перегоревший патрон.\n2. Патрон заменён.\n3. Проверена проводка.\n\
4. Установлена новая лампа.\n5. Проверено включение от обоих выключателей.\n\
6. Плафон протёрт и установлен.\n7. Крепление подтянуто.\n8. Стол убран.\n\
9. Инструкция: https://example.org/lamp\n10. Запасная лампа лежит в шкафу.\n\
11. Если лампа снова погаснет, напишите новую заявку.\n12. Работы закончены.";

fn exec(c: &Connection, sql: &str, p: impl rusqlite::Params) {
    c.execute(sql, p).unwrap_or_else(|e| panic!("{sql}: {e}"));
}

/// Старая база: то, что лежало бы у пользователя до обновления.
struct Old<'a> {
    c: &'a Connection,
    store: AttachmentStore,
    now: i64,
}

impl Old<'_> {
    #[allow(clippy::too_many_arguments)]
    fn request(
        &self,
        id: i64,
        rtype: &str,
        status: &str,
        author: i64,
        text: &str,
        notes: Option<&str>,
        ago: i64,
        logged: bool,
    ) {
        let at = self.now - ago;
        exec(
            self.c,
            "INSERT INTO requests (id, request_type, status, requested_by_user_id, description, \
                                   resolution_notes, created_at_utc, updated_at_utc) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![id, rtype, status, author, text, notes, at],
        );
        if logged {
            self.event(id, "create", author, None, ago);
        }
    }

    fn event(&self, req: i64, action: &str, user: i64, payload: Option<Value>, ago: i64) -> i64 {
        exec(
            self.c,
            "INSERT INTO audit_log (entity_type, entity_id, action, user_id, payload_json, \
                                    created_at_utc) VALUES ('request', ?1, ?2, ?3, ?4, ?5)",
            params![
                req,
                action,
                user,
                payload.map(|p| p.to_string()),
                self.now - ago
            ],
        );
        self.c.last_insert_rowid()
    }

    fn msg(&self, req: i64, author: Option<i64>, body: &str, ago: i64, from: Option<i64>) -> i64 {
        exec(
            self.c,
            "INSERT INTO chat_messages (request_id, author_user_id, body, created_at_utc, \
                                        moved_from_request_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![req, author, body, self.now - ago, from],
        );
        self.c.last_insert_rowid()
    }

    /// Файл с настоящим содержимым; `message` - из чата, иначе приложен к самой заявке.
    #[allow(clippy::too_many_arguments)]
    fn file(
        &self,
        req: i64,
        message: Option<i64>,
        name: &str,
        mime: &str,
        data: &[u8],
        ago: i64,
        gone: bool,
    ) -> i64 {
        let hash: String = Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let mut temp = self.store.begin_staging().expect("временный файл");
        temp.write_all(data).expect("содержимое");
        self.store.commit_staged(temp, &hash).expect("файл");
        exec(
            self.c,
            "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes, \
                                      content_hash, uploaded_by_user_id, created_at_utc, \
                                      deleted_at_utc, deleted_by_user_id, message_id) \
             VALUES ('request', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                req,
                name,
                mime,
                data.len() as i64,
                hash,
                AUTHOR.0,
                self.now - ago,
                gone.then_some(self.now - ago + 60),
                gone.then_some(MANAGER.0),
                message
            ],
        );
        let id = self.c.last_insert_rowid();
        let payload = json!({"attachment_id": id, "name": name, "message_id": message});
        self.event(
            req,
            "custom:attachment_added",
            AUTHOR.0,
            Some(payload.clone()),
            ago,
        );
        if gone {
            self.event(
                req,
                "custom:attachment_deleted",
                MANAGER.0,
                Some(payload),
                ago - 60,
            );
        }
        id
    }

    fn read(&self, user: i64, req: i64, message: i64) {
        exec(
            self.c,
            "INSERT INTO chat_reads (user_id, request_id, last_message_id, last_audit_id, \
                                     updated_at_utc) \
             VALUES (?1, ?2, ?3, (SELECT COALESCE(MAX(id), 0) FROM audit_log), ?4)",
            params![user, req, message, self.now - 60],
        );
    }
}

fn seed_people_and_places(o: &Old) {
    for (id, login, full, password, role) in PEOPLE {
        let hash = hash_password(&Secret::new(password.to_string())).expect("пароль");
        exec(
            o.c,
            "INSERT INTO users (id, login, full_name, password_hash, role, created_at_utc, \
                                updated_at_utc) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![id, login, full, hash, role.as_str(), o.now - 30 * DAY],
        );
    }
    exec(
        o.c,
        "INSERT INTO users (id, login, full_name, role, is_active, created_at_utc, \
                            updated_at_utc, deleted_at_utc) \
         VALUES (?1, 'uat_gone', 'Белов Б.Б.', 'employee', 0, ?2, ?2, ?2)",
        params![GONE, o.now - 5 * DAY],
    );
    for (id, parent, kind, name, storage) in [
        (901, None, "building", "Учебный корпус", 0),
        (PLACE_ROOM, Some(901), "room", "Переговорная", 0),
        (PLACE_SERVICE, None, "outdoor", "Сервис-центр", 0),
        (904, Some(901), "room", "Склад", 1),
    ] {
        exec(
            o.c,
            "INSERT INTO places (id, parent_id, kind, name, is_storage, created_at_utc, \
                                 updated_at_utc) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![id, parent, kind, name, storage, o.now - 30 * DAY],
        );
    }
    for (id, name, inv, status, place) in [
        (DEV_LONG, "Проектор учебный", "ИНВ-901", 5, PLACE_SERVICE),
        (DEV_JOIN, "Монитор учебный", "ИНВ-902", 2, PLACE_ROOM),
    ] {
        exec(
            o.c,
            "INSERT INTO devices (id, type_id, name, inventory_number, status_id, place_id, \
                                  created_at_utc, updated_at_utc) \
             VALUES (?1, 1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![id, name, inv, status, place, o.now - 30 * DAY],
        );
    }
}

/// Ремонтная заявка с двумя заходами: лента длиннее одной страницы, полоса состояния
/// указывает на событие, которого в открытой странице нет.
fn seed_long(o: &Old) {
    let (a, m, p) = (AUTHOR.0, MANAGER.0, PARTICIPANT.0);
    o.request(
        REQ_LONG,
        "repair",
        "in_repair",
        a,
        "Проектор не включается.",
        None,
        12 * DAY,
        true,
    );
    exec(
        o.c,
        "UPDATE requests SET printer_device_id = ?2, assigned_to_user_id = ?3, repair_moved = 1, \
                             repair_origin_place_id = ?4 WHERE id = ?1",
        params![REQ_LONG, DEV_LONG, m, PLACE_ROOM],
    );
    for (seq, sent, returned) in [(1, 11 * DAY, Some(8 * DAY)), (2, 3 * DAY, None)] {
        exec(
            o.c,
            "INSERT INTO repair_visits (request_id, device_id, seq, service_place_id, \
                 from_place_id, sent_at_utc, returned_at_utc, giver_name, receiver_name, \
                 fault_description, act_number, created_by_user_id, created_at_utc, updated_at_utc) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'Петров П.П.', 'Смирнов С.С.', \
                     'Не включается', 'С-90' || ?3, ?8, ?6, ?6)",
            params![
                REQ_LONG,
                DEV_LONG,
                seq,
                PLACE_SERVICE,
                PLACE_ROOM,
                o.now - sent,
                returned.map(|r| o.now - r),
                m
            ],
        );
    }
    let service = || Some(json!({"notes": "Сервис-центр"}));
    let store = json!({"notes": "Учебный корпус / Склад"});
    o.event(
        REQ_LONG,
        "custom:repair_accept",
        m,
        Some(store.clone()),
        12 * DAY - HOUR,
    );
    o.event(REQ_LONG, "custom:repair_send", m, service(), 11 * DAY);
    o.file(
        REQ_LONG,
        None,
        "foto-proektora.png",
        "image/png",
        &attachments_support::png_sized(640, 420),
        10 * DAY,
        false,
    );
    o.event(REQ_LONG, "custom:repair_receive", m, None, 8 * DAY);
    o.event(
        REQ_LONG,
        "custom:repair_move",
        m,
        Some(store),
        8 * DAY - HOUR,
    );
    o.event(REQ_LONG, "custom:repair_send", m, service(), 3 * DAY);
    for n in 0..40 {
        let who = if n % 3 == 0 { m } else { a };
        o.msg(
            REQ_LONG,
            Some(who),
            &format!("Первый заход, сообщение {}.", n + 1),
            11 * DAY - n * HOUR,
            None,
        );
    }
    let mut read_by_author = 0;
    for n in 0..110 {
        let who = [a, m, p, m][(n % 4) as usize];
        let id = o.msg(
            REQ_LONG,
            Some(who),
            &format!("Второй заход, сообщение {}.", n + 1),
            3 * DAY - HOUR - n * 1500,
            None,
        );
        if n == 100 {
            read_by_author = id;
        }
    }
    // Объединённая заявка: её сообщения стоят между своими по времени.
    o.request(
        REQ_MERGED,
        "repair",
        "cancelled",
        p,
        "Проектор мигает и гаснет.",
        None,
        22 * HOUR,
        true,
    );
    let from = Some(REQ_MERGED);
    for (who, text, ago) in [
        (p, "Проектор мигает, посмотрите, пожалуйста.", 21 * HOUR),
        (m, "Это тот же проектор, он уже в сервисе.", 20 * HOUR),
        (p, "Понял, жду.", 20 * HOUR - 30),
    ] {
        o.msg(REQ_LONG, Some(who), text, ago, from);
    }
    o.event(
        REQ_MERGED,
        "custom:repair_merged_into",
        m,
        Some(json!({"notes": "Объединена с заявкой №1", "into_request_id": REQ_LONG})),
        19 * HOUR,
    );
    o.event(
        REQ_LONG,
        "repair_merge",
        m,
        Some(json!({"notes": "Проектор мигает и гаснет.", "merged_request_id": REQ_MERGED})),
        19 * HOUR,
    );
    exec(
        o.c,
        "INSERT INTO request_participants (request_id, user_id, joined_at_utc) VALUES (?1, ?2, ?3)",
        [REQ_LONG, p, o.now - 19 * HOUR],
    );
    let last = o.msg(
        REQ_LONG,
        Some(m),
        "Сервис обещает вернуть проектор на этой неделе.",
        2 * HOUR,
        None,
    );
    o.read(a, REQ_LONG, read_by_author);
    o.read(m, REQ_LONG, last);
}

fn seed_other_requests(o: &Old) {
    let (a, m, p) = (AUTHOR.0, MANAGER.0, PARTICIPANT.0);
    let png = attachments_support::png_sized;

    o.request(
        REQ_DONE,
        "free_form",
        "completed",
        a,
        "Не горит лампа.",
        Some(LONG_NOTES),
        6 * DAY,
        true,
    );
    o.event(REQ_DONE, "custom:accept", m, None, 6 * DAY - HOUR);
    o.msg(REQ_DONE, Some(a), "Лампа на втором столе.", 5 * DAY, None);
    let last = o.msg(REQ_DONE, Some(m), "Вижу, меняем.", 5 * DAY - HOUR, None);
    o.event(REQ_DONE, "custom:complete", m, None, 5 * DAY - 2 * HOUR);
    o.read(a, REQ_DONE, last);
    o.read(m, REQ_DONE, last);

    o.request(
        REQ_OPEN,
        "free_form",
        "open",
        a,
        "Не работает настольная лампа в переговорной.",
        None,
        2 * DAY,
        true,
    );
    o.msg(
        REQ_OPEN,
        None,
        "Сообщение, чей автор стёрт из базы.",
        2 * DAY - HOUR,
        None,
    );
    o.msg(
        REQ_OPEN,
        Some(GONE),
        "Сообщение удалённого сотрудника.",
        2 * DAY - 2 * HOUR,
        None,
    );
    let one = o.msg(REQ_OPEN, Some(a), "Фото лампы.", DAY, None);
    o.file(
        REQ_OPEN,
        Some(one),
        "lampa.png",
        "image/png",
        &png(320, 240),
        DAY,
        false,
    );
    let two = o.msg(
        REQ_OPEN,
        Some(a),
        "Один файл потом убрали.",
        DAY - HOUR,
        None,
    );
    let pdf = b"%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n";
    o.file(
        REQ_OPEN,
        Some(two),
        "opisanie.pdf",
        "application/pdf",
        pdf,
        DAY - HOUR,
        false,
    );
    o.file(
        REQ_OPEN,
        Some(two),
        "staroe-foto.png",
        "image/png",
        &png(200, 150),
        DAY - HOUR,
        true,
    );
    let last = o.msg(
        REQ_OPEN,
        Some(m),
        "Принято, посмотрим сегодня.",
        3 * HOUR,
        None,
    );
    o.read(a, REQ_OPEN, last);
    o.read(m, REQ_OPEN, last);

    o.request(
        REQ_DELETED,
        "free_form",
        "open",
        a,
        "Заявка создана по ошибке.",
        None,
        4 * DAY,
        true,
    );
    let in_deleted = o.msg(
        REQ_DELETED,
        Some(a),
        "Сообщение в удалённой заявке.",
        4 * DAY - HOUR,
        None,
    );
    o.file(
        REQ_DELETED,
        Some(in_deleted),
        "oshibka.png",
        "image/png",
        &png(180, 120),
        4 * DAY - HOUR,
        false,
    );
    exec(
        o.c,
        "UPDATE requests SET deleted_at_utc = ?2 WHERE id = ?1",
        [REQ_DELETED, o.now - 3 * DAY],
    );
    o.event(REQ_DELETED, "delete", ADMIN.0, None, 3 * DAY);

    o.request(
        REQ_REJECTED,
        "free_form",
        "rejected",
        p,
        "Нужен второй монитор.",
        Some("Свободных мониторов нет."),
        2 * DAY,
        true,
    );
    o.msg(REQ_REJECTED, Some(p), "Можно и старый.", 2 * DAY - 60, None);
    o.event(REQ_REJECTED, "custom:reject", m, None, DAY);

    o.request(
        REQ_CANCELLED,
        "free_form",
        "cancelled",
        a,
        "Скрипит стул.",
        None,
        DAY,
        true,
    );
    o.event(REQ_CANCELLED, "custom:cancel", a, None, DAY - HOUR);

    o.request(
        REQ_EMPTY,
        "free_form",
        "open",
        a,
        "Нужен удлинитель.",
        None,
        1800,
        true,
    );

    o.request(
        REQ_NO_EVENTS,
        "free_form",
        "completed",
        a,
        "Старая заявка без журнала.",
        Some(LONG_NOTES),
        20 * DAY,
        false,
    );
    o.msg(
        REQ_NO_EVENTS,
        Some(a),
        "Спасибо, всё работает.",
        19 * DAY,
        None,
    );

    o.request(
        REQ_REPAIRED,
        "repair",
        "completed",
        a,
        "Мерцает экран.",
        Some("Заменён блок питания.\nПроверено два часа."),
        3 * DAY,
        true,
    );
    let service = json!({"notes": "Сервис-центр"});
    o.event(
        REQ_REPAIRED,
        "custom:repair_accept",
        m,
        None,
        3 * DAY - HOUR,
    );
    o.event(
        REQ_REPAIRED,
        "custom:repair_send",
        m,
        Some(service),
        2 * DAY,
    );
    o.event(REQ_REPAIRED, "custom:repair_receive", m, None, DAY);
    o.event(REQ_REPAIRED, "custom:repair_complete", m, None, DAY);

    o.request(
        REQ_NO_DEVICE,
        "repair",
        "in_progress",
        a,
        "Гудит что-то под столом.",
        None,
        DAY,
        true,
    );
    o.event(REQ_NO_DEVICE, "custom:repair_accept", m, None, 5 * HOUR);

    for id in REQ_SPARE.chain(REQ_SPARE_2) {
        let text = format!("Заявка для проверки {id}.");
        o.request(id, "free_form", "open", a, &text, None, 6 * HOUR, true);
        o.msg(id, Some(a), "Добрый день, жду ответа.", 6 * HOUR - 60, None);
        let last = o.msg(id, Some(m), "Смотрю.", 5 * HOUR, None);
        o.read(a, id, last);
        o.read(m, id, last);
    }

    for (id, author, text) in [
        (REQ_JOIN[0], a, "Монитор не включается."),
        (REQ_JOIN[1], p, "Чёрный экран в переговорной."),
    ] {
        o.request(id, "repair", "open", author, text, None, 4 * HOUR, true);
        o.msg(
            id,
            Some(author),
            &format!("Пишу в заявку {id}."),
            3 * HOUR - id,
            None,
        );
    }
    exec(
        o.c,
        "UPDATE requests SET printer_device_id = ?2 WHERE id = ?1",
        [REQ_JOIN[0], DEV_JOIN],
    );

    o.request(
        REQ_REPAIR_CANCELLED,
        "repair",
        "cancelled",
        a,
        "Ремонт не понадобился.",
        None,
        2 * DAY,
        true,
    );
    o.event(REQ_REPAIR_CANCELLED, "custom:repair_cancel", m, None, DAY);
}

/// База версии 79 там, где её ищет программа.
fn old_base(paths: &trackly_infra::Paths, spoil: bool) {
    let mut c = Connection::open(paths.db_path()).expect("open");
    apply_writer_pragmas(&c).expect("pragmas");
    migrations::run_up_to(&mut c, 79).expect("migrate to 79");
    let store = AttachmentStore::new(resolve_attachments_dir(paths.db_path(), ""));
    store.ensure_dirs().expect("каталог вложений");
    let o = Old {
        c: &c,
        store,
        now: time::OffsetDateTime::now_utc().unix_timestamp(),
    };
    seed_people_and_places(&o);
    seed_long(&o);
    seed_other_requests(&o);
    if spoil {
        // Новая модель такого длинного сообщения не принимает: перенос откатится целиком.
        o.msg(REQ_DONE, Some(AUTHOR.0), &"Ъ".repeat(20_001), 60, None);
    }
    c.close().expect("закрытие");
}

async fn ok(ctx: &AppCtx, name: &str, ck: &str, body: Value) -> Value {
    let (st, r) = post(ctx, name, ck, body).await;
    assert!(st.is_success(), "{name}: {st} {r}");
    r
}

/// Обычные беседы: цель пересылки и счётчик раздела «Чат».
async fn seed_dialog(ctx: &AppCtx, ck_manager: &str) {
    let dialog = json!({"peerUserId": AUTHOR.0});
    let dialog = ok(ctx, "im_open_dialog", ck_manager, dialog).await["id"].clone();
    let room = json!({"title": "Учебная комната", "memberUserIds": [ADMIN.0, AUTHOR.0]});
    let room = ok(ctx, "im_room_create", ck_manager, room).await["id"].clone();
    for (conv, cid, text) in [
        (
            &dialog,
            "stand-d-1",
            "Личное сообщение, к заявкам не относится.",
        ),
        (&room, "stand-r-1", "Сообщение в комнате."),
    ] {
        let body = json!({"conversationId": conv, "clientMsgId": cid, "text": text});
        ok(ctx, "im_send", ck_manager, body).await;
    }
}

/// Добавляет или убирает участника и отвечает, участник ли он после этого.
async fn set_participant(
    ctx: AppCtx,
    request_id: i64,
    user_id: i64,
    present: Option<bool>,
) -> String {
    let now = ctx.clock.unix_seconds();
    let (changed, members) = ctx
        .writer
        .execute(move |conn| {
            let mut changed = 0;
            match present {
                Some(true) => {
                    changed = conn
                        .execute(
                            "INSERT OR IGNORE INTO request_participants \
                         (request_id, user_id, joined_at_utc) VALUES (?1, ?2, ?3)",
                            [request_id, user_id, now],
                        )
                        .map_err(map_rusqlite)?;
                }
                Some(false) => {
                    changed = conn
                        .execute(
                            "DELETE FROM request_participants \
                         WHERE request_id = ?1 AND user_id = ?2",
                            [request_id, user_id],
                        )
                        .map_err(map_rusqlite)?;
                }
                None => {}
            }
            let members = conn
                .query_row(
                    "SELECT COUNT(*) FROM request_participants \
                     WHERE request_id = ?1 AND user_id = ?2",
                    [request_id, user_id],
                    |r| r.get::<_, i64>(0),
                )
                .map_err(map_rusqlite)?;
            Ok((changed, members))
        })
        .await
        .expect("participant");
    if changed > 0 {
        // Без подписчиков отправка возвращает ошибку - это не сбой стенда.
        let _ = ctx.ws_broadcast.send(WsEvent::AccessChanged { user_id });
    }
    if members > 0 {
        format!("Сотрудник uat_employee — участник заявки №{request_id}\n")
    } else {
        format!("Сотрудник uat_employee — НЕ участник заявки №{request_id}\n")
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "stand: запускать вручную -- --ignored"]
async fn stand_serves_chat_access() {
    tls::ensure_crypto_provider();

    let dir = tempfile::TempDir::new().expect("tempdir");
    let paths = trackly_infra::Paths::resolve_for_exe_dir(dir.keep()).expect("paths");
    let config = trackly_infra::AppConfig::default();
    let log_guard = trackly_app::logging::init(&paths, &config).unwrap_or_else(|_| {
        let (_nb, guard) = tracing_appender::non_blocking(std::io::sink());
        guard
    });
    let broken = std::env::var("STAND_BREAK_MIGRATION").is_ok_and(|v| v == "1");
    old_base(&paths, broken);
    let ctx = AppCtx::build(paths, config, log_guard)
        .await
        .expect("AppCtx::build");

    let ck_manager = cookie(&ctx, MANAGER.0, MANAGER.4).await;
    let state = ok(
        &ctx,
        "request_chat_open",
        &ck_manager,
        json!({"requestId": REQ_LONG}),
    )
    .await["state"]
        .clone();
    assert_eq!(state, if broken { "not_migrated" } else { "ok" });
    seed_dialog(&ctx, &ck_manager).await;

    let session_store = RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone());
    let participant = |present: Option<bool>| {
        let ctx = ctx.clone();
        get(move || set_participant(ctx.clone(), REQ_OPEN, EMPLOYEE.0, present))
    };
    let router = build_router(&ctx, session_store)
        .route("/stand/participant/add", participant(Some(true)))
        .route("/stand/participant/remove", participant(Some(false)))
        .route("/stand/participant/status", participant(None));

    let port: u16 = std::env::var("STAND_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(18455);
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let bundle = tls::generate_self_signed("127.0.0.1").expect("self-signed");
    let token = ctx.shutdown.child_token();
    // Без него присутствие собеседников на экране не обновляется.
    presence_ticker::spawn_presence_ticker(&ctx, token.clone());
    let server = tokio::spawn(start_server_on_addr(
        router,
        addr,
        bundle.acceptor,
        token.clone(),
    ));

    let hold = std::env::var("STAND_HOLD_FILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("trackly-stand-chat-access-hold"));
    std::fs::write(&hold, b"remove this file to stop the stand").expect("hold file");
    let max_secs: u64 = std::env::var("STAND_MAX_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3600);

    let base = format!("https://127.0.0.1:{port}");
    println!("STAND READY: {base}/");
    for (_, login, full, password, _) in PEOPLE {
        println!("STAND LOGIN: {login} / {password}  ({full})");
    }
    println!("STAND CHAT STATE: {state}");
    println!("STAND REQUEST: №{REQ_OPEN} (открытая, автор uat_author)");
    println!("STAND ADD PARTICIPANT:    {base}/stand/participant/add");
    println!("STAND REMOVE PARTICIPANT: {base}/stand/participant/remove");
    println!("STAND HOLD FILE: {}", hold.display());

    let started = Instant::now();
    while hold.exists() && started.elapsed() < Duration::from_secs(max_secs) {
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    let _ = std::fs::remove_file(&hold);
    token.cancel();
    ctx.shutdown.cancel();
    let _ = tokio::time::timeout(Duration::from_secs(10), server).await;
    println!("STAND STOPPED");
}
