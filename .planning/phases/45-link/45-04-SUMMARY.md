---
phase: 45-link
plan: 04
subsystem: release-ci
tags: [github-actions, authenticode, tauri-signer, dmg, appimage, link]
requires: [45-02]
provides:
  - release-link.yml с jobs build-windows, build-macos, build-linux, publish
affects: [45-06]
key-files:
  modified:
    - .github/workflows/release-link.yml
key-decisions:
  - "Флаг SIGNING=1 выставляет отдельный шаг Detect signing secrets (secrets нельзя в if); поэтому LINK_SIGN_PFX_BASE64 встречается в двух шагах"
requirements-completed: []
completed: 2026-12-02
---

# Phase 45 Plan 04: Workflow выпуска Link Summary

release-link.yml теперь подписывает установщик Authenticode, формирует и подписывает дескриптор, собирает неподписанные DMG (aarch64) и AppImage и публикует ЧЕРНОВИК релиза только под тегом link-v*.

## Что сделано

Все три задачи правят один файл и вошли в один коммит bfb50106.

- build-windows: секреты PFX только в env шагов «Detect signing secrets» и «Build Link (NSIS)»; шаг «Verify Authenticode» проверяет exe и установщик по присутствию подписи и Subject «Trackly Link» (не по Valid); «Release descriptor» (пропуск при версии не X.Y.Z), «Sign descriptor» (`tauri signer sign`, без ключа это notice о dry-run), сбор в release-out, артефакт `-windows`.
- build-macos (macos-latest, `--bundles dmg --target aarch64-apple-darwin`, retryAttempts 1) и build-linux (ubuntu-22.04, apt-зависимости и Pre-fetch AppImage tools из release.yml, `--bundles appimage`). Без heic/vcpkg и без секретов.
- publish: needs трёх сборок, `if: startsWith(github.ref, 'refs/tags/link-v')`, `contents: write` только здесь; падает без .sig, установщика или при несовпадении версии тега и дескриптора; `gh release create --draft`, тег и версия через env.

## Проверка

- `check-release-isolation.mjs --selftest` и на реальном workflow: PASS. Валидность YAML проверена через ruby (в python нет модуля yaml). Счётчики приёмки: link-release-descriptor.mjs 1, signer sign 1, contents: write 1, heic/vcpkg 0. release.yml не тронут, check-privacy 0 нарушений.
- Первый прогон гейта был красным (gh release create без "$GITHUB_REF_NAME"); исправлено.

## Deviations from Plan

- Секрет LINK_SIGN_PFX_BASE64 встречается и в шаге детекта (только для флага SIGNING), а не лишь в «Build Link (NSIS)»: в `if` секреты недоступны. В job/workflow на верхнем уровне секретов нет.

## Dry-run не выполнен

`gh workflow run` запрещён в этом запуске (последовательный исполнитель без триггера workflow). Прогон workflow_dispatch с version=0.0.1 и результаты фикстурами проверяет план 06 / оркестратор.

## Требования

DST-03, DST-04, UPD-07, UPD-02 оставлены Pending: поведение (подписанный выпуск, DMG/AppImage, публикация) подтверждается только живым прогоном CI.

## Known Stubs

Нет.

## Self-Check: PASSED

Коммит bfb50106 и файл workflow существуют.
