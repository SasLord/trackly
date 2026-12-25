---
phase: 53-debt-overlay-spike
reviewed: 2026-12-26T00:00:00Z
depth: standard
files_reviewed: 64
files_reviewed_list:
  - .github/workflows/ci-fast.yml
  - crates/link-app/Cargo.toml
  - crates/link-app/capabilities/announce.json
  - crates/link-app/src/commands.rs
  - crates/link-app/src/lib.rs
  - crates/link-app/src/main.rs
  - crates/link-app/src/os_state.rs
  - crates/link-app/src/overlay.rs
  - crates/link-app/src/tray.rs
  - crates/link-app/tests/fixtures/link_commands.json
  - crates/link-app/tests/state_contract.rs
  - crates/trackly-app/src/context.rs
  - crates/trackly-app/src/dto/printer.rs
  - crates/trackly-app/src/http/auth.rs
  - crates/trackly-app/src/http/health.rs
  - crates/trackly-app/src/http/printers.rs
  - crates/trackly-app/src/http/settings.rs
  - crates/trackly-app/src/http/ws.rs
  - crates/trackly-app/src/main.rs
  - crates/trackly-app/src/server/mod.rs
  - crates/trackly-app/src/services/auth.rs
  - crates/trackly-app/src/services/backup_service.rs
  - crates/trackly-app/src/services/link_build_service.rs
  - crates/trackly-app/src/services/link_service.rs
  - crates/trackly-app/src/services/org_db_service.rs
  - crates/trackly-app/src/services/place_service.rs
  - crates/trackly-app/src/services/request_service.rs
  - crates/trackly-app/src/services/supervisor.rs
  - crates/trackly-app/src/tauri_cmds/auth.rs
  - crates/trackly-app/src/tauri_cmds/health.rs
  - crates/trackly-app/src/tauri_cmds/printers.rs
  - crates/trackly-app/tests/audit_author_p2.rs
  - crates/trackly-app/tests/im_disable_paths_gate.rs
  - crates/trackly-app/tests/printers_admit.rs
  - crates/trackly-app/tests/report_movements.rs
  - crates/trackly-app/tests/report_requests.rs
  - crates/trackly-app/tests/reports_period_required.rs
  - crates/trackly-app/tests/server_drain_on_stop.rs
  - crates/trackly-app/tests/specta_roundtrip.rs
  - crates/trackly-app/tests/suites/auth.rs
  - crates/trackly-app/tests/suites/gates.rs
  - crates/trackly-app/tests/suites/places.rs
  - crates/trackly-app/tests/suites/server.rs
  - crates/trackly-app/tests/templates_status.rs
  - crates/trackly-app/tests/tx_atomicity_gate.rs
  - crates/trackly-app/tests/tx_rollback_accounts.rs
  - crates/trackly-app/tests/tx_rollback_places.rs
  - crates/trackly-app/tests/tx_rollback_settings.rs
  - crates/trackly-infra/src/db/writer_worker.rs
  - crates/trackly-infra/src/repos/places_sqlite.rs
  - link-ui/announce.html
  - link-ui/src/announce/AnnounceApp.svelte
  - link-ui/src/announce/main.ts
  - link-ui/src/lib/linkApi.ts
  - link-ui/vite.config.ts
  - ui/package.json
  - ui/scripts/check-about-attribution.mjs
  - ui/scripts/check-ws-protocol-version.mjs
  - ui/src/features/printers/DiscoveryModal.svelte
  - ui/src/features/printers/PrintersPage.svelte
  - ui/src/features/printers/api.ts
  - ui/src/features/settings/AboutSettings.svelte
  - ui/src/features/settings/SettingsSubNav.svelte
  - ui/src/pages/SettingsPage.svelte
findings:
  critical: 0
  warning: 7
  info: 8
  total: 15
status: issues_found
---

# Фаза 53: отчёт ревью кода

