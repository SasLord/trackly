# Phase 57: link-requests (Заявки в Link) - Pattern Map

**Mapped:** 2026-12-31
**Files analyzed:** 74 строки классификации (часть строк объединяет однотипные файлы)
**Analogs found:** 74 / 74: exact 54, role-match 17, partial 3. Ещё у 4 механизмов внутри этих файлов готового аналога нет, см. «No Analog Found»

Номера строк сняты с HEAD `9051bce4`. Проверка только чтением: тесты, сборки и гейты не запускались.
Перед правкой искать по имени символа, а не по номеру строки.

Сначала прочитать раздел **«Ловушки, найденные при сверке»**: часть пунктов уточняет или исправляет 57-RESEARCH.

---

## File Classification

### Бэкенд

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| N `migrations/V081__request_notify_prefs.sql` | migration | CRUD | `migrations/V068__link_notify_prefs.sql` | exact |
| N `crates/trackly-infra/src/repos/request_feed.rs` | model (repo) | CRUD (чтение) | `repos/request_chat.rs` (`unread_summary_on`, `search_on`) + `requests_sqlite.rs` (`SELECT_REQUESTS`) | role-match |
| M `crates/trackly-infra/src/repos/request_chat.rs` | model (repo) | CRUD | сам файл | exact |
| M `crates/trackly-infra/src/repos/mod.rs` | config | - | строка 22 | exact |
| M `crates/trackly-infra/src/repos/im_ops.rs` (prefs) | model (repo) | CRUD | сам файл ~1757-1905 | exact |
| M `crates/trackly-app/src/services/request_chat_service.rs` (методы feed/search) | service | request-response | его же `unread` 336, `search` 364 | exact |
| M `crates/trackly-app/src/dto/request_chat.rs` | model (DTO) | transform | сам файл | exact |
| M `crates/trackly-app/src/dto/im.rs` (prefs ~562, ~584) | model (DTO) | transform | сам файл | exact |
| M `crates/trackly-app/src/dto/printer.rs` (`WsEvent`) | model (DTO) | pub-sub | `status_changed` с `serde(default)` ~336 | exact |
| M `crates/trackly-app/src/http/request_chat.rs` | route/controller | request-response | `handler_unread` 53, router 92 | exact |
| M `crates/trackly-app/src/tauri_cmds/request_chat.rs` | controller | request-response | `request_chat_mute` там же | exact |
| M `crates/trackly-app/src/specta_export.rs` (328-333) | config | - | соседние записи | exact |
| M `ui/src/bindings.ts` (генерируется) | config | transform | регенерация, не руками | exact |
| M `request_service.rs`, `repair_service.rs`, `auth.rs` (отправка WS) | service | pub-sub | сами файлы | exact |

### Тесты Rust

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| N `crates/trackly-app/tests/requests_feed.rs` | test | request-response | `tests/request_chat_search.rs` | exact |
| N `crates/trackly-app/tests/requests_search.rs` | test | request-response | `tests/request_chat_search.rs` | exact |
| N `crates/trackly-infra/tests/request_notify_prefs_migration.rs` | test | CRUD | `tests/im_notify_migration.rs` | exact |
| M `crates/trackly-app/tests/suites/server.rs`, `crates/trackly-infra/tests/suites/infra.rs` | config | - | записи `#[path]` по алфавиту | exact |
| M `crates/trackly-app/tests/http_route_parity.rs` | test | - | `ROUTE_WITHOUT_CMD` :190, запись `request_chat_search` :324 | exact |
| M `crates/trackly-app/tests/role_endpoint_matrix.rs` | test | - | `request_chat_cases` / `request_chat_build` :5497-5515 | exact |
| M `crates/trackly-app/tests/tauri_flat_args_gate.rs` | test | - | список файлов :33 | exact |
| M `crates/trackly-infra/tests/im_migration.rs` (:235-252), `im_client_state.rs` | test | - | список колонок prefs | exact |
| M `ws_broadcast_fanout.rs`, `request_access_ws.rs`, `entities_changed_ws.rs` | test | pub-sub | сами файлы (новое поле ломает конструкторы) | exact |

### Rust Link

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| M `crates/link-app/src/api_proxy.rs` | middleware | request-response | `AVATAR_ALLOWED` + тест `avatar_allowed_matches_server_routes` :350 | exact |
| M `crates/link-app/tests/api_proxy.rs` (:33, :84) | test | request-response | сам файл | exact |
| M `crates/link-app/src/tray.rs` | utility | event-driven | `tooltip_for` 106-113 | exact |
| M `crates/link-app/tests/link_prefs.rs` (:108) | test | transform | сам файл + golden-фикстура | exact |

