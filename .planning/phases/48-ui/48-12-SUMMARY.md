---
phase: 48-ui
plan: 12
subsystem: link-design
tags: [svelte, design-system, avatar, icons, modal]
requires: [48-11]
provides: [Lk* примитивы, Avatar, Icon, LinkMark, check-lk-avatar]
affects: [packages/link-design, ui/package.json]
key-files:
  created:
    - packages/link-design/src/avatar.ts
    - packages/link-design/src/Avatar.svelte
    - packages/link-design/src/Icon.svelte
    - packages/link-design/src/icons.ts
    - packages/link-design/src/LinkMark.svelte
    - packages/link-design/src/LkButton.svelte
    - packages/link-design/src/LkInput.svelte
    - packages/link-design/src/LkModal.svelte
    - packages/link-design/src/LkToast.svelte
    - packages/link-design/src/LkCallout.svelte
    - packages/link-design/src/LkSpinner.svelte
    - ui/scripts/check-lk-avatar.mjs
  modified: [ui/package.json]
metrics:
  completed: 2026-12-08
---

# Phase 48 Plan 12: примитивы ДС Link Summary

Набор примитивов ДС Link на `var(--lk-*)`: кнопка, поле, модалка, тост, плашка, индикатор, аватар (инициалы/комната), иконки из прототипа, три значка Link; чистые функции аватара закрыты гейтом `check-lk-avatar`.

## Коммиты
- 07214bb3 аватар, иконки, значки, гейт
- ab452f78 Lk-примитивы

## Решения
- Модалка переносит подложку в `closest('.lk-root')` через action; вне острова остаётся на месте; document.body не используется.
- Иконки: данные узлов в `icons.ts`, рендер узлами Svelte (без сырого HTML); `user-add` нарисована заново (в прототипе нет), `leave` взята из `logout`.
- Форма аватара комнаты: у Б/В `--lk-radius-md` (у людей круг), у А общий `--lk-avatar-radius`; значок «группа» 12px у всех.
- Маска значка 3 получает уникальный id на экземпляр.

## Отклонения
Нет. Заметка: комментарий в `icons.ts` не должен содержать литерал сырого HTML-тега — гейт S2 грепает исходник.

## Гейты
`pnpm lint` (91 гейт, зелёный, включая новый check-lk-avatar с selftest из 5 мутантов), `svelte-check` 0/0, `pnpm build` ок, check-lk-avatar --selftest под Node 20.11.0 зелёный. Privacy зелёный.

## Не проверено (UNVERIFIED)
Рендер и поведение LkModal (фокус-ловушка, Esc, возврат фокуса, перенос в .lk-root), внешний вид аватара/значков не проверялись в живом приложении: компоненты пока никем не импортируются, `pnpm build` их не компилирует (только svelte-check). Подключение и живая проверка — планы-потребители. Гейт не покрывает Lk-компоненты поведением.

## Self-Check: PASSED
