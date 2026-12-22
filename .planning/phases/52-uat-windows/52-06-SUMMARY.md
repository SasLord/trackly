---
phase: 52-uat-windows
plan: 06
subsystem: chat-moderation-ui
tags: [svelte, investigation-mode, banner, transport-hooks, gate]
requires: [52-04]
provides:
  - "modApi: типизированные обёртки на все 18 маршрутов chatmod_*"
  - "modeStore: стор режима расследования (unknown/loading/off/on/offAuto/error), сверка с сервером"
  - "транспорт: хук onInvestigationOff (409 INVESTIGATION_OFF мимо onForbidden)"
  - "баннер режима в Layout.svelte"
  - "вкладка «Модерация» в разделе Link с четырьмя подвкладками"
  - "гейт check-chat-moderation (M1-M5) в pnpm lint"
affects: [52-09, 52-12, 52-14, 52-16, 52-19]
key-files:
  created:
    - ui/src/features/link/moderation/modApi.ts
    - ui/src/features/link/moderation/modeStore.svelte.ts
    - ui/src/features/link/moderation/ModerationTab.svelte
    - ui/src/features/link/moderation/InvestigationTab.svelte
    - ui/src/features/link/moderation/DeletedTab.svelte
    - ui/src/features/link/moderation/RoomsTab.svelte
    - ui/src/features/link/moderation/JournalTab.svelte
    - packages/kit/src/components/icons/IconEye.svelte
    - ui/scripts/check-chat-moderation.mjs
  modified:
    - packages/transport/src/client.ts
    - ui/src/main.ts
    - ui/src/features/layout/Layout.svelte
    - ui/src/features/link/LinkPage.svelte
    - ui/scripts/check-transport-hooks.mjs
    - ui/package.json
decisions:
  - "409 INVESTIGATION_OFF обрабатывается в транспорте отдельным хуком onInvestigationOff до ролевых веток, в обеих ветках (HTTP и Tauri); хук срабатывает и на 403 с этим кодом"
  - "Сверку режима запускает Layout только для роли admin: у менеджера chatmod_* отвечает 403 и дал бы лишний тост"
  - "Причина выключения («час без просмотров») определяется по сроку expiresAtUtc с допуском 30 с на расхождение часов; иначе общий текст"
  - "Выход из оболочки (Layout размонтирован) вызывает resetMode(): состояние не переходит к следующему пользователю"
metrics:
  tasks: 3
  completed: 2026-12-22
---

# Phase 52 Plan 06: каркас интерфейса модерации Summary

Администратор в браузере и десктопе включает и выключает режим расследования из вкладки «Модерация», баннер виден на любом экране Trackly (кроме кабинета сотрудника), а отказ 409 «режим выключен» больше не маскируется под «Недостаточно прав».

## Что сделано

- **modApi.ts** - 18 обёрток над `apiCall` (имена сверяются гейтом с `CHATMOD_ROUTES` из Rust), типы повторяют serde-DTO.
- **modeStore.svelte.ts** - состояние только по ответу сервера; сверка: старт, возврат фокуса, `onWsResync`, таймер на `expiresAtUtc`; устаревшие ответы отбрасываются; при on -> off вызываются `registerClear`-хуки и слушатели `onModeOff`, показывается info-тост; ролевой 403 и выход сбрасывают состояние. Тексты сообщений в стор не кэшируются.
- **Транспорт и main.ts** - новый хук `onInvestigationOff`; в `main.ts` ветка стоит раньше `onForbidden` и зовёт `noteServerOff()`.
- **Layout.svelte** - баннер первой строкой сетки (`role="status"`, фокус не забирает, скрыт в печати, раскладка без баннера не меняется); «Выключить» без подтверждения с `loading`.
- **LinkPage / ModerationTab** - «Модерация» последняя вкладка; подвкладки `mod=deleted|rooms|investigation|journal` через `replaceState`, неизвестное значение -> `deleted`; `PageBody scroll="contain"`; кнопка приглашения скрыта.
- **InvestigationTab** - карточка режима (все состояния §5.1), подтверждение включения дословно по §7 с фокусом на «Отмена», без поля причины. Подвкладки «Удалённые», «Комнаты», «Журнал» - пустые рамки без текстов (планы 12, 19).
- **Гейт check-chat-moderation** (M1-M5, 14 мутантов, `--selftest`) подключён в `pnpm lint`; в `check-transport-hooks` добавлен кейс T6 и мутант.

