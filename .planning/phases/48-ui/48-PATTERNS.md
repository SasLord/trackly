# Phase 48: Чат — UI-ядро (браузер) - Pattern Map

**Mapped:** 2026-12-08
**Files analyzed:** 52 (новые и изменяемые, по разбиению 48-01..48-21)
**Analogs found:** 46 / 52 (6 без аналога: см. «No Analog Found»)

Все пути относительно корня репозитория. Номера строк сняты с кода на 2026-12-08. Приватность: в тестах и фикстурах только вымышленные ФИО («Иванов И.И.», «Петров П.П.»).

## File Classification

### Серверная часть (Rust)

| Новый/изменяемый файл | Роль | Поток данных | Ближайший аналог | Качество |
|---|---|---|---|---|
| `migrations/V065__im_client_state.sql` | migration | CRUD | `migrations/V064__session_epoch.sql`, `V063__im_rooms.sql` | exact |
| `crates/trackly-app/src/dto/im.rs` (+ `ImMarkReadRequestDto`, `ImHistory*Dto`, `ImDraft*Dto`, `LinkPrefs*Dto`, поля `unreadCount`, `peerLastReadSeq`, `authorFullName`, `conversationIds`) | model/DTO | request-response | тот же файл (`ImSyncRequestDto`, `ImMessageDto`) | exact |
| `crates/trackly-app/src/http/im.rs` (+ `handler_mark_read`, `handler_history`, `handler_draft_put`, `handler_draft_list`; маршруты в `router()`) | controller | request-response | тот же файл, `handler_pin`/`handler_list` | exact |
| `crates/trackly-app/src/http/link_prefs.rs` или в `im.rs` (`link_prefs_get/set`) | controller | CRUD | `http/im.rs::handler_pin` | role-match |
| `crates/trackly-app/src/services/im_service.rs` (+ `mark_read`, `history`, `draft_put`, `draft_list`, `link_prefs_get/set`, правка `list`/`sync`/`send_request`) | service | CRUD + event-driven | `im_service.rs::pin` (стр. 715-751), `send_request` (стр. 232-456) | exact |
| `crates/trackly-app/src/services/im_hub.rs` (+ `ImSignal::StateChanged`) | service/pub-sub | pub-sub | тот же файл (`ImSignal::Changed`, стр. 18-23, тест 128-134) | exact |
| `crates/trackly-app/src/http/ws.rs` (док-комментарий строки ~45; ветка `im_event` уже сериализует любой `ImSignal`) | controller | streaming | тот же файл, стр. 394-415 | exact (правок логики почти нет) |
| `crates/trackly-infra/src/repos/im_ops.rs` / `im_sqlite.rs` (`advance_read_on`, `upsert_draft_on`, `delete_draft_on`, `history_*_on`, prefs) | repository | CRUD | `im_ops.rs::leave_on`, `im_sqlite.rs::pin_on/unpin_on` | exact |
| Тесты: `tests/{im_unread,im_history,im_read,im_drafts,link_prefs}.rs` + строки в `tests/suites/server.rs`; `crates/trackly-infra/tests/im_history.rs` + `suites/infra.rs` | test | request-response | `crates/trackly-app/tests/im_pins.rs` | exact |
| Реестры: `tests/http_route_parity.rs`, `tests/im_changed_gate.rs`, `tests/im_caller_active_gate.rs`, `tests/im_ws_fanout.rs`, `tests/role_endpoint_matrix.rs`, `ui/scripts/fixtures/employee-allowed-commands.json`, `crates/trackly-infra/tests/im_migration.rs` | test/gate | — | они сами (правка существующих записей) | exact |
| `docs/adr/0003-chat-model-fts-delivery.md` (§7, §11, новые маршруты и сигнал) | doc | — | сам ADR | exact |

### Дизайн-пакет и пакет чата (Svelte/TS)

