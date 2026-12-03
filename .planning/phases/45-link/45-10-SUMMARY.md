---
phase: 45-link
plan: 10
subsystem: link-client-update
tags: [update, pinning, minisign, nsis, idle]
requires: [45-03, 45-06]
provides:
  - модуль link_app::update (verify, download, install, idle)
  - LinkHttp::get_stream и LinkHttp::check_update
  - tests/update_flow.rs (12 тестов на моке с настоящим SPKI-пином)
affects: [45-13, 45-17]
key-files:
  created:
    - crates/link-app/src/update/mod.rs
    - crates/link-app/src/update/verify.rs
    - crates/link-app/src/update/download.rs
    - crates/link-app/src/update/install.rs
    - crates/link-app/src/update/idle.rs
    - crates/link-app/tests/update_flow.rs
  modified:
    - crates/link-app/src/http_client.rs
    - crates/link-app/src/lib.rs
    - crates/link-app/tests/common/mod.rs
key-decisions:
  - "Скачивание только через LinkHttp (тот же клиент и пин); второго HTTP-клиента нет"
  - "Подпись и согласованность проверяются до сети; sha256 считается на лету и перепроверяется по закрытому файлу"
  - "Выход после запуска установщика через AppControl::exit(0), не std::process::exit"
requirements-completed: []
completed: 2026-12-03
---

# Phase 45 Plan 10: Клиентское ядро обновления Link Summary

Link умеет проверить подпись назначенной сборки по вшитому списку ключей, скачать установщик потоком по SPKI-пину с проверкой sha256 и размера, определить простой и тихо запустить NSIS (только Windows).

## Задачи

1. Загрузка, verify, download, а также install и idle (задачи 1 и 2 в одном коммите, так как `update/mod.rs` реэкспортирует все подмодули): bbc3865a.
2. Тесты update_flow и бинарные ответы в общем моке: e75997a5.

## Сверка аргументов установщика

`INSTALLER_ARGS = ["/S", "/UPDATE", "/R", "/ARGS", "--minimized"]` совпадает с итоговыми аргументами из 45-SPIKE.md (подтверждены живьём на Windows). Флаги процесса: CREATE_NO_WINDOW | DETACHED_PROCESS, без ожидания.

## Мутационная проверка

Якоря `if hash != desc.sha256` и `verify_file(&part, ...)` в download.rs встречаются по одному разу. Снятие только онлайн-сравнения оставляет тест (д) зелёным: защита двухслойная, второй слой (verify_file над закрытым файлом) ловит подмену. Снятие обоих слоёв делает (д) красным (panicked на update_flow.rs). Исходник восстановлен, мутации не закоммичены.

## Проверки

cargo fmt, clippy -D warnings --all-targets, cargo test -p link-app --test-threads=1 (все цели зелёные, update_flow 12 тестов), check-privacy: PASS. Слова о каналах в строках и логах модуля отсутствуют.

## Отклонения от плана

- Задачи 1 и 2 закоммичены вместе (взаимная зависимость через mod.rs).
- В `common::Resp` добавлено поле `raw` вместо смены типа `body` (существующие тесты не затронуты); добавлены статусы 204 и 404.
- Чтение тела через `reqwest::Response::chunk()` с idle-таймаутом 30 с и общим лимитом 15 мин на запрос (per-request timeout переопределяет 10 с клиента).

## Не доставлено / отложено

- Windows-ветка `WindowsInstaller` (cfg(windows)) не компилировалась локально, проверит ci-full на windows-latest.
- SHOULD из спайка (показать окно после обновления, если было открыто) отложено: требует сохранения флага перед выходом и чтения при релонче, это относится к оркестрации плана 45-13.
- Оркестрация (когда проверять, когда ставить, привязка BusyGuard/WindowsInstaller к рантайму) не реализована: план 45-13. `UPDATE_PUBLIC_KEYS` пуст до плана 45-08.

## Требования

UPD-01 и UPD-02 остаются Pending: доставлено клиентское ядро, но поведение целиком (оркестрация 45-13, живая UAT 45-17) ещё впереди.

## Known Stubs

Нет.

## Self-Check: PASSED
