# Phase 55: Виды бесед и единый доступ - Research

**Researched:** 2026-12-26
**Domain:** Rust / rusqlite / refinery: авторизация бесед мессенджера, перестройка таблицы SQLite
**Confidence:** HIGH (всё проверено по коду репозитория; открытые решения помечены)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Кто имеет доступ к беседе заявки (RCH-02)
- **D-01:** Читать и писать в беседу заявки могут Администраторы, Менеджеры, автор заявки
  (`requested_by_user_id`) **и участники заявки** (`request_participants`) — ровно как сегодня в
  `chat_service.rs::load_access`. Никто не теряет доступ после обновления. Критерий 1 ROADMAP
  («ровно автор, Менеджеры и Администраторы») уточнён: участники входят в правило.
- **D-02:** Доступ вычисляется на лету из заявки и роли/состояния пользователя: смена роли,
  блокировка, добавление/снятие участника меняют доступ без правки состава беседы. Строка в
  `im_members` (если планировщик решит хранить там личное состояние) доступа НЕ даёт.
- **D-03:** Прочие правила заявочного чата переносятся без изменений: удалённая заявка — нет
  доступа; у `ad_register` чата нет (`request_type_has_chat`); право писать дополнительно
  ограничено статусом (`can_post_status`); заблокированный/неактивный — отказ
  (`require_active_caller_on`).

#### Ответ постороннему (критерий 2)
- **D-04:** Посторонний получает **404 — как на несуществующую** беседу/заявку — везде: и в новом
  вычислителе (история, догрузка, поиск, вложения, реакции, рассылка WS), и в действующих
  маршрутах заявочного чата `chat_*` (сейчас там 403 `Forbidden`). Оба транспорта (HTTP и Tauri
  invoke). Тело и код ответа неотличимы от несуществующего id.
- **D-05:** Смена 403→404 в `chat_*` не должна ломать фронтенд: планировщик проверяет, как UI
  заявки обрабатывает отказ, и обновляет существующие тесты, ожидающие `Forbidden`.

#### Объём фазы
- **D-06:** Только каркас. Вводятся оба новых вида — `request` и `announcement` — одной
  перестройкой `im_conversations` (вторую перестройку в Фазе 59 не делать).
- **D-07:** Вид `announcement` до Фазы 59 закрыт для всех (fail-closed: вычислитель отказывает
  любому вызывающему).
- **D-08:** Беседы заявок в этой фазе не создаются ни миграцией, ни при создании заявки — это
  Фаза 56 вместе с переносом истории. Проверки доступа к `request`-беседам в 55 идут на беседах,
  созданных тестами.
- **D-09:** `kind` — enum в `trackly-core` (Dialog, Room, Request, Announcement), все ветвления —
  `match` без `_`; тест «вид × операция» гарантирует, что новый вид не получит молча комнатное
  поведение (добавить/исключить участника, выйти, архив, Автор, списки, поиск, пересылка,
  счётчики, модерация).

### Claude's Discretion
- Где хранить личное состояние (прочитанность, mute) для бесед без членства — ленивая строка
  `im_members` без права доступа или отдельная таблица/`chat_reads`; подтвердить при планировании.
- Форма API вычислителя (`access_on` → структура прав), колонка связи `request_id` и индексы.
- Порядок шагов перестройки таблицы и проверка на непустой базе.

### Deferred Ideas (OUT OF SCOPE)
- Создание бесед заявок и перенос истории `chat_*` — Фаза 56.
- Правило доступа к объявлениям (аудитория, автор, отзыв) — Фаза 59.
- «Супервизор — фоновая задача может навсегда остаться в статусе running» — не относится к доступу бесед.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| RCH-02 | Доступ к чату заявки вычисляется из заявки (автор, Менеджеры, Администраторы; D-01 добавляет участников), а не из состава комнаты | Паттерны 1-4: вычислитель `access_on`, общий с `chat_service` источник аудитории, отдельная таблица личного состояния, миграция V075 |
</phase_requirements>

## Project Constraints (from CLAUDE.md)

- Репозиторий публичный: никаких реальных названий, ФИО, реквизитов ни в коде, ни в тестах, ни в `.planning/`. В тестах «Иванов И.И.», «Петров П.П.». Есть гейт `scripts/check-privacy.mjs` в pre-commit и CI (ФИО он не ловит). [VERIFIED: codebase; память проекта]
- `rusqlite` + `refinery`, единственный писатель через `WriterHandle`, чтения через `ReaderPool`.
- UI только на русском. Версии стека брать из `Cargo.toml`, не из CLAUDE.md (rusqlite 0.38, refinery 0.9).
- Правки только в рамках GSD-workflow.

