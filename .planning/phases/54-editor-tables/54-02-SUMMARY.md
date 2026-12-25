---
phase: 54-editor-tables
plan: 02
subsystem: api
tags: [chat, rich-text, tables, preview, search, rust, typescript, svelte]

requires:
  - phase: 54-editor-tables
    provides: "54-01: схема таблиц на сервере и проекция в обычный текст (ячейки через таб, строки через перевод строки)"
provides:
  - "preview_text(body_json, body_text) в trackly-core и зеркало previewText в @trackly/chat"
  - "общая фикстура scripts/fixtures/chat-preview/table-cases.json"
  - "превью таблиц в сайдбаре (включая черновик), цитате, закреплённом, реакциях, уведомлении и «Информации о сообщении»"
affects: [54-editor-tables: рендер, копирование, живая проверка]

tech-stack:
  added: []
  patterns:
    - "Правило превью в Rust и JS с одной golden-фикстурой и мутантами в гейте"

key-files:
  created:
    - scripts/fixtures/chat-preview/table-cases.json
  modified:
    - crates/trackly-core/src/domain/im.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-infra/src/repos/im_ops.rs
    - packages/chat/src/policies/preview.ts
    - packages/chat/src/policies/replyPolicy.ts
    - packages/chat/src/stores/notifier.svelte.ts
    - packages/chat/src/stores/drafts.svelte.ts
    - packages/chat/src/components/MessageInfoModal.svelte
    - ui/scripts/check-chat-preview.mjs
    - ui/scripts/check-chat-drafts.mjs
    - crates/trackly-app/tests/im_reply.rs
    - crates/trackly-app/tests/im_pins.rs
    - crates/trackly-app/tests/im_search.rs
    - crates/trackly-app/tests/im_sync.rs
    - crates/trackly-app/tests/im_reaction_unread.rs
    - crates/trackly-app/tests/im_support/mod.rs

key-decisions:
  - "Без текста до таблицы превью берёт ячейки только первой таблицы"
  - "body_text сообщения и FTS не меняются; подменяется только текст превью"

patterns-established:
  - "Любая новая поверхность превью берёт preview_text / previewText, а не body_text напрямую"

requirements-completed: []

duration: 30min
completed: 2026-12-26
---

# Phase 54 Plan 02: Превью и поиск по таблицам Summary

**Сообщение с таблицей в превью показывает текст до неё, иначе ячейки первой таблицы через « · », для пустой — «Таблица»; поиск находит текст в ячейках.**

## Performance

- **Duration:** около 30 мин
- **Completed:** 2026-12-26
- **Tasks:** 2 из 2
- **Files modified:** 17 (один новый)

## Accomplishments

- `preview_text` (Rust) и `previewText` (JS) с дешёвым предфильтром по `"table"`. Без таблицы и при битом `body_json` возвращается `body_text` без изменений, в том числе с табами.
- Сервер: цитата, закреплённое сообщение, последнее сообщение в сайдбаре (`im_list` и `im_sync`), список непрочитанных реакций. У вышедшего участника превью строится из снимка на `left_seq` (T-54-04), есть тест.
- Клиент: строка ответа и цитата после правки, карточка уведомления (создание и обновление), черновик в сайдбаре.
- Поиск: код не менялся, добавлен тест на слово из второй строки таблицы.

## Task Commits

1. **Task 1 (RED): фикстура и падающие тесты** - `becd754c` (test)
2. **Task 1 (GREEN): preview_text и зеркало** - `85fcb404` (feat)
3. **Task 2: подключение на всех поверхностях** - `6a8b3fbf` (feat)

## Verification

| Гейт | Результат |
|------|-----------|
| `cargo test -p trackly-core --lib domain::im` | 37 passed |
| `cargo test -p trackly-app --test app_server -- im_reply im_pins im_search im_sync im_reaction_unread` (AD/SNMP mock) | 60 passed |
| `check-chat-preview.mjs` и `--selftest` | PASS, 16 мутантов |
| `check-chat-drafts.mjs` и `--selftest` | PASS, 31 мутант |
| `pnpm --dir ui lint` | PASS |
| `pnpm --dir ui exec svelte-check` | 0 errors, 0 warnings |
| `pnpm --dir link-ui lint`, `pnpm --dir link-ui svelte-check` | PASS, 0 / 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo fmt --all --check` | PASS |

Полный `cargo test --workspace` не запускался (по регламенту — на границе фазы).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2] «Информация о сообщении» — ещё одна поверхность**
- **Issue:** `MessageInfoModal.svelte` выводил `bodyText` напрямую, таблица выглядела бы набором табов.
- **Fix:** выводится `previewText`. Следствие: для сообщения «текст + таблица» в этом окне виден только текст до таблицы, как в превью.
- **Committed in:** 6a8b3fbf

**2. [Rule 3] Помощник `table_doc` в `tests/im_support/mod.rs`**
- Общий для пяти файлов тестов; файла не было в `files_modified`.

**3. [Rule 1] Якорь мутанта в `check-chat-drafts.mjs`**
- **Issue:** первая версия правки `draftPreviewFor` убрала строку, на которой держится существующий мутант «превью сайдбара показывает JSON документа»; `pnpm lint` упал.
- **Fix:** строка `const t = bodyPlain(body);` сохранена, правило D-15 добавлено следующей строкой. Исправлено до коммита.

**RTE-15 не отмечен выполненным:** требование охватывает таблицы во всех трёх чатах и переход по Tab; здесь сделаны только превью и поиск.

**Total deviations:** 3 автоисправления и 1 уточнение по требованиям.

## Issues Encountered

Других мест превью, читающих тело сообщения, в `crates/link-app` нет. Просмотр удалённых и стёртых сообщений в модерации показывает содержимое целиком, а не превью, и не менялся. Сниппет поиска, как и раньше, сохраняет переводы строк и табы из `body_text`.

## Checkpoints

В плане чекпоинтов нет; ничего не авто-одобрялось. Живая проверка в приложении не проводилась: редактор таблицы ещё не создаёт.

## Known Stubs

Нет.

## Next Phase Readiness

- Для живой проверки фазы (план 13): отправить сообщение из одной таблицы и проверить сайдбар, цитату, закреп, уведомление о реакции, тост и черновик; пустую таблицу — «Таблица».

## Self-Check: PASSED
