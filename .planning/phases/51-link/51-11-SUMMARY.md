---
phase: 51-link
plan: 11
subsystem: link-tray
tags: [tray, badge, unread-dot, tooltip, commands]
requires: [51-09]
provides:
  - badge_icons::render / render_template / overlay_dot
  - tray::TrayLook, tray::set_look, IconKind::Dot
  - link_set_unread, link_set_look (+ setUnread/setLook в linkApi.ts)
affects: [51-12 (overlay-точка панели задач), 51-link клиент (вызов setUnread/setLook)]
tech-stack:
  patterns: [процедурная растеризация с подвыборкой 4x4, общий Mutex-статик оформления трея]
key-files:
  created:
    - crates/link-app/src/badge_icons.rs
    - crates/link-app/icons/masks/README.md
  modified:
    - crates/link-app/src/tray.rs
    - crates/link-app/src/commands.rs
    - crates/link-app/src/lib.rs
    - crates/link-app/src/main.rs
    - crates/link-app/tests/fixtures/link_commands.json
    - link-ui/src/lib/linkApi.ts
decisions:
  - "Маски PNG не коммитятся: три формы рисуются процедурно по геометрии LinkMark.svelte (запасной путь из плана); masks/README.md описывает выбор"
  - "Цвет знака - brand-on-dark направления, точка - tray-dot направления; знак и точка разделены вырезом 1 px"
  - "TrayLook - статик с Mutex в tray.rs; runtime.rs не менялся (update_tray читает look внутри)"
  - "set_look перерисовывает только при реальном изменении (T-51-11-02)"
metrics:
  tasks: 3
  completed: 2026-12-17
---

# Phase 51 Plan 11: трей Link - точка непрочитанного и значок по оформлению Summary

Трей показывает точку 6/16 px с вырезом 1 px без числа, подсказку «N беседа/беседы/бесед с непрочитанным» и перерисовывается сразу при смене направления и значка.

## Выполнено

- Task 1 (78212d11): `badge_icons.rs` - `render`, `render_template` (macOS, серый = альфа 40%), `overlay_dot`; 10 тестов на пиксели.
- Task 2 (2d9e4d67): `IconKind::Dot`, `TrayLook`, `set_look`, `tooltip_for(state, unread) -> String`, склонение (1, 2, 5, 11, 21, 22, 25, 111 в тесте); серые состояния игнорируют число; запасной ассет, если рендер дал пустой растр.
- Task 3 (9cdc7241): `link_set_unread` (потолок 9999) и `link_set_look` (белый список direction/icon через `normalize_prefs`), только окно main; контракт, фикстура, обёртки в linkApi.ts.

## Deviations from Plan

None по правилам 1-3. Выбран запасной путь Task 1 (процедурная геометрия без масок); новых зависимостей нет. Ошибка команд при чужом окне - `CmdErrorCode::Internal` (отдельного кода Forbidden у LinkCmdError нет, добавлять enum не стали).

## Проверки

- `cargo test -p link-app --lib badge_icons` 10/10; `--lib tray` 14/14 (в т.ч. оконные); `--lib commands` 3/3; `--test commands_contract` 10/10.
- `cargo clippy -p link-app --all-targets -- -D warnings`, `cargo fmt --all -- --check` зелёные.
- `pnpm --dir link-ui lint` зелёный, `svelte-check` 0 ошибок.

## Не проверено

Живой вид значка в трее Windows/macOS/Linux - план 22. Вызов setUnread/setLook из UI Link пока не подключён (клиент чата - следующие планы).

## Known Stubs

Нет.

## Self-Check: PASSED

Файлы и коммиты 78212d11, 2d9e4d67, 9cdc7241 существуют.
