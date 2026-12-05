---
phase: 47-chat-server-model
plan: 08
subsystem: chat-server
tags: [im, send, doc-validation, read-only, xss]
requires: [47-02, 47-06]
provides:
  - "ImService::send_request с doc/reply/mention-проверками и can_post_in"
  - "ImMessageRow/ImMessageDto.reply_to_id, set_reply_to_on, message_in_window_on"
  - "Тесты im_doc_xss и im_read_only"
affects: [47-09]
key-files:
  created:
    - crates/trackly-app/tests/im_doc_xss.rs
    - crates/trackly-app/tests/im_read_only.rs
  modified:
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/tests/im_membership.rs
    - crates/trackly-app/tests/suites/server.rs
decisions:
  - "Диалог с отключённым закрыт для записи в обе стороны (и собеседник, и сам автор неактивен)"
  - "@все разрешён роли 'creator' в комнате или Role::Admin; mention.userId — активный участник беседы"
metrics:
  tasks: 3
  completed: 2026-12-05
---

# Фаза 47 План 08: путь отправки под схему документа и единый read_only

Отправка сообщения идёт только через `validate_doc` (до писателя) и единый вычислитель `can_post_in`; корпус golden-фикстуры (164 кейса: 40 ok, 124 reject) проверяется через реальный маршрут `im_send`.

## Сделано

- **Task 1** (cb243659): `send_request(caller, &ImSendRequestDto)`; `send(...)` стал тонкой обёрткой для text. Ровно одно из `text`/`doc`; текст оборачивается `body_doc_json` и тоже проходит `validate_doc`; лимит 20 000 знаков (`exceeds_limit` убран). В БД пишутся канонический JSON и серверная проекция `body_text`. Внутри писателя: участник, replay (до проверки права), `can_post_in` (архив, вышедший, диалог с отключённым; peer читается внутри писателя), `reply_to_id` через `message_in_window_on`, проверка упоминаний, затем вставка и `set_reply_to_on`. `reply_to_id` добавлен в конец `MSG_COLS`, `ImMessageNew` не менялся.
- **Task 2** (4876909f): `im_doc_xss.rs` — перебор фикстуры (`include_str!` того же `cases.json`): reject даёт 400 + JSON-код и не прибавляет ни строк, ни `last_seq`; ok даёт 200, канонический JSON (повторная проверка даёт ту же строку) и проекцию `plainText`/`plainLength`. Именованные тесты: `javascript:`/`data:`/`file:`/`vbscript:`, внешняя картинка, `onerror`, дубль ключей, text XOR doc, игнор клиентского `bodyText`.
- **Task 3** (4876909f): `im_read_only.rs` (8 тестов) — архив, диалог с отключённым в обе стороны и возврат после включения, вышедший, replay после архива, @все (участник/Автор/админ), упоминание неучастника, replyToId (своя беседа, чужая, несуществующая), sync для диалога с отключённым.

## Верификация

- `cargo test -p trackly-app --test app_server im_`: 52 passed, 0 failed (новые тесты видны: 6 в im_doc_xss, 8 в im_read_only).
- Мутации (якоря уникальны, `count == 1`): подмена `validate_doc` на успешный путь — 4 из 6 тестов im_doc_xss красные; `if false && !can_post_in(` — 4 из 8 тестов im_read_only красные (остальные покрывают другие проверки). Исходник восстановлен.
- `cargo fmt --check` и `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings` зелёные; privacy-хук коммитов PASS.

## Отклонения от плана

1. **[Rule 1 - Bug] im_membership::validation_errors** ожидал лимит 4001 знак (прежний лимит чата заявок). Обновлён до 20 001 по D-21.
2. **[Rule 2] Диалог с отключённым в обе стороны**: `read_only_reason` смотрит только собеседника, поэтому отключённый автор мог писать; в `send_request` добавлена проверка активности самого автора для диалогов (в соответствии с поведением плана «оба направления send → 403»).
3. **sync**: `build_conversation_dto` уже считал `read_only` через `read_only_reason` (общий вычислитель), поэтому код sync не менялся; ветку вышедшего не трогал (план 09). Прямого вызова `can_post_in` в sync нет — критерий «используется в sync» закрыт через `read_only_reason`, которым `can_post_in` определён.
4. Тест замечание: `reply_to_id` не передаётся через `ImMessageNew`, ставится отдельным UPDATE в той же транзакции (как предписано планом).

Маршрутов не добавлялось (`im_send` существовал), реестр `http_route_parity` не менялся.

## Известные заглушки

Нет.

## Self-Check: PASSED

- im_doc_xss.rs, im_read_only.rs найдены; коммиты cb243659 и 4876909f существуют.
