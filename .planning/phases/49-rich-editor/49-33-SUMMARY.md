---
phase: 49-rich-editor
plan: 33
subsystem: chat-editor-client
tags: [gap-closure, G-12, wireDoc, gates]
requirements: [RTE-04, RTE-08]
key-files:
  modified:
    - packages/chat/src/doc/wireDoc.ts
    - packages/chat/src/editor/Editor.svelte
    - ui/scripts/check-chat-editor-schema.mjs
    - ui/scripts/check-chat-send.mjs
    - .planning/phases/49-rich-editor/49-HUMAN-UAT.md
decisions:
  - "toWireDoc не снимает повтор image с тем же id; seen.media нужен только чтобы чипы не дописались вторым блоком"
  - "Editor.publish() отдаёт insertedIds без дублей"
metrics:
  tasks: 3
  completed: 2026-12-14
---

# Phase 49 Plan 33: клиентская половина G-12 Summary

Клиент больше не молча снимает копию картинки (Ctrl+C/Ctrl+V) при отправке: в wire остаются все узлы image, `attachmentIds` уникален. Остальное из CR-02 (чистка управляющих символов, отказ зеркала, подсказка) сохранено.

## Коммиты

- e822d6ab: wireDoc без дедупликации, кейсы и мутанты гейтов
- bebbbbe9: Editor.svelte, insertedIds без дублей, статическая проверка и мутант
- 932e5b8f: шаг R-25 в 49-HUMAN-UAT.md (pending)

## Что сделано

- `cleanNode`: ветка `return null` по повтору убрана; id запоминается один раз.
- `check-chat-editor-schema`: кейс «G-12: копия картинки... оба узла image остаются» (проверка двух узлов в wire), кейс 51 узла (`too_many_media`). Мутант CR-02 заменён на «G-12: повторный image снова снимается» и «G-12: id чипа дописывается второй раз». Мутант «перестановка» сохранён (якорь не изменился). Добавлены статическая проверка `Editor.publish()` и мутант «ids.push без проверки повтора».
- `check-chat-send` (S19): `buildSendWire` с двумя image 41 и чипами [41, 42] оставляет оба image и даёт id `41,42`. Мутант про pruneMedia краснит по-прежнему.

## Проверки

- Node 24 и Node 20.11.0: `check-chat-editor-schema` (46 мутантов) и `check-chat-send` (58 мутантов) зелёные, selftest тоже.
- `pnpm --dir ui lint` целиком зелёный на Node 24 и на Node 20.11.0; `svelte-check` 0 ошибок; `pnpm --dir ui build` собирается; `pnpm --dir link-ui lint` зелёный.
- Ручная мутация (возврат `return null` при повторе) покрыта selftest-мутантом «G-12: повторный image снова снимается»: он краснит гейт.
- Privacy-гейт в pre-commit: PASS.

## Чекпоинт (Задача 3)

Живая проверка R-22/R-25 (буфер обмена, ProseMirror, два клиента): **auto-approved, NOT observed live**. Не считается пройденной. Шаги записаны в 49-HUMAN-UAT.md как R-25, результат `[pending]`.

## Отклонения от плана

Нет. Формат кейса уже поддерживал `check`, поле `wireCount` не потребовалось.

## Self-Check: PASSED

Коммиты e822d6ab, bebbbbe9, 932e5b8f найдены в git; файлы на месте.
