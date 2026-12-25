# Phase 53: Долг v1.5 и спайк окна «поверх всех» - Research

**Researched:** 2026-12-25
**Domain:** транзакционность SQLite single-writer, гейты CI, Tauri 2 multi-window (Windows/macOS)
**Confidence:** HIGH по коду репозитория; MEDIUM/LOW по поведению окна на живых ОС (это и есть предмет спайка)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions (CONTEXT: Implementation Decisions)

### Спайк окна «поверх всех»
- **D-01:** Спайк делается **внутри настоящего Link за флагом** (скрытая тестовая команда/кнопка, по умолчанию выключена), а не отдельным мини-приложением: проверяются реальный трей, автозапуск, сеанс RDS. Код окна (метки `announce-*`, отдельная страница, capabilities) пишется так, чтобы стать основой фазы 61, но продуктового поведения объявлений в нём нет.
- **D-02:** Стенды. macOS — на dev-Mac (перекрытие полноэкранного приложения, строки меню, Dock; прозрачность без `macos-private-api`). Windows и RDS — **«как обычно»**: промежуточная сборка Link через release-пайплайн (draft), пользователь прогоняет её на тестовой Windows-машине по пошаговому чек-листу HUMAN-UAT. Два монитора с разным масштабом проверяются, если есть на стенде; иначе UNVERIFIED. Linux (X11/Wayland) на этой фазе недоступен → UNVERIFIED с выводом из исследования.
- **D-03:** Фаза не закрывается без Windows-прогона (Windows — основная платформа, PRS-10 гарантирует прежде всего её). Если Windows-машина временно недоступна — фаза остаётся human_needed, и прогон обязателен **до** `/gsd-plan-phase 61`.
- **D-04:** В тот же спайк входит проверка **отложенного показа** (PRS-06): логировать состояние ОС — заблокирован экран, презентация (PowerPoint), демонстрация экрана в конференции, полноэкранное/D3D-приложение, блокировка RDS-сеанса — в тех же заходах на стенд. На Windows — `SHQueryUserNotificationState`; на macOS — что удастся определить.
- **D-05:** macOS: если чужие полноэкранные приложения перекрываются только через `NSPanel` (`tauri-nspanel`, включает `macos-private-api`) — **это допустимо**, Link не в App Store и не нотаризуется. Сначала пробовать без плагина (уровень окна через `objc2-app-kit`), плагин — только если живая проверка покажет необходимость.
- **D-06:** Результат спайка, который принимает пользователь: **таблица «сценарий × ОС → перекрывает / нет / UNVERIFIED»** со скриншотами (без реальных данных, см. ограничение приватности) **плюс предложенная новая формулировка PRS-10** со списком исключений. После утверждения пользователем формулировка вносится в `.planning/REQUIREMENTS.md`.

### Атрибуция Twemoji (DBT-03)
- **D-07:** Место — новый раздел **«Настройки» → «О программе»** в Trackly (версия + сторонние лицензии), по образцу `link-ui/src/components/AboutModal.svelte`: текст «Эмодзи: Twemoji (CC-BY 4.0, jdecked/twemoji)» и ссылка на текст лицензии.
- **D-08:** Одного места достаточно: интерфейс сотрудника в браузере отдельную атрибуцию **не получает**, подвал пикера эмодзи не трогаем.
- **D-09:** Гейт проверяет наличие фразы атрибуции в UI Trackly (не только файла лицензии) — как требует todo.

### Транзакции (DBT-02)
- **D-10:** **Сплошной инвентарь от репозитория**, а не старый список из 4 методов: все сервисы, включая чат, Link, вложения, появившиеся после 2026-11-21. Каждый метод с ≥2 записями — одна транзакция в одном замыкании писателя, либо записанное обоснование «ветки взаимоисключающие». Плюс гейт, не дающий появиться новым таким методам (инвентарь сверять ОТ репозитория, освобождения кодировать явно, проверять мутацией реального исходника).
- **D-11:** Хвост **«остановка сервера посреди запроса»** входит в фазу: остановка дожидается уже поставленных в очередь записей (устранение, а не только `DRAIN_GRACE`), плюс живая проверка «остановить сервер в момент создания акта по LAN» в общем Windows-чек-листе. Угрозы UF-1 (основная) и UF-2 (закрыта гейтом `check-ws-disconnect-toast`) из `41.7-SECURITY.md` вносятся в реестр угроз фазы.
- **D-12:** При откате пользователь видит **существующий тост ошибки и прежнее состояние** экрана; специального UI «ничего не сохранено» не делаем.

### Claude's Discretion
- DBT-01: способ единого источника версии WS-протокола (общая константа/генерация/гейт-сверка) и форма гейта CI — на усмотрение планировщика; условие — расхождение любой из трёх копий валит CI.
- Конкретный механизм флага спайка в Link (переменная окружения, скрытая команда меню трея и т. п.).
- Номер промежуточной сборки Link — сверить с выпущенными до сборки (следующий ≥ 0.0.14).

### Folded Todos
- `2026-11-21-wr02-multi-execute-transactional.md` — WR-02 ревью 41.7: инвентарь методов с несколькими `writer.execute`, DRAIN_GRACE, живая UAT остановки, реестр угроз UF-1/UF-2. Покрывается D-10–D-12.
- `2026-12-14-twemoji-attribution-trackly.md` — атрибуция Twemoji в Trackly. Покрывается D-07–D-09.