### Пакеты

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| N `packages/requests/package.json` | config | - | `packages/chat/package.json`, `packages/attachments/package.json` | exact |
| N `packages/requests/src/host.ts` | provider | request-response | `packages/chat/src/host.ts`, `packages/attachments/src/host.ts` | exact |
| N `packages/requests/src/types.ts` | model | transform | `packages/attachments/src/types.ts` | exact |
| N `packages/requests/src/{api,labels}.ts`, `form/*`, `chat/*` | service/utility/store | CRUD / transform | переезд из `ui/src/features/requests` | exact |
| N `packages/requests/src/feed.svelte.ts` | store | event-driven, CRUD | `link-ui/src/lib/pagedList.svelte.ts` | role-match |
| N `packages/requests/src/search.svelte.ts` | store | request-response | `packages/chat/src/stores/requestSearch.svelte.ts` | exact |
| N `packages/requests/src/notify/*` | service | event-driven | `ui/src/features/requests/chat/chatNotifications.svelte.ts`, `requestNotifyText.ts` | role-match |
| M `packages/chat/src/components/ChatShell.svelte` | component | event-driven | сам файл 78-219 | partial |
| M `packages/chat/src/stores/readTracker.svelte.ts` | store | event-driven | `setReadHidden` 288-299 | partial |
| M `packages/chat/src/components/{SidebarPanel,SearchBar}.svelte` | component | request-response | сами файлы | exact |
| D `RequestSearchResults.svelte`, `requestSearch.svelte.ts`, поле `requestSearch` в `host.ts` | component/store | - | удаление из `packages/chat` | exact |
| M `stores/notifier.svelte.ts`, `policies/{notifyPolicy,notifyCards}.ts`, `components/NotifyCard.svelte` | store/utility/component | event-driven | `raiseAvatarNotice` 372-395 (карточка не из беседы) | role-match |
| N `packages/link-design/src/LkSegment.svelte` | component | event-driven | `link-ui/src/components/ThemeSwitch.svelte` 18-67 | exact |
| N `packages/link-design/src/LkTextarea.svelte` | component | event-driven | `LkInput.svelte` | exact |
| N `packages/link-design/src/LkCombobox.svelte` | component | event-driven | `LkSelect.svelte` | role-match |
| M `packages/link-design/src/LkConfirm.svelte` | component | event-driven | сам файл, «Отмена» :57 | exact |
| M `packages/link-design/src/prefs.ts` | utility | transform | `DEFAULT_PREFS`, `pickBool`, `normalizePrefs` | exact |
| N `packages/link-design/icons/*.svg`, M `icons.ts` | config | transform | текущий `icons.ts` (`p`/`f`/`c`) | partial |
| N `scripts/gen-lk-icons.mjs` | utility | file-I/O | `scripts/gen-lk-tokens.mjs` 33-52 | role-match |
| M `packages/README.md`, `THIRD-PARTY-NOTICES.md`, `docs/adr/0001-*` | config | - | сами файлы | exact |

### UI Link

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| N `components/requests/RequestsView.svelte` | component | event-driven | `ChatView.svelte` + `ModerationScreen.svelte` | role-match |
| N `components/requests/RequestsSidebar.svelte` | component | request-response | `SidebarPanel.svelte` 140-193, 298-441 | role-match |
| N `components/requests/RequestRow.svelte` | component | transform | `ConversationRow.svelte` 33-308 | exact |
| N `components/requests/RequestSearch.svelte` | component | request-response | `RequestSearchResults.svelte` (до удаления) | exact |
| N `components/requests/RequestCard.svelte` | component | request-response | `ConversationHeader.svelte` + вкладки `ModerationScreen.svelte` 21-42 | role-match |
| N `components/requests/RequestInfo.svelte` | component | CRUD | `ui/.../RequestDetail.svelte` | role-match |
| N `components/requests/RequestCreateModal.svelte` | component | CRUD | `ui/.../RequestFormModal.svelte` | role-match |
| N `components/requests/LkAttachments.svelte` | component | file-I/O | `packages/attachments/.../AttachmentsBlock.svelte` 1-412 | role-match |
| N `components/requests/RequestThread.svelte` | component | streaming | `ui/.../RequestThread.svelte` | exact |
| N `lib/requestsHost.ts` | provider | request-response | `link-ui/src/lib/chatHost.ts` | exact |
| N `lib/requestsNav.svelte.ts` (имя условное) | store | event-driven | `link-ui/src/lib/moderation.svelte.ts` | role-match |
| M `App.svelte`, `ChatView.svelte`, `SettingsModal.svelte`, `ModerationScreen.svelte` | component | event-driven | сами файлы | exact |
| M `lib/{notifyBridge.svelte,chatBoot.svelte,chatHost,moderation.svelte}.ts` | service/store | event-driven | сами файлы | exact |

### UI Trackly

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| M `features/requests/{RequestsPage,RequestsList,RequestDetail,RequestFormModal,RequestListRow}.svelte` | component | CRUD | сами файлы (меняются импорты) | exact |
| M `features/requests/RequestsSearchAndTabs.svelte` | component | request-response | `DeviceFilters.svelte` 40-52 (debounce 250) | role-match |
| N `features/requests/RequestSearchResults.svelte` | component | request-response | `packages/chat/.../RequestSearchResults.svelte` (логика), вид из `RequestListRow.svelte` | role-match |
| N адаптер хоста `@trackly/requests` в `ui` | provider | request-response | `ui/src/features/chat/chatHost.ts` | exact |
| M `features/requests/chat/{chatNotifications.svelte.ts,RequestThread,ChatMuteToggle}` | service/component | event-driven | сами файлы | exact |
| M `features/layout/EmployeeLayout.svelte`, `features/chat/{chatHost,chatNotify.svelte}.ts` | component/service | event-driven | сами файлы | exact |
| M `ui/src/packages-compat.ts` | test (типы) | - | блок вложений там же | exact |

