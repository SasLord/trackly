//! Позиционные гейты мессенджера (Phase 47-10, T-47-44, T-47-45, T-47-47).
//!
//! * Гейт A/B (`im_changed`): в `im_service.rs` каждая функция с
//!   `writer.execute(` обязана иметь письменный вердикт (`VERDICTS`); у функции
//!   «публикует» сигнал стоит ПОСЛЕ `.await` писателя (а не внутри замыкания и не
//!   до него), у функции «не публикует» его нет вовсе. Счёт вхождений слеп к
//!   порядку, поэтому проверка позиционная.
//!   Публикация - вызов `ImPublisher` (Phase 56): он сам выбирает `ImHub` или `WsEvent`
//!   по виду беседы.
//! * Гейт F (единственный издатель): `.publish(` / `.publish_all(` в `trackly-app/src`
//!   есть только в файлах `HUB_PUBLISHERS`. Прямая публикация обошла бы выбор канала, и
//!   сигнал заявки ушёл бы в Link и в список бесед.
//! * Гейт C (инвентарь от репозитория): вызовы мутирующих операций `im_ops`
//!   во всех `crates/*/src` — ровно из перечисленных функций; мутирующие методы
//!   репозитория IM не вызываются вне `im_ops`/`im_service`.
//! * Гейт D (снимки ревизий, D-13): любой `UPDATE im_messages`, меняющий
//!   `body_json`/`body_text`/`deleted_*`/`purged_at_utc` (и любой `DELETE`/`REPLACE`),
//!   лежит в функции, которая вызывает `snapshot_message_revision_on(` РАНЬШЕ
//!   этой записи. Сегодня таких записей нет (есть только `reply_to_id`); гейт
//!   краснит их появление без снимка — задел Фазы 50.
//!   Фаза 50-04 добавила два позиционных правила к тому же гейту: D-07 — после записи
//!   `body_text` (и после `DELETE FROM im_messages`) в той же функции стоит
//!   `fts_update_on(` / `fts_delete_on(`; любой `SET rev` в `im_messages` лежит в функции,
//!   где снимок стоит РАНЬШЕ записи (реакции и закрепление бампят `rev` тем же путём).
//!   Фаза 56-15: перенумерация при объединении заявок освобождена поимённо
//!   (`RENUMBER_EXEMPT`), пока не трогает содержимое.
//! * Гейт G (TOCTOU, 41.5 D-07): право писать решает `require_can_write(` внутри замыкания
//!   писателя, между началом транзакции и коммитом (`WRITE_CHECKED`). Проверка до писателя
//!   пропустила бы запись в заявку, закрытую между чтением и записью.
//! * Гейт H: чат не перечитывает дерево мест (`TREE_SIGNALS`) ни в одном своём сервисе.
//! * Мутационные доказательства: удаление, перестановка, вынос в замыкание,
//!   незарегистрированная функция; каждый якорь встречается ровно один раз.
//!
//! Публикацию путей отключения (`auth.rs`, `request_service.rs`) держит
//! `im_disable_paths_gate`; здесь только их места в инвентаре вызовов.

use std::path::{Path, PathBuf};

const SERVICE: &str = "src/services/im_service.rs";
/// Сервис модерации (Фаза 52): свои вердикты, существующие числа im_service не меняются.
/// Вердикт обязан быть у КАЖДОГО владельца writer.execute, включая системные функции
/// без caller (close_key, sweep, close_link_modes, restore_unpaired: публикация false).
const SERVICE_MOD: &str = "src/services/im_moderation_service.rs";
const VERDICTS_MOD: &[(&str, bool, &str)] = &[
    (
        "mode_enable",
        false,
        "режим расследования: запись mode_on в журнал, сигнала мессенджера нет",
    ),
    (
        "mode_disable",
        false,
        "выключение режима: запись mode_off в журнал, сигнала мессенджера нет",
    ),
    (
        "close_key",
        false,
        "системный вызов без caller: закрытие режима при выходе или потере роли, сигнала нет",
    ),
    (
        "sweep",
        false,
        "системный вызов без caller: закрытие просроченных режимов записью timeout, сигнала нет",
    ),
    (
        "close_link_modes",
        false,
        "системный вызов без caller: закрытие режимов прежнего запуска Link, сигнала нет",
    ),
    (
        "restore_unpaired",
        false,
        "системный вызов без caller: парность журнала при старте (restart), сигнала нет",
    ),
    (
        "message_purge",
        true,
        "стирание навсегда: сигнал im_changed членам беседы после коммита (у заявки с файлами ещё attachments_changed), файлы удаляются после сигнала",
    ),
    (
        "message_delete",
        true,
        "удаление чужого сообщения администратором: сигнал im_changed членам беседы после коммита",
    ),
    (
        "deleted_show",
        false,
        "«Показать» удалённое: только запись deleted_show в журнал в той же транзакции, сигнала нет",
    ),
    (
        "conversation_open",
        false,
        "открытие чужой беседы: только запись conv_open в журнал в той же транзакции, сигнала нет, прочтения не двигаются",
    ),
    (
        "revisions",
        false,
        "история правок чужого сообщения: только запись revisions_open в журнал в той же транзакции, сигнала нет, текст в журнал не пишется",
    ),
    (
        "file_download_log",
        false,
        "скачивание файла чужой беседы: только запись file_download в журнал в той же транзакции, сигнала нет, имя файла в журнал не пишется",
    ),
    (
        "author_assign",
        true,
        "назначение Автора администратором: системные строки и смена ролей, сигнал im_changed активным членам после коммита; режим не нужен (D-17)",
    ),
    (
        "room_archive",
        true,
        "перенос комнаты в архив: системная строка, сигнал im_changed членам после коммита; режим не нужен (D-17)",
    ),
    (
        "room_unarchive",
        true,
        "возврат комнаты из архива (с Автором или без): сигнал im_changed активным членам после коммита; режим не нужен (D-17)",
    ),
    (
        "room_open_to_all",
        true,
        "открытие комнаты для всех: смена вида и системная строка, сигнал im_changed всем получившим доступ после коммита; режим не нужен",
    ),
];
/// Сколько функций модерации публикуют; поднимается планами 07 и 17.
const PUBLISHING_MOD: usize = 6;
/// Сервис чата заявки (Фаза 56): свои вердикты.
const SERVICE_REQ: &str = "src/services/request_chat_service.rs";
const VERDICTS_REQ: &[(&str, bool, &str)] = &[
    (
        "events_read",
        true,
        "курсор событий заявки: сигнал RequestChatState scope=events только самому пользователю, после коммита и только при движении",
    ),
    (
        "mute",
        true,
        "заглушение заявки: сигнал RequestChatState scope=mute только самому пользователю, после коммита",
    ),
];
const REPO: &str = "../trackly-infra/src/repos/im_sqlite.rs";

/// Функция -> (публикует `im_changed` после писателя, причина).
const VERDICTS: &[(&str, bool, &str)] = &[
    (
        "send_request",
        true,
        "новое сообщение: сигнал получателям; при replay сигнала нет; стирает черновик автора (scope=draft); с файлами в заявке - ещё attachments_changed",
    ),
    (
        "room_create",
        true,
        "создание комнаты растит seq системными строками",
    ),
    (
        "members_add",
        true,
        "добавление/возврат участников; без реальных изменений сигнала нет (effect = None)",
    ),
    (
        "member_remove",
        true,
        "исключение: строка в журнале, оставшиеся участники",
    ),
    (
        "leave",
        true,
        "выход: строка в журнале, возможная автопередача роли или архив",
    ),
    (
        "room_return",
        true,
        "возврат в комнату «для всех»: сигнал im_state_changed scope=list самому пользователю, только если он выходил",
    ),
    (
        "room_open_to_all",
        true,
        "открытие комнаты для всех: смена вида и системная строка, сигнал получившим доступ",
    ),
    (
        "transfer_author",
        true,
        "ручная передача роли: системная строка",
    ),
    (
        "open_dialog",
        false,
        "диалог без системных строк: seq не растёт, список забирается через im_list",
    ),
    (
        "edit",
        true,
        "правка своего сообщения: снимок, rev, FTS в одной транзакции; сигнал получателям после коммита и только при реальном изменении; смена набора файлов в заявке - ещё attachments_changed",
    ),
    (
        "delete",
        true,
        "удаление своего сообщения: снимок, rev, затирание тела, FTS, реакции и закреп в одной транзакции; сигнал после коммита и только при реальном изменении",
    ),
    (
        "react",
        true,
        "реакция: снимок, rev, строка реакции, лимит, счётчик «частых» и строка непрочитанной реакции владельцу в одной транзакции; сигналы после коммита и только при реальном изменении (участникам - im_changed, владельцу сообщения - scope=reaction)",
    ),
    (
        "reactions_seen",
        true,
        "реакции просмотрены (D-08): стираются только строки вызывающего в его беседе; сигнал im_state_changed scope=reaction только ему, после коммита и только при реально стёртых строках",
    ),
    (
        "mentions_seen",
        true,
        "упоминания от правок просмотрены (R-WR-04): стираются только строки вызывающего в его беседе; сигнал im_state_changed scope=read только ему, после коммита и только при реально стёртых строках",
    ),
    (
        "mention_notice_hide",
        true,
        "скрытие пометки об отсутствующих (G2): сигнал im_state_changed scope=mention_notice только автору, после коммита и только при изменённых строках",
    ),
    (
        "message_pin",
        true,
        "закреп сообщения: закрепление порождает системную строку, открепление бампит last_seq без строки; сигнал после коммита и только при реальном изменении",
    ),
    (
        "forward",
        true,
        "пересылка: по сигналу на каждую успешную цель после коммита; replay и отказ цели без сигнала",
    ),
    (
        "pin",
        false,
        "личное закрепление: seq не растёт, клиент берёт im_list",
    ),
    (
        "draft_put",
        true,
        "серверный черновик: сигнал im_state_changed scope=draft самому пользователю, без текста",
    ),
    (
        "link_prefs_set",
        true,
        "оформление: сигнал im_state_changed scope=prefs только самому пользователю",
    ),
    (
        "emoji_use",
        false,
        "частые эмодзи пользователя: сигнала нет, клиент перечитывает список при открытии окна и на resync",
    ),
    (
        "hide",
        true,
        "скрытие беседы вышедшим: сигнал im_state_changed scope=list самому пользователю, только при реальной метке",
    ),
    (
        "mute",
        true,
        "заглушение: сигнал im_state_changed scope=mute только самому пользователю, после коммита",
    ),
    (
        "mark_read",
        true,
        "курсор прочтения: сигнал im_state_changed только при реальном продвижении, после коммита; в заявке - один RequestChatState без владельца всем с доступом",
    ),
];