### Deferred Ideas (OUT OF SCOPE)

- Linux X11/Wayland — живая проверка окна вместе с долгом LNK-11/DST-04/UPD-04 в фазе 62.
- Атрибуция в интерфейсе сотрудника / подвале пикера эмодзи — отклонена (D-08), не делать без нового решения.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description (сжато) | Research Support |
|----|---------------------|------------------|
| DBT-01 | Расхождение трёх копий версии WS-протокола валит CI | Паттерн 1 |
| DBT-02 | Многошаговые записи атомарны; инвентарь от репозитория | Инвентарь, Паттерны 2-4 |
| DBT-03 | Атрибуция Twemoji CC-BY 4.0 находима в Trackly | Паттерн 5 |

Спайк не имеет своего REQ-ID: это критерий успеха 4, его результат переписывает PRS-10 и даёт данные для PRS-06.
</phase_requirements>

## Summary

DBT-02 больше, чем говорит todo. Кроме «два `writer.execute` подряд» есть второй, не учтённый там класс: **одно замыкание писателя без `conn.transaction()` с несколькими `INSERT/UPDATE`** (autocommit, половина записи остаётся при ошибке). Всего 179 мест `writer.execute` в `crates/trackly-app/src`, из них 137 открывают транзакцию, 42 нет; среди 42 шесть реально пишут несколько раз. [VERIFIED: codebase, скрипт разбора по HEAD]

DBT-01 решается почти бесплатно: `trackly-app` уже зависит от `link-proto`, поэтому обе Rust-копии сводятся к одной константе, а TS-копию сверяет гейт. DBT-03 - новый раздел настроек из трёх небольших правок.

Для спайка новые пакеты не нужны (кроме условного `tauri-nspanel` на macOS). Две неочевидные вещи: у Link **нет подписчика `tracing`** (лог спайка надо писать самим) и промежуточная сборка Link идёт через `release-link.yml`, а не `release.yml` (неточность в CONTEXT).

**Primary recommendation:** порядок волн: DBT-01 и DBT-03 параллельно; DBT-02 (правки, затем гейт, затем дренаж остановки); спайк отдельным потоком, заканчивающийся human-UAT (macOS на dev-Mac, Windows/RDS по чек-листу вместе с живой проверкой остановки сервера).

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Версия WS-протокола | `link-proto` (общий крейт) | `packages/transport` (копия под гейтом) | единственный крейт, видимый и серверу, и Link |
| Атомарность записей | сервисный слой `trackly-app` | writer worker `trackly-infra` | транзакция живёт в замыкании писателя |
| Остановка сервера / дренаж | `trackly-app/src/server` | `main.rs` (выход приложения) | accept-loop и задачи соединений свои, не `axum::serve` |
| Атрибуция Twemoji | `ui` (настройки) | - | статический текст, версия из сервера |
| Окно поверх всех | `link-app` (Rust, нативный код) | `link-ui/announce.html` | уровень и геометрия окна только из Rust |
| Состояние ОС для отложенного показа | `link-app` (Rust) | - | webview этого не видит |

## Project Constraints (from CLAUDE.md)

- Репозиторий публичный: никаких реальных данных организации и людей в коде, тестах, скриншотах, `.planning/`. Скриншоты и лог спайка - только вымышленные данные; в лог спайка не писать заголовки чужих окон, имя компьютера и пользователя.
- SQLite WAL, единая точка записи через backend-слой; `rusqlite`, не `sqlx`.
- Portable: ничего в системные пути сверх уже существующих у Link; `clippy.toml` запрещает `tauri::Manager::path` и `dirs::*` (для лога спайка использовать существующий `config::user_config_dir`).
- UI только на русском.
- Версии брать из `Cargo.toml`/`Cargo.lock`, не из CLAUDE.md: Rust 1.92.0 (`rust-toolchain.toml`), tauri 2.12.7, tao 0.37.3, wry 0.57.3, windows 0.62.2, rusqlite 0.41. [VERIFIED: codebase]
- Изменения только через GSD-процесс.

## Standard Stack

| Библиотека | Версия | Назначение | Статус |
|---------|---------|---------|--------------|
| `rusqlite` | 0.41 | `conn.transaction()` / savepoint | уже в дереве |
| `tokio-util` | 0.7 (`rt`) | `TaskTracker` для задач соединений, `CancellationToken` | уже в дереве [VERIFIED: Cargo.toml] |
| `objc2-app-kit` | 0.3.2 | уровень окна и collection behavior на macOS | уже в `Cargo.lock`; новое прямое ребро для `link-app`, фича `NSWindow` |
| `windows` | 0.62.2 | `SHQueryUserNotificationState` | уже в дереве; добавить фичу `Win32_UI_Shell` в `crates/link-app/Cargo.toml` [VERIFIED: registry source] |
| `tauri-plugin-window-state` | 2.5.x | `Builder::with_filter(\|label\| bool)`, `false` = не сохранять | [VERIFIED: registry source] |
| `tauri-nspanel` | 2.1.1 | только если `NSWindow` не перекрывает чужой fullscreen (D-05) | [ASSUMED], условный |

Альтернативы для macOS `CGSessionCopyCurrentDictionary` (блокировка экрана) - через `objc2-core-graphics`/FFI; наличие нужной фичи в дереве не проверялось. [ASSUMED]

## Package Legitimacy Audit

