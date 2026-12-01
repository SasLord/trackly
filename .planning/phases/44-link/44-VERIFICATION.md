---
phase: 44-link
verified: 2026-12-02T00:00:00Z
status: passed
score: 5/5 must-haves verified (код); 3 живых пункта отложены по решению пользователя
overrides_applied: 0
re_verification:
  previous_status: none
deferred_live_checks:
  - requirement: LNK-03
    item: "HUMAN-UAT п.12 — автозапуск после перезагрузки Windows"
  - requirement: LNK-05
    item: "HUMAN-UAT п.17 — RDS, два пользователя"
  - requirement: LNK-11
    item: "HUMAN-UAT п.18-19 — Linux GNOME без AppIndicator / Secret Service"
---

# Фаза 44: Link — транспорт, пин сертификата и вход. Отчёт верификации

**Цель фазы:** Link работает как фоновый клиент: живёт в трее, стартует с системой, безопасно говорит с сервером и впускает сотрудника без лишних действий.
**Статус:** passed (с отложенными живыми проверками, см. ниже)
**Повторная верификация:** нет, первичная.

## Достижение цели

| # | Критерий ROADMAP | Статус | Свидетельства в коде |
|---|------------------|--------|----------------------|
| 1 | Только иконка в трее, старт свёрнутым, закрытие прячет окно, выход только из меню трея | VERIFIED | `tauri.conf.json`: окно `visible:false`; `main.rs` вызывает `set_skip_taskbar(skip_taskbar(tray_available))`; `WindowEvent::CloseRequested` идёт в `apply_close_policy` (`window_policy.rs`: `prevent_close` + `close_action`); `tray.rs` (425 строк, 7 тестов); `autostart.rs` с `ensure_enabled`, путь в кавычках. Живая проверка: п.4, п.11 passed (Windows) |
| 2 | Один экземпляр; на RDS у каждого пользователя свой | VERIFIED (код) / отложено (живое) | `tauri_plugin_single_instance::init` -> `show_and_focus` в `main.rs`. RDS-поведение живьём не проверено (п.17) |
| 3 | SSO на доменном ПК; пароль вне домена; запоминание в хранилище ОС; отзыв администратором | VERIFIED | `sso.rs`: трейт-провайдер, реальный SPNEGO под `cfg(windows)`, токен скрыт в `Debug`; `secrets.rs`: keyring-core с windows/apple/secret-service хранилищами; `authflow.rs`; сервер: `link_auth_login`, `link_auth_sso`, `link_resume`, `link_logout`, админ-маршруты отзыва (`link_logins_revoke`, `link_devices_ban`, `users_revoke_link`), `LinkHub::revoke_device/revoke_user` разрывает WS. Живьём: п.10, 13-15 passed (Windows + AD) |
| 4 | Несовпадение отпечатка: понятная ошибка, ничего не отправляется | VERIFIED | `pin.rs`: свой `ServerCertVerifier` сверяет SHA-256 от SPKI листа константным сравнением, имя хоста не сверяется (D-08), подписи проверяются алгоритмами провайдера; единый `ClientConfig` для HTTP и WS; `dangerous()` используется только для установки этого верификатора (единственное вхождение, `pin.rs:157`). Тесты `pin_tls.rs` проверяют `PinMismatch` для HTTP и WS. Живьём: п.5 passed |
| 5 | «Нет связи», самопереподключение, догрузка после сна, Linux без трея | VERIFIED (код) / отложено (Linux живьём) | `connection.rs` (781 строк, 11 тестов в `connection_loop.rs`): `Offline`, `Backoff`, `SleepDetector`/`WakeSignal`, `resync` при `ResyncRequired` и после переподключения; `main.rs`: `detect_tray` -> при отсутствии трея окно остаётся на панели задач и закрытие сворачивает (`close_action`). Живьём: п.8, 16 passed; Linux (п.18-19) не проверен |

**Счёт:** 5/5 критериев подтверждены кодом; живые подтверждения есть для 2 из 5 полностью и частично для остальных.

## Покрытие требований (REQUIREMENTS.md)

Все 9 ID из PLAN/ROADMAP учтены; осиротевших требований за фазой нет.

