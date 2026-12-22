---
phase: 52-uat-windows
plan: 13
subsystem: chat-moderation
tags: [revisions, investigation-mode, journal, dedup, read-only]
requires: [52-11]
provides:
  - "SqliteImRepository::revisions_for_on (только чтение): версии сообщения, дедупликация по edited_at_utc, вложения версий, removedByEdit"
  - "ImModerationService::revisions"
  - "POST /api/v1/chatmod_revisions (только Admin, только в режиме)"
affects: [52-18]
key-files:
  created:
    - crates/trackly-infra/tests/im_revisions.rs
    - crates/trackly-app/tests/chatmod_revisions.rs
  modified:
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/tests/suites/infra.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-app/src/http/chat_moderation.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/http_route_parity.rs
decisions:
  - "Версии: текущая строка (если не удалена) плюс живые снимки (deleted = 0); группа по edited_at_utc, побеждает самая новая (у неудалённого - сама строка); NULL = исходный текст со временем created_at_utc"
  - "removedByEdit считается по документам версий (id файла есть в старшей версии и нет в следующей более новой), а не по флагу deleted_at_utc строки вложения"
  - "Файл, на который ссылается документ версии, но строки которого нет, отдаётся как unavailable без имени (как в deleted_show)"
  - "revisions: Touch::Yes, одна запись revisions_open {msg_created_at, msg_author_user_id} в той же транзакции писателя, без текстов (D-08); не публикует im_changed"
metrics:
  tasks: 2
  completed: 2026-12-22
---

# Phase 52 Plan 13: история правок чужих сообщений Summary

Администратор в режиме расследования открывает историю правок сообщения чужой беседы: версии от новой к исходной, каждая с вложениями из своего снимка; открытие оставляет одну запись `revisions_open` без текста.

## Что сделано

- **infra.** `revisions_for_on` собирает версии из строки сообщения и живых снимков `im_message_revisions`; снимок делается на каждый бамп `rev` (правка, реакция, закреп), поэтому одинаковые `edited_at_utc` схлопываются. Вложения версии - через `attachments_of_docs_on` по документу снимка. Чужая беседа, не-текст и стёртое навсегда - `NotFound`.
- **Сервис и маршрут.** `revisions` в порядке `require_active_caller_on` -> `require_mode` (Touch::Yes) -> данные, запись журнала в той же транзакции. Тонкий хендлер `chatmod_revisions`.
- **Гейты.** `im_caller_active_gate`: TOTAL_MOD 14 / CHECKED_MOD 13; `im_changed_gate`: вердикт `revisions` (не публикует), PUBLISHING_MOD остаётся 2; `http_route_parity`: временный вердикт `chatmod_revisions` (удаляет план 52-18); `role_endpoint_matrix`: 401/403/409/200.
- **Тесты.** infra `im_revisions` (5): три снимка с одним edited_at дают одну версию, без правок - одна исходная, removedByEdit только у старшей версии, удалённое - только живые снимки, чужая беседа/стёртое/несуществующее - NotFound. app `chatmod_revisions` (5): две правки и реакция между ними = 3 версии, removedByEdit и unavailable, 409 без режима и без следа в журнале, одна запись на открытие без текста, чужая беседа и стёртое навсегда - 404.

## Мутационные доказательства

- Снят `require_mode` из `revisions`: красный `chatmod_revisions_without_mode_is_409_and_leaves_no_trace`.
- Отключена дедупликация (`if !seen.contains(..)` -> `if true`): красный `chatmod_revisions_two_edits_and_a_reaction_make_three_versions`.
- Обе мутации откачены `git checkout`, дерево чисто.

## Deviations from Plan

None по коду. Замечание: `edited_at_utc` хранится в секундах, две реальные правки в одну секунду схлопнутся в одну версию (следствие правила дедупликации, заданного планом); в тестах время правок разведено явно.

## Deferred Issues

- Поле `deletedBody` в `ImMessage` (план 52-10 отнёс его заполнение к «плану 13 (ленты)») здесь не заполнялось: ни в файлах, ни в must_haves плана 52-13 этого нет; `ChatModMessageDto.deleted_body` остаётся `None` (тело удалённого лежит в `bodyJson/bodyText`, D-04). Если нужна отдельная выдача - взять в плане, который расширяет DTO вместе с клиентом.
- Команда Tauri для `chatmod_revisions` появится в плане 52-18; до этого вердикт паритета временный.
- Выдача файлов чужих бесед и журнал скачивания - план 52-37 (по плану).
- `pnpm --dir ui lint` целиком не запускался (правило фазы); UI-файлы не менялись.

## Auto-approved checkpoints

Нет.

## Known Stubs

Нет.

## Threat Flags

Нет новой поверхности сверх плана: T-52-13-01 (режим серверно, тест 409, мутация), T-52-13-02 (в журнале только дата и автор сообщения, тест на отсутствие текста).

## Verification

- `infra_tests -- im_revisions` (5), `app_server -- chatmod_revisions` (5), `app_gates -- im_changed_gate im_caller_active_gate http_route_parity` (66), `app_gates -- suite_wiring` (5), `app_auth -- chatmod_revisions` (1).
- `cargo fmt --all -- --check`, `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`, privacy-хук на каждом коммите.

## Self-Check: PASSED

- 68dd8bf6 feat(52-13): история правок чужого сообщения с дедупликацией по edited_at_utc
- 14260927 test(52-13): история правок: три версии, removedByEdit, 409 без режима, журнал
