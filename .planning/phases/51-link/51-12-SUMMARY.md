---
phase: 51-link
plan: 12
subsystem: link-app
tags: [taskbar, overlay, window-icon, ws-watchdog]
requires: ["51-11"]
provides: [taskbar_button_visible, overlay_wanted, set_taskbar_presence, clock_gap]
affects: [crates/link-app]
key-files:
  modified:
    - crates/link-app/src/window_policy.rs
    - crates/link-app/src/main.rs
    - crates/link-app/src/runtime.rs
    - crates/link-app/src/tray.rs
    - crates/link-app/src/ws_client.rs
decisions:
  - "D-29: кнопка панели задач есть, пока окно открыто; единственная точка set_skip_taskbar — set_taskbar_presence"
metrics:
  completed: 2026-12-17
---

# Phase 51 Plan 12: кнопка панели задач, overlay, clock_gap

Кнопка панели задач по D-29 (чистая `taskbar_button_visible`), цветная overlay-точка D-24 с повторным наложением после пересоздания кнопки, значок окна по выбранной форме и направлению (LNK-12), сторож `clock_gap` в `next_frame` для быстрого переподключения после сна (LNK-09, A6).

## Задачи

1. Политика кнопки: `taskbar_button_visible`/`skip_taskbar(tray, open)`, `set_taskbar_presence`; применена в setup, `apply_close_policy`, `show_and_focus`, `toggle_main_window`. Коммит 6174d248.
2. Overlay и значок окна: `overlay_wanted` с таблицей, `tray::apply_overlay` (вызов `set_overlay_icon` под `cfg(windows)`), `set_icon` в `apply_look`. Коммит 6174d248.
3. `clock_gap` + `CLOCK_GAP_THRESHOLD` (30 с), проверка каждые 5 с в `next_frame` возвращает `Dead`. Коммит b63ce574.

## Отклонения

Задачи 1 и 2 сделаны одним коммитом (код связан через `set_taskbar_presence` -> `apply_overlay`). Дополнительно: `update_tray` без трея всё равно обновляет overlay (кнопка есть всегда).

## Известные ограничения

- Описание «Есть непрочитанное» для экранного диктора на overlay tauri не принимает; вариант через ITaskbarList3 без новой зависимости не реализован.
- Автоматического теста сна с управляемыми часами нет: решение покрыто чистой функцией `clock_gap`. Живая проверка D-29, overlay и сна — в плане 22.

## Проверки

`cargo test -p link-app --lib window_policy|tray|ws_client`, `--test connection_loop` (29), fmt, clippy -D warnings зелёные.

## Self-Check: PASSED
