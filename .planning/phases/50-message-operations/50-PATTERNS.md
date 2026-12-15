# Фаза 50: Операции над сообщениями - Карта паттернов

**Составлено:** 2026-12-15
**Файлов проанализировано:** 41 (новых и изменяемых)
**Аналоги найдены:** 41 / 41 (без аналога только `LkMenu`-облачко реакций и модалка мультивыбора пересылки, см. раздел «Без аналога»)

Все номера строк относятся к состоянию репозитория на 2026-12-15. Имена в примерах вымышленные.
Учесть решения D-30..D-32: D-30 переопределяет вопрос 1 исследования (удалённое после выхода вышедший видит как на `left_seq`, а не надгробием); D-31 - «время неизвестно» для бэкфилла; D-32 - плашка закрепа только при попадании закреплённого сообщения в окно участника.

## Классификация файлов

| Новый/изменяемый файл | Роль | Поток данных | Ближайший аналог | Качество |
|---|---|---|---|---|
| `migrations/V067__im_message_ops.sql` | migration | CRUD (аддитивно) | `migrations/V066__im_emoji_recent.sql`, `V063__im_rooms.sql` | точное |
| `crates/trackly-core/src/domain/im.rs` (+`ImSystemEvent::MessagePinned`, константы, права закрепа) | модель/домен | transform | он же (`ImSystemEvent`, `system_text`, `can_post_in`) | точное |
| `crates/trackly-core/src/domain/im_doc.rs` (+`remap_attachment_ids`) | утилита | transform | `relabel_mentions` в том же файле | точное |
| `crates/trackly-infra/src/db/pragmas.rs` (+`tr_fold`) | config | transform | `tr_norm` в `register_sql_functions` | точное |
| `crates/trackly-infra/src/repos/im_sqlite.rs` (MSG_COLS, `left_effective_on`, search, reactions) | repo | CRUD / request-response | он же (`snapshot_message_revision_on`, `left_effective_on`) | точное |
| `crates/trackly-infra/src/repos/im_ops.rs` (edit/delete/react/pin/forward `*_on`, `advance_read_on`) | repo-мутаторы | CRUD | он же (`advance_read_on`, `claim_draft_attachment_on`, `push_system_on`, `emoji_use_on`) | точное |
| `crates/trackly-app/src/services/im_service.rs` (7 методов, `to_dto`, `build_dtos_on`, `preview_last_on`) | service | CRUD + event-driven | он же (`send_request`, `pin`, `emoji_use`, `mark_read`) | точное |
| `crates/trackly-app/src/http/im.rs` (7 маршрутов) | route | request-response | он же (`handler_pin`, `handler_im_emoji_use`) | точное |
| `crates/trackly-app/src/dto/im.rs` (поля DTO, запросы/ответы) | model | request-response | он же (`ImMessageDto`, `ImReplyToDto`) | точное |
| `crates/trackly-app/src/services/attachment_service.rs` (`authorize_im`, ветка `ImMessage`) | service/guard | request-response | он же (ветка `ImDraft`) | роль |
| `docs/adr/0003-chat-model-fts-delivery.md` («Дополнения Фазы 50») | doc | - | раздел «Дополнения Фазы 48» (стр. 103) | точное |
| `crates/trackly-app/tests/im_edit.rs`, `im_delete.rs`, `im_react.rs`, `im_message_pin.rs`, `im_forward.rs`, `im_message_info.rs`, `im_search.rs`, `im_visibility.rs` | test | request-response | `im_reply.rs`, `im_emoji_recent.rs` | точное |
| `crates/trackly-app/tests/suites/server.rs` (подключение `#[path]`) | test-wiring | - | строки 26-45 того же файла | точное |
| `crates/trackly-app/tests/im_changed_gate.rs` (вердикты, правило FTS, `SET rev`) | test/gate | - | он же (`VERDICTS`, гейт D, мутации) | точное |
| `crates/trackly-app/tests/im_caller_active_gate.rs`, `im_http.rs`, `http_route_parity.rs`, `role_endpoint_matrix.rs`, `ui/scripts/fixtures/employee-allowed-commands.json` | test/gate | - | записи `im_emoji_use` в каждом | точное |
| `crates/trackly-infra/tests/im_message_ops.rs`, `im_search.rs`; расширение `im_history.rs`, `im_migration.rs` | test | CRUD | `im_history.rs` | точное |
| `packages/chat/src/types.ts` (`ImMessage`: `deleted`, `editedAtUtc`, `reactions`, `forwardedFrom`) | model | - | `ImMessage`, `ImReplyTo` (стр. 37-64) | точное |
| `packages/chat/src/policies/messageMenu.ts` (новый, чистая политика пунктов) | utility | transform | `policies/conversationMenu.ts` | точное |
| `packages/chat/src/components/MessageContextMenu.svelte` | component | event-driven | он же (каркас с одним пунктом) | точное |
| `packages/chat/src/components/MessageGroup.svelte` (кнопка «☺+», ✓/✓✓, «изменено», чипы реакций) | component | event-driven | он же (`.reply-btn`, `tick`) | точное |
| `packages/chat/src/components/ReplyQuote.svelte`, `ReplyBar.svelte`, `policies/replyPolicy.ts`, `policies/preview.ts` | component/utility | transform | `replyPolicy.ts` | точное |
| `packages/chat/src/components/Composer.svelte` + `editor/` (режим правки, ↑, Esc) | component | event-driven | `Composer.svelte`, `ReplyBar.svelte` (режим «ответа») | роль |
| `packages/chat/src/components/{ReactionPopover,MessageInfoModal,ForwardModal,PinnedBar}.svelte` (новые) | component | request-response | `NewChatModal.svelte`, `AddMembersModal.svelte`, `ReplyBar.svelte` | роль |
| `packages/chat/src/components/SidebarPanel.svelte`, `SearchBar.svelte` (секция «Сообщения») | component | request-response | они же (секции «Беседы»/«Люди») | точное |
| `packages/chat/src/policies/search.ts` (+ результаты сообщений, подсветка) | utility | transform | он же (`normalizeQuery`) | точное |
| `packages/chat/src/stores/messages.svelte.ts` (`jumpToMessage`, правка/удаление, дельта) | store | event-driven | он же | точное |
| `packages/chat/src/stores/emojiRecent.svelte.ts` (источник облачка) | store | CRUD | он же | точное |
| `packages/chat/src/components/SystemRow.svelte` (строка закрепа) | component | - | он же | точное |
| `ui/scripts/check-chat-{menu,reactions,edit,search,messages,doc-parity,render-safety,draft-files}.mjs` + `fixtures/chat-*` | gate | - | `check-chat-menu.mjs` + `fixtures/chat-menu/cases.json` | точное |