## Summary

Новых зависимостей нет. Фаза состоит из четырёх вещей: миграция V075 (перестройка `im_conversations`), enum `ConversationKind` в `trackly-core`, один вычислитель доступа в `trackly-infra`, и замена 403→404 в `chat_*`. Перестройка безопасна: на `im_conversations` нет ни одного `REFERENCES`, триггера, view или явного индекса (кроме неявного UNIQUE `dialog_key`). Проверил SQL перестройки с сохранением `sqlite_sequence` на SQLite 3.55 (схема из V058+V063+V067, непустая таблица).

Главный риск не в миграции. Сейчас «членство = доступ» зашито двумя способами: (а) вызовы `member_row_on(...)` в `im_service`, `attachment_service`, `im_ops`; (б) `JOIN im_members` прямо в SQL (список, sync, поиск, непрочитанные реакции). Ленивая строка `im_members` для беседы заявки протекла бы через (б) после отзыва доступа. Поэтому: личное состояние хранить в **отдельной таблице**, а в SQL из (б) всё равно добавить фильтр по виду и проверить это пробой с «подброшенной» строкой членства.

Второй риск: пути `send/edit/delete/react/forward` после коммита перечитывают `member_row_on(...).ok_or(Forbidden)` для сборки DTO. Без замены на вычислитель отправка в беседу заявки сохранит сообщение и ответит 403.

**Primary recommendation:** `access_on(conn, conversation_id, user_id) -> Option<ConvAccess>`, где для `request` строка участника синтезируется в памяти; это почти механическая замена `member_row_on`, плюс позиционный гейт, запрещающий прямые вызовы `member_row_on` для авторизации.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Вид беседы и политики «вид × операция» | `trackly-core` (чистый) | — | без I/O, exhaustive match |
| Вычислитель доступа и получателей | `trackly-infra` (repos) | — | нужен `&Connection`, вызывается и на читателе, и внутри писателя (TOCTOU), в том числе из `im_ops` |
| Коды ответов / отказ «как нет» | `trackly-app` services | транспорты (HTTP/Tauri) | сервис общий для обоих транспортов; адаптеры не меняются |
| Миграция | `migrations/` | — | `embed_migrations!` + `build.rs` |
| Обработка 404 в чате заявки | `ui` | — | D-05 |

## Standard Stack

Без изменений: rusqlite 0.38 (bundled), refinery 0.9, axum, существующие харнессы. [VERIFIED: память проекта о Cargo.toml; `build.rs`, `migrations.rs` прочитаны]

**Installation:** не требуется.

## Package Legitimacy Audit

Фаза не устанавливает пакетов. Removed: none. Flagged: none.

## Инвентаризация: строковые ветвления по виду беседы

Продакшен-код: 23 места (цифра «~52» включает тесты; `'room'` в `places`/`group_place.rs` — это тип помещения, не беседа). [VERIFIED: grep по `crates/`]

| Файл:строка | Код | Операция | Что делать |
|---|---|---|---|
| `trackly-app/src/services/im_service.rs:407` | `match (kind, peer) ("dialog", ..)` | `peer_last_read_seq` | match: Dialog → peer; прочие → None |
| `:410` | `== "room" && !left` | `member_names` в списке | match: только Room |
| `:516` | `== "dialog"` | `read_only_reason` | match; для Request `read_only = !can_write` |
| `:612` | `== "dialog"` | peer в `conversation_dto_on` | match |
| `:778` | `== "dialog"` | `can_write_on` | переезжает в вычислитель |
| `:1487` | `!= "dialog" && role != creator && !admin` | **закреп сообщения** — сейчас любой не-диалог считается комнатой | match: Dialog — оба; Room — Автор/админ; Request/Announcement — отказ |
| `:1988` | `== "dialog"` / else | «сведения о сообщении» | match; Request → пустые readers/unread |
| `:2133` | `Some(c) if c.kind == "dialog"` | заголовок в поиске | match |
| `:2537` | `== "dialog"` | получатели `mark_read` | match |
| `:2579` | `== "dialog"` | peer в `list` | match |
| `:2775` | `&& kind == "dialog"` | sync без новых сообщений | match |
| `:2807` | `== "dialog"` | peer в `sync` | match |
| `services/attachment_service.rs:213` | `== "dialog"` | право загрузки в черновик | заменить на `can_write` вычислителя |
| `trackly-infra/src/repos/im_ops.rs:145` | `!= "room"` | `require_author_on` (участники, Автор) | match |
| `:213`, `:273` | литералы `"room"`, `"dialog"` | создание | enum |
| `:408` | `!= "room" \|\| archived` | автоархив | match |
| `:467` | `!= "room"` | выход | match (сейчас сообщение «Из диалога выйти нельзя») |
| `:488` | `!= "room"` | `room_row_on`: Автор/архив админом | match: Dialog → Validation (как сейчас); Request/Announcement → NotFound |
| `:691` | `!= "dialog"` | каскад отключения | match |
| `repos/im_sqlite.rs:539` | SQL `c.kind = 'room'` | комнаты пользователя | оставить |
| `repos/im_sqlite.rs:2065` | SQL `c.kind = 'room'` | модерация: список комнат | оставить |
| `repos/im_moderation_sqlite.rs:270` | `== "dialog"` / else title | заголовки в журнале | match |

