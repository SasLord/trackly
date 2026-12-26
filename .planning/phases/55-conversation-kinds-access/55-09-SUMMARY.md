---
phase: 55-conversation-kinds-access
plan: 09
subsystem: testing
tags: [rust, tests, chat, access-control, gate]

requires:
  - phase: 55-05..55-08
    provides: "все пути чата на im_access::access_on и request_chat_can_access"
provides:
  - "матрица «вид x операция» по всем четырём видам с инвентарём маршрутов im_* и chatmod_*"
  - "гейт: инвентарь обращений к member_row_on и запрет строковых сравнений вида беседы"
affects: [55-10, 56, 59]

tech-stack:
  added: []
  patterns:
    - "Новый маршрут чата - строка матрицы или вердикт в NOT_CONVERSATION_SCOPED"
    - "Новое обращение к member_row_on - запись в INVENTORY с причиной"

key-files:
  created:
    - crates/trackly-app/tests/im_kind_matrix.rs
    - crates/trackly-app/tests/im_access_gate.rs
  modified:
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/suites/gates.rs

key-decisions:
  - "Маршруты chatmod_* не-администратору отвечают 403 по роли, а не 404: матрица фиксирует это отдельным ожиданием"
  - "Гейт смотрит шире плана: все repos/im_*, а не только im_ops.rs; строковые ветки match тоже запрещены"

requirements-completed: []  # RCH-02 остаётся Pending: его объявляет и план 10

duration: 20min
completed: 2026-12-26
---

# Phase 55 Plan 09: Матрица «вид x операция» и гейт против обхода вычислителя Summary

**Поведение каждого из четырёх видов беседы зафиксировано по каждому маршруту `im_*` и `chatmod_*` с беседой, а новое обращение к строке участника вне инвентаря валит `app_gates`.**

## Performance

- **Duration:** около 20 мин
- **Completed:** 2026-12-26
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments

- 43 операции x 4 вида по настоящим HTTP-маршрутам, каждая ячейка на свежей беседе.
- Вызывающие: автор, участник и Менеджер у беседы заявки; автор, Администратор и Менеджер у объявления; везде посторонний.
- Беседы заявки и объявления прогоняются дважды: без строки `im_members` и с подброшенной строкой роли `creator`.
- Ожидания - `match` по виду без `_`, внутри - `match` по операции без `_`.
- Отказы беседы заявки помечены «A1/A2: допущение до Фазы 56».
- Расхождений с таблицей «Паттерн 4» не найдено, код сервисов не менялся.

## Task Commits

1. **Task 1: матрица** - `31b3bf4c` (test)
2. **Task 2: гейт** - `65a18b00` (test)

## Verification

- `app_server -- im_kind_matrix`: 6 passed
- `app_server -- im_ chatmod_`: 418 passed, 0 failed
- `app_gates`: 387 passed, 1 ignored
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`: чисто
- Полный прогон workspace не запускался (план 10)

### Мутационные проверки (на реальных файлах, восстановлены)

- Убрана строка `Op::Mute` из матрицы: `every_chat_route_has_a_row_or_a_verdict` краснеет («im_mute: нет строки матрицы и нет вердикта»).
- Объявление пущено по ветке комнаты в `access_on`: краснеют ячейки announcement с подброшенной строкой, у всех вызывающих.
- Снята политика личного pin в `ImService::pin`: краснеют шесть ячеек `Pin x request`.
- В тело `history` вставлен вызов `member_row_on`: в `app_gates` краснеют только тесты нового `im_access_gate`, все прежние гейты зелёные, то есть такой обход они не ловили.
- Внутри сюиты (на копии реального исходника): перенос разрешённого вызова в другую функцию при том же общем числе, строковые сравнения вида в четырёх формах.

## Decisions Made

См. `key-decisions` во frontmatter.

## Deviations from Plan

**1. [Интерпретация D-04] chatmod_* для постороннего - 403**
- Проверка роли идёт до поиска беседы, поэтому ответ не зависит от id и не выдаёт существование. Прежнее поведение, код не менялся.

**2. [Rule 2] Охват шире плана**
- Инвентарь маршрутов включает все пути `im.rs` (в том числе `link_prefs_*`, один из них объявлен константой `link_proto::PATH_PREFS_GET`).
- Гейт сканирует все `repos/im_*`, поэтому в инвентаре есть сам `access_on`.
- Кроме `==`, `!=`, `matches!` запрещены `.eq(..)` и строковые ветки `match`.

**TDD:** задача 1 помечена `tdd="true"`, но реализация сделана планами 05-08, поэтому RED-коммита нет: матрица зелёная с первого прогона, несущая способность доказана мутациями.

## Issues Encountered

Нет.

## Known Limits

- Гейт - инвентарь обращений, а не проверка порядка. Прямой SQL по `im_members` в обход `member_row_on` он не видит; поведение таких путей держит матрица, порядок «сначала активность вызывающего» - `im_caller_active_gate`.
- Матрица не покрывает вложения по id (маршруты не `im_*`/`chatmod_*`): их держит `app_attachments`.

## Known Stubs

Нет.

## Next Phase Readiness

- Фаза 56, включая упоминания, списки, поиск или модерацию для беседы заявки, меняет соответствующие ячейки `request_cell` и политику в `ConversationKind`.
- План 10 (полный прогон и живая проверка) не затронут.

## Self-Check: PASSED

- Файлы `crates/trackly-app/tests/im_kind_matrix.rs`, `crates/trackly-app/tests/im_access_gate.rs` на месте
- Коммиты `31b3bf4c`, `65a18b00` есть в истории