## Назначение паттернов

### `migrations/V067__im_message_ops.sql` (migration, аддитивная)

**Аналог:** `migrations/V066__im_emoji_recent.sql` (целиком) и `V063__im_rooms.sql` стр. 17-43.

**Шапка и последняя строка** (V066, целиком):
```sql
-- V066: часто используемые эмодзи по пользователю (Phase 49, D-18, RTE-07).
--
-- Только аддитивно, без FK (как im_pins/im_drafts). Метки времени - unix-секунды.

CREATE TABLE im_emoji_recent (
  user_id           INTEGER NOT NULL,
  emoji             TEXT    NOT NULL,
  uses              INTEGER NOT NULL DEFAULT 1,
  last_used_at_utc  INTEGER NOT NULL,
  PRIMARY KEY (user_id, emoji)
);

PRAGMA user_version = 66;
```
Правила: без FK, без DROP/перестроек (урок V042), `PRAGMA user_version = 67;` ПОСЛЕДНЕЙ строкой (урок V050). Схема таблиц - в RESEARCH §«Схема V067» (`im_reactions`, `im_read_advances`, `ALTER ... ADD COLUMN` для `im_conversations.pinned_*`, `im_messages.fwd_*`, `im_message_revisions.edited_at_utc`).

**D-31 (отличие от RESEARCH):** бэкфилл `im_read_advances` из `last_read_at_utc` НЕ выдумывает время. Либо вставлять строки с `at_utc = NULL` (колонка NULL-able), либо не вставлять и выводить «время неизвестно» там, где `last_read_seq >= s`, а строки нет. Выбрать один вариант и закрепить тестом `im_migration.rs`. Таблица ревизий в V063 (стр. 25-33) - образец для `ALTER ... ADD COLUMN edited_at_utc`.

**Сборка:** после правок в `migrations/` пересборку обеспечивает `build.rs` (память `embed_migrations_stale_build`); признак промаха - `user_version` на 1 меньше.

---

### `crates/trackly-infra/src/repos/im_sqlite.rs` (repo, CRUD)

**Аналог:** он же. Точки правки:

**MSG_COLS и строка** (стр. 62-100) - сюда добавляются `deleted` (`deleted_at_utc IS NOT NULL`), `edited_at_utc`, `fwd_author_user_id`, `fwd_author_name`:
```rust
pub struct ImMessageRow { pub id: i64, pub conversation_id: i64, pub seq: i64, pub rev: i64,
    pub kind: String, pub author_user_id: Option<i64>, pub client_msg_id: Option<String>,
    pub body_json: String, pub body_text: String, pub created_at_utc: i64, pub reply_to_id: Option<i64> }
const MSG_COLS: &str = "id, conversation_id, seq, rev, kind, author_user_id, client_msg_id, \
    body_json, body_text, created_at_utc, reply_to_id";
```
Индексы колонок в `map_msg` идут подряд (`r.get(0)?...`); новые колонки дописывать В КОНЕЦ и в `MSG_COLS`, и в `map_msg`. Строки НЕ фильтровать по удалению (клиенту нужно надгробие).

