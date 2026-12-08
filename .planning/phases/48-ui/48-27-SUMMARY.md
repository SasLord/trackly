---
phase: 48-ui
plan: 27
requirements: [LNK-13]
key-files:
  modified:
    - crates/link-app/src/main.rs
    - crates/link-app/src/tray.rs
    - crates/link-app/src/runtime.rs
---

# Фаза 48 План 27: Rust-сторона «О программе» — Summary

Поле `computer` в `link_info` и пункт «О программе» в меню трея с событием `link-open-about` для webview.

## Что сделано

- `main.rs`: `LinkInfo.computer`; `build_link_info(.., computer: Option<String>)` (None -> пустая строка); команда берёт `COMPUTERNAME`, иначе `HOSTNAME`. Тесты обновлены (имя есть и нет). Список команд и `link_commands.json` не менялись.
- `tray.rs`: `MenuItemModel::About`, `ID_ABOUT`, `TrayHandlers.on_about`, пункт «О программе» между блоком статуса и блоком выхода. Порядок: Открыть · — · статус · — · О программе · — · [Выйти · —] · Закрыть. Обновлён `connected_menu_matches_ui_spec`, добавлен тест порядка для всех четырёх состояний.
- `runtime.rs`: `on_about` = `show_and_focus` + `app.emit("link-open-about", ())`. capabilities не менялись.

## Отклонения

Нет.

## Проверки

Тесты `info_*`, `tray::*`, `commands_contract` (9) зелёные, clippy -D warnings, fmt --check, check-privacy. Поведение пункта в трее Windows и приём события в webview: UNVERIFIED (План 33).

## Для следующих планов

- План 28 слушает Tauri-событие `link-open-about` (без полезной нагрузки) и читает `link_info.computer`.

## Self-Check: PASSED
