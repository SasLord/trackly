---
phase: 44
slug: link
status: verified
threats_open: 0
asvs_level: 1
created: 2026-12-01
---

# Фаза 44 — Безопасность

> Контракт безопасности фазы: реестр угроз, принятые риски, журнал аудита.
> Реестр составлен при планировании (`register_authored_at_plan_time: true`): 31 план, 104 строки,
> 103 уникальные угрозы. T-44-SC объявлена в планах 01 и 05, ниже это одна строка.
> Решения: 93 `mitigate`, 10 `accept`, `transfer` нет.
> Каждая угроза с решением `mitigate` проверена по коду HEAD (`9f25cadf`), а не по SUMMARY и не по планам.
> Если митигация ссылается на тест, ниже указана реальная тестовая функция из репозитория.
> Поздние планы 44-21..44-31 (пробелы G-1..G-6 живой проверки) меняли поведение ранних планов.
> Поэтому доказательства взяты из текущего кода.

---

## Границы доверия

| Граница | Описание | Что пересекает |
|---------|----------|----------------|
| crates.io -> сборка Link | чужой код попадает в клиент, который держит токены входа | исходники зависимостей |
| миграция -> БД | схема хранит секреты Link | только SHA-256 хэши секретов, токенов, кодов |
| администратор -> сотрудник (код-приглашение) | код передаётся вне системы (мессенджер, бумага) | адрес сервера, SPKI-пин, одноразовый 128-битный секрет |
| диск сервера -> TLS | `server.key` определяет идентичность сервера для всех клиентов Link | приватный ключ, SPKI |
| Link -> сеть (HTTP/WS) | произвольный сервер или MITM в локальной сети | device_id/secret, пароль, Negotiate-токен, cookie сессии |
| Link <-> Kerberos/SSPI ОС | билет доменного пользователя | Negotiate-токен |
| процесс Link -> хранилище ОС / диск / реестр | токены, секрет устройства, конфиг, автозапуск | секреты (keyring или файл 0600), `link.toml`, `HKCU\...\Run` |
| сотрудник -> пользовательский конфиг; администратор/GPO -> машинный конфиг | пользователь может править свои файлы, машинный конфиг — доверенный источник пина | сервер, `pin_sha256`, SPN |
| webview Link -> команды Rust | единственный канал из UI в сеть и секреты | код, логин, пароль (однократно) |
| сеть -> публичные маршруты Link (`link_enroll`, `link_auth_login`, `link_auth_sso`, `link_resume`, `link_logout`, `link_device_status`) | неаутентифицированный вход | секрет кода, пароль, Negotiate, токен устройства |
| браузер/десктоп админа -> админ-API Link (11 маршрутов) | только роль Admin выпускает коды, отзывает и запрещает | коды (один раз), списки входов и компьютеров |
| долгоживущая сессия (30 дней) -> текущее состояние учётки | статус меняет администратор | отзыв, запрет, блокировка |
| config.toml -> старт сервера; сервер -> UI администратора | пути сертификата задаёт администратор, причина отказа попадает в UI | путь и ошибка ОС |
| артефакты фазы -> публичный репозиторий | документация, SUMMARY, UAT | риск утечки реальных данных |

---

## Реестр угроз

Статус: `closed` — защита найдена в коде (файл:строка); для `accept` — запись в журнале принятых рисков ниже.

Сокращения путей: `ls` = `crates/trackly-app/src/services/link_service.rs`, `hl` = `crates/trackly-app/src/http/link.rs`, `tl` = `crates/trackly-app/src/tauri_cmds/link.rs`, `la/` = `crates/link-app/src/`, `lt/` = `crates/link-app/tests/`, `at/` = `crates/trackly-app/tests/`.

### Планы 01–05: зависимости, схема, протокол, TLS сервера, конфиг и секреты клиента

