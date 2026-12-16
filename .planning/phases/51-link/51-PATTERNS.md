# Фаза 51: Link — чат и уведомления - Карта паттернов

**Составлено:** 2026-12-16
**Файлов проанализировано:** 31 (новые и изменяемые)
**Аналоги найдены:** 28 / 31 (3 без прямого аналога: окно уведомления Link, рендер значков из масок, звук)

Примеры текстов — только вымышленные («Иванов И.И.», «Петров П.П.»). Реальные данные организации в файл не копировались.

## Классификация файлов

| Новый / изменяемый файл | Роль | Поток данных | Ближайший аналог | Качество совпадения |
|---|---|---|---|---|
| `crates/link-app/src/api_proxy.rs` (+ `link_api` в `commands.rs`) | controller (прокси) | request-response | `crates/link-app/src/commands.rs` (`link_get_prefs`, `fetch_prefs`) + `http_client.rs` (`post_json`, `api_error`) | role-match |
| `crates/link-app/src/att_protocol.rs` | service (URI-схема) | file-I/O, request-response | `crates/trackly-app/src/attachments_protocol.rs` | exact (по форме), другой источник байтов |
| `crates/link-app/src/notify.rs` | service (окно) | event-driven | `crates/link-app/src/tray.rs` (`toggle_main_window`) + `window_policy.rs` | partial |
| `crates/link-app/src/badge_icons.rs` | utility | transform | `crates/link-app/src/tray.rs` (`icon_bytes`, `load_icon`) | partial |
| `crates/link-app/src/tray.rs` (изменить) | utility | event-driven | он сам: `icon_kind_for`, `tooltip_for` | exact |
| `crates/link-app/src/window_policy.rs` + `main.rs` (изменить, overlay/skip_taskbar) | config | event-driven | они сами | exact |
| `crates/link-app/capabilities/notify.json` | config | — | `crates/link-app/capabilities/main.json` | exact |
| `crates/link-app/src/ws_client.rs` / `connection.rs` (`clock_gap`) | utility | event-driven | `ws_client.rs` (сторож) | role-match |
| `crates/link-app/tests/api_proxy.rs` | test | request-response | `crates/link-app/tests/link_prefs.rs`, `connection_loop.rs` | role-match |
| `crates/link-app/tests/fixtures/link_commands.json` + `COMMAND_NAMES` + `generate_handler!` | config | — | они сами, `tests/commands_contract.rs` | exact |
| `migrations/V068__link_notify_prefs.sql` | migration | CRUD | `migrations/V065__im_client_state.sql` | exact |
| `migrations/V069__im_mentions_reaction_unread.sql` | migration | CRUD | `migrations/V065__im_client_state.sql`, `V067__im_message_ops.sql` | exact |
| `crates/trackly-infra/tests/im_notify_migration.rs` | test | CRUD | `crates/trackly-infra/tests/link_migration.rs` | exact |
| `crates/trackly-infra/src/repos/im_ops.rs` (`mute_set_on`, упоминания, реакции, prefs) | model/repo | CRUD | `prefs_set_on` (:826), `react_on` (:1100) | exact |
| `crates/trackly-infra/src/repos/im_sqlite.rs` (счёт упоминаний) | model/repo | CRUD | `unread_count_on` (:545) | exact |
| `crates/trackly-app/src/services/im_service.rs` (`mute`, `reactions_seen`, расширение `link_prefs_set`) | service | CRUD + pub-sub | `link_prefs_set` (:2012), `mark_read` (:2217), `hide` (:2051) | exact |
| `crates/trackly-app/src/http/im.rs` (маршруты) | controller | request-response | `handler_link_prefs_set` (:261), `.route(...)` (:310-324) | exact |
| `crates/trackly-app/src/dto/im.rs` (поля DTO) | model | transform | существующие DTO в том же файле | exact |
| `crates/trackly-app/tests/im_mute.rs`, `im_mentions.rs`, `im_reaction_unread.rs` | test | request-response | `tests/link_prefs.rs`, `tests/chat_mute.rs` | exact |
| `crates/trackly-app/tests/im_changed_gate.rs` (дополнить `VERDICTS`) | test (гейт) | — | он сам (:32) | exact |
| `packages/transport/src/client.ts` (`setApiTransport`) | provider/hook | request-response | `setApiHooks` (client.ts:15-17) | exact |
| `packages/attachments/src/host.ts` (расширение) | provider/hook | file-I/O | `packages/chat/src/host.ts` | exact |
| `packages/chat/src/policies/notify*.ts` (`decideNotify`, `summarize`) | utility | transform | `packages/chat/src/policies/conversationMenu.ts`, `readDecision.ts` | role-match |
| `packages/chat/src/policies/conversationMenu.ts` (пункт «Заглушить») | utility | transform | он сам | exact |
| `packages/chat/src/stores/conversations.svelte.ts` (`unreadTotal` -> число бесед) | store | event-driven | он сам (:61) | exact |
| `packages/chat/src/toast.svelte.ts` (тост о сообщении) | store | event-driven | он сам | exact |
| `packages/link-design/src/prefs.ts` + `link-ui/src/lib/linkPrefs.ts` (расширить) | model/store | CRUD | они сами | exact |
| `link-ui/src/lib/notifier.svelte.ts`, `chatHost.ts` | provider | event-driven | `ui/src/features/requests/chat/chatNotifications.svelte.ts` | role-match |
| `link-ui/notify.html` + `link-ui/src/notify/*` | component | event-driven | `packages/link-design/src/LkToast.svelte` | partial |
| `link-ui/src/components/SettingsModal.svelte` | component | CRUD | `link-ui/src/components/AboutModal.svelte` + `LkModal.svelte` | role-match |
| `link-ui/src/App.svelte` (подключение пакетов) | component | event-driven | он сам | exact |
| `ui/src/features/chat/chatBadge.svelte.ts`, `ChatScreen.svelte` (браузерные тосты, заголовок вкладки) | provider | event-driven | `chatNotifications.svelte.ts` + `$lib/platform/systemNotify.ts` | exact |
| `ui/scripts/check-chat-notify-policy.mjs`, `check-chat-browser-notify.mjs`, `check-link-prefs-mirror.mjs` | test (гейт) | transform | `ui/scripts/check-chat-notify-behavior.mjs` | exact |
| `scripts/gen-link-sounds.mjs` + звуки | utility | file-I/O | нет | нет аналога |

