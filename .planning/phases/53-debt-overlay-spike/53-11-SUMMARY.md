---
phase: 53-debt-overlay-spike
plan: 11
subsystem: testing
tags: [uat, spike, release, ci]

requires:
  - phase: 53-debt-overlay-spike
    provides: "Планы 53-01..53-10: долг DBT-01..03, дренаж остановки, спайк окна «поверх всех»"
provides:
  - "53-HUMAN-UAT.md: блоки A-I для живой проверки, с идентификаторами сборок"
  - "53-SPIKE-RESULT.md: таблица S-01..S-18 × ОС, всё UNVERIFIED"
  - "Сборки: Trackly Link 0.0.14 (Windows, Linux), черновик Trackly 1.6.0-phase53 (Windows, macOS, Linux)"
affects: [53-12, 61]

tech-stack:
  added: []
  patterns: []

key-files:
  created:
    - .planning/phases/53-debt-overlay-spike/53-HUMAN-UAT.md
    - .planning/phases/53-debt-overlay-spike/53-SPIKE-RESULT.md
  modified:
    - .github/workflows/ci-fast.yml

key-decisions:
  - "Пользователь: spike-overlay.log остаётся в пользовательском каталоге Link (user_config_dir); это принято, открытым вопросом не является"
  - "Пользователь: версии сборок — Link 0.0.14, Trackly 1.6.0-phase53"
  - "Таймаут ci-fast увеличен с 45 до 75 минут"

requirements-completed: []

completed: 2026-12-25
---

# Phase 53 Plan 11: Подготовка живой проверки Summary

**Чек-лист и шаблон результата готовы, локальные гейты и `ci-fast` зелёные, сборки для стенда получены, кроме macOS-сборки Link: GitHub дважды не выдал раннер.**

## Коммиты

| Задача | Коммит | Описание |
|--------|--------|----------|
| 1 | `e3bb2e81` | Чек-лист и шаблон результата |
| 1 | `1ca66abd` | «Закрыть тест» на macOS предварительно подтверждена |
| 1 | `a51ce63c` | Расположение лога принято (это же `BUILD_SHA`) |
| 2 | `77fde30d` | Таймаут `ci-fast` 75 минут |

Правка шапки `53-HUMAN-UAT.md` идентификаторами сборок входит в коммит с этим SUMMARY.

## Локальные гейты (команды ci-fast)

| Гейт | Результат |
|---|---|
| Приватность, selftest корневых гейтов, гейт прототипа | код 0 |
| `pnpm build` (ui), `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` | код 0 |
| `cargo test --workspace --no-fail-fast -- --test-threads=1` (моки AD и SNMP) | 4472 passed, 0 failed, 10 ignored |
| `pnpm lint` (ui), `link-ui` lint / build / svelte-check (Node 20.11.0) | код 0 |
| `pnpm svelte-check` (ui) | Node 20.11.0: код 1; Node 22.18.0: 0 ошибок, 0 предупреждений |

Падение на Node 20.11.0 локальное: эта версия не загружает ESM-конфиг `packages/svelte.config.js`. В CI шаг прошёл.

## CI и сборки (`a51ce63c`)

| Запуск | Итог |
|---|---|
| [ci-fast 51765927831](https://github.com/SasLord/trackly/actions/runs/51765927831) | success, около 50 минут |
| [ci-full 51765927783](https://github.com/SasLord/trackly/actions/runs/51765927783) | ubuntu и windows success; macOS отменён (раннер не выдан), `procmon` пропущен |
| [release-link 51765925198](https://github.com/SasLord/trackly/actions/runs/51765925198) | windows и linux success; `build-macos` отменён без шагов в обеих попытках |
| [release 51765929556](https://github.com/SasLord/trackly/actions/runs/51765929556) | success со второй попытки (первая: macOS без раннера) |

- Черновик: https://github.com/SasLord/trackly/releases/tag/untagged-4b6c2af43181ee0b48d3 (не опубликован, тегов `v1.6*` и `link-v*` на origin нет).
- Артефакты Link: `trackly-link-0.0.14-windows`, `trackly-link-0.0.14-linux`, до 2027-01-01.

## Решения и факты от пользователя

- `spike-overlay.log` остаётся в пользовательском каталоге Link: Windows `%LOCALAPPDATA%\org.trackly.link`, macOS `~/Library/Application Support/org.trackly.link`. Это принято.
- В прогоне 53-10 окно на macOS закрылось через ~16 с, потому что пользователь нажал «Закрыть тест». Кнопка отмечена как предварительно подтверждённая на macOS (release, один монитор). Windows и несколько мониторов остаются на проверку. Значения сценариев в таблице не менялись.

## Deviations from Plan

**1. [Rule 3 - Blocking] Таймаут `ci-fast`.** Прогон 51736785661 на `origin/main` был отменён по таймауту 45 минут на шаге `pnpm lint`. Таймаут увеличен до 75 минут (`77fde30d`). Прогон этой фазы занял около 50 минут, то есть в прежний лимит не уложился бы.

**2. Критерий «обе сборки success» выполнен не полностью.** `verify` задачи 2 проходит по `BUILD_SHA` и `APP_RUN_ID`, но не по `LINK_RUN_ID`: запуск помечен failure из-за `build-macos`. Задания Windows и Linux в нём успешны. По решению пользователя сделан один повтор упавших заданий, второго не делалось. На блок A это не влияет: он использует локальную сборку. Windows-прогон (блоки B, C) обеспечен.

**3. Push и сборки выполнены после отдельного одобрения.** Исполнение останавливалось на чекпоинте перед `git push` и запуском workflow.

**4. Блок I сверх плана.** В чек-лист добавлены проверки отката на триггере SQLite и запуска с неполной секцией `[server]` (`deferred-items.md`).

## Issues Encountered

Во время ожидания сборок на dev-машине пропадала сеть; на запуски в GitHub это не повлияло.

## Не проверено

- Ни один живой сценарий чек-листа не выполнялся.
- Пункт I1 (откат через триггер) составлен по коду и не прогонялся.
- Установщики из черновика и артефакты Link не скачивались и не запускались.
- `ci-full` на macOS и `procmon` на этом коммите не выполнялись.

## Next Phase Readiness

53-12 может начинаться. DBT-02 и DBT-03 здесь не отмечены выполненными: они есть и в 53-12, живая проверка впереди.

## Self-Check: PASSED

`53-HUMAN-UAT.md`, `53-SPIKE-RESULT.md` на месте; коммиты `e3bb2e81`, `77fde30d`, `1ca66abd`, `a51ce63c` есть в истории.
