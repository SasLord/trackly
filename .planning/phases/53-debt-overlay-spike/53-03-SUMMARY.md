---
phase: 53-debt-overlay-spike
plan: 03
subsystem: ui
tags: [svelte, settings, attribution, twemoji, health, lint-gate]

requires: []
provides:
  - "Раздел «Настройки» → «О программе» (?section=about): версия и атрибуция Twemoji"
  - "POST /api/v1/health для apiCall из LAN-браузера (GET сохранён)"
  - "Гейт check-about-attribution.mjs с --selftest в pnpm lint"
affects: [53-11, 53-12]

tech-stack:
  added: []
  patterns:
    - "Гейт наличия обязательной фразы: явные пути, stripComments, мутанты копии файлов"

key-files:
  created:
    - ui/src/features/settings/AboutSettings.svelte
    - ui/scripts/check-about-attribution.mjs
  modified:
    - ui/src/features/settings/SettingsSubNav.svelte
    - ui/src/pages/SettingsPage.svelte
    - crates/trackly-app/src/http/health.rs
    - ui/package.json

key-decisions:
  - "Атрибуция только в разделе настроек; экраны сотрудника и пикер эмодзи не менялись (D-08)"
  - "DBT-03 не отмечено выполненным: требование есть ещё в планах 53-11 и 53-12, живая проверка впереди"

patterns-established: []

requirements-completed: []

duration: 16min
completed: 2026-12-25
---

# Phase 53 Plan 03: Раздел «О программе» Summary

**В настройках Trackly появился раздел «О программе» с версией и атрибуцией Twemoji (CC-BY 4.0) со ссылкой на лицензию; удаление атрибуции теперь валит `pnpm lint`.**

## Performance

- **Duration:** около 16 мин
- **Completed:** 2026-12-25
- **Tasks:** 2 из 2
- **Files modified:** 6

## Accomplishments

- Ключ `about` добавлен последним в `SECTIONS` и `SECTION_KEYS`, ветка рендера `AboutSettings` (D-07).
- Версия берётся из `apiCall('health')`, `HealthDto` импортируется только как тип; ссылка открывается через `onExternalLinkClick`.
- `/api/v1/health` принимает GET и POST с одним обработчиком.
- Гейт `check-about-attribution.mjs` (правила A0-A4) подключён в `lint` обычным прогоном и с `--selftest` (D-09).

## Task Commits

1. **Task 1: Раздел «О программе»** - `3faa9aa0` (feat)
2. **Task 2: Гейт атрибуции в pnpm lint** - `5270aea2` (test)

## Проверки

Cargo-команды выполнялись с `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1`.

| Команда | Результат |
|---------|-----------|
| `pnpm --dir ui svelte-check` | 0 ошибок, 0 предупреждений |
| `node ui/scripts/check-open-external.mjs` | OK |
| `cargo test -p trackly-app --test app_gates http_route_parity` | 7 passed |
| `cargo test -p trackly-app --test health_smoke` | 1 passed |
| `cargo test -p trackly-app --lib http::health` | 2 passed |
| `cargo test -p trackly-app --test app_auth role_endpoint_matrix::http_` | 2 passed |
| `cargo clippy -p trackly-app --all-targets -- -D warnings` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 |
| `node ui/scripts/check-about-attribution.mjs --selftest` | контроль зелёный, 5 мутантов красные |
| `node ui/scripts/check-about-attribution.mjs` | OK |
| `pnpm --dir ui lint` | exit 0 |
| `pnpm --dir ui build` | exit 0 (предупреждение Vite о размере чанков) |
| check-privacy (pre-commit) | PASS |

## Deviations from Plan

Автоисправлений по правилам 1-4 не было. Дополнения сверх текста плана:

- В `health.rs` добавлен unit-тест `post_health_returns_200_and_health_dto`: существующие тесты проверяли только GET.
- В гейте пять мутантов вместо четырёх: «ключ убран из одного списка» проверен отдельно для `SECTIONS` и `SECTION_KEYS`.

## Issues Encountered

None

## Не проверено

- Раздел не открывался ни в десктопе, ни в LAN-браузере: критерий «открывается по `?section=about`» подтверждён только компиляцией, гейтами и тестом маршрута. Визуальная проверка и клик по ссылке лицензии запланированы в 53-12.
- Для правил A2 (адрес лицензии) и A0 (отсутствующий файл) отдельных мутантов в `--selftest` нет.
- Полный прогон workspace не запускался.

## Threat Flags

Нет сверх threat_model плана: POST на `/api/v1/health` отдаёт те же данные, что и GET (T-53-06); внешняя ссылка с постоянным адресом идёт через `onExternalLinkClick` (T-53-07).

## Self-Check: PASSED

Оба созданных файла на месте, коммиты `3faa9aa0` и `5270aea2` есть в истории.
