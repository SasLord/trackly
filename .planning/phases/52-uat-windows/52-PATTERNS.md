# Phase 52: Модерация, расследование и сквозная UAT на Windows - Pattern Map

**Mapped:** 2026-12-19
**Files analyzed:** 27 (новые и изменяемые)
**Analogs found:** 25 / 27

Репозиторий публичный: в выдержках только вымышленные имена. Номера строк сверены с HEAD `36418276`.
То, что уже сказано в 52-RESEARCH.md (F1..F10, Pattern 1..4), здесь не повторяется; дано только то, что копировать.

## File Classification

| Новый / изменяемый файл | Роль | Поток данных | Ближайший аналог | Качество |
|---|---|---|---|---|
| `migrations/V072__im_moderation.sql` | migration | append-only log | `migrations/V058__im_core.sql` (+ триггеры `V064`) | role-match |
| `crates/trackly-infra/tests/im_moderation_migration.rs` | test | batch | `crates/trackly-infra/tests/im_notify_migration.rs` | exact |
| `crates/trackly-infra/src/repos/im_moderation_sqlite.rs` | repo | CRUD (insert/list) | `crates/trackly-infra/src/repos/im_sqlite.rs` (`*_on`) | role-match |
| `crates/trackly-infra/src/repos/im_ops.rs` (+`purge_message_on`, `delete_message_as_admin_on`, `assign_author_on`, `archive_room_on`, `unarchive_room_on`, `add_one_member_on`) | repo/service-ops | CRUD в tx писателя | он же: `delete_message_on`, `add_members_on`, `archive_if_empty_on` | exact |
| `crates/trackly-infra/src/repos/im_sqlite.rs` (фильтр `purged_at_utc IS NULL`, `unset_archived_on`, поле `purged`) | repo | CRUD | он же: `set_archived_on`, `MSG_COLS` | exact |
| `crates/trackly-app/src/services/im_moderation_service.rs` | service | request-response + in-memory state | `crates/trackly-app/src/services/im_service.rs` (`delete`) + `im_hub.rs` для реестра | role-match |
| `ModerationRegistry` (в нём же) + чистильщик | service/background | event-driven (тик) | `services/supervisor.rs::run_supervisor` | role-match |
| `crates/trackly-app/src/http/chat_moderation.rs` | route | request-response | `crates/trackly-app/src/http/im.rs` | exact |
| `crates/trackly-app/src/http/mod.rs` (merge, logout/flush хуки) | route/config | request-response | он же `.merge(im::router())` (стр. 256), `http/auth.rs::build_auth_logout` | exact |
| `crates/trackly-app/src/tauri_cmds/chat_moderation.rs` | controller (Tauri) | request-response | `crates/trackly-app/src/tauri_cmds/link.rs` | exact |
| `crates/trackly-app/src/specta_export.rs` | config | — | он же `collect_commands!` | exact |
| `crates/trackly-app/src/dto/chat_moderation.rs` | model/DTO | transform | `crates/trackly-app/src/dto/im.rs` | exact |
| `crates/trackly-core/src/auth.rs` (`Action::ModerateChat`) | middleware/policy | request-response | `Action::ManageUsers` + `link.rs::require_admin` | exact |
| `crates/trackly-core/src/error.rs`, `error_axum.rs` (`InvestigationOff`) | utility | request-response | вариант `WriteQueueBusy` | exact |
| `crates/trackly-core/src/domain/im.rs` (`AuthorAssignedByAdmin`, `RoomUnarchived`) | model | transform | `ImSystemEvent::AuthorTransferred` | exact |
| `AttachmentService::open_for_moderation` + ветки в `http/attachments.rs`, `attachments_protocol.rs` | service | file-I/O | `attachment_service.rs::open_for_read`, `authorize_im` | role-match |
| `crates/trackly-app/tests/chatmod_*.rs` | test | request-response / WS | `tests/im_delete.rs`, `tests/im_ws_fanout.rs`, `tests/im_support/mod.rs` | exact |
| `crates/trackly-app/tests/chatmod_load.rs` | test (`#[ignore]`) | streaming | `tests/im_ws_fanout.rs`, `tests/stand_ui_move.rs` | role-match |
| `tests/im_changed_gate.rs`, `im_caller_active_gate.rs`, `role_endpoint_matrix.rs`, `http_route_parity.rs`, `suites/*.rs` | test/gate | batch | сами себя (расширять) | exact |
| `ui/src/features/link/moderation/*` (4 вкладки, стор режима) | component | CRUD + request-response | `ui/src/features/link/LinkPage.svelte`, `BuildsTab.svelte`, `LoginsTab.svelte` | exact |
| `ui/src/features/layout/Layout.svelte` (баннер) | component | event-driven | он же, `.app-layout` | exact |
| `ui/src/main.ts` (обработка 409 `INVESTIGATION_OFF`) | utility | request-response | `packages/transport/src/client.ts` `onForbidden` | role-match |
| `packages/chat/src/policies/merge.ts`, `stores/messages.svelte.ts` (`purged`) | store/policy | event-driven | он же `mergeMessages`, `mergeAccepted`/`dropDeletedReply` | exact |
| `packages/chat/src/components/MessageGroup.svelte` (C-IN-02 `copyText`) | component | — | `packages/chat/src/render/copyText.ts` | exact |
| `ui/scripts/check-chat-moderation.mjs` | test/gate | batch | `ui/scripts/check-chat-menu.mjs`, `check-chat-section.mjs` | role-match |
| Долг D-18 (43 WR-01..03, 44 W-1..4, S-IN-04 и др.) | разные | — | сами файлы, см. RESEARCH F6 | точечно |
| `docs/adr/0003-chat-model-fts-delivery.md`, `52-LOAD-RESULT.md`, `52-UAT-CHECKLIST.md` | docs | — | `.planning/v1.5-WINDOWS-UAT/*`, ADR 0003 | role-match |

