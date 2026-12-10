---
phase: 49-rich-editor
plan: 04
subsystem: im
tags: [im_send, attachments, wr-03, drafts, security]
requires: [49-01, 49-02, 49-03]
provides:
  - "im_ops::claim_draft_attachment_on: перенос файла im_draft -> im_message одним UPDATE с пятью условиями"
  - "im_ops::discard_user_drafts_files_on (вызывается из depart_on: выход и исключение)"
  - "im_draft_put format=doc; пустой документ без медиа удаляет строку черновика"
  - "GWR-03: text очищается strip_spoofing"
affects: [49-05, 49-11, 49-17]
key-files:
  created:
    - crates/trackly-app/tests/im_attachments.rs
  modified:
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-app/tests/im_drafts.rs
    - crates/trackly-app/tests/im_text_hygiene.rs
    - crates/trackly-app/tests/im_doc_xss.rs
    - crates/trackly-app/tests/suites/attachments.rs
decisions:
  - "При переносе меняются parent_kind и parent_id (id сообщения), а message_id остаётся NULL: parent_id = id сообщения читает authorize_im, а message_id IS NOT NULL выбирают запросы чата заявок"
  - "Пустой документ в draft_put (validate_doc: empty_doc) трактуется как удаление черновика, а не как ошибка"
metrics:
  tasks: 3
  commits: [fab1432c, 7cf5ba4c]
completed: 2026-12-10
---

# Phase 49 Plan 04: im_send с вложениями Summary

Каждый attachmentId из документа привязывается внутри транзакции писателя к живому файлу im_draft этого автора в этой беседе; иначе откат всей отправки. Файлы переезжают в сообщение атомарно вместе со вставкой и очисткой черновика.

## Что сделано

- **WR-03 / D-03:** `claim_draft_attachment_on` (один UPDATE: parent_kind='im_draft', parent_id=беседа, uploaded_by_user_id, deleted_at_utc IS NULL, id). 0 строк - `validation(doc, "вложение недоступно")`, транзакция откатывается. Replay-ветка выполняется раньше, повтор файлы не трогает.
- **D-02:** лимит 10 медиа держит `validate_doc`; тест проверяет 10 проходят, 11 отклонены.
- **GWR-03:** ветка text использует `strip_spoofing`; doc с U+202A остаётся отклонённым.
- **draft_put:** format `text` | `doc`; для doc те же лимиты; пустой doc удаляет строку; файлы черновика не удаляются при пустом тексте (D-04).
- **D-04 уборка:** `discard_user_drafts_files_on` вызывается из `depart_on` (единая точка выхода и исключения): файлы автора помечаются удалёнными, строка im_drafts удаляется.

## Deviations from Plan

**1. [Rule 1 - Bug] Перенос меняет parent_id, а не message_id**
- Найдено при: Task 1
- Проблема: план предписывал SET message_id, но у `im_message` родитель - id сообщения (parent_id), а `attachments.message_id` принадлежит чату заявок (запросы по `message_id IS NOT NULL`).
- Исправление: UPDATE выставляет parent_kind и parent_id, message_id остаётся NULL.
- Коммит: fab1432c

**2. [Rule 3 - Blocking] Фикстурный корпус im_doc_xss**
- Кейсы ok с медиа теперь честно отклонялись (WR-03). Тест перед отправкой подсевает файлы im_draft автора под id из документа (INSERT OR REPLACE). Фикстура cases.json не менялась.
- Коммит: 7cf5ba4c

**3. [Rule 1] Пустой doc в draft_put**
- `validate_doc` возвращает `empty_doc` для пустого документа; в draft_put это обрабатывается как удаление черновика.

## Проверка

- app_attachments 96/96 (im_attachments 9 тестов), app_server `im_` 174/174, app_gates 334/334.
- Мутации: снят `uploaded_by_user_id` - краснеет тест чужого файла; отключён вызов claim - краснеют 6 тестов.
- clippy -D warnings и fmt --check чисто; privacy PASS.
- im_http, im_idempotent_send, im_changed_gate входят в прогон app_server/app_gates.

## Self-Check: PASSED