| Файл | Роль | Поток данных | Ближайший аналог | Качество |
|---|---|---|---|---|
| `packages/link-design/package.json` | config | — | `packages/design/package.json`, `packages/transport/package.json` | exact |
| `packages/link-design/src/styles/tokens.scss` (генерируется) + `scripts/gen-lk-tokens.mjs` | config/transform | batch | `.planning/phases/46-link-design-gate/prototype/index.html` стр. 15-25 (источник), `ui/scripts/verify-value-map.mjs` | role-match |
| `packages/link-design/src/LkRoot.svelte`, `islandAttrs.ts`, `prefs.ts` | component/utility | transform | `packages/kit/src/stores/theme.svelte.ts` (тема), прототип `.lk-root` | partial |
| `packages/link-design/src/Lk*.svelte` (кнопка, поле, модалка, тост, аватар, значки) | component | — | `packages/kit/src/components/{Button,Input,Modal,Toast}.svelte` (структура, НЕ токены) | role-match |
| `packages/chat/src/types.ts`, `host.ts` | model | request-response | `ui/src/features/requests/chat/api.ts` (обёртка `apiCall`) | role-match |
| `packages/chat/src/policies/*.ts` (даты, группировка, превью, прочтение, слияние черновика, retry) | utility | transform | `ui/src/features/requests/chat/chatDates.ts`, `draftPolicy.ts` | exact |
| `packages/chat/src/stores/conversations.svelte.ts` (+ realtime) | store | event-driven | `ui/src/features/requests/chat/unreadStore.svelte.ts` | exact |
| `packages/chat/src/stores/messages.svelte.ts` (лента, история) | store | CRUD | `unreadStore.svelte.ts` (токен гонок, сброс) | role-match |
| `packages/chat/src/stores/readTracker.svelte.ts` | store | event-driven | нет (IntersectionObserver впервые) | none |
| `packages/chat/src/stores/drafts.svelte.ts` | store | CRUD (дебаунс) | `draftStore.svelte.ts` + `draftPolicy.ts` | role-match |
| `packages/chat/src/stores/pending.svelte.ts` | store | request-response + retry | `pendingStore.svelte.ts` | exact |
| `packages/chat/src/components/*.svelte` (ChatShell, ConversationList/Row, SearchBar, NewChatModal, Feed, MessageGroup, DayDivider, NewDivider, JumpButtons, Composer, ReadOnlyBar) | component | request-response | `ui/src/features/requests/chat/{RequestChat,ChatComposer,ChatPendingMessage,ChatDayDivider,ChatMessage}.svelte` | role-match (облик не переносится) |
| `packages/chat/src/components/MembersPanel.svelte`, `ConversationMenu.svelte` (D-14) | component | CRUD | `ui/src/features/layout/EmployeeLayout.svelte` (ActionMenu), `Modal` kit | partial |

### Интеграция в `ui/`

| Файл | Роль | Поток данных | Ближайший аналог | Качество |
|---|---|---|---|---|
| `ui/src/features/chat/ChatScreen.svelte` | component/page | event-driven | `ui/src/pages/RequestsPage.svelte`, `features/link/LinkPage.svelte` | role-match |
| `ui/src/routes.ts` (`'/chat'` в `routes` и `employeeRoutes`) | route/config | — | тот же файл, стр. 20-52 | exact |
| `ui/src/features/layout/sidebar-config.ts` (пункт «Чат» + `counter`, фильтр `isTauri`) | config | — | тот же файл, стр. 18-37 (`counter: 'requestsUnread'`) | exact |
| `ui/src/features/layout/EmployeeLayout.svelte` (третья вкладка + `UnreadBadge`) | component | — | тот же файл, стр. 160-178 | exact |
| `ui/src/main.ts`, `link-ui/src/main.ts` (импорт `@trackly/link-design/global.scss`) | config | — | `link-ui/src/main.ts` стр. 1 (`@trackly/design/global.scss`) | exact |
| `ui/package.json` (цепочка `lint`), `link-ui/package.json` | config | — | `ui/package.json` стр. 16 | exact |
| Гейты: `ui/scripts/check-chat-{preview,search,feed,read-policy,send,pending,drafts,section}.mjs`, `check-lk-island.mjs`, `check-lk-tokens.mjs` | test/gate | — | `ui/scripts/check-chat-pending-behavior.mjs`, `check-unread-store-behavior.mjs`, `check-workspace-boundaries.mjs` | exact |
| Правки гейтов: `check-workspace-boundaries` ([B7]), `check-employee-routes/tabs/api`, `check-sidebar-active`, `check-page-body`, `check-ws-resync-registry` (`MIN_SUBSCRIBERS`), `check-user-scoped-reset` | gate | — | они сами | exact |

### Link

| Файл | Роль | Поток данных | Ближайший аналог | Качество |
|---|---|---|---|---|
| `link-ui/src/App.svelte` (каркас на `LkRoot`, без `StatusLine`/`LinkLogo`) | component | event-driven | он сам (стр. 1-60) | exact |
| `link-ui/src/components/{ConnectingScreen,SetupScreen,PinMismatchScreen,LoginScreen,OfflineBanner,AccountMenu}.svelte` | component | request-response | они сами (поведение и тексты по 44-UI-SPEC) | exact |
| `link-ui/src/components/AboutModal.svelte` (новый) | component | request-response | `link-ui/src/components/StatusLine.svelte` (копирование диагностики), `ResetEnrollmentModal.svelte` | role-match |
| `link-ui/src/components/{StatusLine,LinkLogo}.svelte` | удаление | — | — | — |
| `link-ui/src/lib/linkInfo.ts` (+ `computer`) | utility | request-response | он сам, стр. 3-30 | exact |
| `link-ui/scripts/check-link-layout.mjs` (+ selftest) | gate | — | он сам, стр. 1-30 | exact |
| `crates/link-app/src/main.rs` (`LinkInfo.computer`, `build_link_info`) | model/utility | transform | он сам, стр. 9-30 | exact |
| `crates/link-app/src/tray.rs` (`MenuItemModel::About`, `ID_ABOUT`, `on_about`) | service | event-driven | он сам, стр. 19-33, 87-100, 205-216 | exact |