**Снимок ревизии** (стр. 633-649) - вызывать на КАЖДЫЙ бамп `rev` (правка, удаление, реакция, закреп); добавить `edited_at_utc` в INSERT-SELECT:
```rust
conn.execute(
    "INSERT OR REPLACE INTO im_message_revisions \
     (message_id, rev, body_json, body_text, deleted, snapshot_at_utc) \
     SELECT id, rev, body_json, body_text, deleted_at_utc IS NOT NULL, ?2 \
     FROM im_messages WHERE id = ?1",
    params![message_id, now],
)
```

**`left_effective_on`** (стр. 1052-1071) - заменить кодирование надгробия `{"v":1,"tombstone":true}` (стр. 1067) на явное `deleted` (WR-06). По D-30: удалённое ПОСЛЕ выхода (`row.rev > hi`, снимок на `hi` не `deleted`) отдаётся снимком; `deleted` снимка (`ImRevisionRow.deleted`, стр. 47) -> `deleted=true`. Ветка «снимка нет» остаётся надгробием, но уже полем:
```rust
if row.rev <= hi { return Ok(row); }
if let Some(rev) = self.revision_as_of_on(conn, row.id, hi)? {
    row.rev = rev.rev; row.body_json = rev.body_json; row.body_text = rev.body_text;
} else {
    row.rev = row.seq;
    row.body_json = r#"{"v":1,"tombstone":true}"#.to_string(); // -> заменить на deleted = true
    row.body_text = String::new();
}
```
Для строки с `deleted_at_utc` и `rev > hi` теперь `deleted` строки НЕ должен утекать вышедшему: после подстановки снимка перезаписывать `row.deleted = rev.deleted` (иначе нарушится D-30).

**Окно/`message_in_window_on`** (стр. 768-784): НЕ менять (нужен и цитатам); для ответа на удалённое и для выдачи файла добавлять отдельное условие `deleted_at_utc IS NULL` (RESEARCH, точки 5 и 10).

**FTS-запись при вставке** (стр. 742-748) - образец для `fts_update_on` / `fts_delete_on`:
```rust
if n.kind == "text" {
    conn.execute(
        "INSERT INTO im_messages_fts(rowid, body_norm) VALUES (?1, ?2)",
        params![id, trackly_core::domain::im::norm_fts(n.body_text)],
    ).map_err(map_rusqlite)?;
}
```

**Новое:** `search_messages_on` (FTS5 MATCH-фраза + JOIN `im_members`, скелет в RESEARCH §«Поиск с членством»), `reactions_of_messages_on`, `read_times_on`. Паттерн запроса «карта по набору id» - `attachments_of_messages_on` (im_ops.rs стр. 652-678, плейсхолдеры `vec!["?"; n].join(",")` + `params_from_iter`).

---

### `crates/trackly-infra/src/repos/im_ops.rs` (repo-мутаторы, CRUD)

**Аналог:** он же.

**Порядок записи в мутаторе** - см. `push_system_on` (стр. 74-109): `bump_last_seq_on` -> `insert_message_on(rev: seq)`. Для закрепа строка `message_pinned` создаётся через него же; открепление - только `bump_last_seq_on` без строки.

**`advance_read_on`** (стр. 533-575) - сюда дописывается INSERT в `im_read_advances` при `after > before` (значение `after`, `now`); вышедшие не двигаются, потому что UPDATE фильтрует `left_at_utc IS NULL` (это и даёт D-25 «успели прочитать до выхода»):
```rust
let after: i64 = conn.query_row(
    "SELECT last_read_seq FROM im_members WHERE conversation_id = ?1 AND user_id = ?2",
    params![conv, user], |r| r.get(0)).map_err(map_rusqlite)?;
Ok(after > before)   // перед этим return - INSERT INTO im_read_advances
```

**Привязка файла (правка)** - `claim_draft_attachment_on` (стр. 604-620), один UPDATE с полным набором условий, `false` = недоступно:
```rust
"UPDATE attachments SET parent_kind = 'im_message', parent_id = ?1 \
 WHERE id = ?2 AND parent_kind = 'im_draft' AND parent_id = ?3 \
   AND uploaded_by_user_id = ?4 AND deleted_at_utc IS NULL"
```

**Эмодзи:** `emoji_use_on` (стр. 768) вызывать внутри `react_on` в той же транзакции (D-12).

**Эшелон 2:** первой строкой в каждом новом `*_on`/методе сервиса - `im_ops::require_active_caller_on(&tx, user_id)?` (стр. 55-70).

---

### `crates/trackly-app/src/services/im_service.rs` (service, CRUD + event-driven)