## Назначение паттернов

### `crates/link-app/src/api_proxy.rs` + команда `link_api` (controller, request-response)

**Аналог:** `crates/link-app/src/commands.rs` (адаптер над `Runtime`) и `crates/link-app/src/http_client.rs`.

**Импорты** (commands.rs:6-15):
```rust
use link_proto::InviteCode;
use serde::Serialize;
use tauri::State;
use crate::runtime::Runtime;
use crate::state::{CmdErrorCode, LinkCmdError, LinkEvent};
```

**Образец «команда -> LinkHttp -> ответ»** (commands.rs:181-199):
```rust
pub async fn fetch_prefs(http: &crate::http_client::LinkHttp) -> LinkPrefs {
    match http
        .post_json::<_, serde_json::Value>("/api/v1/link_prefs_get", &serde_json::json!({}))
        .await { Ok(v) => normalize_prefs(&v["direction"], &v["icon"]), Err(_) => LinkPrefs::default() }
}
#[tauri::command]
pub async fn link_get_prefs(rt: State<'_, Runtime>) -> Result<LinkPrefs, ()> {
    Ok(match rt.session().await { Some(s) => fetch_prefs(&s.http).await, None => LinkPrefs::default() })
}
```

**Ошибки (важно):** `http_client.rs:277-293` `api_error` читает только `code`/`message` и теряет `details` — для прокси нужен вариант, возвращающий статус и сырое JSON-тело ошибки (клиенты чата читают `details`). Таймаут `REQUEST_TIMEOUT = 10 s` (http_client.rs:17) для загрузки файлов надо переопределять на запрос (прецедент: `get_stream(.., total_timeout)`, :178).

**Allowlist** (эскиз из RESEARCH, копировать почти дословно): regex имени `^[a-z0-9_]+$`, префиксы `im_`, `link_prefs_`, `attachments_` (без админских).

**Журнал:** `tracing` в `commands.rs` запрещён гейтом `commands_do_not_return_secrets` (commands.rs:214 комментарий). Прокси в отдельном `api_proxy.rs` тоже не логирует тела и пути.

**Контракт команд (3 места сразу):** добавить имя в `COMMAND_NAMES` (commands.rs:19-33), в `generate_handler![...]` (main.rs:70-83) и в `tests/fixtures/link_commands.json`. Тест `commands_contract.rs:28-40` сверяет все три.