## Pattern Assignments

### `migrations/V072__im_moderation.sql` (migration, append-only)

**Analog:** `migrations/V058__im_core.sql` (шапка-комментарий, без FK), триггеры — `migrations/V064*.sql`.

**Шапка и стиль** (V058, стр. 1-10): комментарий «урок V042 — ни одного DROP, без FK на users, записи переживают удаление». Копировать тон и ограничения.

**Триггер** (V064, стр. 8-12; взять форму, поменять тело на `RAISE(ABORT, …)` из RESEARCH F2):
```sql
CREATE TRIGGER users_session_epoch_bump
AFTER UPDATE OF is_active, deleted_at_utc ON users
WHEN OLD.is_active IS NOT NEW.is_active ...
BEGIN
```
Последняя строка файла обязательно `PRAGMA user_version = 72;` (последняя миграция сейчас `V071__link_notify_sound_set.sql`).

### `crates/trackly-infra/tests/im_moderation_migration.rs` (test)

**Analog:** `crates/trackly-infra/tests/im_notify_migration.rs`

**Прогон до версии** (стр. ~166-182):
```rust
let dir = TempDir::new().unwrap();
let mut conn = open_at(&dir, 70);
migrations::run_up_to(&mut conn, 71).unwrap();
assert_eq!(count(&conn, "PRAGMA user_version"), 71);
```
**Гейт «миграция аддитивна и заканчивается user_version»** (стр. ~185-200): добавить `("V072__im_moderation.sql", 72)` в список и повторить проверки `!code.contains("DROP")`, `"REPLACE"`, `"PRAGMA FOREIGN_KEYS"`. Плюс тест `UPDATE`/`DELETE` над `im_moderation_log` -> ошибка ABORT.

### `crates/trackly-infra/src/repos/im_ops.rs` — новые `*_on` (ops, CRUD в tx)

