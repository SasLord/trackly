---
phase: 56-request-chat-im
plan: 13
subsystem: api
tags: [chat, attachments, requests, media]
requires:
  - phase: 56-07
    provides: "ImPublisher и effect_at_on"
  - phase: 56-08
    provides: "фильтр событий по message_id"
  - phase: 56-12
    provides: "команды чата для десктопа"
provides:
  - "«Вложения» заявки включают файлы её чата, права на них - по правилам заявки"
  - "ImMessageAttachmentDto.deleted: отметка удалённого файла в сообщении"
  - "im_ops::touch_message_on: новый rev сообщения без правки"
affects: [56-15, 56-17, 56-24, 56-37]
tech-stack:
  added: []
  patterns:
    - "состав файлов сообщения заявки решает документ (у удалённого - последний живой снимок), а не deleted_by_user_id"
key-files:
  created:
    - crates/trackly-app/tests/request_chat_files.rs
    - crates/trackly-app/tests/request_chat_media.rs
  modified:
    - crates/trackly-app/src/services/attachment_service.rs
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/src/repos/attachments_sqlite.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/context.rs
    - packages/chat/src/types.ts
key-decisions:
  - "Файл, убранный правкой, отвечает 404 всем, включая Администратора вне режима; восстановить и стереть его нельзя"
  - "Сообщение с удалённым файлом можно править; переслать нельзя, пока файл не восстановлен или плитка не убрана"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 13: файлы сообщений заявки Summary

**Файлы чата заявки видны в её «Вложениях» и подчиняются её правам; удалённый оттуда файл помечен в сообщении, аудио и видео отдаются кусками в браузере и десктопе.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `4c7e44c3` | список, права, аудит с `message_id`, подъём `rev`, сигналы, гейты |
| 2 | `007d0386` | поле `deleted`, `request_chat_files.rs` (12 тестов) |
| 3 | `59a72ab2` | `request_chat_media.rs` (6 тестов) |

## Проверки

| Проверка | Итог |
|---|---|
| `app_chat` целиком | 150 прошли |
| `app_attachments`: `attachments_`, `im_`, `chat_media_range`, `chatmod_attachments` | 118 прошли |
| `app_server`: `im_`, `chatmod` | 481 прошёл |
| `trackly-infra`: наборы чата | 316 прошли, 1 пропущен (`ignored`) |
| `app_gates`: 11 гейтов плана | 193 прошли, тесты есть у каждого гейта |
| `export_bindings`, `check-chat-messages`, `svelte-check` в `ui` и `link-ui` | прошли, 0 ошибок |
| clippy всего workspace `-D warnings`, `cargo fmt --check` | чисто |

Мутационная проверка: без условия `deleted = 0` в снимке и без запрета копировать удалённый файл краснеют
соответственно `deleted_message_then_one_file_deleted_keeps_other` и `deleted_file_is_not_forwarded_and_not_quoted`.

## Deviations from Plan

**1. [Rule 1 - Bug] Сообщение с удалённым файлом нельзя было править**
- Документ ссылается на удалённый файл, и правка текста получала «вложение недоступно».
- `edit_message_on` теперь оставляет такую ссылку. Коммит задачи 1.

**2. [Rule 1 - Bug] Пересылка воскрешала удалённый файл**
- `copy_attachments_on` копирует и помеченные удалёнными строки: для вышедшего участника это верно, для заявки нет.
- Для заявки копируются только живые файлы, такая пересылка отклоняется («вложение недоступно»). Коммит задачи 1.

**3. Превью такого сообщения** (цитата, закреп) без текста - «Файл удалён»: иначе оно было бы пустым.

**4. Гейт `chat_audit_signal_inventory`** видит `notify_changed` как сигнал и проверяет все строки `DELEGATED`, а не
первую; вызов из функции без строки - падение. Добавлены мутации.

**5. Не менялись** `chat_media_range.rs`, `suites/attachments.rs`, `attachment_admin.rs`, `dto/attachment.rs` и `tx_atomicity_gate.rs`:
Range заявки проверяет новый файл, остальным правок не понадобилось. `ui/src/bindings.ts` в `.gitignore`.

**6. Запуск:** первый прогон гейтов среда увела в фон через 3 минуты, итог прочитан после завершения. Последний
прогон `tx_atomicity_gate` шёл в 4 потока, чтобы уложиться во время.

## Найдено, не исправлено

- **Старая запись аудита без `message_id`.** Если файл чата удалили из «Вложений» до обновления, а потом стёрли навсегда,
  старая запись «удалён файл» появится в ленте событий: фильтр узнавал её по строке файла. Найдено чтением кода.
- **`removedByEdit` в расследовании.** Файл, удалённый из «Вложений» заявки, там подписан как убранный правкой:
  признак берётся из `deleted_at_utc`. Касается планов модерации.
- **`repairs_link_scans`** принимает только файлы с родителем `request`, файл из чата откажет. В `ui/src` вызовов этой
  команды нет.

## Для следующих планов

- План 24: `deleted: true` приходит и для стёртого файла, тогда `name` и `mime` пустые. До плана 24 клиент плитку не рисует.
- План 15: заявка для аудита и сигнала берётся из беседы сообщения в транзакции, отдельного переноса файлов не нужно.
- Новое место, меняющее файл сообщения заявки, зовёт `touch_message_on` и вносится в `OPS_CALL_SITES`.

## Не проверено

- Живое приложение: воспроизведение в WebView и браузере. Тесты берут синтетические MP4 и MP3.
- Весь workspace тестов и полный `pnpm lint` (план 36).
- RCH-01 и RCH-09 не отмечены Complete: ими заняты следующие планы.

## Self-Check: PASSED

Созданные файлы и три коммита на месте.
