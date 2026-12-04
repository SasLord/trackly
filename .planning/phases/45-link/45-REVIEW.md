---
phase: 45-link
reviewed: 2026-12-04T00:00:00Z
depth: standard
files_reviewed: 87
files_reviewed_list:
  - .github/workflows/ci-fast.yml
  - .github/workflows/release-link.yml
  - Cargo.toml
  - crates/link-app/Cargo.toml
  - crates/link-app/src/config.rs
  - crates/link-app/src/connection.rs
  - crates/link-app/src/enroll.rs
  - crates/link-app/src/http_client.rs
  - crates/link-app/src/lib.rs
  - crates/link-app/src/runtime.rs
  - crates/link-app/src/update/checker.rs
  - crates/link-app/src/update/download.rs
  - crates/link-app/src/update/idle.rs
  - crates/link-app/src/update/install.rs
  - crates/link-app/src/update/mod.rs
  - crates/link-app/src/update/verify.rs
  - crates/link-app/src/ws_client.rs
  - crates/link-app/tauri.conf.json
  - crates/link-app/tests/common/mod.rs
  - crates/link-app/tests/connection_loop.rs
  - crates/link-app/tests/enroll_flow.rs
  - crates/link-app/tests/pin_tls.rs
  - crates/link-app/tests/update_checker.rs
  - crates/link-app/tests/update_flow.rs
  - crates/link-proto/Cargo.toml
  - crates/link-proto/src/lib.rs
  - crates/link-proto/src/update.rs
  - crates/link-proto/tests/update_keys.rs
  - crates/link-proto/tests/update_verify.rs
  - crates/trackly-app/Cargo.toml
  - crates/trackly-app/src/context.rs
  - crates/trackly-app/src/dto/link.rs
  - crates/trackly-app/src/http/health.rs
  - crates/trackly-app/src/http/link.rs
  - crates/trackly-app/src/http/link_builds.rs
  - crates/trackly-app/src/http/mod.rs
  - crates/trackly-app/src/http/ws.rs
  - crates/trackly-app/src/main.rs
  - crates/trackly-app/src/server/link_hub.rs
  - crates/trackly-app/src/services/link_build_frame.rs
  - crates/trackly-app/src/services/link_build_service.rs
  - crates/trackly-app/src/services/link_service.rs
  - crates/trackly-app/src/services/mod.rs
  - crates/trackly-app/src/specta_export.rs
  - crates/trackly-app/src/tauri_cmds/health.rs
  - crates/trackly-app/src/tauri_cmds/link.rs
  - crates/trackly-app/tests/entities_support/registry.rs
  - crates/trackly-app/tests/http_route_parity.rs
  - crates/trackly-app/tests/link_admin.rs
  - crates/trackly-app/tests/link_build_service.rs
  - crates/trackly-app/tests/link_builds_admin.rs
  - crates/trackly-app/tests/link_devices_channel.rs
  - crates/trackly-app/tests/link_service.rs
  - crates/trackly-app/tests/link_update_isolation.rs
  - crates/trackly-app/tests/printers_admit.rs
  - crates/trackly-app/tests/report_movements.rs
  - crates/trackly-app/tests/report_requests.rs
  - crates/trackly-app/tests/reports_period_required.rs
  - crates/trackly-app/tests/role_endpoint_matrix.rs
  - crates/trackly-app/tests/specta_roundtrip.rs
  - crates/trackly-app/tests/suites/server.rs
  - crates/trackly-app/tests/templates_status.rs
  - crates/trackly-infra/tests/link_migration.rs
  - docs/LINK-DEPLOY.md
  - docs/adr/0004-updates-distribution-rds.md
  - docs/link/logon-install.ps1
  - docs/link/policy-example.reg
  - migrations/V061__link_builds.sql
  - scripts/check-link-no-channel-words.mjs
  - scripts/check-release-isolation.mjs
  - scripts/link-make-cert.ps1
  - scripts/link-release-descriptor.mjs
  - scripts/link-release-descriptor.selftest.mjs
  - scripts/link-sign.ps1
  - scripts/link-update-spike.ps1
  - ui/package.json
  - ui/scripts/check-link-frame.mjs
  - ui/scripts/check-link-section.mjs
  - ui/src/features/link/AssignBuildModal.svelte
  - ui/src/features/link/BuildsTab.svelte
  - ui/src/features/link/ComputersTab.svelte
  - ui/src/features/link/LinkPage.svelte
  - ui/src/features/link/TestMembers.svelte
  - ui/src/features/link/UploadBuildModal.svelte
  - ui/src/features/link/buildFrame.ts
  - ui/src/features/link/linkApi.ts
  - ui/src/features/link/linkBuildsTransport.ts
findings:
  critical: 0
  warning: 11
  info: 6
  total: 17
status: issues_found
---

