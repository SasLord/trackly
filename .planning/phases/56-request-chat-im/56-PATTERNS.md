# Phase 56: Чат заявок на модели чата - Pattern Map

**Mapped:** 2026-12-28
**Files analyzed:** 44 (строки таблиц ниже; группы однотипных файлов считаются одной строкой)
**Analogs found:** 44 / 44

Дополняет `56-RESEARCH.md`: там **что** менять и почему, здесь **форма**, которую копировать.
Номера строк - на коммите `b08b770c`; при расхождении искать по имени функции.

**Сокращения путей:** `APP` = `crates/trackly-app/src`, `APPT` = `crates/trackly-app/tests`,
`INFRA` = `crates/trackly-infra/src`, `INFRAT` = `crates/trackly-infra/tests`,
`CORE` = `crates/trackly-core/src`, `CHAT` = `packages/chat/src`, `REQ` = `ui/src/features/requests`.

## File Classification

### Backend

| New/Modified File | Role | Data Flow | Closest Analog | Match |
|---|---|---|---|---|
| `migrations/V080__request_chat_im.sql` (new) | migration | batch | `migrations/V079__erased_avatar_keys.sql` | exact |
| `INFRA/repos/request_chat_backfill.rs` (new) | utility (repo) | batch, transform | `APP/services/org_db_service.rs::migrate_from_org_json` (точка запуска); `im_ops.rs` (`*_on(&tx, …)`) | role-match |
| `INFRA/repos/request_chat.rs` (new) | model (repo) | CRUD | `INFRA/repos/chat_sqlite.rs` (`list_events_on`, `unread_summary_on`); `im_sqlite.rs::search_indexed_on` | exact |
| `INFRA/repos/{im_access,im_ops,im_sqlite,im_moderation_sqlite}.rs` (mod) | model (repo) | CRUD | сами файлы, ветки `Everyone` | exact |
| `INFRA/repos/{requests_sqlite,repairs_sqlite}.rs` (mod) | model (repo) | CRUD | сами функции смены статуса | exact |
| `CORE/domain/im.rs` (mod) | model | transform | предикаты `ConversationKind` там же | exact |
| `APP/services/request_chat_service.rs` (new) | service | request-response, pub-sub | `APP/services/im_service.rs`; `chat_service.rs` (события) | exact |
| `APP/services/{im_service,im_moderation_service}.rs` (mod) | service | request-response, pub-sub | `message_pin`, `mark_read`, `publish_effect`, `message_delete` | exact |
| `APP/services/repair_service.rs` (mod, `merge_into_open`) | service | batch | сам метод, шаг `move_messages_on` | exact |
| `APP/services/attachment_service.rs` (mod) | service | file-I/O | ветка `ParentKind::ImMessage` | exact |
| `APP/tauri_cmds/im.rs`, `tauri_cmds/request_chat.rs` (new) | controller | request-response | `APP/tauri_cmds/chat_moderation.rs` | exact |
| `APP/http/request_chat.rs` (new) | route | request-response | `APP/http/chat_moderation.rs` | exact |
| `APP/http/im.rs` (mod: перейти на `build_*`) | route | request-response | `APP/http/chat_moderation.rs` | exact |
| `APP/dto/request_chat.rs` (new), `dto/im.rs` (mod) | model | transform | `APP/dto/chat_moderation.rs` | exact |
| `APP/dto/printer.rs` (`WsEvent`, mod) | model | pub-sub | `ChatMessage`, `ChatReadChanged` там же | exact |
| `APP/context.rs` (mod) | config | batch | `migrate_from_org_json().await` | role-match |
| `APP/specta_export.rs`, `http/mod.rs`, `*/mod.rs` (mod) | config | - | строки `chatmod_*` | exact |

### Frontend

| New/Modified File | Role | Data Flow | Closest Analog | Match |
|---|---|---|---|---|
| `CHAT/components/Thread.svelte` (new) | component | event-driven | область `<section class="area">` в `ChatShell.svelte` | exact |
| `CHAT/threadSession.ts` (new) | service | event-driven | `ChatShell.svelte::select/closeSelected/onMount` | exact |
| `CHAT/components/StateBar.svelte` (new) | component | request-response | `PinnedBar.svelte` | exact |
| `CHAT/components/EventRow.svelte` (new) | component | transform | `SystemRow.svelte` | role-match |
| `CHAT/policies/threadEvents.ts` (new) | utility | transform | `policies/feed.ts` (`buildFeed`) | exact |
| `CHAT/stores/openContext.svelte.ts` (new) | store | event-driven | `stores/conversations.svelte.ts` | role-match |
| `CHAT/stores/{messages,readTracker,pins,mute}` (mod) | store | event-driven | сами файлы | exact |
| `CHAT/stores/realtime.svelte.ts` (mod: `injectFrame`) | store | pub-sub | `startChatRealtime` там же | exact |
| `CHAT/readObserver.ts` (mod: `data-audit-id`) | utility | event-driven | ветка `data-seq` там же | exact |
| `CHAT/policies/{kinds,pinPolicy,feed,infoPolicy}.ts` (mod) | utility | transform | `isEveryone` и сами политики | exact |
| `CHAT/editor/Editor.svelte` (mod: `peopleSource`) | component | request-response | `loadRoomMembers` там же | exact |
| `CHAT/stores/requestSearch.svelte.ts` (new) | store | request-response | `stores/messageSearch.svelte.ts` | exact |
| `CHAT/components/RequestSearchResults.svelte` (new), `SidebarPanel.svelte` (mod) | component | request-response | `MessageSearchResults.svelte` | exact |
| `packages/link-design/src/icons.ts` (mod) | config | - | строка `'user-add'` (:48) | exact |
| `scripts/lk-token-overrides.mjs` (mod) | config | - | `LK_TOKEN_ADDITIONS` (:32) | exact |
| `REQ/chat/RequestChat.svelte` (rewrite) | component | event-driven | `ui/src/features/chat/ChatScreen.svelte` | exact |
| `REQ/chat/{stateBar,requestChatFrames}.ts` (new) | utility | transform | `eventPresentation.ts`; `parseImFrame` | role-match |
| `REQ/chat/{unreadStore,chatNotifications}.svelte.ts` (mod) | store | pub-sub | сами файлы | exact |
| `packages/transport/src/ws.ts` (mod) | model | pub-sub | вариант `chat_message` (:75-84) | exact |
| `ui/src/features/link/moderation/RequestsModList.svelte` (new), `InvestigationTab` (mod) | component | CRUD | `ConversationsList.svelte` | exact |
| `packages/chatmod/src/{modApi,ForeignFeedBody,texts,…}` (mod) | service, component | request-response | сами файлы | exact |