| Требование | Статус кода | Живая проверка | Статус в REQUIREMENTS |
|------------|-------------|----------------|-----------------------|
| LNK-02 | SATISFIED | п.11 passed | подлежит отметке Complete |
| LNK-03 | SATISFIED (код: `autostart.rs`, `ensure_enabled` при старте) | п.12 НЕ проверен | остаётся Pending |
| LNK-04 | SATISFIED | п.4, 11 passed | подлежит отметке Complete |
| LNK-05 | SATISFIED (код: single-instance) | п.17 НЕ проверен | остаётся Pending |
| LNK-06 | SATISFIED | п.10 passed (Windows + AD) | подлежит отметке Complete |
| LNK-07 | SATISFIED | п.3-7, 13-15 passed | подлежит отметке Complete |
| LNK-08 | SATISFIED | п.5 passed | подлежит отметке Complete |
| LNK-09 | SATISFIED | п.8, 16 passed | подлежит отметке Complete |
| LNK-11 | SATISFIED (код: `detect_tray`, режим без трея) | п.18-19 НЕ проверены | остаётся Pending |

Замечание: в таблице трассировки `REQUIREMENTS.md` все девять пока «Pending»; чекбоксы LNK-02, 04, 06-09 стоит перевести в Complete, LNK-03/05/11 оставить.

## Ключевые связи и данные

| Связь | Статус |
|-------|--------|
| Клиент -> `link_enroll`/`link_auth_*`/`link_resume`/`link_device_status` (маршруты зарегистрированы в `http/link.rs`) | WIRED |
| Админ UI -> `link_*` маршруты -> `link_cmds` -> `LinkService` (БД, миграция V060) | WIRED |
| Блокировка пользователя / отзыв -> `LinkHub` -> разрыв WS -> клиент `Revoked` | WIRED (тесты `link_revoke.rs`, 11; п.6, 13, 15 живьём) |
| `PinVerifier` -> HTTP и WS через один `ClientConfig` | WIRED |

Заглушек и маркеров TBD/FIXME/XXX/TODO в `link-app/src`, `link-proto/src`, `link_service.rs`, `http/link.rs` не найдено.

## Тестовое покрытие (выборочно, без повторного прогона)

Тесты присутствуют для всех несущих областей: `pin_tls.rs` (15), `auth_flow.rs` (17), `enroll_flow.rs` (15), `connection_loop.rs` (11), `commands_contract.rs` (9), `link_admin.rs` (23), `link_revoke.rs` (11), `link_service.rs` (17), `link_auth.rs` (7), `link_device_status.rs` (5). По данным 44-VALIDATION.md сплошной ci-full зелёный (план 44-31); CI ci-fast/ci-full зелёные на `6c6bb665`; последующий `753ed97a` прошёл скоуп-тесты, clippy, fmt и UI-гейты локально. Эти данные принимаются как собранные заранее и в этой верификации не перепроверялись. `check-privacy.mjs` требует локальный файл хешей (`--hashes`), поэтому здесь не запускался.

## Отложенные живые проверки (Deferred live checks)

Известные, подтверждённые пользователем как непроверенные (2026-12-02); код присутствует, это не пробелы в коде. Перенесены в долг вехи: проверить вместе с пилотом установки (DST-06) до планирования Фазы 45.

| Требование | Пункт HUMAN-UAT | Что проверить |
|------------|-----------------|---------------|
| LNK-03 (Pending) | 12 | Перезагрузка Windows: Link стартует свёрнутым; запись `HKCU\...\Run` с путём в кавычках; восстановление записи |
| LNK-05 (Pending) | 17 | RDS: два пользователя, у каждого свой экземпляр и иконка; чистое завершение при выходе из сеанса |
| LNK-11 (Pending) | 18-19 | Linux GNOME: окно на панели без AppIndicator, «Закрыть Link» в меню; подпись про отсутствие Secret Service |

## Найденные проблемы

Блокеров нет. Предупреждения (не влияют на статус): трассировка REQUIREMENTS.md не обновлена под результаты UAT; в UAT много пунктов отмечено «со слов пользователя», без построчной разметки.

## Итог

Все код-уровневые must-haves выполнены и подкреплены реализацией, тестами и живой проверкой на Windows/macOS. Единственные незакрытые элементы: три отложенные живые проверки, признанные пользователем.

---

_Verified: 2026-12-02_
_Verifier: Claude (gsd-verifier)_
