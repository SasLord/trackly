---
phase: 50-message-operations
plan: 19
subsystem: testing
tags: [uat, gates, chat, tiptap, svelte, webview2]

requires:
  - phase: 50-message-operations
    provides: планы 50-01…50-18 (сервер и клиент MOP-01…MOP-08)
provides:
  - рубеж фазы: все гейты зелёные, сплошной прогон 4070/0/8
  - живая проверка 12/12 принята пользователем на Windows (сборка 1.5.0-phase50 из 4cdf48f8)
  - исправления по UAT G-1, G-3, G-4 с гейтами-регрессиями
  - 50-VALIDATION.md закрыт (nyquist_compliant: true)
affects: [51-link-chat, chat-ui]

tech-stack:
  added: []
  patterns:
    - "Переключение режима TipTap-редактора: onUpdate прежнего режима игнорируется, пока эффект не загрузил документ нового (editing !== wasEditing)"
    - "Перенос узла в .lk-root — только общим portal.mountInIsland с destroy"
    - "Панели «по наведению» держатся :focus-visible, не :focus-within (WebView2 оставляет фокус после щелчка мышью)"

key-files:
  created:
    - .planning/phases/50-message-operations/50-HUMAN-UAT.md
  modified:
    - packages/chat/src/components/Composer.svelte
    - packages/chat/src/components/MessageGroup.svelte
    - packages/link-design/src/LkModal.svelte
    - ui/scripts/check-chat-edit.mjs
    - ui/scripts/check-chat-reactions.mjs
    - .planning/phases/50-message-operations/50-VALIDATION.md

key-decisions:
  - "G-2 («пересылка без вложений») — не дефект: переслано соседнее сообщение без файлов, визуально слитое в одну группу; пересылка сообщения с файлами проверена на стенде"
  - "Стенд засеян в dev-БД настоящими методами сервисов (одноразовый #[ignore]-тест, не закоммичен); D-31 в «Проверке» — имитация бэкфилла, настоящий бэкфилл — в прежних беседах dev-БД"

patterns-established:
  - "Живая проверка чата без десктопа: одноразовый HTTP-стенд на копии dev-БД + встроенный браузер (Chromium ≈ WebView2)"

requirements-completed: [MOP-01, MOP-02, MOP-03, MOP-04, MOP-05, MOP-06, MOP-07, MOP-08]

duration: ~2 дня (гейты, стенд, 3 раунда UAT)
completed: 2026-12-16
---

# Phase 50 Plan 19: рубеж фазы и живая проверка — Summary

**Все гейты зелёные, живая проверка 12/12 принята на Windows после трёх раундов; найденные дефекты правки, модалки удаления и залипающей панели реакций исправлены и закреплены гейтами.**

## Performance

- **Started:** 2026-12-15
- **Completed:** 2026-12-16
- **Tasks:** 3/3 (задача 2 — живая проверка пользователем, 3 раунда)

## Accomplishments

- Задача 1: `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `pnpm --dir ui lint` (119 гейтов), `svelte-check` (0 ошибок), сплошной `cargo test --workspace --no-fail-fast -- --test-threads=1` — 4070 passed / 0 failed / 8 ignored, 13 `check-chat-*` под Node v20.11.0 (26 прогонов), `pnpm --dir ui build`, приватность — PASS.
- Задача 2: стенд с вымышленными пользователями и беседами; живая проверка 12 пунктов (десктоп/LAN + Windows-сборка 1.5.0-phase50). Отклонения макета D-13 («☺+») и D-18 (чекбоксы «Переслать») приняты.
- Задача 3: 50-VALIDATION.md закрыт фактическими статусами, Approval заполнен.

## Найдено на живой проверке и исправлено

- **G-1** (п. 3): при правке поле пустое, после сохранения текст оставался в поле — TipTap присылал `onUpdate` с документом прежнего режима до загрузки документа правки. Исправлено охраной перехода в `Composer.onDoc`; гейт `check-chat-edit` E8 + мутант. Коммит 0c5fab73.
- **G-3** (п. 5): после подтверждения удаления спиннер крутился, окно не закрывалось — `LkModal` выносил подложку своей копией действия без `destroy`, владелец уничтожался при перестройке группы. Исправлено переходом на общий `portal.mountInIsland`; гейт E9 + мутант. Коммит 0c5fab73.
- **G-4** (п. 1, только Windows): панель «☺+ / Ответить» залипала после выбора реакции — показывалась по `:focus-within`, облачко возвращает фокус на кнопку, WebView2 его держит. Исправлено на `:focus-visible`; гейт `check-chat-reactions` R8 + два мутанта. Коммит bc5d3785.
- **G-2** (п. 8): не дефект — разбор в 50-HUMAN-UAT.md.

## Deviations from Plan

- Подготовку стенда выполнил оркестратор, а не исполнитель: системный «Администратор» десктопа в чате не участвует (фаза 47), поэтому Иванов заведён обычным пользователем.
- Исправления G-1/G-3/G-4 внесены в рамках задачи 2 (между раундами UAT), без отдельных gap-планов: дефекты локальные, проверены на стенде и сборкой.

## Issues Encountered

- Временная копия исходной dev-БД (до засева) пропала при очистке scratchpad; данные не потеряны — стенд засевался поверх полной копии, прежние беседы в текущей dev-БД.
- Попутно (не фаза 50): в архивной комнате, покинутой самостоятельно, полоса пишет «Вас исключили из комнаты».

## Next Phase Readiness

Фаза 50 готова к верификации и закрытию; чат Link — Фаза 51.

---
*Phase: 50-message-operations*
*Completed: 2026-12-16*