---

### `crates/link-app/src/att_protocol.rs` (service, file-I/O)

**Аналог:** `crates/trackly-app/src/attachments_protocol.rs`.

**Строгий парсер пути** (:26-47) — копировать целиком вместе с тестом `parse_uri_accepts_only_id_and_kind` (список отвергаемых путей: `/x/file`, `/12/file/`, `//file`, `/-1/file`, `/12%2F../file`, 20-значный id):
```rust
pub fn parse_uri(path: &str) -> Result<(i64, ReadKind), ()> {
    let rest = path.strip_prefix('/').ok_or(())?;
    let mut parts = rest.split('/');
    let id_s = parts.next().ok_or(())?;
    let kind_s = parts.next().ok_or(())?;
    if parts.next().is_some() { return Err(()); }
    if id_s.is_empty() || id_s.len() > 18 || !id_s.bytes().all(|b| b.is_ascii_digit()) { return Err(()); }
    ...
}
```
**Заголовки ответа** (`content_disposition`, `safe_mime`, `build_response`, `status_response` :53-130) — копировать: `nosniff`, `Access-Control-Allow-Origin: *`, `private, no-store` / `private, max-age=3600` для thumb.

**Регистрация** (trackly-app/src/main.rs:215-219):
```rust
.register_asynchronous_uri_scheme_protocol("trackly-att", |uri_ctx, request, responder| { ... handle(app_ctx, request, responder); })
```
Отличие Link: вместо `AttachmentService::open_for_read` байты берутся у `LinkHttp` (`GET /api/v1/attachments/{id}/file|thumb`), ошибки HTTP -> 404/403/500 как в `error_response` (:134). Обработчик: `tauri::async_runtime::spawn` + `responder.respond(...)` (:160-168).

**CSP** `crates/link-app/tauri.conf.json:27`: добавить `trackly-att:` и `http://trackly-att.localhost` в `img-src`/`connect-src` (сейчас `img-src 'self' data:`).

---

### `crates/link-app/src/notify.rs` (окно уведомления; service, event-driven)

**Аналога окна нет** (см. «Аналог не найден»). Копировать стиль: чистые функции + тонкая обёртка Tauri, как `tray.rs` (шапка :1-6: «Решения чистые и тестируются на macOS; живое поведение — UAT»).

**Образец работы с окном** (tray.rs:192-206):
```rust
pub fn toggle_main_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else { return; };
    ...
    let _ = window.unminimize(); let _ = window.show(); let _ = window.set_focus();
}
```
Для окна уведомления `set_focus()` НЕ вызывать (только `show()`).

**Чистая геометрия** `place(work_area, scale, w, h, margin) -> (x, y)` — эскиз в RESEARCH «Code Examples»; тесты таблицей (панель снизу/сверху/слева, DPI 100/150/200%) по образцу табличных тестов `tray.rs` (модульные тесты ниже :240).

**Разрешения:** новый `capabilities/notify.json` по образцу `capabilities/main.json`:
```json
{ "$schema": "../gen/schemas/desktop-schema.json", "identifier": "main",
  "description": "...", "windows": ["main"], "permissions": ["core:default", ...] }
```
(для `notify`: `identifier: "notify"`, `windows: ["notify"]`, только `core:default`).

---

### `crates/link-app/src/tray.rs` (изменить) и `badge_icons.rs` (utility, transform)

**Аналог:** `tray.rs`.

**Расширять существующие чистые функции** (tray.rs:25-61):
```rust
pub enum IconKind { Normal, Gray }            // добавить Dot (есть непрочитанное)
pub fn tooltip_for(state: &LinkState) -> &'static str   // сигнатура станет tooltip_for(state, unread_convs) -> String
pub fn icon_kind_for(state: &LinkState) -> IconKind
```
Подсказка возвращает `&'static str` — с числом бесед нужен `String`; тест склонения 1/2/5/11/21 по образцу существующих тестов подсказки.

**Статические иконки** (:116-132) `include_bytes!` + `icon_bytes(kind)` по ОС — этот механизм заменяется/дополняется рендером `badge_icons::render(shape, color, state, size) -> RGBA` (`Image::new_owned`). macOS: оставить `set_icon_with_as_template` и `IS_TEMPLATE_ICON` (:136).

