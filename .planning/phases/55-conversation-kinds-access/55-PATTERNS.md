# Phase 55: Виды бесед и единый доступ - Pattern Map

**Mapped:** 2026-12-26
**Files analyzed:** 24 (новые и изменяемые)
**Analogs found:** 23 / 24 (без полного аналога: вычислитель `im_access.rs`, собирается из двух частичных)

Пути ниже даны от корня репозитория. Сокращения: `core` = `crates/trackly-core/src`, `infra` = `crates/trackly-infra`, `app` = `crates/trackly-app`.

## Расхождения с RESEARCH.md (планировщику учесть)

1. **`impl FromSql for ConversationKind` невозможен.** `trackly-core` не зависит от `rusqlite` (`crates/trackly-core/Cargo.toml`, тест `no_io_deps` это проверяет), а в `trackly-infra` и трейт, и тип чужие (orphan rule). Разбирать строку в `map_conv` по образцу `places_sqlite.rs::from_row` (см. ниже).
2. **Гейт `app/tests/im_changed_gate.rs` ищет мутаторы по подстроке.** `create_request_conversation_on(` не содержит `create_conversation_on(`, поэтому новую функцию надо явно добавить в `REPO_MUTATORS`, а новые операции над `im_reader_state` в `OPS_MUTATORS` и `OPS_CALL_SITES`.
3. **`advance_read_on` и `mute_set_on` пишут только в `im_members`.** Для Request без ветки первая молча вернёт `false`, вторая ответит NotFound.
4. **Правило аудитории заявки уже есть во втором месте:** `app/src/dto/printer.rs::is_visible_to` (с строки 488, ветки `ChatMessage` и `AttachmentsChanged`). Переделывать не обязательно, но это эталон «персонал, автор, участник».

## File Classification

| Новый/изменяемый файл | Роль | Поток данных | Ближайший аналог | Совпадение |
|---|---|---|---|---|
| `migrations/V075__im_conversation_kinds.sql` (новый) | migration | batch | `migrations/V074__im_moderation_via_link.sql` | exact |
| `core/domain/im.rs` (enum `ConversationKind`, политики) | model | transform | `core/domain/history_events.rs`, `core/domain/attachments.rs::ParentKind` | exact |
| `core/domain/chat.rs` (`request_chat_can_access`) | utility | transform | тот же файл, `can_post_status` / `request_type_has_chat` | exact |
| `infra/src/repos/im_access.rs` (новый) + `mod.rs` | repository | request-response | `chat_service.rs::load_access` + `im_sqlite.rs::member_row_on` | partial |
| `infra/src/repos/im_sqlite.rs` | repository | CRUD | тот же файл | exact |
| `infra/src/repos/im_ops.rs` | service (ops) | CRUD | тот же файл | exact |
| `infra/src/repos/im_moderation_sqlite.rs` | repository | CRUD | тот же файл | exact |
| `app/src/services/im_service.rs` | service | request-response, pub-sub | тот же файл (`history`, `send_request`, `mark_read`) | exact |
| `app/src/services/attachment_service.rs` | service | file-I/O | тот же файл (`authorize_im`, `decide`) | exact |
| `app/src/services/chat_service.rs` | service | request-response | тот же файл (`load_access`) | exact |
| `app/src/attachments_protocol.rs` (проверить) | route | file-I/O | тот же файл (`open_for_read_or_moderation`) | exact |
| `ui/src/features/requests/chat/RequestChat.svelte` | component | request-response | тот же файл | exact |
| `ui/src/features/requests/chat/ChatComposer.svelte` | component | request-response | тот же файл | exact |
| `infra/tests/im_kinds_migration.rs` (новый) | test | batch | `infra/tests/im_moderation_via_link_migration.rs` | exact |
| `infra/tests/im_access.rs` (новый) | test | CRUD | `infra/tests/im_moderation_via_link_migration.rs` (открытие БД), `im_repo.rs` | role-match |
| `infra/tests/im_migration.rs` (колонка `request_id`) | test | batch | тот же файл | exact |
| `infra/tests/suites/infra.rs` | config | - | тот же файл | exact |
| `app/tests/im_conv_access.rs` (новый) | test | request-response | `app/tests/im_visibility.rs` (сканер маркера, `world()`), `im_support/http.rs` | role-match |
| `app/tests/im_kind_matrix.rs` (новый) | test | request-response | `app/tests/role_endpoint_matrix.rs::chat_role_matrix_http` | role-match |
| `app/tests/im_support/mod.rs` | test utility | CRUD | `create_conversation` там же, `chat_support::seed_request` | exact |
| `app/tests/suites/server.rs` | config | - | тот же файл | exact |
| `app/tests/{chat_access,chat_http,chat_mute,chat_unread,chat_send,chat_drafts,role_endpoint_matrix}.rs` | test | request-response | сами файлы | exact |
| `app/tests/{im_changed_gate,im_caller_active_gate}.rs` | test (гейт) | transform | сами файлы | exact |
| гейт «нет авторизации через `member_row_on`» (новый или в существующем) | test (гейт) | transform | `app/tests/im_caller_active_gate.rs` | role-match |

