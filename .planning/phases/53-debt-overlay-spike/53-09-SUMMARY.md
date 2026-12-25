---
phase: 53-debt-overlay-spike
plan: 09
subsystem: link-ui
tags: [spike, overlay, svelte, vite, window]

requires:
  - phase: 53-debt-overlay-spike
    provides: "План 53-08: окна announce-*, команды link_announce_ready / link_announce_close, обёртки в linkApi.ts"
provides:
  - "Страница announce.html (третий вход Vite link-ui)"
  - "AnnounceApp.svelte: затемнение или сплошной фон, технические значения, кнопка «Закрыть тест»"
affects: [53-12, 61]

tech-stack:
  added: []
  patterns:
    - "Готовность скрытого окна сообщается после двух кадров с запасным таймером 200 мс"

key-files:
  created:
    - link-ui/announce.html
    - link-ui/src/announce/main.ts
    - link-ui/src/announce/AnnounceApp.svelte
  modified:
    - link-ui/vite.config.ts

key-decisions:
  - "link_announce_ready вызывается по requestAnimationFrame, но не позже 200 мс: в скрытом окне кадры могут не выдаваться, и окно тогда не показалось бы никогда"
  - "Enter, пробел и Esc гасятся и на keydown, и на keyup в фазе перехвата"
  - "Затемнение — токен --lk-overlay, кнопка — LkButton из link-design"

requirements-completed: []

completed: 2026-12-25
---

# Phase 53 Plan 09: Страница окна «поверх всех» Summary

**У окна спайка появилась своя страница: затемнение на весь экран, карточка с размером окна, devicePixelRatio, фокусом и временем и кнопка «Закрыть тест».**

## Выполнено

- `announce.html` подключён третьим входом Vite; `theme-init.js` сохранён.
- Режим `?bg=opaque` даёт сплошной фон `--lk-bg`, обычный — `--lk-overlay`.
- Значения обновляются раз в секунду, а также при изменении размера и смене фокуса.
- Enter, пробел и Esc окно не закрывают, автофокуса нет.
- Сетевых вызовов, `{@html}` и продуктового поведения объявлений нет. На странице только технические значения.

## Коммиты

| Задача | Коммит | Описание |
|--------|--------|----------|
| 1 | 6ccfda69 | Страница announce и третий вход Vite |

## Гейты

- `pnpm --dir link-ui lint`, `build`, `svelte-check` — код 0 (на итоговом коде)
- `pnpm --dir ui lint` — код 0; шрифты двух крупных строк поменяны во время этого прогона, поэтому prettier по новым файлам и `_eslint-workspaces.mjs` повторены отдельно — код 0
- `cargo test -p link-app` — код 0
- `check-release-isolation`, `check-link-no-channel-words`, `check-privacy` — код 0
- `link-ui/dist/announce.html` существует

## Deviations from Plan

**1. [Rule 2] Запасной таймер готовности.** План требует вызвать `link_announce_ready` после первого кадра. Окно в этот момент скрыто, а WebView может не выдавать кадры скрытому окну, поэтому добавлен таймер 200 мс; вызов происходит один раз.

**2. [Rule 2] keyup.** Кроме `keydown` гасится `keyup`: пробел на кнопке с фокусом срабатывает при отпускании.

**3.** На странице есть дополнительная строка «Фон» (затемнение или непрозрачный), чтобы режим был виден на скриншоте.

## Проверено дополнительно

Сборка открыта в headless Chrome (1000x700) в обоих режимах: страница отрисовалась, значения заполнены. Это не WebView приложения и не проверка окна.

## Не проверено

- Окно в запущенном Link на Windows и macOS: прозрачность, показ после `ready`, кнопка «Закрыть тест», несколько мониторов. Это чек-лист 53-12.
- То, что Enter, пробел и Esc не закрывают окно, проверено только чтением кода; нажатия не воспроизводились, автотеста нет.
- CI на этот коммит не запускался.

## Self-Check: PASSED

Четыре файла задачи на месте, коммит 6ccfda69 есть в истории.