| Package | Registry | Source Repo | slopcheck | Disposition |
|---------|----------|-------------|-----------|-------------|
| `objc2-app-kit` 0.3.2 | crates.io | madsmtm/objc2 | не запускался | уже в `Cargo.lock`, нового кода не приносит |
| `tauri-nspanel` 2.1.1 | crates.io (`cargo info`) | github.com/ahkohd/tauri-nspanel, MIT/Apache-2.0 | не запускался (`slopcheck install` ставит пакет, в рамках исследования не выполнялся) | [ASSUMED]; `checkpoint:human-verify` перед добавлением |

`tauri-nspanel` тянет `tauri` с фичей `macos-private-api` и `pastey`. [VERIFIED: registry source] Возраст и загрузки не проверялись.

## Инвентарь DBT-02 (по HEAD, 2026-12-25)

Метод: разбор тел функций всех `crates/*/src/**/*.rs` без `#[cfg(test)]`, точки записи = `writer.execute` плюс транзитивные вызовы владельцев записи (в том же файле и через поля `ctx.<service>`), отдельно циклы и замыкания без транзакции. Запись через `writer` вне `trackly-app` не найдена. Это эвристика: гейт из Паттерна 3 должен переснять инвентарь и стать источником истины.

Пути относительно `crates/trackly-app/src/`.

### A. Нужна транзакция: одно замыкание, несколько записей без `transaction()`

| Место | Что пишет | Правка |
|---|---|---|
| `http/settings.rs:214` `build_settings_set_network` | 3 upsert `app_settings` | tx |
| `tauri_cmds/auth.rs:329` `build_settings_set_network_tauri` | те же 3 upsert (копия) | вынести в одну общую функцию с tx |
| `services/backup_service.rs:243` `set_config` | до 3 `upsert_setting` | tx |
| `services/org_db_service.rs:~375` `migrate_from_org_json` | 2 UPDATE `org_settings` | tx; важно: после ошибки файл не переименовывать (уже так) |
| `services/link_build_service.rs:1035` `record_check` | 2 UPDATE `link_devices` | tx |
| `services/supervisor.rs:340` `seed_supervisor_tasks` | 2 INSERT OR IGNORE | tx |

### B. Нужна транзакция: несколько замыканий в одной операции

| Место | Проблема | Правка |
|---|---|---|
| `services/auth.rs:628` `force_admin_provisioning` (ветки escalate / activate_pending / revive_blocked) | запись ветки, затем отдельная запись `sync_active_user_name` | передать обновление ФИО внутрь замыкания ветки (helper `*_on(&tx)`), сохранить 4 защиты 260805-wik |
| `http/auth.rs:411-416` и `tauri_cmds/auth.rs:468-473` (настройки AD) | 3 независимых `set_ad_*` | один метод `AuthService::set_ad_settings` с одной tx |
| `services/auth.rs:1903` `update_user` -> `revoke_link_logins` | отзыв входов Link после коммита, ошибка только в warn | выделить `revoke_user_logins_on(&tx, ..)` из `link_service.rs:1133`; разрыв живых каналов (hub) оставить после коммита |
| `services/auth.rs:2100` `delete_user` -> то же | то же | то же |
| `services/request_service.rs:1113` `reject_ad_register` -> `link.revoke_user_logins` | то же (переход статуса заявки, критерий 2 ROADMAP) | то же |
| `services/attachment_admin.rs:88` `run_integrity_scan` | удаление сирот и сохранение отчёта раздельно | записать отчёт в том же замыкании либо освободить (отчёт диагностический) |

### C. Ветки взаимоисключающие (освобождение с причиной)

| Место | Почему |
|---|---|
| `request_service.rs:589` `transition` | `reject_ad_register` делает ранний `return`; сам переход - одна tx |
| `auth.rs:542` `on_ad_bind_success` | ветки `match` |
| `auth.rs` `reuse_or_create_pending_registration`, `ensure_open_restore_request` | два `commit()`, первый в ветке раннего возврата |
| `chat_service.rs:467` `send` | `discard_inner` только в ветке `Closed`, где первое замыкание ничего не записало |
| `im_moderation_service.rs:741` `mode_set` | `if/else` |
| `printer_service.rs:343` `poll_single` | `match` по результату SNMP, обе ветки с tx |
| `tauri_cmds/link.rs:468` `build_link_builds_device_pin` | pin или unpin |
| `link_build_service.rs:615` `add_build`, `link_service.rs:417` `set_hidden` | замыкание без tx, но в каждой ветке ровно одна запись (проще добавить tx и не освобождать) |

### D. Последовательность независимых операций (не подпадает под «взаимоисключающие», см. Open Question 1)

| Место | Природа |
|---|---|
| `device_service.rs:2425` `import_csv_commit` | построчный импорт с отчётом об ошибках по строкам |
| `tauri_cmds/printers.rs:144` `build_printers_admit` | пакет по IP; ошибка на N-м оставляет первые N-1 и возвращает только ошибку |
| `supervisor.rs` `tick` / `run_db_backup` / `run_log_retention` | автомат: claim, долгая работа, mark |
| `printer_service.rs` `poll_all`, `run_poll_task` | независимый опрос принтеров |
| `im_service.rs:1506` `forward` | одна tx + savepoint на адресата (уже атомарно по замыслу) |
| `http/link.rs` `handler_login`, `complete_sso_login`; `http/auth.rs` `build_auth_login` | вход, затем запись входа устройства и сессии |
| `http/link_device_ws.rs` `device_ws_loop`; `context.rs` `build`; `tauri_cmds/users.rs` (`resolve_tauri_identity` + действие) | разные события / шаги старта / чтение личности |
| `main.rs:101` self-test | диагностика |

