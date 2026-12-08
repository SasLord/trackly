---
phase: 48-ui
plan: 28
requirements: [LNK-13]
key-files:
  created:
    - link-ui/src/components/AboutModal.svelte
  modified:
    - link-ui/src/App.svelte
    - link-ui/src/components/AccountMenu.svelte
    - link-ui/src/components/OfflineBanner.svelte
    - link-ui/src/lib/linkInfo.ts
    - link-ui/scripts/check-link-layout.mjs
  deleted:
    - link-ui/src/components/StatusLine.svelte
    - link-ui/src/components/LinkLogo.svelte
---

# Фаза 48 План 28: каркас Link на ДС Link и «О программе» — Summary

Каркас Link перенесён на `LkRoot` (направление A, значок 3, тема из `themeStore.resolved`), служебная строка пилота заменена окном «О программе» из меню учётной записи и из трея.

## Что сделано

- `App.svelte`: корень `LkRoot`, шапка 56px со знаком `LinkMark`, вкладка «Чат» и переключатель темы на собственной разметке `--lk-*` (поведение `setTheme` прежнее), подписка на Tauri-событие `link-open-about` (вне Tauri нет-оп, отписка в `onDestroy`). Подвал со StatusLine убран.
- `AccountMenu.svelte`: своё выпадающее меню без kit, пункт «О программе» (`onabout`), закрытие по клику снаружи и Esc.
- `OfflineBanner.svelte` на `LkCallout` и `LkButton`.
- `AboutModal.svelte` на `LkModal`: версия, WebView2 (только если значение есть), папка программы, сервер, компьютер (`link_info.computer`), «Скопировать диагностику» -> «Скопировано» на 2 с, буфер недоступен — молча, атрибуция Twemoji.
- `linkInfo.ts`: поле `computer`, `formatDiagnostics` вместо `formatStatusLine`.
- `check-link-layout.mjs`: [L1] переписан (LkRoot, вкладка, AboutModal, событие, onabout, нет StatusLine/LinkLogo/Tabs kit/--tr-*), новое [L7] выполняет транспилированный `formatDiagnostics` в `vm`; мутантов стало больше, все пойманы; [L2]–[L6] сохранены.
- Права: `core:default` включает `core:event:default`, listen разрешён; capabilities не менялись ([L3] зелёный).

## Отклонения

- [Rule 3] Экраны Setup/Login/PinMismatch/Connecting (План 29) импортировали `LinkLogo`; заменил импорт на `LinkMark` (цвет `--lk-accent`), остальное в них не трогал. Поэтому критерий «в link-ui/src нет --tr-* и kit» выполнен только для файлов каркаса (App, AccountMenu, OfflineBanner, AboutModal); экраны и `ResetEnrollmentModal`/`AdminPinBlock` остаются на kit до Плана 29. Гейт охраняет именно эти четыре файла.
- Пункт «Подключиться заново» в меню учётной записи не добавлялся: в текущем AccountMenu его нет (сброс живёт на экранах, План 29).
- Проверка запрещённых слов канала — существующим `check-link-no-channel-words.mjs`, в `check-link-layout` не дублировалась.

## Проверки

link-ui: `pnpm lint` (в т.ч. под Node v20.11.0, TZ=UTC), svelte-check, build; check-workspace-boundaries, check-gate-coverage, check-lint-selftest-wiring, check-link-no-channel-words, check-privacy зелёные. Вид окна, трей и приём события в живом Link: UNVERIFIED (План 33).

## Для следующих планов

- План 29: экраны на токены `--lk-*`, убрать kit из них; затем можно расширить [L1]-проверку «нет --tr-*/kit» на все файлы link-ui/src.
- `.lk-root` заполняет высоту: `html, body, #app` получили height:100% в App.svelte.

## Self-Check: PASSED
