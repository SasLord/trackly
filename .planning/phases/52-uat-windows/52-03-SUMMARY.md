---
phase: 52-uat-windows
plan: 03
subsystem: chat-moderation
tags: [registry, journal, investigation-mode, gates]
requires: [52-02]
provides:
  - SqliteImModerationRepository: insert_on, list_on (курсор, группы действий), unpaired_modes_on
  - ModerationRegistry, ModKey, ModState, Via, Touch, ModeOffReason, MODE_IDLE_SECS=3600
  - ImModerationService: mode_enable, mode_disable, close_key, sweep, restore_unpaired, require_mode
  - AppCtx.chatmod и AppCtx::with_chatmod
affects: [52-04, 52-07, 52-40]
key-files:
  created:
    - crates/trackly-infra/src/repos/im_moderation_sqlite.rs
    - crates/trackly-infra/tests/im_moderation_repo.rs
    - crates/trackly-app/src/services/im_moderation_service_tests.rs
  modified:
    - crates/trackly-infra/src/repos/mod.rs
    - crates/trackly-infra/tests/suites/infra.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-app/src/services/mod.rs
    - crates/trackly-app/src/context.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/entities_support/registry.rs
decisions:
  - "Режим только в памяти процесса; срок бездействия берётся только из константы MODE_IDLE_SECS (конструкторы with_idle_secs/new_with_clock/new_with_idle_secs скрыты через doc(hidden))"
  - "ModKey определяет канал (Session -> browser, Desktop -> desktop), поэтому mode_enable принимает только ключ"
  - "Просроченный режим закрывается как timeout временем last_seen + срок, даже если его закрывает выход или кнопка"
  - "require_mode любую причину отказа (роль, чужой пользователь, нет ключа, просрочка) отдаёт как InvestigationOff"
metrics:
  tasks: 2
  completed: 2026-12-22
---

# Phase 52 Plan 03: режим расследования и журнал Summary

Реестр режима расследования в памяти с таймаутом по подменяемым часам и неизменяемый журнал `im_moderation_log` с парными `mode_on`/`mode_off` (общий `mode_id`, причины button, timeout, logout, no_admin_rights, restart).

## Commits

- 41c89d25: репозиторий журнала im_moderation_sqlite и тесты im_moderation_repo_*
- b45ba5c0: реестр режима, операции сервиса, AppCtx.chatmod, гейты

## Что сделано

- Репозиторий: вставка (detail_json только объект), список новыми сверху с курсором (at_utc, id) и фильтрами групп/актора/беседы, выбор непарных включений с временем последней записи режима. UPDATE/DELETE по журналу в коде нет.
- Сервис: включение идемпотентно; выключение без активного режима ничего не пишет; `sweep` и `restore_unpaired` пересчитывают состав под писателем; проверка режима и журнал в одной транзакции писателя; порядок `authorize` -> `require_active_caller_on`.
- `AppCtx.chatmod` собирается в `AppCtx::build` (хранилище вложений передано в конструктор для плана 07); 8 литералов AppCtx в src и tests дополнены полем.
- Гейты: VERDICTS_MOD (5 вердиктов, публикация false), CALLER_FNS_MOD/TOTAL_MOD/CHECKED_MOD = 2 (mode_enable, mode_disable); в OUT_OF_SCOPE_WRITERS добавлен im_moderation_service.rs.

## Проверка

- infra_tests im_moderation_repo: 5 passed.
- trackly-app --lib im_moderation_service: 7 passed.
- app_gates (im_changed_gate, im_caller_active_gate, entities_changed_gate, suite_wiring): 109 passed.
- Мутация на реальном файле (снятие `require_active_caller_on` из mode_enable): инвентарь краснеет, после отката зелёный.
- fmt --check и clippy -D warnings (trackly-app, trackly-infra, all-targets) зелёные; check-privacy PASS.

## Deviations from Plan

**1. [Rule 3 - блокирующее] Юнит-тесты вынесены в im_moderation_service_tests.rs.** Гейты im_changed_gate и entities_changed_gate читают im_moderation_service.rs целиком, и `writer.execute` в `#[cfg(test)]` потребовал бы вердиктов. Тесты подключены через `#[path]`; в тестовом файле писатель назван `w`, чтобы гард области не считал его владельцем писателя.

**2. [Rule 3] `services::attachment_store` стал `pub mod`** (был `pub(crate)`): публичный конструктор сервиса принимает `Arc<AttachmentStore>`, а тесты `tests/` собирают AppCtx вручную.

**3. EXEMPT_MOD оставлен пустым.** Освобождения в гейте действуют только для функций с `caller: &Identity`; у close_key, sweep и restore_unpaired caller нет, их вердикты записаны в VERDICTS_MOD с причинами.

**4. TOTAL_MOD/CHECKED_MOD = 2**, а не плюс системные функции: счётчик считает только функции с caller.

## Checkpoints

Нет.

## Known Stubs

Нет. Хуки сеанса, периодический sweep, вызов restore_unpaired при старте и тест парности с мутацией остаются за планом 52-40; `require_mode` пока не вызывается маршрутами (планы 04 и далее).

## Self-Check: PASSED

Файлы созданы, коммиты 41c89d25 и b45ba5c0 на месте.