`requests` / акты / устройства / картриджи / группы / ремонты: остальные методы имеют одно замыкание с tx. [VERIFIED: codebase]

## Architecture Patterns

### Поток остановки и спайка

```
«Остановить сервер» -> cancel token -> accept-loop break
   -> каждое соединение: graceful_shutdown (новые запросы не принимаются)
        -> начатый запрос (handler в своей задаче) -> writer mpsc -> commit -> broadcast -> ответ
        -> только зависшее дольше потолка соединение обрывается
Выход приложения -> cancel -> tracker.wait (с потолком) -> writer.drain() -> exit

Трей Link (только при флаге) -> async-задача -> по окну announce-N на монитор
   -> announce.html: ready -> Rust: позиция/размер (физ. px) -> show -> уровень окна
   -> раз в 1 с: состояние ОС + набор мониторов -> файл лога спайка
   -> «Закрыть тест» -> destroy всех announce-*
```

### Паттерн 1 (DBT-01): одна Rust-константа + гейт TS

- `crates/link-proto/src/update.rs`: оставить `SUPPORTED_WS_PROTOCOL` как источник.
- `crates/trackly-app/src/http/ws.rs:90`: `pub const WS_PROTOCOL_VERSION: u32 = link_proto::SUPPORTED_WS_PROTOCOL;` (`link_device_ws.rs` использует её, менять не надо; `link-app/connection.rs` уже читает `link_proto`).
- `packages/transport/src/ws.ts:88`: литерал остаётся. **Не переименовывать** идентификатор и выражение `if (msg.protocol !== WS_PROTOCOL_VERSION) {`: на него якорится мутация `ui/scripts/check-ws-resync.mjs:565`. [VERIFIED: codebase]
- Новый `ui/scripts/check-ws-protocol-version.mjs` с `--selftest`, оба вызова в `pnpm lint` (этого требует `check-lint-selftest-wiring`). Гейт: (1) извлечь число из `update.rs` и `ws.ts`, не найдено = провал (не SKIP); (2) равенство; (3) в `ws.rs` определение ссылается на `link_proto::`, а не числовой литерал - так снятие алиаса тоже краснеет; (4) комментарии вырезать `_strip.mjs`.
- Не генерировать TS из Rust: ради одной цифры это новый шаг сборки.

### Паттерн 2 (DBT-02): одна операция = одно замыкание = одна tx

```rust
self.writer.execute(move |conn| {
    let tx = conn.transaction().map_err(map_rusqlite)?;
    revoke_user_logins_on(&tx, user_id, admin_id, false)?; // helper принимает &Connection
    // ... остальные записи ...
    tx.commit().map_err(map_rusqlite)?;
    Ok(effects)
}).await?;
// побочные эффекты (hub, broadcast) строго после .await?
```

Тест отката без хуков в проде: в тестовой БД создать триггер `CREATE TRIGGER t_fail BEFORE INSERT ON audit_log BEGIN SELECT RAISE(ABORT,'test'); END;` (или `BEFORE UPDATE` на второй таблице), вызвать сервис, проверить `Err` и неизменность первой таблицы. По тесту на каждую строку таблиц A и B; тест должен быть красным на коде до правки.

### Паттерн 3 (DBT-02): гейт против новых неатомарных мест

Новый `crates/trackly-app/tests/tx_atomicity_gate.rs`, добавить в `tests/suites/gates.rs` (иначе краснеет `suite_wiring`). Переиспользовать `entities_support::scan::{prepare, parse_fns, writer_call_ranges}` (готовый разбор комментариев, строк, `cfg(test)`), сам `scan.rs` не менять.

- Файлы перечислять обходом `src/**/*.rs` (не списком), пропускать `*_tests.rs`.
- **R1:** замыкание писателя без `transaction(` допускается только со строкой реестра `SingleWrite { reason, execs, conn_calls }`; гейт сверяет фактические числа `.execute(` и вызовов с `conn` - добавленная запись краснит.
- **R2:** функция с >= 2 точками записи (прямыми или транзитивными, в т.ч. через другой сервис) или с точкой записи внутри цикла - только со строкой `Exclusive{reason}` / `Independent{reason}`, причина >= 40 символов. Межфайловую связь строить по полям структур (`context.rs`: `devices`, `auth`, `link`...), читая их из исходника.
- **R3:** устаревшая строка реестра краснит; `scan.rs::writer_exec_re` видит только имя `writer`, поэтому запретить алиасы (`let w = ...writer.clone()`, параметр `WriterHandle` с другим именем). Сейчас нарушений нет. [VERIFIED: codebase]
- Не вакуумный: assert, что найдено мест не меньше порога (сейчас 179, из них 137 с tx).
- Мутации на реальном исходнике в памяти, якорь уникален (`matches(anchor).count() == 1`): убрать `transaction()` из `set_config`; вставить второй `writer.execute` в одиночный метод; завернуть вызов в `for`; добавить запись в `SingleWrite`-замыкание.
- Известная слепая зона (записать в шапке): несколько записей внутри репозиторного helper'а, вызванного из замыкания без tx, ловится только счётчиком `conn_calls`.