## Pattern Assignments

### `migrations/V075__im_conversation_kinds.sql` (migration, batch)

**Аналог:** `migrations/V074__im_moderation_via_link.sql` (перестройка ради CHECK).

```sql
-- SQLite не меняет CHECK на месте, поэтому ... перестраивается.
-- Внешних ключей и дочерних таблиц ... нет: PRAGMA foreign_keys не нужен.
CREATE TABLE im_moderation_log_v074 ( ... );
INSERT INTO im_moderation_log_v074 (id, ...) SELECT id, ... FROM im_moderation_log ORDER BY id;
DROP TABLE im_moderation_log;
ALTER TABLE im_moderation_log_v074 RENAME TO im_moderation_log;
CREATE INDEX ...;
PRAGMA user_version = 74;          -- последняя строка файла
```

Колонки для переноса: V058 (`id, kind, title, dialog_key, created_by_user_id, created_at_utc, last_seq`), V063 (`archived_at_utc`), V067 (`pinned_message_id, pinned_by_user_id, pinned_at_utc`). Полный SQL (включая `sqlite_sequence`, `uq_im_conversations_request`, `im_reader_state`) дан в RESEARCH.md, «Паттерн 5» и «Паттерн 3». V074 `sqlite_sequence` не переносит, эту часть брать из RESEARCH. Стиль новой таблицы личного состояния: `V065__im_client_state.sql` (`im_drafts`: без FK, составной PK, unix-секунды).

---

### `core/domain/im.rs` (model, transform)

**Аналог:** `core/domain/history_events.rs` строки 20-60.

```rust
pub const ALL: [HistoryEventKind; 8] = [ Self::GroupJoined, /* ... */ ];

pub fn as_str(&self) -> &'static str {
    match self {
        Self::GroupJoined => "group_joined",
        // ... без `_`
    }
}

pub fn from_str_lenient(s: &str) -> Option<Self> {
    match s {
        "group_joined" => Some(Self::GroupJoined),
        _ => None,
    }
}
```

`ParentKind` (`core/domain/attachments.rs` строки 39-66) использует пару `as_str` / `parse -> Option<Self>`; для `ConversationKind` взять эту пару имён. `_ => None` допустим только в `parse`. Для `ConversationKind` не выводить `PartialEq` (D-09), политики делать методами с exhaustive `match`. `ALL` нужен матричному тесту.

---

### `core/domain/chat.rs` (utility, transform)

**Аналог:** тот же файл, чистые функции и `#[cfg(test)] mod tests` внизу.

```rust
/// Писать можно только пока заявка открыта (D-07).
pub fn can_post_status(status: &str) -> bool {
    OPEN_REPAIR_STATUSES.contains(&status)
}

pub fn request_type_has_chat(request_type: &str) -> bool {
    matches!(request_type, "repair" | "cartridge_replace" | "free_form")
}
```