/// Метки публикации сигнала: методы `ImPublisher`.
const PUBLISH_MARKERS: &[&str] = &[
    "publisher.changed(",
    "publisher.state(",
    "publisher.typing(",
    "publisher.attachments_changed(",
];
/// Функции-помощники, которым публикация принадлежит по определению.
/// `publish_own_list` не метка: у `leave` обязательной остаётся `publisher.changed`.
const PUBLISH_HELPERS: &[&str] = &["publish_own_list"];

/// (файл, причина): кому можно обращаться к `ImHub` напрямую.
const HUB_PUBLISHERS: &[(&str, &str)] = &[
    (
        "trackly-app/src/services/im_publish.rs",
        "издатель: выбирает канал по виду беседы",
    ),
    (
        "trackly-app/src/services/im_hub.rs",
        "сам хаб и его модульные тесты",
    ),
    (
        "trackly-app/src/server/presence_ticker.rs",
        "присутствие видно всем вошедшим и к беседам не относится",
    ),
];

/// Эфемерные сигналы (набор, Фаза 55.2): публикуют без записи. Условия вердикта:
/// в теле нет писателя, а получатели берутся из `recipients_on`.
const EPHEMERAL_PUBLISHERS: &[(&str, &str)] = &[(
    "typing",
    "сигнал набора не пишется в БД (D-16), получатели по доступу",
)];

/// Мутирующие операции `im_ops`: вызываются только из перечисленных мест.
const OPS_MUTATORS: &[&str] = &[
    "create_room_on",
    "create_everyone_room_on",
    "open_dialog_on",
    "add_members_on",
    "remove_member_on",
    "leave_on",
    "return_to_room_on",
    "open_room_to_all_on",
    "open_room_to_all_as_admin_on",
    "transfer_author_on",
    "add_one_member_on",
    "assign_author_on",
    "archive_room_on",
    "unarchive_room_on",
    "detach_user_on",
    "archive_if_empty_on",
    "advance_read_on",
    "advance_request_read_on",
    "advance_events_read_on",
    "upsert_draft_on",
    "delete_draft_on",
    "discard_user_drafts_files_on",
    "prefs_set_on",
    "emoji_use_on",
    "hide_on",
    "mute_set_on",
    "edit_message_on",
    "delete_message_on",
    "delete_message_as_admin_on",
    "purge_message_on",
    "react_on",
    "reactions_seen_on",
    "mentions_seen_on",
    "mention_absent_dismiss_on",
    "mention_unread_record_on",
    "pin_message_on",
    "forward_copy_on",
    "touch_message_on",
    // Не из im_ops: беседа и черновики заявки живут вместе с ней (Фаза 56, D-20).
    "ensure_conversation_on",
    "clear_drafts_on",
    "merge_request_conversations_on",
];

/// (файл, функция) допустимых мест вызова мутаций `im_ops`.
const OPS_CALL_SITES: &[(&str, &str)] = &[
    ("trackly-app/src/services/im_service.rs", "open_dialog"),
    // room_create вызывает две мутации (create_room_on и create_everyone_room_on).
    ("trackly-app/src/services/im_service.rs", "room_create"),
    ("trackly-app/src/services/im_service.rs", "room_create"),
    ("trackly-app/src/services/im_service.rs", "members_add"),
    ("trackly-app/src/services/im_service.rs", "member_remove"),
    ("trackly-app/src/services/im_service.rs", "leave"),
    ("trackly-app/src/services/im_service.rs", "room_return"),
    ("trackly-app/src/services/im_service.rs", "room_open_to_all"),
    ("trackly-app/src/services/im_service.rs", "transfer_author"),
    // mark_read вызывает две мутации: у заявки своя (advance_request_read_on).
    ("trackly-app/src/services/im_service.rs", "mark_read"),
    ("trackly-app/src/services/im_service.rs", "mark_read"),
    // draft_put вызывает две мутации (upsert_draft_on и delete_draft_on): по записи на вызов.
    ("trackly-app/src/services/im_service.rs", "draft_put"),
    ("trackly-app/src/services/im_service.rs", "draft_put"),
    ("trackly-app/src/services/im_service.rs", "link_prefs_set"),
    ("trackly-app/src/services/im_service.rs", "emoji_use"),
    ("trackly-app/src/services/im_service.rs", "hide"),
    ("trackly-app/src/services/im_service.rs", "mute"),
    ("trackly-app/src/services/im_service.rs", "send_request"),
    // edit вызывает две мутации (edit_message_on и mention_unread_record_on): по записи на вызов.
    ("trackly-app/src/services/im_service.rs", "edit"),
    ("trackly-app/src/services/im_service.rs", "edit"),
    ("trackly-app/src/services/im_service.rs", "delete"),
    ("trackly-app/src/services/im_service.rs", "react"),
    ("trackly-app/src/services/im_service.rs", "reactions_seen"),
    ("trackly-app/src/services/im_service.rs", "mentions_seen"),
    (
        "trackly-app/src/services/im_service.rs",
        "mention_notice_hide",
    ),
    ("trackly-app/src/services/im_service.rs", "message_pin"),
    ("trackly-app/src/services/im_service.rs", "forward"),
    (
        "trackly-app/src/services/im_moderation_service.rs",
        "message_delete",
    ),
    (
        "trackly-app/src/services/im_moderation_service.rs",
        "message_purge",
    ),
    (
        "trackly-app/src/services/im_moderation_service.rs",
        "author_assign",
    ),
    (
        "trackly-app/src/services/im_moderation_service.rs",
        "room_archive",
    ),
    // room_unarchive: подстрока `archive_room_on(` совпадает и внутри `unarchive_room_on(`,
    // поэтому один вызов считается дважды - по записи на совпадение (как draft_put).
    (
        "trackly-app/src/services/im_moderation_service.rs",
        "room_unarchive",
    ),
    (
        "trackly-app/src/services/im_moderation_service.rs",
        "room_unarchive",
    ),
    (
        "trackly-app/src/services/im_moderation_service.rs",
        "room_open_to_all",
    ),
    (
        "trackly-app/src/services/request_chat_service.rs",
        "events_read",
    ),
    ("trackly-app/src/services/request_chat_service.rs", "mute"),
    // Файл сообщения заявки: новый rev сообщения (Фаза 56, D-19).
    ("trackly-app/src/services/attachment_service.rs", "delete"),
    ("trackly-app/src/services/attachment_service.rs", "restore"),
    ("trackly-app/src/services/attachment_service.rs", "purge"),
    ("trackly-app/src/services/auth.rs", "update_user"),
    ("trackly-app/src/services/auth.rs", "delete_user"),
    (
        "trackly-app/src/services/request_service.rs",
        "reject_ad_register",
    ),
    // Новая заявка получает беседу в своей транзакции.
    ("trackly-app/src/services/request_service.rs", "create"),
    ("trackly-app/src/services/repair_service.rs", "try_create"),
    // Объединение заявок: одна беседа вливается в другую (D-29).
    (
        "trackly-app/src/services/repair_service.rs",
        "merge_into_open",
    ),
    // Закрытие и удаление заявки стирают черновики её чата.
    (
        "trackly-infra/src/repos/requests_sqlite.rs",
        "transition_in_tx",
    ),
    (
        "trackly-infra/src/repos/repairs_sqlite.rs",
        "set_request_status_in_tx",
    ),
    ("trackly-app/src/services/request_service.rs", "delete"),
    ("trackly-infra/src/repos/request_chat.rs", "clear_drafts_on"),
];

/// Мутирующие методы репозитория IM.
const REPO_MUTATORS: &[&str] = &[
    "create_conversation_on(",
    "create_request_conversation_on(",
    "insert_member_on(",
    "insert_member_joined_on(",
    "rejoin_member_on(",
    "mark_left_on(",
    "set_archived_on(",
    "unset_archived_on(",
    "set_member_role_on(",
    "bump_last_seq_on(",
    "insert_message_on(",
    "set_reply_to_on(",
    ".pin_on(",
    ".unpin_on(",
    "snapshot_message_revision_on(",
];

/// Файлы, где разрешены вызовы мутирующих методов репозитория IM.
const REPO_CALLERS: &[&str] = &[
    "trackly-infra/src/repos/im_ops.rs",
    "trackly-infra/src/repos/im_sqlite.rs",
    "trackly-infra/src/repos/request_chat.rs",
    "trackly-infra/src/repos/request_chat_backfill.rs",
    "trackly-app/src/services/im_service.rs",
];

/// Колонки, изменение которых требует снимка ревизии.
const CONTENT_COLUMNS: &[&str] = &[
    "body_json",
    "body_text",
    "deleted_at_utc",
    "deleted_by_user_id",
    "purged_at_utc",
];

/// (файл, функция, причина): не контентные `UPDATE im_messages`, по одному месту.
const REVISION_EXEMPT: &[(&str, &str, &str)] = &[
    (
        "trackly-infra/src/repos/im_sqlite.rs",
        "set_reply_to_on",
        "reply_to_id: ссылка «ответ на» не меняет тело и не удаляет сообщение",
    ),
    (
        "trackly-infra/src/repos/request_chat_backfill.rs",
        "tag_legacy_message_on",
        "пометка происхождения только что вставленного переносом сообщения: тело и rev не меняются",
    ),
];

/// (файл, функция, причина): поимённые владельцы стирания навсегда (Фаза 52, D-10).
/// Их запись `UPDATE im_messages ... purged_at_utc` освобождена от снимка ревизии (снимок
/// хранил бы текст) и от `fts_update_on`; взамен действует под-гейт `check_purge_bodies`.
/// Освобождение только по имени: такая же запись в любой другой функции остаётся красной.
/// `REVISION_EXEMPT` для этого не годится: его ветка достижима лишь для НЕконтентных записей.
const PURGE_EXEMPT: &[(&str, &str, &str)] = &[(
    "trackly-infra/src/repos/im_ops.rs",
    "purge_message_on",
    "стирание: единственный писатель, удаляющий историю версий; снимок хранил бы текст",
)];