### Спека

| Файл | Роль | Аналог |
|---|---|---|
| `.planning/phases/46-link-design-gate/{46-UI-SPEC.md, 46-APPROVAL.md, prototype/index.html, prototype/README.md}`, `scripts/check-prototype.mjs` | doc/gate | сами; порядок двух коммитов — RESEARCH §«Переименование» |

---

## Pattern Assignments

### `migrations/V065__im_client_state.sql` (migration, CRUD)

**Analog:** `migrations/V064__session_epoch.sql` и `migrations/V063__im_rooms.sql`

**Правила V063** (стр. 1-5): только аддитивные изменения, без DROP и перестроек (FK OFF в refinery-транзакции не действует).
```sql
-- Только аддитивные изменения: ALTER ADD COLUMN, CREATE TABLE / INDEX /
-- VIRTUAL TABLE. Ни одного DROP и ни одной перестройки
CREATE TABLE im_pins (
  user_id          INTEGER NOT NULL,
  conversation_id  INTEGER NOT NULL,
  pinned_at_utc    INTEGER NOT NULL,
  PRIMARY KEY (user_id, conversation_id)
);
```
**Последняя строка файла (V064, стр. 16)** — обязательна, иначе красные тесты в ci-full:
```sql
PRAGMA user_version = 65;
```
Таблицы `im_drafts`, `link_user_prefs` — без FK, PK покрывает выборку (как `im_pins`). Тест: добавить строку в `migration_files_end_with_user_version` (`crates/trackly-infra/tests/im_migration.rs`).

---

### `crates/trackly-app/src/http/im.rs` — новые маршруты (controller, request-response)

**Analog:** тот же файл. Хендлер: `session_identity` + делегирование (стр. 128-135, `handler_pin`):
```rust
pub async fn handler_pin(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImPinRequestDto>,
) -> Result<Json<ImPinResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.pin(&who, p.conversation_id, p.pinned).await?))
}
```
Регистрация (стр. 148-159): `.route("/api/v1/im_pin", post(handler_pin))`. Новые: `im_mark_read`, `im_history`, `im_draft_put`, `im_draft_list`, `link_prefs_get`, `link_prefs_set`. Добавить импорты DTO в блок `use crate::dto::im::{...}` (стр. 11-17). `user_id` берётся ТОЛЬКО из сессии, в теле его нет.

---

### `crates/trackly-app/src/services/im_service.rs` — новые методы (service, CRUD)

**Analog (запись, единичная транзакция):** `pin`, стр. 715-751.
```rust
let Some(user_id) = caller.user_id else { return Err(AppError::Forbidden); };
let repo = self.repo.clone();
let now = self.clock.unix_seconds();
self.writer.execute(move |conn| {
    let tx = conn.transaction().map_err(map_rusqlite)?;
    im_ops::require_active_caller_on(&tx, user_id)?;          // ПЕРВОЕ действие (гейт CR-01)
    repo.member_row_on(&tx, conversation_id, user_id)?
        .ok_or(AppError::NotFound { entity: "im_conversation", id: conversation_id })?;
    // ... запись ...
    tx.commit().map_err(map_rusqlite)?;
    Ok(...)
}).await
```
Нечлен → `NotFound` (существование чужой беседы не раскрывается).

**Analog (запись + сигнал после коммита):** `send_request`, стр. 436-453 и `publish_effect`, стр. 458-469:
```rust
// D-04: только после коммита, вне замыкания писателя; при replay — нет.
if let Some(hub) = &self.hub {
    hub.publish(&recipients, ImSignal::Changed { conversation_id, rev: row.rev });
}
```
Для `mark_read`, `draft_put`, `link_prefs_set` публиковать `ImSignal::StateChanged{scope}` так же — после `.await` писателя. Для чтения (`list`, `history`, `draft_list`, `link_prefs_get`) — `spawn_blocking` + `readers.acquire()` (стр. 753-760), без сигнала.

**Монотонный курсор (RESEARCH, Code Examples):** `MAX(last_read_seq, MIN(?3, last_seq))`, вышедший (`left_at_utc IS NOT NULL`) — no-op с возвратом сводки.
**Стирание черновика при отправке:** `DELETE FROM im_drafts` в той же транзакции `send_request` (до `tx.commit()`, стр. ~425).

---

### `crates/trackly-app/src/services/im_hub.rs` — `ImSignal::StateChanged` (pub-sub)