**Аналог:** `send_request` (стр. 466-731) для `im_edit`/`im_forward`; `pin` (стр. 992-1027) и `emoji_use` (стр. 1047-1081) для компактных мутаторов; `mark_read` (стр. 1341-1397) для «мутатор + публикация после коммита».

**Скелет мутатора** (`pin`, стр. 998-1026):
```rust
let Some(user_id) = caller.user_id else { return Err(AppError::Forbidden); };
let repo = self.repo.clone();
let now = self.clock.unix_seconds();
self.writer.execute(move |conn| {
    let tx = conn.transaction().map_err(map_rusqlite)?;
    im_ops::require_active_caller_on(&tx, user_id)?;
    repo.member_row_on(&tx, conversation_id, user_id)?
        .ok_or(AppError::NotFound { entity: "im_conversation", id: conversation_id })?;
    // ... решение и запись ...
    tx.commit().map_err(map_rusqlite)?;
    Ok(...)
}).await
```

**Проверка права записи (D-11)** - в `send_request` она встроена (стр. 541-565); ВЫНЕСТИ в общую `require_can_write_on(conn, conv, user)` ДО написания мутаторов (Wave 0), иначе условия разойдутся:
```rust
let is_dialog = conv.kind == "dialog";
let peer_active = if is_dialog {
    let self_active: bool = tx.query_row(
        "SELECT is_active = 1 AND deleted_at_utc IS NULL FROM users WHERE id = ?1",
        [user_id], |r| r.get(0)).map_err(map_rusqlite)?;
    self_active && repo.dialog_peer_on(&tx, conversation_id, user_id)?.is_none_or(|p| p.2)
} else { true };
if !can_post_in(member.left_at_utc, conv.archived_at_utc, is_dialog, peer_active) {
    return Err(AppError::Forbidden);
}
```

**Подготовка документа (общая для send и edit)** - стр. 479-508: CRLF -> LF, `strip_spoofing`, `normalize_text`, длина `IM_MAX_TEXT_CHARS`, `validate_doc`; затем в писателе проверка упоминаний (стр. 572-591, «@все» только `creator` или админ) и `relabel_mentions` (стр. 594-628). Вынести в общую функцию, edit использует её без дублирования (дрейф GWR-03/04). Для `im_forward` (D-22) путь упоминаний ПРОПУСКАЕТСЯ: `validate_doc` да, проверки `MentionKind::All`/«упомянут не участник» нет.

**Права закрепа (D-16)** - шаблон проверки роли в `send_request` стр. 575: `member.role != "creator" && !caller_is_admin`; для диалога разрешено обоим.

**Публикация сигнала - строго ПОСЛЕ `.await` писателя** (`send_request`, стр. 705-724; `publish_effect`, стр. 735-745):
```rust
hub.publish(&recipients, ImSignal::Changed { conversation_id, rev: row.rev });
```
Реакции, правка, удаление, закреп бампят `rev` и публикуют `Changed`. Информация/поиск - только чтение (`readers.acquire()` в `spawn_blocking`, как `emoji_recent_list` стр. 1030-1043).

**Слой видимости - единая точка `to_dto`** (стр. 63-92) и `build_dtos_on` (стр. 159-232). При `row.deleted`: `body_json` = пустая обёртка `{"v":1,"doc":{"type":"doc","content":[]}}`, `body_text = ""`, `attachments = []`, `reactions = []`, поле `deleted = true`. Цитата (стр. 199-221): добавить в `ImReplyToDto` поле `deleted`; для удалённого оригинала `available=false`, без автора и превью (`originals` фильтруется `in_window`, стр. 151-156 - добавить условие). Вложения: `attachments_map_on` (стр. 131-148) вызывать только для неудалённых id. Превью сайдбара - `preview_last_on` (стр. 335-358) и `ImLastMessageDto` (поле `deleted`, текст пуст). Сводка беседы - `build_conversation_dto` (стр. 288-330): сюда `pinnedMessage` с проверкой D-32 (закреплённое сообщение в окне участника, `message_in_window_on` + не удалено).

**Идемпотентность пересылки** - ключ `(беседа, автор, clientMsgId)` как у `im_send` (`find_by_client_id_on`, стр. 530-534); цель без права - ошибка в элементе ответа через SAVEPOINT, остальные не откатываются.

**Реестр:** каждый новый метод с `writer.execute(` обязан попасть в `VERDICTS` гейта (см. ниже), иначе красный.

---

### `crates/trackly-app/src/http/im.rs` (route, request-response)

**Аналог:** `handler_pin` (стр. 140-147), `handler_im_emoji_use` (стр. 212-219), `handler_send` (стр. 25-32).

```rust
pub async fn handler_im_emoji_use(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImEmojiUseRequestDto>,
) -> Result<Json<ImEmojiRecentDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.emoji_use(&who, &p).await?))
}
```
Регистрация в `router()` (стр. 231-257): `.route("/api/v1/im_edit", post(handler_edit))` и т. д. Имена: `im_edit`, `im_delete`, `im_react`, `im_message_pin` (НЕ `im_pin` - это закреп беседы, стр. 244), `im_forward`, `im_message_info`, `im_search`. Расширить `use crate::dto::im::{...}` (стр. 13-21). Хендлеры тонкие: логика только в сервисе.