### Tests, gates

| New/Modified File | Role | Data Flow | Closest Analog | Match |
|---|---|---|---|---|
| `INFRAT/request_chat_backfill.rs` (new) | test | batch | `INFRAT/im_everyone_migration.rs` | exact |
| `APPT/request_chat_{ops,reads,ws,drafts,media,search,migration_state}.rs` (new) | test | request-response | `APPT/im_message_pin.rs` + `im_support` + `chat_support` | exact |
| `APPT/chatmod_requests.rs` (new) | test | request-response | `APPT/chatmod_*.rs` + `chatmod_support` | exact |
| `APPT/{im_changed_gate,http_route_parity,tx_atomicity_gate,im_kind_matrix,role_endpoint_matrix}.rs` (mod) | test (gate) | - | сами файлы | exact |
| `ui/scripts/check-{thread-events,request-statebar}.mjs` (new) | test (gate) | - | `ui/scripts/check-chat-pin.mjs` | exact |
| тест на 20 000 сообщений с замером времени | test | batch | `APPT/chatmod_load.rs` | role-match |

## Pattern Assignments: backend

### `migrations/V080__request_chat_im.sql`

**Analog:** `migrations/V079__erased_avatar_keys.sql`

Шапка-комментарий «V0NN: что и зачем», затем DDL, последней строкой `PRAGMA user_version = 80;`.

- Последняя строка обязательна: без неё расходится проверка версии схемы.
- Пересборку крейта при новом `.sql` обеспечивает `crates/trackly-infra/build.rs`.
- Состав схемы - RESEARCH §2. Только `ALTER … ADD` и `CREATE`.

### `INFRA/repos/request_chat_backfill.rs` и точка запуска в `context.rs`

**Точка запуска** - `APP/context.rs`, сразу после `auth.ensure_system_admin().await?;` (:618). Ошибку переноса
не пробрасывать через `?` (D-26).

**Форма «разового шага, который не роняет запуск»** - `APP/services/org_db_service.rs:271-286`:
функция без `Result`, каждый отказ - `tracing::warn!` и `return`.

Отличие: здесь нужен итог (`перенесено` / `не перенесено`) для `RequestChatService`, поэтому
вызывающий код в `context.rs` - `match` из RESEARCH «Code Examples», уровень `error!`.

**Строительные блоки репозитория** (сигнатуры дословно):

```rust
// INFRA/repos/im_sqlite.rs:308 - единственный способ создать беседу заявки
pub fn create_request_conversation_on(&self, conn: &Connection, request_id: i64, created_by: i64, now: i64) -> Result<i64, AppError>

// INFRA/repos/im_sqlite.rs:1397 - вставка вместе со строкой FTS
pub fn insert_message_on(&self, conn: &Connection, n: &ImMessageNew<'_>) -> Result<i64, AppError>

// INFRA/repos/im_sqlite.rs:143
pub struct ImMessageNew<'a> {
    pub conversation_id: i64, pub seq: i64, pub rev: i64,
    pub kind: &'a str,                      // 'text'
    pub author_user_id: Option<i64>, pub client_msg_id: Option<&'a str>,
    pub body_json: &'a str, pub body_text: &'a str, pub created_at_utc: i64,
    pub fwd_author_user_id: Option<i64>, pub fwd_author_name: Option<&'a str>,
}
```

`create_request_conversation_on` - простой `INSERT` без `ON CONFLICT`: для повторного запуска
сначала `SELECT id … WHERE request_id = ?`. Новые колонки (`legacy_chat_id`,
`moved_from_request_id`) проще дописать отдельным `UPDATE` в модуле переноса, чем расширять
`ImMessageNew` и всех её создателей. Гейт `im_changed_gate`
это касается: файл переноса нужен в `REPO_CALLERS`, а не контентный `UPDATE im_messages` - в
`REVISION_EXEMPT` (одна функция, одно место).

**Нормализация текста** - тот же путь, что `prepare_doc` (`APP/services/im_service.rs:712-743`):

```rust
let unified = text.replace("\r\n", "\n").replace('\r', "\n");
let cleaned = trackly_core::domain::im_doc::strip_spoofing(&unified);
let body = normalize_text(&cleaned);
// … body_doc_json(&body) -> validate_doc(&raw_doc)
```