**Analog:** тот же файл, стр. 17-23 и тест 128-134.
```rust
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "type")]
pub enum ImSignal {
    #[serde(rename = "im_changed", rename_all = "camelCase")]
    Changed { conversation_id: i64, rev: i64 },
}
```
Добавить вариант `#[serde(rename = "im_state_changed", rename_all = "camelCase")] StateChanged { conversation_id: Option<i64>, scope: String }` (кадр без тела; текст черновика по сокету не летит). Тест `signal_serializes_exact_json` расширить точным JSON. `ws.rs` (стр. 394-415) сериализует любой `ImSignal` — логику менять не нужно, только комментарий стр. ~45. `Lagged` → `resync_required` уже есть.

---

### `crates/trackly-app/src/dto/im.rs` — новые DTO (model)

**Analog:** стр. 6-60. Все DTO: `#[serde(rename_all = "camelCase")]`, specta не используется (D-02 Ф.43), в `collect_commands!` не регистрировать. Аддитивные поля — с `#[serde(default)]` (как `reply_to_id`, стр. 19-20):
```rust
#[serde(default)]
pub reply_to_id: Option<i64>,
```
Для `im_sync` — `#[serde(default)] pub conversation_ids: Option<Vec<i64>>` в `ImSyncRequestDto` (стр. 52-58).

---

### Реестровые тесты Rust (gate)

**`tests/http_route_parity.rs`** — по записи `Verdict{name, reason}` на каждый новый маршрут (образец стр. 291-300):
```rust
Verdict {
    name: "im_pin",
    reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 47): в десктопе Trackly \
             чат скрыт, команды Tauri нет; личное закрепление беседы (до 10); доступ по членству и роли в беседе",
},
```
**`tests/im_caller_active_gate.rs`** (стр. 17-33): добавить имена в `CALLER_FNS`, поднять `TOTAL`/`CHECKED` (сейчас 13/12). Функции с `caller: &Identity` должны вызывать `require_active_caller_on(` первым действием внутри замыкания; если сервис prefs вынести в отдельный файл, гейт его не увидит — оставить в `im_service.rs`.
**`tests/im_changed_gate.rs`** (стр. 28+): запись в `VERDICTS` `(имя, публикует?, причина)` на каждую функцию с `writer.execute(`; новые методы репозитория — в `REPO_MUTATORS`; публикация строго ПОСЛЕ `.await`.
**Подключение:** `tests/suites/server.rs` стр. 16-45 — `#[path = "../im_x.rs"] mod im_x;` в алфавитном порядке (`autotests = false`, иначе файл молча не запускается).

**Каркас нового теста** — `tests/im_pins.rs`, стр. 1-50: `mod im_support; use im_support::http::post; use im_support::{build_ctx, cookie, ident, last_seq, seed_room, seed_user};`, структура `World`, `seed_user(&ctx, "pn_a", "Иванов И.И.", "employee")`, `post(&w.ctx, "im_pin", ck, json!({...}))`.

---

### `packages/link-design/package.json` (config)

**Analog:** `packages/design/package.json` (wildcard-exports для scss) и `packages/transport/package.json`.
```json
{ "name": "@trackly/design", "private": true, "version": "0.0.0", "type": "module",
  "exports": { "./global.scss": "./src/styles/global.scss", "./tokens": "./src/styles/_tokens.scss" } }
```
Для link-design: `"./global.scss"`, `"./*.svelte"`, `"./*": "./src/*.ts"`. В `ui/package.json` и `link-ui/package.json` — `"@trackly/link-design": "workspace:*"`; `ui` ещё `"@trackly/chat": "workspace:*"`; `pnpm-lock.yaml` коммитится.

---

### `packages/link-design/src/styles/tokens.scss` (config, генерируется)

**Источник — прототип, `index.html` стр. 15-25.** Токены только в селекторах `.lk-root[...]`, ни одного на `:root`:
```css
.lk-root[data-dir="A"][data-theme="light"]{--lk-bg:#FFFFFF;--lk-surface:#FFFFFF;--lk-side:#F2F4F6; ... }
.lk-root[data-theme="light"]{--lk-mention-soft:#FFF3D6; ... --lk-avatar-1:#3D6AA8; ...}
```
3 направления (A, B, V) x 2 темы + общие по теме. Значения заморожены APPROVAL: генератор `scripts/gen-lk-tokens.mjs` + гейт паритета `check-lk-tokens.mjs`; руками не переносить. Hex допустим только в `.scss`, в `.svelte` `<style>` — только `var(--lk-*)` (иначе красный `check-tokens` Rule 2/4).

---

### `packages/link-design/src/LkRoot.svelte`, `islandAttrs.ts`