Новая `request_chat_can_access(role: &Role, user_id: Option<i64>, requested_by, participants)` использует `trackly_core::auth::Role` (`core/auth.rs` строка 18: `Admin`, `Manager`, `Employee`; `from_str` / `as_str`).

---

### `infra/src/repos/im_access.rs` (repository, request-response)

**Аналог 1:** `app/src/services/chat_service.rs::load_access` (с строки 186) - источник ветки Request.

```rust
conn.query_row(
    "SELECT requested_by_user_id, request_type, status, resolution_notes \
       FROM requests WHERE id = ?1 AND deleted_at_utc IS NULL",
    params![request_id], ...
).optional().map_err(map_rusqlite)?
// ...
let participants = SqliteRepairRepository.participant_user_ids(&conn, request_id)?;
// ...
if !is_staff(caller) {
    let Some(uid) = caller.user_id else { return Err(AppError::Forbidden); };
    if access.requested_by != Some(uid) && !access.participants.contains(&uid) {
        return Err(AppError::Forbidden);
    }
}
```

**Аналог 2:** `infra/src/repos/im_sqlite.rs::member_row_on` (строки 285-299) и `active_member_ids_on` (301+) - сигнатуры `(&self, conn: &Connection, ...) -> Result<..., AppError>`, ветки Dialog/Room.

```rust
conn.query_row(
    "SELECT role, left_at_utc, left_seq, visible_from_seq, last_read_seq, muted \
     FROM im_members WHERE conversation_id = ?1 AND user_id = ?2",
    params![conversation_id, user_id],
    |r| map_member(r, 0),
).optional().map_err(map_rusqlite)
```

**Право записи Dialog/Room** переезжает из `im_service.rs::can_write_on` (строки 765-800):

```rust
let is_dialog = conv.kind == "dialog";
let peer_active = if is_dialog {
    let self_active: bool = conn.query_row(
        "SELECT is_active = 1 AND deleted_at_utc IS NULL FROM users WHERE id = ?1",
        [user_id], |r| r.get(0)).map_err(map_rusqlite)?;
    self_active && repo.dialog_peer_on(conn, conversation_id, user_id)?.is_none_or(|p| p.2)
} else { true };
Ok(can_post_in(member.left_at_utc, conv.archived_at_utc, is_dialog, peer_active))
```

**Импорты** брать как в `im_ops.rs` (строки 9-21): `rusqlite::{params, Connection, OptionalExtension}`, `trackly_core::error::AppError`, `super::im_sqlite::ImConversationRow`, `super::SqliteImRepository`, `crate::error_conversions::map_rusqlite`. Модуль объявить в `repos/mod.rs` (алфавитный список `pub mod`).

---

### `infra/src/repos/im_sqlite.rs` (repository, CRUD)

**Чтение `kind`** - `map_conv` (строка 174) переводится на enum по образцу `places_sqlite.rs::from_row` (строки 47-59):

```rust
let kind_sql: String = row.get(2)?;
let kind = PlaceKind::from_str(&kind_sql).map_err(|_| {
    rusqlite::Error::FromSqlConversionFailure(
        2,
        rusqlite::types::Type::Text,
        format!("invalid places.kind in DB: {kind_sql}").into(),
    )
})?;
```

**Создание** - `create_conversation_on` (строки 249-266); рядом добавить вариант для request с `request_id`:

```rust
conn.execute(
    "INSERT INTO im_conversations (kind, title, dialog_key, created_by_user_id, \
     created_at_utc) VALUES (?1, ?2, ?3, ?4, ?5)",
    params![kind, title, dialog_key, created_by, now],
).map_err(map_rusqlite)?;
Ok(conn.last_insert_rowid())
```

**Фильтры по виду** (компилятор их не увидит): `conversations_of_user_on` (строка 1567, `FROM im_members m JOIN im_conversations c ... WHERE m.user_id = ?1`), `search_left_changed_on` (~1121), `search_indexed_on` (~1190), `conversations_all_on` (~2034) и `conversation_mod_row_on` (~2123) через `MOD_CONV_FILTER` (строка 2358). Образец уже существующего фильтра: строка 539 `AND c.kind = 'room'`. Список остальных функций - таблица в RESEARCH.md.

