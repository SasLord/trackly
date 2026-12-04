---
phase: 45
fixed_at: 2026-12-04T00:00:00Z
review_path: .planning/phases/45-link/45-REVIEW.md
iteration: 1
findings_in_scope: 11
fixed: 11
skipped: 0
status: all_fixed
---

# Phase 45: Code Review Fix Report

**Source review:** .planning/phases/45-link/45-REVIEW.md
**Iteration:** 1

## Пакет A — сервер trackly-app (WR-01, WR-04, WR-05, WR-07, IN-02, IN-03)

Остальные находки (WR-02, WR-03, WR-06, WR-08..WR-11, IN-01, IN-04..IN-06) не трогались.
Все коммиты уже в `main` (fast-forward), не запушены. Гейты перед каждым коммитом:
`cargo fmt`, `cargo clippy -p trackly-app --all-targets -D warnings`,
`--test app_server link_` (108 тестов), `--test app_gates` (291), целевые `--lib`.

### WR-01: Семафор скачиваний отпускался до передачи тела
**Файлы:** `crates/trackly-app/src/http/link.rs`, `crates/trackly-app/tests/link_update_isolation.rs`
**Коммит:** 7d7faa99
**Исправление:** permit уходит в замыкание потока тела (`into_data_stream` + `Body::from_stream`)
и освобождается при дропе потока. Неверный комментарий заменён. Тест через настоящий роутер
`download_permit_lives_until_body_is_released`: 8 неотданных тел удерживают разрешения, 9-й получает
503 + Retry-After; дочитывание одного тела и дроп остальных освобождают слоты.
**Мутационная проверка:** с `drop(permit)` до тела тест краснеет («9-й при 8 незавершённых»);
мутация откачена, не закоммичена.

### WR-04: id пользователя в назначении не нормализовался
**Файлы:** `crates/trackly-app/src/services/link_build_service.rs`, `crates/trackly-app/tests/link_build_service.rs`
**Коммит:** a6b7b1a4
**Исправление:** `canonical_subject_id` (User -> `uid.to_string()`, Device -> `trim`);
`ensure_subject` возвращает каноническое значение, `member_add` пишет его, `member_remove`
удаляет его же. Тест `member_subject_ids_are_canonicalized` ("00N" с пробелами, "+N", " device "):
резолвер срабатывает, одна запись на пользователя, удаление по «грязной» форме работает.
Без фикса тест краснеет (проверено).
**Статус:** fixed: requires human verification (логическая правка)

### WR-05: Повторная загрузка не восстанавливала пропавший блоб
**Файлы:** `crates/trackly-app/src/services/link_build_service.rs`, `tests/link_build_service.rs`, `tests/link_update_isolation.rs`
**Коммит:** 587fe046
**Исправление:** в ветке `old_sha == sha` вызывается `store.commit_staged(staged, &sha)`
(идемпотентно при живом файле). Тесты: сервисный `reupload_same_build_restores_missing_blob` и
HTTP `reupload_restores_download_after_blob_loss` (404 -> повторная загрузка -> 200). Оба краснеют
при возврате `drop(staged)` (проверено). Часть про осиротевший блоб при ошибке `INSERT`
(без транзакции) вне заданного пакета и не менялась.
**Статус:** fixed: requires human verification

### WR-07: Записи LinkHub закрытых соединений не удалялись
**Файлы:** `crates/trackly-app/src/server/link_hub.rs`, `crates/trackly-app/tests/link_service.rs`
**Коммит:** 7dfe1ae5
**Исправление:** `is_live` = токен не отменён и `!signals.is_closed()`; применяется в `register`,
`hint_devices` и `prune`. Unit-тест `closed_connections_are_pruned_on_register_and_hint` краснеет
без проверки `is_closed`. Побочно: существующие тесты хаба и `link_service` роняли приёмник
сразу, поэтому они удерживают регистрацию живой (поведение тестов, не продакшена).
**Статус:** fixed: requires human verification