**Analog (форма чистой функции):** RESEARCH, «Чистая функция атрибутов острова»; тема Trackly — `packages/kit/src/stores/theme.svelte.ts` (`themeStore.resolved`).
```ts
export function islandAttrs(i: { trackly: 'light'|'dark'; linkWindow: 'light'|'dark'; dir: Dir }) {
  return { 'data-theme': i.trackly, 'data-dir': i.dir }; // linkWindow сознательно не используется (DS §12.3)
}
```
Модалки острова портировать ВНУТРЬ `.lk-root`, не в `body`. Перекрыть просачивание `*:focus-visible` из `@trackly/design/global.scss`: `.lk-root *:focus-visible { box-shadow: 0 0 0 2px var(--lk-focus) }`. Имена файлов: `LkButton.svelte`, не `Button.svelte` ([B3] требует ровно один).

---

### `packages/chat/src/policies/*.ts` (utility, transform)

**Analog:** `ui/src/features/requests/chat/chatDates.ts` (чистый TS без импортов, локальное время, стр. 1-50) и `draftPolicy.ts` (стр. 1-9).
```ts
export function timeHHmm(seconds: number): string {
  const d = new Date(seconds * 1000);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}
/** Подряд идущие сообщения одного автора с разницей ≤ 5 минут — одна группа. */
export function sameGroup(prevSeconds: number, nextSeconds: number): boolean {
  return nextSeconds - prevSeconds <= 300;
}
export function restoreText(sent: string, current: string): string {
  if (sent === '') return current;
  if (current === '') return sent;
  return `${sent}\n${current}`;
}
```
Форматы §6.2 («вчера», «пн», «03.12.25») и §7.3 («Среда, 3 декабря») отличаются от `chatDates` заявок — переписать, не копировать молча. Времена IM — секунды unix. Без импортов рун: проверяется рун-харнессом в Node.

---

### `packages/chat/src/stores/conversations.svelte.ts` (store, event-driven)

**Analog:** `ui/src/features/requests/chat/unreadStore.svelte.ts`.

**Шапка и сброс** (стр. 7-47):
```ts
import { onWsEvent, onWsResync } from '@trackly/transport/ws';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
export const unreadStore = $state({ byRequest: {} as Record<number, number>, loaded: false, ... });
let token = 0;
registerUserScopedReset(() => { token += 1; /* clearTimeout */ unreadStore.byRequest = {}; unreadStore.loaded = false; });
```
**Токен против гонок + проверка формы ответа** (стр. 87-120): `const mine = ++token; ... if (mine !== token) return; if (!res || !Array.isArray(res.items)) return;` — при отсутствии маршрута может прийти HTML-строка. Сбой сети не фатален: прежние числа остаются.
**Дебаунс перечитывания** (стр. 123-129): `setTimeout(..., 150)`; для чата 500 мс.
**Подписка** (стр. ~132-): `const off = onWsEvent((ev) => {...})` + `onWsResync(...)` в ТОМ ЖЕ файле (гейт `check-ws-resync-registry`; `MIN_SUBSCRIBERS = 14` поднять). Union `WsEvent` не расширять — IM-кадры приводить к типу вручную (RESEARCH, Code Examples). Пакет `@trackly/chat` вызывает сеть через `ChatHost.call(name, args)`, а не импортом `apiCall`.
**Счёт непрочитанного — только серверный** (`unreadCount` из `im_list`); клиент не считает.

---

### `packages/chat/src/stores/pending.svelte.ts` (store, request-response + retry)

**Analog:** `ui/src/features/requests/chat/pendingStore.svelte.ts` (стр. 1-70) + `packages/transport/src/sendWithRetry.ts`.
```ts
export interface PendingMessage { clientMsgId: string; text: string; status: 'sending' | 'failed'; createdAtUtc: number; /* + conversationId */ }
const outcome = await sendWithRetry(() => chat.send(requestId, text, draftIds, clientMsgId), opts?.sleep ? { sleep: opts.sleep } : {});
// сетевой сбой -> setStatus(id,'failed'); доменный отказ -> removeItem
```
Один `clientMsgId` на все попытки (`newClientId()`, формат `^[A-Za-z0-9_-]{1,64}$`). Отличия Ф.48: `delaysMs` длинный `[1000,2000,4000, 8000x7]` (~63 с, D-11), прерываемый `sleep` (будить на `online`/`onWsResync`), запись в `localStorage` `trackly:chat:pending:<userId>` ДО сетевого вызова (D-12), `reconcile` по `clientMsgId` против первой загрузки беседы (`isOwn && clientMsgId`), иначе `restoreText` в черновик. Коды 400/403/404 — сразу «Не отправлено». `sendWithRetry` принимает `sleep` и `delaysMs` (стр. 40-65).

---

### `packages/chat/src/stores/drafts.svelte.ts` (store, CRUD с дебаунсом)

