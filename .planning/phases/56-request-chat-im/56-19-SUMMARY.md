---
phase: 56-request-chat-im
plan: 19
subsystem: ui
tags: [chat, requests, design-tokens, svelte, a11y]
requires: []
provides:
  - "Токены --lk-info-text и --lk-success-text, десять иконок ДС Link, iconName()"
  - "Типы EventTone, ThreadEvent, StateBarModel (policies/threadModels.ts)"
  - "Компоненты EventRow и StateBar"
  - "linkParts: ссылки в простом тексте; watchClamp: обрезан ли текст"
affects: [56-20, 56-22, 56-25, 56-26, 56-33]
tech-stack:
  added: []
  patterns:
    - "Тона ДС Link проверяет check-contrast (R5): 6 цветов x 4 фона x 6 блоков, порог 4.5"
key-files:
  created:
    - packages/chat/src/policies/threadModels.ts
    - packages/chat/src/components/EventRow.svelte
    - packages/chat/src/components/StateBar.svelte
    - packages/chat/src/clampWatch.ts
  modified:
    - scripts/lk-token-overrides.mjs
    - packages/link-design/src/styles/tokens.scss
    - packages/link-design/src/icons.ts
    - packages/chat/src/policies/linkPolicy.ts
    - ui/scripts/check-contrast.mjs
    - ui/scripts/check-lk-tokens.mjs
    - ui/scripts/check-chat-linkify-editor.mjs
key-decisions:
  - "В StateBarModel добавлено поле date: какая из details не обрезается никогда"
  - "Имя файла и ссылка на заявку рисуются сразу после text; если имя в середине фразы, вся фраза идёт в text, а file = null"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 19: Строка события и полоса состояния Summary

**`EventRow` и `StateBar` рисуют события и состояние заявки по готовым моделям; цвета статусов отделены от акцента новыми токенами и проверяются гейтами.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `da8ae085` | Токены, иконки, модели, проверки контраста и несовпадения с акцентом |
| 2 | `2dac027f` | `EventRow`, `StateBar`, `linkParts`, `watchClamp` |

## Проверки

- `gen-lk-tokens.mjs` дважды подряд: `tokens.scss` не меняется; `--lk-info-text` в шести блоках.
- `check-lk-tokens`, `check-contrast` и `check-chat-linkify-editor` с `--selftest` и без: зелёные. Минимум R5 - 4,54:1.
- `check-prototype --selftest`: зелёный, прототип не менялся.
- `svelte-check`: 0 ошибок и предупреждений; eslint пакетов и prettier: чисто.
- `check-chat-render-safety`, `check-workspace-boundaries`, `check-focus-outline`, `check-lk-island`, `check-chat-markup`, `check-gate-coverage`, `check-modal-isolation`: зелёные.
- Отрисовка в Chromium на черновой странице (в репозиторий не входит): ширина 700 и 340px, А светлая, Б светлая, В тёмная. Высота полосы 40, 52 и 68px, в сжатом виде 40px; место сжимается раньше ФИО; раскрытие и сворачивание, спиннер после 300 мс, все щелчки, окно для сетевой папки работают; `<img onerror>` в комментарии остался текстом.

## Отклонения от плана

1. **Поле `date` в `StateBarModel`.** `details: string[]` не говорит, где дата, а обрезать её нельзя. Поле обязательное: план 20 должен его заполнить (`null`, если даты нет).
2. **[Rule 2] Ссылки в комментарии.** Готовой функции для простого текста в пакете не было, добавлена `linkParts` в `linkPolicy.ts` с проверкой L8 и мутантом.
3. **Вторая строка рисуется и у заметного события:** по UI-SPEC §2.3 она нужна «Принята в работу» с перемещением.
4. **В узкой ветке кнопка справа от полосы переносится под строку,** иначе обрезалась дата. Полоса тогда выше 40px (75 или 107px при 340px); сжатого вида это не касается.
5. **Команда eslint из плана ничего не проверяет:** файлы `packages/` из `ui/` игнорируются. Вместо неё запущен `ui/scripts/_eslint-workspaces.mjs`.

## Для следующих планов

- План 20: `related.label` - весь текст кнопки («Открыть заявку №23»), `request.label` - слово в нужном падеже («заявкой №23»), `file.name` без кавычек. Для «Файл «foto.jpg» удалён навсегда» вся фраза идёт в `text`.
- `EventRow`: `highlighted` ставит и снимает лента; без `onfile` или `onrequest` имя и заявка - обычный текст; `onlink(url)` заменяет открытие web и mailto хостом.
- `StateBar`: `onjump(key)`, `onrelated(id)`, `onpinned()`; `model = null` - пустое место 40px; `pinned` виден только при `compact`, в остальных случаях `PinnedBar` рисует ветка.

## Не проверено

- WebKit (WKWebView) и WebView2: запуск WebKit не удался из-за версии playwright. Иконки 14 и 16px в них смотреть на живой проверке.
- Чтение с экрана вживую.
- Поведение в настоящей ленте: компоненты пока нигде не подключены.
- Полный `pnpm --dir ui lint` не запускался, только перечисленные гейты.
- RCH-08 остаётся Pending: им заняты следующие планы.

## Self-Check: PASSED

Файлы из `key-files` на месте, коммиты `da8ae085` и `2dac027f` в истории.
