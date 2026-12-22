---
phase: 52-uat-windows
plan: 02
subsystem: chat-moderation
tags: [dto, gates, link-proxy, contract]
requires: [52-01]
provides:
  - dto/chat_moderation.rs: serde-контракт 18 маршрутов chatmod_* (CHATMOD_ROUTES)
  - каркасы ImModerationService и http/chat_moderation::router()
  - гейты im_changed_gate / im_caller_active_gate / role_endpoint_matrix видят новые файлы
  - тест api_name_rejects_chatmod_routes (Link-прокси закрыт)
affects: [52-03, 52-04, 52-07]
key-files:
  created:
    - crates/trackly-app/src/dto/chat_moderation.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-app/src/http/chat_moderation.rs
  modified:
    - crates/trackly-app/src/dto/mod.rs
    - crates/trackly-app/src/services/mod.rs
    - crates/trackly-app/src/http/mod.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/link-app/src/api_proxy.rs
decisions:
  - "Контракт: via = browser|desktop плюс actorLabel (D-02); у chatmod_mode_set нет поля reason (D-03)"
  - "chatmod_deleted_list без режима, deleted_show и chatmod_conversations_list только в режиме (409 INVESTIGATION_OFF)"
  - "Гейты параметризованы парой (сервис, таблицы): числа im_service (publishing==17, TOTAL=32, CHECKED=31) не тронуты; TOTAL_MOD/CHECKED_MOD/PUBLISHING_MOD = 0 и растут планами 03, 04, 07, 09, 11, 13, 17"
metrics:
  tasks: 2
  completed: 2026-12-22
---

# Phase 52 Plan 02: контракт chatmod_* и инвентари до кода Summary

DTO-контракт 18 маршрутов модерации чата зафиксирован в одном файле, пустые каркасы сервиса и маршрутов подключены, гейты расширены на новые файлы до появления логики, Link-прокси закреплён тестом как закрытый для `chatmod_`.

## Commits

- 747e2339: DTO-контракт, каркасы ImModerationService и router()
- 96910374: расширение гейтов и тест прокси

## Что сделано

- `CHATMOD_ROUTES` (18 имён, ни одно не начинается с `im_`). DTO: ModeStateDto, ModeSetRequestDto (только enabled), журнал, удалённые, беседы расследования, ChatModMessageDto (deleted*, deletedBody), версии, комнаты, поиск людей, назначение Автора, архив/разархив.
- im_changed_gate: `SERVICE_MOD`, `VERDICTS_MOD`, `PUBLISHING_MOD`, общая `check_changed_with`; тесты покрытия, не-вакуумности и мутации «функция писателя без вердикта».
- im_caller_active_gate: структура `Inv` (INV_IM, INV_MOD), для модерации порядок `require_active_caller_on(` -> `require_mode(` -> данные; синтетические мутации (снятие caller-проверки, перестановка, режим после repo, новая функция без проверки).
- role_endpoint_matrix: `chat_moderation.rs` в источниках и тест `http_sources_list_covers_every_file_of_the_directory` (весь каталог src/http, освобождения с причиной).
- link-app: `api_name_rejects_chatmod_routes` (ровно один тест с таким именем).

## Проверка

- app_gates (im_changed_gate, im_caller_active_gate, entities_changed_gate): 104 passed.
- app_auth role_endpoint_matrix: 37 passed. link-app api_name_rejects_chatmod_routes: 1 passed.
- Мутации на реальных файлах (временно, откат подтверждён чистым git status): функция с caller без проверки в каркасе сервиса -> инвентарь краснеет; снятие include chat_moderation.rs -> тест каталога краснеет.
- fmt --check, clippy -D warnings (trackly-app, link-app, all-targets), check-privacy: зелёные.

## Deviations from Plan

**1. [Rule 1 - нюанс] Мутационное доказательство порядка вызовов на синтетическом исходнике.** Каркас пока пуст, поэтому проверки порядка (caller -> режим -> данные) доказаны на встроенной фикстуре в самом гейте; на реальном каркасе доказаны мутации инвентаря. Позиционные мутации на реальном коде появятся с планом 03.

Строка OUT_OF_SCOPE_WRITERS для entities_changed_gate не добавлялась (в каркасе нет writer.execute) — появится в плане 03.

## Checkpoints

Нет.

## Known Stubs

Каркасы ImModerationService и router() пустые намеренно; наполняются планами 03 и далее.

## Self-Check: PASSED

Файлы и коммиты 747e2339, 96910374 на месте.