**Проверено:** 2026-12-26
**Глубина:** standard (смотрелся diff `ae97bc5c^..HEAD`, вызываемый код по необходимости)
**Файлов:** 64
**Статус:** issues_found

## Сводка

Перевод записей на одну транзакцию (настройки, AD, сеть, бэкап, реквизиты, supervisor, места + `*_in_tx`, сборки Link, отзыв входов Link при блокировке/удалении/отклонении) сделан корректно. Каждое замыкание с `transaction()` коммитит на успешном пути. Побочные эффекты (`apply_user_revoke_effects`, рассылки) вызываются только после коммита. `move_node_in_tx` и `delete_hard_in_tx` вызываются только внутри транзакции сервиса, а у трейтовых обёрток своя транзакция осталась. Тесты отката на триггерах `RAISE(ABORT)` сделаны добротно, данные в них вымышленные («Иванов И.И.», «Смирнов С.С.»). Реальных данных организации или людей в diff нет.

Блокеров не найдено. Основные претензии:
- закрытие выходного drain не полное: команды Tauri и фоновые задачи не отслеживаются, а `start_server_on_addr` идёт мимо трекера, и гейт D-15 этого не видит;
- принтер, который заведён, но не прочитан после коммита, попадает в `failed`;
- у гейта атомарности есть незаявленные слепые зоны;
- в спайке Link окно уничтожается из синхронной команды, вызванной этим же окном.

## Предупреждения

### WR-01: `start_server_on_addr` запускает сервер с новым `TaskTracker`, и гейт D-15 этого не замечает

**Файл:** `crates/trackly-app/src/server/mod.rs:375-391`, `crates/trackly-app/tests/server_drain_on_stop.rs` (`src_starts_server_only_with_request_tracker`)
**Проблема:** публичная `start_server_on_addr` вызывает `start_server_with_drain(..., TaskTracker::new(), ...)`. Запросы сервера, поднятого через неё, не попадают в `ctx.request_tracker`, и выход из приложения их не ждёт. Гейт проверяет только две вещи: голые вызовы `start_server(` и то, что строка `ctx.request_tracker.clone()` встречается ровно 3 раза. Вызовы `start_server_with_drain` внутри `start_server` и `start_server_on_addr` он засчитывает в `tracked`. Значит, новый вызов `start_server_on_addr(...)` в `src/` пройдёт гейт зелёным и молча вернёт обрыв запросов на выходе. Сейчас в `src/` эту функцию никто не вызывает.
**Исправление:** удалить `start_server_on_addr` (или перенести под `#[cfg(test)]`/`test_support`) либо принимать трекер параметром. В гейт добавить `start_server_on_addr` в список запрещённых вызовов наряду с `start_server`:
```rust
if call_count(&source, "start_server") > 0 || call_count(&source, "start_server_on_addr") > 0 {
    bare.push(file);
}
```

### WR-02: drain на выходе не покрывает команды Tauri и фоновые задачи

**Файл:** `crates/trackly-app/src/main.rs:43-61`
**Проблема:** `drain_before_exit` ждёт `request_tracker` (только HTTP) и ставит в очередь писателя пустое задание. Десктопные `#[tauri::command]` выполняются на собственном рантайме Tauri (`tauri::async_runtime::set` не вызывается) и в трекер не попадают. Supervisor, бэкап и опрос SNMP тоже. Если команда отправит задание писателю после пустого задания drain, оно потеряется. Пострадают и функции из `MULTI_WRITES` с категорией `Independent`, у которых несколько замыканий (например, `resolve_tauri_identity` + действие): они будут выполнены частично. Комментарий в коде («дождаться начатых и очереди писателя») обещает больше, чем делается.
**Исправление:** либо честно сузить документацию D-15 до «HTTP-запросы и задания, поставленные до вызова», либо оборачивать команды Tauri в общий трекер. Например, вызывать `tauri::async_runtime::set(runtime)`, а в обёртке `invoke_handler` порождать обработку через `ctx.request_tracker.spawn`. Для фоновых задач ждать завершения через их `JoinHandle` после `shutdown.cancel()`.