**Analog:** `ui/src/features/requests/chat/draftStore.svelte.ts` (стр. 1-60): состояние в сторе, а не в компоненте; привязка к ключу беседы; `registerUserScopedReset(() => { clearDraft(); ... })`; идемпотентная запись в `$state` («запись нового пустого массива будила подписчиков и зацикливала эффекты», стр. 36-39). Новое: дебаунс ~500 мс на `im_draft_put`, локальная копия `trackly:chat:draft:<userId>` до успеха записи (D-03), стирание всех локальных копий в сброс при смене пользователя (НЕ при первой загрузке страницы). Правило Pitfall 7: для открытой беседы серверная версия в редактор не попадает; эффекты, пишущие в `$state`, — через `untrack` (пример `ChatComposer.svelte` стр. 56-60).

---

### `packages/chat/src/components/*.svelte` (component)

**Analog:** `ui/src/features/requests/chat/ChatPendingMessage.svelte` (стр. 1-40): интерполяция текста без `{@html}`, статусные подписи «Отправляется…» / «Не отправлено» + «Повторить», `role="status"`. `ChatComposer.svelte` (стр. 1-60): `Props` через `$props()`, `textarea` в `$state`, счётчик длины, `untrack` для эффектов. Отличия: внутри острова запрещены `var(--tr-*)` и `@trackly/kit/components/*` ([B7]); `Enter` не отправляет при `event.isComposing`; Shift+Enter — перевод строки. Кнопки `Повторить · Удалить` по UI-SPEC §7.1. Выпадающие списки — свой Dropdown, не нативный `<select>`. Файл `*Page.svelte` без `<PageBody` — красный `check-page-body`; называть `ChatScreen.svelte`.

---

### `ui/src/features/chat/ChatScreen.svelte` (component, event-driven)

**Analog:** `ui/src/pages/RequestsPage.svelte` и `ui/src/features/link/LinkPage.svelte` (импортируются в `routes.ts` стр. 12). Тонкая обвязка: `setChatHost({...})` (адаптер на `apiCall`), `<LkRoot dir={prefs.direction} theme={themeStore.resolved}>`, подключение WS. Лента занимает всю область без отступов — по `app_shell_scroll_pattern` (`height:100%`, `min-height:0`, внутренний скролл).

---

### `ui/src/routes.ts` (route)

**Analog:** тот же файл, стр. 20-52 (импорт страницы вверху, запись в `routes` и `employeeRoutes`):
```ts
export const employeeRoutes = {
  '/': RequestsPage, '/requests': RequestsPage, '/devices': EmployeeDevicesPage,
  '/access-denied': AccessDenied, '*': AccessDenied,
} as const;
```
Добавить `'/chat': ChatScreen` в оба набора, `'*'` остаётся последней (`[R4]`). В десктопе (`isTauri`) маршрут → `NotFound`.

---

### `ui/src/features/layout/sidebar-config.ts` (config)

**Analog:** тот же файл, стр. 5-37.
```ts
{ kind: 'item', route: '/requests', label: 'Заявки', phase: 6, counter: 'requestsUnread' },
```
Добавить `counter: 'chatUnread'` в тип (стр. 11) и пункт «Чат» после «Заявок» (A10), без `roles` (виден всем). Обновить комментарий «PINNED: 14 items + 4 dividers» (стр. 15; его держит `check-groups-section`). Фильтр `isTauri` — в `getVisibleItems` (стр. 41-48), `isTauri` из `@trackly/transport/transport.svelte`.

---

### `ui/src/features/layout/EmployeeLayout.svelte` (component)

**Analog:** тот же файл, стр. 160-178:
```svelte
<a href="#/requests" class="tab"
   use:active={{ path: sidebarActivePattern('/requests'), className: 'is-active' }}
   aria-current={requestsCurrent ? 'page' : undefined}>
  <span>Заявки</span>
  <UnreadBadge count={unreadStore.requestsWithUnread} label="Заявок с непрочитанным" />
</a>
```
Третья вкладка «Чат» + `UnreadBadge` по сумме `unreadCount`. Правки гейтов: `check-employee-tabs` (`MIN_TABS`, [T1] порядок href, [T3] бейдж у «Заявок»/«Чата»), `check-employee-routes` (`EXPECTED` стр. 33-39 + `IMPORTS` стр. 40-44), `check-employee-api` + фикстура `employee-allowed-commands.json`.

---

### Поведенческие гейты `ui/scripts/check-chat-*.mjs` (gate)