### Паттерн 4 (D-11): остановка дожидается записей

Сейчас (`server/mod.rs`): `select!` по отмене, `graceful_shutdown()`, `timeout(DRAIN_GRACE = 3s)`, затем future соединения дропается. Дроп отменяет handler вместе с кодом после `.await?` (broadcast), а замыкание всё равно коммитит. Писатель (`writer_worker.rs`) - `mpsc(256)` в `spawn_blocking`, `send_timeout` 5 с, отдельного API дренажа нет. [VERIFIED: codebase]

Устранение из двух частей:
1. В `service_fn` исполнять Router в отдельной задаче (`tokio::spawn(app.oneshot(req))`, ждать JoinHandle). Обрыв соединения (в т.ч. самим клиентом) больше не отменяет handler после записи. Проверить, что это не ломает WS upgrade и tracing-span'ы.
2. `DRAIN_GRACE` перестаёт быть границей для записи: ждать завершения начатого запроса с большим потолком (ориентир 60 с, только против зависших соединений; `send_timeout` 5 с + выполнение). `stop` не ждёт join (`drop(handle.task)`), поэтому UI не блокируется.
3. Выход приложения: задачи соединений в `TaskTracker`; `WriterHandle::drain()` (пустое задание через `tx.send` без таймаута, FIFO гарантирует выполнение всего ранее поставленного). `main.rs:304` сейчас `.run(generate_context!())` - нужен `.build()` + `run(|_, RunEvent::Exit|)`; `block_on` из потока под `#[tokio::main]` паникует, использовать `tokio::task::block_in_place` + `Handle::block_on` (проверить на месте). [ASSUMED]

Тесты: `tests/server_drain_on_stop.rs` (suite `app_server`) держит инварианты D1 (начатый доезжает) и D2 (новые не принимаются). Добавить: обработчик с реальным `WriterHandle`, занятым дольше 3 с, ответ доставлен; потолок сделать параметром, чтобы тест обрыва не ждал 60 с. `ws_close_on_server_stop` должен остаться зелёным.

### Паттерн 5 (DBT-03): раздел «О программе»

- Два списка ключей: `SECTIONS` в `ui/src/features/settings/SettingsSubNav.svelte` и `SECTION_KEYS` в `ui/src/pages/SettingsPage.svelte` - добавить `about` в оба; новый `AboutSettings.svelte`.
- Текст как в `link-ui/src/components/AboutModal.svelte`: «Эмодзи: Twemoji (CC-BY 4.0, jdecked/twemoji). Текст лицензии: creativecommons.org/licenses/by/4.0». Ссылку открывать существующим `ui/src/features/requests/chat/openExternal.ts` (`onExternalLinkClick`), не `window.open` (гейт `check-open-external`).
- Версия: `HealthDto.version` уже есть, но HTTP-маршрут только `GET /api/v1/health`, а `apiCall` всегда делает `POST` (`packages/transport/src/client.ts`). Добавить `.post(get_health)` к маршруту и звать `apiCall('health')` (имя совпадает с Tauri-командой); проверить `http_route_parity`. `ui/src/bindings.ts` в рантайме не импортировать. Версия инъектируется `release.yml` в `Cargo.toml`; локально будет `0.1.0`.
- Гейт (D-09): `check-about-attribution.mjs` (+`--selftest`): фраза `Twemoji (CC-BY 4.0` в `AboutSettings.svelte` **вне комментариев**, компонент импортирован и отрендерен в `SettingsPage`, ключ `about` есть в обоих списках.

### Паттерн 6: спайк окна

**Флаг (рекомендация):** переменная окружения `TRACKLY_LINK_SPIKE_OVERLAY=1`, читается один раз при старте Link; только при ней в `menu_model` (`tray.rs`) появляются пункты теста. Работает в RDS (пользовательская переменная), не задаётся ни сервером, ни из webview, переживает автозапуск. Варианты пунктов: «Показать сейчас», «Показать через 10 с» (успеть уйти в PowerPoint / fullscreen / Win+L), «Непрозрачный фон».

**Обязательные правки** (все по HEAD):
- `main.rs::on_window_event` применяет `apply_close_policy` к любому окну: ветка `announce-*` с `api.prevent_close()` до неё.
- `tauri_plugin_window_state::Builder` + `.with_filter(|l| !l.starts_with("announce-"))`.
- `commands.rs::window_may_invoke`: сейчас всё, что не `notify` и не `main`, отклоняется; добавить белый список для префикса `announce-` (только ready/close). Команды также в `COMMAND_NAMES`, `tests/fixtures/link_commands.json`, `generate_handler!`; команда закрытия должна сама проверять флаг.
- `capabilities/announce.json`: `"windows": ["announce-*"]`, `core:default`. Гейт `check-link-layout` [L3] проверяет только `main.json`.
- `link-ui/vite.config.ts`: третий input `announce.html`; [L8] запрещает hex/rgba в `<style>` link-ui - затемнение делать токеном/`color-mix`, [L4] запрещает fetch/WebSocket.
- Создавать окна из async-задачи, не из обработчика меню трея (на Windows `WebviewWindowBuilder` в event handler дедлочится).
- Те же `notify::BROWSER_ARGS`, иначе окно в том же профиле WebView2 не создастся.
- Порядок: `build()` скрытым, ready от страницы, `set_position(PhysicalPosition)` + `set_size(PhysicalSize)` по `monitor.position()/size()` (не `work_area`), повторить после переноса на другой DPI, `show()`. Без `set_fullscreen`.
- Пустой список мониторов (отключённая RDS-сессия) - не паниковать.
- Аварийный выход: пункт трея «Убрать тестовое окно» и автозакрытие по таймеру (например 60 с), чтобы неотрисовавшееся прозрачное окно не заблокировало ПК.
- Без автофокуса на кнопке; Enter/Space/Esc не действуют.

