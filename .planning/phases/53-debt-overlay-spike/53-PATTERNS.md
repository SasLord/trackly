# Фаза 53: debt-overlay-spike - Карта паттернов

**Составлено:** 2026-12-25
**Файлов (новые/изменяемые):** 27 строк таблицы (часть строк группирует несколько файлов)
**Аналоги найдены:** все, кроме трёх нативных кусков (см. «Нет аналога»)

Пути от корня репозитория; `services/`, `http/`, `tauri_cmds/`, `dto/` - внутри `crates/trackly-app/src/`. Номера строк по HEAD `acd715db`.

## Классификация файлов

| Файл (N = новый, M = правка) | Роль | Поток данных | Ближайший аналог | Совпадение |
|---|---|---|---|---|
| M `crates/trackly-app/src/http/ws.rs` | config | transform | алиас на `link_proto` (`link-app/src/connection.rs` уже читает крейт) | exact |
| N `ui/scripts/check-ws-protocol-version.mjs` | test (гейт) | file-I/O | `ui/scripts/check-link-prefs-mirror.mjs` | exact |
| N `ui/scripts/check-about-attribution.mjs` | test (гейт) | file-I/O | `ui/scripts/check-lint-selftest-wiring.mjs` | role-match |
| M `ui/package.json` (`lint`) | config | batch | существующая цепочка `lint` | exact |
| M `ui/src/features/settings/SettingsSubNav.svelte` | component | request-response | он же | exact |
| M `ui/src/pages/SettingsPage.svelte` | component | request-response | он же | exact |
| N `ui/src/features/settings/AboutSettings.svelte` | component | request-response | `ThresholdSettings.svelte` + `link-ui/.../AboutModal.svelte` | exact |
| M `crates/trackly-app/src/http/health.rs` | route | request-response | POST-маршруты в `http/printers.rs:~240` | role-match |
| M `services/{auth,backup_service,org_db_service,link_build_service,supervisor,link_service,attachment_admin,request_service}.rs` | service | CRUD | `link_service.rs:1133`, `auth.rs:663` | exact |
| M `http/settings.rs`, `tauri_cmds/auth.rs`, `http/auth.rs` | controller | CRUD | `auth.rs:663` (одна tx) | role-match |
| M `tauri_cmds/printers.rs` (`build_printers_admit`) | controller | batch | `device_service.rs:2335` `import_csv_commit` | exact |
| M `http/printers.rs`, `dto/printer.rs`, `ui/src/features/printers/{api.ts,DiscoveryModal.svelte}`, `ui/src/bindings.ts` | dto/component | batch | `dto/device.rs:570-618`, `DeviceImportCsvModal.svelte:383-435` | exact |
| N `crates/trackly-app/tests/tx_atomicity_gate.rs` | test (гейт) | file-I/O | `tests/entities_changed_gate.rs` + `entities_support/scan.rs` | exact |
| N `crates/trackly-app/tests/tx_rollback_*.rs` | test | CRUD | `tests/groups_move.rs:551` | exact |
| M `tests/suites/{gates,auth,...}.rs` | config | - | `suites/gates.rs` | exact |
| M `crates/trackly-app/src/server/mod.rs` | middleware | request-response | он же, `serve_connection_inner` | exact |
| M `crates/trackly-infra/src/db/writer_worker.rs` (`drain`) | utility | event-driven | `WriterHandle::execute` | exact |
| M `crates/trackly-app/src/main.rs` (выход) | config | event-driven | `crates/link-app/src/main.rs:163-175` | exact |
| M `tests/server_drain_on_stop.rs` | test | request-response | он же | exact |
| N `crates/link-app/src/overlay.rs` (имя на усмотрение) | service | event-driven | `crates/link-app/src/notify.rs` | role-match |
| M `crates/link-app/src/{main,tray,commands,lib}.rs` | config/controller | event-driven | они же | exact |
| M `crates/link-app/tests/fixtures/link_commands.json` | config | - | он же | exact |
| N `crates/link-app/capabilities/announce.json` | config | - | `capabilities/notify.json` | exact |
| M `crates/link-app/Cargo.toml` | config | - | блоки `[target.'cfg(..)'.dependencies]` | exact |
| N `link-ui/announce.html`, `src/announce/{main.ts,AnnounceApp.svelte}` | component | event-driven | `notify.html`, `src/notify/{main.ts,NotifyApp.svelte}` | exact |
| M `link-ui/vite.config.ts` | config | - | он же | exact |
| N `53-HUMAN-UAT.md`; M `.planning/REQUIREMENTS.md` | docs | - | HUMAN-UAT прошлых фаз Link | role-match |

