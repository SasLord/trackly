---
phase: 45-link
plan: 13
subsystem: link-client-update
tags: [update, orchestration, ws, gate, idle]
requires: [45-09, 45-10]
provides:
  - link_app::update::checker (UpdateChecker, UpdateSource, Jitter, spawn_if_supported)
  - WsFrame::UpdateHint и EventSink::update_hint
  - scripts/check-link-no-channel-words.mjs (гейт UPD-05 в ci-fast)
affects: [45-17]
key-files:
  created:
    - crates/link-app/src/update/checker.rs
    - crates/link-app/tests/update_checker.rs
    - scripts/check-link-no-channel-words.mjs
  modified:
    - crates/link-app/src/ws_client.rs
    - crates/link-app/src/connection.rs
    - crates/link-app/src/runtime.rs
    - crates/link-app/src/update/mod.rs
    - crates/link-app/tests/pin_tls.rs
    - crates/link-app/tests/connection_loop.rs
    - .github/workflows/ci-fast.yml
key-decisions:
  - "Случайность без новых зависимостей: uuid v4; задача отменяется через JoinHandle::abort (CancellationToken не нужен)"
  - "update_hint идёт отдельным кадром и методом приёмника, мимо bridge_event (в webview не попадает, D-07)"
  - "Пауза после ошибки = Backoff (1..30) x 60 с, то есть 1..30 минут"
requirements-completed: []
completed: 2026-12-03
---

# Phase 45 Plan 13: Оркестрация автообновления Link Summary

Link на Windows проверяет обновления по трём триггерам (старт, WS-сигнал update_hint, опрос раз в ~4 часа со сдвигом), скачивает сборку по пину и ставит её только в простое, ничего не показывая сотруднику; слова о каналах в клиенте держит гейт ci-fast.

## Задачи

1. Кадр update_hint в WS-клиенте и приёмнике: f48215a2.
2. UpdateChecker и подключение к рантайму: dda06436.
3. Гейт check-link-no-channel-words и ci-fast: 162c41df.

## Что сделано

- WsFrame::UpdateHint разбирается в parse_text рядом с resync_required; EventSink::update_hint имеет тело по умолчанию (старые фейки не менялись, кроме счётчика в connection_loop). Путь доставки: WS -> connection.rs -> TauriSink::update_hint -> Notify. В webview ничего не эмитится (bridge_event не вызывается). Тесты: разбор на настоящем WS (pin_tls) и доставка приёмнику без bridge_event (connection_loop).
- UpdateChecker: старт через 30-120 с, hint через 0-10 мин (подряд идущие схлопываются Notify), опрос 4 ч + 0-30 мин, проверка простоя каждые 30 с. Версия назначенной сборки не равна установленной (в том числе старше) -> скачать. Ошибки: Backoff x 60 с; 401 или LINK_DEVICE_BANNED останавливают задачу. Скачанный ранее установщик переиспользуется download_installer (это и есть «при следующем запуске ставится при первом простое»).
- Runtime: TauriSink хранит Notify, Runtime хранит BusyGuard и задачу проверки; start_session перезапускает задачу на новом LinkHttp (работает на реквизитах устройства, без входа и без WS); reset_enrollment её останавливает. На не-Windows spawn_if_supported возвращает None.
- Гейт: сканирует литералы Rust (с учётом комментариев, raw-строк, символьных литералов) и весь link-ui/src; selftest 7 мутантов с проверкой единственности якоря и допустимые конструкции (комментарии, mpsc::channel). В реальном дереве нарушений нет, ALLOW пуст.

## Проверки

- cargo test -p link-app --test-threads=1: все цели зелёные; update_checker 10 тестов (старт, hint с схлопыванием, опрос, та же и старшая версия, ожидание простоя ровно один раз, видимое окно/действие сотрудника/BusyGuard, повтор после ошибки загрузки, запрет и 401, отсутствие выхода без установки, None вне Windows).
- cargo fmt, clippy -D warnings --all-targets: чисто; process::exit в update/*.rs: 0; check-privacy: PASS.
- Мутация: `if is_idle(...)` (якорь один раз) заменён на `if true` -> install_waits_for_idle_exactly_once красный; исходник восстановлен.
- Гейт: временный link-ui/src/*.svelte с «Тестовый канал» и Rust-литерал "beta" -> красный (exit 1); файлы удалены, не закоммичены.
- link-ui не трогался (lint/svelte-check/build не нужны).

## Отклонения от плана

- CancellationToken не использован: tokio-util не зависимость link-app, задача отменяется JoinHandle::abort (при отмене остаётся .part, его чистит clean_dir при следующей загрузке).
- Дескриптор рядом со скачанным .exe не сохраняется: при старте всегда делается check, а файл переиспользуется без сети (вариант, разрешённый планом).
- Retry-After при 503 не уважается: HttpError его не отдаёт, действует общий Backoff (1..30 мин).

## Не доставлено / отложено

- SHOULD «показать окно после обновления, если оно было открыто» ОТЛОЖЕНО намеренно. Причина: по D-06 установка начинается только когда окно скрыто или свёрнуто, поэтому в момент установки «окно было открыто» никогда не бывает истиной, флаг всегда был бы false. Реализовать значило бы менять само условие простоя или считать свёрнутое окно открытым, чего пользователь, судя по спайку, не просит. Нужен продуктовый ответ перед реализацией.
- Windows-ветка HttpUpdateSource::installer (cfg(windows)) и spawn на Windows не компилировались локально: проверит ci-full на windows-latest и UAT 45-17.
- UPDATE_PUBLIC_KEYS пуст до 45-08: verify будет падать, пока ключи не вставлены; задача лишь ретраится с backoff.

## Требования

UPD-01 и UPD-05 остаются Pending: оркестрация и гейт доставлены, но живая проверка на Windows (план 45-17) впереди.

## Known Stubs

Нет.

## Self-Check: PASSED

Файлы и коммиты f48215a2, dda06436, 162c41df на месте.
