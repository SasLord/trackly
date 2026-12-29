---
phase: 56-request-chat-im
plan: 14
subsystem: api
tags: [chat, requests, repairs, drafts]
requires:
  - phase: 56-07
    provides: "ImPublisher и адресаты заявки"
  - phase: 56-10
    provides: "закрытая заявка отвечает 403 на запись в чат"
  - phase: 56-13
    provides: "инвентарь мест вызова в im_changed_gate"
provides:
  - "request_chat::ensure_conversation_on: беседа в транзакции создания заявки"
  - "request_chat::clear_drafts_on: закрытие и удаление стирают черновики с файлами"
  - "ImPublisher::drafts_cleared: сигнал draft каждому владельцу после коммита"
  - "гейт request_status_write_gate"
affects: [56-15, 56-26, 56-36]
tech-stack:
  added: []
  patterns:
    - "смена статуса возвращает список стёртых черновиков, вызывающий обязан о них сообщить"
key-files:
  created:
    - crates/trackly-app/tests/request_chat_lifecycle.rs
    - crates/trackly-app/tests/request_status_write_gate.rs
  modified:
    - crates/trackly-infra/src/repos/request_chat.rs
    - crates/trackly-infra/src/repos/requests_sqlite.rs
    - crates/trackly-infra/src/repos/repairs_sqlite.rs
    - crates/trackly-app/src/services/request_service.rs
    - crates/trackly-app/src/services/repair_service.rs
    - crates/trackly-app/src/services/im_publish.rs
    - crates/trackly-app/src/context.rs
key-decisions:
  - "Адресаты сигнала при удалении заявки читаются до UPDATE: у удалённой чата уже нет"
  - "После удаления чат отвечает 404, как для чужой беседы, а не 403"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 14: жизнь беседы вместе с заявкой Summary

**Новая заявка получает беседу в своей транзакции, а закрытие или удаление любым путём стирает черновики всех пользователей вместе с файлами и сообщает об этом владельцам.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `7afd70b3` | создание беседы, стирание черновиков, сигналы, `RepairService::with_publisher` |
| 2 | `333b3aa1` | 16 тестов жизненного цикла, гейт с мутантами, строка реестра |

## Проверки

| Проверка | Итог |
|---|---|
| `trackly-infra --lib` | 181 прошёл |
| `infra_tests`: `request_chat`, `im_access`, `requests`, `repairs` | 116 прошли, 1 пропущен (`ignored`) |
| `app_chat` целиком (в нём `request_chat_lifecycle` - 16) | 166 прошли |
| `app_repairs` целиком | 142 прошли |
| `app_server`: `request`, `ad_register`, `tx_rollback` | 81 прошёл |
| `app_gates`: гейты плана, `chat_changed_gate`, `entities_changed_repairs` | 212 прошли |
| `tx_atomicity_gate` (в 4 потока, ради времени) | 13 прошли |
| clippy всего workspace `-D warnings`, `cargo fmt --check` | чисто |

Гейт краснеет на мутантах: новая запись в `requests` из сервиса (8 видов SQL), убранный `clear_drafts_on`
(3 места), создание без беседы (2 места), пропущенный список черновиков, сигнал пропущен или послан до коммита.

## Deviations from Plan

**1. После удаления заявки `im_send` отвечает 404, а не 403.** У удалённой заявки чата нет ни для кого, ответ тот
же, что для чужой беседы (правило `im_access`). На остальных путях - 403.

**2. Путей закрытия в тестах десять, а не семь.** Добавлены отклонение ремонта, отмена ремонта автором и
«Забрать из ремонта» с возвратом на рабочее место: последний тоже выполняет заявку.

**3. Стирание одного черновика делает `im_ops::discard_user_drafts_files_on`**: она уже удаляет строку и
файлы вместе. Внесена в `OPS_MUTATORS`.

**4. Правки вне списка файлов:** `im_publish.rs` (`drafts_cleared`, общий для двух сервисов) и
`entities_support/registry.rs` (строка для `with_publisher`).

**5. Коммит задачи 1 сам по себе красный по `entities_changed_gate`:** строки реестра для `with_publisher` в нём не
было, она пришла со вторым коммитом. На `333b3aa1` гейт зелёный.

**6. `tx_atomicity_gate.rs` и `request_access_signal_gate.rs` не менялись:** оба зелёные без правок.

## Для следующих планов

- Новый путь смены статуса заявки: взять список от `transition_in_tx` / `set_request_status_in_tx`, прочитать
  `cleared_drafts_on` в транзакции, после `.await` вызвать `publisher.drafts_cleared`; поднять `CLOSERS` в гейте.
- План 15: в `merge_into_open` источник закрывается после переноса сообщений, его черновики стираются там же;
  черновики цели не трогаются. Беседы обеих заявок существуют, если перенос прошёл.
- План 26: по кадру `draft` закрытой заявки клиент убирает текст. При удалении кадр приходит раньше `request_removed`.

## Не проверено

- Живое приложение: исчезновение текста на втором ПК (клиентская часть - план 26).
- Весь workspace тестов (план 36).
- Слепые зоны гейта: имя таблицы из переменной и запись триггером.
- Файлы стёртых черновиков на диске убирает проверка целостности хранилища; здесь проверены только строки.
- RCH-01 и RCH-13 не отмечены Complete: оставлены открытыми до следующих планов.

## Self-Check: PASSED

Созданные файлы и оба коммита на месте.