**Analog:** он же. Все новые функции — `pub fn xxx_on(conn: &Connection, …) -> Result<_, AppError>`, `let repo = SqliteImRepository;`.

**Ядро удаления для выделения** `delete_message_on` (стр. 1158-1222): порядок «проверки -> `snapshot_message_revision_on` -> `bump_last_seq_on` -> UPDATE тела -> `fts_delete_on` -> `mentions_clear_on` -> `reactions_unread_clear_message_on` -> DELETE реакций -> сброс закрепа». Границу беседы держит
```rust
// T-50-19: сообщение другой беседы неотличимо от несуществующего.
if row.conversation_id != conv { return Err(not_found()); }
if row.kind != "text" || row.author_user_id != Some(user_id) { return Err(AppError::Forbidden); }
```
Для `delete_message_as_admin_on` вынести всё после этой проверки в `delete_message_core_on`; админ-обёртка пропускает проверку автора. `purge_message_on` — НЕ делает `snapshot_message_revision_on` (иначе гейт D бессмыслен, см. RESEARCH F3).

**Для `add_one_member_on`** вынести тело цикла `add_members_on` (стр. 296-336):
```rust
if existing.is_some() { repo.rejoin_member_on(conn, conv, id, now)?; }
else { repo.insert_member_joined_on(conn, conv, id, "member", now)?; }
let seq = push_system_on(conn, conv, ImSystemEvent::MemberAdded, Some(actor), Some(id), now)?;
added_notice_insert_on(conn, conv, id, seq, actor, now)?;
conn.execute("UPDATE im_members SET last_read_seq = ?3 WHERE conversation_id = ?1 AND user_id = ?2", params![conv, id, seq])...;
record_system_cursor_on(conn, conv, Some(id))?;
```
Проверка допустимости: `is_eligible_user_on(conn, id)?` (стр. 313) с `validation("userIds", …)`.

**Архив** (стр. 378-394, `archive_if_empty_on`): шаблон для `archive_room_on`:
```rust
if row.kind != "room" || row.archived_at_utc.is_some() { return Ok(None); }
repo.set_archived_on(conn, conv, now)?;
let seq = push_system_on(conn, conv, ImSystemEvent::RoomArchived, None, None, now)?;
```
Эффект после изменения: `Ok(Some(effect_on(conn, conv)?))` (как в `add_members_on`).

### `crates/trackly-app/src/services/im_moderation_service.rs` (service)

**Analog:** `services/im_service.rs::delete` (стр. 1153-1190).

**Паттерн писателя: транзакция -> проверка -> ops -> получатели -> commit; сигнал только после `.await`:**
```rust
let (outcome, recipients) = self.writer.execute(move |conn| {
    let tx = conn.transaction().map_err(map_rusqlite)?;
    im_ops::require_active_caller_on(&tx, user_id)?;
    ...
    let outcome = im_ops::delete_message_on(&tx, conversation_id, message_id, user_id, now)?;
    let recipients = repo.active_member_ids_on(&tx, conversation_id)?;
    tx.commit().map_err(map_rusqlite)?;
    Ok((outcome, recipients))
}).await?;
```
Начало любой операции: `let Some(user_id) = caller.user_id else { return Err(AppError::Forbidden); };` (стр. 1158), затем `authorize(&caller, &Action::ModerateChat)?`. Запись журнала — в ту же `tx` перед `commit`. Чтения — `readers.acquire()` внутри `spawn_blocking` (стр. 1191-1195). Сигнал: `self.publish_effect(&effect)` ПОСЛЕ await (гейт `PUBLISH_MARKERS`).

**Реестр режима:** аналог по структуре — `services/im_hub.rs` (карта состояния + `Mutex`); тик-чистильщик — `services/supervisor.rs`:
```rust
const TICK_INTERVAL: Duration = Duration::from_secs(60);
let mut interval = tokio::time::interval(TICK_INTERVAL);
interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
loop { select! {
    _ = interval.tick() => { let now = ctx.clock.unix_seconds(); tick(&ctx, now).await; }
    _ = ctx.shutdown.cancelled() => { break; }
} }
```
Время брать из `ctx.clock.unix_seconds()` (подменяемо в тестах), не `SystemTime`.