## Назначения паттернов

### DBT-01: версия WS-протокола

Копии: `crates/link-proto/src/update.rs:27` (`pub const SUPPORTED_WS_PROTOCOL: u32 = 1;`, источник), `crates/trackly-app/src/http/ws.rs:90` (`pub const WS_PROTOCOL_VERSION: u32 = 1;`, заменить на `= link_proto::SUPPORTED_WS_PROTOCOL;`), `packages/transport/src/ws.ts:88` (`const WS_PROTOCOL_VERSION = 1;`, литерал остаётся).

Ограничение: строку `ws.ts:243` `if (msg.protocol !== WS_PROTOCOL_VERSION) {` не менять. На неё якорится мутант в `ui/scripts/check-ws-resync.mjs` (~565):
```js
    name: 'MD: проверка hello.protocol убрана',
    edits: [['        if (msg.protocol !== WS_PROTOCOL_VERSION) {', '        if (false) {']],
```

**Аналог гейта:** `ui/scripts/check-link-prefs-mirror.mjs` (сверяет Rust и TS).

Чтение исходника с мутацией и уникальным якорем:
```js
const strip = (s) => s.replace(/\/\*[\s\S]*?\*\//g, '') /* ... */;
function source(file, overrides) {
  if (!fs.existsSync(file)) return null;
  const s = (overrides[file] ?? []).reduce((acc, [from, to]) => {
    const n = acc.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь «${from}» встречается ${n} раз в ${file}`);
    return acc.replace(from, to);
  }, fs.readFileSync(file, 'utf8'));
  return strip(s);
}
```
Отсутствие файла или значения считается нарушением, не SKIP:
```js
  ])
    if (txt === null) bad.push(`[M2] нет файла ${name}`);
```
Комментарии вырезать общим `import { stripComments } from './_strip.mjs'`, а не локальной копией `strip` (в шапке `_strip.mjs` описана ловушка порядка).

Каркас selftest: `gateMain({ tag, scriptUrl: import.meta.url, mutants, runCases })` из `_rune-harness.mjs:133`. Мутант имеет вид `{ name, file, from, to, expect: 'M2' }`, где `file` задаётся относительно `SRC` харнесса (пример для файлов вне `ui/src`: `const REL = '../../packages/link-design/src/prefs.ts'`).

### DBT-03: «О программе»

**Списки ключей.** `SettingsSubNav.svelte`:
```ts
  const SECTIONS = [
    { key: 'network', label: 'Сеть' },
    ...
    { key: 'ad', label: 'Active Directory' },
  ] as const;
```
`SettingsPage.svelte`:
```ts
  const SECTION_KEYS = ['network', 'org', 'storage', 'threshold', 'templates', 'ad'];
...
    {:else if activeSection === 'ad'}
      <!-- Active Directory (SET-10) -->
      <ActiveDirectorySettings />
    {/if}
```
Добавить `about` в оба списка и ветку `{:else if activeSection === 'about'}<AboutSettings />`.

**Компонент.** Импорты и загрузка как в `ThresholdSettings.svelte:1-30`:
```ts
  import { onMount } from 'svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { apiCall } from '@trackly/transport/client';
  onMount(async () => {
    try {
      threshold = await apiCall<number>('settings_get_low_stock_threshold', {});
    } catch (e: unknown) {
      const msg = e && typeof e === 'object' && 'message' in e
          ? String((e as { message: unknown }).message)
          : 'Не удалось загрузить порог остатка';
      pushToast('error', msg);
    }
  });