Тесты: `tests/im_support/mod.rs:215` (match по строке) — добавить хелпер для `request`/`announcement`.

**Как заставить компилятор помочь:** сменить тип `ImConversationRow.kind` и `ModConversationRow.kind` с `String` на `ConversationKind` (FromSql с ошибкой на неизвестное значение). Все места из таблицы перестанут компилироваться. DTO остаются `String` (`as_str()`), wire-контракт и `bindings.ts` не меняются. Чтобы `==`/`matches!` не обходили D-09: не выводить `PartialEq` для enum (тогда `==` не соберётся; `matches!`, `if let`, `_ =>` ловит только позиционный гейт по исходникам) или держать все решения в методах политики на enum с exhaustive match.

### SQL-пути, которые компилятор НЕ увидит (без фильтра по виду)

| Функция | Что читает | Действие |
|---|---|---|
| `conversations_of_user_on` (im_sqlite) | `list`, `sync`, `dialog_effects_of_user_on` | добавить `c.kind IN ('dialog','room')` |
| `search_indexed_on`, `search_left_changed_on` | глобальный поиск | JOIN `im_conversations` + тот же фильтр |
| `reactions_unread_list_on` (im_ops) | непрочитанные реакции | тот же фильтр |
| `MOD_CONV_FILTER` / `conversations_all_on`, `conversation_mod_row_on` | расследование | фильтр по политике `is_moderated` |
| `deleted_list_on` (im_ops) | список удалённых | тот же фильтр |
| `member_names_on`, `member_list_on`, `message_readers_on`, `message_unread_on`, `active_member_ids_on` | состав | вызывать только для Dialog/Room |
| `advance_read_on`, `mute_set_on`, `mention_unread_record_on` | пишут/читают `im_members` | для Request — новая таблица состояния |

## Инвентаризация: пути по id беседы

### Транспорты
- `im_*` — **только HTTP** (`/api/v1/im_*`, `http/im.rs`); Tauri-команд нет (в `http_route_parity.rs` они в таблице «маршрут без команды»). [VERIFIED]
- `chat_*`, `chatmod_*`, `attachments_*` — HTTP и Tauri (`tauri_cmds/`), файлы на десктопе через URI `trackly-att` (`attachments_protocol.rs`).

Значит «оба транспорта» D-04 проверяется для `chat_*`, `attachments_*`/`trackly-att`, `chatmod_*`; для `im_*` — только HTTP.

### Текущие ответы и что должно получиться

Тело ошибки: `{code, message, details}`; для NotFound `message = "<entity> <id> not found"`, `details = {entity, id}`. Неотличимость требует **того же `entity` и того же `id`**, что отдаёт путь для несуществующего id. [VERIFIED: `trackly-core/src/error.rs`, `error_axum.rs`]

| Путь | Нет беседы | Не участник сейчас | Для request/announcement постороннему |
|---|---|---|---|
| history, members_list, pin, draft_put, send, edit, delete, react, reactions_seen, mentions_seen, mute, hide, mark_read, message_pin | 404 `im_conversation` | 404 `im_conversation` (уже совпадает) | то же |
| members_add, member_remove, leave, transfer_author | 404 `conversation` | 404 `conversation` | то же |
| message_info | 404 `im_message` | 404 `im_message` | то же |
| forward: источник | 404 `im_message` | 404 `im_message` | то же; цель → строка результата «Беседа не найдена» |
| sync, search, list, draft_list, reactions_unread | пусто | пусто | пусто |
| attachments `ImDraft` (list/upload) | 404 `conversation` | **403** | обязан быть 404 `conversation` |
| attachments `ImMessage` (list/history) | 404 `message` | **403** | обязан быть 404 `message` |
| `/attachments/{id}/file\|thumb`, delete по id вложения | 404 `attachment` | **403** | обязан быть 404 **`attachment`** с id вложения (не `message` с id родителя) |