**Analog:** `ui/scripts/check-chat-pending-behavior.mjs` (стр. 1-60) и `_rune-harness.mjs`.
```js
import { gateMain, SRC, installHarness, srcUrl, pkgUrl } from './_rune-harness.mjs';
const STUBS = { './api': `export const chat = { send: (...a) => globalThis.__h.send(...a), ... };` };
async function runCases(overrides) {
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const st = await import(srcUrl(PS));
```
Исполняется НАСТОЯЩИЙ стор; заглушены только сеть/ws; `sleep` инжектируется; `--selftest` строит мутанты по исходнику (якорь встречается ровно один раз). `inRoots` в харнессе уже покрывает `packages/*/src`. Каждый новый гейт — в цепочку `lint` (`ui/package.json` стр. 16; пара `--selftest && ...`), иначе красный `check-lint-selftest-wiring`. Прогонять под Node 20 (`~/.nvm/versions/node/v20.11.0/bin/node`). Фикстуры `ui/scripts/fixtures/chat-*/cases.json` — вымышленные ФИО.

---

### `ui/scripts/check-workspace-boundaries.mjs` — добавить [B7]

**Analog:** тот же файл, шапка стр. 1-40 (правила [B0]-[B6]; мутанты selftest на временной копии дерева, якорь ровно один раз, стр. ~269-278 `'второй Button.svelte [B3]'`). [B7]: в `packages/chat/src` и `packages/link-design/src` нет `var(--tr-` и `@trackly/kit/components/`; добавить мутанты.

---

### `link-ui/src/App.svelte` и служебные экраны (component)

**Analog:** сам `App.svelte` (стр. 1-60): `onMount(() => void linkStore.init())`, `screenFor(st)`, ветки `{#if screen === 'shell' ...}{:else if st.kind === 'needs_setup'}...`. Сохранить ветвление и тексты (`44-UI-SPEC` §6-§7), заменить корень на `<LkRoot dir="A" theme={...}>`, убрать `<LinkLogo/>`, `<StatusLine/>`, `<footer>`; `Tabs`/`ThemeSwitcher` из kit рисуют `--tr-*` — заменить на `Lk*`. `link-ui/src/main.ts` — добавить `import '@trackly/link-design/global.scss'` (сейчас стр. 1 `@trackly/design/global.scss`). Webview без сети (ADR 0002): никаких `fetch(`, `{@html`, `WebSocket` ([L4]).

**`check-link-layout.mjs`:** правило [L1] закрепляет старый облик (`LinkLogo`, `Tabs «Чат»`, `<aside`, `<main`, заглушка, `StatusLine`) — переписать правила и мутанты selftest в том же плане, что `App.svelte`. [L2] размеры окна, [L3] права `capabilities/main.json` не менять.

---

### `link-ui/src/components/AboutModal.svelte` (component, request-response)

**Analog:** `link-ui/src/components/StatusLine.svelte` (стр. 1-30):
```svelte
let info = $state<LinkInfo | null>(null);
onMount(async () => { info = await loadLinkInfo(); });
async function copy() {
  try { await navigator.clipboard.writeText(text); } catch { /* буфер недоступен — молча */ }
}
```
и `link-ui/src/lib/linkInfo.ts` (`loadLinkInfo` через `invoke('link_info')`, вне Tauri — `null`). Расширить `LinkInfo` полем `computer`. Тексты и состав полей — `46-UI-SPEC` §11.2; «Скопировано» на 2 с. Слов «канал», «стабильный», «тестовый», «beta», «test» нет (`check-link-no-channel-words.mjs`). Открытие: `AccountMenu` + Tauri-событие `link-open-about` (по образцу `link-event`).

---

### `crates/link-app/src/main.rs` и `tray.rs` (utility / event-driven)

**Analog `main.rs` стр. 9-30:** `pub struct LinkInfo { version, webview, install_path }` и чистая `build_link_info(version, webview, exe)`. Добавить `pub computer: String` (Windows `COMPUTERNAME`, иначе `HOSTNAME`/пусто; `enroll.rs:47` уже читает `COMPUTERNAME`), обновить тесты `build_link_info`. `link_commands.json` не меняется (команда та же).

**Analog `tray.rs`:** `enum MenuItemModel` (стр. 32-40), `const ID_OPEN/ID_LOGOUT/ID_QUIT` (стр. 19-21), `menu_model` (стр. 87-100), `on_menu_event` (стр. 211-214):
```rust
.on_menu_event(move |app, event| match event.id().as_ref() {
    ID_OPEN => (on_open)(app),
    ID_LOGOUT => (handlers.on_logout)(app),
    ID_QUIT => (handlers.on_quit)(app),
```
Добавить `MenuItemModel::About`, `ID_ABOUT`, `TrayHandlers.on_about` (стр. 105-107). Порядок: `Открыть · — · статус · — · О программе · — · [Выйти · —] · Закрыть`. Править тесты `connected_menu_matches_ui_spec`, `no_autostart_item_in_any_menu`.

---

## Shared Patterns