```
Стили на токенах `--tr-*`, `<style lang="scss">`.

**Текст** из `link-ui/src/components/AboutModal.svelte`:
```svelte
    <p class="attr">
      Эмодзи: Twemoji (CC-BY 4.0, jdecked/twemoji). Текст лицензии:
      creativecommons.org/licenses/by/4.0
    </p>
```
**Ссылка** открывается через `ui/src/features/requests/chat/openExternal.ts`: `onExternalLinkClick(event: MouseEvent, href: string)` на обычном `<a href target="_blank">`. В браузере функция не вмешивается, в десктопе зовёт `shell.open`.

**Версия.** `http/health.rs:21` регистрирует только `.route("/api/v1/health", get(get_health))`, а `apiCall` всегда шлёт POST. Нужно добавить `.post(get_health)`. Обработчик: `pub async fn get_health(State(ctx)) -> Json<HealthDto> { Json(build_health(&ctx).await) }`. Проверить `tests/http_route_parity.rs`.

**Гейт атрибуции.** Структура по `check-lint-selftest-wiring.mjs`: экспортируемая `check(root)` возвращает `failures`, есть `--src=`, `--selftest` копирует дерево во временный каталог, прогоняет контроль (зелёный) и мутанты с кодами:
```js
function mutateLint(root, from, to) {
  const count = src.split(from).length - 1;
  if (count !== 1) throw new Error(`якорь в package.json встречается ${count} раз, нужен 1: ${from}`);
  fs.writeFileSync(p, src.replace(from, to));
}
```
Подключение обоих новых гейтов в `ui/package.json`: `node scripts/check-X.mjs --selftest && node scripts/check-X.mjs` (правила [W1]/[W2]). Не импортировать `_roots.mjs` и не обходить `ui/src` через `readdirSync`: `check-gate-coverage.mjs` [C4]/[C6] тогда потребует ключ в `fixtures/gate-coverage.baseline.json`. Читать файлы по явным путям. CI использует Node 20.

### DBT-02: одна операция = одна транзакция

**Базовый аналог** `services/auth.rs:663` `force_admin_insert_unknown`:
```rust
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                tx.execute("INSERT INTO users ...", rusqlite::params![..]).map_err(map_rusqlite)?;
                let user_id = tx.last_insert_rowid();
                tx.execute("INSERT INTO audit_log ...", ..).map_err(map_rusqlite)?;
                tx.commit().map_err(map_rusqlite)?;
```

**Эффекты после коммита** `services/link_service.rs:1133-1185` `revoke_user_logins` (из него выделить `revoke_user_logins_on(&tx, user_id, admin_id, ban_devices, now) -> Result<(usize, Vec<String>), AppError>`):
```rust
        let (count, devices) = self.writer.execute(move |conn| {
                let tx = db(conn.transaction())?;
                ...
                db(tx.commit())?;
                Ok((n, if ban_devices { devices } else { Vec::new() }))
            }).await?;
        self.hub.revoke_user(user_id);
        for d in &devices { self.hub.revoke_device(d); }
        self.broadcast_link_changed("revoke_user_logins");
```
`db()` определён там же, `link_service.rs:31`: `r.map_err(map_rusqlite)`.

**Что переносить внутрь существующей tx:** `auth.rs:1903` `update_user` и `auth.rs:2100` `delete_user` уже имеют tx; после коммита идёт `self.revoke_link_logins(id, caller).await;`, а `revoke_link_logins` (`auth.rs:274`) только пишет `tracing::warn!`. `publish_im_effects` и hub остаются после `.await?`. `self.link` имеет тип `Option`, это поведение сохранить.

**Ветки force_admin** (`auth.rs:628-657`): каждая ветка делает запись и затем `sync_active_user_name` (`auth.rs:1763`, отдельный `execute`). Сохранить все защиты (`NameSource::Directory`, пустое имя, имя равно логину, без изменений) и UPDATE:
```sql
UPDATE users SET full_name = ?1, updated_at_utc = ?2, version = version + 1
 WHERE id = ?3 AND deleted_at_utc IS NULL