Для dialog/room поведение вложений (403) не менять (критерий 3). 404 вводить только для новых видов. Проверить и `open_for_read_or_moderation`: он уходит в `open_for_moderation` при `Forbidden|NotFound` для Admin в режиме расследования; `open_for_moderation` обязан отказывать для немодерируемых видов (иначе announcement открыт админу, нарушая D-07).

`require_active_caller_on` даёт 401 раньше поиска беседы — одинаково для существующей и нет, это не оракул. `caller.user_id == None` → 403 в `im_*` тоже не зависит от существования.

### Заявочный чат `chat_*` (403 → 404)

Все методы (`feed`, `mark_read`, `set_muted`, `send`, `discard_drafts`) идут через `ChatService::load_access`. Достаточно там заменить два `Err(Forbidden)` (посторонний и ghost без `user_id`) на `Err(NotFound { entity: "request", id: request_id })`. Ghost тоже менять: для него 403 против 404 сейчас раскрывает существование.

`authorize` → `Forbidden` для `ad_register` оставить: до него доходят только имеющие доступ к заявке (посторонний уже получил 404 в `load_access`), это не «посторонний» из D-04. Тест `chat_access_ad_register_has_no_chat` остаётся зелёным.

Тесты, ожидающие отказ постороннему (обновить на NotFound/404) [VERIFIED: grep]: `chat_access.rs` (~47-103), `chat_http.rs` (~161-181, ~371), `chat_mute.rs` (~90-110), `chat_unread.rs` (~231-250), `chat_send.rs` (~180-190; строки ~271/293 проверить по смыслу), `chat_drafts.rs` (~146), `role_endpoint_matrix.rs::chat_role_matrix_http`. `chat_thumbs.rs:150` — маршрут вложения заявки, не `chat_*`, остаётся 403 (см. Open Question 1).

Фронтенд (D-05):
- `ui/src/features/requests/chat/RequestChat.svelte:215-216` — `FORBIDDEN` → состояние «Нет доступа к переписке этой заявки.», всё прочее → «Не удалось загрузить» с кнопкой повтора. Добавить `NOT_FOUND` в первую ветку.
- `RequestChat.svelte:315-317`, `ChatComposer.svelte:129-130, 196` — признак forbidden дополнить `NOT_FOUND`.
- Глобальный тост даёт только хук `onForbidden` на 403 (`packages/transport/src/client.ts`), при 404 его не будет — это нормально.

## Architecture Patterns

### Поток

```
HTTP / Tauri / trackly-att
        v
сервис (im / attachment / moderation)      chat_service (chat_*)
        v                                         v
require_active_caller_on                   load_access (caller.role)
        v                                         |
access_on(conn, conv, user) ------.               |
  kind = match                    |               v
   Dialog|Room  -> im_members     |     core: request_can_access(role, user, author, participants)
   Request      -> requests + request_participants + users.role  (то же правило)
   Announcement -> None           |
        v
None -> NotFound(entity пути)     Some -> политика вида (op) -> выполнить
        v после коммита
recipients_on(conn, conv) -> ImHub.publish
```

### Паттерн 1: вычислитель

```rust
// trackly-infra/src/repos/im_access.rs
pub struct ConvAccess {
    pub conv: ImConversationRow,
    pub member: ImMemberRow,   // Dialog/Room: настоящая строка; Request: синтезированная
    pub can_write: bool,
}
pub fn access_on(conn: &Connection, conversation_id: i64, user_id: i64)
    -> Result<Option<ConvAccess>, AppError>;
pub fn recipients_on(conn: &Connection, conversation_id: i64)
    -> Result<Vec<i64>, AppError>;
```