| Threat ID | Кат. | Компонент | Решение | Доказательство | Статус |
|-----------|------|-----------|---------|----------------|--------|
| T-44-SC | T | новые крейты | mitigate | blocking human-verify закрыт ответом пользователя (`44-01-SUMMARY.md`, таблица 7 крейтов + reqwest 0.13). В `crates/link-app/Cargo.toml` и `crates/link-proto/Cargo.toml` новыми прямыми зависимостями стали только одобренные крейты. `zbus`, `tokio-rustls`, `futures-util`, `tokio-tungstenite` уже были в `Cargo.lock` до фазы. `cargo deny` идёт ежедневно в CI (`.github/workflows/cargo-deny.yml`): sources ok, bans ok. Красный статус не связан с подменой крейтов, см. замечание 1 | closed |
| T-44-01 | I | двойники имён | mitigate | имена и версии в `Cargo.lock` побуквенно совпадают с одобренными (keyring-core 1.1.0, windows-/apple-native-keyring-store, zbus-secret-service-keyring-store 1.0.1, cross-krb5 0.5.0, auto-launch 0.6.0, x509-parser 0.18.1); источник у всех — crates.io-index | closed |
| T-44-02 | I | хэш-колонки | mitigate | `migrations/V060__link_devices.sql:15,34,46`: `secret_hash`, `token_hash UNIQUE`, `code_hash UNIQUE` — только BLOB-хэши. Тест `crates/trackly-infra/tests/link_migration.rs::hash_columns_unique_and_sso_tokens_nullable` | closed |
| T-44-03 | T | миграция | mitigate | V060 — только CREATE TABLE/INDEX, `PRAGMA user_version = 60` (:56). Тест `link_migration.rs::migration_file_ends_with_user_version_and_is_additive` | closed |
| T-44-04 | S | подмена сервера при enrollment | mitigate | SPKI в коде `crates/link-proto/src/invite.rs:30,66,94-95`; клиент строит `LinkHttp` с пином из кода до запроса `la/enroll.rs:143` (см. T-44-43) | closed |
| T-44-05 | I | секрет кода в логах | mitigate | ручной `Debug` `invite.rs:37-46` («<скрыт>»); тест `invite.rs::secret_hash_deterministic_and_debug_hides_secret`, `lt/enroll_flow.rs::test7_invite_secret_never_logged` | closed |
| T-44-06 | T | искажение кода | mitigate | 4-байтовая контрольная сумма SHA-256 `invite.rs:52-55,85-88`; тест `tampering_breaks_checksum` | closed |
| T-44-07 | S | хэш не того поля | mitigate | golden-фикстура `crates/link-proto/tests/spki_golden.rs::spki_golden_matches`, `::spki_differs_from_whole_der_hash` | closed |
| T-44-08 | S | потеря/подмена ключа сервера | mitigate | `crates/trackly-app/src/server/tls.rs:344-358`: перевыпуск на сохранённом ключе. `save_cert_only` `:433-454` не трогает `server.key`. `write_private_key` `:410-428` ставит 0600 на unix. У `TlsBundle` нет `Debug` (`:34`). Тест `tls.rs::key_stays_owner_only_after_reissue`. На Windows права ключа наследуются (замечание 6) | closed |
| T-44-09 | I | ключ в DTO | mitigate | `crates/trackly-app/src/server/mod.rs:76-89` `TlsInfo` без PEM: только отпечатки, SAN, host, port | closed |
| T-44-10 | D | пин ломается при продлении | mitigate | тест `tls.rs::san_change_keeps_spki_changes_der`, `spki_golden.rs::same_key_different_san_same_spki`, `lt/pin_tls.rs::pin_survives_reissue_on_same_key` | closed |
| T-44-11 | T | пользовательский конфиг подменяет пин | mitigate | `la/config.rs:187-210` `resolve`: первый найденный источник решает всё, невалидный машинный не заменяется пользовательским. Тесты `config_machine_wins_entirely_over_user`, `config_invalid_machine_is_not_replaced_by_user` | closed |
| T-44-12 | I | токен на диске | mitigate | `la/secrets.rs:279-336` `TokenStore`: keyring или память, файлового хранилища нет. Тест `secrets_token_never_written_to_file_store` | closed |
| T-44-13 | I | device_secret в файле | accept | см. AR-01 (файл 0600: `secrets.rs:147`, тест `secrets_file_store_is_0600_and_roundtrips`) | closed |
| T-44-14 | I | секреты в Debug/логах | mitigate | `Secret` с `Zeroize, ZeroizeOnDrop` и `Debug` = `Secret(***)` (`secrets.rs:31-48`), тест `secrets_debug_is_hidden`. Все `tracing::` в `la/` (27 вызовов) пишут только текст без значений | closed |
| T-44-15 | S | device_id из Roaming | mitigate | `la/config.rs:235-239` `app_local_data_dir()` | closed |

### Планы 06–11: сервис, пин, SSO, автозапуск, UI Link, публичные маршруты