### `crates/trackly-app/src/http/chat_moderation.rs` (route)

**Analog:** `crates/trackly-app/src/http/im.rs` (стр. 1-60).

**Тонкий хендлер:**
```rust
pub async fn handler_history(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImHistoryRequestDto>,
) -> Result<Json<ImHistoryResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.history(&who, &p).await?))
}
```
Импорты: `axum::{extract::State, routing::post, Json, Router}`, `tower_sessions::Session`, `crate::{context::AppCtx, error_axum::AppErrorResponse, http::auth::session_identity}`. Маршруты `"/api/v1/chatmod_*"`, `pub fn router() -> Router<AppCtx>` (форма — `http/link.rs:1062`); подключить в `http/mod.rs` рядом с `.merge(im::router())` (стр. 256). Ключ реестра = id сессии (`session.id()`, A1 проверить компиляцией); `via=Browser`.

**Выход:** `http/auth.rs` стр. 247-251 `build_auth_logout(session)` делает `session.flush()`; перед flush вызвать `ctx.chatmod.close(key, Logout)`. Для этого сигнатура получит `&AppCtx`; обновить вызывающих. Аналогично точки `refresh_session_role` (`http/mod.rs:70-106`) и `establish_session` (`http/auth.rs:~150`, flush + `cycle_id`).

### `crates/trackly-app/src/tauri_cmds/chat_moderation.rs` (Tauri-близнец)

**Analog:** `tauri_cmds/link.rs`.

**Шапка и граница роли** (стр. 1-40): модуль-документ «`build_*` — общие хелперы двух транспортов», `require_admin(caller)` в КАЖДОМ хелпере. Здесь вместо него `authorize(caller, &Action::ModerateChat)`.

**Команда** (стр. 533-540):
```rust
#[tauri::command]
#[specta::specta]
pub async fn link_logins_list(state: tauri::State<'_, AppCtx>) -> Result<Vec<LinkLoginRowDto>, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_logins_list(state.inner(), &caller).await
}
```
`resolve_tauri_identity` — `tauri_cmds/users.rs:36-43`; НЕ `Identity::trusted_admin()` (T-05-DL). Ключ реестра `ModKey::Desktop`, `via=Desktop`; подпись «Администратор (десктоп)» выводить из `via`, не из `users.is_system` (RESEARCH Q3). `Identity.user_id == None` -> `Forbidden`.
Регистрация: `specta_export.rs` внутри `collect_commands![ … crate::tauri_cmds::chat_moderation::chatmod_mode_get, … ]`; затем регенерация `ui/src/bindings.ts` (`export_bindings`).

### `crates/trackly-core/src/auth.rs` / `error.rs` / `error_axum.rs` / `domain/im.rs`

- `Action::ModerateChat`: добавить рядом с `ManageUsers` (`auth.rs:96-135`), строку в тест матрицы `authorize`.
- `AppError::InvestigationOff`: тот же набор мест, что у `WriteQueueBusy` — вариант enum (`error.rs:104`), `code()` строка `"INVESTIGATION_OFF"` (`:209`), `details` -> `json!({})` (`:239`), тест кода (`:341`) и сериализации (`:434`), `error_axum.rs:37` -> `StatusCode::CONFLICT`, шапка-комментарий `error_axum.rs:6`, `packages/transport/src/errors.ts`, [C4] `check-transport-tauri`.
- `ImSystemEvent` (`domain/im.rs:176-216`): вариант + `code()` + строка в `system_text`:
```rust
ImSystemEvent::AuthorTransferred => format!("Роль Автора передана: {name}"),
ImSystemEvent::RoomArchived => "Комната перенесена в архив".to_string(),
```
Новые: `"Администратор назначил Автора: {name}"`, `"Комната возвращена из архива"`; юнит-тест как `system_text_d06` (стр. 562-568, вымышленные ФИО).