### IN-02: Синхронная запись установщика на рабочем потоке tokio
**Файл:** `crates/trackly-app/src/services/link_build_frame.rs`
**Коммит:** a1ccdc1b
**Исправление:** `write_off_worker`: в многопоточном рантайме запись идёт через
`block_in_place`, в `current_thread`/без рантайма — прямая (там `block_in_place` паникует).
Формат кадра не менялся; golden-вектор и прежние тесты зелёные, добавлены тесты для обоих
рантаймов. Замечание: тест подтверждает идентичность результата, но не доказывает, что запись
ушла с рабочего потока (дёшево это не проверить).

### IN-03: Тексты ошибок хранилища говорили о «вложениях»
**Файлы:** `crates/trackly-app/src/services/attachment_store.rs`, `src/services/link_build_service.rs`
**Коммит:** c7e0b6d7
**Исправление:** `AttachmentStore::new_for_link_builds` с отдельными текстами и полем
`link_builds_path`; `LinkBuildService::for_dir` использует его. Вложения прежние. Тест
`write_errors_use_labels_of_their_store`.

## Skipped Issues

Нет.

---

_Fixer: Claude (gsd-code-fixer)_
_Iteration: 1_

## Пакет B — клиент crates/link-app (WR-02, WR-03, IN-05)

Остальные находки не трогались. Коммиты в `main`, не запушены. Гейты перед каждым коммитом:
`cargo fmt -p link-app`, `cargo clippy -p link-app --all-targets -- -D warnings`,
`cargo test -p link-app -- --test-threads=1`, `check-link-no-channel-words.mjs`.
Ветки `cfg(windows)` (WindowsInstaller) на macOS не компилируются и не проверялись; вся
логика оркестрации идёт через трейты и покрыта тестами на приостановленном времени.

### WR-02: Устройство в NeedsLogin не ставило обновление
**Файлы:** `crates/link-app/src/update/idle.rs`, `update/mod.rs`, `tests/update_checker.rs`, `tests/update_flow.rs`
**Коммит:** 7fb0b10f
**Исправление:** проба `IdleProbe::needs_employee_action` заменена на `blocks_install` поверх
`state_blocks_install`: блокируют только `NeedsSetup` (мастер), `PinMismatch`, `Revoked`;
`NeedsLogin` при скрытом окне не блокирует. D-06 сохранён: видимое окно и занятость по-прежнему
запрещают установку. Тест-таблица `is_idle_truth_table` (все `LinkState` x видимость окна).
Мутация (NeedsLogin возвращён в блокирующие): `is_idle_truth_table` и
`needs_login_with_hidden_window_is_idle` краснеют. Статус: fixed: requires human verification
(выбор набора блокирующих состояний — продуктовое решение).

### WR-03: Сборка ставилась без повторной сверки с назначением
**Файлы:** `crates/link-app/src/update/checker.rs`, `update/download.rs`, `tests/update_checker.rs`, `tests/update_flow.rs`
**Коммит:** 026908ef
**Исправление:** (1) `update_hint` помечает pending неподтверждённым, пока проверка не пройдёт;
(2) перед установкой быстрый `source.check()`: ставим только при совпадении версии и sha256,
иначе pending и файл отбрасываются и сразу запускается обычная проверка; ошибка сети на
перепроверке: не ставим, повтор через `retry_unit`; 401/запрет останавливают задачу как обычно;
(3) `download_installer` больше не удаляет файл прежней цели до успешной загрузки новой (до
загрузки чистятся только `.part`, после — всё лишнее), а `check_once` обнуляет pending при смене
цели, так что неудача загрузки не оставляет ссылку на старый файл. Файл также удаляется, когда
назначение снято или совпало с установленной версией. Тесты: откат канала после скачивания,
переназначение, ошибка сети на перепроверке, hint, неудачная загрузка новой цели, сохранность
файла A. Мутация (перепроверка пропускает любой ответ): откат и переназначение краснеют.
Статус: fixed: requires human verification (логика состояний).

