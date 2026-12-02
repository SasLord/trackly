---
phase: 45-link
plan: 15
subsystem: ui
tags: [svelte, link, builds, channels, upload-frame, gate]
requires: [45-12, 45-14]
provides:
  - linkApi сборок/участников/закрепления
  - JS-построитель кадра загрузки + гейт check-link-frame (golden-вектор)
  - транспорт uploadBuild/downloadBuild (Tauri raw invoke / LAN fetch)
  - BuildsTab, TestMembers, расширенный ComputersTab
affects: [45-16]
tech-stack:
  patterns: [JS-зеркало Rust-формата с golden-фикстурой и мутантами, Modal только на уровне LinkPage]
key-files:
  created:
    - ui/src/features/link/buildFrame.ts
    - ui/src/features/link/linkBuildsTransport.ts
    - ui/src/features/link/BuildsTab.svelte
    - ui/src/features/link/TestMembers.svelte
    - ui/scripts/check-link-frame.mjs
  modified:
    - ui/src/features/link/linkApi.ts
    - ui/src/features/link/ComputersTab.svelte
    - ui/scripts/check-link-section.mjs
    - ui/package.json
decisions:
  - "ComputersTab.onPin сделан необязательным: действие закрепления скрыто, пока LinkPage (план 45-16) не передаст колбэк; иначе svelte-check краснеет на LinkPage"
  - "В Tauri raw-команда скачивания не отдаёт имя файла: downloadBuild принимает fallbackName (имя из списка сборок)"
  - "LinkBuildUploadDto объявлен локально в транспорте: raw-команды нет в bindings.ts"
metrics:
  tasks: 3
  completed: 2026-12-02
---

# Phase 45 Plan 15: UI управления сборками Link Summary

UI-слой управления сборками Link: API-клиент, транспорт загрузки с кадром, закреплённым golden-вектором `0000000241420000000243444d5a`, вкладка «Сборки» (каналы, таблица, участники теста) и столбцы/фильтр/закрепление во вкладке «Компьютеры».

## Коммиты

- 367761ed: linkApi, buildFrame, транспорт, гейт check-link-frame (подключён в `pnpm lint` с `--selftest`)
- 749d0c7a: TestMembers (два кастомных Dropdown combobox, «Убрать» без подтверждения)
- 99c2f7f0: BuildsTab, ComputersTab (Канал, Версия, фильтр «Только ожидающие обновления (N)», «Закрепить за стабильным»/«Снять закрепление»), правила S8 и 6 мутантов в check-link-section

## Проверки

- check-link-frame: golden совпал; 3 мутанта (little-endian, порядок полей, без длины подписи) краснеют; selftest проходит под Node 20.11.0 (nvm) и локальным Node.
- `pnpm lint` (включая check-link-section 22 мутанта, check-gate-coverage, check-lint-selftest-wiring), `pnpm svelte-check`, `pnpm build`: зелёные, отдельными прогонами.
- px в новых `<style>`: только 720px (допустимое исключение) и `1px solid` границы карточки.
- `{@html}` не используется.

## Deviations from Plan

**1. [Rule 3 - Blocking] onPin необязательный**
- Найдено: Task 2. Обязательный проп ломал компиляцию LinkPage (его подключает 45-16).
- Исправление: `onPin?`, кнопка закрепления рендерится только при наличии колбэка.
- Файл: ComputersTab.svelte, коммит 99c2f7f0.

**2. [Rule 3] Локальный тип LinkBuildUploadDto**
- В bindings.ts его нет (raw-команда), тип объявлен в linkBuildsTransport.ts.

**3. Имя гейта типов:** скрипт называется `pnpm svelte-check` (а не `check`).

## Known Stubs

Нет. Действие закрепления намеренно неактивно до подключения в 45-16 (см. Deviations).

## Requirements

ADM-01, ADM-02, UPD-03, UPD-04, UPD-06, DST-02 остаются Pending: вкладка не подключена к LinkPage и колбэки/модалки не доставлены (план 45-16); отметки Complete не ставились.

## Self-Check: PASSED

Файлы и коммиты 367761ed, 749d0c7a, 99c2f7f0 существуют.