---

### `infra/src/repos/im_ops.rs` (ops, CRUD)

**Порядок «сначала доступ, потом вид»** - `require_author_on` (строки 124-162):

```rust
let not_found = AppError::NotFound { entity: "conversation", id: conv };
let row = repo.conversation_row_on(conn, conv)?.ok_or(AppError::NotFound { .. })?;
let member = repo.member_row_on(conn, conv, actor)?.ok_or(not_found)?;
if member.left_at_utc.is_some() { return Err(AppError::Forbidden); }
if row.kind != "room" {
    return Err(validation("conversationId", "Операция доступна только для комнат"));
}
```

`leave_on` (450) держит тот же порядок. `room_row_on` (481) проверяет только вид (вызывающий проверил Admin): для Request/Announcement там нужен NotFound.

**Проверка активности** - `require_active_caller_on` (строка 56), не писать свой SELECT.

**Личное состояние Request** - образцы `advance_read_on` (727-769, `MAX(last_read_seq, MIN(?3, last_seq))`) и upsert из `emoji_use_on`:

```rust
"INSERT INTO im_emoji_recent (...) VALUES (?1, ?2, 1, ?3) \
 ON CONFLICT (user_id, emoji) DO UPDATE SET uses = uses + 1, ..."
```

Строка в `im_reader_state` создаётся лениво таким `ON CONFLICT`.

---

### `app/src/services/im_service.rs` (service, request-response + pub-sub)

**Шаблон читателя** - `history` (с строки 2623):

```rust
let Some(user_id) = caller.user_id else { return Err(AppError::Forbidden); };
tokio::task::spawn_blocking(move || {
    let conn = readers.acquire();
    im_ops::require_active_caller_on(&conn, user_id)?;
    let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
    let m = repo.member_row_on(&tx, conversation_id, user_id)?          // -> access_on
        .ok_or(AppError::NotFound { entity: "im_conversation", id: conversation_id })?;
    // ... member_window(m.visible_from_seq, left)
}).await.map_err(internal)?
```

**Шаблон писателя** - `send_request` (с строки 882): `writer.execute(move |conn| { let tx = ...; require_active_caller_on; доступ; require_can_write_on; мутация; recipients; commit })`, затем `hub.publish(&recipients, ImSignal::Changed { conversation_id, rev })` строго после await. `repo.active_member_ids_on(&tx, conversation_id)?` заменить на `recipients_on`. После коммита там же перечитывается `member_row_on(..)` для DTO - тоже на `access_on`.

**Ветвление получателей** - `mark_read` (с строки 2504):

```rust
let advanced = im_ops::advance_read_on(&tx, conversation_id, user_id, up_to_seq, now)?;
let mut recipients = vec![user_id];
if conv.kind == "dialog" { /* + peer */ }
let dto = conversation_dto_on(&tx, user_id, conversation_id)?;
```

**Опасное ветвление** - закреп (строка 1487): `conv.kind != "dialog" && member.role != "creator" && !caller_is_admin` считает любой не-диалог комнатой. Заменить на exhaustive match.

Полный список 23 мест - таблица «Инвентаризация» в RESEARCH.md. DTO сохраняют `kind: String` (`conv.kind.as_str().to_string()`), wire-контракт не меняется.

---

### `app/src/services/attachment_service.rs` (service, file-I/O)

**Аналог:** `authorize_im` (строки 182-290) и чистый `decide` (с строки 1296).

```rust
ParentKind::ImDraft => {
    let conv = repo.conversation_row_on(conn, parent.id)?
        .ok_or(AppError::NotFound { entity: "conversation", id: parent.id })?;
    let member = repo.member_row_on(conn, parent.id, user)?
        .ok_or(AppError::Forbidden)?;          // Dialog/Room оставить 403; новые виды -> 404
```