**Не терять:** `build_tray` (:210-240) — менять только источник иконки; клик `toggle_main_window`.

---

### `crates/link-app/src/window_policy.rs` + `main.rs` (изменить; overlay)

**Аналог:** они же. `skip_taskbar(tray_available)` (window_policy.rs:~30) и `main.rs:101` `w.set_skip_taskbar(skip_taskbar(tray_available))`. Для overlay (D-24) нужно решение A10 RESEARCH: показывать кнопку, пока окно открыто. Менять через чистую функцию в `window_policy.rs` с тестом (по образцу `close_action`/`skip_taskbar`), потому что решение чистое и тестируется на macOS. Требует подтверждения пользователя (Ф.44 D-20).

---

### `migrations/V068__*.sql`, `V069__*.sql` (migration, CRUD)

**Аналог:** `migrations/V065__im_client_state.sql` (целиком, 30 строк).

**Копировать форму:**
```sql
-- V065: ... (Phase 48, ...).
-- Только аддитивные изменения (без DROP и перестроек: PRAGMA foreign_keys = OFF
-- внутри refinery-транзакции не действует). Все метки времени - unix-секунды.
CREATE TABLE link_user_prefs (
  user_id         INTEGER PRIMARY KEY,
  direction       TEXT    NOT NULL DEFAULT 'A' CHECK (direction IN ('A', 'B', 'V')),
  icon            INTEGER NOT NULL DEFAULT 3 CHECK (icon BETWEEN 1 AND 3),
  updated_at_utc  INTEGER NOT NULL
);
ALTER TABLE im_members ADD COLUMN last_read_at_utc INTEGER NULL;
PRAGMA user_version = 65;
```
Для V068: `ALTER TABLE link_user_prefs ADD COLUMN theme/notif_* ... DEFAULT ... CHECK (...)`; V069: `CREATE TABLE im_mentions`, `im_reaction_unread` без FK (как `im_drafts`, `im_pins`). **Последняя строка обязана быть `PRAGMA user_version = 68;` / `69;`** (урок V050).

**Тест миграции:** `crates/trackly-infra/tests/link_migration.rs` (:1-30): `migrations::run_up_to(&mut conn, N)`, `apply_writer_pragmas`, проверки «последняя строка файла — user_version» и аддитивности.

---

### `crates/trackly-infra/src/repos/im_ops.rs` (repo, CRUD)

**Аналог:** `prefs_set_on` (:826-860) для расширения prefs; `react_on` (:1100-1150) для учёта непрочитанных реакций.

**Паттерн prefs (белый список + частичная запись):**
```rust
pub fn prefs_set_on(conn: &Connection, user: i64, direction: Option<&str>, icon: Option<i64>, now: i64) -> Result<(), AppError> {
    if let Some(d) = direction { if !PREF_DIRECTIONS.contains(&d) { return Err(validation("direction", "Недопустимое направление")); } }
    let (cur_dir, cur_icon) = prefs_get_on(conn, user)?;
    conn.execute("INSERT INTO link_user_prefs (...) VALUES (...) ON CONFLICT (user_id) DO UPDATE SET ...", params![...])?;
```
Сигнатура уже растёт (direction, icon): при добавлении 6 полей заменить позиционные аргументы структурой `PrefsPatch`. `prefs_get_on` возвращает `(String, i64)` и без строки даёт умолчания — расширить так же (умолчания в коде + `DEFAULT` в миграции).

**Реакции:** в `react_on` после `if exists == present { return ... changed: false }` стоят `snapshot_message_revision_on`, `bump_last_seq_on`, `UPDATE im_messages SET rev`. Вставка/удаление строки `im_reaction_unread` — после этого блока, в той же транзакции. Автор реакции не уведомляется о своих (`user_id != автор`).

---

### `crates/trackly-infra/src/repos/im_sqlite.rs` (счёт упоминаний)

**Аналог:** `unread_count_on` (:545-561). `unreadMentionCount` считать теми же условиями (`kind='text'`, чужой автор, `seq > last_read_seq`, `seq >= visible_from_seq`, `deleted_at_utc IS NULL`) плюс `JOIN im_mentions`/ответ-мне через `reply_to_id`.
```rust
"SELECT COUNT(*) FROM im_messages WHERE conversation_id = ?1 AND kind = 'text' \
 AND author_user_id IS NOT NULL AND author_user_id <> ?2 \
 AND seq > ?3 AND seq >= ?4 AND deleted_at_utc IS NULL"
```