# Phase 45: Code Review Report

**Reviewed:** 2026-12-04
**Depth:** standard
**Files Reviewed:** 87
**Status:** issues_found

## Narrative Findings (AI reviewer)

## Summary

Проверены: протокол обновления (`link-proto/src/update.rs`), клиентская цепочка
check → download → verify → idle → install (`link-app/src/update/*`), серверный
сервис сборок и резолвер каналов, HTTP/Tauri-адаптеры (админские и устройственные
маршруты), кадр загрузки, WS-сигнал `update_hint`, миграция V061, workflow
`release-link.yml`, PowerShell-скрипты и админский UI.

Ядро безопасности устроено правильно: подпись дескриптора проверяется вшитыми
ключами ДО сети и на клиенте, и на сервере; поля цели сверяются с подписанным
дескриптором; файл перепроверяется (размер + sha256) непосредственно перед
запуском; путь установщика строится только из проверенного hex-sha256 (обхода
пути нет); `/link_update_download` отдаёт только сборку, выбранную резолвером
для этого устройства, на любой отказ — одинаковый 404; имя канала наружу не
уходит (`ResolvedTarget` не сериализуется, кадр `{"type":"update_hint"}` без
полей); админские маршруты проверяют роль до чтения тела; cookie сессии
`SameSite=Strict`. V061 заканчивается на `PRAGMA user_version = 61;`.
Реальных данных организации/людей в изменённых файлах не найдено (примеры
вымышленные: `server.example.local`, `\\fileserver\...`).

Блокеров не найдено. Найдены 11 предупреждений: нерабочий лимит одновременных
скачиваний (объявленная защита из Pitfall 9 фактически не действует), на
устройствах в `NeedsLogin` автообновление не ставится никогда, установка
устаревшей сборки, скачанной до переназначения, тихо «мёртвые» назначения
пользователей с ненормализованным id, ключ подписи обновлений доступен любому
`workflow_dispatch` с любой ветки, неидемпотентное восстановление блоба и
проблемы в workflow/скриптах.

## Warnings

### WR-01: Семафор скачиваний отпускается до передачи тела: лимит 8 одновременных загрузок не действует

**File:** `crates/trackly-app/src/http/link.rs:556-570`
**Issue:** `try_acquire_download()` берёт разрешение, `ServeFile::oneshot(req).await`
возвращает `Response` с ЛЕНИВЫМ телом (файл читается при отдаче), затем сразу
`drop(permit)`. Семафор ограничивает только время открытия файла и построения
заголовков (миллисекунды), а не передачу 150 МиБ. Ответ 503 + Retry-After на
практике не наступает никогда, и одновременных передач может быть сколько угодно
(ограничивает только корзина governor по IP: burst 20, а на RDS/NAT все клиенты
за одним IP — именно там нужен лимит). Комментарий «wrapper-типа тела без нового
пакета нет» неверен: `axum::body::Body::from_stream` и `futures_util::StreamExt`
уже есть в зависимостях (используются в `http/link_builds.rs`). Тест
`link_build_service.rs:506-511` проверяет семафор изолированно и не ловит этот
дефект (ложная зелень).
**Fix:**
```rust
let res = res.map(|body| {
    let stream = axum::body::Body::new(body).into_data_stream();
    // permit живёт, пока живёт поток тела
    axum::body::Body::from_stream(stream.map(move |c| { let _keep = &permit; c }))
});
```
и интеграционный тест: 8 запросов с недочитанным телом → 9-й получает 503.

### WR-02: Устройство в состоянии `NeedsLogin` никогда не ставит обновление

**File:** `crates/link-app/src/update/idle.rs:45-47`, `crates/link-app/src/runtime.rs:71-79`
**Issue:** `is_idle` требует `!needs_employee_action()`, а
`needs_employee_action` истинно для `NeedsLogin`. Задача обновления запускается на
устройственных реквизитах без входа сотрудника (комментарий в
`restart_update_checker`), скачивает сборку, но не ставит её, пока кто-то не
войдёт. ПК, где сотрудник не входит в Link (или вход сломан — например, SSO), не
обновятся никогда, включая сборку, которая этот вход и чинит. Тестов на
сочетание «NeedsLogin + окно скрыто» нет.
**Fix:** для решения об установке считать «требующими действия» только
состояния, где установка реально мешает (например, открытый мастер настройки),
либо разрешить установку в `NeedsLogin`, когда окно скрыто. Добавить тест
таблицы истинности по `LinkState`.

### WR-03: Скачанная заранее сборка ставится без повторной сверки с текущим назначением