### WR-03: принтер, заведённый в БД, попадает в `failed`

**Файл:** `crates/trackly-app/src/tauri_cmds/printers.rs:337-349`, `ui/src/features/printers/DiscoveryModal.svelte:103-112`
**Проблема:** если `get_by_device_id` упал после коммита, `admit_one` возвращает `Err(Conflict { "Принтер заведён, но …" })`, и `build_printers_admit` кладёт адрес в `report.failed`. В итоге `failed.length > 0`, а в сводке «не заведено» стоит принтер, который в базе есть. UI оставляет этот адрес выбранным (код ошибки `Conflict`, а не `Duplicate`). Повторное нажатие даёт `Duplicate`, то есть пользователь видит две разные «ошибки» по одному успешно созданному принтеру. Общий счётчик `created` занижен, а `onPartial` не вызывается, если других созданных не было, и список не обновляется.
**Исправление:** выделить для этого случая отдельный исход, например `error_code: "CreatedUnread"`. В UI снимать такой адрес с выбора и всегда вызывать `refresh`:
```rust
Err(AppError::Conflict { .. }) /* после коммита */ => report.failed.push(PrinterAdmitFailure {
    ip, error_code: "CreatedUnread".into(), error_message: "...".into() })
```
```ts
...result.failed.filter((f) => f.error_code === 'Duplicate' || f.error_code === 'CreatedUnread').map((f) => f.ip),
// и: if (count > 0 || result.failed.some(f => f.error_code === 'CreatedUnread')) onPartial(count);
```

### WR-04: проверка «IP уже занят» молча отключается при ошибке чтения и больше 10 000 принтеров

**Файл:** `crates/trackly-app/src/tauri_cmds/printers.rs:228-249`
**Проблема:** при ошибке `repo.list` (а также `JoinError`) проверка превращается в `false` через `unwrap_or(false)`, а список ограничен `limit: 10_000`. В обоих случаях дубликат не распознаётся, и принтер заводится повторно. Теперь пакетная приёмка явно обещает пользователю пункт «Принтер с этим адресом уже существует» (D-14), поэтому тихий пропуск проверки противоречит контракту. Код перенесён без изменений, но сигнатура и семантика `admit_one` новые.
**Исправление:** искать точечным запросом `SELECT 1 FROM printers WHERE ip_address = ?1` и пробрасывать ошибку в `failed`, не делая вид, что дубликата нет:
```rust
let is_duplicate = spawn_blocking(move || repo.exists_by_ip(&readers.acquire(), &ip_clone))
    .await.map_err(|e| AppError::Internal { source_chain: e.to_string() })??;
```

### WR-05: у гейта атомарности есть слепые зоны, не перечисленные в шапке

**Файл:** `crates/trackly-app/tests/tx_atomicity_gate.rs:20-29, 37-59, 442-470`
**Проблема:** в шапке перечислены не все места, которых гейт не видит:
1. Сканируется только `crates/trackly-app/src`. Репозитории `trackly-infra/src/repos/*`, которые получают `&Connection` и выполняют несколько операторов, проверяются только косвенно, через `conn_calls`, и только когда их вызывают без транзакции.
2. Нет проверки, что замыкание с `transaction()` коммитит на каждом успешном пути. `return Ok(..)` после записи без `tx.commit()` молча откатывает данные и сообщает об успехе, а R1–R4 считают такую функцию атомарной. Сейчас таких мест не нашлось (эвристический проход по `return Ok` до `commit` дал только ложные срабатывания), но гейт их не удержит.
3. Для `SINGLE_WRITES` проверяются только числа `sql`/`conn_calls`. Если заменить в существующем замыкании чтение (`query_row`) на запись (`execute`) с тем же числом вызовов, R1 останется зелёным (`logout`, `device_channel_opened`, `revoke_invite` с `sql=2`).
**Исправление:** добавить эти пункты в раздел «Слепые зоны» шапки. Для п. 2 ввести правило R5: в замыкании с транзакцией каждый `return Ok(` и хвостовое выражение после первой записи через `tx.` должны идти после `.commit(`. Для п. 3 сверять не общее число `sql`, а пару (число записей `execute|execute_batch|insert`, число чтений).