**Лог спайка:** у `link-app` нет `tracing-subscriber`, `tracing::*` никуда не пишутся [VERIFIED: codebase]. Писать файл `spike-overlay.log` в `user_config_dir` и дублировать текущее состояние крупным текстом на самом оверлее (виден на скриншоте). Поля: время, значение QUNS, мониторы (размер, позиция, scale), фокус окна. Без имён окон, пользователя и компьютера.

**macOS:** на главном потоке (`app.run_on_main_thread`), после `show()`:

```rust
// objc2-app-kit, фича "NSWindow"
let ptr = win.ns_window()? as *const objc2_app_kit::NSWindow;
let ns = unsafe { &*ptr };
ns.setLevel(objc2_app_kit::NSStatusWindowLevel + 1);
ns.setCollectionBehavior(
    NSWindowCollectionBehavior::CanJoinAllSpaces
        | NSWindowCollectionBehavior::FullScreenAuxiliary
        | NSWindowCollectionBehavior::Stationary,
);
```

После этого не вызывать `set_always_on_top`/`set_visible_on_all_workspaces` (перезапишут уровень/поведение). [ASSUMED] Веб-источники сходятся, что обычного `NSWindow` поверх чужого fullscreen Space часто мало и помогает nonactivating `NSPanel` (LOW, форумы) - план должен содержать ветку: проверка без плагина -> checkpoint -> `tauri-nspanel`. Link уже `ActivationPolicy::Accessory`. Прозрачность: wry 0.57.3 ставит `drawsBackground=false` при `transparent` без cfg-фичи [VERIFIED: registry source], а документация Tauri требует `macos-private-api` - проверить и в dev, и в release-сборке.

**Windows:**

```rust
// windows 0.62, feature "Win32_UI_Shell"
use windows::Win32::UI::Shell::SHQueryUserNotificationState;
let state = unsafe { SHQueryUserNotificationState() }?; // .0: 1..=7
```

Значения [CITED: learn.microsoft.com/en-us/windows/win32/api/shellapi/ne-shellapi-query_user_notification_state]: 1 NOT_PRESENT (заставка, блокировка, неактивная сессия fast user switching), 2 BUSY (полноэкранное приложение или Presentation Settings), 3 RUNNING_D3D_FULL_SCREEN, 4 PRESENTATION_MODE, 5 ACCEPTS_NOTIFICATIONS, 6 QUIET_TIME, 7 APP. Уведомлений о входе/выходе из fullscreen нет - только опрос [CITED: .../nf-shellapi-shqueryusernotificationstate]. Демонстрация экрана в конференции и отключённый RDS-сеанс в описании не названы: проверить вживую; при недостаточности - `WTSQuerySessionInformationW` / `OpenInputDesktop` (есть в `windows` 0.62.2). Фокус не гарантирован; `set_always_on_top(true)` повторно ничего не делает (нужно false->true) - см. STACK.md §1.

**macOS, состояние ОС:** блокировка - `CGSessionCopyCurrentDictionary` (`CGSSessionScreenIsLocked`, недокументированный ключ); чужой fullscreen/презентация - `NSApplication.currentSystemPresentationOptions`; демонстрацию экрана надёжного публичного способа определить не знаю. [ASSUMED] Что не определилось - UNVERIFIED в таблице.

**Сборки для стенда:**
- Link: после push в `main` `gh workflow run release-link.yml --field version=0.0.14`. Последние артефакты - 0.0.13 [VERIFIED: gh api], апдейтер не понижает версию. Это artifacts workflow (retention 7 дней), не draft release; подпись только с `main`. Перед запуском перепроверить номер.
- Trackly (нужна для чек-листа остановки и «О программе»): `gh workflow run release.yml --field version=1.6.0-phase53` (draft, по образцу `1.5.0-phase52`). При пересборке переиспользовать номер Trackly.

**Формат результата (D-06):** таблица сценарий × ОС: перекрытие обычного окна; панель задач / строка меню и Dock; чужой fullscreen; PowerPoint слайд-шоу; D3D; демонстрация в конференции; блокировка; UAC; два монитора разного масштаба; подключение монитора; RDS (активная, отключённая, переподключение, прозрачность); фокус при наборе; Alt+F4/Cmd+Q/Cmd+W; Win+D/Alt+Tab; значение QUNS в каждом. Черновик PRS-10: «Настойчивое окно показывается на всех мониторах поверх других окон настолько, насколько позволяет ОС. Гарантии нет: экран блокировки, запрос UAC, эксклюзивный полноэкранный Direct3D, Linux Wayland <и то, что покажет спайк>» - финальный текст после утверждения пользователем.

## Don't Hand-Roll