| Threat ID | Кат. | Компонент | Решение | Доказательство | Статус |
|-----------|------|-----------|---------|----------------|--------|
| T-44-16 | S | гонка погашения кода | mitigate | `ls:460-521`: одна транзакция на писателе, `UPDATE ... WHERE used_at_utc IS NULL AND revoked_at_utc IS NULL AND expires_at_utc > ?1` с проверкой `n != 1` (:493-501). Тест `at/link_service.rs::concurrent_redeem_exactly_one_wins` | closed |
| T-44-17 | I | секреты в БД | mitigate | `ls:41-49` OsRng 32 байта + SHA-256; код — 16 байт OsRng (:347-348), в БД только `secret_hash` (:361). Тест `link_service.rs::only_hashes_stored` | closed |
| T-44-18 | E | отозванное устройство входит | mitigate | `verify_device_from` `ls:570-572` (Banned); `resume_by_token` `:698-708`; `is_login_valid` `:1076`; `allow_device` вызывается только из `build_link_devices_allow` с `require_admin` (`tl:108-115`) | closed |
| T-44-19 | I | тайминг сравнения | mitigate | `ls:52-57` `ct_eq` без раннего выхода; используется в `:567` | closed |
| T-44-20 | D | сессия после отзыва | mitigate | `crates/trackly-app/src/server/link_hub.rs` (разрыв по устройству/пользователю); `is_login_valid` `ls:1061-1082`; guard — T-44-51 | closed |
| T-44-21 | S | MITM | mitigate | `la/pin.rs:101-119` SPKI-пин в `verify_server_cert`. Тесты `lt/pin_tls.rs::pin_wrong_pin_rejected_before_first_byte`, `http_wrong_pin_is_mismatch_and_server_sees_no_request`, `ws_wrong_pin_no_upgrade` | closed |
| T-44-22 | S | подмена подписи рукопожатия | mitigate | `pin.rs:121-137` делегирует в `verify_tls12_signature`/`verify_tls13_signature`; тест `pin_tls.rs::pin_forged_signature_rejected` | closed |
| T-44-23 | I | заголовки/куки в логах | mitigate | `la/http_client.rs:175-183` `set_sensitive(true)` для `x-link-secret` и Authorization; `DeviceCreds` Debug скрывает секрет (:29-36); логов значений в `la/` нет; тест `pin_tls.rs::http_device_headers_sent_and_secret_not_in_debug` | closed |
| T-44-24 | T | ослабление проверки | mitigate | в `la/` нет `danger_accept_invalid_certs`; единственный клиент — `http_client.rs:99-107` с `tls_backend_preconfigured` из `build_client_config`; WS использует тот же конфиг (`ws_client.rs:185`). Мутация M1 (`ct_eq` -> true) дала 4 красных теста (`44-20-SUMMARY.md`) | closed |
| T-44-25 | D | мёртвый TCP после сна | mitigate | `la/ws_client.rs:25-27` PROBE_TIMEOUT 5 с, DEFAULT_IDLE 60 с, `idleTimeoutSecs` из hello (:131-136). Тесты `pin_tls.rs::ws_watchdog_pings_then_declares_dead`, `ws_watchdog_pong_keeps_connection_alive` | closed |
| T-44-26 | I | Negotiate-токен в логах | mitigate | `la/sso.rs:16-34` `NegotiateToken` с `Debug` «<скрыт>»; заголовок помечен sensitive (`http_client.rs:182`) | closed |
| T-44-27 | D | блокировка учётки автоповтором | mitigate | в `la/sso.rs`/`authflow.rs` нет пути «SSO не удался -> пароль»; `password_login` вызывается из одного места `commands.rs`. Тесты `lt/commands_contract.rs::password_login_is_called_only_from_commands`, `lt/auth_flow.rs::test6_ip_address_skips_sso_and_flow_never_sends_password`, `test6b_sso_failures_map_to_reasons_and_never_send_password` | closed |
| T-44-28 | S | SSO на IP / NTLM | mitigate | `sso.rs:113-126` `plan_sso`: IP -> `Skip(IpAddress)`; `:86-88` NTLMSSP -> `NtlmFallback`. Тест `sso.rs::ip_hosts_skip`. Живьём п.10 HUMAN-UAT passed (замечание 4) | closed |
| T-44-29 | R | мок принят за проверку SSPI | mitigate | `sso.rs:3-5,62` (мок не считается проверкой). LNK-06 отмечен Complete только по живому п.10 `44-HUMAN-UAT.md` (Windows + AD) | closed |
| T-44-30 | E | путь Run без кавычек | mitigate | `la/autostart.rs:16-32` `quoted_path`, `:87` `WindowsEnableMode::CurrentUser` (без HKLM). Тест `autostart.rs::run_value_quotes_path_with_space`. Живой п.12 не проверен, LNK-03 Pending (замечание 2) | closed |
| T-44-31 | D | Link без окна и иконки | mitigate | `la/window_policy.rs:50-62` `detect_tray`; `main.rs:81-109` без трея окно на панели задач и показывается. Тесты `detect_tray_follows_probe_on_linux_and_is_true_elsewhere`, `skip_taskbar_only_with_tray`. Linux живьём не проверен, LNK-11 Pending | closed |
| T-44-32 | T | пользователь отключает автозапуск | accept | см. AR-02 | closed |
| T-44-33 | T | сеть из webview | mitigate | CSP `crates/link-app/tauri.conf.json:27` (`connect-src 'self' ipc: http://ipc.localhost`); гейт `link-ui/scripts/check-link-layout.mjs:140-142` [L4] (fetch/XMLHttpRequest/WebSocket/{@html}), в `link-ui` lint и в `ci-full.yml:154-156` | closed |
| T-44-34 | I | пароль в DOM/сторе | mitigate | `link-ui/src/components/LoginScreen.svelte:42` локальный `$state`, `:103` очистка после ошибки; в `linkState.ts` пароля нет | closed |
| T-44-35 | D | автовызов login | mitigate | `LoginScreen.svelte:100` — единственный вызов `loginCmd`, только из `submit()` (`:161-163` onsubmit) | closed |
| T-44-36 | S | «принять» новый сертификат | mitigate | гейт [L6] `check-link-layout.mjs:131-133` (запрет «Доверять» в link-ui/src); экран `PinMismatchScreen.svelte` без принятия | closed |
| T-44-37 | S | перебор кодов | mitigate | секрет 128 бит (`ls:347`); `hl:745-747` свой GovernorLayer (1/с, burst 5). Тест `at/link_enroll.rs::link_enroll_rate_limited_after_burst` | closed |
| T-44-38 | S | перебор паролей | mitigate | `hl:748-750` свой GovernorLayer на `link_auth_login`; устройство до пароля `hl:293-297`. Тесты `at/link_auth.rs::link_auth_login_rate_limited_after_burst`, `link_auth_login_checks_device_before_password` | closed |
| T-44-39 | E | запрещённое устройство входит | mitigate | `verify_device_headers` до учётных данных в login/sso/resume (`hl:293,399,467`). Тест `at/link_revoked_device.rs::banned_device_cannot_login_by_password_sso_or_token` | closed |
| T-44-40 | E | фиксация сессии | mitigate | `crates/trackly-app/src/http/auth.rs:129-138` flush + `cycle_id` до insert identity; Link зовёт его из `hl:175`. Тест `link_auth.rs::link_auth_login_issues_token_and_binds_session` (:182-204, подложенная cookie исчезает, id сменился) | closed |
| T-44-41 | I | детали Kerberos/БД в ответах | mitigate | `hl:70-88` тела `{code, message}`, `internal_err` отдаёт только «Внутренняя ошибка сервера». Тест `link_auth.rs::link_auth_sso_distinguishes_disabled_challenge_denied` (:579, нет «keytab» в теле) | closed |
| T-44-42 | T | регресс браузерного входа | mitigate | общий `establish_session` (`auth.rs:124,188`); браузерные наборы (`app_auth`) зелёные в `ci-full` на `main` (прогон 46647015677, success) | closed |