- `None` = «как нет»; сервис сам подставляет свой `entity`: `.ok_or(AppError::NotFound{..})`.
- Dialog/Room: `Some` ровно тогда, когда есть строка `im_members` (включая вышедшего) — поведение байт-в-байт прежнее; роль не даёт доступа.
- Request: заявка существует и не удалена; `request_type_has_chat`; пользователь активен и не удалён; правило D-01 по `users.role` из БД (D-02: не из сессии; тот же источник нужен для получателей). `member = { role: "member", left_*: None, visible_from_seq: 0, last_read_seq/muted: из таблицы состояния или 0 }`. `can_write = can_post_status(status)`.
- Announcement: всегда `None`, даже при наличии строки `im_members` (D-07).
- `recipients_on`: Dialog/Room → `active_member_ids_on`; Request → активные admin/manager ∪ автор ∪ участники; Announcement → пусто.

### Паттерн 2: одно правило для `chat_*` и вычислителя

Чистую функцию `request_chat_can_access(role, user_id, requested_by, participants) -> bool` положить в `trackly-core/src/domain/chat.rs`; `chat_service::load_access` и `access_on` вызывают её. `chat_service` продолжает брать `caller.role` (поведение не меняется).

### Паттерн 3: личное состояние — отдельная таблица (рекомендация по Discretion)

```sql
CREATE TABLE im_reader_state (
  conversation_id  INTEGER NOT NULL,
  user_id          INTEGER NOT NULL,
  last_read_seq    INTEGER NOT NULL DEFAULT 0,
  last_read_at_utc INTEGER NULL,
  muted            INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (conversation_id, user_id)
);
```

Почему не ленивая строка `im_members`: все JOIN-ы из таблицы выше по умолчанию показали бы такую строку (fail-open), а `role`/`joined_at_utc` пришлось бы выдумывать. С отдельной таблицей забытый путь не видит ничего (fail-closed). `chat_reads`/`chat_mutes` использовать нельзя: ключ у них `request_id`, их перенесёт Фаза 56. Таблицу создать в той же V075; в 55 её используют `mark_read` и `mute` для Request. `im_read_advances` писать как обычно (пригодится RCH-05).

Другие личные данные уже отдельные (`im_drafts`, `im_pins`) и по `(user, conversation)` — черновики работают с вычислителем без изменений.

### Паттерн 4: таблица «вид × операция» (ожидания матричного теста для Фазы 55)

«имеет доступ» ниже — участник для Dialog/Room, правило D-01 для Request. Постороннему всегда NotFound/пусто.

| Операция | Dialog | Room | Request | Announcement |
|---|---|---|---|---|
| history, message_info | да | да | да | NotFound |
| send/edit/delete своё/react | can_post_in | can_post_in | статус открыт, иначе 403 | NotFound |
| черновик и файлы черновика | да | да | да при can_write | NotFound |
| mark_read, mute | да | да | да (`im_reader_state`) | NotFound |
| участники: add/remove/leave/author/list | отказ как сейчас | как сейчас | отказ (не комната) | NotFound |
| архив / Автор (админ) | Validation | да | NotFound | NotFound |
| закреп сообщения | да | Автор/админ | отказ | NotFound |
| личный pin, hide | да | да | отказ | NotFound |
| пересылка из / в | да/да | да/да | отказ (403) | NotFound |
| @упоминания, @все | как сейчас | как сейчас | отказ (Фаза 56, RCH-01) | NotFound |
| list, sync, глобальный поиск | да | да | нет | нет |
| модерация/расследование | да | да | нет (Фаза 56, RCH-06) | нет |

Ячейки Request «отказ/нет» для закрепа, пересылки, списка, поиска, модерации — предложение в духе D-06 (каркас); см. Assumptions A1.

Порядок всегда: сначала доступ (NotFound), потом политика вида (Validation/Forbidden). Иначе отказ по виду раскроет существование. Особо: `members_list` для имеющего доступ к Request сейчас дошёл бы до пустого списка — нужен явный отказ; `im_ops::require_author_on`, `leave_on` должны сначала звать `access_on`, а не `member_row_on`.

### Паттерн 5: миграция V075

