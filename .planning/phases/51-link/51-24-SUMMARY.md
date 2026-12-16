---
phase: 51-link
plan: 24
subsystem: link-ui
tags: [link, settings, notifications, theme, svelte]
requires: [51-07, 51-16, 51-18]
provides:
  - "LkSwitch (role=switch) в packages/link-design"
  - "SettingsModal: разделы «Уведомления» и «Оформление», без кнопки «Сохранить»"
  - "Тема Link хранится на сервере, шапка и «Настройки» пишут одно значение"
affects: [link-ui]
key-files:
  created:
    - packages/link-design/src/LkSwitch.svelte
    - link-ui/src/components/SettingsModal.svelte
  modified:
    - link-ui/src/components/AccountMenu.svelte
    - link-ui/src/App.svelte
    - link-ui/scripts/check-link-state.mjs
requirements: [ALR-04, ALR-07, ALR-10, LNK-12, ALR-08]
duration: ~40 мин
completed: 2026-12-17
---

# Phase 51 Plan 24: «Настройки» Link Summary

Модалка «Настройки» Link (560 px): уведомления, звук с предпрослушиванием, реакции, оформление; каждое изменение пишется через linkPrefs.set сразу, при ошибке откат и role=alert.

## Сделано
- LkSwitch: role=switch, disabled с непрозрачностью 0.45, фокус на :focus-visible.
- SettingsModal: радио «Вид уведомлений» и «Сколько показывать» (скрыто при системных), переключатели, «Прослушать» / «Прослушать сигнал упоминания» (неактивны без звука), тема, карточки цветового оформления и значка; offline блокирует элементы с пояснением.
- AccountMenu: пункт «Настройки»; App.svelte: монтирование модалки, `$effect` применяет серверную тему, клик по теме в шапке вызывает `linkPrefs.set({theme})`. `refresh`/`bindSignals` уже были подключены ранее.
- Гейт check-link-state: S6 уточнён, добавлены S10, S11, S12 с мутантами в selftest.

## Deviations from Plan
Карточки направления без цветового образца: токены задаются только внутри `.lk-root`, а вложенный остров и сырые цвета запрещены гейтами. Карточка направления — текстовая кнопка aria-pressed. Подсказки к «Показывать уведомления» и «Звук» сформулированы исполнителем (дословного текста в контракте не было).

## Gates
check-link-state (+selftest), `pnpm --dir link-ui lint`, svelte-check, build, check-link-no-channel-words, полный `pnpm --dir ui lint` — зелёные. Живая проверка в приложении не проводилась (UNVERIFIED).

## Commits
- e9b30f1e, cda2be55, cb73168d

## Self-Check: PASSED