---

### `crates/trackly-app/src/services/im_service.rs` (`mute`, `reactions_seen`, `link_prefs_set`)

**Аналог:** `link_prefs_set` (:2012-2047) — «писатель -> публикация только себе»; `mark_read` (:2217-2270) — «проверка членства в транзакции + сигнал после `.await`».

**Паттерн мутации с сигналом** (:2037-2046):
```rust
if let Some(hub) = &self.hub {
    hub.publish(&[user_id], ImSignal::StateChanged { conversation_id: None, scope: "prefs".to_string() });
}
```
**Паттерн проверки доступа** (:2224-2245):
```rust
let Some(user_id) = caller.user_id else { return Err(AppError::Forbidden); };
... self.writer.execute(move |conn| {
    let tx = conn.transaction().map_err(map_rusqlite)?;
    im_ops::require_active_caller_on(&tx, user_id)?;
    repo.member_row_on(&tx, conversation_id, user_id)?.ok_or(AppError::NotFound { entity: "im_conversation", id: conversation_id })?;
    ...
    tx.commit().map_err(map_rusqlite)?;
```
Сигнал публикуется ПОСЛЕ `.await` писателя (позиционный гейт). `user_id` берётся только из сессии, не из тела.

**Гейт:** каждая новая функция с `writer.execute(` обязана попасть в `VERDICTS` (`tests/im_changed_gate.rs:32`), форма: `("mute", true, "причина")`.

---

### `crates/trackly-app/src/http/im.rs` (controller, request-response)

**Аналог:** :253-267 и :310-324.
```rust
pub async fn handler_link_prefs_set(...) -> Result<Json<LinkPrefsDto>, AppError> { ... ctx.im.link_prefs_set(&who, &p).await?)) }
.route("/api/v1/im_mark_read", post(handler_mark_read))
.route("/api/v1/link_prefs_set", post(handler_link_prefs_set))
```
Новые маршруты (`im_mute`, `im_reactions_seen`, `im_reactions_unread`) регистрировать также в `tests/http_route_parity.rs` и `tests/im_http.rs` (перечень имён), иначе `spa_fallback` молча отдаст `index.html` 200.

---

### `crates/trackly-app/tests/im_mute.rs`, `im_mentions.rs`, `im_reaction_unread.rs` (test)

**Аналог:** `tests/link_prefs.rs`.
```rust
mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, cookie_without_user, seed_user};
struct World { ctx: AppCtx, _dir: tempfile::TempDir, ck_a: String, ck_b: String }
let a = seed_user(&ctx, "lp_a", "Иванов И.И.", "employee").await;
let (st, body) = post(&w.ctx, "link_prefs_get", &w.ck_a, json!({})).await;
```
Атрибут `#[tokio::test(flavor = "multi_thread", worker_threads = 4)]`. Для чужой беседы — 404 по образцу `mark_read`. Оставить вымышленные имена.

---

### `packages/transport/src/client.ts` (`setApiTransport`)

**Аналог:** `setApiHooks` в том же файле (:15-17) и ветка Tauri (:42-60).
```ts
let hooks: ApiHooks = {};
export function setApiHooks(next: ApiHooks): void { hooks = next; }
...
if (isTauri) {
  const { invoke } = await import('@tauri-apps/api/core');
  try { return await invoke<R>(name, args); } catch (e) { const err = parseAppError(e); ... }
```
Подмена: внедряемый `tauriInvoke` (по умолчанию прежний `invoke(name, args)`), для Link — `invoke('link_api', { name, args })`. Разбор ошибок и хуки 401/403 остаются как есть. Звено «код Rust -> строка» держит `check-transport-tauri.mjs` — обновить вместе.

---

### `packages/attachments/src/host.ts` (provider/hook)

**Аналог:** `packages/chat/src/host.ts` (внедряемый интерфейс, `setChatHost`/`getChatHost`, необязательные методы `?`).
```ts
export interface ChatHost { call(name: string, args: object): Promise<unknown>; userId(): number | null; now(): number; onUnauthorized?(): void; openPath?(path: string): void; openPathLabel?: string; isAdmin?(): boolean; }
let host: ChatHost | null = null;
export function setChatHost(h: ChatHost | null): void { host = h; }
```
Текущий `attachments/host.ts` (:9-22) знает только `currentUser()`; расширять методами `upload/url/fetchBytes` с реализацией по умолчанию (`let host: AttachmentsHost = { currentUser: () => null }`), чтобы Trackly не менялся.