```sql
CREATE TABLE im_conversations_new (
  id                  INTEGER PRIMARY KEY AUTOINCREMENT,
  kind                TEXT    NOT NULL CHECK (kind IN ('dialog','room','request','announcement')),
  title               TEXT    NULL,
  dialog_key          TEXT    NULL UNIQUE,
  created_by_user_id  INTEGER NOT NULL,
  created_at_utc      INTEGER NOT NULL,
  last_seq            INTEGER NOT NULL DEFAULT 0,
  archived_at_utc     INTEGER NULL,
  pinned_message_id   INTEGER NULL,
  pinned_by_user_id   INTEGER NULL,
  pinned_at_utc       INTEGER NULL,
  request_id          INTEGER NULL,
  CHECK ((kind = 'request') = (request_id IS NOT NULL))
);
INSERT INTO im_conversations_new
  (id, kind, title, dialog_key, created_by_user_id, created_at_utc, last_seq,
   archived_at_utc, pinned_message_id, pinned_by_user_id, pinned_at_utc)
SELECT id, kind, title, dialog_key, created_by_user_id, created_at_utc, last_seq,
   archived_at_utc, pinned_message_id, pinned_by_user_id, pinned_at_utc
  FROM im_conversations;
-- не переиспользовать id
DELETE FROM sqlite_sequence WHERE name = 'im_conversations_new';
INSERT INTO sqlite_sequence (name, seq)
  SELECT 'im_conversations_new', seq FROM sqlite_sequence WHERE name = 'im_conversations';
DROP TABLE im_conversations;
ALTER TABLE im_conversations_new RENAME TO im_conversations;
CREATE UNIQUE INDEX uq_im_conversations_request
  ON im_conversations (request_id) WHERE request_id IS NOT NULL;
-- + CREATE TABLE im_reader_state (...)
PRAGMA user_version = 75;
```

Проверено в scratch-прогоне: после удаления беседы с максимальным id следующий id не переиспользуется. [VERIFIED: python sqlite3 3.55.0]

Факты о схеме: `REFERENCES im_*` нет нигде; триггеров, view, FTS, завязанных на `im_conversations`, нет (FTS `im_messages_fts` — по `im_messages`); ALTER-ы — только V063 и V067; явных индексов на таблице нет; `uq_im_members_one_creator` на `im_members` и не затрагивается. Раннер и так выключает FK вне транзакции и сверяет `foreign_key_check`. [VERIFIED: grep `migrations/`, `migrations.rs`]

`request_id` без внешнего ключа (как весь `im_*`; заявки удаляются мягко).

Создание: оставить `create_conversation_on` для dialog/room и добавить функцию для request-беседы (с `request_id`) — её используют тесты 55 и Фаза 56.

### Anti-Patterns
- Материализовать участников заявки в `im_members`.
- `_ =>` или `else`-ветка «значит комната».
- Отдельный SQL получателей мимо `recipients_on`.
- `Forbidden` из пути, где посторонний и «нет такой» должны совпадать.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead |
|---------|-------------|-------------|
| Участники заявки | новый запрос | `SqliteRepairRepository::participant_user_ids` |
| Правила статуса/типа | копии списков | `can_post_status`, `request_type_has_chat` |
| Проверка активности | свой SELECT | `im_ops::require_active_caller_on` |
| Окно видимости | новая логика | `member_window` от синтезированной строки |
| HTTP-харнесс ролей | новый | `gt_env/gt_post` из `role_endpoint_matrix.rs`, `im_support` |

## Runtime State Inventory

| Category | Items Found | Action Required |
|----------|-------------|------------------|
| Stored data | Строки `im_conversations` (`dialog`, `room`), `sqlite_sequence`; `chat_messages/reads/mutes` не трогаются | миграция V075 (копия всех колонок) |
| Live service config | None — внешних сервисов фаза не касается | — |
| OS-registered state | None | — |
| Secrets/env vars | None | — |
| Build artifacts | `embed_migrations!` — `build.rs` уже делает `rerun-if-changed=../../migrations` | — |
| Старые клиенты | Link/SPA знают только `dialog`/`room` (`packages/chat` ветвится строками); новые виды им не отдаются (list/sync фильтруются) | код фронта чата не менять |

## Common Pitfalls

