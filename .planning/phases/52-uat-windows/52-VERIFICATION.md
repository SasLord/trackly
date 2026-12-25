---
phase: 52-uat-windows
verified: 2026-12-25T04:30:00Z
status: passed
score: 4/4 must-haves verified
overrides_applied: 0
---

# Фаза 52: UAT Windows — отчёт верификации

**Цель фазы:** «Администратор модерирует чат подотчётно, а вся веха проверена живьём на доменных Windows-ПК.»
**Проверено:** 2026-12-25
**Статус:** passed
**Повторная верификация:** нет, первичная (прежнего VERIFICATION.md не было)

## Достижение цели

### Наблюдаемые истины (критерии успеха ROADMAP)

| # | Истина | Статус | Доказательство |
|---|--------|--------|----------------|
| 1 | Администратор видит удалённые сообщения и удаляет их навсегда вместе с вложениями; действия пишутся в журнал аудита (ADM-03) | ✓ VERIFIED | `im_moderation_service.rs`: `deleted_list` (только метаданные, без режима), `deleted_show` (`require_mode` + запись `deleted_show` в той же транзакции), `message_purge` (запись `message_purge` в той же транзакции; файлы удаляются после коммита при нуле ссылок на `content_hash`), `message_delete` (требует режим, запись `message_delete`). `im_ops::purge_message_on` удаляет версии (`im_message_revisions`), запись FTS и все строки `attachments` сообщения, обнуляет автора. UI: `DeletedTab.svelte` (Trackly и Link) вызывает `modApi.messagePurge`/`deletedShow`. Тесты `chatmod_purge*`, `chatmod_deleted_show`, `chatmod_admin_delete` зелёные. Живьём: B-17, B-21, B-30 пройдены |
| 2 | Режим расследования включается явно; открываются чужие диалоги и комнаты; чужие беседы помечены; каждый просмотр в аудите и не появляется в «Информации о сообщении»; в режиме виден журнал правок (ADM-04, ADM-05) | ✓ VERIFIED | `ModeRegistry::require_mode`: роль Admin, тот же пользователь, активный и непросроченный ключ, иначе `InvestigationOff` (409). `conversation_open` пишет `conv_open` в транзакции проверки режима; `message_info` строит «прочитали» по `im_members`, ничего не пишет в прочтения; `revisions` пишет `revisions_open` без текста. Пометки в UI: `FOREIGN_BADGE = 'Чужая беседа'`, промежуточный экран `OPEN_TITLE = 'Это чужая беседа.'`, баннер режима (`packages/chatmod/src/texts.ts`). Тесты `chatmod_mode*`, `chatmod_no_read_effect`, `chatmod_revisions`, `chatmod_link`, `chatmod_desktop` зелёные. Живьём: B-15, B-16, B-18, B-22, B-25, B-29, B-31, B-34, B-36 пройдены |
| 3 | Администратор назначает Автора комнаты или архивирует комнату (ADM-06) | ✓ VERIFIED | `author_assign`, `room_archive`, `room_unarchive` (у комнаты без Автора нужен `authorUserId`, иначе `AUTHOR_REQUIRED`), у каждого запись в журнал в той же транзакции. UI: `RoomsTab.svelte` и `AssignAuthorModal.svelte` в Trackly и Link. Тесты `chatmod_author_assign`, `chatmod_room_archive` зелёные. Живьём: B-19, B-20, B-32 пройдены |
| 4 | Сквозная живая проверка на доменном Windows-ПК и ПК вне домена пройдена; результаты записаны обезличенно | ✓ VERIFIED (с оговорками ниже) | `52-UAT-RESULTS.md` и `52-UAT.md` (status: complete): блок A — 18 из 24 пройдены, 6 сняты пользователем (A-14…A-18, A-23); блок B — 36 из 36. Источник — прямой ответ пользователя в чате 2026-12-25 «Весь чек-лист пройден», внесён оркестратором, а не исполнителем. Найденные при проверке замечания U-1/U-2 исправлены (`0cd94b82`) и перепроверены. В записях нет ФИО, имён ПК, адресов и отпечатков |

**Счёт:** 4/4 истины подтверждены

#### Оговорки к истине 4 (что живьём НЕ проверено в фазе 52)