---

### `packages/chat/src/policies/notify*.ts` (utility, transform)

**Аналог:** чистые политики в `packages/chat/src/policies/` (`conversationMenu.ts`, `readDecision.ts`, `plural.ts`): без DOM и рун, экспорт функций и типов. Склонения — использовать `plural.ts`, не писать своё.

**Тест-гейт:** `ui/scripts/check-chat-notify-behavior.mjs` — образец поведенческого гейта на стенде `_rune-harness.mjs`:
```js
import { gateMain, installHarness, pkgUrl, srcUrl } from './_rune-harness.mjs';
const STUBS = { '@trackly/transport/ws': `export function onWsEvent(h) {...}`, '$lib/platform/systemNotify': `...`, ... };
async function runCases(overrides) { globalThis.__h = H; installHarness({ stubs: STUBS, overrides }); ... const expect = (code, cond, msg) => { if (!cond) bad.push(`[${code}] ${msg}`); }; }
// Usage: node scripts/check-chat-notify-behavior.mjs [--selftest]
```
Новый гейт = нумерованные кейсы + `--selftest` с мутацией (перестановка, а не только удаление) + строка в `lint` `ui/package.json`.

---

### `packages/chat/src/policies/conversationMenu.ts` (пункт «Заглушить»)

**Аналог:** он сам (:5-8, :27-41). Расширить union `id` значениями `'mute' | 'unmute'`, добавить `muted?: boolean` в `MenuConv`; комментарий в шапке «Отключить уведомления в Фазе 48 нет (Фаза 51)» убрать. Образец пункта: 
```ts
const pin: MenuItem = conv.pinnedAtUtc != null ? { id: 'unpin', label: 'Открепить беседу' } : { id: 'pin', label: 'Закрепить беседу' };
```
Проверяет `ui/scripts/check-chat-menu.mjs`.

---

### `packages/chat/src/stores/conversations.svelte.ts` (`unreadTotal`)

**Аналог:** он сам (:61-68).
```ts
export function unreadTotal(): number {
  let sum = 0;
  for (const c of chatConversations.list) { if (c.id === chatConversations.openId) continue; sum += c.unreadCount; }
  return sum;
}
```
По D-23 станет «число бесед», без заглушённых (кроме пробитых). Потребители: `ui/src/features/chat/chatBadge.svelte.ts:37` `chatUnreadTotal()`, `Sidebar.svelte:71`, `EmployeeLayout.svelte:195`. Тип проверки `isImConversation` (:55-56) — расширить новыми полями аддитивно (`muted`, `unreadMentionCount`, `unreadReactionCount`).

---

### `packages/link-design/src/prefs.ts` + `link-ui/src/lib/linkPrefs.ts`

**Аналог:** они сами.
```ts
export interface LinkPrefs { direction: Dir; icon: Icon; }
export function normalizePrefs(x: unknown): LinkPrefs {
  const o = typeof x === 'object' && x !== null ? (x as Record<string, unknown>) : {};
  const icon = o.icon === 1 || o.icon === 2 || o.icon === 3 ? o.icon : DEFAULT_ICON;
  return { direction: normalizeDir(...), icon };
}
```
Стор `createLinkPrefs()` (linkPrefs.ts): `subscribe/refresh/reset`, защита от устаревшего ответа через `epoch` — сохранить; добавить `set(patch)` с оптимистичным обновлением и записью. Rust-зеркало: `normalize_prefs` (commands.rs:169-179) — **одна нормализация**, а не две: либо убрать Rust-нормализацию в пользу `link_api('link_prefs_get')`, либо golden-фикстура + `check-link-prefs-mirror.mjs`.

---

### `link-ui/src/lib/notifier.svelte.ts` и `chatHost.ts` (provider, event-driven)

**Аналог:** `ui/src/features/requests/chat/chatNotifications.svelte.ts`.