| Проблема | Не строить | Использовать |
|---------|-------------|-------------|
| Откат нескольких записей | компенсирующие записи | `conn.transaction()` / `savepoint()` |
| Ожидание задач соединений | счётчики на `Notify` | `tokio_util::task::TaskTracker` |
| Разбор Rust в гейте | новый парсер | `entities_support::scan` |
| Определение «занят ли пользователь» на Windows | перебор окон/процессов | `SHQueryUserNotificationState` |
| NSPanel | своя подмена класса окна | `tauri-nspanel` (если понадобится) |
| «Удержать поверх» | клавиатурные хуки, цикл `set_focus`, `AttachThreadInput` | ничего; предел ОС записать в PRS-10 |

## Runtime State Inventory

Не переименование и не миграция: схема БД и ключи настроек не меняются. Единственное внешнее состояние спайка - пользовательская переменная окружения на тестовой машине и файл лога в каталоге настроек Link; чек-лист должен включать их удаление.

## Common Pitfalls

1. **Замыкание без tx выглядит атомарным.** Один `writer.execute` - не транзакция.
2. **Побочные эффекты внутри tx.** `poll_single` шлёт `PrinterAlert` до `commit` (ветка `Ok(Some)`); при переносе записей не тащить hub/broadcast внутрь замыкания.
3. **Перенос записи в общую tx ломает `entities_changed_gate` / `history_write_sites_gate`**: их реестры привязаны к именам функций и порядку «broadcast после записи». Прогонять `app_gates` после каждой правки.
4. **Паника в замыкании убивает писателя навсегда** (комментарий в `writer_worker.rs`): в новых `*_on` helper'ах без `unwrap`.
5. **Долгая tx**: не выносить в замыкание argon2, SNMP, файловые операции.
6. **Прозрачное неотрисованное окно блокирует весь экран** - нужен аварийный выход и проверка на release-сборке (`svelte-check` не видит рантайм-ошибок рун).
7. **Один монитор на dev-Mac**: не записывать непроверенное как «перекрывает» - только UNVERIFIED.
8. **Флаг спайка, забытый в проде**: по умолчанию выключен, тест на это обязателен.

## State of the Art

Изменений экосистемы, влияющих на фазу, не найдено; актуальность оценок по платформам даст сам спайк.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `tauri-nspanel` легитимен и решает fullscreen | Stack | лишняя зависимость / сценарий не закрыт |
| A2 | Уровень `NSStatusWindowLevel+1` + behavior переживают show и не сбрасываются Tauri | Паттерн 6 | переделка кода уровня |
| A3 | API состояния ОС на macOS (блокировка, presentation options) | Паттерн 6 | строки UNVERIFIED |
| A4 | `block_in_place` пригоден в `RunEvent::Exit` | Паттерн 4 | другой способ дренажа на выходе |
| A5 | Потолок 60 с достаточен и приемлем | Паттерн 4 | поправить константу |
| A6 | Дедлок создания окна из обработчика трея и совпадение BROWSER_ARGS (из STACK/уроков фазы 51) | Паттерн 6 | безвредно, это перестраховка |

## Open Questions (RESOLVED)

1. **Независимые последовательности (таблица D).** D-10 называет только одно освобождение - «ветки взаимоисключающие». Пакетные и пошаговые операции под него не подходят. Рекомендация: ввести вторую категорию `Independent{reason}` и показать список пользователю в плане. Отдельно `build_printers_admit`: при сбое на N-м IP часть принтеров уже создана, а пользователь видит только ошибку (расходится с критерием 2). Рекомендация: возвращать частичный результат с перечнем неудач (как `import_csv_commit`), а не общую транзакцию (внутри SNMP-опрос).
   - **RESOLVED (D-13, D-14):** вторая категория освобождений «независимые операции» принята; `build_printers_admit` возвращает частичный результат без общей транзакции.
2. **«Остановка сервера» включает выход из приложения?** Рекомендация: да (Паттерн 4, п.3).
   - **RESOLVED (D-15):** да, выход из приложения входит в D-11; очередь писателя дренируется с верхней границей.
3. **Наблюдение вне scope:** `claim_task` требует `status != 'running'`; после падения посреди бэкапа задача может остаться `running` навсегда. Не чинить здесь, записать todo (не проверялось, есть ли сброс при старте).
   - **RESOLVED:** вне scope фазы 53, заведён todo `.planning/todos/pending/2026-12-25-supervisor-task-stuck-running.md`.

## Environment Availability

| Dependency | Required By | Available | Fallback |
|------------|------------|-----------|----------|
| Rust 1.92.0, cargo, pnpm, `gh` | всё | да (dev-Mac) | - |
| macOS dev-машина | спайк macOS | да | - |
| Тестовая Windows-машина, RDS | спайк Windows, UAT остановки | вне dev-Mac, у пользователя | нет; D-03: фаза остаётся human_needed |
| Второй монитор с другим DPI | спайк | неизвестно | UNVERIFIED |
| Linux X11/Wayland | спайк | нет | UNVERIFIED (фаза 62) |

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | `cargo test` (suite-бинарники), `check-*.mjs` в `pnpm lint`, `svelte-check`, clippy |
| Config | `crates/trackly-app/Cargo.toml` `[[test]]`, `ui/package.json`, `link-ui/package.json`, `.github/workflows/ci-fast.yml` |
| Quick run | `cargo test -p trackly-app --test app_gates tx_atomicity` |
| Full suite | как в ci-fast: `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test --workspace --no-fail-fast -- --test-threads=1` (долго; один раз на границе волны, не параллельно с другим cargo test) |

