---
phase: 49-rich-editor
plan: 18
subsystem: chat-ui
tags: [chat, feed, scroll, gap-closure, G-4]
requires: []
provides: [shouldStickOnMediaLoad, слушатели load/error в Feed.svelte]
affects: [packages/chat/src/policies/scroll.ts, packages/chat/src/components/Feed.svelte, ui/scripts/check-chat-feed.mjs]
key-files:
  modified:
    - packages/chat/src/policies/scroll.ts
    - packages/chat/src/components/Feed.svelte
    - ui/scripts/check-chat-feed.mjs
requirements: [RTE-04, RTE-08]
metrics:
  completed: 2026-12-11
---

# Фаза 49 План 18: лента у низа после загрузки картинки (G-4) Summary

Лента, прижатая к низу, теперь остаётся прижатой, когда картинка догрузилась после автоскролла. Решение вынесено в чистую политику `shouldStickOnMediaLoad`, проводка закреплена гейтом.

## Что сделано

- **scroll.ts:** `shouldStickOnMediaLoad({positioned, nearBottom, hasNewer, paging})` возвращает истину, только если позиция задана, лента у низа, хвост беседы в окне и нет подгрузки страницы.
- **Feed.svelte:** в `onMount` один обработчик `onMediaSettled` на контейнере ленты для `load` и `error` в фазе перехвата (`true`). События не всплывают, поэтому слушатель на контейнере без перехвата не сработал бы. `MessageMedia.svelte` не менялся. Слушатели снимаются в функции очистки.
- **check-chat-feed.mjs:** кейс [S4] (полная таблица истинности, 16 комбинаций, на настоящем коде), текстовый гейт [S5] (импорт, вызов, парные add/removeEventListener с перехватом для load и error), 5 новых мутантов (nearBottom, hasNewer, paging, нет вызова в Feed, слушатель без перехвата). Все обнаружены, всего 19 мутантов.

Ограничение: [S5] проверяет проводку, а не живую прокрутку. Живую проверку даёт UAT-план 49-23.

## Задачи и коммиты

| Задача | Коммит |
|--------|--------|
| 1: политика shouldStickOnMediaLoad | 73d18bf5 |
| 2: слушатели в Feed.svelte, кейс S4 и гейт S5 | ca327239 |

BASE задачи 2 (HEAD до правок): 0e16bf659919dd6d381431bb685b49aa74c707e4. `MessageMedia.svelte` в диапазоне не затронут.

## Отклонения от плана

1. **[Rule 3 - блокер] Проверка цели события.** `e.target instanceof HTMLImageElement` падала в eslint `no-undef` (в `ui/eslint.config.js` нет этого глобала). Заменено на `(e.target as HTMLElement | null)?.tagName !== 'IMG'`, конфиг не менялся.
2. **Кейс [S4] без фикстуры.** Таблица истинности задана перебором 16 комбинаций прямо в скрипте, `cases.json` не менялся (файл вне `files_modified`).
3. **Разбиение коммитов.** Кейс [S4] и гейт [S5] лежат в одном файле гейта, поэтому он вошёл во второй коммит вместе с Feed.svelte: [S5] красный без проводки.
4. **Якорь мутанта.** После prettier вызов в Feed.svelte стал многострочным, якорь взят `shouldStickOnMediaLoad({` (ровно одно вхождение).

## Проверки

- `pnpm --dir ui lint`, `svelte-check` (0 ошибок), `build` — зелёные.
- `check-chat-feed.mjs` и `--selftest` — зелёные (Node 24 и Node 20.11.0 для selftest).
- `check-privacy.mjs --hashes` — 0 нарушений.
- Cargo не запускался (Rust не менялся).

## Known Stubs

Нет.

## Self-Check: PASSED

Файлы и коммиты 73d18bf5, ca327239 существуют.