### WR-06: `link_announce_close` уничтожает вызвавшее окно из синхронной команды

**Файл:** `crates/link-app/src/commands.rs:530-541`, `crates/link-app/src/overlay.rs:370-386`
**Проблема:** синхронные команды Tauri 2 выполняются на главном потоке внутри обработки IPC-сообщения webview. `link_announce_close` вызывает `close_all`, а тот вызывает `window.destroy()` для того самого `announce-N`, чьё сообщение сейчас обрабатывается. WebView2 не рассчитан на уничтожение контроллера изнутри его собственного обработчика: возможны повторный вход или падение на Windows. Ответ на `invoke` при этом теряется (промис в странице не разрешится, но здесь это неважно). Работа кнопки подтверждена только на macOS (коммит `1ca66abd`). В памяти проекта уже есть урок «async для команд, создающих окно» (фаза 51), и для уничтожения окна риск того же рода.
**Исправление:** сделать команду `async` или отложить уничтожение на следующую итерацию цикла событий:
```rust
#[tauri::command]
pub async fn link_announce_close(app: tauri::AppHandle, window: tauri::WebviewWindow) -> Result<(), LinkCmdError> {
    if !overlay::caller_allowed(overlay::spike_enabled(), window.label()) { return Err(...); }
    let a = app.clone();
    let _ = app.run_on_main_thread(move || overlay::close_all(&a));
    Ok(())
}
```

### WR-07: `ready()` не проверяет поколение набора окон, поэтому автозакрытие может сработать раньше 60 с

**Файл:** `crates/link-app/src/overlay.rs:291-313`
**Проблема:** `ready` находит прямоугольник по одной лишь метке и вызывает `session().arm()` без привязки к `request`/`windows`. Метки (`announce-0`, …) переиспользуются между наборами. Если старое окно не успело уничтожиться за 2 с ожидания (`DESTROY_WAIT_STEPS`) или его `ready` пришёл поздно, оно получает прямоугольник и показ из нового набора. Его `arm()` занимает флаг `armed` нового набора, и 60-секундный таймер стартует от «чужого» показа, а не от показа нового окна. Кроме того, если `request` сменился посреди `open` (новый «показать через 10 с»), уже созданные окна `0..i-1` остаются с прямоугольниками и по своему `ready` показываются неполным набором.
**Исправление:** хранить в `rects` поколение `windows` и проверять его в `ready`. Окна, созданные до смены `request`, уничтожать в ветке `return` внутри `open`:
```rust
if s.request != request { drop(s); destroy_windows(&app); return; }
```

## Замечания (Info)

### IN-01: `WriterHandle::drain` выдаёт закрытый канал за `WriteQueueBusy`

**Файл:** `crates/trackly-infra/src/db/writer_worker.rs:112-122`
**Проблема:** `send` без таймаута падает только при мёртвом worker'е, но ошибка отображается в `WriteQueueBusy`. В журнале выхода будет «writer drain failed: busy», хотя писатель на самом деле умер.
**Исправление:** отдавать `AppError::Internal { source_chain: "writer worker closed" }`.

### IN-02: хотя бы один зависший обработчик заставляет каждый выход ждать полные 15 с

**Файл:** `crates/trackly-app/src/server/mod.rs:311-324`, `crates/trackly-app/src/main.rs:43-61`
**Проблема:** задача обработчика, которую соединение бросило по `IN_FLIGHT_CEILING`, остаётся в `request_tracker` навсегда (это закреплено тестом `hung_request_connection_is_dropped_after_ceiling`). Тогда `request_tracker.wait()` на выходе всегда упирается в `EXIT_DRAIN_CEILING`, и закрытие окна или перезапуск при переносе БД зависают на 15 с без видимой причины.
**Исправление:** при выходе писать в журнал число незавершённых задач (`tracker.len()`). Можно показывать в UI «Завершение…».