```

**Замыкания без tx** (образцы «до»): `backup_service.rs:230` `set_config` (три `upsert_setting(conn, ..)`), `http/settings.rs:189` `build_settings_set_network` (три `conn.execute(upsert_sql, ..)`; копия в `tauri_cmds/auth.rs`, свести в одну функцию). Правка: `let tx = conn.transaction()...; ...(&tx, ..)?; tx.commit()`.

**Помощники на транзакции:** соглашения имён `*_in_tx` (`services/history_events.rs:115+`, `number_template_service.rs:659`) и `*_on` (`im_ops::dialog_effects_of_user_on(&tx, id)`). Savepoint на элемент внутри общей tx: `im_service.rs:1563` `let sp = tx.savepoint().map_err(map_rusqlite)?;`. Внутри новых помощников без `unwrap`: паника убивает писателя.

### `build_printers_admit`: частичный результат (D-14)

**Аналог:** `services/device_service.rs:2335` `import_csv_commit`, DTO `dto/device.rs:570-618`:
```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RowError {
    #[specta(type = u32)]
    pub row_index: u64,
    pub error_code: String,
    pub error_message: String,   // по-русски
}
pub struct CsvImportReport { pub inserted: u64, pub failed: Vec<RowError>, /* ... */ }
```
Накопление ошибки вместо `?`:
```rust
                Err(e) => {
                    let (code, msg) = match &e {
                        AppError::Validation { field, message } => (format!("Validation:{field}"), message.clone()),
                        AppError::NotFound { entity, id } => ("NotFound".to_string(), format!("{entity} {id} не найден")),
                        AppError::Conflict { reason } => ("Conflict".to_string(), reason.clone()),
                        _ => ("Internal".to_string(), e.to_string()),
                    };
                    report.failed.push(RowError { row_index, error_code: code, error_message: msg });
                }
