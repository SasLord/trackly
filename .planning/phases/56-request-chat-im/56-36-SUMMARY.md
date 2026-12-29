---
phase: 56-request-chat-im
plan: 36
subsystem: testing
tags: [validation, ci, cargo-test, lint, node20]
requires:
  - phase: 56-35
    provides: "чат заявок пройден в браузере"
provides:
  - "полный прогон проверок CI на macOS на коммите 9cd7a147"
  - "заполненная карта 56-VALIDATION.md"
affects: [56-37]
tech-stack:
  added: []
  patterns:
    - "Полный прогон: сборка один раз, готовые бинарники пулом из 4, tx_atomicity_gate своим процессом"
key-files:
  created: []
  modified:
    - .planning/phases/56-request-chat-im/56-VALIDATION.md
key-decisions:
  - "RCH-* остаются Pending: их держит план 37"
requirements-completed: []
completed: 2026-12-30
---

# Phase 56 Plan 36: полный прогон Summary

**Все проверки CI, которые можно выполнить на macOS, зелёные на одном коммите `9cd7a147`: 5106 тестов без падений, 292 шага lint под Node 24 и под Node 20. Код не менялся.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | нет | проверки без тестов Rust, файлы не менялись |
| 2 | `d44974c8` | карта `56-VALIDATION.md` |

## Проверки

| Проверка | Итог |
|---|---|
| 13 запусков корневых гейтов из ci-fast | код 0 |
| `pnpm --dir ui build` (внутри `export_bindings`), `pnpm --dir link-ui build` | код 0, `git status` без новых изменений |
| `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets -- -D warnings` | чисто |
| `svelte-check` в `ui` и `link-ui` | 0 ошибок и предупреждений |
| `ui lint` | 292 шага из 292, 0 красных (до фазы было 283) |
| `link-ui lint` | код 0 |
| Тесты workspace | 51 бинарник, 52 процесса: 5106 прошли, 0 упали, 9 ignored |
| Doc-тесты | код 0; их три, все ignored |
| `load_20k` в `--release`, отдельно | 1,99 с при пороге 30 с |
| `cargo build --release -p trackly-app` | собрано |

В каждом процессе число выполненных тестов сверено со списком `--list`. Повторов не понадобилось.

## Число тестов

До фазы: 4854 в итоге 55.4-06 и ещё 28 добавлены исправлениями 55.4, всего 4882. Фаза добавила 303 теста и убрала 78, стало 5107; один из них, `load_20k`, ignored, отсюда 5106 прошедших и 9 ignored вместо 8.

Из убранных 76 были в удалённых файлах старого чата заявок (11 файлов `chat_*.rs` в `trackly-app` и `chat_repo.rs` в `trackly-infra`), два - в `attachments_draft.rs`.

## Node 20

Node 20.11.0 уже был на машине (nvm), ничего не ставилось. Под ним пройдены все 292 шага `ui lint` и `link-ui lint`, в них все гейты, которые фаза добавила или изменила: 44 в `ui/scripts` и `check-link-moderation`, каждый с селфтестом.

Добавлены: `check-chat-mention-people`, `check-chat-open-context`, `check-request-chat-frames`, `check-request-chat-tab`, `check-request-investigation`, `check-request-notify`, `check-request-search`, `check-request-statebar`, `check-thread-events`, `check-thread-session`.

Изменены: `check-attachments-block`, `check-avatar-bridge`, `check-chat-` (`drafts`, `edit`, `feed`, `file-transfer`, `forward`, `info`, `kinds`, `linkify-editor`, `media`, `menu`, `moderation`, `pending`, `pin`, `presence`, `preview`, `read-policy`, `read-tracker`, `realtime`, `reply`, `search`, `section`, `send`, `shell`, `ui`), `check-contrast`, `check-employee-api`, `check-history-labels`, `check-lk-tokens`, `check-open-external`, `check-request-access`, `check-unread-store-behavior`, `check-ws-resync-registry`.

## Отличия от ci-full

- Ключи и фичи `clippy`, тестов и `build` те же. CI запускает тесты одной командой `cargo test --workspace`, здесь те же бинарники запущены напрямую; doc-тесты отдельно.
- CI берёт последний Node 20, здесь 20.11.0. Сборки `ui` и `link-ui` и `svelte-check` шли только под Node 24.
- Линковка с `DEVELOPER_DIR=/Library/Developer/CommandLineTools`, как в `docs/TESTING.md`.

## Deviations from Plan

- Команда карты для прокси Link `-p link-app api_proxy` отбирала тесты по имени и не запускала набор `tests/api_proxy.rs`. Заменена на `--test api_proxy` (18 тестов) и `--lib api_proxy::` (9). Остальные команды карты указывают на существующие файлы и тесты.
- Проверка `app_gates` из плана отдельной командой не повторялась: её тесты прошли в пуле двумя процессами (424 и 13 прошли, 1 ignored).

## Не проверено

- Linux, Windows и шаг `procmon`: эти части CI на macOS не выполнить, их покажет CI после push.
- Ручные строки карты: Windows, десктоп, Link и копия настоящей базы - план 37.

## Вопросы пользователю

Удалять ли код без потребителей: `ChatRejectCode`, `exceeds_limit`, `MAX_TEXT_CHARS`, `author_role_label` в `trackly-core/src/domain/chat.rs` и метод `list_message_attachments_on`, который зовёт только тест?

## Known Stubs

Нет.

## Self-Check: PASSED

Карта и коммит `d44974c8` на месте, строк в ожидании в карте нет.
