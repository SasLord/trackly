---
phase: 49-rich-editor
plan: 30
subsystem: chat-doc-schema
tags: [gap-closure, G-12, im_doc, parity-gate]
requirements: [RTE-04, RTE-08]
key-files:
  modified:
    - crates/trackly-core/src/domain/im_doc.rs
    - scripts/fixtures/chat-doc/cases.json
    - packages/chat/src/doc/docSchema.ts
    - ui/scripts/check-chat-doc-parity.mjs
    - crates/trackly-app/tests/im_attachments.rs
decisions:
  - "MAX_MEDIA_NODES = 50 в Rust и JS; MAX_MEDIA = 10 теперь считает уникальные вложения"
  - "Повтор разрешён только для image того же id; attachment-блок и смесь видов дают dup_attachment"
metrics:
  tasks: 3
  completed: 2026-12-14
---

# Phase 49 Plan 30: серверная половина G-12 Summary

Схема документа чата (Rust `validate_doc` и JS-зеркало `validateDoc`) принимает повтор узла `image` с тем же attachmentId. Список `attachmentIds` остаётся уникальным в порядке первого появления. Лимит 10 файлов считается по уникальным вложениям. Число медиа-узлов ограничено потолком 50, чтобы повтор не открыл DoS.

## Коммиты

- 5578d19d: Rust, `MAX_MEDIA_NODES`, кейсы golden-фикстуры
- 720fd00e: JS-зеркало и гейт паритета с мутантами
- f1f751c2: интеграционные тесты `im_send`

## Что сделано

- Порядок проверок в обеих реализациях: positive_id, затем повтор (допустим только image+image), затем потолок узлов, затем лимит уникальных, затем push только нового id.
- Фикстура: 6 новых кейсов (`ok-image-repeat-same-id`, `ok-image-repeat-in-text`, `ok-media-10-unique-with-repeats`, `ok-media-nodes-at-cap`, `rj-media-nodes-over-cap`, `rj-attachment-block-repeat`).
- Гейт `check-chat-doc-parity --selftest`: 18 мутантов, все краснят гейт. Новые: потолок узлов снят, повтор image считается новым, повтор attachment-блока разрешён, смесь видов разрешена, проверка повтора после push. Проверено на Node 24 и Node 20.11.0.
- Тесты: `duplicate_id_in_one_doc_is_rejected` заменён четырьмя (`repeated_image_of_same_file_is_accepted_and_claimed_once`, `repeated_foreign_file_is_still_rejected`, `unique_limit_counts_files_not_nodes`, `media_nodes_over_cap_rejected`). `im_service.rs` и `im_ops.rs` не менялись, claim идёт по уникальному списку (WR-03).

## Проверки

- `cargo test -p trackly-core --lib domain::im_doc`: 10/10.
- `cargo test -p trackly-app --test app_attachments im_attachments`: 14/14.
- `cargo test -p trackly-app --test app_server im_`: 181/181.
- fmt и clippy `-D warnings` для trackly-core и trackly-app: чисто.
- `pnpm --dir ui svelte-check`: 0 ошибок. Privacy-гейт в pre-commit: PASS.

## Отклонения от плана

**1. [Rule 1 - Bug] Кейс `rj-media-dup-id-inline`.** Он состоял из image+image с одним id и по новой схеме стал бы валидным. Второй узел заменён на `attachment`, и кейс остался отказным. Кейс `rj-media-dup-id` не менялся.

## Отложенное (вне области плана)

- `pnpm --dir ui lint` красный на шаге `check-chat-editor-schema --selftest`. Мутант «CR-02: дубль image внутри текста не снимается» больше не краснит гейт, потому что сервер теперь принимает повтор. Это ожидаемое следствие G-12. Гейт и клиентскую дедупликацию в `wireDoc.ts` переписывает план 49-33 (его задачи прямо называют этот мутант). Шаги lint после `check-chat-editor-schema` в этом прогоне не выполнялись и будут проверены после 49-33. До 49-33 `ui lint` остаётся красным.
- Живая проверка (Ctrl+C/Ctrl+V картинки внутри поля и отправка) этим планом не выполнялась. Она возможна только после клиентского плана 49-33.

## Self-Check: PASSED

Коммиты 5578d19d, 720fd00e, f1f751c2 найдены в git. Затронутые файлы на месте.
