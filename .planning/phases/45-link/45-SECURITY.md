---
phase: 45
slug: link
status: verified
threats_open: 0
asvs_level: 1
created: 2026-12-10
---

# Фаза 45 — Безопасность

> Контракт безопасности фазы: реестр угроз, принятые риски, журнал аудита.
> Реестр составлен при планировании: 17 планов, 68 угроз (`T-45-SC`, `T-45-01`..`T-45-67`), из них 58 `mitigate` и 10 `accept`, `transfer` нет.
> **Итог: закрыто 68 из 68.**
> Каждая `mitigate`-угроза проверена по коду HEAD (`dadbd757`), а не по SUMMARY. Фазы 45.1, 46, 47 и 48 код трогали, поэтому доказательства взяты из текущего кода. Где фаза 45.1 сознательно поменяла параметр, это сказано в замечаниях.
> Исправления по ревью (`45-REVIEW-FIX.md`: WR-01..WR-11, IN-02, IN-03, IN-05) учтены. В HEAD проверены семафор скачиваний (WR-01), перепроверка назначения перед установкой (WR-03), закрепление actions по SHA (WR-09), доступ к ключам подписи только у тега `link-v*` и у `main` (WR-08), сверка установщика с дескриптором при публикации (WR-10) и проверка подписи в скрипте входа (WR-11).

Правило вердикта. `open` — объявленной защиты в HEAD нет, или объявленное поведение достижимо нарушается. `closed` с замечанием — объявленное выполнено, а остаток не объявлялся.

**Живая проверка.** Task 2 (UI «Сборки», включая отрицательные наборы) и Task 3 (обновление, откат, изоляция каналов, Authenticode на ПК) плана 17 пройдены живьём на Windows 2026-12-03/04. Task 4 (GPO, политика HKLM, ручная установка вне домена) и Task 5 (DMG/AppImage) пользователь отложил, в `45-HUMAN-UAT.md` они помечены UNVERIFIED. Фаза в статусе `human_needed`. Ни одна угроза реестра не требует, чтобы Task 4/5 были уже выполнены: T-45-65 — это условие проведения отложенной проверки, и оно записано в чек-листе (см. реестр).

---

## Границы доверия

| Граница | Описание | Что пересекает |
|---------|----------|----------------|
| crates.io -> сборка | сторонний код в клиенте, который ставит обновления | `minisign-verify`, `winreg` |
| секреты GitHub -> шаги `release-link.yml` | PFX Authenticode, пароль, закрытый ключ обновлений | секреты CI |
| workflow Link -> релизы | публикация не задевает `release.yml` и теги Trackly | теги `link-v*`, черновик релиза |
| админ-сессия -> загрузка сборки | файл станет исполняемым на всех ПК | кадр «дескриптор + подпись + установщик» |
| Link (устройство) -> сервер | только заголовки устройства, без сессии | `device_id`, секрет устройства, `currentVersion` |
| сервер / сеть -> Link | цель обновления и файл недоверенные, TLS самоподписанный | `UpdateTarget`, тело установщика |
| каталог загрузок -> запуск | файл может быть подменён между проверкой и запуском | `<sha256>.exe` |
| реестр HKLM / файлы конфига -> Link | политика администратора и пользовательский файл | адрес сервера, SPKI-пин, SPN |
| сервер -> UI администратора | названия каналов, версии, имена ПК | `LinkDeviceRowDto`, `LinkBuildDto` |
| артефакты, документация -> публичный репозиторий | утечка остаётся в истории git | реальные данные, ключи |

---

## Реестр угроз

Сокращения:
- `lp` = `crates/link-proto/src/update.rs`
- `lpt/` = `crates/link-proto/tests/`
- `la/` = `crates/link-app/src/`
- `lat/` = `crates/link-app/tests/`
- `bs` = `crates/trackly-app/src/services/link_build_service.rs`
- `bf` = `crates/trackly-app/src/services/link_build_frame.rs`
- `hl` = `crates/trackly-app/src/http/link.rs`
- `hb` = `crates/trackly-app/src/http/link_builds.rs`
- `tc` = `crates/trackly-app/src/tauri_cmds/link.rs`
- `at/` = `crates/trackly-app/tests/`
- `rl` = `.github/workflows/release-link.yml`
- `iso` = `scripts/check-release-isolation.mjs`
- `dep` = `docs/LINK-DEPLOY.md`

