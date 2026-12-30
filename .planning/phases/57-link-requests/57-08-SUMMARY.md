---
phase: 57-link-requests
plan: 08
subsystem: link-design
tags: [icons, svg, design-system, lint, link]
requires: []
provides:
  - "Иконки ДС Link файлами packages/link-design/icons/*.svg (DSN-17)"
  - "scripts/gen-lk-icons.mjs: сборка icons.ts с белым списком разметки"
  - "Имена иконок printer (новая) и wrench (исправленный контур)"
affects: [57-19]
tech-stack:
  added: []
  patterns:
    - "icons.ts генерируется из папки; гейт сравнивает его с генерацией побайтно"
key-files:
  created:
    - packages/link-design/icons/*.svg (59 файлов)
    - scripts/gen-lk-icons.mjs
    - ui/scripts/check-lk-icons.mjs
  modified:
    - packages/link-design/src/icons.ts
    - THIRD-PARTY-NOTICES.md
    - ui/package.json
    - packages/README.md
key-decisions:
  - "Заливка разрешена только у path и только fill=\"currentColor\"; комментарии и группы в SVG отвергаются"
  - "Prettier вызывается через node и ui/node_modules, а не через pnpm"
requirements-completed: []
duration: 15min
completed: 2026-12-31
---

# Phase 57 Plan 08: Хранилище иконок ДС Link Summary

**Иконку Link меняют заменой SVG-файла и командой `node scripts/gen-lk-icons.mjs`; расхождение папки и кода красит lint.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `b81d9515` | 59 SVG, генератор, `icons.ts`, лицензия Feather Icons |
| 2 | `62de77d0` | гейт `check-lk-icons`, инструкция в `packages/README.md` |

## Сравнение прежних и новых фигур

Сравнивались данные `ICONS` прежнего и сгенерированного `icons.ts`, по каждому имени.

| Шаг | Было | Стало | Отличаются |
|---|---|---|---|
| Переезд без замены контуров | 58 | 58 | нет |
| После новых контуров | 58 | 59 | только `wrench` и `printer` |

Контуры `printer` и `wrench` взяты из UI-SPEC дословно. Повторный запуск генератора файл не меняет.
Порядок имён в `icons.ts` теперь по алфавиту; по списку никто не проходит, иконки берут по имени.

## Результаты проверок

- `check-lk-icons`: зелёный; `--selftest`: 8 мутантов из 8 красные.
- `lint:pool` в `ui`: 302 из 302. `pnpm lint` и сборка `link-ui` зелёные.
- `svelte-check` в `ui` и `link-ui`: 0 ошибок.
- Ручные мутации генератора: 9 ослаблений красные (незнакомый элемент, атрибуты фигур и `<svg>`,
  `viewBox`, `d`, `fill`, хвост файла, пустой набор, сортировка). Все возвращены.
- Мутация незнакомого элемента показала слабые образцы: `<script>` с текстом отвергался из-за текста.
  Добавлены пустые `<script/>` и `<style/>`.
- Ещё одна мутация, `script` в списке фигур без обязательных атрибутов, гейт не краснит: генератор всё
  равно отвергает такой элемент из-за отсутствия координат.

## Deviations from Plan

- В гейте мутантов больше, чем в плане: добавлены удалённый файл, нет `printer`, пустая папка, плохое имя.
- В `THIRD-PARTY-NOTICES.md` записан полный текст лицензии MIT: она требует сохранять его в копиях.
- Первый запуск `lint:pool` остановлен после правки гейта; в результатах указан второй, полный.

## Не проверено

- Вид иконок в самом Link и Trackly не смотрели. `printer`, `wrench`, `request` и `theme-system`
  отрисованы из SVG в Chrome на отдельной странице.
- Гейт запускался только на macOS под Node 24. Node 20 и Windows покажет CI.

## Для следующих планов

- Значки типов: ремонт `wrench`, картридж `printer`, свободная форма `request`.
- `icons.ts` руками не править: новая иконка - новый файл в папке и запуск генератора.
- LRQ-01 остаётся Pending: экранов заявок ещё нет.

## Self-Check: PASSED

Файлы и коммиты из этого документа на месте.
