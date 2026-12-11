---
phase: 49-rich-editor
plan: 25
subsystem: chat-ui
tags: [gap-closure, G-8, reply-button, gate]
requires: []
provides:
  - "reply-btn сдвинута левее колонки времени"
  - "гейт [R5] положения кнопки"
affects: [49-28]
key-files:
  modified:
    - packages/chat/src/components/MessageGroup.svelte
    - ui/scripts/check-chat-reply.mjs
requirements-completed: [RTE-06]
metrics:
  completed: 2026-12-12
---

# Phase 49 Plan 25: кнопка «Ответить» левее времени (G-8) Summary

Правило `.reply-btn` получило `right: 80px` вместо `8px`, поэтому кнопка при наведении больше не накрывает время предыдущего сообщения. Новый текстовый гейт [R5] в `check-chat-reply.mjs` держит это положение.

## Задачи

1. Сдвиг кнопки: `right: 8px` -> `right: 80px`, комментарий обновлён (коммит ниже). Остальные свойства не менялись.
2. Гейт [R5]: разбор MessageGroup.svelte без комментариев, ровно одно правило `.reply-btn {`, `right >= 72px` (время ~34px + галочка 14px + gap 4px + отступ `.msg` 8px + запас). Мутант `right: 80px` -> `right: 8px` добавлен в `--selftest`; якорь проверяется на уникальность.

## Расчёт узкой ширины

Кнопка 32px при `right: 80px` занимает от 80 до 112px от правого края `.msg`. Колонка аватара 32px + отступы 8px + минимальная колонка текста заведомо шире 112px, поэтому кнопка остаётся внутри строки и не уходит за левый край. Проверено чтением CSS; визуально не подтверждалось.

## Проверки

- `node scripts/check-chat-reply.mjs` и `--selftest`: зелёные под Node 24 и Node 20.11.0 (6 мутантов пойманы).
- Красный при откате: ручной возврат `right: 8px` даёт `FAIL — [R5] .reply-btn right 8px < 72px`, код 1; возврат обратной правкой, `git diff` совпадает с задачей 1.
- `pnpm lint` 0, `pnpm svelte-check` 0 ошибок и 0 предупреждений, `pnpm build` успешно, `check-privacy --hashes` PASS.

## Отклонения

Первая версия регулярки [R5] ловила также составной селектор `.msg:focus-within .reply-btn {` (2 совпадения). Исправлена привязкой к началу строки (Rule 1, в рамках задачи 2).

## Не проверено

Положение на экране macOS и Windows на глаз не подтверждено: это закрывает план 49-28 (человек).

## Self-Check: PASSED