`prepare_doc` отвергает пустой текст и текст длиннее `IM_MAX_TEXT_CHARS` (20 000). В переносе пустой
текст идёт через `EMPTY_DOC_JSON`; превышение длины обязано иметь явное решение, а не общий отказ.

**Старый счётчик для инварианта 5** - скопировать SQL `INFRA/repos/chat_sqlite.rs:388-424`
(`unread_summary_on`) вместе с `BASELINE_SQL` и `MESSAGE_MARKER_FILTER` до удаления файла.

### `INFRA/repos/request_chat.rs`

**События** - перенести `INFRA/repos/chat_sqlite.rs:220-252`; форма любого списка репозитория:

`prepare(&sql)` -> `query_map(params![…], |r| Ok(Row { … }))` -> `collect::<Result<Vec<_>, _>>()`,
`.map_err(map_rusqlite)?` на каждом шаге.

Условия выборки не менять: `action NOT IN ('list','get')`, `NOT LIKE 'custom:attachment_%'`,
`{MESSAGE_MARKER_FILTER}`; порядок `created_at_utc ASC, id ASC`. Вложения - `list_attachment_audit_on` (:258).

**Непрочитанное** - каркас старого запроса, меняется только подзапрос сообщений (`im_*`) и курсор
событий (`im_reader_state.last_audit_id`). Видимость не-персонала -
`format!(" AND {}", request_visibility_clause("?1"))`, у персонала пустая строка.

**Поиск** - `INFRA/repos/im_sqlite.rs:1300-1391` (`search_indexed_on`): две ветки (FTS от 3 знаков,
`tr_fold … LIKE` для 2), возврат `(Vec<SearchHitRow>, bool /* scan_exhausted */)`, именованные
параметры `:me, :before, :phrase, :like, :scan, :limit`. Меняется только строка `visible`:
вместо `JOIN im_members` - `JOIN im_conversations c … AND c.kind = 'request' JOIN requests r …`.
`fts_phrase`, `escape_like`, `fold_name`, `norm_fts` - общие.

### `CORE/domain/im.rs` - политики вида

**Analog:** там же (:125-195). Каждый предикат - `match` без `_`, все пять видов перечислены.
`allows_forward_from`, `allows_forward_to`, `allows_mention_all` писать так же. `PartialEq` у вида не
выводится намеренно: сравнивать через `match`/`matches!`, не через `==`.

### `APP/services/request_chat_service.rs`, ветки в `im_service.rs`

**Поля и конструктор** - `ImService` (`im_service.rs:915-957`): `writer`, `readers`, `clock`, `repo`,
хаб `Option` + `#[must_use] with_*`. Для `WsEvent` - `with_ws_tx` из `chat_service.rs:164`:

```rust
pub fn with_ws_tx(mut self, ws_tx: Arc<tokio::sync::broadcast::Sender<WsEvent>>) -> Self
```

**Замыкание писателя (главный образец мутации)** - `im_service.rs:1747-1804` (`message_pin`):

```rust
let Some(user_id) = caller.user_id else { return Err(AppError::Forbidden); };
let repo = self.repo.clone();
let now = self.clock.unix_seconds();

let (changed, rev, pinned, recipients) = self
    .writer
    .execute(move |conn| {
        let tx = conn.transaction().map_err(map_rusqlite)?;
        im_ops::require_active_caller_on(&tx, user_id)?;           // 1. вызывающий жив
        let access = require_access_on(                            // 2. доступ -> NotFound
            &tx, conversation_id, user_id, "im_conversation", conversation_id)?;
        match access.conv.kind { /* 3. политика вида -> Forbidden */ }
        require_can_write(&access)?;                               // 4. право записи
        /* 5. операция im_ops::*_on(&tx, …) */
        let recipients = im_access::recipients_on(&tx, conversation_id)?;
        tx.commit().map_err(map_rusqlite)?;
        Ok((outcome.changed, rev, pinned, recipients))
    })
    .await?;
if changed { self.publish_effect(&ImEffect { conversation_id, rev, recipients }); } // 6. после .await
Ok(pinned)
```

Порядок 1-6 держит `im_changed_gate`. Для закрепа (D-14) в `match` ветка `Request` берёт роль
**из БД** в этой же транзакции (`active_role_on`), а не `caller.role`.

**Чтение** - `im_moderation_service.rs:1162-1170`:

```rust
tokio::task::spawn_blocking(move || {
    let conn = readers.acquire();
    im_ops::require_active_caller_on(&conn, user_id)?;
    let tx = conn.unchecked_transaction().map_err(map_rusqlite)?; // согласованный снимок
```

**Публикация.** Сейчас два независимых `publish_effect`: `im_service.rs:1982` и
`im_moderation_service.rs:602`, плюс прямые `hub.publish` (например `mark_read`, :3097-3109). Помощник
выбора канала должен заменить **все**; инвентарь брать поиском `hub.publish(` и `publish_effect(`.
Адресаты `WsEvent` (автор, участники) читать в той же транзакции и нести в `ImEffect`: так
`publish_*` остаётся без обращения к БД.

Отправка `WsEvent` - `chat_service.rs:634-650`: `let _ = tx.send(WsEvent::… { … });`, только после `Ok`
писателя; следом `AttachmentsChanged { parent_kind: "request", parent_id: request_id, … }`, если
менялись файлы.

