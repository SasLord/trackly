---
phase: 57-link-requests
plan: 09
subsystem: link-design
tags: [svelte, design-system, combobox, accessibility, link]
requires: ["57-08"]
provides:
  - "LkCombobox: выбор с поиском, группами, меткой справа и закреплённой строкой"
  - "LkSegment: одно из нескольких, цвета панели или окна"
  - "LkTextarea: многострочное поле от 3 до 8 строк с ошибкой"
  - "LkConfirm.cancelLabel, SearchBar.ariaLabel, общая ComposeButton"
affects: [57-10, экраны заявок Link]
tech-stack:
  added: []
  patterns:
    - "Список с поиском: фокус в строке поиска, выбор ведёт aria-activedescendant"
key-files:
  created:
    - packages/link-design/src/LkCombobox.svelte
    - packages/link-design/src/LkSegment.svelte
    - packages/link-design/src/LkTextarea.svelte
    - packages/chat/src/components/ComposeButton.svelte
    - ui/scripts/check-lk-controls.mjs
  modified:
    - packages/link-design/src/LkConfirm.svelte
    - packages/chat/src/components/SidebarPanel.svelte
    - packages/chat/src/components/SearchBar.svelte
    - ui/scripts/check-chat-search.mjs
    - ui/package.json
key-decisions:
  - "Повторный выбор того же значения в LkCombobox и LkSegment onchange не вызывает"
  - "Удержанный Enter список не открывает и ничего не выбирает"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 09: Недостающие компоненты ДС Link Summary

**В ДС Link есть поле выбора с поиском, группа кнопок и многострочное поле; кнопка создания и поиск общие для «Чата» и «Заявок».**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `abe44cc1` | `LkSegment`, `LkTextarea`, `cancelLabel`, `ComposeButton`, подпись `SearchBar` |
| 2 | `cac85815` | `LkCombobox` |
| 3 | `90b36838` | гейт `check-lk-controls`, подключён в lint |

## Результаты проверок

- `check-lk-controls`: зелёный; `--selftest`: 22 мутанта из 22 красные, у каждого правила есть свой.
- `lint:pool` в `ui`: 304 из 304. `pnpm lint` в `link-ui` зелёный.
- `svelte-check` в `ui` и `link-ui`: 0 ошибок. `check-workspace-boundaries` зелёный.
- Разовая проба в headless Chromium (вне репозитория, настоящие клавиши и мышь, окно 720×500, список
  внутри `LkModal`):
  - открытие щелчком, Enter, ↓ и пробелом; повторный щелчок закрывает;
  - Esc закрывает список, окно остаётся; следующий Esc закрывает окно;
  - Tab и Shift+Tab уводят на соседние поля формы;
  - активная строка видна при прокрутке стрелками; прокрутка самого списка его не закрывает;
  - `LkTextarea` растёт с 72 до 172px.

## Deviations from Plan

- **Обновлён гейт `check-chat-search`, правило C1.** Он искал `aria-label="Написать"` внутри
  `SidebarPanel`, а план вынес кнопку. Теперь проверяются `<ComposeButton title="Написать"` в панели и
  `title` с `aria-label` в самой кнопке. Три ручные мутации красные, возвращены.
- **Добавлен необязательный `labelledby` в `LkCombobox`**, как в `LkSelect`: с ним имя поля
  складывается из подписи и выбранного значения.
- **Добавлено правило LC7** к шести из плана: запрет `{@html}` из модели угроз (T-57-09-01).
- Коммит задачи 2 один раз исправлен через amend: `check-focus-outline` был красным на `outline: none`.

## Не проверено

- WebView2 и WKWebView, скринридер, тёмная тема и остальные наборы ДС: проба шла в одном Chromium и
  одной теме.
- Вид «Чата» после переноса кнопки в приложении не смотрели; стили перенесены без изменений.
- Список над полем (когда снизу тесно) и поведение при потере фокуса окном не пробовались.

## Для следующих планов

- `svelte-check` в `link-ui` не видит компонент пакета, пока его никто не импортирует: намеренная ошибка
  в `LkSegment` прошла. Такие файлы проверяет `svelte-check` в `ui`.
- `oninput` у `LkTextarea` получает строку, а не событие. Подпись поля - внешний `<label for={id}>`.
- `error` в `LkCombobox` - текст под полем. Кнопку «Повторить» при сбое загрузки списка рисует форма.
- `emptyText` виден, когда выбирать не из чего; если не нашёл поиск, стоит «Ничего не найдено».
- LRQ-01 и LRQ-02 остаются Pending: экранов заявок ещё нет.

## Self-Check: PASSED

Файлы и коммиты из этого документа на месте.