**File:** `crates/link-app/src/update/checker.rs:199-213, 219-237`
**Issue:** `pending` живёт до момента простоя, который может наступить через
часы. Если администратор откатил канал (сборка оказалась плохой), устройство
узнаёт об этом только через `update_hint` с задержкой 0-10 мин или через опрос
(4 ч), а при ошибке сети — ещё позже (ветка `Err(e)` не трогает `pending`). Если
простой наступит раньше, устанавливается отозванная сборка. Кроме того, при
смене цели A→B `clean_dir(dir, None)` удаляет файл A ещё до загрузки B; если
загрузка B падает, `pending` остаётся A с удалённым файлом.
**Fix:** при получении hint сбрасывать `pending` (или переводить в «требует
перепроверки»), а перед `install_when_ready` делать быстрый `source.check()` и
ставить только если цель совпадает по `sha256`; при ошибке `check_once` с
изменившейся целью очищать `pending`.

### WR-04: id пользователя в назначении не нормализуется — назначение молча не работает

**File:** `crates/trackly-app/src/services/link_build_service.rs:385-404, 721-746, 293`
**Issue:** `ensure_subject` проверяет `subject_id.parse::<i64>()`, но в таблицу
пишется исходная строка `sid`. Резолвер ищет `u.to_string()`, а список
участников джойнит `CAST(u.id AS TEXT) = a.subject_id`. Для `"007"` или `"+7"`
проверка проходит, API отвечает успехом, но назначение никогда не срабатывает
(и в списке отображается как «сырой» id); возможны дубликаты одного
пользователя под разными строками. `member_remove` тоже не нормализует.
**Fix:** в `ensure_subject` возвращать каноническое значение (`uid.to_string()`)
и писать/удалять именно его; для `Device` — `trim()`.

### WR-05: Повторная загрузка той же версии не восстанавливает пропавший блоб

**File:** `crates/trackly-app/src/services/link_build_service.rs:585-592`
**Issue:** если строка `link_builds` с той же версией и тем же sha256 уже есть,
staged-файл отбрасывается и возвращается `created=false` без проверки, что блоб
лежит на диске. Если файл в `link-builds` потерян (перенос БД без каталога,
ручная чистка), администратор не может починить сборку повторной загрузкой: все
устройства получают 404 на скачивание, а повторная загрузка рапортует «уже
загружена». Аналогично `commit_staged` до `INSERT` без транзакции: при ошибке
вставки остаётся осиротевший блоб.
**Fix:** в ветке `old_sha == sha` вызывать `store.commit_staged(staged, &sha)`
(он идемпотентен при существующем файле) вместо `drop(staged)`.

### WR-06: Выбор пользователей для тестового канала ограничен первыми 100

**File:** `ui/src/features/link/LinkPage.svelte` (loadAll: `users_list` с `pagination: { offset: 0, limit: 100 }`)
**Issue:** список кандидатов для `TestMembers` загружается один раз с лимитом
100 и без серверного поиска. В организации с более чем 100 пользователями
остальных нельзя добавить в тестовый канал из UI, и об этом ничего не сообщается.
**Fix:** серверный поиск по вводу (`filter.search`) в пикере или постраничная
дозагрузка.

### WR-07: Записи LinkHub закрытых соединений не удаляются

**File:** `crates/trackly-app/src/server/link_hub.rs:50, 93, 99`
**Issue:** `retain` убирает только записи с отменённым токеном, а обычное закрытие
WS токен не отменяет. Каждое переподключение Link добавляет запись (теперь вместе
с `UnboundedSender`), и вектор растёт всё время работы сервера; `hint_devices`
проходит по всем мёртвым записям под мьютексом. Дефект унаследован от Фазы 44,
но в этой фазе его стало легко закрыть.
**Fix:** `g.retain(|e| !e.token.is_cancelled() && !e.signals.is_closed());` в
`register` и `hint_devices`.

### WR-08: Ключ подписи обновлений доступен `workflow_dispatch` с любой ветки

**File:** `.github/workflows/release-link.yml:14-19, 164-184`
**Issue:** при ручном запуске с версией вида X.Y.Z шаг «Sign descriptor»
подписывает дескриптор боевым ключом K1 для сборки из ПРОИЗВОЛЬНОЙ ветки
(непроверенный код). Получается полноценный «официальный» релиз (exe + json +
sig), который примет любой сервер Trackly и поставит каждый клиент. Секрет не
ограничен окружением, так что подписать может любой с правами на запуск
workflow.
**Fix:** держать `TAURI_SIGNING_PRIVATE_KEY*` в GitHub Environment с protection
rules (только теги `link-v*` / ручное одобрение); в dry-run не подписывать
дескриптор (или подписывать отдельным тестовым ключом, которого нет в
`UPDATE_PUBLIC_KEYS`).

### WR-09: Сторонние actions с секретами подписи закреплены по изменяемому тегу