### Планы 12–20: клиентские потоки, guard, цикл подключения, админ-API, UI, закрытие

| Threat ID | Кат. | Компонент | Решение | Доказательство | Статус |
|-----------|------|-----------|---------|----------------|--------|
| T-44-43 | S | enrollment с подменённым сервером | mitigate | `la/enroll.rs:143` пин из кода, запись секрета/конфига только после ответа (`:159-167`). Тест `lt/enroll_flow.rs::test2_pin_mismatch_sends_nothing_and_saves_nothing`; мутация M5 красная | closed |
| T-44-44 | D | автоповтор пароля | mitigate | см. T-44-27; `commands.rs:84-123` — единственный путь | closed |
| T-44-45 | I | пароль/токен в памяти и логах | mitigate | `la/authflow.rs:257-271` пароль в `Secret`, `req.password.zeroize()`; `LoginInput` Debug скрыт (`commands.rs:46-54`), тест `commands_contract.rs::login_input_debug_hides_password`; `commands_do_not_return_secrets` (нет `tracing::` в commands.rs) | closed |
| T-44-46 | E | автовход после отзыва | mitigate | `authflow.rs:143-145,199-201` флаг `revoked` до токена и SSO. Тест `auth_flow.rs::test5_revoked_blocks_sso_until_password_login_accepted`; мутация M4 красная | closed |
| T-44-47 | R | локальный выход без серверного | accept | см. AR-03 | closed |
| T-44-48 | I | ФИО и сервер на экране | accept | см. AR-04 | closed |
| T-44-49 | D | Link без окна (Linux) | mitigate | `link-ui/src/App.svelte:25` `showQuit = !tray_available`; `tray_available` из Rust (`la/state.rs:80`, `main.rs:81`) | closed |
| T-44-50 | T | сеть из webview | mitigate | см. T-44-33 (гейт [L4] в CI) | closed |
| T-44-51 | E | сессия после отзыва | mitigate | `crates/trackly-app/src/http/mod.rs:98-130` `link_guard` на каждом запросе (подключён `:260-264`); WS регистрируется в `LinkHub` (`ws.rs:167-175`), закрывается кодом 4401 (`ws.rs:279`). Тесты `at/link_revoke.rs::revoked_login_gets_401_on_next_request_and_session_is_flushed`, `ws_of_revoked_device_closes_with_4401_without_new_request`; мутация M2 красная | closed |
| T-44-52 | E | путь блокировки без хука | mitigate | хуки `services/auth.rs:241-251` (блокировка/удаление), `request_service.rs:1184-1194` (отклонение регистрации). Независимо `user_active` в guard (`ls:1079,1085-1094`: `is_active`, `deleted_at_utc`). Тесты `link_revoke.rs::blocking_user_revokes_logins_but_not_device_and_closes_ws`, `deleting_user_revokes_logins`, `rejecting_accepted_ad_registration_revokes_logins`, `inactive_user_link_session_gets_link_revoked`; мутация M3 красная | closed |
| T-44-53 | D | ложный сброс при сбое БД | mitigate | `http/mod.rs:124-126` ошибка чтения -> warn и пропуск. Тест `link_revoke.rs::db_read_error_in_guard_does_not_log_out` | closed |
| T-44-54 | E | запрещённое устройство через SSO | mitigate | `hl:399-403` `verify_device_headers` до `negotiate_identity`. Тест `link_revoked_device.rs::banned_device_cannot_login_by_password_sso_or_token` | closed |
| T-44-55 | D | шторм переподключений | mitigate | `la/backoff.rs:8,21-27` удвоение, джиттер 0.8..1.2, потолок 30 с. Тест `lt/connection_loop.rs::loop_backoff_sequence_grows_to_30s_cap` | closed |
| T-44-56 | S | подмена при переподключении | mitigate | один `LinkHttp` с пином на сессию; WS берёт его `tls_config()` (`ws_client.rs:185`); других клиентов в `la/` нет (см. T-44-24) | closed |
| T-44-57 | E | автовход после отзыва | mitigate | `la/connection.rs:754-758` `Closed{revoked:true}` -> `RevokedSignal`. Тест `connection_loop.rs::loop_revoked_close_wipes_token_and_stops_cycle` | closed |
| T-44-58 | I | токены в логах цикла | mitigate | в `connection.rs` два лога (`:348` с `HttpError`, где Display без значений; `:357`), значений нет | closed |
| T-44-59 | R | показ формы пароля при обрыве | mitigate | `authflow.rs:183-186` сеть/5xx -> `Offline`, токен остаётся. Тесты `auth_flow.rs::test3_resume_network_error_is_offline_and_keeps_token`, `connection_loop.rs::reduce_startup_offline_is_not_needs_login_but_server_verdict_is` | closed |
| T-44-60 | E | не-админ управляет Link | mitigate | `tl:21-25` `require_admin` (`Action::ManageUsers`, только Admin: `trackly-core/src/auth.rs:147,169`) во всех 11 `build_*`; HTTP-обёртки `hl:596-707` с `session_identity`. Тесты `at/link_admin.rs::all_nine_routes_401_without_session_and_403_for_non_admin` (проверяет 11 маршрутов), `build_helpers_gate_every_route_with_manage_users` | closed |
| T-44-61 | I | повторное чтение кода | mitigate | `crates/trackly-app/src/dto/link.rs:23-50` код только в `InviteIssuedDto`, в `InviteRowDto` его нет; в БД только хэш. Тест `link_admin.rs::dtos_do_not_expose_code_or_hash_fields` | closed |
| T-44-62 | I | события не админам | mitigate | `crates/trackly-app/src/dto/printer.rs:493` `LinkChanged` -> только `Role::Admin`. Тест `link_admin.rs::link_changed_is_visible_only_to_admin_subscribers` | closed |
| T-44-63 | T | мутации вне реестра | mitigate | `at/role_endpoint_matrix.rs:7204-7219` все `link_*`; `at/entities_support/registry.rs:162-163` link_service.rs | closed |
| T-44-64 | S | чужой SPKI в коде | mitigate | `tl:36-45` SPKI из `ctx.server_tls_info()` (`context.rs:165-167`, `ServerHandle.tls`); в `CreateInviteRequest` (`dto/link.rs:15-20`) поля SPKI нет. Тест `link_admin.rs::invite_is_issued_with_running_server_spki_and_requested_host` | closed |
| T-44-65 | E | расширение прав webview | mitigate | `crates/link-app/capabilities/main.json` — 3 разрешения; гейт [L3] `check-link-layout.mjs:111-125`; тесты `commands_contract.rs::command_names_equal_fixture`, `generate_handler_equals_fixture` | closed |
| T-44-66 | D | Link не завершается при выходе из сеанса | mitigate | `la/main.rs:131-135` блокируется только неявный выход (`code.is_none()`), явный проходит. Тест `commands_contract.rs::quit_goes_through_app_control_not_process_exit`. Живой п.17 не проверен (замечание 2) | closed |
| T-44-67 | S | чужой экземпляр в RDS | mitigate | `main.rs:53-57` `tauri_plugin_single_instance::init` без `Global\`; LNK-05 Pending до живого п.17 | closed |
| T-44-68 | I | пароль через команду | accept | см. AR-05 | closed |
| T-44-69 | E | раздел через URL | mitigate | гейт [S2] `ui/scripts/check-link-section.mjs:88-99` (в `ui` lint); серверный 403 — T-44-60 | closed |
| T-44-70 | I | код в DOM/сторе | mitigate | `ui/src/features/link/InviteModal.svelte:36` локальный `$state issued`; модалка монтируется по `{#if inviteOpen}` (`LinkPage.svelte:236-243`) и стирается при закрытии; в таблицах кода нет (T-44-61) | closed |
| T-44-71 | S | адрес в коде | accept | см. AR-06 | closed |
| T-44-72 | T | случайный массовый отзыв | mitigate | `ui/src/features/users/UserFormModal.svelte:303-322` инлайн-подтверждение с числом входов; кнопка `disabled={linkLogins === 0}` | closed |
| T-44-73 | E | не-админ зовёт users_revoke_link | mitigate | `tl:144-150` `require_admin`; тест T-44-60 включает `users_revoke_link` | closed |
| T-44-74 | I | SPKI в UI | accept | см. AR-07 | closed |
| T-44-75 | I | реальные данные в репо | mitigate | `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` на HEAD: PASS, 0 нарушений (прогон аудитора 2026-12-01); поиск доменов в `docs/LINK-CLIENT.md` и артефактах фазы находит только `example.*` | closed |
| T-44-76 | R | мок принят за живую проверку | mitigate | `.planning/REQUIREMENTS.md:148,150,155` LNK-03/05/11 Pending; `44-VERIFICATION.md:43,45,50`; `44-HUMAN-UAT.md` п.12, 17–19 «не проверено» | closed |
| T-44-77 | T | мутация осталась в коде | mitigate | `44-20-SUMMARY.md` (git checkout + пустой `git status`); рабочее дерево на HEAD чистое, M1–M5 в коде отсутствуют (`pin.rs:24-30`, `http/mod.rs:115`, `authflow.rs:143`) | closed |
| T-44-78 | D | вакуумные тесты | mitigate | M1–M5 с уникальными якорями, все красные (`44-20-SUMMARY.md`, таблица мутаций); несущие тесты существуют (см. T-44-21/51/52/46/43). Аудитор мутации не повторял | closed |

### Планы 21–31: пробелы живой проверки G-1..G-7

| Threat ID | Кат. | Компонент | Решение | Доказательство | Статус |
|-----------|------|-----------|---------|----------------|--------|
| T-44-G1-01 | I | server_error в DTO | mitigate | `crates/trackly-app/src/server/mod.rs:355-364` и `http/settings.rs:252-258`: в слот пишется `format!("Сервер не запущен: {e}")` (путь + ошибка ОС/разбора; PEM не попадает). Читается только за `ManageSettings` (`http/settings.rs:144-145`, `tauri_cmds/auth.rs:186-187,371-372`) | closed |
| T-44-G1-02 | D | старт без сервера | accept | см. AR-08 | closed |
| T-44-G6-01 | D | прокрутка страниц | mitigate | `PageBody` (`scroll=contain`); визуальная проверка — G-6 passed в `44-HUMAN-UAT.md` (повторная проверка 2026-12-01) | closed |
| T-44-G2-01 | S | handler_device_status | mitigate | `hl:426-453` через `verify_device_from` (`ct_eq`, `ls:567`); без валидной пары — 401 | closed |
| T-44-G2-02 | I | перебор device_id | mitigate | `hl:117-121` Unknown и BadSecret -> одинаковый 401 `LINK_DEVICE_UNKNOWN`; ответ `DeviceStatusResponse{banned}`. Тест `at/link_device_status.rs::bad_secret_and_unknown_device_are_indistinguishable` | closed |
| T-44-G2-03 | D | опрос статуса | mitigate | `hl:751-753` свой governor. Тест `link_device_status.rs::rate_limited_on_sixth_request` | closed |
| T-44-G6-02 | T | гейт check-page-body | mitigate | `ui/scripts/check-page-body.mjs` с `--selftest` в `ui` lint; подключение держит `check-lint-selftest-wiring.mjs` | closed |
| T-44-G3-01 | E | link_devices_all / ban | mitigate | `hl:657-675` `session_identity`; `tl:117-132` `require_admin`; Tauri `tl:224-241` через `resolve_tauri_identity`. Тест `link_admin.rs::all_nine_routes_401_...` (оба маршрута в списке, `:192-193`) | closed |
| T-44-G3-02 | I | LinkDeviceRowDto | mitigate | `dto/link.rs:80-100` без `secret_hash`, токенов и `last_ip`; SELECT `ls:840-847` эти колонки не читает | closed |
| T-44-G3-03 | R | кто запретил | mitigate | `ls:816-825` (`ban_device`), `:776-784` (`revoke_login`), `:893-905` (`revoke_user_logins`) пишут `revoked_by_user_id` | closed |
| T-44-G2-04 | S | подмена сервера при опросе | mitigate | `la/connection.rs:339-343` опрос через `self.http` (`LinkHttp` с пином) | closed |
| T-44-G2-05 | D | частота опроса | mitigate | `connection.rs:378-380` 30 с / потолок 60 с, `:642-671`. Тест `connection_loop.rs::revoked_polls_30s_then_exactly_every_60s_and_stays_revoked` | closed |
| T-44-G2-06 | E | самосброс запрета | mitigate | `connection.rs:678-686` флаг снимается только при `DeviceStatus::Allowed` (ответ `banned=false`). Тест `revoked_unknown_keeps_state_and_cap_does_not_grow` | closed |
| T-44-G4-01 | T | сброс при машинном конфиге | mitigate | `la/runtime.rs:299-302` и `enroll.rs:215-217` -> `ResetForbidden`. Тест `enroll_flow.rs::g4_reset_forbidden_with_machine_config_and_erases_nothing` | closed |
| T-44-G4-02 | I | остатки секретов | mitigate | `enroll.rs:225-234`: токен, секрет устройства, `link.toml`, новый `device_id`; логи без значений. Тест `g4_reset_erases_user_files_secrets_and_changes_device_id` | closed |
| T-44-G4-03 | S | новый сервер | mitigate | новое подключение только через `setup_with_invite` с пином из кода (`enroll.rs:143`), см. T-44-43 | closed |
| T-44-G4-04 | T | случайный сброс | mitigate | `link-ui/src/components/ResetEnrollmentModal.svelte:36-58` Modal, `initialFocus=".reset-cancel button"` | closed |
| T-44-G4-05 | T | обход ограничения | mitigate | UI скрывает по `reset_available` (`App.svelte:26`); запрет держит ядро (T-44-G4-01) | closed |
| T-44-G5-01 | S | host в коде | mitigate | SPKI только из запущенного сервера (`tl:36-45`); имя хоста при TLS не сверяется (`pin.rs:105`) | closed |
| T-44-G5-02 | I | san_dns_names в DTO | accept | см. AR-09 | closed |
| T-44-G3-04 | T | случайный запрет | mitigate | `ui/src/features/link/LinkPage.svelte:272-296` Modal, `initialFocus=".ban-cancel button"` (`:276,288`) | closed |
| T-44-G3-05 | I | поля компьютера в UI | accept | см. AR-10 | closed |
| T-44-G7-01 | I | docs/UAT в публичном репо | mitigate | см. T-44-75 (PASS на HEAD); `44-HUMAN-UAT.md` обезличен (`192.0.2.10` — TEST-NET, «<ноутбук>.local») | closed |
| T-44-G7-02 | R | ложное закрытие UAT | mitigate | `44-HUMAN-UAT.md`: каждая отметка со ссылкой на сообщение пользователя и дату; п.12, 17–19 «не проверено», требования Pending (замечание 3) | closed |

---

## Журнал принятых рисков

| Risk ID | Угроза | Обоснование | Кто принял | Дата |
|---------|--------|-------------|------------|------|
| AR-01 | T-44-13 | `device_secret` при недоступном хранилище ОС лежит в файле с правами 0600. Это отзываемая идентичность устройства и осознанное отступление от ADR 0002 (D-27) | план 44-05 (пользователь при планировании) | 2026-12-01 |
| AR-02 | T-44-32 | D-17 требует, чтобы автозапуск был всегда включён: Link восстанавливает запись при старте. Диспетчер задач может переопределить StartupApproved; это следствие решения, оно отмечено в SUMMARY | план 44-09 (пользователь при планировании) | 2026-12-01 |
| AR-03 | T-44-47 | Если сервер недоступен, локальный выход всё равно выполняется. Серверный токен остаётся, его отзывает администратор (UI-SPEC §6.7) | план 44-12 (пользователь при планировании) | 2026-12-01 |
| AR-04 | T-44-48 | ФИО и сервер на экране — данные самого сотрудника в локальном окне | план 44-13 (пользователь при планировании) | 2026-12-01 |
| AR-05 | T-44-68 | Пароль один раз проходит через IPC-команду, сразу оборачивается в `Secret` с zeroize, не логируется, в сеть уходит только по пину | план 44-17 (пользователь при планировании) | 2026-12-01 |
| AR-06 | T-44-71 | Адрес в коде вводит сам администратор. SPKI сервер берёт из запущенного сертификата (план 16) | план 44-18 (пользователь при планировании) | 2026-12-01 |
| AR-07 | T-44-74 | Отпечаток SPKI — публичный хэш открытого ключа, его видит только администратор в настройках | план 44-19 (пользователь при планировании) | 2026-12-01 |
| AR-08 | T-44-G1-02 | Если сервер не стартовал, десктоп продолжает работать, а LAN-режим выключен до исправления. Причина видна в статусе | план 44-21 (пользователь при планировании) | 2026-12-01 |
| AR-09 | T-44-G5-02 | `san_dns_names` — публичные имена из сертификата. DTO читают только роли с доступом к сетевым настройкам (`ManageSettings`) | план 44-29 (пользователь при планировании) | 2026-12-01 |
| AR-10 | T-44-G3-05 | Поля компьютера показываются только в админ-разделе, секретов и IP в DTO нет | план 44-30 (пользователь при планировании) | 2026-12-01 |

*Принятые риски не поднимаются повторно в следующих аудитах.*

---

## Флаги угроз из SUMMARY

| Источник | Флаг | Сопоставление |
|----------|------|---------------|
| 44-05, 44-07 | «Новых поверхностей вне threat_model нет» | информационно |
| 44-06 | «маршруты появятся в планах 11/14/16» | соответствует T-44-37..42, T-44-51..54, T-44-60..64 |
| 44-09 (раздел «Угрозы») | T-44-30/31 закрыты, T-44-32 принят | соответствует реестру |
| 44-10, 44-12, 44-13, 44-15, 44-17, 44-18 | перечислены свои T-44-NN | соответствует реестру |
| 44-11 | пять публичных маршрутов | T-44-37..42 |
| 44-14 | «guard и хуки сужают доступ» | T-44-51..54 |
| 44-16 | девять админ-маршрутов | T-44-60..64. Планы 44-25 добавили ещё два (`link_devices_all`, `link_devices_ban`), они покрыты T-44-G3-01 |
| 44-23 | «нет новой поверхности сверх threat_model» | публичный `link_device_status` — T-44-G2-01..03 |

Незарегистрированных флагов нет.

---

## Замечания аудитора (не блокируют, угроз реестра не открывают)

1. **cargo-deny красный с 2026-11-28 (сразу после установки зависимостей фазы).** План 20 обещал `cargo deny`, но не выполнил его (утилиты нет на машине). Ежедневный CI-прогон (`cargo-deny.yml`, последний 46487323873) падает по двум причинам:
   (а) `licenses`: `webpki-root-certs 1.0.12` (CDLA-Permissive-2.0) приходит через `rustls-platform-verifier` <- `reqwest 0.13.5` <- `link-app` и `tauri`. Лицензия не в allow-списке `deny.toml`. Link этот верификатор не использует (`tls_backend_preconfigured`).
   (б) `advisories`: RUSTSEC-2026-0620 (`curve25519-dalek 5.0.0-rc.1`, только AVX-512 backend) через `sspi` -> `trackly-infra`. Это не зависимость фазы 44.
   `sources` и `bans` зелёные, поэтому T-44-SC закрыта. Гейт нужно вернуть в зелёный: добавить лицензию в `deny.toml` и решить по advisory (ignore с обоснованием или обновление `sspi`). Иначе следующая настоящая проблема в зависимостях утонет в уже красном статусе.
2. **Живые проверки не закончены.** Не проверены HUMAN-UAT п.12 (автозапуск после перезагрузки, кавычки в `HKCU\...\Run` — T-44-30), п.17 (RDS, завершение при выходе из сеанса — T-44-66/67) и п.18–19 (Linux GNOME без трея и без Secret Service — T-44-31/49, T-44-12). Процесс это учитывает: LNK-03/05/11 остаются Pending в `REQUIREMENTS.md` и `44-VERIFICATION.md`, а `44-VALIDATION.md` остаётся `status: draft`. Доказательства по этим угрозам — код и тесты. Поведение на реальной платформе нужно подтвердить вместе с пилотом (DST-06) до планирования фазы 45.
3. **T-44-G7-02.** Пункты 1–4 и 7–16 `44-HUMAN-UAT.md` отмечены passed по общему сообщению пользователя («всё верно работает»), без построчной разметки. Это собственное сообщение пользователя, а не пересказ, поэтому правило соблюдено. Но покрытие отдельных пунктов этим подтверждено слабее, чем у G-1..G-10.
4. **T-44-28.** NTLM отсекается по префиксу `NTLMSSP` у сырого токена (`la/sso.rs:86`). Если NTLM придёт внутри SPNEGO-обёртки, префикс не совпадёт. Защита сохраняется на сервере: акцептор работает только с Kerberos-keytab. Живой п.10 (Windows + AD) пройден.
5. **T-44-68/T-44-45.** `post_json` сериализует запрос в `serde_json::Value` (`la/http_client.rs:224`). Эта копия пароля не обнуляется, `zeroize` чистит только `LinkLoginRequest`. Остаток покрывается принятым AR-05.
6. **T-44-08.** Права 0600 на `server.key` ставятся только на unix. На Windows ключ наследует ACL портативного каталога. Это задокументированный остаток (`server/tls.rs:312-313`), тест 5 его не покрывает.

---

## Журнал аудита безопасности

| Дата аудита | Всего угроз | Закрыто | Открыто | Кто проводил |
|-------------|-------------|---------|---------|--------------|
| 2026-12-01 | 103 | 103 (93 mitigate + 10 accept) | 0 | gsd-security-auditor (ASVS L1, block_on: open) |

Метод: статическая проверка кода HEAD `9f25cadf` и наличия названных тестов (grep по репозиторию). `cargo test` аудитор не запускал. Опора на CI: `ci-full`/`ci-fast` на `main` зелёные (прогоны 46647015677/46647015697). `check-privacy --hashes` запущен аудитором: PASS.

---

## Подпись

- [x] У всех угроз есть решение (mitigate / accept / transfer)
- [x] Принятые риски записаны в журнал
- [x] `threats_open: 0` подтверждено
- [x] `status: verified` выставлен во frontmatter

**Утверждение:** verified 2026-12-01
