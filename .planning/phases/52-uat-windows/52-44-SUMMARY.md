---
phase: 52-uat-windows
plan: 44
subsystem: chat-moderation
tags: [refactor, pnpm-workspace, gates, moderation, d-25]
requires:
  - phase: 52-uat-windows (планы 52-42, 52-43)
    provides: "серверный канал Link и транспорт chatmod_* в клиенте Link"
provides:
  - "пакет @trackly/chatmod: modApi, modeStore.svelte, foreignFeedStore.svelte, deletedView, roomsView, investigationView, journalView, foreignFeedView, RevisionsModal.svelte"
  - "setModToast(fn: (kind: 'info' | 'error', text: string) => void) в @trackly/chatmod/modeStore.svelte"
  - "@trackly/chatmod в зависимостях ui и link-ui"
  - "гейты модерации действуют на пакете; [B7] распространён на chatmod"
affects: ["52-45..52-52", "52-35", "52-36"]
key-files:
  created:
    - packages/chatmod/package.json
    - packages/chatmod/src/ (9 файлов, перенесены из ui/src/features/link/moderation)
  modified:
    - ui/src/main.ts
    - ui/src/features/layout/Layout.svelte
    - ui/src/features/link/LinkPage.svelte
    - ui/src/features/link/moderation/ (9 компонентов-вкладок, только спецификаторы импорта)
    - ui/scripts/check-chat-moderation.mjs
    - ui/scripts/check-mode-sync-effect.mjs
    - ui/scripts/check-workspace-boundaries.mjs
    - ui/scripts/_move-codemod.mjs
    - ui/scripts/fixtures/move-map.json
    - ui/package.json
    - link-ui/package.json
    - pnpm-lock.yaml
    - packages/README.md
key-decisions:
  - "Тост внедряется функцией setModToast, по умолчанию пустой; Trackly передаёт pushToast в main.ts до mount"
  - "Доставка тоста проверяется поведением (кейс S5 рун-стенда), а передача pushToast из main.ts - правилом M1"
requirements-completed: []
metrics:
  tasks: 2
  completed: 2026-12-23
---

# Phase 52 Plan 44: общий пакет @trackly/chatmod (D-25) Summary

Логика модерации (API-обёртки, чистые функции, стор режима, стор чужой ленты, «История правок»)
переехала из `ui/` в пакет `@trackly/chatmod`; копий в `ui/` не осталось. Экраны-вкладки Trackly
остались на месте и импортируют из пакета.

Статусы ADM-03..06 этот план не меняет: их ставит только план 52-36 по живой проверке.
Приложение не запускалось: неизменность поведения Trackly подтверждена только гейтами, svelte-check
и сборкой.

## Коммиты

| Задача | Коммит | Содержимое |
|--------|--------|------------|
| 1 | 8394e5d9 | пакет, переезд кодмодом, `setModToast` |
| 2 | fdac18e0 | перенацеливание гейтов и новые мутанты |

## Мутанты: до и после

| Гейт | До | После |
|------|----|-------|
| check-chat-moderation | 59 | 65 |
| check-mode-sync-effect | 1 | 3 |
| check-workspace-boundaries (случаев selftest) | 20 | 24 |

Ни одно правило не удалено и не ослаблено. Порог «не меньше 7 файлов модерации» заменён на
«не меньше 9 в каждом из двух каталогов».

Новые мутанты гейта модерации: `main.ts` без `setModToast`; в пакете - импорт общего стора чата,
слово «Создатель», hex-цвет, второй вызов `conversation_open`; пропажа пакета из скана.

`gate-coverage.baseline.json` не менялся: переехавшие файлы остались под корнями обхода,
`check-gate-coverage` зелёный (547 файлов, 71 запись move-map).

## Прогоны

- `pnpm --dir ui lint` целиком - код 0;
- `pnpm --dir link-ui lint` - код 0;
- `svelte-check` ui и link-ui - 0 ошибок, 0 предупреждений;
- `pnpm --dir ui exec vite build`, `pnpm --dir link-ui build` - код 0;
- корневые гейты из `ci-fast.yml` (приватность, изоляция релиза, слова канала, прототип Link) - код 0.

cargo не запускался: Rust не менялся.

## Отклонения от плана

**1. [Rule 3] Кодмод не переносил взаимозависимую партию**
- **Задача:** 1
- **Проблема:** `classify` считал непакетным относительный импорт соседнего файла из той же партии
  (он лежит под `features/`), и `--apply` отказывал.
- **Исправление:** цели из текущей партии пропускаются.
- **Файл:** `ui/scripts/_move-codemod.mjs`, коммит 8394e5d9.

**2. [Rule 1] Кодмод дописывал `.ts` к относительным импортам внутри пакета**
- **Задача:** 1
- **Проблема:** `'./modApi.ts'` вместо `'./modApi'` противоречит формату из `packages/README.md`.
- **Исправление:** расширение отбрасывается в кодмоде; в перенесённых файлах убрано.
- **Коммит:** 8394e5d9.

**3. [Rule 2] Усилены гейты сверх плана**
- **Задача:** 2
- `[B7]` дополнительно запрещает в `chatmod` kit-тосты и краснеет на пустом скане пакета;
  `check-mode-sync-effect` получил кейс `[S5]` о доставке тоста.
- **Коммит:** fdac18e0.

`ui/tsconfig.json` из списка плана не менялся: `../packages/*/src` уже включён.

## Для следующих планов (Link)

- До `mount` вызвать `setModToast` со своим показом тоста; без этого тост о выключении режима
  не появится.
- Подключить в хуках транспорта `noteServerOff` (`onInvestigationOff`, раньше `onForbidden`) и
  `resetOnForbidden`, а в оболочке - `startModeSync()`/`resetMode()` из `$effect`.
- Правило M1 про `main.ts` и `[S4]` про Layout проверяют только Trackly: для Link нужны свои
  правила в гейтах его плана.
- `foreignFeedStore` и `RevisionsModal` уже общие; `ForeignFeed.svelte` пока в `ui/` (общее тело
  чужой ленты - план 52-45).

## Known Stubs

Нет.

## Self-Check: PASSED

- `packages/chatmod/package.json` и 9 файлов `packages/chatmod/src/` существуют.
- Коммиты 8394e5d9 и fdac18e0 есть в истории.
