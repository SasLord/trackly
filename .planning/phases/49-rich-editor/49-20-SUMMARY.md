---
phase: 49-rich-editor
plan: 20
subsystem: chat-ui
tags: [chat, feed, lists, numbering, gap-closure, G-3]
requires: []
provides: [многоуровневая нумерация списков в ленте, гейт check-chat-markup]
affects: [packages/chat/src/render/DocView.svelte, ui/scripts/check-chat-markup.mjs, ui/package.json]
key-files:
  created:
    - ui/scripts/check-chat-markup.mjs
    - ui/scripts/fixtures/chat-markup/nested-lists.json
  modified:
    - packages/chat/src/render/DocView.svelte
    - ui/package.json
requirements: [RTE-02]
metrics:
  completed: 2026-12-11
---

# Фаза 49 План 20: многоуровневая нумерация в ленте (G-3) Summary

Вложенный нумерованный список в сообщении теперь нумеруется 1., 1.1., 1.2., 2. счётчиком CSS list-item; санитайзер не был причиной сбоя, причина в вёрстке DocView.

## Что сделано

- **Задача 1 (adc7a7a3).** Гейт `check-chat-markup.mjs` и фикстура `nested-lists.json` (5 вымышленных case, глубина до 3). [L1]: путь `editorJsonToBody` -> `toWireDoc` -> `bodyToDoc` сохраняет форму дерева (тип, порядок детей, `start`). Результат: на настоящем коде [L1] зелёный, то есть вложенность узлов не искажается ни санитайзером, ни проходом редактор -> wire. Это установлено прогоном, а не предположением. Мутанты на реальном `wireDoc.ts` (потеря вложенного orderedList, перестановка детей listItem, потеря start) краснят гейт. Гейт подключён в `pnpm lint` парой `--selftest` и прогон.
- **Задача 2 (83d00f16).** `DocView.svelte`: `ol.list` с `list-style: none` и `padding-left: 32px`; у `ol.list > li.li` `position: relative; display: list-item`; метка `li::before { content: counters(list-item, ".") "."; position: absolute; right: 100% }`. Браузерный счётчик сам сбрасывается на каждом ol и учитывает `start`. Маркированные списки сохраняют нативный маркер. `{@html}` не появился. [L2] проверяет: ровно одно `counters(list-item, ".")`, `list-style: none` у ol, у li только `display: list-item`, ноль `{@html}`. Мутанты: counters -> counter, снятие list-style: none, li с display: block; все краснят гейт.

BASE задачи 2 (HEAD на её старте): `adc7a7a3fdfb1a2d30dc88d6d97a07a377ef92a3`. `MessageGroup.svelte` не менялся.

## Что воспроизведено автоматически, а что нет

Автоматически: структура данных и проход через санитайзер (L1), текстовый контракт CSS (L2), мутации обоих. Не воспроизведено автоматически: сам вид ленты (положение меток «1.1.», ширина отступа 32px для «1.1.1.», отсутствие пустого «2.» в WKWebView и WebView2, соседство с float-метой `.meta`). Серверный рендер DocView без стенда невозможен (зависит от хоста чата), поэтому вид закрепляется шагом UAT плана 49-23. Пробел по ленте не объявляется закрытым до этой проверки.

Известный край: `ul` внутри `li` сам создаёт счётчик list-item, поэтому нумерованный список внутри маркированного получит метку вида «1.1.» вместо «1.». Планом требуется именно `counters(list-item, ".")`; случай вынесен в UAT.

## Deviations from Plan

None - план выполнен как написан. Мелочь: комментарий в CSS переписан так, чтобы не содержать текст `counters(list-item`, иначе критерий `grep -c` давал 2.

## Проверки

`check-chat-markup` (прогон и `--selftest`) зелёный на Node 20.11.0 и 24; `check-chat-render-safety`, `check-chat-doc-parity`, `check-lint-selftest-wiring`, `check-gate-coverage`, `pnpm --dir ui lint`, `svelte-check`, `build`, privacy-гейт с `--hashes` зелёные. Rust не менялся.

## Self-Check: PASSED