/// (файл, функция, причина): запись нового `rev` без снимка ревизии. Освобождает только
/// `UPDATE im_messages` с `rev` и без [`CONTENT_COLUMNS`], ровно одно место.
const RENUMBER_EXEMPT: &[(&str, &str, &str)] = &[(
    "trackly-infra/src/repos/request_chat_merge.rs",
    "merge_request_conversations_on",
    "перенумерация при объединении: текст и удаление не меняются, снимок дал бы ложную правку",
)];

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read(rel: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

/// Убирает `//`-комментарии, схлопывает пробелы и приклеивает ведущую точку.
fn normalize(src: &str) -> String {
    let mut no_comments = String::new();
    for line in src.lines() {
        let mut in_str = false;
        let b = line.as_bytes();
        let mut cut = line.len();
        let mut i = 0;
        while i < b.len() {
            match b[i] {
                b'\\' if in_str => i += 1,
                b'"' => in_str = !in_str,
                b'/' if !in_str && i + 1 < b.len() && b[i + 1] == b'/' => {
                    cut = i;
                    break;
                }
                _ => {}
            }
            i += 1;
        }
        no_comments.push_str(&line[..cut]);
        no_comments.push('\n');
    }
    let collapsed = no_comments.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.replace(" .", ".")
}

/// Индекс сразу за `)`, парной `(` в `open`; строки и символы пропускаются.
fn match_paren(s: &str, open: usize) -> usize {
    let b = s.as_bytes();
    assert_eq!(b[open], b'(');
    let mut depth = 0i32;
    let mut i = open;
    while i < b.len() {
        match b[i] {
            b'"' => {
                i += 1;
                while b[i] != b'"' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'\'' => {
                if i + 2 < b.len() && b[i + 1] != b'\\' && b[i + 2] == b'\'' {
                    i += 2;
                } else if i + 3 < b.len() && b[i + 1] == b'\\' && b[i + 3] == b'\'' {
                    i += 3;
                }
            }
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    panic!("unbalanced parentheses");
}

/// `(имя, начало, конец)` каждой `fn` (конец — заголовок следующей или EOF).
fn fns(s: &str) -> Vec<(String, usize, usize)> {
    let mut heads = Vec::new();
    let mut from = 0;
    while let Some(p) = s[from..].find("fn ") {
        let at = from + p;
        let prev_ok = at == 0 || s.as_bytes()[at - 1] == b' ';
        let name: String = s[at + 3..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if prev_ok && !name.is_empty() {
            heads.push((name, at));
        }
        from = at + 3;
    }
    let mut out = Vec::new();
    for (k, (name, start)) in heads.iter().enumerate() {
        let end = heads.get(k + 1).map(|h| h.1).unwrap_or(s.len());
        out.push((name.clone(), *start, end));
    }
    out
}

fn all_positions(hay: &str, needle: &str) -> Vec<usize> {
    hay.match_indices(needle).map(|(i, _)| i).collect()
}

fn enclosing(f: &[(String, usize, usize)], pos: usize) -> Option<&str> {
    f.iter()
        .find(|(_, s, e)| pos >= *s && pos < *e)
        .map(|(n, _, _)| n.as_str())
}

/// Заменяет `anchor` ровно один раз внутри функции с заголовком `fn_header`
/// (сырой срез от заголовка до следующего `\n    ///` / `\n    pub `).
fn mutate_in_fn(src: &str, fn_header: &str, anchor: &str, with: &str) -> String {
    assert_eq!(
        src.matches(fn_header).count(),
        1,
        "заголовок функции должен быть уникален: {fn_header}"
    );
    let start = src.find(fn_header).unwrap();
    let rest = &src[start + fn_header.len()..];
    let end = start
        + fn_header.len()
        + rest
            .find("\n    ///")
            .or_else(|| rest.find("\n    pub "))
            .unwrap_or(rest.len());
    let body = &src[start..end];
    assert_eq!(
        body.matches(anchor).count(),
        1,
        "якорь мутации должен встречаться ровно один раз в `{fn_header}`: {anchor}"
    );
    format!(
        "{}{}{}",
        &src[..start],
        body.replacen(anchor, with, 1),
        &src[end..]
    )
}

/// Якорь обязан встречаться во всём тексте ровно один раз.
fn replace_once(src: &str, anchor: &str, with: &str) -> String {
    assert_eq!(
        src.matches(anchor).count(),
        1,
        "якорь не уникален: {anchor}"
    );
    src.replacen(anchor, with, 1)
}

// ------------------------------------------------------------ гейт A/B

/// Позиционная проверка `im_service.rs`; Err — список нарушений.
fn check_changed(src: &str) -> Result<(), String> {
    check_changed_with(src, VERDICTS)?;
    check_ephemeral(src)
}

/// Гейт E: условия [`EPHEMERAL_PUBLISHERS`] (только `im_service.rs`).
fn check_ephemeral(src: &str) -> Result<(), String> {
    let s = normalize(src);
    let f = fns(&s);
    let mut v: Vec<String> = Vec::new();
    for (name, _) in EPHEMERAL_PUBLISHERS {
        let Some((_, start, end)) = f.iter().find(|(n, _, _)| n == name) else {
            v.push(format!("E: функция `{name}` не найдена"));
            continue;
        };
        let body = &s[*start..*end];
        if !PUBLISH_MARKERS.iter().any(|m| body.contains(m)) {
            v.push(format!(
                "E: `{name}` по вердикту публикует, но не публикует"
            ));
        }
        if body.contains("writer") {
            v.push(format!("E: `{name}` обращается к писателю"));
        }
        if !body.contains("im_access::recipients_on(") {
            v.push(format!("E: `{name}` берёт получателей не из recipients_on"));
        }
        // Адресаты заявки читаются раньше получателей: иначе удаление заявки между
        // чтениями отправило бы набор в `ImHub`.
        match (
            body.find("im_ops::request_audience_on("),
            body.find("im_access::recipients_on("),
        ) {
            (Some(a), Some(b)) if a < b => {}
            _ => v.push(format!(
                "E: `{name}` не читает адресатов заявки до получателей"
            )),
        }
    }
    if v.is_empty() {
        Ok(())
    } else {
        Err(v.join("\n"))
    }
}

fn check_changed_with(src: &str, verdicts: &[(&str, bool, &str)]) -> Result<(), String> {
    let s = normalize(src);
    let f = fns(&s);
    let mut v: Vec<String> = Vec::new();

    // B: инвентарь от кода наружу.
    let mut owners: Vec<String> = Vec::new();
    for p in all_positions(&s, "writer.execute(") {
        let owner = enclosing(&f, p).unwrap_or("<top level>").to_string();
        if !owners.contains(&owner) {
            owners.push(owner);
        }
    }
    for o in &owners {
        if !verdicts.iter().any(|(n, _, _)| n == o) {
            v.push(format!("B: writer.execute в функции без вердикта `{o}`"));
        }
    }
    for (n, _, _) in verdicts {
        if !owners.iter().any(|o| o == n) {
            v.push(format!("B: вердикт для `{n}`, но writer.execute не найден"));
        }
    }

    // A: порядок внутри каждой функции с вердиктом.
    for (name, publishes, _) in verdicts {
        let Some((_, start, end)) = f.iter().find(|(n, _, _)| n == name) else {
            v.push(format!("A: функция `{name}` не найдена"));
            continue;
        };
        let body = &s[*start..*end];
        let mut marks: Vec<usize> = PUBLISH_MARKERS
            .iter()
            .flat_map(|m| all_positions(body, m))
            .collect();
        marks.sort_unstable();
        if !*publishes {
            if !marks.is_empty() {
                v.push(format!(
                    "B: `{name}` по вердикту не публикует, но публикует"
                ));
            }
            continue;
        }
        if marks.is_empty() {
            v.push(format!(
                "B: `{name}` по вердикту публикует, но не публикует"
            ));
        }
        let mut last_end = 0usize;
        for p in all_positions(body, "writer.execute(") {
            let close = match_paren(body, p + "writer.execute".len());
            if !body[close..].starts_with(".await") {
                v.push(format!("A: `{name}`: вызов писателя не ожидается сразу"));
            }
            last_end = last_end.max(close);
        }
        for m in marks {
            if m < last_end {
                v.push(format!(
                    "A: `{name}` публикует до/внутри вызова писателя (позиция {m} < {last_end})"
                ));
            }
        }
    }

    // Метки публикации — только в функциях с вердиктом «публикует» и в помощниках.
    for m in PUBLISH_MARKERS {
        for p in all_positions(&s, m) {
            let owner = enclosing(&f, p).unwrap_or("?");
            let allowed = PUBLISH_HELPERS.contains(&owner)
                || EPHEMERAL_PUBLISHERS.iter().any(|(n, _)| *n == owner)
                || verdicts.iter().any(|(n, pb, _)| *n == owner && *pb);
            if !allowed {
                v.push(format!(
                    "A: публикация `{m}` вне перечисленных функций (в `{owner}`)"
                ));
            }
        }
    }
    if v.is_empty() {
        Ok(())
    } else {
        Err(v.join("\n"))
    }
}

/// Бывшие «тестовые» мутаторы состава: в продакшн-сервисе их быть не должно (WR-07).
const FORBIDDEN_PUBLIC_FNS: &[&str] = &["create_conversation", "add_member", "remove_member"];

/// Err — список запрещённых `pub fn` / `pub async fn` в нормализованном исходнике.
fn check_no_bypass_mutators(src: &str) -> Result<(), String> {
    let s = normalize(src);
    let mut v = Vec::new();
    for n in FORBIDDEN_PUBLIC_FNS {
        for pat in [format!("pub async fn {n}("), format!("pub fn {n}(")] {
            if s.contains(&pat) {
                v.push(format!("WR-07: в im_service.rs вернулся `{pat}`"));
            }
        }
    }
    if v.is_empty() {
        Ok(())
    } else {
        Err(v.join("\n"))
    }
}

// ------------------------------------------------------------ гейт F

/// Прямые публикации в `ImHub` вне [`HUB_PUBLISHERS`]. Имя получателя не важно: ловится
/// любой `.publish(` / `.publish_all(`. Ok - число найденных разрешённых мест.
fn check_single_publisher(sources: &[(String, String)]) -> Result<usize, String> {
    let mut v = Vec::new();
    let mut seen = vec![0usize; HUB_PUBLISHERS.len()];
    for (file, src) in sources {
        if !file.starts_with("trackly-app/src/") {
            continue;
        }
        let s = normalize(src);
        let f = fns(&s);
        for pat in [".publish(", ".publish_all("] {
            for p in all_positions(&s, pat) {
                match HUB_PUBLISHERS.iter().position(|(a, _)| a == file) {
                    Some(i) => seen[i] += 1,
                    None => v.push(format!(
                        "F: прямая публикация `{pat}` в {file}::{}",
                        enclosing(&f, p).unwrap_or("?")
                    )),
                }
            }
        }
    }
    for ((file, _), n) in HUB_PUBLISHERS.iter().zip(&seen) {
        if *n == 0 {
            v.push(format!("F: {file} разрешён, но не публикует"));
        }
    }
    if v.is_empty() {
        Ok(seen.iter().sum())
    } else {
        Err(v.join("\n"))
    }
}

// ------------------------------------------------------------ гейт C

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Все `crates/*/src/**/*.rs`: (путь от корня workspace с `/`, исходник).
fn workspace_sources() -> Vec<(String, String)> {
    let root = workspace_root();
    let mut out = Vec::new();
    for c in std::fs::read_dir(&root).unwrap() {
        let src = c.unwrap().path().join("src");
        if src.is_dir() {
            let mut files = Vec::new();
            rs_files(&src, &mut files);
            for f in files {
                let rel = f
                    .strip_prefix(&root)
                    .unwrap()
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                out.push((rel, std::fs::read_to_string(&f).unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// Вызовы мутаций `im_ops` и мутирующих методов репозитория IM по всему workspace.
fn check_call_sites(sources: &[(String, String)]) -> Result<usize, String> {
    let mut v = Vec::new();
    let mut found: Vec<(String, String)> = Vec::new();
    for (file, src) in sources {
        if file == "trackly-infra/src/repos/im_ops.rs" {
            continue;
        }
        let s = normalize(src);
        let f = fns(&s);
        for name in OPS_MUTATORS {
            for p in all_positions(&s, &format!("{name}(")) {
                // определение в `fn name(` пропускаем
                if s[..p].ends_with("fn ") {
                    continue;
                }
                let owner = enclosing(&f, p).unwrap_or("?").to_string();
                found.push((file.clone(), owner));
            }
        }
        // Мутирующие методы репозитория IM: только в допустимых файлах.
        if s.contains("SqliteImRepository") && !REPO_CALLERS.contains(&file.as_str()) {
            for m in REPO_MUTATORS {
                if !all_positions(&s, m).is_empty() {
                    v.push(format!("C: {file} вызывает `{m}` вне im_ops/im_service"));
                }
            }
        }
    }
    for (file, owner) in &found {
        if !OPS_CALL_SITES.iter().any(|(f, o)| f == file && o == owner) {
            v.push(format!(
                "C: мутация im_ops из неперечисленного места {file}::{owner}"
            ));
        }
    }
    for (f, o) in OPS_CALL_SITES {
        if !found.iter().any(|(ff, oo)| ff == f && oo == o) {
            v.push(format!(
                "C: перечисленное место {f}::{o} больше не вызывает im_ops"
            ));
        }
    }
    if v.is_empty() {
        Ok(found.len())
    } else {
        Err(v.join("\n"))
    }
}

// ------------------------------------------------------------ гейт D

/// Ok(число найденных записей в `im_messages`) либо Err со списком нарушений.
fn check_revisions(sources: &[(String, String)]) -> Result<usize, String> {
    let mut v = Vec::new();
    let mut sites = 0usize;
    let mut exempt_seen: Vec<usize> = vec![0; REVISION_EXEMPT.len()];
    let mut purge_seen: Vec<usize> = vec![0; PURGE_EXEMPT.len()];
    let mut renumber_seen: Vec<usize> = vec![0; RENUMBER_EXEMPT.len()];
    for (file, src) in sources {
        let s = normalize(src);
        let f = fns(&s);
        // (позиция, SET-клауза либо метка DELETE/REPLACE)
        let mut hits: Vec<(usize, String, bool)> = Vec::new();
        for p in all_positions(&s, "UPDATE im_messages SET ") {
            let from = p + "UPDATE im_messages SET ".len();
            let rest = &s[from..];
            let end = rest
                .find(" WHERE")
                .or_else(|| rest.find('"'))
                .unwrap_or(rest.len());
            hits.push((p, rest[..end].replace('\\', ""), false));
        }
        for pat in ["DELETE FROM im_messages", "REPLACE INTO im_messages"] {
            for p in all_positions(&s, pat) {
                // `DELETE FROM im_messages_fts` — другая таблица (индекс поиска), не сообщение.
                let next = s[p + pat.len()..].chars().next();
                if next.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                hits.push((p, pat.to_string(), true));
            }
        }
        for (p, clause, always_content) in hits {
            sites += 1;
            let owner = enclosing(&f, p).unwrap_or("<top level>").to_string();
            // Любой `SET rev = ...` — тоже изменение версии сообщения: снимок обязателен.
            let bumps_rev = !always_content
                && clause
                    .split(',')
                    .any(|part| part.trim_start().starts_with("rev ="));
            let writes_content =
                always_content || CONTENT_COLUMNS.iter().any(|c| clause.contains(c));
            let renumber_owner = RENUMBER_EXEMPT
                .iter()
                .position(|(ef, eo, _)| *ef == file.as_str() && *eo == owner);
            if let (true, false, Some(i)) = (bumps_rev, writes_content, renumber_owner) {
                renumber_seen[i] += 1;
                continue;
            }
            let content = writes_content || bumps_rev;
            let purge_owner = PURGE_EXEMPT
                .iter()
                .position(|(ef, eo, _)| *ef == file.as_str() && *eo == owner);
            if let (true, Some(i)) = (content, purge_owner) {
                // Стирание: снимка и fts_update_on не требуется, нужен fts_delete_on ПОСЛЕ записи.
                purge_seen[i] += 1;
                let fn_end = f
                    .iter()
                    .find(|(n, st, e)| *n == owner && p >= *st && p < *e)
                    .map(|(_, _, e)| *e)
                    .unwrap_or(s.len());
                if !s[p..fn_end].contains("fts_delete_on(") {
                    v.push(format!(
                        "D-07: {file}::{owner} стирает сообщение ({clause}), но `fts_delete_on(` не стоит ПОСЛЕ записи"
                    ));
                }
            } else if content {
                let (_, start, _) = f
                    .iter()
                    .find(|(n, st, e)| *n == owner && p >= *st && p < *e)
                    .cloned()
                    .unwrap_or((String::new(), 0, 0));
                let snap = s[start..p].find("snapshot_message_revision_on(");
                if snap.is_none() {
                    v.push(format!(
                        "D: {file}::{owner} меняет содержимое сообщения ({clause}) без снимка ревизии ДО записи"
                    ));
                }
                // D-07: поисковый индекс обновляется ПОСЛЕ записи тела и после удаления строки.
                let fn_end = f
                    .iter()
                    .find(|(n, st, e)| *n == owner && p >= *st && p < *e)
                    .map(|(_, _, e)| *e)
                    .unwrap_or(s.len());
                let fts_needed = if always_content {
                    clause.starts_with("DELETE").then_some("fts_delete_on(")
                } else if clause.contains("deleted_at_utc") && clause.contains("body_text") {
                    // Удаление затирает тело: строка индекса снимается, а не обновляется.
                    Some("fts_delete_on(")
                } else if clause.contains("body_text") {
                    Some("fts_update_on(")
                } else {
                    None
                };
                if let Some(call) = fts_needed {
                    if !s[p..fn_end].contains(call) {
                        v.push(format!(
                            "D-07: {file}::{owner} пишет тело сообщения ({clause}), но `{call}` не стоит ПОСЛЕ записи"
                        ));
                    }
                }
            } else if let Some(i) = REVISION_EXEMPT
                .iter()
                .position(|(ef, eo, _)| *ef == file.as_str() && *eo == owner)
            {
                exempt_seen[i] += 1;
            } else {
                v.push(format!(
                    "D: {file}::{owner} пишет в im_messages ({clause}) и не внесён в REVISION_EXEMPT"
                ));
            }
        }
    }
    for (i, (f, o, _)) in REVISION_EXEMPT.iter().enumerate() {
        if exempt_seen[i] != 1 {
            v.push(format!(
                "D: освобождение {f}::{o} ожидает ровно одно место, найдено {}",
                exempt_seen[i]
            ));
        }
    }
    for (i, (f, o, _)) in RENUMBER_EXEMPT.iter().enumerate() {
        if renumber_seen[i] != 1 {
            v.push(format!(
                "D: перенумерация {f}::{o} ожидает ровно одно место, найдено {}",
                renumber_seen[i]
            ));
        }
    }
    for (i, (f, o, _)) in PURGE_EXEMPT.iter().enumerate() {
        if purge_seen[i] != 1 {
            v.push(format!(
                "D: стирание {f}::{o} ожидает ровно одну запись UPDATE im_messages, найдено {}",
                purge_seen[i]
            ));
        }
    }
    if v.is_empty() {
        Ok(sites)
    } else {
        Err(v.join("\n"))
    }
}

/// Под-гейт стирания: в теле владельца есть `DELETE FROM im_message_revisions` и
/// `fts_delete_on(`; нет `snapshot_message_revision_on(` (иначе текст сохранился бы в
/// версии) и нет `DELETE FROM im_messages` (надгробие, а не удаление строки: иначе
/// исчезновение не дойдёт дельтой по `rev`).
fn check_purge_bodies(sources: &[(String, String)]) -> Result<usize, String> {
    let mut v = Vec::new();
    let mut checked = 0usize;
    for (file, owner, _) in PURGE_EXEMPT {
        let Some((_, src)) = sources.iter().find(|(f, _)| f == file) else {
            v.push(format!("P: нет файла {file}"));
            continue;
        };
        let s = normalize(src);
        let f = fns(&s);
        let Some((_, start, end)) = f.iter().find(|(n, _, _)| n == owner) else {
            v.push(format!("P: в {file} нет функции {owner}"));
            continue;
        };
        checked += 1;
        let body = &s[*start..*end];
        for need in ["DELETE FROM im_message_revisions", "fts_delete_on("] {
            if !body.contains(need) {
                v.push(format!("P: {file}::{owner} не содержит `{need}`"));
            }
        }
        if body.contains("snapshot_message_revision_on(") {
            v.push(format!(
                "P: {file}::{owner} делает снимок ревизии: он сохранил бы стёртый текст"
            ));
        }
        let pat = "DELETE FROM im_messages";
        for p in all_positions(body, pat) {
            let next = body[p + pat.len()..].chars().next();
            if !next.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                v.push(format!(
                    "P: {file}::{owner} удаляет строку im_messages: нужно надгробие"
                ));
            }
        }
    }
    if v.is_empty() {
        Ok(checked)
    } else {
        Err(v.join("\n"))
    }
}

fn with_real_repo(mutated: String) -> Vec<(String, String)> {
    let mut srcs = workspace_sources();
    let repo = "trackly-infra/src/repos/im_sqlite.rs";
    let slot = srcs
        .iter_mut()
        .find(|(f, _)| f == repo)
        .expect("im_sqlite.rs");
    slot.1 = mutated;
    srcs
}

const REPLY_ANCHOR: &str = "    /// Проставляет ответ-на после вставки (в той же транзакции).";

fn insert_fn_before_reply(body: &str) -> Vec<(String, String)> {
    let real = read(REPO);
    with_real_repo(replace_once(
        &real,
        REPLY_ANCHOR,
        &format!("{body}\n\n{REPLY_ANCHOR}"),
    ))
}

// ------------------------------------------------------------ боевые гейты

#[test]
fn gate_changed_is_published_after_the_writer_await_on_real_source() {
    check_changed(&read(SERVICE)).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_typing_with_other_recipients_or_writer_is_red() {
    let real = read(SERVICE);
    let anchor = "let mut recipients = im_access::recipients_on(&conn, conversation_id)?;";
    let err = check_changed(&replace_once(
        &real,
        anchor,
        "let mut recipients = im_access::eligible_user_ids_on(&conn)?;",
    ))
    .expect_err("гейт обязан краснеть");
    assert!(err.contains("E: `typing` берёт получателей"), "{err}");
    let err = check_changed(&replace_once(
        &real,
        anchor,
        &format!("let _ = self.writer.clone(); {anchor}"),
    ))
    .expect_err("гейт обязан краснеть");
    assert!(err.contains("E: `typing` обращается к писателю"), "{err}");
    let audience =
        "            let request = im_ops::request_audience_on(&conn, conversation_id)?;\n";
    let moved = replace_once(&real, audience, "");
    let err = check_changed(&replace_once(
        &moved,
        anchor,
        &format!("{anchor}\n{audience}"),
    ))
    .expect_err("гейт обязан краснеть");
    assert!(err.contains("E: `typing` не читает адресатов"), "{err}");
}

#[test]
fn gate_im_hub_has_a_single_publisher() {
    let n = check_single_publisher(&workspace_sources()).unwrap_or_else(|e| panic!("{e}"));
    assert!(n >= HUB_PUBLISHERS.len(), "гейт вакуумен: {n}");
}

#[test]
fn mutation_direct_hub_publish_is_red() {
    for (file, header, anchor) in [
        (
            "trackly-app/src/services/im_service.rs",
            "    pub async fn leave(",
            "self.publisher.changed(&effect, Some(user_id));",
        ),
        (
            "trackly-app/src/services/im_moderation_service.rs",
            "    pub async fn message_delete(",
            "self.publisher.changed(&effect, None);",
        ),
        (
            "trackly-app/src/services/auth.rs",
            "    fn publish_im_effects(",
            "self.publisher.changed(e, None);",
        ),
    ] {
        for direct in [
            "self.hub.publish(&[], signal);",
            "let h = &self.hub;\n        h\n            .publish(&[], signal);",
            "self.hub.publish_all(signal);",
        ] {
            let mut srcs = workspace_sources();
            let slot = srcs.iter_mut().find(|(f, _)| f == file).expect(file);
            // Публикация стоит на своём месте, после `.await`: ловит именно гейт F.
            slot.1 = mutate_in_fn(&slot.1, header, anchor, direct);
            let err = check_single_publisher(&srcs).expect_err("гейт обязан покраснеть");
            assert!(err.contains(file), "{file}: {err}");
        }
    }
}

#[test]
fn gate_no_bypass_mutators_in_production_service() {
    check_no_bypass_mutators(&read(SERVICE)).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_returned_bypass_mutator_is_red() {
    let real = read(SERVICE);
    let anchor = "    /// Поиск людей: все активные пользователи любой роли";
    for n in FORBIDDEN_PUBLIC_FNS {
        let m = replace_once(
            &real,
            anchor,
            &format!("    pub async fn {n}(&self) -> Result<(), AppError> {{\n        Ok(())\n    }}\n\n{anchor}"),
        );
        let err = check_no_bypass_mutators(&m).expect_err("гейт обязан покраснеть");
        assert!(err.contains(n), "{err}");
    }
}

#[test]
fn gate_changed_inventory_is_not_vacuous() {
    // Нижняя граница инвентаря: все владельцы писателя найдены, и ровно
    // одиннадцать из них по вердикту публикуют (T-47-47).
    let s = normalize(&read(SERVICE));
    let f = fns(&s);
    let mut owners: Vec<String> = Vec::new();
    for p in all_positions(&s, "writer.execute(") {
        let o = enclosing(&f, p).unwrap_or("?").to_string();
        if !owners.contains(&o) {
            owners.push(o);
        }
    }
    assert_eq!(owners.len(), VERDICTS.len(), "{owners:?}");
    assert_eq!(VERDICTS.iter().filter(|(_, p, _)| *p).count(), 21);
    assert!(VERDICTS.iter().all(|(_, _, why)| !why.trim().is_empty()));
}

#[test]
fn gate_changed_moderation_service_is_covered() {
    check_changed_with(&read(SERVICE_MOD), VERDICTS_MOD).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn gate_changed_moderation_inventory_is_not_vacuous() {
    let s = normalize(&read(SERVICE_MOD));
    let f = fns(&s);
    let mut owners_mod: Vec<String> = Vec::new();
    for p in all_positions(&s, "writer.execute(") {
        let o = enclosing(&f, p).unwrap_or("?").to_string();
        if !owners_mod.contains(&o) {
            owners_mod.push(o);
        }
    }
    assert_eq!(owners_mod.len(), VERDICTS_MOD.len(), "{owners_mod:?}");
    assert_eq!(
        VERDICTS_MOD.iter().filter(|(_, p, _)| *p).count(),
        PUBLISHING_MOD
    );
    assert!(VERDICTS_MOD
        .iter()
        .all(|(_, _, why)| !why.trim().is_empty()));
}

#[test]
fn gate_changed_request_chat_service_is_covered() {
    check_changed_with(&read(SERVICE_REQ), VERDICTS_REQ).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn gate_changed_request_chat_inventory_is_not_vacuous() {
    let s = normalize(&read(SERVICE_REQ));
    let f = fns(&s);
    let owners: Vec<&str> = all_positions(&s, "writer.execute(")
        .into_iter()
        .map(|p| enclosing(&f, p).unwrap_or("?"))
        .collect();
    assert_eq!(owners, ["events_read", "mute"]);
    assert_eq!(owners.len(), VERDICTS_REQ.len());
    assert!(VERDICTS_REQ.iter().all(|(_, p, why)| *p && !why.is_empty()));
}

/// Публикация до `.await` писателя и функция без вердикта краснят гейт и здесь.
#[test]
fn mutation_request_chat_early_publish_and_rogue_writer_are_red() {
    let real = read(SERVICE_REQ);
    let anchor = "            return Err(AppError::Forbidden);\n        };";
    for name in ["events_read", "mute"] {
        for m in PUBLISH_MARKERS {
            let mutated = mutate_in_fn(
                &real,
                &format!("    pub async fn {name}("),
                anchor,
                &format!("{anchor}\n        self.{m});"),
            );
            let err = check_changed_with(&mutated, VERDICTS_REQ).expect_err("гейт краснеет");
            assert!(
                err.contains(&format!("`{name}`")) && err.contains("до/внутри вызова писателя"),
                "{m}: {err}"
            );
        }
    }
    let rogue = format!(
        "{real}\n    pub async fn rogue_req(&self) -> Result<(), AppError> {{\n        self.writer.execute(move |_c| Ok(())).await\n    }}\n"
    );
    let err = check_changed_with(&rogue, VERDICTS_REQ).expect_err("гейт краснеет");
    assert!(err.contains("без вердикта `rogue_req`"), "{err}");
}

#[test]
fn mutation_moderation_writer_function_without_verdict_is_red() {
    let m = format!(
        "{}\n    pub async fn rogue_mod(&self) -> Result<(), AppError> {{\n        self.writer.execute(move |_c| Ok(())).await\n    }}\n",
        read(SERVICE_MOD)
    );
    let err = check_changed_with(&m, VERDICTS_MOD).expect_err("гейт обязан покраснеть");
    assert!(err.contains("без вердикта `rogue_mod`"), "{err}");
}

#[test]
fn gate_call_sites_of_im_ops_mutations_match_the_written_list() {
    let n = check_call_sites(&workspace_sources()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(n, OPS_CALL_SITES.len(), "число мест вызова");
}

#[test]
fn gate_purge_bodies_on_real_sources() {
    let n = check_purge_bodies(&workspace_sources()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(n, PURGE_EXEMPT.len(), "под-гейт стирания не вакуумен");
}

#[test]
fn gate_revisions_on_real_sources() {
    let n = check_revisions(&workspace_sources()).unwrap_or_else(|e| panic!("{e}"));
    // Вакуумная защита: инвентарь вообще находит `UPDATE im_messages` (reply_to_id).
    assert!(n >= 1, "инвентарь записей im_messages пуст — гейт вакуумен");
}

// ------------------------------------------------------------ мутации гейта A/B

#[test]
fn mutation_removing_publish_in_leave_is_red() {
    let real = read(SERVICE);
    let m = mutate_in_fn(
        &real,
        "    pub async fn leave(",
        "self.publisher.changed(&effect, Some(user_id));",
        "",
    );
    let err = check_changed(&m).expect_err("гейт обязан покраснеть");
    assert!(
        err.contains("`leave`") && err.contains("не публикует"),
        "{err}"
    );
}

#[test]
fn mutation_publish_inside_writer_closure_in_send_request_is_red() {
    let real = read(SERVICE);
    let m = mutate_in_fn(
        &real,
        "    pub async fn send_request(",
        "let tx = conn.transaction().map_err(map_rusqlite)?;",
        "let tx = conn.transaction().map_err(map_rusqlite)?;\n                publisher.changed(&effect, None);",
    );
    let err = check_changed(&m).expect_err("гейт обязан покраснеть");
    assert!(
        err.contains("`send_request`") && err.contains("до/внутри вызова писателя"),
        "{err}"
    );
}

#[test]
fn mutation_writer_function_without_verdict_is_red() {
    let real = read(SERVICE);
    let anchor = "    /// Поиск людей: все активные пользователи любой роли";
    let m = replace_once(
        &real,
        anchor,
        &format!(
            "    pub async fn rogue(&self) -> Result<(), AppError> {{\n        self.writer.execute(move |_c| Ok(())).await\n    }}\n\n{anchor}"
        ),
    );
    let err = check_changed(&m).expect_err("гейт обязан покраснеть");
    assert!(err.contains("без вердикта `rogue`"), "{err}");
}

#[test]
fn mutation_permuting_publish_before_the_writer_in_leave_is_red() {
    let real = read(SERVICE);
    // Перестановка: убрать публикацию из конца и поставить ДО вызова писателя.
    let step1 = mutate_in_fn(
        &real,
        "    pub async fn leave(",
        "self.publisher.changed(&effect, Some(user_id));",
        "",
    );
    let m = mutate_in_fn(
        &step1,
        "    pub async fn leave(",
        "let now = self.clock.unix_seconds();",
        "let now = self.clock.unix_seconds();\n        self.publisher.changed(&early, None);",
    );
    let err = check_changed(&m).expect_err("гейт обязан покраснеть");
    assert!(
        err.contains("`leave`") && err.contains("до/внутри вызова писателя"),
        "{err}"
    );
}

/// Каждый публикующий метод издателя, поставленный до `.await` писателя, краснит гейт в
/// обоих сервисах: новая метка не может оказаться слепой.
#[test]
fn mutation_every_marker_before_the_writer_is_red() {
    for m in PUBLISH_MARKERS {
        let call = format!("let now = self.clock.unix_seconds();\n        self.{m});");
        for (src, header, verdicts, name) in [
            (
                SERVICE,
                "    pub async fn mark_read(",
                VERDICTS,
                "mark_read",
            ),
            (
                SERVICE_MOD,
                "    pub async fn message_purge(",
                VERDICTS_MOD,
                "message_purge",
            ),
        ] {
            let mutated = mutate_in_fn(
                &read(src),
                header,
                "let now = self.clock.unix_seconds();",
                &call,
            );
            let err = check_changed_with(&mutated, verdicts).expect_err("гейт обязан покраснеть");
            assert!(
                err.contains(&format!("`{name}`")) && err.contains("до/внутри вызова писателя"),
                "{m}: {err}"
            );
        }
    }
}

#[test]
fn mutation_publish_in_silent_pin_is_red() {
    let real = read(SERVICE);
    let m = mutate_in_fn(
        &real,
        "    pub async fn pin(",
        "let repo = self.repo.clone();",
        "let repo = self.repo.clone();\n        self.publisher.changed(&early, None);",
    );
    let err = check_changed(&m).expect_err("гейт обязан покраснеть");
    assert!(err.contains("`pin`"), "{err}");
}

#[test]
fn mutation_unawaited_writer_in_member_remove_is_red() {
    let real = read(SERVICE);
    // Якорь `.await?;` в member_remove один: пропадает `.await` сразу за вызовом писателя.
    let m = mutate_in_fn(
        &real,
        "    pub async fn member_remove(",
        "            .await?;",
        "            ;",
    );
    let err = check_changed(&m).expect_err("гейт обязан покраснеть");
    assert!(err.contains("`member_remove`"), "{err}");
}

// ------------------------------------------------------------ мутации гейта C

#[test]
fn mutation_new_ops_call_site_is_red() {
    let mut srcs = workspace_sources();
    let slot = srcs
        .iter_mut()
        .find(|(f, _)| f == "trackly-app/src/services/device_service.rs")
        .expect("device_service.rs");
    slot.1
        .push_str("\nfn sneaky(c: &rusqlite::Connection) { im_ops::leave_on(c, 1, 1, 0); }\n");
    let err = check_call_sites(&srcs).expect_err("гейт обязан покраснеть");
    assert!(err.contains("device_service.rs::sneaky"), "{err}");
}

#[test]
fn mutation_removed_ops_call_site_is_red() {
    let mut srcs = workspace_sources();
    let slot = srcs
        .iter_mut()
        .find(|(f, _)| f == "trackly-app/src/services/im_service.rs")
        .expect("im_service.rs");
    slot.1 = mutate_in_fn(
        &slot.1,
        "    pub async fn transfer_author(",
        "im_ops::transfer_author_on(",
        "im_ops::gone(",
    );
    let err = check_call_sites(&srcs).expect_err("гейт обязан покраснеть");
    assert!(err.contains("im_service.rs::transfer_author"), "{err}");
}

// ------------------------------------------------------------ мутации гейта D

const CONTENT_FN_WITH_SNAPSHOT: &str = "    pub fn edit_body_on(&self, conn: &Connection, id: i64, now: i64) -> Result<(), AppError> {\n        self.snapshot_message_revision_on(conn, id, now)?;\n        conn.execute(\"UPDATE im_messages SET body_text = ?2 WHERE id = ?1\", params![id, \"x\"]).map_err(map_rusqlite)?;\n        crate::repos::im_ops::fts_update_on(conn, id, \"x\")?;\n        Ok(())\n    }";

#[test]
fn control_content_update_with_snapshot_before_is_green() {
    // Положительный контроль: гейт краснит именно отсутствие/порядок снимка,
    // а не любое появление контентного UPDATE.
    let n = check_revisions(&insert_fn_before_reply(CONTENT_FN_WITH_SNAPSHOT))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(n >= 2);
}

#[test]
fn mutation_content_update_without_snapshot_is_red() {
    let body = CONTENT_FN_WITH_SNAPSHOT.replace(
        "        self.snapshot_message_revision_on(conn, id, now)?;\n",
        "",
    );
    assert_eq!(
        body.matches("snapshot_message_revision_on").count(),
        0,
        "якорь снятия снимка обязан сработать"
    );
    let err = check_revisions(&insert_fn_before_reply(&body)).expect_err("красный");
    assert!(
        err.contains("edit_body_on") && err.contains("без снимка"),
        "{err}"
    );
}

#[test]
fn mutation_snapshot_after_update_is_red() {
    // Перестановка: снимок ПОСЛЕ записи фиксирует уже изменённое состояние.
    let snap = "        self.snapshot_message_revision_on(conn, id, now)?;\n";
    let upd_line_start = CONTENT_FN_WITH_SNAPSHOT
        .find("        conn.execute(")
        .unwrap();
    let ok_end = CONTENT_FN_WITH_SNAPSHOT.find("        Ok(())").unwrap();
    let upd = &CONTENT_FN_WITH_SNAPSHOT[upd_line_start..ok_end];
    let swapped =
        CONTENT_FN_WITH_SNAPSHOT.replacen(&format!("{snap}{upd}"), &format!("{upd}{snap}"), 1);
    assert_ne!(
        swapped, CONTENT_FN_WITH_SNAPSHOT,
        "перестановка обязана сработать"
    );
    let err = check_revisions(&insert_fn_before_reply(&swapped)).expect_err("красный");
    assert!(err.contains("edit_body_on"), "{err}");
}

#[test]
fn mutation_message_delete_without_snapshot_is_red() {
    let body = "    pub fn purge_on(&self, conn: &Connection, id: i64) -> Result<(), AppError> {\n        conn.execute(\"DELETE FROM im_messages WHERE id = ?1\", [id]).map_err(map_rusqlite)?;\n        Ok(())\n    }";
    let err = check_revisions(&insert_fn_before_reply(body)).expect_err("красный");
    assert!(err.contains("purge_on"), "{err}");
}

#[test]
fn mutation_unlisted_non_content_update_is_red() {
    let body = "    pub fn touch_on(&self, conn: &Connection, id: i64) -> Result<(), AppError> {\n        conn.execute(\"UPDATE im_messages SET reply_to_id = NULL WHERE id = ?1\", [id]).map_err(map_rusqlite)?;\n        Ok(())\n    }";
    let err = check_revisions(&insert_fn_before_reply(body)).expect_err("красный");
    assert!(
        err.contains("touch_on") && err.contains("REVISION_EXEMPT"),
        "{err}"
    );
}

/// Освобождение переноса привязано к одной функции: такая же пометка в соседней красная.
#[test]
fn mutation_second_legacy_tag_in_backfill_is_red() {
    const BACKFILL: &str = "trackly-infra/src/repos/request_chat_backfill.rs";
    let mut srcs = workspace_sources();
    let (_, src) = srcs
        .iter_mut()
        .find(|(f, _)| f == BACKFILL)
        .expect("файл переноса");
    src.push_str(
        "\nfn retag_on(tx: &Transaction<'_>) -> Result<(), AppError> {\n    tx.execute(\"UPDATE im_messages SET legacy_chat_id = NULL WHERE id = 1\", []).map_err(map_rusqlite)?;\n    Ok(())\n}\n",
    );
    let err = check_revisions(&srcs).expect_err("красный");
    assert!(
        err.contains(&format!("{BACKFILL}::retag_on")) && err.contains("REVISION_EXEMPT"),
        "{err}"
    );
}

const MERGE: &str = "trackly-infra/src/repos/request_chat_merge.rs";
const RENUMBER_HEAD: &str =
    "\"UPDATE im_messages SET conversation_id = ?2, seq = ?3, rev = ?3, \\\n";

fn with_real_merge(mutate: impl Fn(&str) -> String) -> Vec<(String, String)> {
    let mut srcs = workspace_sources();
    let (_, src) = srcs.iter_mut().find(|(f, _)| f == MERGE).expect(MERGE);
    *src = mutate(src);
    srcs
}

/// Освобождение перенумерации привязано к одной функции.
#[test]
fn mutation_renumbering_in_another_function_is_red() {
    let srcs = with_real_merge(|s| {
        format!(
            "{s}\nfn renumber_again_on(tx: &Transaction<'_>) -> Result<(), AppError> {{\n    tx.execute(\"UPDATE im_messages SET conversation_id = 1, seq = 2, rev = 2 WHERE id = 1\", []).map_err(map_rusqlite)?;\n    Ok(())\n}}\n"
        )
    });
    let err = check_revisions(&srcs).expect_err("красный");
    assert!(
        err.contains(&format!("{MERGE}::renumber_again_on")) && err.contains("без снимка"),
        "{err}"
    );
}

/// Текст или удаление в освобождённой записи снова требуют снимка.
#[test]
fn mutation_content_in_the_renumbering_is_red() {
    for column in CONTENT_COLUMNS {
        let srcs = with_real_merge(|s| {
            replace_once(
                s,
                RENUMBER_HEAD,
                &format!("{RENUMBER_HEAD}             {column} = NULL, \\\n"),
            )
        });
        let err = check_revisions(&srcs).expect_err("красный");
        assert!(
            err.contains("::merge_request_conversations_on меняет содержимое")
                && err.contains("ожидает ровно одно место, найдено 0"),
            "{column}: {err}"
        );
    }
}

/// Вторая такая запись в той же функции не прячется за освобождением.
#[test]
fn mutation_second_renumbering_in_the_same_function_is_red() {
    let anchor = "    move_copies_on(tx, source, target)?;\n";
    let srcs = with_real_merge(|s| {
        replace_once(
            s,
            anchor,
            &format!(
                "{anchor}    tx.execute(\"UPDATE im_messages SET rev = 1 WHERE id = 1\", []).map_err(map_rusqlite)?;\n"
            ),
        )
    });
    let err = check_revisions(&srcs).expect_err("красный");
    assert!(err.contains("ожидает ровно одно место, найдено 2"), "{err}");
}

#[test]
fn mutation_duplicated_exempt_site_is_red() {
    let real = read(REPO);
    let m = replace_once(
        &real,
        "            \"UPDATE im_messages SET reply_to_id = ?2 WHERE id = ?1\",",
        "            \"UPDATE im_messages SET reply_to_id = ?2 WHERE id = ?1 AND reply_to_id IS NULL\",\n        )\n        .map_err(map_rusqlite)?;\n        conn.execute(\n            \"UPDATE im_messages SET reply_to_id = ?2 WHERE id = ?1\",",
    );
    let err = check_revisions(&with_real_repo(m)).expect_err("красный");
    assert!(err.contains("ожидает ровно одно место"), "{err}");
}

// ------------------------------------------------------------ Фаза 50-04: FTS и rev (D-07)

const OPS: &str = "../trackly-infra/src/repos/im_ops.rs";
const OPS_SRC: &str = "trackly-infra/src/repos/im_ops.rs";

fn with_real_ops(mutated: String) -> Vec<(String, String)> {
    let mut srcs = workspace_sources();
    let slot = srcs
        .iter_mut()
        .find(|(f, _)| f == OPS_SRC)
        .expect("im_ops.rs");
    slot.1 = mutated;
    srcs
}

const FTS_CALL: &str = "    fts_update_on(conn, message_id, body_text)?;\n";
const SNAPSHOT_CALL: &str = "    repo.snapshot_message_revision_on(conn, message_id, now)?;\n";
/// Якоря снимка: сам вызов в `edit_message_on` и `delete_message_on` одинаков, поэтому
/// каждый якорь включает уникальный хвост (следующий за снимком UPDATE).
const BUMP_LINE: &str = "    let rev = repo.bump_last_seq_on(conn, conv)?;\n    conn.execute(\n";
const EDIT_UPDATE_TAIL: &str = "        \"UPDATE im_messages SET body_json = ?2";
const DELETE_UPDATE_TAIL: &str = "        \"UPDATE im_messages SET deleted_at_utc = ?2";
const DELETE_FTS_CALL: &str = "    fts_delete_on(conn, message_id)?;\n";
const BODY_UPDATE_HEAD: &str = "    conn.execute(\n        \"UPDATE im_messages SET body_json = ?2";

#[test]
fn control_real_edit_message_on_is_green_and_ordered() {
    // Положительный контроль: реальный порядок снимок -> UPDATE -> FTS проходит гейт.
    let real = read(OPS);
    let s = normalize(&real);
    let snap = s.find("snapshot_message_revision_on(").expect("снимок");
    let upd = s.find("UPDATE im_messages SET body_json").expect("UPDATE");
    let fts = s.find("fts_update_on(conn, message_id").expect("FTS");
    assert!(snap < upd && upd < fts, "порядок снимок -> запись -> FTS");
    check_revisions(&workspace_sources()).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_edit_without_fts_call_is_red() {
    let m = replace_once(&read(OPS), FTS_CALL, "");
    let err = check_revisions(&with_real_ops(m)).expect_err("красный");
    assert!(
        err.contains("D-07") && err.contains("edit_message_on"),
        "{err}"
    );
}

#[test]
fn mutation_fts_before_the_body_update_is_red() {
    // Перестановка: индекс обновлён ДО записи тела, между ними строка не меняется.
    let m = replace_once(&read(OPS), FTS_CALL, "");
    let m = replace_once(
        &m,
        BODY_UPDATE_HEAD,
        &format!("{FTS_CALL}{BODY_UPDATE_HEAD}"),
    );
    let err = check_revisions(&with_real_ops(m)).expect_err("красный");
    assert!(
        err.contains("D-07") && err.contains("edit_message_on"),
        "{err}"
    );
}

#[test]
fn mutation_edit_without_snapshot_is_red() {
    let m = replace_once(
        &read(OPS),
        &format!("{SNAPSHOT_CALL}{BUMP_LINE}{EDIT_UPDATE_TAIL}"),
        &format!("{BUMP_LINE}{EDIT_UPDATE_TAIL}"),
    );
    let err = check_revisions(&with_real_ops(m)).expect_err("красный");
    assert!(
        err.contains("edit_message_on") && err.contains("без снимка"),
        "{err}"
    );
}

#[test]
fn mutation_edit_snapshot_after_the_write_is_red() {
    let m = replace_once(
        &read(OPS),
        &format!("{SNAPSHOT_CALL}{BUMP_LINE}{EDIT_UPDATE_TAIL}"),
        &format!("{BUMP_LINE}{EDIT_UPDATE_TAIL}"),
    );
    let m = replace_once(&m, FTS_CALL, &format!("{FTS_CALL}{SNAPSHOT_CALL}"));
    let err = check_revisions(&with_real_ops(m)).expect_err("красный");
    assert!(
        err.contains("edit_message_on") && err.contains("без снимка"),
        "{err}"
    );
}

#[test]
fn control_real_delete_message_on_is_green_and_ordered() {
    let s = normalize(&read(OPS));
    let from = s
        .find("fn delete_message_core_on(")
        .expect("delete_message_core_on");
    let body = &s[from..];
    let snap = body.find("snapshot_message_revision_on(").expect("снимок");
    let upd = body
        .find("UPDATE im_messages SET deleted_at_utc")
        .expect("UPDATE");
    let fts = body.find("fts_delete_on(conn, message_id").expect("FTS");
    assert!(snap < upd && upd < fts, "порядок снимок -> запись -> FTS");
    check_revisions(&workspace_sources()).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_delete_without_fts_delete_call_is_red() {
    let m = replace_once(&read(OPS), DELETE_FTS_CALL, "");
    let err = check_revisions(&with_real_ops(m)).expect_err("красный");
    assert!(
        err.contains("D-07") && err.contains("delete_message_core_on"),
        "{err}"
    );
}

#[test]
fn mutation_delete_fts_before_the_write_is_red() {
    let m = replace_once(&read(OPS), DELETE_FTS_CALL, "");
    let m = replace_once(
        &m,
        &format!("{BUMP_LINE}{DELETE_UPDATE_TAIL}"),
        &format!("{DELETE_FTS_CALL}{BUMP_LINE}{DELETE_UPDATE_TAIL}"),
    );
    let err = check_revisions(&with_real_ops(m)).expect_err("красный");
    assert!(
        err.contains("D-07") && err.contains("delete_message_core_on"),
        "{err}"
    );
}

#[test]
fn mutation_delete_without_snapshot_is_red() {
    let m = replace_once(
        &read(OPS),
        &format!("{SNAPSHOT_CALL}{BUMP_LINE}{DELETE_UPDATE_TAIL}"),
        &format!("{BUMP_LINE}{DELETE_UPDATE_TAIL}"),
    );
    let err = check_revisions(&with_real_ops(m)).expect_err("красный");
    assert!(
        err.contains("delete_message_core_on") && err.contains("без снимка"),
        "{err}"
    );
}

const REACT_UPDATE_TAIL: &str = "        \"UPDATE im_messages SET rev = ?2 WHERE id = ?1\",";

#[test]
fn control_real_react_on_snapshots_before_the_rev_bump() {
    let s = normalize(&read(OPS));
    let body = &s[s.find("pub fn react_on(").expect("react_on")..];
    let snap = body.find("snapshot_message_revision_on(").expect("снимок");
    let upd = body
        .find("UPDATE im_messages SET rev = ?2")
        .expect("UPDATE rev");
    assert!(snap < upd, "порядок снимок -> бамп rev");
    check_revisions(&workspace_sources()).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_react_without_snapshot_is_red() {
    let m = replace_once(
        &read(OPS),
        &format!("{SNAPSHOT_CALL}{BUMP_LINE}{REACT_UPDATE_TAIL}"),
        &format!("{BUMP_LINE}{REACT_UPDATE_TAIL}"),
    );
    let err = check_revisions(&with_real_ops(m)).expect_err("красный");
    assert!(
        err.contains("react_on") && err.contains("без снимка"),
        "{err}"
    );
}

#[test]
fn mutation_react_snapshot_after_the_rev_bump_is_red() {
    let m = replace_once(
        &read(OPS),
        &format!("{SNAPSHOT_CALL}{BUMP_LINE}{REACT_UPDATE_TAIL}"),
        &format!("{BUMP_LINE}{REACT_UPDATE_TAIL}"),
    );
    let m = replace_once(
        &m,
        "    if present {\n        conn.execute(\n            \"INSERT INTO im_reactions",
        &format!(
            "{SNAPSHOT_CALL}    if present {{\n        conn.execute(\n            \"INSERT INTO im_reactions"
        ),
    );
    let err = check_revisions(&with_real_ops(m)).expect_err("красный");
    assert!(
        err.contains("react_on") && err.contains("без снимка"),
        "{err}"
    );
}

const REV_FN: &str = "\npub fn react_bump_on(conn: &Connection, id: i64, rev: i64) -> Result<(), AppError> {\n    SNAPSHOT_LINE    conn.execute(\"UPDATE im_messages SET rev = ?2 WHERE id = ?1\", params![id, rev]).map_err(map_rusqlite)?;\n    Ok(())\n}\n";

#[test]
fn control_rev_bump_with_snapshot_before_is_green() {
    let body = REV_FN.replace(
        "SNAPSHOT_LINE",
        "SqliteImRepository.snapshot_message_revision_on(conn, id, 0)?;\n    ",
    );
    let m = format!("{}{body}", read(OPS));
    check_revisions(&with_real_ops(m)).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_rev_bump_without_snapshot_is_red() {
    let body = REV_FN.replace("SNAPSHOT_LINE", "");
    assert!(!body.contains("snapshot_message_revision_on"));
    let m = format!("{}{body}", read(OPS));
    let err = check_revisions(&with_real_ops(m)).expect_err("красный");
    assert!(
        err.contains("react_bump_on") && err.contains("без снимка"),
        "{err}"
    );
}

#[test]
fn mutation_body_write_with_snapshot_but_without_fts_is_red() {
    let body = "\npub fn rewrite_on(conn: &Connection, id: i64) -> Result<(), AppError> {\n    SqliteImRepository.snapshot_message_revision_on(conn, id, 0)?;\n    conn.execute(\"UPDATE im_messages SET body_text = ?2 WHERE id = ?1\", params![id, \"x\"]).map_err(map_rusqlite)?;\n    Ok(())\n}\n";
    let m = format!("{}{body}", read(OPS));
    let err = check_revisions(&with_real_ops(m)).expect_err("красный");
    assert!(err.contains("D-07") && err.contains("rewrite_on"), "{err}");
}

// ------------------------------------------------------------ Фаза 52-05: стирание навсегда

const PURGE_FTS_CALL: &str = "    fts_delete_on(conn, mid)?;\n";
const PURGE_REVISIONS_DELETE: &str = "\"DELETE FROM im_message_revisions WHERE message_id = ?1\"";
const PURGE_UPDATE_HEAD: &str = "\"UPDATE im_messages SET purged_at_utc = ?2";

#[test]
fn control_real_purge_message_on_is_green() {
    check_revisions(&workspace_sources()).unwrap_or_else(|e| panic!("{e}"));
    check_purge_bodies(&workspace_sources()).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_snapshot_inside_purge_is_red() {
    // Снимок перед стиранием сохранил бы текст в ревизиях: гейт D молчит (освобождено), под-гейт красный.
    let m = replace_once(
        &read(OPS),
        "    let rev = repo.bump_last_seq_on(conn, conv)?;\n    conn.execute(\n        \"UPDATE im_messages SET purged_at_utc = ?2",
        "    repo.snapshot_message_revision_on(conn, mid, now)?;\n    let rev = repo.bump_last_seq_on(conn, conv)?;\n    conn.execute(\n        \"UPDATE im_messages SET purged_at_utc = ?2",
    );
    let err = check_purge_bodies(&with_real_ops(m)).expect_err("красный");
    assert!(
        err.contains("purge_message_on") && err.contains("снимок ревизии"),
        "{err}"
    );
}

#[test]
fn mutation_purge_without_fts_delete_is_red() {
    let m = replace_once(&read(OPS), PURGE_FTS_CALL, "");
    let srcs = with_real_ops(m);
    let e1 = check_purge_bodies(&srcs).expect_err("красный под-гейт");
    assert!(e1.contains("fts_delete_on("), "{e1}");
    let e2 = check_revisions(&srcs).expect_err("красный гейт D");
    assert!(
        e2.contains("D-07") && e2.contains("purge_message_on"),
        "{e2}"
    );
}

#[test]
fn mutation_purge_without_revisions_delete_is_red() {
    let m = replace_once(
        &read(OPS),
        PURGE_REVISIONS_DELETE,
        "\"SELECT ?1 WHERE ?1 IS NULL\"",
    );
    let err = check_purge_bodies(&with_real_ops(m)).expect_err("красный");
    assert!(err.contains("DELETE FROM im_message_revisions"), "{err}");
}

#[test]
fn mutation_purge_deleting_the_row_is_red() {
    // Строку нельзя удалять: дельта по rev не принесёт исчезновение.
    let m = replace_once(
        &read(OPS),
        PURGE_FTS_CALL,
        &format!(
            "{PURGE_FTS_CALL}    conn.execute(\"DELETE FROM im_messages WHERE id = ?1\", params![mid]).map_err(map_rusqlite)?;\n"
        ),
    );
    let err = check_purge_bodies(&with_real_ops(m)).expect_err("красный");
    assert!(err.contains("удаляет строку im_messages"), "{err}");
}

#[test]
fn mutation_unlisted_purge_clone_is_red() {
    // Освобождение действует только по имени: тот же UPDATE в другой функции без снимка красный.
    let body = "\npub fn purge_clone_on(conn: &Connection, id: i64) -> Result<(), AppError> {\n    conn.execute(\"UPDATE im_messages SET purged_at_utc = ?2 WHERE id = ?1\", params![id, 0]).map_err(map_rusqlite)?;\n    fts_delete_on(conn, id)?;\n    Ok(())\n}\n";
    let m = format!("{}{body}", read(OPS));
    let err = check_revisions(&with_real_ops(m)).expect_err("красный");
    assert!(
        err.contains("purge_clone_on") && err.contains("без снимка ревизии"),
        "{err}"
    );
}

#[test]
fn mutation_purge_update_duplicated_is_red() {
    // Две записи в освобождённой функции: освобождение ожидает ровно одну.
    let m = replace_once(
        &read(OPS),
        PURGE_REVISIONS_DELETE,
        &format!(
            "\"UPDATE im_messages SET purged_at_utc = ?2 WHERE id = ?1\", params![mid, now]).map_err(map_rusqlite)?;\n    conn.execute({PURGE_REVISIONS_DELETE}"
        ),
    );
    let err = check_revisions(&with_real_ops(m)).expect_err("красный");
    assert!(err.contains("ровно одну запись"), "{err}");
}

#[test]
fn purge_update_anchor_is_unique_in_real_source() {
    // Страховка якорей мутаций: ни один не молчит из-за потери уникальности.
    let real = read(OPS);
    for a in [PURGE_FTS_CALL, PURGE_REVISIONS_DELETE, PURGE_UPDATE_HEAD] {
        assert_eq!(real.matches(a).count(), 1, "якорь не уникален: {a}");
    }
}

// ------------------------------------------- гейты G и H

const WRITE_CHECKED: &[&str] = &[
    "send_request",
    "edit",
    "delete",
    "react",
    "message_pin",
    "forward",
    "draft_put",
];

/// Err - где право писать решается не в транзакции писателя.
fn check_write_permission(src: &str) -> Result<(), String> {
    let s = normalize(src);
    let mut v = Vec::new();
    let mut checked = Vec::new();
    for (name, start, end) in fns(&s) {
        let body = &s[start..end];
        for p in all_positions(body, "require_can_write(") {
            if name == "require_can_write" {
                continue;
            }
            let inside = all_positions(body, "writer.execute(").iter().any(|w| {
                let close = match_paren(body, w + "writer.execute".len());
                (*w..close).contains(&p)
                    && body[*w..p].contains(".transaction()")
                    && body[p..close].contains(".commit()")
            });
            if !inside {
                v.push(format!("G: `{name}` решает право писать вне транзакции"));
            }
            checked.push(name.clone());
        }
    }
    if checked != WRITE_CHECKED {
        v.push(format!(
            "G: ожидались {WRITE_CHECKED:?}, найдены {checked:?}"
        ));
    }
    if v.is_empty() {
        Ok(())
    } else {
        Err(v.join("\n"))
    }
}

const TREE_SIGNALS: &[&str] = &[
    "EntitiesChanged",
    "broadcast_entities(",
    "send_entities_changed",
];

fn tree_signals(src: &str) -> Vec<&'static str> {
    let s = normalize(src);
    let found = TREE_SIGNALS.iter().filter(|n| s.contains(**n));
    found.copied().collect()
}

#[test]
fn gate_write_permission_is_decided_in_the_transaction() {
    check_write_permission(&read(SERVICE)).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_write_permission_outside_the_transaction_is_red() {
    let real = read(SERVICE);
    let header = "    pub async fn send_request(";
    let call = "require_can_write(&access)?;";
    let gone = mutate_in_fn(&real, header, call, "");
    let err = check_write_permission(&gone).expect_err("проверка пропала");
    assert!(err.contains("ожидались"), "{err}");
    for (what, anchor, with) in [
        (
            "до писателя",
            "let client_id = client_msg_id.to_string();",
            "let client_id = client_msg_id.to_string(); require_can_write(&access)?;",
        ),
        (
            "после коммита",
            "Ok(Written::Sent(row, effect, had_draft))",
            "require_can_write(&access)?; Ok(Written::Sent(row, effect, had_draft))",
        ),
    ] {
        let m = mutate_in_fn(&gone, header, anchor, with);
        let err = check_write_permission(&m).expect_err(what);
        assert!(err.contains("`send_request` решает"), "{what}: {err}");
    }
}

#[test]
fn gate_chat_never_reloads_the_tree() {
    for file in [
        SERVICE,
        SERVICE_MOD,
        SERVICE_REQ,
        "src/services/im_publish.rs",
    ] {
        let real = read(file);
        assert_eq!(tree_signals(&real), Vec::<&str>::new(), "{file}");
        for signal in TREE_SIGNALS {
            let m = format!("{real}\nfn sneaky() {{ {signal}(&self); }}\n");
            assert!(!tree_signals(&m).is_empty(), "{file}: {signal}");
        }
    }
}