Cargo-тесты `at/` подключены через `crates/trackly-app/tests/suites/server.rs:62-87` (`link_build_service`, `link_builds_admin`, `link_devices_channel`, `link_update_isolation`). Тесты `lpt/` и `lat/` идут в `cargo test --workspace` (`ci-fast.yml:157`). Гейты `check-release-isolation` и `check-link-no-channel-words` с `--selftest` стоят в `ci-fast.yml:41-42`, `check-link-frame` и `check-link-section` — в `pnpm lint` (`ui/package.json:16`).

| Threat ID | Категория | Компонент | Решение | Доказательство | Статус |
|-----------|-----------|-----------|---------|----------------|--------|
| T-45-SC | Tampering | `cargo add minisign-verify, winreg` | mitigate | Чекпоинт легитимности пройден до установки, пользователь одобрил (`45-01-SUMMARY.md:29-31`). В `Cargo.lock:3922-3926` у `minisign-verify 0.3.0` нет зависимостей, `winreg 0.56.0` уже был в lock. Объявления: `Cargo.toml:94-95`, `crates/link-proto/Cargo.toml:19`, `crates/link-app/Cargo.toml:51` | closed |
| T-45-01 | Tampering | пакет-двойник | mitigate | Имя и владелец сверены с записью `minisign-verify = "0.3"` в официальном `plugins-workspace` (`45-01-SUMMARY.md:31`). Источник `registry+…crates.io-index` с контрольной суммой: `Cargo.lock:3925-3926` | closed |
| T-45-02 | Info Disclosure | `scripts/link-sign.ps1` | mitigate | Секреты читаются только из env (`:13,22`). Командная строка signtool не печатается, печатается только её вывод (`:41-45`). Временный PFX удаляется в `finally` (`:58-60`). `signCommand` задан объектом `{cmd,args}`: `crates/link-app/tauri.conf.json:45-51` | closed |
| T-45-03 | Info Disclosure | `scripts/link-make-cert.ps1` | mitigate | Subject `'CN=Trackly Link'` (`:15`). Напоминание не коммитить `.pfx`/`.b64` (`:3,29`). `git ls-files` и вся история git не содержат `*.pfx`/`*.b64`/`*.key`. Замечание 1 | closed |
| T-45-04 | EoP | permissions `release-link.yml` | mitigate | Правило I4: `iso:118-150`. Верхний `contents: read`, `contents: write` и `gh release` только в job `publish` с `if:` по `refs/tags/link-v`. Selftest-мутанты `iso:269-305`. Прогон аудитора: основной и `--selftest` — PASS | closed |
| T-45-05 | Tampering | выпуск без подписи при заданных секретах | mitigate | `link-sign.ps1:9` (`ErrorActionPreference = 'Stop'`), `throw` при неудаче signtool (`:50`) и при отсутствии подписи после signtool (`:55`). Затем `rl:140-164`: Verify Authenticode проверяет установщик и извлечённый из него `trackly-link.exe`, при отсутствии подписи или чужом Subject падает | closed |
| T-45-06 | Tampering | `verify_descriptor` | mitigate | `lp:121-139` (minisign-verify, любой ключ списка), `lp:141-172` (разбор дескриптора, сверка version/sha256/size). Тесты: `lpt/update_verify.rs:44` (чужой ключ), `:49` (изменённый байт), `:80` (рассогласование полей) | closed |
| T-45-07 | Tampering | замена старой подписанной сборкой | accept | AR-01 | closed |
| T-45-08 | Info Disclosure | закрытые ключи фикстур | mitigate | В `crates/link-proto/tests/fixtures/update/` в git только открытые ключи (`pub-a.txt`, `pub-b.txt`), дескрипторы и `.sig`. В дереве и истории нет текста закрытого ключа minisign и `PRIVATE KEY`. `check-privacy --hashes`: 0 нарушений | closed |
| T-45-09 | Info Disclosure | DTO `UpdateTarget` | mitigate | В `lp:70-80` нет поля канала. Тест `lpt/update_verify.rs:119-121` (в JSON нет `channel`, `канал`, `test`) | closed |
| T-45-10 | Info Disclosure | секреты подписи в CI | mitigate | Секреты стоят только в `env:` шагов: `rl:121-122` (детект), `:130-132` (сборка), `:186-188` (подпись дескриптора). На уровне job и workflow секретов нет, `set -x` нет | closed |
| T-45-11 | EoP | permissions workflow | mitigate | `rl:21-22` `contents: read`. `contents: write` только в `rl:420-425` (job `publish`, `if: startsWith(github.ref, 'refs/tags/link-v')`). Держит I4 (см. T-45-04). Actions закреплены по SHA (WR-09): `rl:33,36,41,74,77,129,224,428` | closed |
| T-45-12 | Tampering | публикация без подписи | mitigate | `rl:443`: без `link-release.json.sig` publish падает. `rl:446-452` (WR-10): ровно один `.exe`, sha256, имя и версия сверяются с подписанным дескриптором. `rl:461`: релиз только черновиком (`--draft`) | closed |
| T-45-13 | Tampering | инъекция через версию | mitigate | Версия передаётся через env `INPUT_VERSION` (`rl:92-93`) и проверяется регулярным выражением (`rl:100-102`). Тег проверяется в `publish` (`rl:436-440`). Шаг дескриптора дополнительно требует X.Y.Z (`rl:169`) | closed |
| T-45-14 | Spoofing | пользователь подменяет адрес сервера | mitigate | `la/runtime.rs:259-260`: `resolve(&[&policy, &machine, &user])` — единственный вызов. `la/config.rs:190-212`: первый найденный источник решает всё. HKLM только на чтение, HKCU не читается: `la/config.rs:265-288`. Тест `policy_wins_entirely_over_machine_and_user` (`la/config.rs:668`) | closed |
| T-45-15 | Tampering | битая политика молча заменяется файлом | mitigate | `la/config.rs:196-209`: при ошибке возвращается `Invalid` без перехода к следующему источнику. Тесты `policy_invalid_pin_is_not_replaced_by_machine` (`:708`), `config_invalid_machine_is_not_replaced_by_user` (`:526`) | closed |
| T-45-16 | Info Disclosure | реальный адрес и отпечаток в тестах | mitigate | В тестах только вымышленные `server.example.local`, `machine.example.local` (`la/config.rs:678,713,717`). `check-privacy`: 0 | closed |
| T-45-17 | Info Disclosure | журнал спайка, `45-SPIKE.md` | mitigate | `scripts/link-update-spike.ps1:6`: имя ПК и учётной записи не печатаются. `Log` не выводит пути профиля (греп по `Log` с `$target`/`$exe`/`APPDATA` пуст). В `45-SPIKE.md` нет хостов и учётных записей | closed |
| T-45-18 | Tampering | неподписанный установщик спайка | accept | AR-02 | closed |
| T-45-19 | EoP | установка | mitigate | `crates/link-app/tauri.conf.json:58` `installMode: currentUser`. Спайк прошёл под обычной учётной записью без UAC (`45-SPIKE.md:3,27`) | closed |
| T-45-20 | Tampering | `add_build` | mitigate | `bs:545-549`: подпись по `self.keys`. В продакшене это вшитый `UPDATE_PUBLIC_KEYS` (`bs:464-474`), `with_keys` вызывается только в тестах, в `src/` вызовов нет. Далее `bs:551-555` (X.Y.Z), `bs:557-562` (size/sha256), `bs:567-579` (фактический размер и `MZ`). Тесты `at/link_build_service.rs:153,167,182` | closed |
| T-45-21 | Tampering | хранилище блобов | mitigate | Путь строится только из sha256: `bs:523-525` -> `AttachmentStore::blob_path` с `valid_hash` (`attachment_store.rs:21-23,123-124`). Имя файла пользователя на диск не попадает. Запись через `commit_staged` с `persist_noclobber` (`attachment_store.rs:150,171`) | closed |
| T-45-22 | Info Disclosure | резолвер | mitigate | `ResolvedTarget` не реализует `Serialize` (`bs:128-136`). `hl:507-519` отдаёт наружу только `link_proto::UpdateTarget` | closed |
| T-45-23 | DoS | одновременные скачивания | mitigate | Семафор `bs:458,528-530`. `hl:560-564`: 503 + `Retry-After`. Разрешение живёт, пока жив поток тела (WR-01, `hl:572-584`). Тесты `at/link_update_isolation.rs:387`, `at/link_build_service.rs:503` | closed |
| T-45-24 | Tampering | назначение несуществующего | mitigate | `bs:686-695` (проверка `build_id`), `bs:368-383` (устройство), `bs:406-429` (пользователь, каноническая форма WR-04). CHECK-ограничения `migrations/V061__link_builds.sql` (`size > 0`, `channel IN`, `kind IN`). Тест `at/link_build_service.rs:457` | closed |
| T-45-25 | Info Disclosure | закрытые ключи и PFX | mitigate | В `git ls-files` и истории нет `*.key`/`*.pfx`/`*.b64`. В репозитории только открытый `docs/link/trackly-link-signing.cer`. Офлайн-хранение K2 описано в `dep:179-183` | closed |
| T-45-26 | Info Disclosure | поля сертификата | mitigate | `openssl x509` по `docs/link/trackly-link-signing.cer`: subject и issuer — только `CN=Trackly Link` (проверено аудитором) | closed |
| T-45-27 | Tampering | в боевом списке тестовые ключи | mitigate | `lpt/update_keys.rs:28-33` (`production_keys_are_not_fixture_keys`), `:36-42` (подпись фикстуры боевым списком отвергается) | closed |
| T-45-28 | Repudiation | утеря K1 | accept | AR-03 | closed |
| T-45-29 | Info Disclosure | `update_download` | mitigate | `hl:543-559`: неверный формат sha256, отсутствие цели, несовпадение с резолвером устройства и отсутствие блоба дают одинаковый `download_not_found()` (`hl:470-472`). Тест `at/link_update_isolation.rs:233` (`download_only_own_build`) | closed |
| T-45-30 | Info Disclosure | `update_check` | mitigate | `hl:507-519`: ответ — `UpdateTarget` без канала. Тест `at/link_update_isolation.rs:218-227`: в ответе стабильного канала нет `channel`, `канал`, `test`, чужой версии и чужого sha256 | closed |
| T-45-31 | Spoofing | обновления для чужого или запрещённого устройства | mitigate | `hl:148-167` вызывается первым в `update_check` (`hl:484`) и `update_download` (`hl:539`). `hl:112-126`: на неизвестное устройство или неверный секрет — 401, на запрещённое — 403 `LINK_DEVICE_BANNED`. Тест `at/link_update_isolation.rs:316` | closed |
| T-45-32 | DoS | массовые скачивания | mitigate | Семафор (T-45-23). Отдельные корзины rate limit: check — burst 60 (`hl:1075-1083`), download — burst 20 (`hl:1084-1092`). Разброс на клиенте: `la/update/checker.rs:43-53` (см. T-45-49) | closed |
| T-45-33 | Tampering | сервер подменяет дескриптор | accept | AR-04 | closed |
| T-45-34 | Tampering | подмена установщика на диске | mitigate | Каталог `app_local_data_dir()/updates` (`la/config.rs:327-332`, `la/runtime.rs:331`), не temp. Повторная `verify_file` (sha256 и size) прямо перед `spawn`: `la/update/install.rs:43-47`. Замечание 2 | closed |
| T-45-35 | Spoofing | MITM на самоподписанном TLS | mitigate | Загрузка идёт только через `LinkHttp` (`la/update/checker.rs:92,105-111`). `LinkHttp` строится с SPKI-пином: `la/http_client.rs:17,86-96`. Подпись проверяется независимо от TLS (T-45-36) | closed |
| T-45-36 | Tampering | сервер подсовывает неподписанный код | mitigate | `la/update/download.rs:60`: `verify_target` вызывается до сети. `:84-91`: сверка sha256/size, при несовпадении `.part` удаляется. Ключи — `UPDATE_PUBLIC_KEYS` (`la/runtime.rs:337`). Тесты `lat/update_flow.rs:160` (г), `:179` (д), `:197` (е) | closed |
| T-45-37 | DoS | огромный ответ | mitigate | `la/update/download.rs:71`: `limit = desc.size.min(MAX_INSTALLER_BYTES)`. `:115-117`: превышение прерывает загрузку. `:78-81`: `.part` удаляется. Тест `lat/update_flow.rs:197` | closed |
| T-45-38 | EoP | запуск установщика | mitigate | `installMode: currentUser` (T-45-19). Аргументы без повышения прав (`la/update/install.rs:10`). Вне Windows `UnsupportedInstaller` возвращает `Unsupported` (`install.rs:53-60`) | closed |
| T-45-39 | Info Disclosure | логи клиента | mitigate | В логах модуля только версии (`la/update/download.rs:94`, `la/update/mod.rs:1-2`). Логов с секретом, токеном или заголовком в `la/update/` и `la/http_client.rs` нет (греп). Слова о каналах держит гейт T-45-50 | closed |
| T-45-40 | Info Disclosure | документация, `.reg`, скрипт | mitigate | Только placeholder'ы: `dep:4`, `docs/link/policy-example.reg` (`server.example.local`, нулевой отпечаток-образец), `docs/link/logon-install.ps1:9`. `check-privacy --hashes`: 0. IP-адресов в документах нет (греп) | closed |
| T-45-41 | Tampering | шара с установщиком | mitigate | `dep:24-26`: чтение для домена, запись только администраторам. Скрипт входа сверяет Authenticode-подпись и отпечаток до `Unblock-File` и запуска (WR-11): `docs/link/logon-install.ps1:52-55,74-81`. Обновления проверяются подписью отдельно (T-45-36) | closed |
| T-45-42 | Spoofing | неверный отпечаток в политике | mitigate | `dep:73` — где взять отпечаток в Trackly, `dep:80` — что будет при несовпадении. Клиент: `PinMismatch` (`la/http_client.rs:42,57-60`) | closed |
| T-45-43 | Repudiation | утеря или компрометация ключа | mitigate | `dep:151-200`: ротация `[текущий, следующий]`, порядок выпусков, переустановка через GPO, утеря обоих ключей | closed |
| T-45-44 | EoP | админ-маршруты сборок | mitigate | `require_admin` в каждой `build_link_builds_*`: `tc:360,411,422,438,452,468,482,500`. HTTP-обёртки upload и download вызывают `session_identity` + `require_admin` до чтения тела (`hb:42-43,89-90`). Тест-таблица 401/403 на 8 маршрутах: `at/link_builds_admin.rs:205-258` | closed |
| T-45-45 | Tampering | загрузка сборки | mitigate | Сервис плана 07 (T-45-20). Администратор ключ не добавляет: список берётся из `UPDATE_PUBLIC_KEYS`, маршрута для ключей нет. Тест `at/link_builds_admin.rs:278` | closed |
| T-45-46 | DoS | огромная загрузка | mitigate | `hb:44-56`: отсечка по `Content-Length`. `hb:139-147`: `DefaultBodyLimit` только на маршрут загрузки. `bf:14-17` и `bf:86-117`: лимиты дескриптора 16 КиБ, подписи 4 КиБ, установщика `MAX_INSTALLER_BYTES`. Потоковая запись: `hb:63-70` | closed |
| T-45-47 | Tampering | инъекция в Content-Disposition | mitigate | `hb:116-119`: берётся basename. `crates/trackly-app/src/attachments_protocol.rs:48-71`: удаляются CR, LF, `"`, `\`, `;`, остальное идёт в RFC 5987. Тест `attachments_protocol.rs:247`. На устройственном маршруте имя постоянное (`hl:600`) | closed |
| T-45-48 | Info Disclosure | `spa_fallback` маскирует отсутствующий маршрут | mitigate | `at/link_builds_admin.rs:1-6,125-130`: `json()` проверяет `Content-Type`, `:474,481` проверяют `application/octet-stream` и `nosniff` у скачивания | closed |
| T-45-49 | DoS | шторм `update_hint` или опросов | mitigate | Подряд идущие сигналы схлопываются: `la/update/checker.rs:231-239`. Опрос раз в 4 ч со сдвигом до 30 мин (`:48-49`), backoff при ошибках (`:262-266`). Тест `lat/update_checker.rs:226`. Замечание 3 (разброс hint 0–2 мин вместо 0–10) | closed |
| T-45-50 | Info Disclosure | слова о каналах в клиенте | mitigate | `scripts/check-link-no-channel-words.mjs`, подключён в `ci-fast.yml:42`. Прогон аудитора: selftest PASS (7 мутантов) и основной PASS | closed |
| T-45-51 | Tampering | установка не в простое, повторная установка | mitigate | `la/update/checker.rs:271-273` и повторно `:300` — `is_idle` перед `install_when_ready` (`:307`). После успеха задача завершается (`:308`). Перепроверка назначения перед установкой (WR-03): `:276-296`. Тесты `lat/update_checker.rs:292,399`, `lat/update_flow.rs:273` | closed |
| T-45-52 | EoP | автообновление на macOS/Linux | mitigate | `la/update/checker.rs:371-375`: `spawn_if_supported` вне Windows возвращает `None`. `install.rs:53-60`: `Unsupported`. Тест `lat/update_checker.rs:491-507` | closed |
| T-45-53 | Spoofing | запрещённое устройство продолжает опрашивать | mitigate | `la/update/checker.rs:172-179` (`is_fatal`: 401 или `LINK_DEVICE_BANNED`), `:255-258,277-280`: задача завершается. Тест `lat/update_checker.rs:344` | closed |
| T-45-54 | Info Disclosure | `LinkDeviceRowDto` | mitigate | Отдаётся только из `build_link_devices_all` с `require_admin` (`tc:131-135`), HTTP `hl:813-821`. В `crates/link-app`, `crates/link-proto` и `link-ui` этот DTO не используется (греп). Тест 401/403: `at/link_devices_channel.rs:270-277` | closed |
| T-45-55 | Tampering | обогащение чужими данными | accept | AR-05 | closed |
| T-45-56 | Tampering | JS-построитель кадра | mitigate | Один golden-вектор в `ui/scripts/check-link-frame.mjs:20` и в Rust-тесте `bf:208`. Гейт в `pnpm lint`. Прогон аудитора: selftest PASS (3 мутанта) и основной OK | closed |
| T-45-57 | EoP | вкладка администратора | accept | AR-06 | closed |
| T-45-58 | Info Disclosure | имена хостов и ФИО в UI | accept | AR-07 | closed |
| T-45-59 | Tampering | XSS через имена и версии | mitigate | В `ui/src/features/link/` нет `{@html}` (греп пуст). Текст выводится интерполяцией Svelte | closed |
| T-45-60 | Tampering | подмена подписи на клиенте администратора | accept | AR-08 | closed |
| T-45-61 | Tampering | XSS через сообщение сервера | mitigate | То же, что T-45-59: `{@html}` в `ui/src/features/link/` нет, ошибки выводятся интерполяцией | closed |
| T-45-62 | Info Disclosure | имя файла установщика | accept | AR-09 | closed |
| T-45-63 | EoP | скрытие раздела в UI | accept | AR-10 | closed |
| T-45-64 | Info Disclosure | `45-HUMAN-UAT.md`, SUMMARY | mitigate | `45-HUMAN-UAT.md:9`: протокол обезличен. Аудитор прогнал греп по IPv4, SHA-1 и SPKI-отпечаткам, доменным именам и UNC-путям в `45-HUMAN-UAT.md`, `45-*-SUMMARY.md`, `45-SPIKE.md`: пусто, кроме `example.local` в `45-11-SUMMARY.md`. `check-privacy --hashes`: 0. В протоколе есть только номера запусков CI и sha256 публичных тестовых установщиков | closed |
| T-45-65 | Tampering | неверная политика на рабочих ПК | mitigate | Условие записано там, где идёт отложенная проверка: `45-17-PLAN.md:124` (тестовая OU с 1-2 ПК) и `.planning/v1.5-WINDOWS-UAT/03-LINK-DEPLOY-45.md:3,92` (тестовое OU, снятие политики после проверки). GPO пока нигде не применялась: Task 4 помечен UNVERIFIED (`45-HUMAN-UAT.md:75-77`). Замечание 4 | closed |
| T-45-66 | Repudiation | автоодобрение чекпоинтов | mitigate | `45-17-PLAN.md:104,122`: явные чекпоинты живой проверки, одобрение через пересказ не принимается. В `45-HUMAN-UAT.md` ответы пользователя приведены дословно (Task 2, Task 3, перепроверка ревью), непроверенное помечено UNVERIFIED (Task 4, Task 5, «Заключение») | closed |
| T-45-67 | Tampering | отрицательный сценарий подписи | mitigate | Живьём (Task 2) сервер отклонил два отрицательных набора: чужую подпись и установщик одной версии с дескриптором другой (`45-HUMAN-UAT.md`, раздел Task 2). Автотест: `at/link_builds_admin.rs:278,296`. В репозитории только `.sig` чужого ключа (`v0.0.2.foreign.json.sig`), закрытых ключей нет (T-45-08) | closed |

*Статус: open · closed. Решение: mitigate (нужна реализация) · accept (риск принят и записан).*

---

## Принятые риски

| Risk ID | Threat Ref | Обоснование (из плана) | Принято | Дата |
|---------|------------|------------------------|---------|------|
| AR-01 | T-45-07 | Даунгрейд разрешён политикой D-12, решает его только администратор Trackly. Дескриптор привязывает версию к содержимому. Сервер сравнивает версии только на равенство (`hl:474-476,506-508`) | план 45-03 | 2026-12-10 |
| AR-02 | T-45-18 | Тестовые сборки спайка собраны собственным CI и ставились только на тестовый ПК. Подпись проверена в плане 17: Task 3, сценарий Е, подпись Authenticode есть, Subject — проектный | план 45-06 | 2026-12-10 |
| AR-03 | T-45-28 | Порядок ротации и переустановки через GPO описан в `dep:151-200` (план 13 → фактически план 11) | план 45-08 | 2026-12-10 |
| AR-04 | T-45-33 | Клиент проверяет подпись сам, независимо от сервера (D-04, T-45-36). Сервер хранит подписанные данные как есть | план 45-09 | 2026-12-10 |
| AR-05 | T-45-55 | Только чтение, мутаций нет. Резолвер общий с device-эндпоинтами (`bs:905-947`) | план 45-14 | 2026-12-10 |
| AR-06 | T-45-57 | Авторизация на сервере (T-45-44). Раздел «Link» скрыт от не-администраторов (Фаза 44, `check-link-section.mjs`, прогон PASS) | план 45-15 | 2026-12-10 |
| AR-07 | T-45-58 | Данные видит только администратор (T-45-54). Тестов с реальными данными нет (`check-privacy`: 0) | план 45-15 | 2026-12-10 |
| AR-08 | T-45-60 | UI подпись не проверяет, решает сервер (D-04, T-45-20). UI только раскладывает файлы по кадру | план 45-16 | 2026-12-10 |
| AR-09 | T-45-62 | Исходное имя берётся из релиза Link (`<productName>_<version>_x64-setup.exe`), данных организации в нём нет | план 45-16 | 2026-12-10 |
| AR-10 | T-45-63 | Граница проходит на сервере (T-45-44). Раздел уже скрыт от не-администраторов (Фаза 44) | план 45-16 | 2026-12-10 |

*Принятые риски не всплывают в следующих аудитах.*

---

## Замечания (не открывают угрозу)

1. **T-45-03 / T-45-25.** В `.gitignore` нет правил для `*.pfx`, `*.pfx.b64`, `*.key`. Объявленная защита — напоминание в скрипте, privacy-гейт и проверка `git ls-files` — выполнена, утечек в истории нет. Но если `link-make-cert.ps1` запустить с `-OutDir` внутри рабочей копии, `git add .` подхватит PFX. Дешёвая страховка на будущее — добавить эти шаблоны в `.gitignore`.
2. **T-45-34.** Между `verify_file` и `Command::spawn` (`install.rs:43-47`) есть небольшое окно: файл закрывается после проверки и открывается заново при запуске. Объявлено было «повторная проверка непосредственно перед запуском», и это выполнено. Каталог лежит в профиле пользователя, поэтому подменить файл может только процесс того же пользователя.
3. **T-45-49.** В плане 13 разброс после `update_hint` был 0–10 мин. Фаза 45.1 сознательно сократила его до 0–2 мин (`3e126f4a`, `checker.rs:47`, тест `lat/update_checker.rs:521`) и добавила сигнал `update_now` без задержки (`checker.rs:241-247`), по запросу пользователя ускорить доставку. Сигналы по-прежнему схлопываются, на сервере стоят семафор и отдельные корзины rate limit, поэтому защита от шторма остаётся.
4. **T-45-65.** Защита процедурная, и действует она при отложенной проверке Task 4. Когда эта проверка будет проводиться, нужно соблюсти условие «тестовая OU», записанное в `03-LINK-DEPLOY-45.md`.
5. **T-45-12.** Если под тегом `link-v*` секрет `TAURI_SIGNING_PRIVATE_KEY` пуст, шаг подписи завершается с `notice` и кодом 0 (`rl:191-193`). Публикация при этом всё равно невозможна: `publish` требует `.sig` (`rl:443`).
6. **Ревью.** WR-01..WR-11, IN-02, IN-03, IN-05 исправлены (`45-REVIEW-FIX.md`). Рекомендация WR-08 перенести секреты в GitHub Environment с обязательным одобрением (`dep:169-172`) — действие человека, оно не выполнено. В реестре такой угрозы нет.

## Неучтённые флаги

Нет. Раздела `## Threat Flags` нет ни в одном `45-*-SUMMARY.md`.