**File:** `.github/workflows/release-link.yml:127-134`
**Issue:** `tauri-apps/tauri-action@v0` получает `LINK_SIGN_PFX_BASE64` и
`LINK_SIGN_PFX_PASSWORD` в окружение шага. Тег `v0` может быть перемещён; при
компрометации action ключ подписи кода утекает. То же для остальных `@v4`/`@v2`
на шагах с секретами.
**Fix:** закрепить по полному commit SHA (`uses: tauri-apps/tauri-action@<sha> # v0.x.y`).

### WR-10: Установщик для дескриптора выбирается через `ls *.exe | head -n 1`

**File:** `.github/workflows/release-link.yml:170, 189, 198`
**Issue:** если в `target/release/bundle/nsis/` окажется больше одного `.exe`
(остаток кеша `rust-cache`, переименование продукта), дескриптор может быть
посчитан не по тому установщику, а в релиз скопируются все. Шаг publish не
сверяет sha256 дескриптора с опубликованным exe.
**Fix:** выбирать файл по версии (`*_${VERSION}_*-setup.exe`), падать, если
совпадений не ровно одно; в publish проверять `sha256sum` exe = `.sha256`
дескриптора.

### WR-11: Скрипт входа GPO запускает установщик с шары без проверки подписи

**File:** `docs/link/logon-install.ps1:40-53`
**Issue:** скрипт копирует exe с шары, снимает Mark-of-the-Web (`Unblock-File`)
и запускает его у каждого пользователя при входе, не проверяя Authenticode.
Любой, кто может писать в шару (ошибка ACL, скомпрометированная учётка), получает
выполнение кода на всех ПК домена. Кроме того, копия кладётся по
предсказуемому пути `%TEMP%\trackly-link-setup.exe`.
**Fix:** перед запуском
`$s = Get-AuthenticodeSignature $local; if (-not $s.SignerCertificate -or $s.SignerCertificate.Thumbprint -ne $ExpectedThumbprint) { exit 6 }`
(отпечаток — параметр скрипта); копировать во временный подкаталог с
`[guid]::NewGuid()`.

## Info

### IN-01: `BusyGuard` нигде не захватывается

**File:** `crates/link-app/src/update/idle.rs:12-37`
**Issue:** `acquire()` нигде не вызывается: точка расширения для Фазы 51, сейчас
`busy.count()` всегда 0. Операции, идущие при скрытом окне (вход по SSO,
повторная регистрация), установку не задерживают.
**Fix:** брать токен на время сетевых операций входа/регистрации или явно
пометить это в CONTEXT как отложенное.

### IN-02: Синхронная запись 150 МиБ в async-обработчике загрузки

**File:** `crates/trackly-app/src/services/link_build_frame.rs:90`
**Issue:** `write_all` в `std::fs::File` выполняется на рабочем потоке tokio
(вызывается из `handler_upload`). На медленном диске блокирует поток рантайма.
**Fix:** писать через `tokio::task::block_in_place` или копить порции и писать в
`spawn_blocking`.

### IN-03: Тексты ошибок хранилища говорят о «вложениях»

**File:** `crates/trackly-app/src/services/attachment_store.rs` (`commit_staged`, field `attachments_path`)
**Issue:** при ошибке записи сборки админ увидит «Не удалось сохранить вложение»
с полем `attachments_path`, хотя сборки лежат в `link-builds` и от
`attachments_path` не зависят.
**Fix:** параметризовать поле/текст или мапить ошибку в `add_build`.

### IN-04: Нет нижней границы версии при откате

**File:** `crates/link-app/src/update/checker.rs:224`, `crates/trackly-app/src/http/link.rs` (`handler_update_check`)
**Issue:** по D-12 устройство ставит любую подписанную сборку, включая старые с
известными уязвимостями; администратор сервера (или тот, кто его захватил) может
откатить весь парк. Это решение, а не баг, но угроза в документе не отражена.
**Fix:** при необходимости — поле `minVersion` во вшитых константах клиента или
отметка «отозвана» в дескрипторе следующих релизов.

### IN-05: Установщик остаётся в профиле после установки

**File:** `crates/link-app/src/update/download.rs:19-31, 44-47`
**Issue:** `<sha256>.exe` удаляется только при следующей загрузке; после
успешного обновления в `%LOCALAPPDATA%\…\updates` остаётся до 150 МиБ.
**Fix:** при старте, если `current_version` совпадает с последним скачанным,
вызывать `clean_dir(dir, None)`.

### IN-06: Пароль PFX передаётся signtool в командной строке

**File:** `scripts/link-sign.ps1:43`
**Issue:** `/p $env:LINK_SIGN_PFX_PASSWORD` виден в списке процессов раннера.
На эфемерном раннере риск низкий, но при self-hosted раннере это утечка.
**Fix:** импортировать PFX во временное хранилище сертификатов и подписывать по
`/sha1 <thumbprint>`, затем удалить.

---

_Reviewed: 2026-12-04_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
