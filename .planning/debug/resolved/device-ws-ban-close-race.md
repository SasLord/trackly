---
status: resolved
trigger: "Нестабильный тест фазы 45.1: link_device_ws_ban_closes_with_revoked_code — при запрете устройства сервер рвёт WS без Close-кадра вместо Close 4401"
created: 2026-12-05
updated: 2026-12-05
---

# Debug: гонка Close-кадра при запрете устройства (link_device_ws)

## Symptoms

- **Expected:** при запрете устройства (ban/revoke) сервер отправляет клиенту WS Close-кадр с кодом 4401 и только потом закрывает соединение.
- **Actual:** примерно в половине прогонов клиент получает `Err(Protocol(ResetWithoutClosingHandshake))`: TCP разорван без Close-кадра.
- **Error:** `ждали Close-кадр, получили Ok(Some(Err(Protocol(ResetWithoutClosingHandshake))))` — panic в `close_code` (crates/trackly-app/tests/link_device_ws.rs:127).
- **Timeline:** появилось с планом 45.1-09 (коммиты e35abb25, 59ac4a96: публичный маршрут GET /api/v1/link_device_ws и его цикл связи). Исполнитель плана видел 11/11 зелёных — нестабильность не заметил.
- **Reproduction:** `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test -p trackly-app --test app_server link_device_ws -- --test-threads=1` — 3 из 6 прогонов красные (только этот тест). В сплошном прогоне workspace тоже красный.
- **Hypothesis seed (не подтверждена):** разрыв соединения из хаба (revoke_device / drop отправителя в link_hub) опережает отправку Close 4401 в серверном цикле; либо Close отправляется, но сокет закрывается без flush.

## Constraints

- Чинить сервер, а НЕ ослаблять тест (тест проверяет реальный контракт: клиент Link трактует 4401 как бан с паузой 60 с — см. план 45.1-08, `revoked_close_is_treated_as_ban`).
- Подтвердить исправление серией ≥20 подряд прогонов указанной команды; плюс cookie-WS (`ws`-тесты app_server) не должны сломаться, если меняется общий код.
- Один cargo test за раз; не уводить cargo в фон. При exit 69 линковки — префикс `DEVELOPER_DIR=/Library/Developer/CommandLineTools`.
- Репозиторий публичный: никаких реальных данных.

## Current Focus

- hypothesis: при запрете `LinkHub::cancel_where` отменяет токен И сразу удаляет запись хаба (`retain`), дропая `UnboundedSender`. В цикле `device_ws_loop` одновременно готовы две ветки `tokio::select!` — `revoked.cancelled()` и `hub_signals.recv() => None`; select без `biased` выбирает случайно, и ветка `None => break` выходит без Close-кадра (~50%).
- reasoning_checkpoint:
  - hypothesis: "ветка `None => break` в link_device_ws.rs выигрывает случайный выбор select! после отмены токена и рвёт сокет без Close 4401"
  - confirming_evidence: ["cancel_where: token.cancel() затем g.retain(!cancelled) — отправитель дропается в том же вызове", "select! без biased — случайный порядок, совпадает с частотой ~50%", "cookie-WS (ws.rs:317) на None не выходит, а гасит ветку (link_signals = None) — там гонки нет"]
  - falsification_test: "после правки (гасить ветку сигналов при None вместо break) тест остаётся нестабильным в серии ≥20 прогонов"
  - fix_rationale: "закрытие канала сигналов перестаёт быть причиной выхода; выход по отмене идёт только через ветку revoked, которая шлёт Close 4401"
  - blind_spots: "закрытие канала без отмены токена теоретически невозможно (запись удаляется только при отменённом токене или в prune по is_live); если случится — цикл продолжит жить до idle/ping/клиента, как в ws.rs"
- next_action: исправление закоммичено; ожидается подтверждение пользователя

## Evidence

- timestamp: 2026-12-05
  checked: crates/trackly-app/src/server/link_hub.rs cancel_where
  found: token.cancel() и затем retain удаляет Entry с UnboundedSender — канал сигналов закрывается в тот же момент
  implication: в цикле устройства готовы сразу revoked.cancelled() и recv()=None
- timestamp: 2026-12-05
  checked: crates/trackly-app/src/http/link_device_ws.rs select!
  found: нет `biased;`; ветка `None => break` выходит без отправки Close
  implication: ~50% прогонов — ResetWithoutClosingHandshake
- timestamp: 2026-12-05
  checked: crates/trackly-app/src/http/ws.rs:299-317
  found: cookie-WS при None делает `link_signals = None` (ветка гаснет), не break
  implication: правильный шаблон уже есть; общий код менять не нужно
- timestamp: 2026-12-05
  checked: серия прогонов `link_device_ws` после правки + контроль с возвращённым `None => break`
  found: с правкой 22/22 зелёных; без правки 3/8 красных
  implication: гипотеза подтверждена, тест не вакуумный

## Eliminated

## Resolution

- root_cause: LinkHub::cancel_where отменяет токен и в том же вызове удаляет запись хаба, дропая отправителя сигналов. В device_ws_loop select! (без biased) одновременно видит revoked.cancelled() и hub_signals.recv()=None; при выборе второй ветки `None => break` цикл выходил без Close 4401 → у клиента ResetWithoutClosingHandshake.
- fix: ветка сигналов охраняется флагом `if signals_open`; на None флаг гасится вместо break (шаблон cookie-WS из ws.rs). Выход при запрете идёт только через ветку revoked с Close 4401.
- verification: link_device_ws 22/22 подряд зелёные (до правки 3/8 красных); cookie-WS `ws` 38/38; clippy -D warnings (trackly-app, all-targets) и fmt --check чисто.
- files_changed: [crates/trackly-app/src/http/link_device_ws.rs]