---

## Журнал аудита

| Дата | Угроз | Закрыто | Открыто | Кто |
|------|-------|---------|---------|-----|
| 2026-12-10 | 68 | 68 | 0 | gsd-security-auditor |

Прогоны аудитора на HEAD `dadbd757`, все с кодом 0:
- `check-privacy --hashes scripts/privacy-tokens.sha256`: PASS, 0 нарушений.
- `check-release-isolation` (основной и `--selftest`, включая мутанты I4 и I7): PASS.
- `check-link-no-channel-words` (`--selftest`, 7 мутантов, и основной): PASS.
- `ui/scripts/check-link-frame.mjs` (`--selftest`, 3 мутанта, и основной): PASS.
- `ui/scripts/check-link-section.mjs` (`--selftest`, 30 мутантов, и основной): PASS.
- `openssl x509` по `docs/link/trackly-link-signing.cer`: subject и issuer `CN=Trackly Link`.
- Cargo не запускался. Тесты найдены по имени и проверено, что они подключены в suite-бинарники или в `cargo test --workspace`. Сплошной прогон — GitHub ci-full (`45-HUMAN-UAT.md`, раздел «Автоматические гейты»).

---

## Подпись

- [x] У всех угроз есть решение (mitigate / accept)
- [x] Принятые риски внесены в журнал
- [x] `threats_open: 0`
- [x] `status: verified`

**Одобрение:** verified 2026-12-10.