**Структура** (:1-80): `registerUserScopedReset`, `Map` тостов по ключу, `handleChatMessageEvent(ev)` с последовательностью отказов (`not me` -> `уже открыт` -> `muted`), `pushToast`, `appHasFocus()` для системного канала, `startChatRealtime()` возвращает отписку.
```ts
if (ev.actorUserId !== null && ev.actorUserId === me.id) return;
if (unreadStore.activeChatRequestId === ev.requestId) return;
if (isMuted(ev.requestId)) return;
...
if (!appHasFocus()) { void showSystemNotification('Trackly', text, { activate, href, label }); }
```
**Различия для IM:** приватность иная — по D-11 в уведомлении всегда начало текста (не переносить T-41.5-85); решения принимает чистая политика, а не inline; `document.hidden` не использовать (`appHasFocus` = `document.hasFocus()`).

**ChatHost для Link** — по интерфейсу `packages/chat/src/host.ts`: `call -> invoke('link_api', ...)`, `openPath = link_reveal_path` + `openPathLabel = 'Открыть в Проводнике'`, `onUnauthorized`.

**Запрет:** `fetch(`/`XMLHttpRequest`/`WebSocket` в `link-ui/src/lib` запрещены гейтом `[S4]` `link-ui/scripts/check-link-state.mjs`; все вызовы — через `invoke`. Обёртки `invoke` — по образцу `linkApi.ts`:
```ts
async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) { throw normalizeError(null); }
  try { return await invoke<T>(cmd, args); } catch (e) { throw normalizeError(e); }
}
```
Правило `[S3]` требует, чтобы каждая команда из `link_commands.json` (кроме `link_info`) встречалась строкой в `linkApi.ts`.

---

### `link-ui/src/App.svelte` + `package.json` (подключение пакетов)

**Аналог:** он сам. Подписка на события Tauri уже есть (:2, :27-37):
```ts
import { listen } from '@tauri-apps/api/event';
void listen('link-open-about', () => { aboutOpen = true; }).then((un) => { if (destroyed) un(); else unlistenAbout = un; }).catch(() => {});
```
Копировать схему `destroyed`-флага для новых `listen`. `package.json`: добавить `@trackly/chat`, `@trackly/transport`, `@trackly/attachments` как `workspace:*` (по образцу уже имеющихся `@trackly/link-design`). Переключатель темы в шапке (`THEMES`, :19-23, через `@trackly/kit` `setTheme`) по D-20 привязать к серверной настройке.

События `trackly-event`/`trackly-resync` в Link подхватывает уже существующая Tauri-ветка `packages/transport/src/ws.ts:405-416` — нужно лишь вызвать `connectWs()`; новые обработчики `onWsResync` внести в реестр `check-ws-resync-registry.mjs`.

---

### `link-ui/notify.html` + `link-ui/src/notify/*` (окно уведомления; component)

**Аналог:** `packages/link-design/src/LkToast.svelte` (карточка 360px, `role="status"`, `Snippet`-контент, кнопка закрытия, токены `--lk-*`):
```svelte
let { onClose, actionLabel, onAction, children }: { onClose: () => void; actionLabel?: string; onAction?: () => void; children?: Snippet } = $props();
<div class="lk-toast" role="status"> <div class="text">{@render children?.()}</div> ...
```
Основа стопки карточек — этот компонент. Текст сообщений только через интерполяцию Svelte, не `{@html}`. Точка входа — мультистраничный vite, главная `main.ts` (link-ui/src/main.ts: `initTheme()` до `mount`) — повторить для `notify`. Тема/направление приходят в составе события `link-notify-state`.

---

### `link-ui/src/components/SettingsModal.svelte` (component, CRUD)

**Аналог:** `link-ui/src/components/AboutModal.svelte` (открывается флагом `aboutOpen` из App.svelte) + `packages/link-design/src/LkModal.svelte` (модалка 560px). Порталы — через `mountInIsland` (урок Ф.50); не использовать `:focus-within` для ховер-панелей (WebView2). Применение «сразу» — вызов `linkPrefs.set(patch)` без кнопки «Сохранить».

---

### `ui/src/features/chat/chatBadge.svelte.ts` / `ChatScreen.svelte` (браузер, D-14…D-16)

**Аналог:** `chatNotifications.svelte.ts` + `ui/src/lib/platform/systemNotify.ts`.