## Verification

- check-chat-moderation (боевой и selftest), check-transport-hooks, check-transport-tauri, check-ws-resync-registry, check-ws-resync, check-chat-shell, check-chat-section, check-chat-ui, check-lint-selftest-wiring, check-gate-coverage, check-link-section, check-page-body, check-tokens, check-contrast, check-print-isolation, check-modal-isolation, check-focus-outline, check-workspace-boundaries, check-privacy - зелёные.
- `svelte-check` 0 ошибок; eslint и `prettier --check` по изменённым файлам чистые. Полный `pnpm lint` не запускался (его гоняет оркестратор).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Хук в транспорте**
- **Found during:** Task 1
- **Issue:** `apiCall` вызывал хуки только для 401/403; ветку 409 в `main.ts` «в обход onForbidden» не к чему было привязать.
- **Fix:** добавлен `onInvestigationOff` в `ApiHooks` (`packages/transport/src/client.ts`, файла нет в `files_modified`); `INVESTIGATION_OFF` разбирается первым в HTTP- и Tauri-ветке и сразу бросает ошибку. Гейт check-transport-hooks получил кейс T6.
- **Commit:** 5a1eba83

**2. [Rule 1 - Bug] check-chat-shell [L6]**
- **Found during:** Task 2 (прогон смежных гейтов)
- **Issue:** моя вставка `resetOnForbidden` в `onForbidden` встала раньше `if (isBackgroundChatCall(name)) return;`; гейт check-chat-shell покраснел.
- **Fix:** вставка перенесена после проверки фонового вызова. Красным был только коммит 5a1eba83, исправлено в 5171767c.
- **Commit:** 5171767c

**3. [Rule 2 - Missing critical] Только администратор сверяет режим**
- Менеджер получал бы 403 на `chatmod_mode_get` и тост «нет прав» на каждом экране; сверка запускается только при `role === 'admin'`, при выходе вызывается `resetMode()`.

## Checkpoints

Чекпоинтов в плане нет.

## Known Stubs

- `DeletedTab.svelte`, `RoomsTab.svelte`, `JournalTab.svelte` - пустые рамки по плану (наполняют планы 12 и 19).
- `InvestigationTab.svelte`, состояние on: пустая область `data-mod-sub="investigation-list"` под список бесед (план 14); id `mod-conversations-search` для фокуса после включения появится там же.

## Not verified live

Внешний вид баннера и раскладка (высоты сайдбара и `.content`, узкие экраны, тёмная тема), автовыключение по сроку и поведение в десктопе в приложении не наблюдались: проверены гейтами, `svelte-check` и контрастом. Живая проверка - остановка D-20 и план 36.

## Threat Flags

Нет новых поверхностей. Модель угроз плана закрыта: T-52-06-01 (стор не хранит права, гейт M1), T-52-06-02 (`registerClear`/`onModeOff`; наполняется в планах 16, 39), T-52-06-03 (гейт M2), T-52-06-04 (гейт M3, id беседы в адрес не попадает).

## Self-Check: PASSED

- Файлы созданы: modApi.ts, modeStore.svelte.ts, ModerationTab.svelte, InvestigationTab.svelte, DeletedTab/RoomsTab/JournalTab.svelte, IconEye.svelte, check-chat-moderation.mjs.
- Коммиты: 5a1eba83, 5171767c, 527be73f.