### IN-03: эвристика «читаемая причина конфликта» не учитывает «ё/Ё»

**Файл:** `crates/trackly-app/src/tauri_cmds/printers.rs:191`
**Проблема:** `matches!(c, 'а'..='я' | 'А'..='Я')` не включает `ё`/`Ё`. Практически безвредно, так как в русском тексте почти всегда есть и другие буквы, но условие неточное.
**Исправление:** `matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё')`.

### IN-04: окнам `announce-*` выдан весь `core:default`

**Файл:** `crates/link-app/capabilities/announce.json:6`
**Проблема:** странице спайка нужны только две команды приложения, а `core:default` открывает ей `core:event` (emit/listen по всему приложению) и геттеры окон и webview. Это повторяет `notify.json`, но для окна, которое может появиться над всеми окнами пользователя, стоит выдать минимум.
**Исправление:** оставить только `core:event:allow-listen`/`allow-unlisten`, если они нужны, либо пустой список плюс собственные команды через `window_may_invoke`.

### IN-05: при показанном оверлее нет выхода с клавиатуры, а трей перекрыт

**Файл:** `link-ui/src/announce/AnnounceApp.svelte:30-34`, `crates/link-app/src/overlay.rs:320-347`
**Проблема:** Enter, пробел и Esc гасятся (D-01). На macOS уровень окна `NSStatusWindowLevel + 1` перекрывает строку меню, поэтому пункт трея «Тест: убрать окно» недоступен. На Windows окно перекрывает панель задач. Закрыть окно можно только мышью по кнопке, а если страница сломается после `ready`, то только автозакрытием через 60 с. Для спайка за флагом это допустимо, но для фазы 61 это следует учесть явно.
**Исправление:** зафиксировать в выводах спайка. Для фазы 61 предусмотреть аварийное сочетание клавиш.

### IN-06: `start_session` перезапускает запись лога и по пункту «убрать окно»

**Файл:** `crates/link-app/src/overlay.rs:200-204`
**Проблема:** `os_state::start_session(app)` вызывается до разбора действия, поэтому `Remove` тоже начинает новую 120-секундную сессию и вытесняет текущую. Если это не задумано, лог «только записывать состояние» обрывается и начинается заново при уборке окна.
**Исправление:** вызывать `start_session` только для `ShowNow`/`ShowDelayed`/`ShowOpaque`/`RecordOnly`.

### IN-07: `POST /api/v1/health` открыт без сессии

**Файл:** `crates/trackly-app/src/http/health.rs:22`
**Проблема:** новых данных маршрут не раскрывает (версия и `schema_version`, как у GET), но теперь это ещё один публичный POST. Отмечаю только для реестра поверхности атаки. Если «О программе» видят лишь авторизованные пользователи, POST можно было бы закрыть `session_identity`.
**Исправление:** по желанию добавить проверку сессии в POST-ветку или оставить как есть и внести в реестр угроз.

### IN-08: атрибуция Twemoji видна только тем, у кого есть доступ к «Настройкам»

**Файл:** `ui/src/features/settings/AboutSettings.svelte`, `ui/src/pages/SettingsPage.svelte:66-68`
**Проблема:** эмодзи видят и сотрудники в LAN-браузере, и пользователи Link, а раздел «О программе» есть только на странице настроек. Гейт `check-about-attribution.mjs` удерживает строку, но не её доступность другим ролям. Требование «reasonable manner» CC-BY для пользователей без доступа к настройкам, скорее всего, не выполнено.
**Исправление:** продублировать короткую атрибуцию в доступном всем месте (подвал или меню пользователя, «О программе» Link) либо явно принять решение в DBT-03.

---

_Проверено: 2026-12-26_
_Ревьюер: Claude (gsd-code-reviewer)_
_Глубина: standard_
