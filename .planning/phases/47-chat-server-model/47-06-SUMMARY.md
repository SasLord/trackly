---
phase: 47-chat-server-model
plan: 06
subsystem: app / мессенджер (сервис + HTTP)
tags: [im, rooms, dialogs, pins, people-search, axum]
requires: [47-01, 47-03, 47-05]
provides:
  - "ImService: people_search, open_dialog, room_create, members_add, member_remove, leave, transfer_author, members_list, pin, list"
  - "10 маршрутов POST /api/v1/im_* (people_search, open_dialog, room_create, members_add, member_remove, leave, transfer_author, members_list, pin, list)"
  - "ImConversationDto расширен аддитивно: myRole, archived, readOnlyReason, pinnedAtUtc, peerUserId, peerFullName, lastMessage"
affects: [47-07, 47-09, 47-10, 48]
key-files:
  modified:
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/im_support/mod.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-infra/src/repos/im_ops.rs
decisions:
  - "Мутаторы состава/роли/выхода/комнаты/диалога возвращают ImConversationDto глазами вызывающего (единый построитель build_conversation_dto, им же пользуется sync)"
  - "sync теперь отдаёт read_only = вышел ИЛИ есть причина (архив, отключённый собеседник); окно видимости по-прежнему определяется только выходом"
  - "Публикация сигнала для мутаторов — единственный приватный publish_effect, вызывается после .await писателя; members_add без реальных изменений сигнала не даёт"
metrics:
  tasks: 3
  tests_added: 6
  completed: 2026-12-05
---

# Фаза 47 План 06: сервис и маршруты комнат, диалогов, состава, закрепления

Серверные правила мессенджера выставлены наружу: 10 новых JSON-маршрутов, тонкие хендлеры (`session_identity` -> `ctx.im.*`), вся логика и проверка роли — в `ImService` и `im_ops`. Клиент (Фаза 48) обойти правила не может.

## Что сделано

- **DTO (аддитивно):** `ImConversationDto` получил `my_role` (значение БД `creator`/`member`, подпись «Автор» рисует клиент, D-01), `archived`, `read_only_reason` (`left`/`archived`/`peer_disabled`), `pinned_at_utc`, `peer_user_id`, `peer_full_name`, `last_message`. Поле `read_only` оставлено (Link его ждёт). Новые запросы/ответы по плану; слова «Создатель» в DTO и ответах нет (проверено тестом).
- **ImService:** 10 методов. Читатели (`people_search`, `members_list`, `list`) идут через `spawn_blocking` + `readers.acquire()`; писатели — `writer.execute` -> `im_ops::*_on(&tx)` -> `conversation_dto_on(&tx)` -> `commit`, затем `publish_effect` вне замыкания. Поиск людей — фильтр `name_matches` в Rust (ни `LIKE`, ни `lower(`), лимит 1..=50, по умолчанию 20; в DTO только `userId`/`fullName`. Закрепление: счёт и вставка в одной транзакции писателя, 11-й — 400 «Можно закрепить не более 10 бесед», повторное закрепление идемпотентно. Список: закреплённые первыми, затем по `created_at_utc` последнего видимого сообщения (иначе беседы), тай-брейк по id.
- **Маршруты:** `/api/v1/im_*` — 12 в `route(`-вхождениях (2 прежних + 10 новых). Tauri-близнецов нет.
- **Реестр паритета:** в `http_route_parity.rs` добавлено 10 вердиктов (десктоп-команды нет, чат в десктопе скрыт). Без них гейт `every_http_api_route_maps_to_a_tauri_command` краснел бы.

## Проверка

- `cargo test -p trackly-app --test app_server im_` — 30/30 (в т.ч. прежние `im_sync`, `im_membership`, `im_idempotent_send`, `im_ws_fanout`: логика окон не сломана).
- `cargo test -p trackly-app --test app_server im_http` — 8/8, из них 6 новых (в выводе видны поимённо, ненулевой счёт): 401/403/JSON на всех 10 маршрутах + `im_nope` -> JSON 404; поиск (ё=е, без логина, без себя/отключённого/системного); диалог (сам с собой 400, отключённый 404, идемпотентность с обеих сторон); жизненный цикл комнаты (trim названия, 0/81 знак, дубли названий, роли 403, выход, возврат только Автором, передача роли, потолок 200); закреп 10 + порядок списка + IDOR 404; сигналы только после коммита и только при реальном изменении.
- `cargo test -p trackly-app --test app_gates` — 291/291 (включая `http_route_parity`).
- `cargo test -p trackly-infra --test infra_tests im_ops` — 16/16 после правки `require_author_on`.
- `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings` и `cargo fmt --check` — чисто (по отдельности).
- Позиционная проверка `hub.publish(`: два вхождения (`send` и `publish_effect`), оба вне замыкания `writer.execute(`; формальный гейт — план 10.
- Privacy-хук обоих коммитов: PASS, 0 нарушений; в тестах только вымышленные ФИО.

## Deviations from Plan

**1. [Rule 1 - Bug] `require_author_on` отвечал 404 вышедшему участнику**
- **Found during:** Task 3 (тест «сам вышедший вернуться не может»).
- **Issue:** truth плана и D-12 требуют 403, а `im_ops::require_author_on` отфильтровывал вышедших и отдавал NotFound.
- **Fix:** вышедший участник -> Forbidden; не участник по-прежнему NotFound (чужая беседа не раскрывается). Тесты плана 05 не затронуты (16/16).
- **Files modified:** `crates/trackly-infra/src/repos/im_ops.rs`
- **Commit:** e8aa2e76

**2. [Rule 3 - Blocking] Реестр `http_route_parity`** — добавлены вердикты для 10 новых маршрутов (commit c1aa3b99).

**3. Объединение задач 1 и 2 в один коммит (e8aa2e76):** помощник `seed_room` вызывает `room_create`, поэтому DTO/помощники не компилируются отдельно от методов сервиса.

**4. Уточнения сигнатур:** методы принимают `caller: &Identity` (как `send`/`sync`); мутаторы возвращают `ImConversationDto`, а не пустой ответ — плановая форма ответов не оговаривала. Тест системного пользователя не заводит второго `is_system` (индекс уникален, системный «Администратор» создаёт сам `AppCtx`), он учтён косвенно: пустой запрос не возвращает никого, кроме одного активного.

## Известные ограничения

- `sync` по-прежнему строит окна по прежней логике (меняет план 09); новые поля сводки в нём заполнены.
- `members_list` для вышедшего возвращает 403 (по плану); диалог вернёт обоих участников.
- `im_pin` не публикует сигнал: закреп не меняет seq, клиент забирает `im_list`.

## Known Stubs

Нет.

## Self-Check: PASSED

- Файлы изменены и закоммичены; коммиты e8aa2e76, c1aa3b99 существуют.