### `AttachmentService::open_for_moderation` (+ `http/attachments.rs`, `attachments_protocol.rs`)

**Analog:** `services/attachment_service.rs` `authorize_im` (стр. 242-286) и `open_for_read` (стр. 595-604). Не ослаблять их; на отказ членства и при `registry.is_active(key)` + роль Admin вызывать новый метод. Протокол `trackly-att` (`attachments_protocol.rs:130-160`) использует `resolve_tauri_identity`; LAN (`http/attachments.rs:265-336`) — `session_identity`. Заголовки (`nosniff`, `Content-Disposition`) копировать из существующей ветки без изменений.

### Тесты сервера `crates/trackly-app/tests/chatmod_*.rs`

**Analog:** `tests/im_support/mod.rs` + `tests/im_ws_fanout.rs`.

**Заготовки:** `mod im_support; use im_support::{build_ctx, cookie, ident, seed_user};` `seed_user(&ctx, "login", "Иванов И.И.", "employee")`, `seed_room(&ctx, creator, "Отдел снабжения", &[ ... ])`, `seed_user_with(.., is_active, is_system)` для отключённых/системных. Для WS-доставки стирания: `serve(&ctx)` + `connect(addr, &cookie)` (стр. 33-60 `im_ws_fanout.rs`), первым кадром ждать `hello`.
**Регистрация:** добавить `#[path = "../chatmod_mode.rs"] mod chatmod_mode;` в `tests/suites/server.rs` строго по алфавиту (пример стр. 14-21); тест-гейты — в `suites/gates.rs`. `autotests=false`: файл без `#[path]` не собирается.
**Таймаут:** все HTTP-кейсы обернуть как в `role_endpoint_matrix.rs:7524` (`tokio::time::timeout(Duration::from_secs(60), …)`).

### `crates/trackly-app/tests/role_endpoint_matrix.rs` (gate, расширить)

**Список источников** (стр. ~7338-7370): добавить `include_str!("../src/http/chat_moderation.rs"),` по алфавиту (после `chat.rs`). Кейс на маршрут по образцу `link_prefs_set_role_matrix` (стр. 7523-7588):
```rust
let (status, _) = post_with_cookie_json(gt_app(&env.ctx), "/api/v1/link_prefs_set", payload.clone(), None).await;
assert_eq!(status, StatusCode::UNAUTHORIZED, ...);
for (who, cookie) in [("employee", &env.employee_cookie), ("manager", &env.manager_cookie), ("admin", &env.admin_cookie)] {
    let (status, body) = gt_post(&env, cookie, "link_prefs_set", payload.clone()).await; ...
```
Для `chatmod_*`: без сессии 401; employee/manager 403; admin 200 (в проверке тела — поле из ответа, чтобы `spa_fallback` не дал ложный 200).

### `tests/im_changed_gate.rs` (gate, расширить)

- `SERVICE` (стр. 22) — единственная строка; превратить в список файлов (`SERVICES: &[&str]`), включив `src/services/im_moderation_service.rs`. То же в `tests/im_caller_active_gate.rs:13` (`SERVICE`, `CHECK = "require_active_caller_on("`).
- `VERDICTS: &[(&str, bool, &str)]` — запись `(функция, публикует, причина)` для каждой новой операции (форма — стр. 28-50).
- `OPS_MUTATORS` (стр. 141-163) — добавить `"delete_message_as_admin_on"`, `"purge_message_on"`, `"assign_author_on"`, `"archive_room_on"`, `"unarchive_room_on"`, `"add_one_member_on"`; `OPS_CALL_SITES` (стр. 166-195) — пары `("trackly-app/src/services/im_moderation_service.rs", "<функция>")`.
- `REPO_MUTATORS` (стр. 198-211) — добавить `"unset_archived_on("`; `REPO_CALLERS` (стр. 214-218) — новые файлы.
- `REVISION_EXEMPT` (стр. 229-233) — форма записи:
```rust
("trackly-infra/src/repos/im_sqlite.rs", "set_reply_to_on", "reply_to_id: ссылка «ответ на» не меняет тело и не удаляет сообщение"),
```
Добавить `("…/im_ops.rs", "purge_message_on", "стирание: единственный писатель, удаляющий историю")` и отдельный под-гейт. Якорь любой мутационной проверки должен встречаться ровно один раз.

