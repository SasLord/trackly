---
phase: 51-link
plan: 07
subsystem: chat-notifications
tags: [sound, wav, notify, gate]
requires: [51-04]
provides: [soundPlayer, notification WAV assets, check-chat-sound gate]
affects: [51-16, 51-20, 51-21]
key-files:
  created:
    - scripts/gen-link-sounds.mjs
    - packages/chat/src/sounds/message.wav
    - packages/chat/src/sounds/mention.wav
    - packages/chat/src/soundPlayer.ts
    - ui/scripts/check-chat-sound.mjs
  modified:
    - ui/package.json
decisions:
  - "Порядок в playNotifySound: enabled -> наличие URL -> антидребезг -> play -> запасной путь; выключенный звук и звук без URL не расходуют интервал."
metrics:
  tasks: 2
  completed: 2026-12-17
---

# Phase 51 Plan 07: звуки уведомлений Summary

Два детерминированно сгенерированных WAV (message 340 мс, mention 540 мс, PCM16 моно 22050 Гц, 15 и 24 КБ) и проигрыватель `soundPlayer.ts` с антидребезгом 3 с через `nextSound`, настройкой `enabled` и внедряемым запасным нативным путём.

## Задачи

| Задача | Коммит |
|--------|--------|
| 1. Генератор и два WAV | 5cda37d9 |
| 2. soundPlayer.ts и гейт check-chat-sound | 07dfe1c1 |

## Проверка

- `gen-link-sounds.mjs --check`, `check-chat-sound.mjs` и `--selftest` (4 мутанта: enabled, перестановка антидребезга, удаление запасного пути, enabled предпросмотра) зелёные; под Node 20.11.0 тоже.
- `check-lint-selftest-wiring`, `check-gate-coverage`, prettier, svelte-check (0 ошибок) зелёные.

## Deviations from Plan

None - plan executed as written. Файлы гейта лежат в `ui/scripts/` (как у остальных гейтов), генератор — в корневом `scripts/`.

## Known Stubs

None. Реальный звук слышен только в приложении; URL подключает план 16/21, нативный запасной путь — планы 25/20.

## Self-Check: PASSED