- **Автообновление и откат (A-14…A-18):** сняты пользователем 2026-12-23 («обновление проверено в прошлых фазах»). Это подтверждается записью живой проверки фазы 45: `45-HUMAN-UAT.md` Task 3 — обновление 0.0.1 → 0.0.2 и откат на Windows пройдены (UPD-01, UPD-05, UPD-06). На сборках вехи 1.5.0-phase52 / Link 0.0.13 обновление и откат заново не прогонялись.
- **UPD-04 (компьютер важнее пользователя, A-23):** живым сценарием не проверялся ни в фазе 45, ни в фазе 52; в REQUIREMENTS.md честно оставлен Pending. В требования фазы 52 не входит.
- **Linux (D-23):** LNK-11 и Linux-часть DST-04 исключены решением D-23; пунктов в чек-листе нет; в REQUIREMENTS.md — Pending/Partial («код есть, вживую не проверено»).

Эти пункты не превращают истину 4 в FAILED: снятие сделано пользователем явно, а «автообновление и откат» имеют живое доказательство из фазы 45. Отдельный human_needed не ставится — запись живой проверки есть.

### Обязательные артефакты

| Артефакт | Назначение | Статус | Подробности |
|----------|------------|--------|-------------|
| `crates/trackly-app/src/http/chat_moderation.rs` | 18 маршрутов `/api/v1/chatmod_*` | ✓ VERIFIED | `router()` подключён в `http/mod.rs:270` (`.merge(chat_moderation::router())`) |
| `crates/trackly-app/src/services/im_moderation_service.rs` | Режим, журнал, все операции модерации | ✓ VERIFIED | 1860 строк, `authorize(ModerateChat)` (только Admin, `trackly-core/src/auth.rs`) + `require_mode` |
| `crates/trackly-infra/src/repos/im_ops.rs` (`purge_message_on`) | Безвозвратное стирание с вложениями | ✓ VERIFIED | удаляет версии, FTS, `attachments`; файлы — по нулю ссылок |
| `migrations/V072__im_moderation.sql`, `V074__im_moderation_via_link.sql` | Журнал модерации, канал Link | ✓ VERIFIED | присутствуют |
| `packages/chatmod/src/*` (`modApi.ts`, `texts.ts`, `ForeignFeedBody.svelte`, `RevisionsModal.svelte`, сторы) | Общий клиент модерации | ✓ VERIFIED | используется в `ui/src/features/link/moderation/*` и `link-ui/src/components/moderation/*` |
| `crates/link-app/src/api_proxy.rs` | Пропуск `chatmod_*` в Link по точному списку | ✓ VERIFIED | 18 имён; тесты `chatmod_allowed_matches_server_routes`, `api_name_rejects_other_chatmod_names` |
| `crates/trackly-app/src/specta_export.rs` | Команды Tauri для десктопа | ✓ VERIFIED | 38 упоминаний `chatmod` |

### Проверка ключевых связей

| От | К | Через | Статус |
|----|---|-------|--------|
| `DeletedTab.svelte` (Trackly, Link) | `chatmod_message_purge` / `chatmod_deleted_show` | `modApi.messagePurge` / `deletedShow` | ✓ WIRED |
| `foreignFeedStore.svelte.ts` | `chatmod_message_delete`, `chatmod_revisions` | `modApi` | ✓ WIRED |
| `OpenConversationCard.svelte` | `chatmod_conversation_open` | `modApi.conversationOpen` | ✓ WIRED |
| `RoomsTab.svelte` / `AssignAuthorModal.svelte` | `chatmod_room_archive` / `room_unarchive` / `author_assign` | `modApi` | ✓ WIRED |
| HTTP-обработчики | сервис модерации | `chatmod_cmds::build_*` | ✓ WIRED |
| Link-клиент | сервер | `api_proxy` по точному списку | ✓ WIRED |

### Поток данных (уровень 4)

| Артефакт | Данные | Источник | Реальные данные | Статус |
|----------|--------|----------|-----------------|--------|
| «Удалённые сообщения» | `rows` | `im_ops::deleted_list_on` (SQL по `im_messages`) | да | ✓ FLOWING |
| Журнал | `log_list` | `SqliteImModerationRepository` | да | ✓ FLOWING |
| Чужая лента | `history` / `conversation_open` | `im_*` на читателе/писателе | да | ✓ FLOWING |