1. **Коммит прошёл, ответ 403.** Пост-коммитная сборка DTO в send/edit/delete/react/forward использует `member_row_on(..).ok_or(Forbidden)` и `build_dtos_on`. Все — на `access_on`. Тест: успешный send в request-беседу от автора без строки членства.
2. **`conversation_dto_on` требует строку участника** — нужен `mark_read` для Request.
3. **Пустые получатели.** `active_member_ids_on` для Request вернёт пусто, и тест «посторонний не получил сигнал» будет вакуумно зелёным. Всегда парный позитив: автор/менеджер сигнал получил.
4. **Инвариант «строка `im_members` не даёт доступа»** проверять пробой: подбросить постороннему строку членства в request- и announcement-беседу и прогнать всю матрицу (включая list/sync/search). Убедиться мутацией, что проба несущая.
5. **404 вложений с чужим `entity`** (`message`+id родителя вместо `attachment`+id вложения) — оракул существования.
6. **Позиционные гейты.** `im_caller_active_gate` требует `require_active_caller_on` первым действием в замыкании и имеет точный инвентарь функций; `im_changed_gate` инвентаризирует мутации `im_ops` и вызовы репозитория по файлам — новые записи в `im_reader_state` и новые функции надо зарегистрировать, а не обходить.
7. **`PRAGMA user_version = 75` — последняя строка** (урок V050). `PRAGMA foreign_keys=OFF` в файле миграции — no-op.
8. **`v058_creates_im_tables_with_columns`** (`trackly-infra/tests/im_migration.rs`) сверяет точный список колонок `im_conversations` — добавить `request_id`.
9. **Новые тестовые файлы** не запустятся без строки `#[path]` в `tests/suites/*.rs` (`autotests = false`).
10. **`spa_fallback`**: новых маршрутов фаза не требует; если появятся — проверять content-type.

## Code Examples

Проба неотличимости (структурно, а не заменой подстроки в тексте):

```rust
// один и тот же id: сначала в БД, где беседа есть (посторонний), потом после её удаления
let foreign = post(cookie_outsider, "im_history", json!({"conversationId": id})).await;
delete_conversation_row(&ctx, id).await;
let missing = post(cookie_outsider, "im_history", json!({"conversationId": id})).await;
assert_eq!(foreign, missing); // (StatusCode, serde_json::Value)
```

Сравнение при одинаковом id не требует нормализации тела.

## State of the Art

Не применимо: внутренний код, внешних API нет.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 [ASSUMED] | Для Request в Фазе 55 выключены закреп, пересылка, личный pin, упоминания, список/sync, глобальный поиск, модерация; включает их Фаза 56 по своим требованиям | Паттерн 4 | переделка ячеек матрицы в 56; в проде request-бесед в 55 нет |
| A2 [ASSUMED] | Реакции/правка/удаление в беседе закрытой заявки запрещены так же, как отправка | Паттерн 4 | расхождение с ожиданием RCH-04 («правятся по общим правилам») |
| A3 [CONFIRMED 2026-12-26, пользователь] | 404 постороннему только на путях чата (`chat_*`, `MessageDraft`, `im_*`); вложения самой заявки и `requests_get` сохраняют 403 | Open Questions 1 | нет: решение пользователя |

## Open Questions (RESOLVED)

1. **Вложения самой заявки (`ParentKind::Request` / `MessageDraft`), включая файлы сообщений старого чата, отдают постороннему 403.** — **RESOLVED** (A3, подтверждено пользователем в чате 2026-12-26): 404 постороннему действует только на путях чата (`chat_*`, вложения черновика чата `MessageDraft`, `im_*` через новый вычислитель). Собственные вложения заявки (включая файлы старого чата) и `requests_get` сохраняют 403. План 08.
2. **Нужны ли в 55 упоминания/список для Request** — **RESOLVED**: нет; A1 принято как допущение плана, подтверждается на UAT (план 10).

## Environment Availability

| Dependency | Available | Note |
|------------|-----------|------|
| cargo | да | при `exit 69` линковки: `DEVELOPER_DIR=/Library/Developer/CommandLineTools` |
| `timeout` | да (`/usr/bin/timeout`) | |
| pnpm + `ui/dist` | нужен для тестов `trackly-app` | |

Блокирующих отсутствий не выявлено.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | cargo test (suite-бинарники, `[[test]]` в `Cargo.toml`) |
| Env | `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1` |
| Quick run | `cargo test -p trackly-app --test app_server -- im_` |
| Full suite | `cargo test --workspace --no-fail-fast -- --test-threads=1` (часы; один раз на границе волны, в фоне; никогда не параллельно) |

### Phase Requirements → Test Map