```
Рассылка одна после цикла: `self.broadcast_entities("import_csv_commit", place_ids, created_ids, Vec::new());`. `authorize(caller, &Action::MutatePrinters)?` остаётся до цикла и возвращает ошибку целиком.

**Потребители контракта `Vec<PrinterDto>`** (менять вместе): `tauri_cmds/printers.rs:144` и команда `:403`, `http/printers.rs:210-224` `handler_admit`, `ui/src/features/printers/api.ts:32-33`, `DiscoveryModal.svelte:86-103` (`const count = admitted.length; pushToast('success', ...)`), `ui/src/bindings.ts` (регенерация), `tests/printers_admit.rs`. UI списка ошибок: `DeviceImportCsvModal.svelte:383-435` (сводка и раскрываемый `ul.error-list`).

### Тесты отката

**Аналог:** `tests/groups_move.rs:551`:
```rust
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn move_atomic_failure_on_fourth_device_rolls_back_everything() {
    let (ctx, _dir) = make_test_ctx().await;
    ctx.writer.execute(move |conn| {
            conn.execute_batch(&format!(
                "CREATE TRIGGER fail_fourth BEFORE UPDATE OF place_id ON devices \
                 WHEN NEW.id = {fourth} BEGIN SELECT RAISE(ABORT, 'boom'); END;"
            )).map_err(map_rusqlite)
        }).await.expect("trigger");
    let before = state_snapshot(&ctx, &f).await;
    let err = res.expect_err("...");
    assert!(format!("{err:?}").contains("boom"), "ошибка должна быть от триггера");
    assert_eq!(after.0, before.0, "groups.place_id");
```
`make_test_ctx` и `admin()`: `tests/entities_support/fixture.rs:33-50`. Для Link-сценариев: `tests/link_service.rs` (`mod im_support; build_ctx, seed_user`). Фикстуры только вымышленные («Иванов И.И.», `192.0.2.x`).

### `tx_atomicity_gate.rs`

**Аналоги:** `tests/entities_changed_gate.rs`, `tests/entities_support/{scan.rs,registry.rs}`. Подключить в `tests/suites/gates.rs` (по алфавиту):
```rust
#[path = "../tx_atomicity_gate.rs"]
mod tx_atomicity_gate;
```
и `mod entities_support;` в самом файле (`#![allow(clippy::duplicate_mod)]` уже есть в suite). `suite_wiring.rs` краснит забытый файл.

**Переиспользуемый API `scan.rs`** (сам файл не менять):
```rust
pub struct Prepared { pub plain: String, pub skeleton: String }
pub struct FnInfo { pub name: String, pub is_pub: bool, pub owns_write: bool, pub body: (usize, usize) }
pub fn prepare(src: &str) -> Prepared;
pub fn parse_fns(p: &Prepared) -> Vec<FnInfo>;
pub fn writer_call_ranges(p: &Prepared, f: &FnInfo) -> Vec<(usize, usize)>;
pub fn first_test_item_range(src: &str) -> Option<(usize, usize)>;
```
`writer_exec_re` ищет только `\bwriter\b\s*\.\s*execute\s*\(`, отсюда запрет алиасов (R3 в RESEARCH).

**Реестр с причинами** (`registry.rs`):
```rust
pub const MIN_EXEMPT_REASON_CHARS: usize = 40;   // chars().count(), не len()
pub enum Verdict { Broadcasts, Exempt(&'static str), ExemptWrites(&'static str), ReadOnly }
pub struct Entry { pub file: &'static str, pub func: &'static str, pub verdict: Verdict }
const fn ex(file, func, reason) -> Entry { ... }
```
Для нового гейта: `SingleWrite` / `Exclusive` / `Independent` (D-13).

**Форма реестра и защита от вакуума** (`entities_changed_gate.rs:78-135, 1172`): дубли `(file, func)`, длина причины, заглушки `todo|n/a|tbd`, нижняя граница инвентаря (`const MIN_REGISTRY_ROWS`), сверка «исходник <-> реестр» в обе стороны:
```rust
        for n in names.difference(&rows) { problems.push(format!("{f}::{n}: есть в исходнике, нет в реестре")); }
        for n in rows.difference(&names) { problems.push(format!("{f}::{n}: есть в реестре, нет в исходнике")); }
```
**Обход файлов** (`:1655`): `std::fs::read_dir(dir)`, фильтр `.rs`, `assert!(scanned >= 20, ..)`. Здесь обход рекурсивный по `src/`.

**Мутация реального исходника в памяти** (`:1256`):
```rust
    let anchor = "broadcast_entities(\"move_node\"";
    assert_eq!(src.matches(anchor).count(), 1, "якорь неуникален или рассылки нет");
    let before = scan("place_service.rs", &src, REGISTRY);
    assert!(!has(&before, "move_node", Kind::MissingBroadcast), "красный уже на исходном тексте");
    let mutated = src.replacen(anchor, "/* removed */ (\"move_node\"", 1);
    assert_ne!(mutated, src, "мутация не применилась");
    let after = scan("place_service.rs", &mutated, REGISTRY);
    assert!(has(&after, "move_node", Kind::MissingBroadcast), "снятие не покраснело");
```

### D-11/D-15: остановка дожидается записей

**`server/mod.rs`:** `DRAIN_GRACE` `:55` (комментарий `:44-54` переписать), `start_server` `:164` (здесь `tokio::spawn` задачи соединения, место для `TaskTracker`), `serve_connection_inner` `:252`:
```rust
                app.clone().oneshot(req)            // :286 — обернуть в отдельную задачу
...
                _ = shutdown.cancelled() => {
                    conn.as_mut().graceful_shutdown();
                    match tokio::time::timeout(DRAIN_GRACE, conn.as_mut()).await {   // :311
```
Сохранить `.with_upgrades()` и ветку отмены TLS-рукопожатия. Комментарий `:233-250` объясняет, почему дроп future не отменяет запись; дополнить, а не удалить. Запуск задачи сервера: `:~404` `tokio::spawn(async move { start_server(..) })`, `ServerHandle { cancel, task, .. }`.

**`writer_worker.rs`:** `drain()` строить по форме `execute`, но через `self.tx.send(job).await` без таймаута:
```rust
        let (reply_tx, reply_rx) = oneshot::channel();
        let job: BoxedJob = Box::new(move |conn| { let _ = reply_tx.send(op(conn)); });
        self.tx.send_timeout(job, self.send_timeout).await.map_err(map_send_timeout)?;
        reply_rx.await.map_err(map_oneshot_recv)?
```
Юнит-тесты рядом (`#[cfg(test)]`, `fresh_conn()`, `spawn_with_capacity`, `sleep` в замыкании).

**Выход приложения.** `trackly-app/src/main.rs:~304` сейчас `.run(tauri::generate_context!())` внутри `rt.block_on`. Аналог `crates/link-app/src/main.rs:163-175`:
```rust
        .build(tauri::generate_context!())
        .expect("...");
    app.run(|_app, event| {
        if let tauri::RunEvent::ExitRequested { api, code, .. } = event { ... }
    });
```

**Тест:** `tests/server_drain_on_stop.rs`: хелперы `connect_tls` `:127`, `write_request` `:145`, `read_response` `:164`, `start_harness` `:213`, тест `:255`; константы `BUDGET`, `HANDLER_WORK`, `READ_WINDOW`. Добавить обработчик с реальным `WriterHandle`, занятым дольше 3 с. Suite `app_server`. `ws_close_on_server_stop` должен остаться зелёным.

### Спайк: окно в `link-app`

**Аналог создания окна:** `notify.rs:133-154`:
```rust
pub fn ensure_window(app: &AppHandle) -> Option<WebviewWindow<Wry>> {
    if let Some(w) = app.get_webview_window(LABEL) { return Some(w); }
    let b = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("notify.html".into()))
        .decorations(false).always_on_top(true).skip_taskbar(true)
        .focusable(false).focused(false).resizable(false)
        .visible(false).shadow(false)
        .accept_first_mouse(true)
        .inner_size(WIDTH_LOGICAL, 100.0)
        .additional_browser_args(BROWSER_ARGS);   // notify.rs:26, те же аргументы обязательны
    #[cfg(any(windows, target_os = "macos"))]
    let b = b.transparent(true);
    b.build().ok()
}
```
Для оверлея `focusable(false)` решить отдельно: кнопка «Закрыть тест» должна нажиматься.

**Рукопожатие ready -> show:** `Gate` в `notify.rs:~165-208` (страница зовёт `link_notify_ready`, показ только после; `lock().unwrap_or_else(|p| p.into_inner())`).

**Геометрия в физических пикселях:** `reposition` `notify.rs:~210` (`set_size(PhysicalSize)` + `set_position(PhysicalPosition)`), чистая функция `place` `:47` и табличные тесты `place_table` `:310` (включая `place_bad_input_does_not_panic`). Отличие: брать `monitor.position()/size()`, а не `work_area()`; перебор всех мониторов.

**Меню трея:** `tray.rs`: `MenuItemModel` `:91`, `menu_model` `:163` (чистая функция, тесты `:~640`), `TrayHandlers` `:182`, `build_menu` `:243`, диспетчер `:339`:
```rust
        .on_menu_event(move |app, event| match event.id().as_ref() {
            ID_OPEN => (on_open)(app),
            ID_ABOUT => (handlers.on_about)(app),
```
Флаг env передавать в `menu_model` аргументом (тест «без флага пунктов нет»). Обработчик только запускает async-задачу.

**main.rs:** плагин `:68-71`
```rust
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::all() - StateFlags::VISIBLE)
                .build(),
```
добавить `.with_filter(|l| !l.starts_with("announce-"))`. `on_window_event` `:144-160` вызывает `apply_close_policy` для любого окна; ветку `announce-*` с `api.prevent_close()` поставить раньше. Новые команды в `generate_handler!` `:78`.

**Права команд:** `commands.rs:57-73`:
```rust
pub const NOTIFY_WINDOW_COMMANDS: &[&str] = &["link_notify_ready", "link_notify_resize", "link_notify_action", "link_notify_hide"];
pub fn window_may_invoke(label: &str, command: &str) -> bool {
    let notify_cmd = NOTIFY_WINDOW_COMMANDS.contains(&command);
    if label == crate::notify::LABEL { return notify_cmd; }
    is_main_window(label) && !notify_cmd && COMMAND_NAMES.contains(&command)
}
```
Добавить `ANNOUNCE_WINDOW_COMMANDS` и исключить их из ветки `main`. Обновить `COMMAND_NAMES` (`:20`), `tests/fixtures/link_commands.json`, тест `:636` `notify_window_gets_only_its_commands` как образец.

**Capability** (по `capabilities/notify.json`):
```json
{ "$schema": "../gen/schemas/desktop-schema.json", "identifier": "announce",
  "description": "...", "windows": ["announce-*"], "permissions": ["core:default"] }
```

**Cargo.toml:** `windows = { workspace = true, features = ["Win32_Media_Audio", "Win32_System_WindowsProgramming"] }` + `"Win32_UI_Shell"`. `objc2-app-kit` добавить в `[target.'cfg(target_os = "macos")'.dependencies]`.

**Каталог лога:** `config.rs:~327` `pub fn user_config_dir(app: &tauri::AppHandle) -> Result<PathBuf, ConfigError>`.

### Спайк: страница в `link-ui`

`vite.config.ts`:
```ts
      input: {
        main: fileURLToPath(new URL('./index.html', import.meta.url)),
        notify: fileURLToPath(new URL('./notify.html', import.meta.url)),
      },
```
`notify.html` (копия с другим title и src; `<script src="/theme-init.js">` сохранить). `src/notify/main.ts`:
```ts
import '@trackly/design/global.scss';
import '@trackly/link-design/global.scss';
import { mount } from 'svelte';
import NotifyApp from './NotifyApp.svelte';
const target = document.getElementById('app');
if (!target) throw new Error('Элемент #app не найден в notify.html');
const app = mount(NotifyApp, { target });
export default app;
```
`scripts/check-link-layout.mjs` сканирует все `.svelte`: [L8] без hex/rgba в `<style>` и без `var(--tr-*` и компонентов kit, [L4] без `fetch(`/`WebSocket`/`{@html`. Токены `--lk-*`, примитивы `@trackly/link-design`.

## Общие паттерны

- **Транзакция в писателе:** `conn.transaction()` -> помощники с `&tx` -> `tx.commit()`; hub, broadcast, SNMP, argon2, файлы вне замыкания. Источник: `link_service.rs:1133`, `auth.rs:663`.
- **Порядок рассылки:** строго после `.await?`. Реестры `entities_changed_gate` и `history_write_sites_gate` привязаны к именам функций; после каждой правки сервиса гонять `--test app_gates`.
- **Авторизация:** `authorize(caller, &Action::X)?` первой строкой метода, до любой записи.
- **Ошибки:** `map_rusqlite`; сообщения пользователю по-русски; тост `pushToast('error', msg)` из формы выше (D-12: отдельного UI отката нет).
- **Гейты:** инвентарь от репозитория, вакуум = провал, мутация с якорем ровно в одном месте, освобождения с причиной >= 40 символов.
- **Приватность:** вымышленные данные в тестах, скриншотах и логе спайка; в лог не писать имя компьютера, пользователя, заголовки окон.

## Нет аналога

| Кусок | Роль | Поток | Что использовать |
|---|---|---|---|
| Уровень `NSWindow` и collection behavior (macOS, `objc2-app-kit`) | utility | event-driven | RESEARCH, Паттерн 6; код `[ASSUMED]` |
| `SHQueryUserNotificationState` и состояние ОС macOS | utility | polling | RESEARCH, Паттерн 6; по стилю `cfg`-модулей смотреть `crates/link-app/src/sound.rs`, `system_notify.rs` (не читались) |
| Файловый лог спайка (у `link-app` нет `tracing-subscriber`) | utility | file-I/O | простая дозапись в `user_config_dir` |

## Метаданные

**Где искали:** `ui/scripts`, `ui/src/{pages,features}`, `packages/transport`, `crates/trackly-app/{src,tests}`, `crates/trackly-infra/src/db`, `crates/link-app`, `link-ui`, `.github/workflows`.
**Замечание:** инвентарь мест DBT-02 взят из RESEARCH и здесь не перепроверялся; источник истины после реализации - новый гейт.