### IN-05: Установщик оставался в профиле после установки
**Файлы:** `crates/link-app/src/update/download.rs`, `update/checker.rs`, `update/mod.rs`, тесты
**Коммит:** 026908ef (общий с WR-03: правки в одних и тех же файлах, раздельно не коммитились)
**Исправление:** `UpdateSource::cleanup_stale` (реально `clean_updates_dir`) вызывается один раз
при старте задачи, до первой проверки. Замечание: чистка безусловная при старте, не только
после успешного обновления; скачанная, но не установленная сборка прошлого запуска
скачается заново.

## Пакет C — CI и скрипты (WR-08, WR-09, WR-10, WR-11)

Область: `.github/workflows/release-link.yml`, `scripts/check-release-isolation.mjs`,
`docs/link/logon-install.ps1`, `docs/LINK-DEPLOY.md`. `release.yml` не менялся, workflow не
запускались, не запушено. Гейты: `ruby -ryaml` (YAML), `check-release-isolation.mjs` (основной
прогон и `--selftest`), `check-privacy.mjs --hashes`, полный `pnpm --dir ui lint` (включая
`check-ps1-bom`). Все зелёные. Ни один шаг workflow и скрипт входа на Windows не исполнялись
(UNVERIFIED вживую): проверено разбором и гейтами.

### WR-09: Сторонние actions закреплены по commit SHA
**Файл:** `.github/workflows/release-link.yml`
**Коммит:** cd640fe0
**Исправление:** все 22 `uses:` закреплены по полному SHA с комментарием версии; мажоры не менялись.
SHA получены через `gh api repos/<owner>/<repo>/git/ref/tags/<tag>` с разыменованием annotated-тегов.
Версии в комментариях: checkout v4.4.0, setup-node v4.4.0, upload-artifact v4.6.2,
download-artifact v4.3.0, pnpm/action-setup v4.3.0, rust-cache v2.9.3, tauri-action action-v0.6.2.
`dtolnay/rust-toolchain@stable` это ветка, а не тег: закреплена на текущем коммите ветки `stable`
(39008827), комментарий `# stable`. Не закреплённых нет. Замечание: SHA соответствуют плавающим
тегам на 2026-12-04; обновлять осознанно (Dependabot для actions подойдёт).

### WR-08: Ключи подписи доступны только тегу link-v* и main
**Файлы:** `.github/workflows/release-link.yml`, `scripts/check-release-isolation.mjs`, `docs/LINK-DEPLOY.md`
**Коммит:** b9c1fa69
**Исправление:** шаг «Sign descriptor» имеет `if:` на `refs/tags/link-v` или
(`workflow_dispatch` и `refs/heads/main`); иначе отдельный шаг пишет `::notice::`. Секреты
Authenticode (`LINK_SIGN_PFX_*`) на шагах детекта и сборки подставляются тем же условием
(`cond && secrets.X || ''`), из прочих веток сборка неподписанная. Гейт: новое правило I7 +
4 selftest-мутанта (убрать `if:`, `if:` без main, пароль PFX без условия, детект PFX без
условия): все красные. В «Ключи и ротация» добавлена рекомендация администратору перенести
секреты в GitHub Environment с protection rules (действие человека, не выполнено).
Статус: fixed: requires human verification (условия выражений GitHub Actions проверены только
текстом и гейтом, фактическое вычисление на раннере не наблюдалось).

### WR-10: Выбор установщика и сверка sha256
**Файл:** `.github/workflows/release-link.yml`
**Коммит:** 29178d0a
**Исправление:** дескриптор, проверка Authenticode, summary и «Collect release files» выбирают
установщик по шаблону `*_${VERSION}_*-setup.exe` и падают, если совпадений не ровно одно. Job
publish: ровно один `.exe` в `dist`, его sha256 и имя сверяются с `sha256`/`file` подписанного
дескриптора, расхождение роняет шаг. Статус: fixed: requires human verification (шаблон
предполагает именование Tauri `<productName>_<version>_x64-setup.exe`; подтвердится первым dry-run).

