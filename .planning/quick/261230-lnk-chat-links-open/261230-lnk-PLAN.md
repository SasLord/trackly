---
phase: quick-261230-lnk
plan: 01
type: execute
autonomous: true
---

# 261230-lnk: ссылки из чата не открывались в Link

Замечание пользователя 2026-12-30: в Link ссылка в чате видна, но щелчок ничего не делает; в браузере открывается.

## Причина

Webview (wry) без обработчика новых окон молча гасит `target=_blank` и `window.open`. В хосте чата
Link не был задан `openExternal`, хотя `packages/chat` его поддерживает, и плагина shell в Link нет.
В `link-v0.0.22` код и версия wry те же, то есть ошибка старше фазы 56.

Та же причина в десктопном Trackly: кнопка «Открыть» окна подтверждения звала `window.open`;
`mailto:` не проходит проверку `plugins.shell.open` (так задумано, тест `tauri_shell_scope`).

## Задачи

1. **Link**: команда `link_open_url` (только http/https с хостом и mailto, без журнала и адреса в
   ошибке), `openExternal` в хосте чата, тост при неудаче.
2. **Общий чат**: `openWebHref` в `linkOpen.ts` вместо `window.open` - щелчок по временной ссылке,
   который в Trackly перехватывает plugin-shell, а в браузере открывает вкладку.
3. **Trackly**: `mailto:` в программе не включён - его запрещает тест `tauri_shell_scope` (решение за пользователем).
4. Проверки, которые краснеют без правки: `check-chat-linkify-editor` [L9], `check-link-state` [S8],
   `open_url_accepts_only_web_and_mail`.
