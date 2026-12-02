---
phase: 45-link
plan: 07
subsystem: link
tags: [link, updates, channels, migration, resolver]
requires: [45-03]
provides:
  - "V061: link_builds, link_channel_state, link_channel_assignments (user_version 61)"
  - "LinkBuildService: add_build, list_builds, assign_channel, members_list/member_add/member_remove, device_pin_stable/device_unpin_stable, resolve_target, resolve_many, record_check, blob_path_for, try_acquire_download"
  - "ctx.link_builds, LinkBuildDto, LinkTestMemberDto"
affects: [link, app-ctx]
key-files:
  created:
    - migrations/V061__link_builds.sql
    - crates/trackly-app/src/services/link_build_service.rs
    - crates/trackly-app/tests/link_build_service.rs
  modified:
    - crates/trackly-infra/tests/link_migration.rs
    - crates/trackly-app/src/services/mod.rs
    - crates/trackly-app/src/context.rs
    - crates/trackly-app/src/dto/link.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/entities_support/registry.rs
decisions:
  - "D-04: подпись проверяется первой, единственным вызовом link_proto::update::verify_descriptor по вшитым ключам; with_keys только для тестов"
  - "D-24: компьютер и пользователь делят одну таблицу назначений с PK (kind, subject_id); закрепление за stable и членство в test взаимоисключающи"
  - "affected_device_ids считается разностью снимков резолвера до/после внутри транзакции, поэтому не расходится с самим резолвером"
  - "ResolvedTarget не Serialize; в нём есть channel для админских нужд, наружу идёт только UpdateTarget (UPD-05)"
metrics:
  completed: 2026-12-02
  tasks: 3
requirements: [UPD-02, UPD-03, UPD-04, UPD-05, UPD-06]
---

# Phase 45 Plan 07: Серверное ядро сборок и каналов Summary

Миграция V061 и LinkBuildService: принимает только подписанные сборки, хранит блобы по sha256 рядом с БД, назначает и откатывает каналы stable/test, резолвит сборку устройства без раскрытия канала.

## Коммиты

- 2dd91c03: миграция V061 и тесты схемы
- 5b751ec0: LinkBuildService, DTO, подключение в AppCtx (поле добавлено во все 8 литералов AppCtx)
- 2bc92ba4: тесты сервиса (13) и запись в реестре областей гейта

## Проверки

- `cargo test -p trackly-infra --test infra_tests link_migration`: 7 зелёных (3 новых для V061; тесты V060 не менялись).
- `cargo test -p trackly-app --test app_server link_build_service::`: 13 зелёных; `--test app_gates`: 291 зелёный; clippy `-D warnings` и fmt чисты; check-privacy чист.
- user_version в тестовой БД = 61: лог показывает применённую V61, тест `v061_creates_build_tables_and_channel_rows` проверяет значение.
- Мутационная проверка подписи: якорь `verify_descriptor(` встречается в файле ровно один раз (grep -c = 1). Вызов заменён на `false && ...`: 1 тест из 13 покраснел (случай с чужой и изменённой подписью), 12 остались зелёными; исходник восстановлен, не коммитился.

## Deviations from Plan

**1. [Rule 3 - Blocking] Целевой тест-бинарник**
- Тесты схемы лежат в suite-бинарнике `infra_tests`, а не в отдельном `--test link_migration`; команды из плана скорректированы. Ожидания V060 (версия 60, `run_up_to(60)`) не менялись намеренно: они проверяют именно V060; добавлены отдельные тесты V061.

**2. [Rule 3 - Blocking] Поле ctx.link_builds в литералах AppCtx**
- 8 мест собирают AppCtx вручную (6 тестов и 2 health.rs); в каждое добавлено `link_builds` через `LinkBuildService::for_dir(...)` с несуществующим временным каталогом. Файлы тестов report_requests, specta_roundtrip, printers_admit, report_movements, templates_status, reports_period_required и два health.rs изменены только этим.

**3. [Rule 2 - Реестровый гейт] OUT_OF_SCOPE_WRITERS**
- `writer_owning_services_outside_scope_are_listed` краснел на новом файле; `link_build_service.rs` внесён в реестр с причиной (не меняет места, состав, устройства, картриджи, группы; сигнал LinkChanged).

**4. Сигнатуры**
- `blob_path_for` возвращает `Result<PathBuf, AppError>` (хэш проверяется хранилищем), а не `PathBuf`.
- Добавлены вспомогательные `for_dir` (каталог + вшитые ключи) и `begin_staging` (временный файл для HTTP-слоя плана 12). `AttachmentStore` остаётся `pub(crate)`.
- Проверка фактического размера принятого файла (`HashMismatch`) добавлена к проверке PE. Хэш содержимого повторно не считается: его вычисляет вызывающий HTTP-слой при потоковой записи.

## Требования

UPD-02..UPD-06 оставлены Pending: план доставляет сервисный слой; HTTP-маршруты (09, 12), реальные ключи (08), клиент (10) и интерфейс администратора (13, 14) закроют поведение целиком.

## Known Stubs

Нет. `UPDATE_PUBLIC_KEYS` по-прежнему пуст (план 08), поэтому в реальном AppCtx загрузка пока отвергает любую сборку; в тестах ключи подменяются через `with_keys`.

## Self-Check: PASSED

Файлы V061, link_build_service.rs, tests/link_build_service.rs существуют; коммиты 2dd91c03, 5b751ec0, 2bc92ba4 в журнале.