**Копировать контракт** (systemNotify.ts:20-40):
```ts
export function appHasFocus(): boolean { return typeof document !== 'undefined' && document.hasFocus(); }
function browserSupported(): boolean { return typeof window !== 'undefined' && 'Notification' in window && window.isSecureContext; }
export function armPermissionPrompt(): () => void  // браузер: по первому pointerdown; десктоп: сразу
```
Ни одна функция не бросает наружу; при сбое возвращается `false`, тост остаётся единственным каналом. Запуск — по схеме счётчика ссылок `startChatBadge/stopChatBadge` (chatBadge.svelte.ts:11-34). Заголовок вкладки: `document.title` с базой, снимается при размонтировании.

---

### `ui/scripts/check-chat-notify-policy.mjs`, `check-chat-browser-notify.mjs`, `check-link-prefs-mirror.mjs` (гейты)

**Аналог:** `ui/scripts/check-chat-notify-behavior.mjs` (структура: шапка с кейсами `[N1]…[N9]`, `STUBS`, `runCases(overrides)`, `--selftest`). Подключать в `lint` `ui/package.json` парой `--selftest`/боевой; `check-lint-selftest-wiring` и `check-gate-coverage` ловят неподключённые. Фикстуры — `ui/scripts/fixtures/`.

## Общие паттерны

### Реестр мутаций и гейты доставки
**Источник:** `crates/trackly-app/tests/im_changed_gate.rs` (:1-25, `VERDICTS` :32)
**Применять к:** `mute`, `reactions_seen`, расширенный `link_prefs_set`, любая новая функция с `writer.execute(`
Сигнал — ПОСЛЕ `.await` писателя, не в замыкании. Запись `("имя", bool, "причина")` в `VERDICTS`. Мутационная проверка реального исходника; якорь мутации уникален.

### Доступ и идентичность
**Источник:** `im_service.rs:2017-2019`, `:2224-2245`
**Применять к:** всем новым IM-операциям
```rust
let Some(user_id) = caller.user_id else { return Err(AppError::Forbidden); };
im_ops::require_active_caller_on(&tx, user_id)?;
```
`user_id` только из сессии; членство беседы проверяется в транзакции.

### Миграции
**Источник:** `migrations/V065__im_client_state.sql`
**Применять к:** V068, V069 — только аддитивно, последняя строка `PRAGMA user_version = N;`.

### Rust: чистые решения + тонкие Tauri-обёртки
**Источник:** `crates/link-app/src/tray.rs` (шапка :1-6), `window_policy.rs`
**Применять к:** `notify.rs`, `badge_icons.rs`, `clock_gap`, overlay-политика. Логика — чистые функции с тестами на macOS; нативное поведение — в чек-лист UAT Windows.

### Приватность и журнал
**Источник:** `commands.rs:214`, `system_notify.rs` (шапка: «Logs never contain notification text or file paths»)
**Применять к:** всем Rust-файлам Link: ни `tracing` с телами сообщений, ни путей. Тесты и примеры — вымышленные имена.

### Контракт имён команд
**Источник:** `commands.rs:19-33`, `main.rs:70-83`, `tests/fixtures/link_commands.json`, `tests/commands_contract.rs`
**Применять к:** каждой новой Tauri-команде (`link_api`, `link_upload`, `link_set_unread`, `link_notify_*`).

## Аналог не найден

| Файл | Роль | Поток данных | Причина |
|---|---|---|---|
| окно «notify» (`notify.rs`, `notify.html`) | service/component | event-driven | В Link одно окно `main`; отдельных окон, `focusable(false)` и позиционирования по `work_area` нет. Брать RESEARCH Pattern 6 + стиль чистых функций из `tray.rs`. |
| `badge_icons.rs` (рендер RGBA из масок) | utility | transform | Иконки сейчас — готовые файлы (`include_bytes!`, tray.rs:116-121). Рендер новый; брать RESEARCH Pattern 7. |
| `scripts/gen-link-sounds.mjs` + звуки, воспроизведение | utility | file-I/O | Звуков в репозитории нет. Брать RESEARCH Pattern 12; автозвук WebView2 проверять живьём. |

## Метаданные

**Область поиска аналогов:** `crates/link-app/{src,tests,capabilities}`, `crates/trackly-app/{src,tests}`, `crates/trackly-infra/{src/repos,tests}`, `migrations`, `packages/{chat,attachments,transport,link-design}/src`, `link-ui/{src,scripts}`, `ui/src/features/{chat,requests/chat}`, `ui/src/lib/platform`, `ui/scripts`
**Просмотрено файлов:** ~45
**Дата извлечения паттернов:** 2026-12-16