### Гейты

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| N `link-ui/scripts/check-link-two-threads.mjs` | test | event-driven | `ui/scripts/check-thread-session.mjs` (рун-стенд) | role-match |
| N `link-ui/scripts/check-link-requests.mjs` | test | request-response | `ui/scripts/check-request-search.mjs` | role-match |
| N `ui/scripts/check-lk-icons.mjs` | test | file-I/O | `ui/scripts/check-lk-tokens.mjs` | exact |
| M `link-ui/scripts/{check-link-notify,check-link-moderation}.mjs` | test | - | сами файлы | exact |
| M `ui/scripts/check-request-search.mjs` | test | - | сам файл, кейсы Q1-Q12, L1 | exact |
| M `ui/scripts/check-workspace-boundaries.mjs` | test | - | `DOMAIN_RE` 110-116, `[B7]` 207-220 | exact |
| M `check-link-prefs-mirror.mjs`, `fixtures/{link-prefs-golden,gate-coverage.baseline,move-map}.json` | test/config | - | сами файлы | exact |

---

## Pattern Assignments

### `migrations/V081__request_notify_prefs.sql` (migration)

**Analog:** `migrations/V068__link_notify_prefs.sql`

```sql
ALTER TABLE link_user_prefs ADD COLUMN notif_reactions INTEGER NOT NULL DEFAULT 1
  CHECK (notif_reactions IN (0, 1));
-- ...
PRAGMA user_version = 68;
```

- По одной колонке на `ALTER`, у каждой `NOT NULL DEFAULT` и `CHECK`. Последняя строка: `PRAGMA user_version = 81;` (сейчас последняя миграция V080).
- Имена и умолчания девяти колонок брать из 57-RESEARCH, здесь не дублируются.
- Тест: `im_notify_migration.rs`. Открыть базу на предыдущей версии (`open_at(&dir, 80)`), вставить строку, `run_up_to(81)`, сверить умолчания и `user_version`.

### `crates/trackly-infra/src/repos/request_feed.rs` (repo, чтение)

**Analog 1:** `request_chat.rs:905-926`, `unread_summary_on`. Состав FROM и видимость:

```sql
FROM requests r
LEFT JOIN im_conversations c ON c.request_id = r.id
LEFT JOIN im_reader_state rs ON rs.conversation_id = c.id AND rs.user_id = ?1
WHERE r.deleted_at_utc IS NULL AND r.request_type <> 'ad_register'{visibility}
```

События непрочитаны при `a.user_id IS NOT ?1 AND a.id > COALESCE(rs.last_audit_id, {BASELINE_SQL})`.

**Analog 2:** `request_chat.rs:1085-1091`, видимость по роли:

```rust
fn visibility_sql(staff: bool) -> String {
    if staff { String::new() } else { format!(" AND {}", request_visibility_clause("?1")) }
}
```

`request_visibility_clause` находится в `repairs_sqlite.rs:37` (автор ИЛИ участник).

**Analog 3:** `requests_sqlite.rs`, `SELECT_REQUESTS`: имена колонок и join'ы для подписи строки.

```sql
LEFT JOIN users u ON u.id = r.requested_by_user_id        -- u.full_name, не display_name
LEFT JOIN devices d ON d.id = r.printer_device_id
LEFT JOIN place_full_paths pfp ON pfp.place_id = d.place_id
LEFT JOIN request_categories rc ON rc.id = r.category_id
```

Чтение колонок позиционное: новые добавлять только в конец списка.

**Счётчики упоминаний и реакций.** Правила уже есть, SQL должен дать те же числа:
- `im_sqlite.rs:731` `unread_mention_count_on`: учитывает `im_message_reads` (поимённое прочтение есть только у бесед заявок), `im_mentions.user_id IN (?2, 0)`, ответы на свои сообщения и упоминания, добавленные правкой;
- `im_ops.rs:3337` `reaction_unread_count_on`: `COUNT(DISTINCT u.message_id)` из `im_reaction_unread`.

Вызывать их для строк страницы дешевле, чем переписывать условия в общий запрос.

**Поиск:** `search_on` 1000-1059. От 3 знаков FTS (`im_messages_fts MATCH`, `fts_phrase(q)`), 2 знака: `tr_fold(s.body_text) LIKE ?4 ESCAPE '\\'` с `escape_like(&fold_name(&norm_fts(q)))`. Поиск по номеру: `number_pattern(query)` (`request_chat.rs:665`, уже `pub(super)`).

### Методы feed/search в `request_chat_service.rs` (service)

**Analog:** `unread` 336-361:

```rust
let Some(user_id) = caller.user_id else { return Err(AppError::Forbidden); };
let readers = self.readers.clone();
tokio::task::spawn_blocking(move || {
    let conn = readers.acquire();
    im_ops::require_active_caller_on(&conn, user_id)?;
    let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
    let staff = is_staff_on(&tx, user_id)?; // роль из БД, не из сессии
    // ...
}).await.map_err(internal)?
```

