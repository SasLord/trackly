---
quick: 261230-lnk
status: complete
completed: 2026-12-30
---

# 261230-lnk: итог

Ссылки http/https/mailto из чата Link открываются внешним приложением (`link_open_url`,
`ChatHost.openExternal`); «Открыть» в окне подтверждения работает и в десктопном Trackly
(`openWebHref` вместо `window.open`).

Проверено: Rust - 51 набор, единственный красный (`tauri_shell_scope` из-за `mailto:` в Trackly) вызван
правкой настройки, правка отменена, набор `app_gates` повторён: 424 прошли. `lint:pool` - 300 шагов,
красный eslint (имя типа) исправлен и повторён. Сборки, `svelte-check`, `link-ui lint` зелёные.
В Chromium: кнопка при открытом модальном окне даёт одну вкладку; со скриптом plugin-shell - один
вызов `plugin:shell|open` и ни одной вкладки.

Не проверено: живой запуск на Windows (`261230-lnk-HUMAN-UAT.md`).

Открыто: `mailto:` в программе Trackly запрещён тестом фазы 41.5, щелчок по почте там ничего не делает.
