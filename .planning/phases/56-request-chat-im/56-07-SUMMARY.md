---
phase: 56-request-chat-im
plan: 07
subsystem: api
tags: [websocket, chat, requests, publisher, gate]
requires:
  - phase: 56-05
    provides: "request_chat_support, политики беседы заявки"
  - phase: 56-06
    provides: "WsEvent::RequestChatChanged, RequestChatState, RequestChatTyping"
provides:
  - "services::im_publish: ImPublisher (changed, state, typing, attachments_changed), StateScope"
  - "im_ops: RequestAudience, request_audience_on, effect_at_on; ImEffect.request"
  - "EditOutcome.files_changed, PurgeOutcome.had_files"
  - "with_publisher у ImService, ImModerationService, AuthService, RequestService"
affects: [56-08, 56-10, 56-18, 56-30, 56-31]
tech-stack:
  added: []
  patterns:
    - "Канал сигнала выбирает ImPublisher по ImEffect.request; прямой hub.publish запрещён гейтом"
key-files:
  created:
    - crates/trackly-app/src/services/im_publish.rs
    - crates/trackly-app/tests/request_chat_ws.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/src/repos/im_access.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-app/src/services/auth.rs
    - crates/trackly-app/src/services/request_service.rs
    - crates/trackly-app/src/services/mod.rs
    - crates/trackly-app/src/context.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_typing.rs
    - crates/trackly-app/tests/im_conv_access.rs
    - crates/trackly-app/tests/stand_moderation.rs
    - crates/trackly-app/tests/suites/chat.rs
key-decisions:
  - "Прочтение в заявке - одно событие read без владельца; просмотр упоминаний и реакций - с владельцем"
  - "Действия модерации уходят без actorUserId: участникам незачем знать, кто вмешался"
  - "У удалённой заявки и ad_register адресатов нет, сигнал не уходит ни в один канал"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 07: ImPublisher Summary

**Канал сигнала чата выбирается в одном месте: беседа заявки сигналит только через `WsEvent`, диалоги и комнаты - только через `ImHub`, как раньше.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `f9526331` | `ImPublisher`, адресаты заявки в `ImEffect` |
| 2 | `39da939c` | Все публикации четырёх сервисов через издателя |
| 3 | `4985a70a` | `request_chat_ws`, гейт единственного издателя |

## Что уходит в заявке

| Операция | Событие | Кому |
|---|---|---|
| отправка, правка, удаление, реакция, закреп, удаление и стирание модератором | `request_chat_changed` | всем с доступом |
| реакция на моё, её просмотр | `request_chat_state` `reaction` | владельцу |
| прочтение (курсор сдвинулся) | `request_chat_state` `read` без `userId`, одно | всем с доступом |
| просмотр упоминаний от правок | `request_chat_state` `read` с `userId` | владельцу |
| черновик, заглушение | `request_chat_state` `draft`, `mute` | владельцу |
| набор | `request_chat_typing` | всем с доступом, кроме пишущего |
| отправка с файлами, правка набора файлов, стирание с файлами | ещё `attachments_changed` | всем с доступом |

## Проверки

| Проверка | Итог |
|---|---|
| `--lib services::im_` (в нём `im_publish`) | 27 прошли, из них 3 новых |
| `app_chat` целиком | 76 прошли, из них `request_chat_ws::` 15 |
| `app_server`, фильтры `im_`, `chatmod_`, `stand_` | 481 прошёл |
| `app_attachments`, `im_attachments::` | 20 прошли |
| `app_gates`, 11 гейтов плана | 186 прошли, у каждого гейта есть `ok` |
| `infra_tests`, фильтр `im_` | 213 прошли |
| `cargo fmt --check`, clippy `--workspace --all-targets -D warnings` | чисто |
| `hub.publish` в `trackly-app/src` | только `im_publish.rs`, `im_hub.rs`, `presence_ticker.rs` |
| `with_im_hub` в `crates` | нет |

Мутанты гейта: каждый метод издателя до `.await` в обоих сервисах; прямая публикация в трёх файлах тремя
способами, в том числе через переменную с другим именем; адресаты заявки, прочитанные после получателей.

Разовая порча исходников, семь поломок (черновик без владельца, заглушение и набор мимо заявки, прочтение
с владельцем, отправка без сигнала вложений, эффект без адресатов, ложная смена файлов): каждую поймал
`request_chat_ws`.

## Deviations from Plan

1. **[Rule 3] Изменён `im_access.rs`, его нет в списке плана.** `request_parent_on` открыт для `im_ops`, чтобы
   не читать заявку вторым запросом.
2. **Правлены ожидания двух тестов о заявке:** `im_typing::reader_of_request_chat_gets_frames` и два теста
   `im_conv_access`. Они ждали сигнал заявки в `ImHub`, а план это запрещает. Ожидания для диалогов и комнат
   не менялись.
3. **Вместо литералов `ImEffect { … }` в сервисах - `im_ops::effect_at_on`:** адресатов заявки нельзя забыть.
   Литералов осталось два, оба там, где заявка невозможна.
4. **[Rule 2] Сигнал модерации без `actorUserId`:** иначе автор и участники узнали бы id Администратора.
5. `im_disable_paths_gate.rs` не менялся: текст вызова `publish_im_effects` прежний.
6. Между коммитами задач 2 и 3 `im_changed_gate` не запускался: он ещё искал старые метки.

## Для следующих планов

- Новая операция: в транзакции взять `im_ops::effect_at_on` или `request_audience_on`, после `.await` звать
  `self.publisher`. Забытый адресат отправит сигнал заявки в `ImHub`, гейт этого не видит: нужен тест по
  образцу `request_chat_ws` (`Watch::one`, `assert_event`).
- `StateScope` не содержит `Events`: его добавляет план, который заводит отметку прочтения событий.
- `AttachmentsChanged` слать через `publisher.attachments_changed`, а не из `im_service` напрямую.
- План 30 может удалять `chat_ws_fanout` и `chat_desktop_bridge`: их смысл, включая сигналы доступа и проверку
  `emit` в `main.rs`, есть в `request_chat_ws`.
- Стирание в удалённой заявке не сигналит: экран расследования обновляет себя сам по ответу.

## Не проверено

- Живое приложение и окно десктопа: клиенты новые события ещё не слушают, мост проверен функцией
  `desktop_event_visible`.
- Весь workspace тестов (план 36); `ui` и `packages` не менялись и не проверялись.
- RCH-01 не отмечен Complete: его ещё закрывают следующие планы.

## Self-Check: PASSED

Файлы и три коммита на месте.