### `APP/dto/printer.rs` - новые `WsEvent`

**Analog:** `ChatMessage`, `ChatReadChanged` (:438-463), `is_visible_to` (:540-615).

```rust
/// Read marker of a user changed (…). Visible only to the marker owner: even Admin …
#[serde(rename_all = "camelCase")]
ChatReadChanged {
    #[specta(type = i32)]
    user_id: i64,
},
```

Каждое `i64` - `#[specta(type = i32)]`, `Option<i64>` - `Option<i32>`, `Vec<i64>` - `Vec<i32>` и
`#[serde(default)]`. Видимость «персонал, автор, участники»:

```rust
matches!(identity.role, Role::Admin | Role::Manager)
    || (requested_by_user_id.is_some() && identity.user_id == *requested_by_user_id)
    || identity.user_id.is_some_and(|u| participant_user_ids.contains(&u))
```

Личное: `WsEvent::ChatReadChanged { user_id } => identity.user_id == Some(*user_id)`. Для
`RequestChatState` сначала проверяется `user_id = Some`, и только при `None` - широкое правило.
Тесты видимости лежат в том же файле (`mod tests`, :630+), по одному на роль и событие.
Десктоп получает событие без новой работы: `main.rs` и `desktop_event_visible` фильтруют тем же методом.
Ёмкость буфера - `context.rs:277`.

### `APP/tauri_cmds/{im,request_chat}.rs` + `APP/http/{im,request_chat}.rs` - пара «команда + маршрут»

**Analog:** `tauri_cmds/chat_moderation.rs`, `http/chat_moderation.rs`. На одну операцию четыре правки.

1. Общий хелпер (`tauri_cmds/chat_moderation.rs:38-46`):

```rust
pub async fn build_chatmod_mode_set(
    ctx: &AppCtx, caller: &Identity, key: ModKey, req: ModeSetRequestDto,
) -> Result<ModeStateDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.mode_set(caller, key, req.enabled).await
}
```

У `im_*` и `request_chat_*` строки `authorize` нет: доступ проверяет сервис в транзакции. `ModKey` не нужен.

2. Команда - **плоские аргументы**, образец `tauri_cmds/chat.rs::chat_set_muted`, а не `chatmod_*`
(причина ниже):

```rust
#[tauri::command]
#[specta::specta]
pub async fn chat_set_muted(
    state: tauri::State<'_, AppCtx>, request_id: i32, muted: bool,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_chat_set_muted(state.inner(), &caller, request_id as i64, muted).await
}
```

3. Маршрут (`http/chat_moderation.rs:37-47`, `router()` :249):

```rust
pub async fn handler_mode_set(
    State(ctx): State<AppCtx>, session: Session, Json(p): Json<ModeSetRequestDto>,
) -> Result<Json<ModeStateDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(chatmod_cmds::build_chatmod_mode_set(&ctx, &who, key, p).await?))
}
// router(): .route("/api/v1/chatmod_mode_set", post(handler_mode_set))
```

4. Регистрация: `specta_export.rs` внутри `collect_commands![…]` (:18), `http/mod.rs:270`
(`.merge(…::router())`), `mod` в обоих `mod.rs`.

**Ловушки формы:**
- **Не копировать аргумент `req: …Dto` у команды.** `apiCall` на десктопе зовёт `invoke(name, args)` без
  преобразований (`packages/transport/src/client.ts:52-59`), а пакет чата шлёт поля плоско:
  `call('im_message_pin', { conversationId, messageId })`. Команде с параметром `req` Tauri ответит,
  что ключа `req` нет. Поэтому аргументы `im_*` и `request_chat_*` плоские,
  а DTO собирается внутри команды.
  Необязательные поля - `Option<…>`. Нужна проверка, что имена аргументов команды совпадают с ключами
  клиента: тесты `build_*` такого расхождения не видят.
- **Похоже на действующую ошибку:** `modApi.ts` шлёт `chatmod_*` тоже плоско (`{ enabled }`,
  `{ ...req }`), а команды ждут `req`. По коду на десктопе из `chatmod_*` работает только
  `chatmod_mode_get`. Запуском не проверено. Проверить до работ по D-22..D-25.
- В `specta_export.rs` блок `chatmod_*` уже продублирован (:333-352 и :353-372). Новые команды добавлять
  один раз; дубль при случае убрать.
- После правок: `export_bindings` перегенерирует `ui/src/bindings.ts`.

### `APP/dto/request_chat.rs`, `dto/im.rs`