### Авторизация нового серверного маршрута
**Источник:** `crates/trackly-app/src/http/im.rs` стр. 128-135 + `im_ops.rs::require_active_caller_on` (стр. 55-69).
**Применять:** все новые `im_*`/`link_prefs_*` хендлеры и методы сервиса. `session_identity(&session)`, затем `caller.user_id` из `Identity` (нет — `Forbidden`; десктопный «Администратор» без `user_id` получает 403), внутри замыкания первым — `require_active_caller_on(&tx, user_id)`, членство — `member_row_on` (иначе `NotFound`). `userId` в теле запросов отсутствует.

### Публикация сигнала после коммита
**Источник:** `im_service.rs` стр. 436-469 (`hub.publish` вне замыкания писателя, `publish_effect`).
**Применять:** `mark_read`, `draft_put`, `link_prefs_set`, стирание черновика в `send_request`. Позиционный гейт `im_changed_gate` краснеет при публикации внутри замыкания или до `.await`.

### Сброс клиентского состояния при смене пользователя
**Источник:** `packages/kit/src/stores/userScoped.svelte.ts` стр. 14-35; применение — `unreadStore.svelte.ts` стр. 31-43.
**Применять:** каждый стор `packages/chat/src/stores/*` (гейт [A] `check-user-scoped-reset`), плюс стирание `localStorage` ключей `trackly:chat:*:<userId>` в том же сбросе.

### Подписка на WebSocket
**Источник:** `unreadStore.svelte.ts` (`onWsEvent` + `onWsResync` в одном файле), `packages/transport/src/ws.ts` стр. 131, 143.
**Применять:** `conversations.svelte.ts` и любой стор, слушающий `im_changed`/`im_state_changed`. Реакция на `im_changed` — всегда перечитать сводку (не отбрасывать по `rev`, GWR-01); `onWsResync` — тихая догрузка, не трогает несохранённый ввод.

### Идемпотентная отправка
**Источник:** `packages/transport/src/sendWithRetry.ts` (`sendWithRetry`, `newClientId`, `isNetworkFailure`, `RETRYABLE_CODES`), паттерн очереди — `pendingStore.svelte.ts`.
**Применять:** отправка сообщений в чате; один `clientMsgId` на все попытки, сервер отвечает `replay:true` вместо дубля.

### Структура новых тестов и гейтов
- Rust: `tests/im_pins.rs` (каркас `world()`, `post`, вымышленные имена) + строка `#[path]` в `tests/suites/server.rs`.
- JS: `ui/scripts/check-chat-pending-behavior.mjs` (рун-харнесс, заглушки, `--selftest`) + запись в цепочку `lint`.
- Любая правка реестра (маршруты, сигналы, `CALLER_FNS`, `MIN_SUBSCRIBERS`, `EXPECTED` маршрутов сотрудника, фикстура команд сотрудника) делается В ТОМ ЖЕ плане, что и код, иначе красный CI на границе волны.

### Приватность
**Источник:** `CLAUDE.md` §Constraints. Во всех фикстурах/тестах/UAT-чеклистах только вымышленные ФИО; в тексте артефактов не цитировать реальные данные; перед коммитом — `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256`.

## No Analog Found

| Файл | Роль | Поток | Причина |
|---|---|---|---|
| `packages/chat/src/stores/readTracker.svelte.ts` | store | event-driven | `IntersectionObserver`/`hasFocus()` в проекте не используются; опираться на RESEARCH Pattern 3 и чистую `readDecision(visibleRatio, dwellMs, visible, focused)`; поведение проверять живьём |
| Якорение прокрутки ленты (в `Feed.svelte`) | component | streaming | Ручное сохранение `scrollHeight`/`scrollTop` в проекте не встречается; RESEARCH Pattern 5 |
| `check-lk-island.mjs` (структурный гейт острова) | gate | — | Нет jsdom/Playwright; ближайшие по духу — `check-print-isolation.mjs`, `check-modal-isolation.mjs` (скан исходников), но правила острова новые |
| `packages/link-design/src/icons/`, три значка | asset | — | Берутся из прототипа (`logo-1/2/3`), в коде аналога нет |
| `im_history` с `left_view` (вышедший участник) | repository | CRUD | `left_view_rows_on` в `im_sqlite.rs` приватный и фильтрует по `rev`, не по `seq`; расширять с мутационными тестами (самая рискованная серверная часть) |
| Генератор токенов `scripts/gen-lk-tokens.mjs` | script | batch | Ближайший — `ui/scripts/verify-value-map.mjs`; генерации SCSS из HTML-прототипа нет |

## Metadata

**Analog search scope:** `crates/trackly-app/{src,tests}`, `crates/trackly-infra`, `crates/link-app/src`, `migrations/`, `packages/*`, `ui/src/{features,routes.ts}`, `ui/scripts`, `link-ui/{src,scripts}`, прототип Фазы 46
**Files scanned:** ~45 (прочитано выборочно, крупные файлы — через grep + диапазоны)
**Pattern extraction date:** 2026-12-08