---

### `crates/trackly-app/src/dto/im.rs` (model, request-response)

**Аналог:** `ImMessageDto` (стр. 8-32), `ImReplyToDto` (стр. 38-44), `ImPinRequestDto` (стр. 195-200).

Образец нового поля с обратной совместимостью:
```rust
#[serde(default)]
pub reply_to: Option<ImReplyToDto>,
#[serde(default)]
pub attachments: Vec<ImMessageAttachmentDto>,
```
Добавить в `ImMessageDto`: `deleted: bool`, `edited_at_utc: Option<i64>`, `reactions: Vec<ImReactionDto>`, `forwarded_from: Option<ImForwardedFromDto>` (все `#[serde(default)]`); в `ImReplyToDto` и `ImLastMessageDto` - `deleted`. Запросы - `#[serde(rename_all = "camelCase")]`, derive как у соседей. Specta не нужна (Tauri-близнецов нет, стр. 1-2).

---

### `crates/trackly-core/src/domain/im.rs` (домен)

**Аналог:** он же.

**Системное событие** (стр. 161-199): добавить вариант `MessagePinned`, его `code()` (`"message_pinned"`) и ветку `system_text`:
```rust
ImSystemEvent::AuthorTransferred => format!("Роль Автора передана: {name}"),
// новое: ImSystemEvent::MessagePinned => format!("Закреплено сообщение: {name}"),
```
`name` - ФИО закрепившего (UI-SPEC §7.5). `push_system_on` резолвит имя по `target`, поэтому для закрепа `target = Some(закрепивший)`.

**Окно/права:** `member_window` (стр. 70-76), `can_post_in` (стр. 253-260), `norm_fts` (стр. 100-102), `fold_name` (стр. 105-107 - основа для `tr_fold`). Константы `REACTIONS_PER_USER_MAX = 3`, `FORWARD_MAX_TARGETS = 10`, `SEARCH_PAGE = 20` - рядом с существующими лимитами (`PINS_MAX`).

---

### `crates/trackly-core/src/domain/im_doc.rs` (`remap_attachment_ids`)

**Аналог:** `relabel_mentions` - функция «канонический JSON -> новый канонический JSON + `plain_text`» с замыканием-резолвером (вызов в `send_request` стр. 622: `relabel_mentions(&pre_body_json, &|id| names.get(&id).cloned())`). `remap_attachment_ids(json, &|old| map.get(&old).copied())` повторяет сигнатуру; после ремапа ОБЯЗАТЕЛЬНО `validate_doc`. Юнит-тесты - в том же файле.

---

### `crates/trackly-infra/src/db/pragmas.rs` (`tr_fold`)

**Аналог:** `tr_norm` в `register_sql_functions` (стр. 102-135):
```rust
conn.create_scalar_function("tr_norm", 1,
    FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
    |ctx| { let value: Option<String> = ctx.get(0)?; Ok(value.map(|s| s.trim().to_lowercase())) })
    .map_err(|e| AppError::Internal { source_chain: format!("register sql function ... failed: {e}") })?;
```
`tr_fold` = `fold_name` (нижний регистр + `ё->е`). Правило файла (стр. 95-100): функция живёт ТОЛЬКО в запросах, никаких индексов/триггеров/вью на ней.

---

### `crates/trackly-app/src/services/attachment_service.rs` (`authorize_im`, D-08)

**Аналог:** ветка `ParentKind::ImDraft` в `authorize_im` (стр. 182-230); соседняя ветка `ImMessage` использует `member_window` + `message_in_window_on`. Добавить отдельное условие «сообщение не удалено» (НЕ менять `message_in_window_on`). Образец проверки права записи при `Intent::Attach` (стр. 212-225) - тот же `can_post_in`. Для D-30: вышедший по прямому адресу получает файл только если сообщение не удалено на его `left_seq` (решить вместе с `left_effective_on`; по умолчанию - отказ для удалённого).

---

### Тесты сервера: `crates/trackly-app/tests/im_{edit,delete,react,message_pin,forward,message_info,search,visibility}.rs`

**Аналог:** `crates/trackly-app/tests/im_reply.rs` (стр. 1-60), `im_emoji_recent.rs` (стр. 1-60).

