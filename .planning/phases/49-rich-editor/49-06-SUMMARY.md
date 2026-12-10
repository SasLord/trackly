---
phase: 49-rich-editor
plan: 06
subsystem: im
tags: [reply-to, attachments, media-preview, visibility-window, d-06]
requires: [49-04]
provides:
  - "trackly_core::domain::im::media_preview + golden-фикстура scripts/fixtures/chat-preview/cases.json (18 кейсов) для JS-зеркала плана 13"
  - "ImMessageDto.replyTo (ImReplyToDto) и ImMessageDto.attachments[] (ImMessageAttachmentDto)"
  - "im_service::build_dtos_on: единый сборщик DTO для history, sync и ответа im_send"
  - "im_ops::attachments_of_messages_on: один IN-запрос на страницу"
affects: [49-13, 49-16]
key-files:
  created:
    - scripts/fixtures/chat-preview/cases.json
    - crates/trackly-app/tests/im_reply.rs
  modified:
    - crates/trackly-core/src/domain/im.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-app/tests/im_attachments.rs
    - crates/trackly-app/tests/suites/server.rs
    - packages/chat/src/types.ts
decisions:
  - "Оригинал цитаты виден, только если он в окне читателя: тот же диалог, seq в [lo, hi], rev <= max_rev; иначе available=false, seq=0, автор и текст None"
  - "Превью сайдбара без текста подставляется в копию строки в preview_last_on, БД не меняется"
metrics:
  tasks: 3
  commits: [7ad41ac3, 9ab8f79d, bd0ad3a2]
completed: 2026-12-10
---

# Phase 49 Plan 06: replyTo, attachments[] и превью без текста Summary

Сервер собирает цитату ответа и метаданные вложений по окну видимости читателя; сообщение без текста получает превью по правилу D-06 в цитате и в сайдбаре.

## Что сделано

- **media_preview (D-06):** «Изображение» для одной картинки, «Файл: имя» (имя усекается до 40 знаков с «…»), «N файл/файла/файлов» по русскому склонению. Правило закреплено фикстурой на 18 кейсов, Rust-тест читает её через include_str.
- **DTO и сборка:** все три пути выдачи (history, sync, ответ на отправку, в том числе replay) идут через `build_dtos_on`. Вложения - один запрос `IN (...)` на страницу вместе с видимыми оригиналами цитат. Литерал `ImMessageDto {` остался один - внутри `to_dto`.
- **Окно видимости (T-49-06-1):** оригинал вне окна даёт `available=false` без автора и текста; учтены left_seq и max_rev вышедшего участника.
- **Сайдбар:** `preview_last_on` для пустого body_text берёт `media_preview` по вложениям.
- **Тесты:** im_reply (5), im_attachments (+2). Мутация: убрано условие `o.seq >= w.lo_seq` - тест утечки краснеет; условие возвращено.

## Deviations from Plan

**1. [Rule 3 - Blocking] Нет ts-rs bindings для ImMessageDto**
- DTO im_* - обычный serde (в модуле сказано: Tauri-близнецов нет), генерации bindings нет. Типы добавлены вручную в `packages/chat/src/types.ts` (`ImReplyTo`, `ImMessageAttachment`, поля `replyTo`, `attachments` в `ImMessage`).

**2. [Rule 3] `hasThumb` без обращения к хранилищу**
- ImService не владеет файловым хранилищем, поэтому `hasThumb` = mime из списка фото (jpeg/png/webp/gif), как и в `AttachmentService::to_dto` без проверки наличия файла миниатюры.

**3. Тесты im_reply зарегистрированы в suite `app_server`**
- `autotests = false`, запуск: `cargo test -p trackly-app --test app_server im_reply`. im_attachments - в `app_attachments`.

## Проверка

- app_server (im_, 179 тестов), app_attachments (im_attachments, 11), app_gates (334) зелёные; clippy и fmt чисты; `pnpm --dir ui lint` и `svelte-check` без ошибок.

## Known Stubs

Нет.

## Self-Check: PASSED

Файлы и коммиты 7ad41ac3, 9ab8f79d, bd0ad3a2 существуют.
