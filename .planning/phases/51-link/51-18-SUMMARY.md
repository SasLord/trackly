---
phase: 51-link
plan: 18
subsystem: link-ui
tags: [link, prefs, theme, notifications, gate, golden-fixture]
requires: ["51-05", "51-15"]
provides:
  - "LinkPrefs с темой и уведомлениями, normalizePrefs по белым спискам"
  - "стор linkPrefs: set с откатом и очередью, refresh через link_api, bindSignals"
  - "гейт check-link-prefs-mirror (JS/Rust/V068) и golden-фикстура"
affects: [link-ui, packages/link-design, ui/scripts]
key-files:
  created:
    - ui/scripts/fixtures/link-prefs-golden.json
    - ui/scripts/check-link-prefs-mirror.mjs
  modified:
    - packages/link-design/src/prefs.ts
    - link-ui/src/lib/linkPrefs.ts
    - link-ui/src/App.svelte
    - link-ui/scripts/check-link-state.mjs
    - crates/link-app/tests/link_prefs.rs
    - ui/package.json
decisions:
  - "Rust нормализует только direction/icon (нужны трею); остальное сверяется гейтом по исходникам и V068"
metrics:
  tasks: 3
  completed: 2026-12-17
---

# Phase 51 Plan 18: модель настроек Link Summary

Настройки Link (тема, уведомления, направление, значок) читаются и пишутся на сервере через link_prefs_get/link_prefs_set с оптимистичной записью и откатом. Единую нормализацию держит golden-фикстура и гейт зеркала JS/Rust/V068.

## Задачи

1. prefs.ts + golden-фикстура (15 случаев) + Rust-тест `normalize_matches_golden_fixture` — e4660cc7
2. Стор linkPrefs: `set(patch)` с откатом, `failed`, очередью записей, epoch; `refresh` через `api('link_prefs_get')`; `bindSignals` (onPrefsSignal), подключён в App.svelte — ed03a759
3. Гейт check-link-prefs-mirror (M1 фикстура, M2 белые списки JS/im_ops.rs/V068, M3 умолчания), 9 мутантов, в `pnpm lint` парой selftest/боевой; зелёный и под Node 20.11.0 — ef1038e7

## Отклонения от плана

**[Rule 3 - блокировка]** Гейт check-link-state [S6] требовал чтения через `linkGetPrefs`; обновлён под новый путь (`link_prefs_get`/`link_prefs_set`/`bindSignals`) — иначе link-ui lint красный. Также добавлена подписка `bindSignals` в `link-ui/src/App.svelte` (файла нет в списке плана, но без вызова сигнал prefs не действовал бы). `linkGetPrefs` в linkApi.ts оставлена (её охраняет гейт S3).

## Гейты

cargo test -p link-app --test link_prefs (7/7), svelte-check ui и link-ui, pnpm lint ui и link-ui, check-link-prefs-mirror под Node 24 и 20.11.0 — зелёные.

## Known Stubs

Нет. UI «Настроек» — план 24.

## Self-Check: PASSED