**Каркас** (`im_reply.rs`):
```rust
mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, seed_room, seed_user};

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let ivanov = seed_user(&ctx, "sa_ivanov", "Иванов И.И.", "employee").await;
    let petrov = seed_user(&ctx, "sa_petrov", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, ivanov, "Общая", &[petrov]).await;
    ...
}
macro_rules! timed { ($body:expr) => { tokio::time::timeout(Duration::from_secs(120), $body).await.expect("timeout") }; }
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
```
Ответ мутации проверять по JSON-телу, а не только статусу (`spa_fallback` маскирует отсутствующий маршрут 200+index.html). `im_visibility.rs`: после удаления сканировать ВСЕ JSON-ответы (history, sync, list, search, info, ответ цитаты) на текст-маркер. Подключение: строка `#[path = "../im_xxx.rs"] mod im_xxx;` в `tests/suites/server.rs` (стр. 26-45), иначе красен `suite_wiring`. Только вымышленные ФИО.

---

### `crates/trackly-app/tests/im_changed_gate.rs` (гейт)

**Аналог:** он же.

**Реестр вердиктов** (`VERDICTS`, стр. 28+): запись `("имя_функции_сервиса", публикует: bool, "причина")` для каждого нового метода: `edit`/`delete`/`react`/`message_pin`/`forward` - `true` (сигнал `Changed` после `.await`), `message_info`/`search` не содержат `writer.execute(` и вердикта не требуют. Обновить счётчик `assert_eq!(VERDICTS.iter().filter(|(_, p, _)| *p).count(), 10)` (стр. 661).

**Гейт D** (стр. 17-20, 504+, `CONTENT_COLUMNS`/`REVISION_EXEMPT`): сегодня краснит любой `UPDATE im_messages` по телу/удалению без снимка РАНЬШЕ. Расширить:
1. правило «любой `SET rev` вне `insert_message_on` лежит в функции со снимком РАНЬШЕ записи» (реакция и закреп бампят `rev`);
2. позиционное правило «снимок ДО записи; `fts_update_on`/`fts_delete_on` ПОСЛЕ записи тела» (D-07; счётный гейт слеп к порядку - память `counting_gate_blind_to_order`).
3. мутационные доказательства по образцу стр. 813-880: `CONTENT_FN_WITH_SNAPSHOT` (зелёный контроль), «без снимка», «снимок после», «DELETE без снимка». Якоря мутаций - только уникальные в исходнике (`replace(...,1)` по неуникальному снимает гейт у соседа - память `mutation_test_anchor_must_be_unique`).

**Реестры маршрутов (каждый из 7 маршрутов - запись в каждом):**
- `http_route_parity.rs` стр. 341-344: `Verdict { name: "im_emoji_use", reason: "только браузерный/Link-транспорт ... чат скрыт, команды Tauri нет; ..." }`
- `im_http.rs` стр. 236-270: список имён + `route_body` (`"im_emoji_use" => json!({ "emoji": "🙂" })`)
- `role_endpoint_matrix.rs` стр. ~6582: `("im_emoji_use", json!({ "emoji": "🙂" }))`
- `ui/scripts/fixtures/employee-allowed-commands.json` (список по алфавиту, стр. ~16)
- `im_caller_active_gate.rs` (инвентарь методов с `require_active_caller_on`)

---

### `packages/chat/src/policies/messageMenu.ts` (новый, utility, transform)

**Аналог:** `packages/chat/src/policies/conversationMenu.ts` (чистая политика + интерфейс пункта + `export function ...Items(ctx): MenuItem[]`):
```ts
export interface MenuItem {
  id: 'pin' | 'unpin' | 'members' | 'leave' | 'hide';
  label: string;
  danger?: boolean;
  separatorBefore?: boolean;
}
export function conversationMenuItems(conv: MenuConv): MenuItem[] { ... }
```
Здесь: `messageMenuItems({ isOwn, kind, deleted, pending, readOnly, canPin, pinned, hasText })` -> пункты в порядке UI-SPEC §7.9: Ответить, Переслать, Копировать текст, Закрепить/Открепить, Информация, Изменить, Удалить (danger, separatorBefore). Правила: удалённое/неотправленное/системное - пустой список (меню нет); `readOnly` (D-11) - только «Копировать текст», «Переслать», «Информация»; `canPin` - Автор комнаты/админ/любой в диалоге (D-16). Исходное условие «меню не у системных и неотправленных» - `replyPolicy.canReply` (стр. 23-27, `kind !== 'system' && kind !== 'deleted'`, `pending !== true`); `kind === 'deleted'` заменить/дополнить признаком `deleted` DTO.

---

### `packages/chat/src/components/MessageContextMenu.svelte` (component)

**Аналог:** он же (целиком, 38 строк). Каркас `LkMenu` с `items`, `onselect(id)`, `anchor={{ x, y }}`, `onclose`. Сегодня `const items = [{ id: 'reply', label: 'Ответить', icon: 'reply' as const }]` и `onselect` с ветками по `id`. Заменить на `$derived(messageMenuItems(...))` и расширить `onselect`; новые коллбэки пробрасывать через пропсы (как `onReply`). Облачко реакций над меню - единый блок (D-16 Фазы 46): композиция с `LkMenu`, см. «Без аналога».