**Валидация и страницы:** `search` 364-420. `trim`, `SEARCH_QUERY_MAX_CHARS` → `AppError::Validation { field: "query", message: "Запрос слишком длинный" }`, `limit.unwrap_or(SEARCH_PAGE).clamp(1, SEARCH_PAGE)`, запросить `limit + 1`, вычислить `has_more`, обрезать. Сниппет: `im_service.rs:3640` `build_snippet(body, query) -> (String, i64, i64)`.

- Методы класть в существующий `RequestChatService`: новое поле `AppCtx` потребует правки трёх собранных руками контекстов (`report_requests.rs`, `specta_roundtrip.rs`, `printers_admit.rs`).
- `unread` и `search` возвращают пустое при `!migrated_flag_on`. В `requests_feed` это **не копировать**: список заявок обязан работать до переноса переписки. Без переноса пустыми остаются только счётчики чата и находки по сообщениям.

### DTO, HTTP, Tauri

**Analog:** `dto/request_chat.rs`, `http/request_chat.rs`, `tauri_cmds/request_chat.rs`

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]            // у DTO запроса ещё deny_unknown_fields
pub struct RequestChatUnreadItemDto {
    #[specta(type = i32)]
    pub request_id: i64,
```

```rust
pub async fn handler_unread(State(ctx): State<AppCtx>, session: Session)
    -> Result<Json<RequestChatUnreadDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_request_chat_unread(&ctx, &who).await?))
}
// .route("/api/v1/request_chat_unread", post(handler_unread))
```

```rust
#[tauri::command]
#[specta::specta]
pub async fn request_chat_mute(state: tauri::State<'_, AppCtx>, request_id: i32, muted: bool) // плоские i32
// внутри: resolve_tauri_identity(state.inner()).await?, затем build_*
```

Чек-лист на каждый новый маршрут:
1. `build_*` + handler + `.route`.
2. Команда Tauri + запись в `specta_export.rs`, регенерация `bindings.ts`.
3. `http_route_parity.rs`: удалить `request_chat_search` из `ROUTE_WITHOUT_CMD`, если у него появляется команда; новые маршруты с командой туда не вносить.
4. `role_endpoint_matrix.rs`: кейсы для всех ролей.
5. Список прокси Link.
6. Исправить комментарий «Команды Tauri нет: раздел «Чат» в десктопе скрыт.» у поиска.

### `WsEvent` (`dto/printer.rs`)

Поле `status_changed` уже показывает приём совместимости: `#[serde(default = "status_changed_default")]`. Новые поля:
- `NewRequest.requested_by_user_id`;
- `RequestStatusChanged.actor_user_id: Option<i64>` с `#[serde(default)]`.

Отправители `NewRequest`: `request_service.rs:576`, `repair_service.rs:787`, `auth.rs:982,1058,1130,1349` (все четыре в `auth.rs` относятся к `ad_register`).

Отправители `RequestStatusChanged`: `request_service.rs:785,1005,1147,1302`, `repair_service.rs:241,779,2034`. Форма вызова:

```rust
let _ = self.ws_tx.send(WsEvent::RequestStatusChanged {
    request_id,
    new_status,
    status_changed: true,
    requested_by_user_id: dto.requested_by_user_id,
    participant_user_ids: self.participants_of(dto.id).await,
});
```

`is_visible_to` (NewRequest только Admin/Manager, `ad_register` только Admin) не ослаблять. TS-копия: `packages/transport/src/ws.ts:55-65`; дрейф ловит `WsEventCompat` в `ui/src/packages-compat.ts`.

### Настройки уведомлений (сквозная цепочка)

Поле добавляется во все звенья одним планом:
`V081` → `im_ops.rs` (`LinkPrefsRow`, `Default`, `PrefsPatch`, `prefs_get_on` с позиционными `r.get(n)`, `prefs_set_on` с `?1..?11`) → `dto/im.rs` (`LinkPrefsDto`, `LinkPrefsSetRequestDto`, всё `#[serde(default)]`) → `im_service.rs` (перенос полей) → `packages/link-design/src/prefs.ts` → `fixtures/link-prefs-golden.json` (не менее 12 кейсов) → `check-link-prefs-mirror.mjs`, `crates/link-app/tests/link_prefs.rs`, `im_migration.rs`, `im_client_state.rs`.

Файлы с `notifReactions`/`notif_reactions` вне этой цепочки, которые тоже надо просмотреть: `im_reaction_unread.rs`, `check-avatar-notice.mjs`, `check-chat-notifier-behavior.mjs`, `check-chat-open-context.mjs`, `check-request-notify.mjs`, `chatNotify.svelte.ts`, `chatNotifications.svelte.ts`, `notifyBridge.svelte.ts`, `SettingsModal.svelte`.

### `crates/link-app/src/api_proxy.rs` (middleware)

**Analog:** `AVATAR_ALLOWED` и его тест :350-374 (`include_str!("../../trackly-app/src/http/avatars.rs")`, сравнение `BTreeSet`, проверка дублей).

- Сделать `REQUESTS_ALLOWED` (точные имена) и `REQUESTS_CLOSED` (осознанно закрытые). Тест: объединение равно маршрутам сервера, пересечение пусто. Тогда новый серверный маршрут уронит тест, а не откроется молча.
- Не вводить `starts_with("request")`: откроются действия специалиста и `ad_register`.
- Один маршрут `request_chat_events_read` записан в несколько строк (`.route(\n "/api/v1/...`): разбор в тесте должен терпеть перевод строки.
- Заменить тест `api_name_rejects_every_request_chat_route` :327-341 и заголовочный комментарий модуля.
- **`attachments_purge`.** Если план убирает его из `ADMIN_ATTACHMENTS` (:21-26), строка в списке `bad` (`tests/api_proxy.rs:33`) и тест `forbidden_name_never_reaches_network` (:80-88) станут красными. Второй тест сохранить, взяв другое запрещённое имя, например `attachments_set_limit`: он доказывает, что запрет срабатывает до сети.

### `crates/link-app/src/tray.rs`

`tooltip_for` 106-113 сейчас строит `"Trackly Link — {unread} {} с непрочитанным"` через `plural_conversations`. После перехода на `Trackly Link — непрочитанное: N` функция склонения останется без вызовов: удалить вместе с её тестами, иначе `clippy -D warnings` красный. Заодно обновить комментарий «число бесед с непрочитанным».

---

### `packages/requests` (переезд)

**Инструмент:** `ui/scripts/_move-codemod.mjs`. Сначала `--classify <from>`, затем `--apply <from>=<to> [...]`. Он делает `git mv`, переписывает импорты и дополняет `move-map.json`. Реэкспорт-прокладок не создаёт. SCSS `@use` и пути в гейтах **не трогает**: их перенацеливать руками в том же коммите.

Переезжают из `ui/src/features/requests`: `requestIdPolicy`, `historyLabels`, `api`, `requestsAccess`, `repairLocks` (только подписи), `requestTarget` (только разбор), `chat/{eventPresentation,requestChatFrames,requestNotifyText,tabStore.svelte,stateBar,threadEvent,requestChatApi,unreadStore.svelte,requestThreadStore.svelte}`.

`requestsAccess.ts` импортирует `UserRole` из `$lib`, `requestTarget.ts` пользуется роутером: перед переездом разорвать зависимость, а не добавлять исключение в гейт.

**`host.ts`, analog `packages/chat/src/host.ts` + `ui/src/features/chat/chatHost.ts`:**

```ts
const host: ChatHost = {
  call: (name, args) => apiCall(name, args as Record<string, unknown>),
  userId: () => authStore.user?.id ?? null,
  isAdmin: () => authStore.user?.role === 'admin',
  now: () => Math.floor(Date.now() / 1000),
  onUnauthorized: () => { /* вход */ },
};
```

В Trackly фоновые вызовы перечислены в `BACKGROUND` (там же, :10-31): новые `requests_feed` и `requests_search` добавить, если отказ показывает сам экран. Тост передавать через хост: образец `modeStore.svelte.ts:36-46` (`setModToast`).

**Проверка ответа сервера:** `requestChatApi.ts:44-52` (`checked()`) и :65-75. Форма ответа проверяется в рантайме, потому что `spa_fallback` на отсутствующий маршрут отдаёт HTML с кодом 200.

**Совместимость типов:** `ui/src/packages-compat.ts`:

```ts
export type AttachmentDtoCompat = Assert<Mutual<BAttachmentDto, PAttachmentDto>>;
```

### `packages/requests/src/feed.svelte.ts` (store)

**Analog:** `link-ui/src/lib/pagedList.svelte.ts` (`createPagedList`). Копировать приёмы, не файл: он зависит от модерации и пользуется числовым курсором.

Перенять: номер запроса против устаревших ответов; дедупликацию по ключу при дозагрузке; `refresh`, сохраняющий уже загруженные строки; отдельное состояние ошибки и повтор дозагрузки; подписку на `onWsResync`. Отличие: курсор `{ activityAtUtc, id }`, строка при новой активности переезжает вверх, поэтому слияние идёт по `id` с пересортировкой.

**Realtime:** `unreadStore.svelte.ts:107-145` (сборка событий WS за 150 мс, затем одно перечитывание). Оптимистичное заглушение с откатом: там же 64-81.

### `packages/requests/src/search.svelte.ts` (store)

**Analog:** `packages/chat/src/stores/requestSearch.svelte.ts`: токен, debounce 250, рантайм-проверка `isItem`, `partial` / `hasMore` / повтор. Поведение уже описано кейсами Q1-Q12 в `check-request-search.mjs`: гейт **перенацелить**, а не удалить вместе со старой секцией. L1 («в link-ui слова requestSearch нет») переписать под новое размещение.

### Форма заявки: `packages/requests/src/form/*` + `RequestCreateModal.svelte`

**Analog:** `ui/src/features/requests/RequestFormModal.svelte`
- 70-92: фильтр и сортировка вариантов ремонта (по типу, затем имени; «другое» последним);
- 149: выдача `clientRequestId` через `requestIdPolicy`;
- 215-255: загрузки справочников, у зависимой загрузки токен поколения 231-243;
- 257-288: `validate`;
- 316-376: отправка. `requests.create` идёт через `sendWithRetry` с `clientRequestId`; `repairs.create` этого id не принимает, автоповтор ей не давать.

В пакет уходят чистые функции (варианты, валидация, сборка тела), разметка у каждого приложения своя.

---

### `App.svelte` Link и вкладки

**Analog:** сам файл. Вкладки 209-222 (`role="tablist"`, `.tab`, `class:away`, `.pill`), скрытие без размонтирования 248-254:

```svelte
<div class="chat-pane" hidden={screenOpen}><ChatView /></div>
{#if screenOpen}<ModerationScreen />{/if}
```

```css
.chat-pane[hidden] { display: none; }
```

Клавиатура вкладок: `ModerationScreen.svelte:21-42` (Arrow/Home/End, `tick()`, фокус на `[aria-selected="true"]`).

Запуск и остановка сторов: эффект `inShell` 143-151 (`installLinkChatHost(); startChatBoot();`), смена пользователя: эффект аватаров 165-178.

### Навигация: store вкладки

**Analog:** `link-ui/src/lib/moderation.svelte.ts`: `$state`-экран, `followLinkState` (состояние переживает offline), `setConversationOpener`, `leaveModeration`. Правило «экран расследования поверх» совместить с вкладкой: одно состояние отвечает на вопрос, что сейчас видно.

### `RequestRow.svelte`

**Analog:** `packages/chat/src/components/ConversationRow.svelte` (script 33-82, markup 84-150, css 152-308): `role="option"`, `aria-selected`, `rowBadges` (`notifyBadge.ts:34`), `listTime(now, ts)` (`dates.ts:63`), классы `.row`, `.row.selected` (inset 3px), `.cnt`, `.bdg`, `--mute`, геометрия `width: calc(100% - 4px); margin: 1px 2px`.

### `RequestSearch.svelte`

**Analog:** `RequestSearchResults.svelte`: `TYPE_LABELS`, `splitSnippet` (`policies/search.ts:70`), `<mark>` вокруг текстовых узлов. `{@html}` не использовать.

### `RequestInfo.svelte` и действия

**Analog:** `ui/src/features/requests/RequestDetail.svelte`: `loadRepairState` 220-229 (номер запроса), `repairFresh` 212-214 (не показывать ремонт чужой заявки), отмена 581-603 (`repairs.cancelByAuthor` против `requests.cancel` с `version`), условия видимости 847-852, закрытие модалок при смене заявки (эффект по `requestKey` с `untrack`). Действия специалиста в Link не переносить.

### `RequestThread.svelte` (Link)

**Analog:** `ui/src/features/requests/chat/RequestThread.svelte`:

```svelte
{#key `${id}:${requestThread.epoch}`}<Thread … />{/key}
```

Фазы `not_migrated` / `denied` / `error` / `loading` взять оттуда. Отличия Link: нет `authStore`, роутера и `pushToast`; вложенный `LkRoot` не нужен. `Thread.svelte`: props 39-82, открытие и закрытие 116-136, переход к сообщению (`jumpSeq`) 215.

### `LkAttachments.svelte`

**Analog:** `AttachmentsBlock.svelte` (script 1-412): токен загрузки 49-66, WS 87-105, очередь 148-222 (`enqueue`, `recheckOversized`, `processQueue`), вставка 248-272, перетаскивание 290-308, открыть/сохранить 335, `canDelete` 362, удалить/вернуть/стереть 368-409. Транспорт Link уже настроен в `link-ui/src/lib/chatHost.ts:67-75` (`uploadCommand: 'link_upload'`, `saveById`), но роль там зашита: `role: 'employee'`. Для специалиста брать роль из ответа `requests_feed`.

### Компоненты `link-design`

- `LkSegment`: `ThemeSwitch.svelte:18-67` (`role="group"`, `aria-pressed`, кнопки 30px в общей рамке).
- `LkTextarea`: `LkInput.svelte` (`.box`, ошибка, фокус).
- `LkCombobox`: `LkSelect.svelte`: `mountInIsland`, позиция 70-78, закрытие 84-101, клавиатура 103-125, `aria-activedescendant`. Добавляется ввод с фильтром: фокус остаётся в поле.
- `LkConfirm`: новый проп `cancelLabel = 'Отмена'` вместо строки в разметке :57; умолчание сохраняет прежних вызывающих.

### Иконки: `scripts/gen-lk-icons.mjs` + `check-lk-icons.mjs`

**Analog:** `scripts/gen-lk-tokens.mjs:33-52` (собрать текст → `pnpm --dir ui exec prettier --stdin-filepath` → записать; шапка «СГЕНЕРИРОВАНО») и `ui/scripts/check-lk-tokens.mjs` (сверка файла с генерацией, `--selftest`).

---

### Уведомления

**Analog политики:** `notifyPolicy.ts:58-100` (`decideNotify`, якоря мутаций `[R-…]`), `chatNotifications.svelte.ts` 140-190, 243-252 (`reasonOf`), 273-356, тексты `requestNotifyText.ts`.

**Analog карточки не из беседы:** `notifier.svelte.ts:372-395` `raiseAvatarNotice`. Сейчас `onFrame` пропускает `origin === 'request'` (558-560): это место подключения.

`notifyCards.ts`: `NotifyKind` 7-15, `NotifyItem` 19-45, `cardModel` 83-150, `foldBurst` 166 (сворачивает только `message`), `summarize` 188. `NotifyCard.svelte` выбирает аватар по `convKind`/`authorUserId`, а время и кнопки по `cardModel`: новые виды требуют ветки в обоих файлах.

`notifyBridge.svelte.ts`: `ClickTarget` 60-65, `routeView` 140-160, `getPrefs` 191-198, `markRead` 228-240, `openTarget` 242. Таймеры запрещены гейтом N3.

**Trackly:** тост новой заявки `RequestsPage.svelte:205-213`, тост статуса `EmployeeLayout.svelte` ~66-102. Возврат по `event.statusChanged === false` сохранить.

---

## Shared Patterns

### Доступ к заявке
**Source:** `request_chat_service.rs:49-54` (`is_staff_on`), `request_chat.rs:1085`, `repairs_sqlite.rs:37`
**Apply to:** `requests_feed`, `requests_search`, все счётчики
Роль читается из БД в той же транзакции, видимость входит в SQL (в том числе в счётчики и `hasMore`), `request_type <> 'ad_register'` стоит безусловно, в том числе для администратора. Канонический предикат для остального кода: `ad_register_predicate(alias)` в `requests_sqlite.rs`.

### Защита от гонок на клиенте
**Source:** `conversations.svelte.ts` (`loadConversations`)
**Apply to:** `feed`, `search`, карточка, форма, вложения

```ts
const mine = ++token;
try {
  const res = await getChatHost().call('im_list', {});
  if (mine !== token) return;
  const conv = (res as { conversations?: unknown } | null)?.conversations;
  if (!Array.isArray(conv) || !conv.every(isConversation)) return;
  // ...
} catch {
  if (mine !== token) return;
  chatConversations.error = true;
}
```

### Сброс при смене пользователя
**Source:** `conversations.svelte.ts` (`registerUserScopedReset`), `link-ui/src/App.svelte:165-178`
**Apply to:** все сторы `@trackly/requests`
Регистрация нужна для Trackly, для Link обязателен ещё и явный сброс (ловушка 3). Сброс увеличивает токен, снимает таймеры и чистит данные.

### Адаптеры вместо импортов
**Source:** `packages/chat/src/host.ts`, `packages/attachments/src/host.ts`
**Apply to:** `packages/requests`
Пакет не импортирует `bindings*`, `auth`, `features/`, `$lib`, Tauri: `DOMAIN_RE` в `check-workspace-boundaries.mjs:110-116` проверяет путь импорта.

### Гейты
**Source:** `ui/scripts/_rune-harness.mjs` (`installHarness`, `pkgUrl`, `srcUrl`, `until`, `gateMain`), `_component-harness.mjs`
**Apply to:** все новые гейты

```js
// mutants: [{ name, file, from, to, expect: 'КОД' }]
await gateMain({ tag, scriptUrl: import.meta.url, mutants, runCases });
```

- Якорь `from` встречается в исходнике ровно один раз.
- В `scripts.lint` вносить парой `node X --selftest && node X`; `_lint-pool.mjs` берёт список оттуда же. Гейт, создающий временные файлы в дереве исходников, добавить ещё и в `EXCLUSIVE`.
- `pnpm lint` не включает `svelte-check`: проверять обеими командами.

### Регистрация тестов Rust
**Source:** `tests/suites/server.rs`, `tests/suites/infra.rs`
Файл без записи `#[path = "../x.rs"] mod x;` не выполняется. Записи по алфавиту.

Фикстуры: `tests/request_chat_support/mod.rs` (`world()`, `sent()`, `request_conv()`, `set_status()`, `unmigrate()`). В `World` есть `admin`, `manager`, `manager2`, `author`, `participant`, `outsider`. `unmigrate()` нужен для проверки, что список заявок работает без переноса чата.

### Приватность
**Apply to:** фикстуры, макеты, тексты гейтов, SUMMARY
Репозиторий публичный: только вымышленные имена («Иванов И.И.», «Петров П.П.») и обобщённые места.

---

## Ловушки, найденные при сверке

1. **`setReadHidden` глобален.** `ChatShell.svelte:190-196` при `chatHidden` вызывает `setReadHidden(true)`, и признак действует на весь `readTracker` (288-299). Если на вкладке «Заявки» просто скрыть чат, лента заявки не отметит прочитанным ничего. Признак должен относиться к видимой ленте. Вызов закреплён текстом в `link-ui/scripts/check-link-moderation.mjs:472,705` (LM17) и кейсом T16 в `check-chat-read-tracker.mjs:546-567`: менять вместе.
2. **`session.close()` сбрасывает выбор.** `threadSession.ts:123-131` шлёт `THREAD_CLOSED` с `id: null`, `ChatShell` (78-87) пишет `selectedId = null`. Приостановка ленты чата обязана запомнить беседу отдельно. Проверить и эффект «беседа пропала из списка» 199-203.
3. **Link не вызывает `resetUserScoped()`.** Вызов есть только в `ui/src/App.svelte:90`; в `link-ui/src/App.svelte:163` это сказано комментарием. Одной регистрации в сторах мало: после смены пользователя останутся чужие заявки. 57-RESEARCH (строка V3) считает регистрацию достаточной, это неверно.
4. **Нотификатор знает только беседы списка.** `sweep()` (`notifier.svelte.ts:805-807`) отбрасывает события сводки, если `convOf(convId)` не найден; `raise` берёт `openId` и `readSeqOf` из бесед; `markRead` в `notifyBridge` ищет только в `chatConversations.list`. Беседы заявок в `im_list` не входят. Карточке заявки нужны свои `requestId` и метаданные, а не подставленный `convId`.
5. **Бейдж пересчитывается только в `onListChanged`** (785-790). Изменение непрочитанных заявок само значок трея не обновит: нужен пересчёт и от стора заявок.
6. **Закрытые функции SQL.** `event_filter`, `UNREAD_MESSAGES_SQL`, `visibility_sql` приватны. Открыть `pub(super)`, не копировать: копия разойдётся с фильтром стёртых файлов.
7. **DTO поиска без `Type`.** `RequestChatSearch*Dto` не экспортируются в specta; команде Tauri нужны `Type`, `#[specta(type = i32)]` и плоские аргументы `i32`.
8. **`deny_unknown_fields` на DTO запросов.** Новое поле запроса старый сервер отвергнет. В Link такое поле слать, только когда оно нужно, или заводить новый маршрут.
9. **`showChatToast` знает `'error' | 'info'`.** `pushToast('success')` из общей логики отображать в `'info'`.
10. **Залитая иконка.** В `icons.ts` есть помощник `f(...)` (например `theme-system` :109), а UI-SPEC описывает SVG без цветов. Генератору нужен один явный признак заливки (`fill="currentColor"`), всё остальное он отвергает. Учесть `rect rx`; толщина у `more` задана в `Icon.svelte`.
11. **Правило тостов `[B7]`.** Цикл `check-workspace-boundaries.mjs:207-220` перечисляет `['chat','chatmod','link-design']`, запрет тоста kit действует только для `chatmod` (:217). Добавить `requests` в оба места и в selftest (256+).
12. **`intakeAllowed()` опирается на `data-modal-depth`** модального окна kit (`AttachmentsBlock.svelte:228`). Во всём `packages/link-design/src` этого атрибута нет, то есть `LkModal` его не ставит: при прямом копировании вставка из буфера при открытом окне создания уйдёт в карточку под ним. В `LkAttachments` нужна своя проверка верхнего окна.
13. **`check-link-notify.mjs` статический.** 57-RESEARCH называет его стендом, но он проверяет текст файлов (N1-N12). Поведение («несколько событий одного действия дают одну карточку») проверять рун-стендом; образцы `check-chat-notifier-behavior.mjs`, `check-request-notify.mjs`.
14. **Новое поле WS ломает компиляцию тестов.** Кроме отправителей: `ws_broadcast_fanout.rs:34,67,73`, `request_access_ws.rs:145,701`, `entities_changed_ws.rs:166,244` и модульные тесты в `dto/printer.rs:634-818`.
15. **Черновики заявок не входят в `im_draft_list`.** `list_drafts_on` (`im_ops.rs:1740`) исключает `kind = 'request'`, черновик заявки берут через `draft_on`. Если строка списка показывает черновик, его должен отдать `requests_feed`.

---

## No Analog Found

| Механизм | Role | Data Flow | Reason |
|------|------|-----------|--------|
| Приостановка ленты: одна живая `Thread` на две вкладки | component/store | event-driven | Сейчас чат либо открыт, либо скрыт целиком; передачи ленты между владельцами нет. Начать с пробы (57-RESEARCH, волна 3) |
| Разбор SVG-файлов в `icons.ts` | utility | file-I/O | Генератор токенов даёт каркас, парсера SVG в репозитории нет |
| Лента по активности с курсором `(activityAtUtc, id)` | model/store | CRUD | Существующие страницы идут по числовому курсору или `offset` |
| Уведомления по `auditId` с объединением событий одного действия | service | event-driven | `foldBurst` сворачивает только сообщения; ближайшее правило слияния, `threadEvent.ts` (`repair_receive` + `repair_complete`), относится к ленте |

Для них брать подход из 57-RESEARCH.

---

## Не проверено

Файлы, на которые есть ссылки, но которые не прочитаны целиком: `LkModal.svelte`, `RequestListRow.svelte`, `chatNotify.svelte.ts`, `check-chat-notifier-behavior.mjs`, `chat_audit_signal_inventory.rs`. Исполнителю прочитать их перед правкой.

## Metadata

**Analog search scope:** `migrations/`, `crates/{trackly-core,trackly-infra,trackly-app,link-app}`, `packages/{chat,chatmod,attachments,transport,kit,link-design}`, `link-ui/{src,scripts}`, `ui/{src,scripts}`, `scripts/`
**Files scanned:** около 90 (точный подсчёт не вёлся)
**Pattern extraction date:** 2026-12-31