**Analog:** `APP/dto/chat_moderation.rs:39-52`

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModeStateDto {
    pub active: bool,
    #[serde(default)]
    #[specta(type = Option<i32>)]
    pub since_utc: Option<i64>,
```

Запросы - `#[serde(rename_all = "camelCase", deny_unknown_fields)]`, как `ModeSetRequestDto`.
Обновить шапку `dto/im.rs`: там сказано, что specta не нужна.

### `repair_service.rs::merge_into_open`

**Менять одно место:** `SqliteChatRepository.move_messages_on(&tx, request_id, target)?` (:1822), перед
циклом копирования вложений.
Стать должно: `if migrated { merge_request_conversations_on(&tx, …)? } else { move_messages_on(…)? }`
(D-33), флаг читается **в этой же транзакции**. Копирование обычных файлов остаётся. Сигналы - после
`.await`, рядом с существующими `RequestStatusChanged` и `AttachmentsChanged` в конце метода.

### Закрытие заявки: `requests_sqlite.rs`, `repairs_sqlite.rs`

Вставлять после успешного `UPDATE` (проверка `n == 0` / `affected == 0` уже пройдена) -
`repairs_sqlite.rs::set_request_status_in_tx`:

```rust
if n == 0 {
    return Self::lock_mismatch(tx, request_id, version);
}
// <- if !can_post_status(new_status) { request_chat::clear_drafts_on(tx, request_id)?; }
Ok(())
```

То же в `requests_sqlite.rs::transition` (`UPDATE requests SET status = ?1, resolution_notes = …`).
Условие - существующий `can_post_status`, а не свой список статусов.

### `attachment_service.rs` - файлы сообщений заявки (D-18, D-19)

**Analog:** ветка `ParentKind::ImMessage` (:293-333). Порядок сохранить: сообщение -> беседа ->
`access_on(..).ok_or_else(|| no_access(conv.kind, missing()))` -> **потом** `intent`. Ветвить по
`conv.kind` после доступа; для `Request` вернуть свои
`Perms { can_attach, can_delete_any, can_manage_deleted, readonly }`.

### `im_moderation_service.rs` - список заявок, события, стирание

- `chatmod_requests_list` = `conversations_list` (:1136-1190): `authorize` -> `user_id` ->
  `clamp(1, FOREIGN_PAGE_MAX)` -> `spawn_blocking` -> `require_active_caller_on` ->
  `registry.require_mode(&who, &key, Touch::No, now)?` -> запрос с `offset, limit` и `total`.
- Удаление и стирание с журналом - `message_delete` (:951-1001): `require_mode` и
  `repo.insert_on(&tx, &NewModLogEntry { … })` в **той же** транзакции, `publish_effect` после.
- SQL-фильтр - `MOD_CONV_FILTER` (`im_sqlite.rs:2520`, используется в :2175 и :2299). Для заявок -
  отдельная константа; участник ищется через `EXISTS` по `request_participants` в той же форме, что по `im_members`.
- Новое имя маршрута добавить в `CHATMOD_ROUTES` (`dto/chat_moderation.rs:10`, размер массива в типе).

## Pattern Assignments: frontend

### `CHAT/threadSession.ts` и `Thread.svelte`

**Analog:** `CHAT/components/ChatShell.svelte`. Переносится почти дословно `select` с токеном `sel`:

```ts
const mine = ++sel;
feedReady = false; draftReady = false;
stopTracking(); syncOpenId();
const ok = await openConversation(id);
if (mine !== sel || !alive) return;
if (ok) startTracking(id, chatMessages.readSeqAtOpen);
const reactionsLoad = ok ? loadForConversation(id) : null;
feedReady = true;
if (!ok) { openFailed = true; return; }
await awaitReconcile(RECONCILE_WAIT_MS);      // сверка неотправленного раньше черновика
if (mine !== sel || !alive) return;
await openDraft(id);
if (mine !== sel || !alive) return;
draftReady = true;
```

Закрытие - `closeSelected`: `stopTracking, resetReactions, closeDraft, closeConversation, syncOpenId`.
Старт фоновых частей и их снятие в обратном порядке - `onMount` там же (`startChatRealtime`,
`startChatPresence`, `startChatTyping`, `startChatDrafts`, `subscribeResync`, слушатели
`visibilitychange/focus/blur`). `startChatConversations` для
заявки не запускать.

**Черновики:** `openDraft` и `startChatDrafts` сами зовут `loadDrafts` -> `im_draft_list`
(`stores/drafts.svelte.ts:267-285, 524-529`). После исключения заявок из `im_draft_list` (RESEARCH §6)
черновик заявки туда не придёт, а Tauri-команды `im_draft_list` в списке RESEARCH §8 нет. Поэтому
серверный черновик из `request_chat_open` передавать в стор отдельным путём, который не ждёт
`loadDrafts` и не затирается его ответом; на сигнал `draft` перечитывать его же.

**Разметка** - `<section class="area">` (:330+), порядок частей и `{#key}` сохранить:

```svelte
{#if pinnedBarVisible(conversation)}<PinnedBar {conversation} />{/if}
<div class="feed">
  {#if feedReady}{#key conversation.id}<Feed {conversation} onretry={retryOpen} />{/key}
  {:else}<div class="wait"><LkSpinner size={24} /></div>{/if}
</div>
{#if conversation.readOnly}<ReadOnlyBar reason={conversation.readOnlyReason} />
{:else if draftReady}{#key conversation.id}<Composer conversationId={conversation.id} … />{/key}{/if}
```

**Props существующих частей, которые расширяются:**

| Компонент | Сейчас | Добавить |
|---|---|---|
| `Feed` (:42) | `conversation, onretry, oncompose` | `events`, подпись разделителя, пустое состояние |
| `Composer` (:59) | `conversationId, disabled, roomTitle, typingNames` | признак «можно упоминать», `peopleSource` |
| `MessageGroup` (:37) | `group, conv, writable, foreign, foreignHandlers, foreignDisabled` | признак «пересылка доступна» |
| `MessageInfoModal` (:26) | `conversations, foreign, foreignSource` | - (передать `[conversation]`) |
| `ForwardModal` (:25) | `conversations, onopenconv` | - |

Стиль объявления props в пакете - деструктуризация с типом в `$props()` и JSDoc на необязательных.

### `CHAT/components/StateBar.svelte`

**Analog:** `PinnedBar.svelte` целиком: `.bar` (`flex: none`, `--lk-surface`, нижняя граница) >
`<button class="body" aria-label onclick>` > `.ico` + `.text`; фокус -
`box-shadow: 0 0 0 2px var(--lk-focus)`. В отличие от `PinnedBar` данные приходят готовыми props
(пакет не знает о заявках), а без события полоса рисуется не кнопкой, а `<div>`.

### `CHAT/components/EventRow.svelte`

**Analog:** `SystemRow.svelte`: один `<div class="sys" title={fullDateTitle(…)} data-seq>`.
Вместо `data-seq` - `data-audit-id`: иначе `readObserver` примет id события за `seq` сообщения.
Тексты - только текстовыми узлами.

### `CHAT/policies/threadEvents.ts`

**Analog:** `CHAT/policies/feed.ts` - чистый TS, без рун и DOM, импорт типов через `import type`.
Дополнить объединение, не переписывая `buildFeed`:

```ts
export interface FeedSystem { type: 'system'; key: string; message: ImMessage; }
export type FeedItem = FeedDay | FeedNew | FeedGroup | FeedSystem;   // + FeedEvent { type: 'event'; key; … }
```

`Feed.svelte` перебирает `{#each feed as item (item.key)}`: ключ события - `evt:${auditId}`, уникальный
рядом с `grp:`/`day:`. События вложений с `auditId = null` требуют запасного уникального ключа.

**Уточнение к RESEARCH §3:** `ownTick` (`feed.ts:178`) сейчас возвращает `null` всему, кроме
`kind === 'dialog'`. Одного `peerLastReadSeq` в сводке мало: ветка вида нужна и здесь, вместе с `readByOther`.

### `CHAT/policies/kinds.ts`, `pinPolicy.ts`

`isRequest(kind)` - по образцу `isEveryone`. `canPinIn` для заявки: `readOnly` -> `false`, иначе
персонал. У `PinCtx` есть только `isAdmin`, признака Менеджера нет: нужен новый факт. Надёжнее -
вычисленный сервером флаг в сводке, чем роль из `ChatHost`.

### `CHAT/stores/openContext.svelte.ts`, правка сторов

Форма стора - `messageSearch.svelte.ts`: `export const x = $state({…})`, модульный `token`,
`registerUserScopedReset(clearAll)`. Замена записи в список - как `setPinned` в `pins.svelte.ts:15-21`:

```ts
const i = chatConversations.list.findIndex((c) => c.id === conversationId);
if (i < 0) return;                       // для заявки сейчас молча ничего не произойдёт
const next = chatConversations.list.slice();
next[i] = { ...next[i], pinnedMessage: pinned };
chatConversations.list = next;
```

Все такие `findIndex`/`find` по `chatConversations.list` перевести на `findConversation` / общий
`patchConversation`. `upsertConversation` (`conversations.svelte.ts:122-137`) при `i < 0` **добавляет**
беседу: ветка `request` должна стоять до поиска индекса.

### `CHAT/stores/realtime.svelte.ts` - `injectFrame`

Раздача та же, что в `startChatRealtime`: `for (const h of [...frameHandlers]) h(frame);`.
`requestChatFrames.ts` повторяет стиль `parseImFrame`: поле за полем, битое - `null`. Подписчик
`handleFrame` в `conversations.svelte.ts` первым условием отбрасывает кадры `origin: 'request'`.

### `CHAT/readObserver.ts`

Тот же `IntersectionObserver`; отдельная `Map` для событий и отдельный вызов трекера. Точки правки:
`observe`, `scan`, `querySelectorAll('[data-seq]')`, `removedNodes`.

### `CHAT/editor/Editor.svelte` - `peopleSource`

**Analog:** `loadRoomMembers` (:384-397). Сохранить токен `membersRequest`, перечитывание по
`im_changed` этой беседы и `subscribeResync`. Меняется только источник и условие `if (isRoom)`;
`canAll` для заявки всегда `false`.

`MentionList.svelte` лежит в `CHAT/editor/`, не в `components/`.

### Поиск: `requestSearch.svelte.ts`, `RequestSearchResults.svelte`

Копия `messageSearch.svelte.ts` с `im_search` -> `request_chat_search` и своей проверкой `isItem`
(`requestId`, `seq`, `snippet`, `matchStart`, `matchLen`): пауза 250 мс, `token`, `beforeId` = id
последнего, запрет «ещё» при `loading || timer !== null`. Компонент - копия `MessageSearchResults`:
`splitSnippet` в три текстовых узла, без `{@html}`.

- `empty` («Ничего не найдено») сейчас рисует сам `MessageSearchResults`; при двух секциях решение
  поднимается в `SidebarPanel` (:221-232).
- Монтировать секцию по явной возможности хоста (новое необязательное поле `ChatHost`), которую
  задаёт только браузерный Trackly. Link её не задаёт, пока не выйдет Фаза 57.

### `REQ/chat/RequestChat.svelte`

**Analog:** `ui/src/features/chat/ChatScreen.svelte` целиком (остров, тема, направление):

```svelte
let prefs = $state<LinkPrefs>(DEFAULT_PREFS);
async function loadPrefs() {
  const mine = ++seq;
  try {
    const res = await apiCall<unknown>('link_prefs_get', {});
    if (alive && mine === seq) prefs = normalizePrefs(res);
  } catch { /* остаётся направление по умолчанию */ }
}
<LkRoot dir={prefs.direction} theme={themeStore.resolved}> … </LkRoot>
```

`setPresenceSource(presenceOf)` тоже нужен. Точка вставки - `RequestDetail.svelte:905-908`
(`.chat-panel`), сигнатура `requestId, isAdmin` остаётся. Внутри острова - свои `ForwardModal`,
`MessageInfoModal`, `ChatToastHost`.

`chatHost.ts`: новые фоновые вызовы (`request_chat_events`, `request_chat_events_read`,
`request_chat_people`) добавить в `BACKGROUND`.

### `REQ/chat/stateBar.ts`, `eventPresentation.ts`

`eventPresentation.ts` - чистый TS без импортов, `switch` по коду после снятия `custom:`:

```ts
const code = action.startsWith('custom:') ? action.slice('custom:'.length) : action;
switch (code) { case 'complete': case 'repair_complete': return P('success', 'check', 'complete'); … }
```

Набор тонов и иконок меняется по UI-SPEC §2.2 (`work`, `close-circle`, `plus-circle`…). Новые иконки -
в `packages/link-design/src/icons.ts` рядом с `'user-add'`, контуры из UI-SPEC §2.5. `stateBar.ts`
импортирует эти же функции: второй таблицы «код -> тон» быть не должно.

### `unreadStore.svelte.ts`, `chatNotifications.svelte.ts`

Каркас остаётся: `token`, проверка формы ответа, `scheduleRefresh` 150 мс, `onWsResync`. Меняются:
- источник `chat.unreadSummary()` -> `request_chat_unread`; `case 'chat_message'` -> `request_chat_changed`,
  `chat_read_changed` -> `request_chat_state`;
- **обнуление счётчика открытой заявки** (`setActiveChat`, `delete map[activeChatRequestId]`, ранний
  `return` для активной) противоречит D-09 «прочитано, когда увидели»: убрать;
- тосты: каналы (`pushToast` + `showSystemNotification`, `toastByRequest`) прежние, решение -
  `decideNotify`, текст - UI-SPEC §9.2.

### Модерация UI

- `RequestsModList.svelte` - копия `ConversationsList.svelte`: `loadSeq` от гонок, `SEARCH_DELAY_MS`,
  `mergePage`, `modeGone(e)` перед показом ошибки, `focusRow(id)` для возврата фокуса.
- `InvestigationTab.svelte`: список остаётся смонтированным под экраном
  (`class:covered`, `inert={view !== 'list'}`). Два списка держать смонтированными так же: этим
  сохраняются поиск и прокрутка при переключении (UI-SPEC §10.1).
- `packages/chatmod/src/modApi.ts:235` - обёртка в одну строку; тип зеркалится рядом руками.
- `ForeignFeedBody.svelte`: `const items = $derived(buildFeed(st.items, { meId: 0, nowSec, kind }))` -
  сюда же подключается `threadEvents.ts`; `EventRow` и `StateBar` получают данные props и сторов не читают.
- `matchesKind`/`KIND_OPTIONS` (`investigationView.ts`) вид `request` не знают и не должны: у заявок свой список.

## Pattern Assignments: tests and gates

### `INFRAT/request_chat_backfill.rs`

**Analog:** `INFRAT/im_everyone_migration.rs:38-49, 86+`

```rust
fn open(dir: &TempDir) -> Connection {
    let conn = Connection::open(dir.path().join("everyone-mig.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    conn
}
fn open_at(dir: &TempDir, v: u32) -> Connection {
    let mut conn = open(dir);
    migrations::run_up_to(&mut conn, v).expect("migrate");
    conn
}
fn seed_75(conn: &Connection) { conn.execute_batch(&format!("INSERT INTO users … ")).unwrap(); }
```

Последовательность: `open_at(&dir, 79)` -> засев `chat_*` (состав - RESEARCH Pitfall 4) -> миграция до
80 -> `run_on(&tx, now)`. Там же есть `dump(conn)` / `dump_table`: сравнением дампов `chat_*` и `im_*`
доказывать «старое не изменилось», «повторный запуск ничего не меняет» и «после отката пусто».

### `APPT/request_chat_*.rs`

**Analog:** `APPT/im_message_pin.rs:1-80`: `struct World { ctx, _dir, ck_*, … }`, `async fn world()`,
макрос `timed!`, помощники `send_to`, `pin_in`. Подключение: `mod im_support; mod chat_support;`.

| Нужно | Взять |
|---|---|
| контекст, пользователь, cookie | `im_support::{build_ctx, seed_user, cookie, ident}` |
| системный или отключённый пользователь | `im_support::seed_user_with(…, is_active, is_system)` |
| HTTP с проверкой, что ответ - JSON | `im_support::http::post(ctx, name, cookie, body)` |
| беседа заявки | `im_support::create_request_conversation(ctx, request_id, creator)` |
| сигналы `ImHub` | `im_support::drain(&mut rx)` |
| заявка, участник, аудит, удаление, результат | `chat_support::{seed_request, add_participant, audit, soft_delete_request, set_resolution}` |

`chat_support::message` использует удаляемый `SqliteChatRepository`: этот помощник переписать или
убрать, остальные сохранить (их импортирует `im_kind_matrix.rs`).

Каждый файл - две строки в `suites/chat.rs` или `suites/server.rs` по алфавиту, иначе красный `suite_wiring`:

```rust
#[path = "../request_chat_ops.rs"]
mod request_chat_ops;
```

### Rust-гейты: какую строку добавлять

| Гейт | Форма записи |
|---|---|
| `http_route_parity.rs` | удалить `Verdict { name: "im_send", … }` у операций, получивших команду; маршрутам без команды - `Verdict { name, reason: "только браузерный …" }` |
| `tx_atomicity_gate.rs` | `identity("tauri_cmds/im.rs", "im_send"),` на каждую команду, по алфавиту; мутаторам без транзакции - `single(файл, функция, n, n, "причина")` |
| `im_changed_gate.rs` | `VERDICTS`/`VERDICTS_MOD`: `("функция", публикует, "причина")`; при смене числа публикующих - `PUBLISHING_MOD` (:116). Новому сервису - свой список и свой тест «инвентарь не пуст» (:1045-1090) |
| `im_kind_matrix.rs` | столбец `Request` меняет ожидания; новые маршруты - вариант `Op` или строка в `NOT_CONVERSATION_SCOPED` (:197). `match` без `_`: до правки не компилируется |
| `role_endpoint_matrix.rs` | `chat_role_matrix_http` (:5497): список `(маршрут, тело)` заменить на `request_chat_*` и `im_*` с беседой заявки; посторонний - 404 |

### Node-гейты: `check-thread-events.mjs`, `check-request-statebar.mjs`

**Analog:** `ui/scripts/check-chat-pin.mjs` на `_rune-harness.mjs`. Скелет:

```js
#!/usr/bin/env node
// [check-thread-events] <что проверяется, коды E1…>. Usage: … [--selftest]
import { gateMain, installHarness, pkgUrl } from './_rune-harness.mjs';

const TAG = '[check-thread-events]';
const POL = '../../packages/chat/src/policies/threadEvents.ts'; // путь относительно ui/src

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const pol = await import(pkgUrl('chat', 'policies/threadEvents.ts')); // файлы ui/src - srcUrl(...)
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  /* проверки */
  return bad;
}

const MUTANTS = [
  { name: 'событие после сообщения при равном времени', file: POL, from: '…', to: '…', expect: 'E2' },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
```

- `from` встречается в файле ровно один раз; `expect` - код проверки, которая обязана покраснеть.
- Каждой проверке нужен свой мутант.
- Стор с сетью: `setChatHost({ call, userId, now })` и заглушка `@trackly/transport/ws` - как в образце.
- Импорт `.ts` только через харнесс: в CI Node 20.
- Подключение: в `ui/package.json` `lint` **обе** формы,
  `node scripts/check-X.mjs --selftest && node scripts/check-X.mjs` (следит `check-lint-selftest-wiring`),
  и запись в `fixtures/gate-coverage.baseline.json` через `snapshot-gate-coverage.mjs`.

## Shared Patterns

### Доступ
**Источник:** `im_service.rs:870-887`. **Применять:** каждая операция с беседой заявки.

```rust
fn require_access_on(conn, conversation_id, user_id, entity, id) -> Result<ConvAccess, AppError> {
    im_access::access_on(conn, conversation_id, user_id)?.ok_or(AppError::NotFound { entity, id })
}
fn require_can_write(access: &ConvAccess) -> Result<(), AppError> { /* false -> Forbidden */ }
```

Посторонний - 404, закрытая заявка - 403. Операциям с `request_id` (`request_chat_*`) нужен тот же
ответ 404 и для несуществующей, и для чужой, и для удалённой заявки.

### Вид беседы
**Источник:** `im_access.rs:212-235`. `match` по всем пяти видам, без `_`. В SQL - явный список
`c.kind IN (…)`: добавление вида в код запросы не меняет.

### Ошибки
Rust: `.map_err(map_rusqlite)?` на каждом вызове rusqlite; проверка ввода -
`validation("поле", "текст по-русски")` (`im_service.rs:71`). HTTP - `Result<Json<T>, AppErrorResponse>`.
Клиент: `isUnauthorized(e)` -> `onUnauthorized?.()`, затем один тост (`pins.svelte.ts:38-48`).

### Гонки на клиенте
Модульный `token`/`seq`: `const mine = ++token; … if (mine !== token) return;` после **каждого** `await`.
Сброс при смене пользователя - `registerUserScopedReset` (гейт `check-user-scoped-reset`).

### Ответ сервера
Форму проверять до использования (`isItem`, `parsePinned`, проверка в `refreshUnread`): отсутствующий
маршрут отдаёт HTML с кодом 200.

### Приватность
В тестах, фикстурах и стендах - «Иванов И.И.», «Петров П.П.», «Сервис-центр». В журнал переноса -
только счётчики и id.

## No Analog Found

Файлов без образца нет. Для теста на объём образец - `APPT/chatmod_load.rs`: 50 000 сообщений, цифры
печатаются **до** проверки порогов, `#[ignore]`, запуск вручную в `--release`.

Частично новое (образец есть только для формы, не для алгоритма): `split_read`, инварианты «до и
после», `merge_request_conversations_on` - брать из RESEARCH §3, §4, §11.

## Metadata

**Область поиска:** `crates/trackly-{app,infra,core}/{src,tests}`, `packages/{chat,chatmod,link-design,transport}`,
`ui/src/features/{requests,chat,link/moderation}`, `ui/scripts`, `scripts`, `migrations`, `docs/TESTING.md`
**Файлов просмотрено:** около 55 (большие - фрагментами)
**Не проверено:** расхождение аргументов `chatmod_*` на десктопе (вывод по коду); гейты и тесты не запускались
**Дата:** 2026-12-28