---

### `packages/chat/src/components/MessageGroup.svelte` (component)

**Аналог:** он же. Кнопка при наведении (стр. 88-97) - образец для «☺+» (D-13):
```svelte
{#if replyable(m)}
  <button type="button" class="reply-btn" title="Ответить" aria-label="Ответить"
    onclick={() => reply(m)}><Icon name="reply" size={18} /></button>
{/if}
```
CSS (стр. ~160-190): `.msg:hover .reply-btn` показывает кнопку, позиция сдвинута левее колонки времени (G-8). «☺+» ставить рядом, с тем же правилом hover. Галочки (стр. 118-125): `{#if tick === 'sent'}... {:else if tick === 'read'}` уже есть (✓/✓✓ через `peerLastReadSeq`); для удалённого и чужих сообщений метку не рисовать. Пометка «изменено» - рядом с `<time>` по `editedAtUtc`. Для `deleted` - ветка «Сообщение удалено» вместо `DocView`/`bodyText` (стр. 105-114); `DocView` без `innerHTML` (гейт `check-chat-render-safety`). Контекстное меню: `oncontextmenu={(e) => openAt(e, m)}` (стр. 86), `MessageContextMenu` монтируется внизу (стр. 134-136).

---

### `packages/chat/src/components/SidebarPanel.svelte` / `SearchBar.svelte` / `policies/search.ts` (поиск, MOP-08)

**Аналог:** `policies/search.ts` (стр. 1-50: `normalizeQuery`, `searchConversations`, `peopleForSearch`; секции «Беседы»/«Люди»), `SearchBar.svelte` (`bind:value`, `oninput`, `onclear`, Esc очищает). Добавить секцию «Сообщения» от 2 символов (UI-SPEC §6.2.3), запрос к `im_search` через `getChatHost().call(...)` с дебаунсом как у поиска людей (`stores/peopleSearch.svelte.ts` - прототип асинхронного серверного поиска). Подсветка совпадения - по `matchStart/matchLen` с сервера. Переход: `jumpToMessage` (messages.svelte.ts стр. 262-285) возвращает `false`, если `chatMessages.conversationId !== conversationId`, поэтому сначала открыть беседу, затем `jumpToMessage(conv, seq)`; подсветка 2 с - через существующий `requestFocus(seq)`.

---

### `packages/chat/src/stores/messages.svelte.ts` (store)

**Аналог:** он же. `jumpToMessage` (стр. 262-285), `syncOnce` (стр. 288+): дельта `im_sync` уже доставляет изменённые по `rev` сообщения - правка/удаление/реакции приходят как обновлённая строка с тем же `id`. Слить через существующий merge (`policies/merge.ts`). Клиентское состояние (RESEARCH точка 14): при `deleted=true` для сообщения в `ReplyBar`/режиме правки - сбросить. Перед реализацией прогрепать `lastSeq` в `packages/chat` (допущение A2: «дыры» seq из-за бампа реакциями).

---

### `packages/chat/src/components/Composer.svelte` + `editor/` (режим правки, D-03)

**Аналог:** `ReplyBar.svelte` + `stores/reply.svelte.ts` (режим «ответа»: состояние, строка над полем, сброс по Esc). Правка использует тот же редактор; самолётик -> галочка «Сохранить»; ↑ в пустом поле открывает правку последнего своего (обработчик клавиш - `policies/composerKeys.ts`). Чипы файлов правки вести ОТДЕЛЬНО от черновика беседы (`stores/draftFiles.svelte.ts`), при отмене удалять загруженные только для правки (подводный камень 9; гейт `check-chat-draft-files.mjs`).

---

### `ui/scripts/check-chat-*.mjs` + `fixtures/` (JS-гейты)

**Аналог:** `ui/scripts/check-chat-menu.mjs` (стр. 20-70): настоящая политика из `packages/chat/src/policies/*.ts` через `installHarness`, данные из `fixtures/chat-menu/cases.json`, коды проверок `[M1]`, ключ `--selftest` (мутации политики должны краснить гейт):
```js
import { gateMain, installHarness, PKGS, UI } from './_rune-harness.mjs';
async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const m = await import(pathToFileURL(POL).href);
  const fx = JSON.parse(fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-menu/cases.json'), 'utf8'));
  ...
}
```
Новые: `check-chat-reactions.mjs`, `check-chat-edit.mjs`; расширяются `check-chat-menu` (состав пунктов по состояниям), `check-chat-search`, `check-chat-messages` + `check-chat-doc-parity` (поля `deleted`, `editedAtUtc`, `reactions`, `forwardedFrom` в общей golden-фикстуре Rust/JS - память `js_rust_mirror_needs_fixture_gate`), `check-chat-render-safety` (рендер удалённого). Гейты входят в `pnpm lint`; `svelte-check`, `clippy`, `fmt` - отдельные команды. CI на Node 20: ленивый `import()` проверять через nvm 20.11.0.