`ImMessage` так же: NotFound `"message"` при отсутствии сообщения. Для пути по id вложения ошибка обязана быть `attachment` с id вложения. Готовый образец подмены - `open_for_read` (548-580):

```rust
let perms = self.authorize(parent, caller, Intent::Read).await?;
if parent.kind == ParentKind::ImDraft && row.uploaded_by_user_id != caller.user_id {
    return Err(AppError::NotFound { entity: "attachment", id });
}
```

`open_for_moderation` (с строки 651) проверяет только роль и владельца режима, `parent_kind == ImMessage`, `!purged`; вид беседы не проверяется. Добавить отказ для немодерируемых видов (вход из `attachments_protocol.rs:137`).

---

### `app/src/services/chat_service.rs` (service, request-response)

`load_access` (с строки 186): заменить оба `Err(AppError::Forbidden)` на `AppError::NotFound { entity: "request", id: request_id }` (тот же `entity`, что уже отдаётся для отсутствующей заявки строками выше) и вызвать `request_chat_can_access`. `authorize` (172-181, `ad_register` -> Forbidden) не менять.

---

### `ui/src/features/requests/chat/*.svelte` (component)

`RequestChat.svelte` строка 216 и 316, `ChatComposer.svelte` строка 130:

```ts
loadError = code === 'FORBIDDEN' || code === 'Forbidden' ? 'forbidden' : 'network';
// ...
const forbidden = code === 'FORBIDDEN' || code === 'Forbidden' || code === 'UNAUTHORIZED';
```

Добавить `code === 'NOT_FOUND'` (такое сравнение уже есть в `ui/src/features/groups/GroupPanel.svelte:89`).

---

### `infra/tests/im_kinds_migration.rs` (test, batch)

**Аналог:** `infra/tests/im_moderation_via_link_migration.rs` - `open_at(dir, v)` через `migrations::run_up_to`, `apply_writer_pragmas`, `dump()` через `quote(col) || '|'`, `seed_73` с разрывом id, затем:

```rust
let before = dump(&conn);
migrations::run_up_to(&mut conn, 74).expect("migrate to 74");
assert_eq!(dump(&conn), before);
assert!(conn.last_insert_rowid() > 20);
// отдельный тест: последняя строка файла == "PRAGMA user_version = 74;"
```

В `im_migration.rs::v058_creates_im_tables_with_columns` (строка 68) дописать `request_id` в список колонок. Новые файлы подключить в `infra/tests/suites/infra.rs` строками `#[path = "../x.rs"] mod x;` по алфавиту.

---

### `app/tests/im_conv_access.rs`, `im_kind_matrix.rs`, `im_support/mod.rs`

**Окружение:** `im_support::{build_ctx, seed_user, seed_user_with, cookie, seed_room, drain}` и `im_support::http::post(ctx, name, cookie, body) -> (StatusCode, Value)`. Шаблон «мира» теста:

```rust
mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, seed_room, seed_user};

let (ctx, dir) = build_ctx().await;
let ivanov = seed_user(&ctx, "sv_ivanov", "Иванов И.И.", "employee").await;
let conv = seed_room(&ctx, ivanov, "Общая", &[petrov]).await;
let ck = cookie(&ctx, ivanov, Role::Employee).await;
```

**Засев заявки:** `app/tests/chat_support/mod.rs` - `seed_request` (36), `soft_delete_request` (67), `add_participant` (81).

**Хелпер request-беседы:** `im_support::create_conversation` сейчас отвергает всё кроме `"dialog"`/`"room"` (`_ => return Err(dirty_validation("kind", "dialog или room"))`). Добавить отдельные хелперы поверх repo-функции: `ctx.writer.execute(move |conn| { let tx = ...; ...; tx.commit() })`.

**Матрица ролей:** `role_endpoint_matrix.rs` - `gt_env` (3813), `gt_post` (3849), `chat_role_matrix_http` (5497); тесты в `tokio::time::timeout(Duration::from_secs(60), ...)`.

Подключить в `app/tests/suites/server.rs`.

