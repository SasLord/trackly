---
phase: 51-link
plan: 25
subsystem: link-app
tags: [sound, playsoundw, tauri-command, alr-10]
requires: ["51-07", "51-09", "51-11", "51-12", "51-13"]
provides: [link_play_sound, playSoundNative, choose_sound_path]
affects: [crates/link-app, link-ui]
tech-stack:
  added: []
  patterns: [чистое решение + тонкая обёртка, белый список kind]
key-files:
  created: [crates/link-app/src/sound.rs]
  modified:
    - crates/link-app/src/lib.rs
    - crates/link-app/src/commands.rs
    - crates/link-app/src/main.rs
    - crates/link-app/Cargo.toml
    - crates/link-app/tests/fixtures/link_commands.json
    - crates/link-app/tests/state_contract.rs
    - link-ui/src/lib/linkApi.ts
key-decisions:
  - "PlaySoundW берётся из уже присутствующего крейта windows 0.62 (feature Win32_Media_Audio), а не из windows-sys: windows-sys не является прямой зависимостью link-app, Cargo.lock не меняется"
metrics:
  tasks: 2
  files: 8
completed: 2026-12-17
---

# Phase 51 Plan 25: нативный запасной путь звука Summary

Запасной нативный звук Link: `sound.rs` (белый список `normal`/`call`, чистый `choose_sound_path`, вшитые WAV, `PlaySoundW` с SND_MEMORY|SND_ASYNC|SND_NODEFAULT под cfg(windows)), команда `link_play_sound` только для окна main и обёртка `playSoundNative`.

## Выполнено
- Задача 1: sound.rs, mod в lib.rs, feature Win32_Media_Audio. Табличные тесты parse_kind (7 строк), choose_sound_path (4), заголовок RIFF/WAVE, на macOS play_native == false.
- Задача 2: link_play_sound (is_main_window до работы, иначе false), добавлена в COMMAND_NAMES, generate_handler!, фикстуру; playSoundNative в linkApi.ts (через invoke, любая ошибка даёт false). Отдельное разрешение в capabilities не потребовалось: commands_contract и сборка зелёные.

## Отклонения
- [Rule 3] Вместо windows-sys использован `windows` (уже в зависимостях link-app); Cargo.lock не менялся.
- [Rule 1] Тест state_contract::commands_fixture_has_all_names жёстко хранил число 22; обновлён до 23.
- Windows-код на macOS не компилируется (target msvc не установлен); сигнатура PlaySoundW сверена с исходником windows-0.62.2. Живая проверка двух путей, пункт H6 плана 22.

## Гейты
cargo test -p link-app (все цели зелёные), clippy -D warnings, fmt, pnpm --dir link-ui lint, svelte-check (0 ошибок), cargo build.

## Self-Check: PASSED
