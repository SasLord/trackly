---
phase: 47-chat-server-model
plan: 02
subsystem: chat
tags: [rust, domain, validation, xss, golden-fixture]
requires: []
provides:
  - "validate_doc(&str) -> Result<ValidDoc, DocError> (trackly_core::domain::im_doc)"
  - "is_allowed_href(&str) -> bool (trackly_core::domain::im_link)"
  - "scripts/fixtures/chat-doc/cases.json — общая golden-фикстура для Rust и JS"
affects: [47-04, 49]
tech-stack:
  added: []
  patterns: ["golden-фикстура через include_str!", "отказ целиком вместо санитизации"]
key-files:
  created:
    - crates/trackly-core/src/domain/im_doc.rs
    - crates/trackly-core/src/domain/im_link.rs
    - scripts/fixtures/chat-doc/cases.json
  modified:
    - crates/trackly-core/src/domain/mod.rs
key-decisions:
  - "image и attachment допустимы и как блок, и как inline (в схеме плана место не уточнено)"
  - "codeBlock допускает 0 или 1 text-узел без меток (пустой блок кода из редактора не должен ломать отправку)"
  - "attrs и content — строго объект/массив, null для самих ключей отказ; null допустим только у значений атрибутов"
  - "глубина: doc = 1, предел 12; узлы считаются включая doc и text, метки не считаются"
requirements-completed: []
duration: ~35 мин
completed: 2026-12-05
---

# Phase 47 Plan 02: серверная схема документа сообщения

Чистый валидатор документа чата по таблице разрешённого с отказом целиком (D-17), грамматика ссылок D-19 с явным списком кодовых точек и общая golden-фикстура (39 валидных, 124 отказных, 77 кейсов ссылок, включая корпус XSS).

## Что сделано

- **Task 1** (`78982cb1`): `im_link::is_allowed_href` — http/https/mailto/UNC/`file://host`, явный список запрещённых кодовых точек (не `is_whitespace`), длина по code point; фикстура `hrefCases` (77 кейсов), golden-тест с нижней границей 40.
- **Task 2** (`ba0b1620`): `im_doc::validate_doc` — таблица узлов (14) и меток (8), лимиты D-21 (размер сырого JSON проверяется до парсинга), канонический `to_string(&Value)`, проекция `plain_text`, список упоминаний; `cases` в фикстуре, golden-тест `golden_chat_doc_fixture`.

## Проверка

- `cargo test -p trackly-core --lib domain::im_` — 6/6 зелёные; fmt и clippy `-D warnings` отдельно — чисто; privacy-хук прошёл на обоих коммитах.
- Мутация: в `im_link.rs` добавлена схема `javascript` (якорь `"file" => file_allowed(rest),` — единственное вхождение) — упали `golden_href_cases` и `golden_chat_doc_fixture` (`rj-href-javascript`); откат выполнен.
- Причины отказов по кейсам просмотрены разовым выводом кодов: все отказные кейсы падают на ожидаемой ветке (не на побочном bad_json), кроме явных кейсов с невалидным JSON/суррогатом.

## Формат фикстуры (для плана 04, JS-зеркало)

`cases[]`: `{id, doc | gen, expect, plainText?, plainLength?}`. `gen`: `repeatChar`, `repeatNode`, `nestBlockquote` — описаны в `_about` фикстуры. В Rust-тесте поле `gen` переименовывается в `generate` только для serde.

## Отклонения от плана

Нет нарушений правил 1-4. Две трактовки неоднозначностей (см. key-decisions): image/attachment как блок и inline; пустой codeBlock допустим (план говорил «ровно один text»).

## Known Stubs

Нет. Существование вложения по `attachmentId` не проверяется — вложений чата ещё нет (Фаза 49), как и сказано в плане.

## Self-Check: PASSED

Файлы im_doc.rs, im_link.rs, cases.json найдены; коммиты 78982cb1 и ba0b1620 существуют.