---

### Существующие тесты `chat_*`

`chat_access.rs`, форма ожидания, которую надо заменить:

```rust
assert!(matches!(ctx.chat.feed(&denied, r).await, Err(AppError::Forbidden)));
// -> Err(AppError::NotFound { entity: "request", .. })
```

Затрагиваются `chat_access_roles_matrix` и ghost в `chat_access_missing_deleted_and_no_identity`; `chat_access_ad_register_has_no_chat` остаётся. Остальные файлы перечислены в RESEARCH.md.

---

### Гейты

**`im_caller_active_gate.rs`:** `require_active_caller_on(` первым действием внутри замыкания, раньше `repo.`, `im_ops::`, `tx.`; точные `CALLER_FNS`, `TOTAL = 33`, `CHECKED = 32`. `access_on(` не должен оказаться раньше проверки активности.

**Новый гейт «нет `member_row_on` для авторизации»:** взять ту же механику (чтение реального исходника, точный инвентарь с причинами освобождения, мутационное доказательство с уникальным якорем).

```rust
/// (функция, причина): освобождение действительно, только пока тело вызывает `delegate(`.
const EXEMPT: &[(&str, &str, &str)] = &[("send", "делегирует в send_request", "send_request(")];
```

**`im_changed_gate.rs`:** `OPS_MUTATORS` (229), `OPS_CALL_SITES` (262, по записи на каждый вызов), `REPO_MUTATORS` (322), `REPO_CALLERS` (340: `im_ops.rs`, `im_sqlite.rs`, `im_service.rs`). Мутаторы из нового `im_access.rs` вызывать нельзя без расширения `REPO_CALLERS`.

## Shared Patterns

### Отказ «как несуществующая»
**Источник:** `im_service.rs::history`, `core/error.rs` (`NotFound { entity, id }`, строки 76-81; код `NOT_FOUND`, details `{entity, id}`).
**Применять:** все пути по id беседы, сообщения, вложения, заявки. `entity` и `id` те же, что путь отдаёт для отсутствующей записи.

```rust
let not_found = || AppError::NotFound { entity: "im_conversation", id: conversation_id };
```

В проекте три разных `entity` для беседы: `"im_conversation"` (im_service), `"conversation"` (im_ops, вложения), `"message"`/`"im_message"`. Поэтому `access_on` возвращает `Option`, а `entity` подставляет вызывающий.

### Активный вызывающий
**Источник:** `infra/src/repos/im_ops.rs:56`
**Применять:** первым действием каждого замыкания сервиса (401 одинаков для любой беседы).

### Доступ внутри писателя (TOCTOU)
**Источник:** `im_service.rs::send_request` («Состояние, от которого зависит решение, читается здесь, в писателе»).
**Применять:** все мутации.

### Публикация после коммита
**Источник:** `send_request`, `mark_read`.
**Применять:** все сигналы; получатели вычисляются в транзакции, `hub.publish` после `.await`.

### Приватность
Репозиторий публичный: в тестах только вымышленные имена («Иванов И.И.», «Петров П.П.», «Кузнецов К.К.»).

## No Analog Found

| Файл / часть | Роль | Поток | Причина |
|---|---|---|---|
| `im_access.rs` как единый вычислитель по виду (с синтезом `ImMemberRow`) | repository | request-response | Вычислителя по виду в коде нет; собирать из `load_access`, `member_row_on`, `can_write_on` и RESEARCH.md «Паттерн 1» |

## Metadata

**Область поиска:** `migrations/`, `crates/trackly-{core,infra,app}/{src,tests}`, `ui/src/features/requests/chat`
**Основные аналоги прочитаны:** `chat_service.rs`, `im_service.rs`, `attachment_service.rs`, `im_ops.rs`, `im_sqlite.rs`, `chat.rs`, V058/V063/V065/V067/V074, тесты миграции V074, `im_support`, гейты
**Номера строк:** на коммите `2f06b8f3`; отмеченные `~` приблизительные
**Дата:** 2026-12-26