| Крит. | Behavior | Команда | Файл |
|---|---|---|---|
| 1 | таблица истинности правила (роль × автор × участник × активность × тип × статус) | `cargo test -p trackly-core chat` | дополнить `domain/chat.rs` |
| 1 | смена роли, блокировка, добавление/снятие участника меняют доступ без правки состава; подброшенная строка `im_members` не даёт доступа | `cargo test -p trackly-infra --test infra_tests -- im_access` | новый `im_access.rs` (Wave 0) |
| 2 | «чужая» == «нет такой» на всех `im_*`, вложениях, файле/миниатюре; получатели без постороннего и с имеющими доступ | `cargo test -p trackly-app --test app_server -- im_conv_access` | новый `im_conv_access.rs` (Wave 0) |
| 2 | `chat_*` 404, HTTP и сервис (сервис = путь Tauri; плюс `build_chat_*`) | `cargo test -p trackly-app --test app_chat` и `--test app_auth -- chat_role_matrix_http` | существующие, обновить |
| 2 | вложения и `trackly-att` | `cargo test -p trackly-app --test app_attachments` | дополнить |
| 3 / D-09 | матрица вид × операция (все 4 вида × все операции паттерна 4) | `cargo test -p trackly-app --test app_server -- im_kind_matrix` | новый (Wave 0) |
| 3 | V075 на непустой БД: `run_up_to(74)`, посев всех `im_*` (архив, закреп, диалог, вышедший), прогон, построчная сверка, `sqlite_sequence`, `user_version` | `cargo test -p trackly-infra --test infra_tests -- im_kinds_migration` | новый (Wave 0) |
| 3 | прежнее поведение dialog/room | `cargo test -p trackly-app --test app_server -- im_` и `-- chatmod_` | существующие без правок ожиданий |
| D-09 | гейты: инвентарь сервисов, нет прямых `member_row_on` для авторизации в `trackly-app/src` | `cargo test -p trackly-app --test app_gates` | дополнить/новый |
| D-05 | UI | `pnpm --dir ui lint && pnpm --dir ui exec svelte-check && pnpm --dir ui build` | — |

Матрицу строить таблицей `[(Operation, [Expected; 4])]`, где виды перечисляются через exhaustive match — новый вид ломает компиляцию теста. Дополнительно сверять список операций с маршрутами `/api/v1/im_*` из `http/im.rs` (инвентарь от репозитория): новый маршрут без строки матрицы краснит тест.

### Sampling Rate
- После задачи: quick run или соответствующая цель выше.
- После волны: `app_server`, `app_chat`, `app_gates`, `app_attachments`, `infra_tests` по очереди; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --all -- --check`.
- Перед verify: полный прогон.

### Wave 0 Gaps
- [ ] `trackly-infra/tests/im_kinds_migration.rs`, `im_access.rs` + строки в `tests/suites/infra.rs`
- [ ] `trackly-app/tests/im_conv_access.rs`, `im_kind_matrix.rs` + строки в `tests/suites/server.rs`
- [ ] хелпер создания request-/announcement-бесед в `tests/im_support/mod.rs` (вымышленные ФИО)

## Security Domain

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | нет | существующие сессии |
| V3 Session Management | косвенно | `session_epoch` (V064), `require_active_caller_on` |
| V4 Access Control | да (основное) | один вычислитель, fail-closed, повтор внутри писателя |
| V5 Input Validation | да | `FromSql` enum, CHECK, параметризованный SQL |
| V6 Cryptography | нет | — |

| Pattern | STRIDE | Mitigation |
|---------|--------|-----------|
| IDOR по id беседы/вложения | Information disclosure | `access_on` на всех путях, 404 «как нет» |
| Оракул существования (403 vs 404, разный `entity`) | Information disclosure | сравнение ответов в тестах |
| Доступ по остаточной строке членства | Elevation | отдельная таблица состояния + фильтры по виду + проба |
| Отзыв между проверкой и записью | Tampering | `access_on` внутри замыкания писателя |
| Пересылка из беседы заявки наружу | Information disclosure | отказ по политике вида |

## Sources

### Primary (HIGH)
- Код репозитория: `migrations/V058, V063, V067, V074`; `trackly-infra/src/{db/migrations.rs, repos/im_sqlite.rs, im_ops.rs, im_moderation_sqlite.rs}`; `trackly-app/src/{services/{im,chat,attachment,im_moderation}_service.rs, attachments_protocol.rs, error_axum.rs}`; `trackly-core/src/{error.rs, domain/chat.rs}`; тесты и suites; `ui/.../requests/chat`, `packages/transport/src/client.ts`
- `.planning/research/ARCHITECTURE.md` (Модель данных, Паттерн 1), `PITFALLS.md` (Pitfall 1, 2)

## Metadata

**Confidence:** Standard stack HIGH (без изменений); Architecture HIGH (инвентаризация по коду; ячейки Request в матрице — MEDIUM, см. A1/A2); Pitfalls HIGH.

Номера строк даны на коммите `441de153`; тестовые номера строк приблизительные.

**Valid until:** до изменения `im_service`/миграций (ориентир 30 дней).