### WR-11: Скрипт входа проверяет подпись установщика
**Файлы:** `docs/link/logon-install.ps1`, `docs/LINK-DEPLOY.md`
**Коммит:** 390e3a97
**Исправление:** обязательный параметр `-ExpectedThumbprint` (нормализация: всё кроме hex
убирается, регистр не важен; не 40 символов: exit 7). После копирования и до `Unblock-File` и
запуска: `Get-AuthenticodeSignature`, требуются `SignerCertificate`, статус не `HashMismatch` и
совпадение отпечатка, иначе exit 6 и строка в лог без имени пользователя. Статус цепочки не
требуется (самоподписанный корень). Копия идёт в `%TEMP%\<guid>\`, в `finally` каталог удаляется.
UTF-8 с BOM сохранён (`check-ps1-bom` зелёный), код рассчитан на PowerShell 5.1. LINK-DEPLOY.md:
команда GPO с параметром и получение отпечатка
`(Get-PfxCertificate -FilePath .\trackly-link-signing.cer).Thumbprint`; только placeholder'ы.
Статус: fixed: requires human verification (скрипт не запускался на Windows).

## Пакет D — UI тестового канала (WR-06)

### WR-06: Выбор пользователей для тестового канала ограничен первыми 100
**Файлы:** `ui/src/features/link/TestMembers.svelte`, `ui/src/features/link/BuildsTab.svelte`,
`ui/src/features/link/LinkPage.svelte`, `crates/trackly-app/src/services/auth.rs`,
`crates/trackly-app/tests/users_crud.rs`
**Коммит:** af422d55
**Исправление:**
- Команда `users_list` уже поддерживает `filter.search`, но на сервере поиск был `LIKE`, а SQLite
  складывает регистр только для ASCII: «иван» не находил «Иванов», `%`/`_` работали как шаблон.
  Ветка поиска в `AuthService::list_users` теперь фильтрует в Rust по Unicode-нижнему регистру
  (подстрока по логину и ФИО), `total` считается по отфильтрованному списку, пагинация после фильтра.
  Это меняет поведение и для страницы «Пользователи» (в лучшую сторону).
- UI: предзагрузка 100 пользователей из `loadAll` убрана. `TestMembers` получает `searchUsers(query, limit)`
  и вызывает его из `onSearch` кастомного Dropdown combobox (у него встроенный debounce 250 мс, на фокусе
  запрос без дебаунса). Лимит ответа 20 + число уже добавленных; уже добавленные исключаются из
  кандидатов; от гонок защита счётчиком запросов; индикатор `loading`; при ошибке тост и пустой список.
  Добавленные участники отображаются из `members` (имена приходят с сервера), от выдачи поиска не зависят.
  Сырой `<select>` не использовался, `bindings.ts` в рантайме не импортируется.
- Тест `users_search_is_unicode_case_insensitive_and_literal` (вымышленные ФИО): нижний/верхний регистр и «ё»,
  `%`/`_` буквальны, `total` и пагинация по отфильтрованному списку.
**Проверки:** `cargo test -p trackly-app --test app_auth users_search` (2/2), `cargo clippy -p trackly-app
--all-targets -D warnings`, `cargo fmt --check`; `pnpm --dir ui lint` (с prettier), `pnpm --dir ui svelte-check`
(0 ошибок/предупреждений), `pnpm --dir ui build` зелёные. Мутационная проверка нового теста не делалась.
**Статус:** fixed: requires human verification. Поведение в запущенном приложении НЕ проверялось
(UNVERIFIED, харнесса нет): ввод в пикер, дебаунс, исключение уже добавленных, поведение при > 100 пользователей.
