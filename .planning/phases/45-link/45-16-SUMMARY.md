---
phase: 45-link
plan: 16
subsystem: ui
tags: [svelte, link, builds, upload, rollback, gate]
requires: [45-15]
provides:
  - UploadBuildModal (три слота, drag-and-drop, ошибка сервера в danger-callout)
  - AssignBuildModal (Dropdown сборок, warning-callout отката)
  - вкладка «Сборки» в LinkPage (#/link?tab=builds), onPin для ComputersTab
  - правила S9 и 3 мутанта в check-link-section
key-files:
  created:
    - ui/src/features/link/UploadBuildModal.svelte
    - ui/src/features/link/AssignBuildModal.svelte
  modified:
    - ui/src/features/link/LinkPage.svelte
    - ui/scripts/check-link-section.mjs
decisions:
  - "AssignBuildModal вызывает onAssign (Promise) от LinkPage: вызов API и тост успеха делает владелец один раз, при ошибке попап остаётся"
  - "Список пользователей для TestMembers грузится users_list (limit 100) в общий loadAll"
metrics:
  tasks: 2
  completed: 2026-12-02
---

# Phase 45 Plan 16: Вкладка «Сборки» и попапы Link Summary

Администратор в разделе «Link» загружает сборку (три файла по расширению, перетаскивание), назначает её каналам с предупреждением об откате, ведёт состав тестового канала, скачивает установщик и закрепляет компьютеры за стабильным каналом.

## Коммиты

- 47b5eb37: UploadBuildModal и AssignBuildModal
- dcf7811d: LinkPage (вкладка, загрузка данных, обработчики, модалки на уровне страницы), гейт S9

## Проверки

- `pnpm --dir ui lint` (включая check-link-section: 25 мутантов), `svelte-check`, `build`: зелёные, отдельными прогонами.
- check-privacy: 0 нарушений. `{@html}`/`<select` в новых файлах: 0; `<Modal` в BuildsTab/ComputersTab/TestMembers: 0.
- px в `<style>` новых модалок: только `1px dashed` рамка зоны перетаскивания.
- Рантайм (клики, drag-and-drop, реальная загрузка/скачивание): UNVERIFIED, живая проверка в плане 17.

## Deviations from Plan

Незначительно: в AssignBuildModal добавлен `svelte-ignore state_referenced_locally` для начального значения `preselectBuildId` (намеренное однократное чтение). Скачивание передаёт `fileName` сборки как fallbackName (Tauri).

## Known Stubs

Нет.

## Requirements

ADM-01, ADM-02, UPD-02, UPD-03, UPD-06, DST-02 остаются Pending: поведение доставлено в коде, но живая проверка запланирована в плане 17.

## Self-Check: PASSED

Файлы и коммиты 47b5eb37, dcf7811d существуют.
