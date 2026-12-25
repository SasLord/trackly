---
phase: 53-debt-overlay-spike
plan: 08
subsystem: link-app
tags: [spike, overlay, tauri, window, capabilities]

requires:
  - phase: 53-debt-overlay-spike
    provides: "План 53-07 (порядок волн; кодовой зависимости нет)"
provides:
  - "Модуль link_app::overlay: флаг TRACKLY_LINK_SPIKE_OVERLAY=1, пункты трея, окна announce-N на каждый монитор"
  - "Команды link_announce_ready / link_announce_close только для окон announce-*"
  - "capabilities/announce.json (core:default)"
  - "Обёртки announceReady / announceClose в link-ui/src/lib/linkApi.ts"
affects: [53-09, 53-12]

tech-stack:
  added: []
  patterns:
    - "Окна спайка уничтожаются только через destroy; CloseRequested для них отменяется до политики главного окна"
    - "Счётчики просьб и набора окон раздельны: новый пункт меню не отменяет автозакрытие уже показанных окон"

key-files:
  created:
    - crates/link-app/src/overlay.rs
    - crates/link-app/capabilities/announce.json
  modified:
    - crates/link-app/src/lib.rs
    - crates/link-app/src/main.rs
    - crates/link-app/src/tray.rs
    - crates/link-app/src/commands.rs
    - crates/link-app/tests/fixtures/link_commands.json
    - crates/link-app/tests/state_contract.rs
    - link-ui/src/lib/linkApi.ts

key-decisions:
  - "Режим «непрозрачный фон» передаётся в query: announce.html?bg=opaque; на Windows и macOS такое окно создаётся без transparent"
  - "accept_first_mouse(true), как у окна уведомления: кнопка на macOS должна срабатывать с первого щелчка"
  - "Повторный показ сначала уничтожает прежний набор окон и ждёт освобождения меток (до 2 с)"

requirements-completed: []

completed: 2026-12-25
---

# Phase 53 Plan 08: Каркас окна «поверх всех» Summary

**В Link добавлен спайк окна на весь экран за переменной `TRACKLY_LINK_SPIKE_OVERLAY=1`: четыре пункта трея, по окну на монитор, две собственные команды и автозакрытие через 60 секунд.**

## Выполнено

- Флаг включён только значением ровно «1», читается из окружения процесса один раз. Без него пунктов теста в меню нет, обе команды отклоняются.
- Окно `announce-*` может вызвать только `link_announce_ready` и `link_announce_close`; `main` и `notify` их вызвать не могут.
- Окна: без рамки, поверх всех, вне панели задач, без запроса фокуса, по физическому прямоугольнику монитора целиком (два прохода позиции и размера). Показ только после `link_announce_ready`.
- Аварийные выходы: автозакрытие 60 с после показа, пункт «Тест: убрать окно» (отменяет и отложенный показ), выход из приложения.
- `window-state` не отслеживает `announce-*`; закрытие крестиком отменяется и не доходит до прятания в трей.

## Коммиты

| Задача | Коммит | Описание |
|--------|--------|----------|
| 1 | 09624e45 | Флаг, пункты меню, права команд |
| 2 | d51e5b71 | Жизненный цикл окон и изоляция от главного окна |
| исправление | 94af385c | Обёртки в linkApi.ts |

## Гейты (на итоговом дереве)

- `cargo test -p link-app` — зелёный
- `cargo clippy -p link-app --all-targets -- -D warnings`, `cargo fmt --all -- --check` — зелёные
- `pnpm --dir link-ui lint`, `build`, `svelte-check` — зелёные
- `pnpm lint` в `ui/` — зелёный
- `check-release-isolation`, `check-link-no-channel-words`, `check-privacy` — зелёные

## Deviations from Plan

**1. [Rule 3] Команды и их регистрация перенесены в задачу 1.** Контрактный тест требует равенства фикстуры и `generate_handler!`, поэтому функции окон в коммите задачи 1 были пустыми и заполнены в задаче 2.

**2. [Rule 3] `tests/state_contract.rs`:** число команд в фикстуре 25 → 27 (файла нет в `files_modified`).

**3. [Rule 1] Обёртки в `linkApi.ts`.** `pnpm --dir link-ui lint` (гейт S3) был красным на коммитах 09624e45 и d51e5b71: я прогнал его только после второй задачи и закоммитил её, не проверив код выхода. Исправлено отдельным коммитом; на двух промежуточных коммитах этот гейт красный.

**4. TDD:** отдельных красных коммитов нет, тесты и реализация в одном коммите на задачу. Проверка порядка веток в `main.rs` содержит мутацию-перестановку, которая её краснит.

## Не проверено

- Поведение живых окон на Windows и macOS не запускалось: перекрытие панели задач и строки меню, прозрачность, несколько мониторов с разным DPI, перехват фокуса при `show()`. Это чек-лист 53-12.
- `announce.html` появится в плане 53-09. До этого окно не получит `ready` и останется скрытым.
- На Linux `transparent` не включается; поведение `set_size` у нерастягиваемого окна там не проверялось.
- CI (Linux, Windows) на эти коммиты не запускался.

## Для плана 53-09

- Команды: `announceReady()` и `announceClose()` из `link-ui/src/lib/linkApi.ts`.
- Непрозрачный режим: `location.search` содержит `bg=opaque`.

## Self-Check: PASSED

Файлы `overlay.rs` и `announce.json` на месте, коммиты 09624e45 и d51e5b71 есть в истории.