---

## Общие паттерны

### Эшелон 2 вызывающего (CR-01)
**Источник:** `crates/trackly-infra/src/repos/im_ops.rs` стр. 55-70
**Применять к:** все 7 новых методов сервиса
```rust
pub fn require_active_caller_on(conn: &Connection, user_id: i64) -> Result<(), AppError> {
    let active: Option<bool> = conn.query_row(
        "SELECT is_active = 1 AND deleted_at_utc IS NULL FROM users WHERE id = ?1",
        [user_id], |r| r.get(0)).optional().map_err(map_rusqlite)?;
    if active == Some(true) { Ok(()) } else { Err(AppError::Unauthorized) }
}
```

### Членство и NotFound для нечлена
**Источник:** `im_service.rs` стр. 1007-1011 (`pin`)
**Применять к:** все мутаторы и `im_message_info`/`im_search`
```rust
repo.member_row_on(&tx, conversation_id, user_id)?
    .ok_or(AppError::NotFound { entity: "im_conversation", id: conversation_id })?;
```
Сообщение берётся по `id` и сверяется с беседой запроса (подмена `conversationId`).

### Единственный писатель и публикация после коммита
**Источник:** `im_service.rs` стр. 515-678 (замыкание писателя) и 705-724 (публикация); гейт `im_changed_gate.rs` проверяет позицию.
**Применять к:** `edit`, `delete`, `react`, `message_pin`, `forward`. Сигнал `ImSignal::Changed { conversation_id, rev }` после `.await`, никогда внутри замыкания; replay - без сигнала.

### Окно видимости
**Источник:** `member_window` (`domain/im.rs` стр. 70-76), `in_window` (`im_service.rs` стр. 150-156), `left_effective_on` (`im_sqlite.rs` стр. 1052-1071)
**Применять к:** история, sync, цитаты, плашка закрепа (D-32), «Информация», поиск (`m.rev <= left_seq` у вышедшего), пересылка (источник = эффективное для вызывающего содержимое).

### Слой видимости удалённого
**Источник:** `to_dto` (`im_service.rs` стр. 63-92) - единая точка; 14 точек инвентаря - RESEARCH §«Слой видимости». Тест-сканер маркера по всем JSON-ответам (`im_visibility.rs`).

### Ошибки валидации
**Источник:** `im_service.rs` стр. 51 (`validation(field, message)`), стр. 500-504 (код причины только в `tracing::debug!`, пользователю русский текст без содержимого сообщения)
**Применять к:** все новые отказы валидации.

### Приватность
Фикстуры и тесты - только вымышленные ФИО («Иванов И.И.», «Петров П.П.», «Сидоров С.С.»); перед коммитом грепнуть артефакты (память `generated_artifacts_privacy_trap`).

## Без аналога

| Файл | Роль | Поток | Причина |
|---|---|---|---|
| `packages/chat/src/components/ReactionPopover.svelte` (облачко над меню, 6 эмодзи + «+») | component | event-driven | Нет компонента, объединяющего блок с `LkMenu`; брать `LkMenu` как каркас позиционирования (перевороты у краёв, Esc, фокус), список - `stores/emojiRecent.svelte.ts` (стартовый набор 👍 ❤️ 😂 😮 😢 🙏 при пустом) и окно эмодзи Фазы 49. Облик по UI-SPEC §7.9. |
| `packages/chat/src/components/ForwardModal.svelte` (мультивыбор до 10) | component | request-response | Отклонение от UI-SPEC §7.11 (радио -> чекбоксы); образец структуры - `AddMembersModal.svelte` / `PeoplePicker.svelte` (список с выбором), показать пользователю на живой проверке. |
| `packages/chat/src/components/MessageInfoModal.svelte` (560px, секции «Прочитали/Ещё не прочитали/Реакции») | component | request-response | Образец модалки - `NewChatModal.svelte`; потолок строк (200 + `more`) - допущение A5. |
| `packages/chat/src/components/PinnedBar.svelte` (плашка закрепа) | component | event-driven | Нет плашки над лентой; облик UI-SPEC §7.8; данные из `pinnedMessage` сводки беседы. |
| FTS5-путь `im_search` (MATCH-фраза + `tr_fold` для < 3 символов) | repo | request-response | В репозитории поиска по сообщениям нет, только запись в `im_messages_fts`; брать скелет SQL из RESEARCH §8 и «Безопасный MATCH» (всегда фраза в кавычках, удвоение `"`). |

## Метаданные

**Область поиска аналогов:** `crates/trackly-{app,infra,core}/src`, `crates/trackly-app/tests`, `migrations`, `packages/chat/src`, `ui/scripts`, `docs/adr`
**Просмотрено файлов:** ~30 (чтение целиком или целевыми диапазонами)
**Дата извлечения паттернов:** 2026-12-15