### `crates/trackly-app/src/http/mod.rs`, `link-app::api_proxy`

`crates/link-app/src/api_proxy.rs:24-37` `api_name_allowed`: default-deny, разрешён только префикс `im_`. Новые маршруты НЕ называть `im_*`; добавить тест `assert!(!api_name_allowed("chatmod_mode_set"))` в соседний `#[cfg(test)]`.

### `ui/src/features/link/moderation/*` и `LinkPage.svelte`

**Analog:** `ui/src/features/link/LinkPage.svelte`.

**Вкладки и hash** (стр. 34-41):
```ts
type TabKey = 'logins' | 'computers' | 'builds' | 'codes';
function tabFromHash(): TabKey {
  const h = window.location.hash;
  if (/[?&]tab=codes\b/.test(h)) return 'codes';
  ...
}
let tab = $state<TabKey>(tabFromHash());
```
Добавить `'moderation'` последней и второй уровень `?mod=deleted|rooms|investigation|journal`. Каркас (стр. 469-476): `<PageBody scroll="self">` -> для модерации `scroll="contain"`; `<Tabs variant="underline" ariaLabel=… {tabs} active={tab} onchange={onTabChange} />`.
**Вкладки-таблицы:** `BuildsTab.svelte`/`LoginsTab.svelte` (таблица на `lib/components/Table.svelte`, действия в строке, модалки по образцу `InviteModal.svelte`/`AssignBuildModal.svelte`). Вызовы API — через `linkApi.ts` (обёртка `apiCall`), не прямой `invoke`. Нативный `<select>` запрещён — `Dropdown`.
**Баннер:** `Layout.svelte` `.app-layout` (стр. 172-179): `grid-template-rows: minmax(0, 1fr); height: 100vh` — баннер добавляется первой строкой сетки и `height` пересчитывается (иначе скролл страницы). Токены `--tr-warning-*`. Баннера в `EmployeeLayout` нет.

### `packages/chat` (клиент: purged, copyText, режим только чтение)

- `policies/merge.ts` (`mergeMessages`, стр. 14-27): добавить ветку «если `m.purged` -> `byId.delete(m.id)` и не вставлять»; комментарий-контракт сверху обновить; golden `ui/scripts/fixtures/chat-messages/dto-visibility.json` + `im_dto_golden.rs`.
- `components/MessageGroup.svelte` (стр. 122-131) вместо прямого `navigator.clipboard`:
```ts
import { copyText as copyTextSafe } from '../render/copyText';
const ok = await copyTextSafe(picked !== '' ? picked : m.bodyText, menu?.el);
if (!ok) showChatToast('error', 'Не удалось скопировать текст');
```
(`copyText(text, host)` — `render/copyText.ts`; запасной `execCommand` для HTTP по LAN.)
- `getChatHost()` бросает вне экрана чата (`host.ts:42`): чужая лента получает обработчики снаружи / ставит хост идемпотентно.

### `ui/scripts/check-chat-moderation.mjs` (gate)

**Analog:** `ui/scripts/check-chat-menu.mjs`, `check-chat-section.mjs` (рун-стенд `_rune-harness.mjs`, режим `--selftest`). Обязательно подключить в `ui/package.json` `lint` и убедиться, что `check-lint-selftest-wiring` его видит. Помнить: Node 20 в CI vs 24 локально (ленивый `import()`).

### `crates/trackly-app/tests/chatmod_load.rs` (load test)