### Requirements -> Test Map
| Req | Behavior | Type | Command | Exists? |
|-----|----------|------|---------|---------|
| DBT-01 | расхождение любой копии краснит | gate + selftest | `node ui/scripts/check-ws-protocol-version.mjs --selftest && node ui/scripts/check-ws-protocol-version.mjs` | Wave 0 |
| DBT-02 | откат таблиц A/B | integration | `cargo test -p trackly-app --test app_auth tx_rollback` (и suite соответствующей области) | Wave 0 |
| DBT-02 | нет новых неатомарных мест | gate | `cargo test -p trackly-app --test app_gates tx_atomicity` | Wave 0 |
| DBT-02/D-11 | остановка дожидается записи | integration | `cargo test -p trackly-app --test app_server server_drain_on_stop` | дополнить |
| D-11 | живая остановка при создании акта по LAN | manual | HUMAN-UAT | Wave 0 (чек-лист) |
| DBT-03 | фраза в UI | gate | `node ui/scripts/check-about-attribution.mjs --selftest && node ui/scripts/check-about-attribution.mjs` | Wave 0 |
| Спайк | флаг выключен по умолчанию; меню без пункта; `window_may_invoke` для `announce-*`; фильтр window-state; геометрия - чистые функции | unit | `cargo test -p link-app` | дополнить |
| Спайк | link-ui собирается | build | `pnpm --dir link-ui lint && pnpm --dir link-ui build && pnpm --dir link-ui svelte-check` | есть |
| Спайк | поведение на ОС | manual | HUMAN-UAT + таблица | Wave 0 |

### Sampling Rate
- **Per task commit:** quick-команда затронутой области, `cargo fmt --all -- --check`.
- **Per wave merge:** `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm --dir ui svelte-check`, `pnpm --dir ui lint`, команды link-ui (это разные гейты, `lint` не включает `svelte-check`).
- **Phase gate:** полный набор ci-fast зелёный; CI использует Node 20 (локально может быть новее).

### Wave 0 Gaps
- [ ] `crates/trackly-app/tests/tx_atomicity_gate.rs` + строка в `tests/suites/gates.rs`
- [ ] тесты отката (новый файл + строка в suite)
- [ ] `ui/scripts/check-ws-protocol-version.mjs`, `check-about-attribution.mjs` + вызовы в `lint`
- [ ] `53-HUMAN-UAT.md`: macOS, Windows, RDS, остановка сервера, «О программе»

## Security Domain

### ASVS
| Category | Applies | Control |
|----------|---------|---------|
| V2/V3 Auth, Session | да (правки `auth.rs`) | отзыв входов Link в той же tx, что блокировка/удаление; не ослабить guard по `users.deleted_at_utc` |
| V4 Access Control | да | `authorize` до записи сохраняется; `window_may_invoke` для окон `announce-*` |
| V5 Input Validation | минимально | новых внешних входов нет |
| V6 Cryptography | нет | - |
| V7 Logging | да | audit-строка в той же tx; лог спайка без персональных данных |

### Threat Patterns (внести в реестр фазы)
| ID / угроза | STRIDE | Mitigation |
|---------|--------|---------------------|
| **UF-1** (из 41.7-SECURITY, основная): остановка сервера оставляет закоммиченную запись без ответа клиенту; повтор даёт дубль | Tampering / Repudiation | Паттерн 4 + тест + живая проверка |
| **UF-2** (закрыта): висящий таймер реконнекта оживляет второй сокет | DoS | ссылка на гейт `check-ws-disconnect-toast` (W6) |
| Частичная запись прав/входов (блокировка без отзыва) | Elevation | таблица B |
| Потолок дренажа: медленный клиент держит соединение после остановки | DoS | верхняя граница, новые запросы не принимаются (D2) |
| Флаг спайка включён посторонним / вызов команд оверлея из webview | Elevation / Spoofing | только env локального пользователя, выключен по умолчанию, команды проверяют метку окна и флаг; не доступен по WS/HTTP |
| Неснимаемое окно на весь экран | DoS | таймер автозакрытия, пункт трея, `app.exit` проходит |
| `trackly-att:` из окна оверлея | Information disclosure | протокол не проверяет метку окна; в спайке вложения не грузить |

## Sources

### Primary (HIGH)
- Код репозитория: `crates/trackly-infra/src/db/writer_worker.rs`, `crates/trackly-app/src/{server,services,http,tauri_cmds}`, `tests/entities_support/scan.rs`, `crates/link-app/src/{main,notify,commands}.rs`, `link-ui/`, `.github/workflows/`, `41.7-SECURITY.md`
- Исходники из cargo registry: wry 0.57.3, tauri 2.12.7, tauri-plugin-window-state 2.5, windows 0.62.2, tauri-nspanel 2.1.1
- https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ne-shellapi-query_user_notification_state
- https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shqueryusernotificationstate

### Secondary (MEDIUM)
- `.planning/research/STACK.md` §1, `PITFALLS.md` Pitfall 6

### Tertiary (LOW, проверить спайком)
- https://developer.apple.com/forums/thread/826308 и https://developer.apple.com/forums/thread/800091 (оверлей поверх fullscreen)
- https://github.com/ahkohd/tauri-nspanel

## Metadata

**Confidence:** стек HIGH; инвентарь MEDIUM-HIGH (эвристический скрипт, гейт переснимет); архитектура дренажа MEDIUM; поведение окна LOW до спайка.
**Valid until:** инвентарь - до следующих правок сервисов; номер Link - перепроверять перед сборкой.