### Поведенческие проверки (прогнаны верификатором)

| Поведение | Команда | Результат | Статус |
|-----------|---------|-----------|--------|
| Серверные тесты модерации | `cargo test -p trackly-app --test app_server chatmod_` | 72 passed, 0 failed | ✓ PASS |
| Ролевая матрица маршрутов | `cargo test -p trackly-app --test app_auth role_endpoint_matrix` | 56 passed, 0 failed | ✓ PASS |
| Пропуск Link | `cargo test -p link-app --lib api_proxy` | 4 passed | ✓ PASS |
| UI-гейт модерации Trackly | `node ui/scripts/check-chat-moderation.mjs` | PASS | ✓ PASS |
| UI-гейт модерации Link | `node link-ui/scripts/check-link-moderation.mjs` | PASS | ✓ PASS |

### Выполнение проб

Шаг 7c: проб `scripts/*/tests/probe-*.sh` для фазы не объявлено — пропущено.

### Покрытие требований

| Требование | Планы | Описание | Статус | Доказательство |
|------------|-------|----------|--------|----------------|
| ADM-03 | 52-01…, 15+ планов | Удалённые сообщения, стирание навсегда с вложениями, журнал | ✓ SATISFIED | истина 1 |
| ADM-04 | 52-01…, 7+ планов | Режим расследования, чужие беседы помечены, аудит, нет в «Информации» | ✓ SATISFIED | истина 2 |
| ADM-05 | 52-01…, совместно с ADM-04 | История правок в режиме | ✓ SATISFIED | истина 2 (`revisions`, `RevisionsModal.svelte`) |
| ADM-06 | 52-01…, 4+ плана | Назначение Автора, архив | ✓ SATISFIED | истина 3 |

Осиротевших требований нет: все четыре ID фазы есть во frontmatter планов. Планы дополнительно заявляют LNK-03/05/13, UPD-04, CHT-07…11, DST-01…06 (живая проверка вехи); их итог в REQUIREMENTS.md соответствует записи UAT: UPD-04 и LNK-11 — Pending, DST-04 — Partial (Linux), остальные Complete.

### Найденные антипаттерны

| Файл | Строка | Шаблон | Серьёзность | Влияние |
|------|--------|--------|-------------|---------|
| 195 файлов, изменённых фазой (crates, packages, ui/src, link-ui/src, migrations) | — | `TBD`/`FIXME`/`XXX` | — | не найдено |
| `deferred-items.md` | — | cargo-deny по расписанию красный (RUSTSEC на serde_json/yanked-версии) | ℹ️ Info | к цели фазы не относится; решить до релиза |
| `deferred-items.md` | — | ci-fast отменялся по timeout-minutes 45 (ci-full зелёный) | ℹ️ Info | инфраструктура CI |
| `deferred-items.md` | — | `check-chat-edit.mjs --selftest` терял якорь; eslint-замечания в `check-chat-moderation.mjs` | ℹ️ Info | гейты без `--selftest` зелёные; к ADM-03…06 не относится |

### Требуется проверка человеком

Нет. Живая часть закрыта записью `52-UAT-RESULTS.md` (ответ пользователя 2026-12-25); повторный опрос не требуется.

### Итог

Цель фазы достигнута. Модерация подотчётна в коде: каждое действие администратора проходит `authorize(ModerateChat)`; чтение чужого содержимого проходит `require_mode`; записи журнала (`deleted_show`, `message_purge`, `message_delete`, `conv_open`, `revisions_open`, `author_assign`, `room_archive`, `room_unarchive`, `mode_on/off`) делаются в той же транзакции, что и само действие. Всё связано с UI Trackly (браузер и десктоп) и Link и подтверждено тестами, которые верификатор прогнал сам.

Живая проверка вехи записана обезличенно, открытых дефектов нет. Что честно осталось непроверенным: автообновление и откат на сборках фазы 52 (сняты пользователем; живое доказательство есть из фазы 45), UPD-04 «компьютер важнее пользователя» (живьём не проверялся никогда), Linux (LNK-11, часть DST-04, исключено D-23). Всё это отражено в REQUIREMENTS.md как Pending/Partial, а не выдано за пройденное.

---

_Проверено: 2026-12-25T04:30:00Z_
_Верификатор: Claude (gsd-verifier)_