**Analog:** `tests/im_ws_fanout.rs` (`serve`, `connect`, `tokio-tungstenite`), `tests/stand_ui_move.rs` (`#[ignore]`, отдельная `[[test]]`-цель). Куки — `im_support::cookie` (минуя `auth_login` governor). Замеры `std::time::Instant`, сортировка выборки; бэкап — `BackupService::backup_to_path` (`backup_service.rs:189`). Запускать `--release -- --ignored --nocapture`. В отчёт — без хостов и имён.

## Shared Patterns

### Единственный писатель + сигнал после commit
**Источник:** `services/im_service.rs:1166-1184` (`writer.execute` -> `tx.commit()` -> получатели), затем `publish_effect`.
**Применять:** все новые операции записи (`purge`, `delete_as_admin`, `assign_author`, `archive`, `unarchive`, `mode_on/off`). Журнал — в той же tx, что действие.

### Проверка роли
**Источник:** `tauri_cmds/link.rs:36-40` (`require_admin` -> `authorize(caller, &Action::…)`), `trackly-core/src/auth.rs:163`.
**Применять:** первой строкой каждого `build_chatmod_*`/сервисного метода; плюс `im_ops::require_active_caller_on(&tx, user_id)?` первым действием замыкания писателя (гейт `im_caller_active_gate`).

### Identity: два транспорта
**Источник:** HTTP — `http/auth.rs:122` `session_identity(&session)`; Tauri — `tauri_cmds/users.rs:36` `resolve_tauri_identity(ctx)`.
**Применять:** все `chatmod_*`; не использовать `Identity::trusted_admin()`.

### Ошибки
**Источник:** `error_axum.rs` (маппинг в статусы), `AppError::*` в `trackly-core`. Режим выключен -> 409 `INVESTIGATION_OFF` (НЕ 403: общий `onForbidden` в `packages/transport/src/client.ts` покажет «Недостаточно прав»).

### Приватность
Тесты/фикстуры — вымышленные ФИО («Иванов И.И.», «Петров П.П.», «Сидорова А.В.»); в журнал не писать текст сообщений и имена файлов (D-08); `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` перед каждым коммитом.

### Гейты, которые обязаны «увидеть» новый код
`im_changed_gate`, `im_caller_active_gate` (читают только `im_service.rs` — расширить), `role_endpoint_matrix` (статический `include_str!`), `http_route_parity` (команды-близнецы), `suite_wiring` (`tests/suites/*.rs`), `check-employee-api` (новые команды не должны попасть в набор сотрудника).

## No Analog Found

| Файл | Роль | Поток | Причина |
|---|---|---|---|
| In-memory реестр с истечением по неактивности (`ModerationRegistry`) | service | event-driven | Ближайшие — `ImHub` (карта на пользователя) и `supervisor` (тик); готового «реестра с TTL и закрытием по сеансу» нет, брать эскиз RESEARCH §Code Examples |
| Скролл-якорь при удалении сообщения выше видимой области (`purged`) | component | event-driven | Есть якорь только для догрузки вверх (WR-15 Фазы 48); аналога для удаления нет |
| Чужая лента на `LkRoot` с внедряемыми обработчиками / режимом «только чтение» | component | request-response | Существующие компоненты привязаны к общим сторам через `getChatHost()`; новый слой |
| Скрипт эвристического аудита приватности артефактов (52-19) | utility | batch | Рядом только `scripts/check-privacy.mjs` (n-граммы по хэшам); эвристики по ФИО/IP/FQDN нет |

## Metadata

**Analog search scope:** `crates/trackly-app/{src,tests}`, `crates/trackly-infra/{src/repos,tests}`, `crates/trackly-core/src`, `crates/link-app/src`, `migrations/`, `ui/src/features/{link,layout}`, `ui/scripts`, `packages/chat`
**Files scanned:** ~35 (выборочные чтения по диапазонам)
**Pattern extraction date:** 2026-12-19
