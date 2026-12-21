# Phase 52: Модерация, расследование и сквозная UAT на Windows - Research

**Researched:** 2026-12-19
**Domain:** серверная модерация мессенджера (Rust/axum/rusqlite) + клиентские экраны (Svelte 5) + нагрузочный тест + живая проверка на Windows
**Confidence:** HIGH по коду (всё сверено с файлами и строками), MEDIUM по порогам нагрузки (предложены, не согласованы), LOW только там, где явно помечено `[ASSUMED]`

> Репозиторий публичный. В файле только вымышленные имена («Иванов И.И.», «Петров П.П.», «Сидорова А.В.»). Реальных данных организации нет; перед коммитом прогнать `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` (на HEAD сейчас PASS, 22 с).

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

**Режим расследования (ADM-04, ADM-05)**
- **D-01:** Режим действует **в пределах сеанса входа** (только в этом браузере) и выключается сам при выходе из учётной записи или **через 1 час без просмотров чужих бесед**. Проверяет режим сервер, а не только интерфейс. Перезапуск сервера режим не сохраняет.
- **D-02:** Режим **доступен и в десктопном Trackly** (пользователь изменил первоначальный ответ «только браузер»). Десктоп действует от системного «Администратора» (`users.is_system`), имени человека нет: в журнале такой источник подписан **«Администратор (десктоп)»**. Сеанс десктопа — до закрытия приложения, таймаут D-01 тот же. Раздел «Чат» в десктопе по-прежнему скрыт (CHT-11).
- **D-03:** Причина при включении **не спрашивается** — подтверждение ровно как в UI-SPEC §13.
- **D-04:** Удалённые сообщения в чужой ленте показываются **текстом и файлами прямо в ленте** с меткой «Удалено» и временем. Стёртых навсегда нет.

**Журнал модерации**
- **D-05:** Один просмотр = **одно нажатие «Открыть беседу»**: запись «кто, когда, какая беседа». Прокрутка и догрузка истории новых записей не создают.
- **D-06:** Отдельными записями пишутся: включение и выключение режима (в т.ч. автоматическое), открытие «Истории правок», скачивание файла из чужой беседы, «Показать» удалённое, удаление чужого сообщения, «Удалить навсегда», назначение Автора, архивирование и возврат из архива.
- **D-07:** Журнал читается в **четвёртой вкладке «Журнал»** внутри «Модерации»: таблица «Когда», «Кто», «Действие», «Беседа», только события модерации чата. **Дополнение к макету Фазы 46.**
- **D-08:** Записи хранятся **бессрочно**, удалить их из интерфейса или API нельзя никому. Текст сообщений в журнал **не пишется** (иначе «Удалить навсегда» оставит копию).

**Удалённые сообщения и стирание (ADM-03)**
- **D-09:** Список удалённых (беседа, автор, дата, число вложений) виден всегда; **«Показать» работает только при включённом режиме расследования** и пишется в журнал. Обхода режима нет: сервер без режима текст не отдаёт. **Уточнение макета** (там «Показать» доступно всегда).
- **D-10:** После «Удалить навсегда» **строка исчезает из ленты у всех**, заглушка «Сообщение удалено» не остаётся. Стираются текст, прежние версии (`im_message_revisions`) и файлы.
- **D-11:** Следствия D-10: цитата в ответах на стёртое показывает «Сообщение удалено» без перехода; сохранённая версия исчезает и у вышедших участников (стирание сильнее D-30 Фазы 50); исчезновение доходит до открытых клиентов на лету и до бывших офлайн при ресинке. Правило дописать в ADR 0003 рядом с форматом надгробия.
- **D-12:** Администратор может **удалить чужое неудалённое сообщение** — пункт «Удалить» в меню сообщения чужой ленты в режиме расследования, с подтверждением. Это обычное мягкое удаление: у участников «Сообщение удалено», сообщение попадает в «Удалённые», стирание навсегда — отдельный шаг. Работает и в архивной комнате, и в диалоге с отключённым (D-11 Фазы 50 администратора не ограничивает). **Дополнение к макету и к ADM-03.**
- **D-13:** Пересланные копии **не трогаются** (независимы, D-20 Фазы 50). В подтверждение «Удалить навсегда?» добавить фразу «Пересланные копии не удаляются».
- **D-14:** Стирание **по одному**, действие в строке с подтверждением. Массового выбора и автоочистки нет.

**Комнаты (ADM-06)**
- **D-15:** Автором можно назначить **любого активного пользователя**: в списке сначала участники, ниже остальные. Неучастник добавляется в комнату автоматически; в ленте две строки: «В комнату добавлен участник: …» и «Администратор назначил Автора: …» (D-06 Фазы 47). Прежний Автор остаётся участником. Отбор людей — по правилам D-07 Фазы 47 (без `is_system`, отключённых, удалённых).
- **D-16:** «Вернуть из архива» комнату без активных участников **сразу требует выбрать Автора**. Активной бесхозной комнаты не бывает. **Дополнение к макету.**
- **D-17:** В десктопном Trackly доступна **вся «Модерация»** (комнаты, стирание, журнал, расследование); подпись в журнале — по D-02.

**Долг вехи, входящий в фазу**
- **D-18:** Закрывается долг **чата (фазы 47–51), Link (фаза 44) и чата заявок (фаза 43)** — перечень `tech_debt` в `.planning/v1.5-MILESTONE-AUDIT.md` и незакрытые находки REVIEW этих фаз. Заметное: упоминание, добавленное правкой, не даёт счётчика (R-WR-04); «Копировать текст» не работает по HTTP (C-IN-02); поиск из 2 знаков (S-IN-04); «Все прочитали» у вышедшего; висящий результат поиска; S-WR-02, S-WR-04; GWR-01/03/04; WR-01…03 очереди чата заявок; W-1…W-4 Link; Nyquist-черновики 44 и 49; бумажные CHT-03/06. Каждую позицию планировщик сверяет с кодом: исправлена, берём или обоснованно переносим. Молча не терять.
- **D-19:** Исключения: U-WR-09 (тосты ОС) — принятое ограничение; атрибуция Twemoji и WR-02 фазы 41.7 — отдельные todo.

**Порядок приёмки и живая проверка**
- **D-20:** Экраны «Модерации» пользователь **смотрит в браузере на Mac до сборок для Windows** (отдельная остановка); замечания исправляются до сборок. Обязательно показать дополнения к макету: D-07, D-09, D-12, D-16.
- **D-21:** Сквозная проверка — **один новый чек-лист**: модерация + все отложенные пункты фаз 42, 44, 45, 45.1, 47, 48 из `.planning/v1.5-WINDOWS-UAT/` без повторов. Проверенное вживую в фазах 49–51 не перепроверяется. Сборки Trackly и Link — новые, из кода Фазы 52.
- **D-22:** В проверку входят: доменный ПК, ПК вне домена, установка по GPO, доверие к подписи, автовход, чат в Link и браузере, уведомления, автообновление, откат, приоритет назначения компьютеру (UPD-04), **RDS с двумя пользователями**, **автозапуск после перезагрузки**, **macOS (DMG)**, обрыв связи в Link с автоповтором (WARNING-1).
- **D-23:** **Linux не проверяется.** LNK-11 остаётся Pending и переносится как долг «код есть, вживую не проверено»; веху это не держит.
- **D-24:** Нагрузочный тест — на **300 одновременно подключённых** пользователей.

**Перенесено из прежних фаз (не переспрашивалось)**
- Вкладки, тексты, баннер на весь Trackly, промежуточный экран, метка «Чужая беседа», «остров» ДС Link, окно «История правок» — UI-SPEC Фазы 46 §13, §14.2, §15. «Создатель» → «Автор».
- Просмотр администратора не двигает прочтения и не виден в «Информации о сообщении» (ADM-04).
- Свои беседы администратора чужими не помечаются.

### Claude's Discretion
- Где хранить состояние режима и записи журнала (`audit_log` или своя таблица), если соблюдены D-01, D-02, D-08.
- Объём данных нагрузочного теста и пороги (ориентир PITFALLS: 50 000 сообщений; замер поиска, холодного открытия комнаты, доставки, размера БД, времени резервной копии).
- Как показывать в «Истории правок» вложения, убранные правкой.
- Постраничность и фильтры таблиц; обновляется ли чужая лента на лету.
- Порядок волн: долг и модерация до единой живой проверки.

### Deferred Ideas (OUT OF SCOPE)
- Общий экран журнала аудита по всему Trackly — отдельная фаза.
- Живая проверка Link на Linux (LNK-11) — долг после v1.5.
- Снятие системных уведомлений ОС при удалении и прочтении (U-WR-09).
- Reviewed todos (не берутся): `2026-11-21-wr02-multi-execute-transactional.md` (транзакции сервисов), `2026-12-14-twemoji-attribution-trackly.md` (атрибуция Twemoji).

**Не входит в фазу:** общий журнал аудита по всему Trackly; автоочистка и массовое стирание; снятие системных уведомлений ОС (U-WR-09); живая проверка на Linux.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| ADM-03 | Администратор видит удалённые сообщения и удаляет их навсегда вместе с вложениями; действия пишутся в журнал аудита | §F3 (стирание: надгробие `purged_at_utc`, таблицы, вложения по хэшу, доставка), §F2 (журнал), §F4 (удаление чужого, D-12) |
| ADM-04 | Администратор явно включает режим расследования; чужие беседы помечены; каждый просмотр в аудит; не виден в «Информации о сообщении» | §F1 (реестр режима, сеансы, десктоп), §F5 (путь чтения без членства и без прочтений), §F2 |
| ADM-05 | В режиме расследования администратор видит историю правок сообщения | §F5 (версии из `im_message_revisions`, дедупликация по `edited_at_utc`) |
| ADM-06 | Администратор назначает Автора комнаты или архивирует комнату | §F4 (assign / archive / unarchive, события участникам) |
</phase_requirements>

## Project Constraints (from CLAUDE.md)

- **Приватность данных — жёсткое условие.** Репозиторий публичный: ни реальных ФИО, названия организации, реквизитов, адресов, хостов, отпечатков в коде, тестах, фикстурах, `.planning/`-артефактах. В тестах только вымышленные имена. Результаты UAT — обезличенно («ФИО обрезалось», а не само ФИО). Проверять ДО коммита.
- **Стек фиксирован:** Rust + Tauri 2 + Svelte 5 + SCSS + SQLite (`rusqlite` + `refinery`, единственный писатель, WAL). Реальные версии смотреть в `Cargo.toml`, не в CLAUDE.md (память: расхождение rusqlite/refinery).
- **Portable:** ничего не пишется в `%APPDATA%` и системные пути; БД и конфиг рядом с exe.
- **Безопасность:** хэши паролей только argon2id; HTTPS в режиме сервера (rustls); сессии `tower-sessions` (cookie), не JWT.
- **Один писатель:** все записи через `WriterHandle`; Tauri-команды и axum-хендлеры — тонкие адаптеры над общим `build_*`/сервисом.
- **Язык UI и документов — русский.** Ответы пользователю — по-русски.
- **GSD-процесс:** правки репозитория только через GSD-команды; исполнители гоняют ровно один `cargo test` одновременно; сплошной прогон — раз на границе волны, в фоне (4,5–6 часов в плохой конфигурации, на ветке test-speed ~97 с; уточнить перед планированием).
- **UI-гейты — отдельные команды:** `pnpm lint` НЕ включает `svelte-check`; clippy и fmt отдельно (память `ui_gates_are_separate_commands`).
- **Нативный `<select>` запрещён** — только кастомный `Dropdown` (память `native_select_vs_custom_dropdown`; UI-SPEC §2 то же).

## Summary

Фаза укладывается в существующие механизмы без новых зависимостей. Серверное ядро (`ImService`, `im_ops`, `im_sqlite`) целиком построено на членстве; поэтому модерация — **новый параллельный путь** (`ImModerationService` + маршруты `chatmod_*`), а не ослабление проверок. Три решения определяют остальное: (1) состояние режима живёт **в памяти процесса** (реестр по ключу сеанса), а «парность включён/выключен» в журнале обеспечивается самим журналом (идентификатор активации `mode_id` + восстановление при старте); (2) журнал — **своя таблица** `im_moderation_log` с триггерами «только добавление» (миграция **V072**, ближайший свободный номер; V071 — последняя), а не `audit_log`; (3) «Удалить навсегда» реализуется как **надгробие с `purged_at_utc`** (колонка уже есть в V058), а не `DELETE` строки — иначе дельта-синхронизация по `rev` не может донести исчезновение до онлайн-клиентов и бывших офлайн.

Главный риск — не новая функциональность, а **гейты и инвентари, которые молча не увидят новый код**: `im_caller_active_gate` и `im_changed_gate` читают только `src/services/im_service.rs`; `role_endpoint_matrix` — статический список `include_str!` (новый `src/http/*.rs` туда не попадёт сам — это уже стоило WARNING-2); `link-app::api_proxy::api_name_allowed` пропускает любой маршрут с префиксом `im_` (поэтому новые маршруты называть **не** `im_*`); гейт D `im_changed_gate` требует снимок ревизии перед любой записью в `purged_at_utc`/`rev`, что противоречит стиранию (нужно явное освобождение + собственный под-гейт). Плюс десктоп: у `im_*` нет команд Tauri, `trackly-att` отдаёт файлы только по членству — нужны команды и ветка выдачи файла для режима расследования.

Долг D-18: из ~30 позиций реально открыты ~17 (таблица §F6); GWR-01/02/03/04, S-WR-04, CHT-11-остаток в `EmployeeLayout`, NSIS-путь 42 — уже исправлены или устарели (аудит местами отстал от кода). Нагрузочный тест — `#[ignore]`-тест на готовой оснастке `im_support` (+ `tokio-tungstenite` уже в dev-зависимостях), без новых пакетов. Живая UAT — один новый чек-лист из трёх файлов `.planning/v1.5-WINDOWS-UAT/` минус то, что покрыли UAT 49–51; пункты Linux (44 №18–19, 03 §7.2–7.3) исключены D-23.

**Primary recommendation:** строить в порядке «контракт и журнал → стирание (надгробие) → путь чтения/удаления/комнаты → клиенты и десктоп → долг → нагрузка/приватность → остановка D-20 в браузере → сборки и UAT»; каждый новый маршрут/сервис сразу вносить во все четыре гейта-инвентаря, а новые маршруты называть `chatmod_*`.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Решение «режим включён и не истёк» | API / Backend (реестр в памяти) | — | D-01: проверяет сервер; клиент только отображает и сверяется (UI-SPEC §5.1) |
| Журнал модерации (запись, чтение, неизменяемость) | Database / Storage (таблица + триггеры) | API / Backend | D-08: удалить нельзя никому — гарантия на уровне БД, не UI |
| Чтение чужой беседы, история правок, «Информация» | API / Backend | Browser/Client (остров `LkRoot`) | членство обходится только в сервисе модерации; клиент не знает прав |
| Стирание навсегда (тело, версии, файлы) | API / Backend + Database | File store (blob на диске) | атомарность строки/версий/вложений в одной транзакции писателя; файл — после коммита |
| Исчезновение стёртого у клиентов | API / Backend (rev + `im_changed`) | Browser/Client (`mergeMessages`) | доставка по существующему протоколу `im_sync`; клиент удаляет строку по флагу `purged` |
| Назначение Автора, архив, возврат | API / Backend (`im_ops`) | Browser/Client (модалки Trackly) | инвариант «ровно один Автор» держит UNIQUE-индекс и `im_ops` |
| Баннер режима, вкладки «Модерации», подтверждения | Browser/Client (ДС Trackly) | — | UI-SPEC §2, §5.1 |
| Открытая чужая лента | Browser/Client (остров ДС Link) | API | UI-SPEC §5.4 |
| Десктоп (Tauri) то же самое | Tauri-команды-адаптеры | API/Backend (общий сервис) | D-02/D-17: «один DTO, два транспорта», identity — `resolve_tauri_identity` |
| Выдача файла чужой беседы | API / Backend (`AttachmentService`, ветка режима) | `trackly-att` (десктоп), `GET /attachments/{id}/file` (LAN) | существующая выдача проверяет членство; нужен отдельный путь, не ослабление |
| Нагрузочный тест | Тестовый harness (Rust `#[ignore]`) | — | реальный `build_router` + `tokio-tungstenite`, как `im_ws_fanout.rs` |
| Сквозная UAT | Человек на Windows/RDS/macOS | CI (сборки workflow_dispatch) | не автоматизируема; чек-лист + обезличенная запись результатов |

## Standard Stack

### Core (всё уже в репозитории; новые внешние пакеты не нужны)

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `rusqlite` (bundled) | по `Cargo.toml` (в ADR 0003: 0.41 / SQLite 3.54.1) | реестр, журнал, стирание | единственный писатель, `WriterHandle.execute` `[VERIFIED: crates/trackly-app/src/services/im_service.rs:1171]` |
| `refinery` | по `Cargo.toml`, `embed_migrations!("../../migrations")` | миграция V072 (+V073 при долге) | `crates/trackly-infra/src/db/migrations.rs:17`; `crates/trackly-infra/build.rs` пересобирает крейт при новом `.sql` (память `embed_migrations_stale_build`) |
| `axum` 0.8 + `tower-sessions` 0.15 | `Cargo.toml:50` | маршруты `chatmod_*`, ключ сеанса | `session.id()` как ключ реестра `[ASSUMED: API tower-sessions 0.15 Session::id() -> Option<Id>; сверить компиляцией]` |
| `tokio` (+ `tokio::time::interval`) | workspace | чистильщик режима, нагрузочный тест | паттерн `supervisor.rs:36` |
| `tokio-tungstenite` 0.29 | dev-dependency `crates/trackly-app/Cargo.toml:127` | 300 WS-клиентов в нагрузочном тесте | уже используется `im_ws_fanout.rs` |
| `serde`/`serde_json` | workspace | DTO (обычный serde, без specta, как весь `dto/im.rs`) | `dto/im.rs:1-4` |

### Supporting

| Library | Purpose | When to Use |
|---------|---------|-------------|
| `specta` / `tauri_specta` | регистрация команд Tauri | новые команды `chatmod_*` в `collect_commands!` (`specta_export.rs:18`); типы запроса/ответа можно оставить `serde_json::Value`, чтобы не тащить specta на `ImMessageDto` `[ASSUMED]` |
| `tokio-util::CancellationToken` | остановка чистильщика | `ctx.shutdown` |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Своя таблица `im_moderation_log` | `audit_log` (V008) | `audit_log.entity_id NOT NULL`, нет колонок беседы/режима, `user_id` с FK; хранение «бессрочно и неудаляемо» нельзя повесить триггером на общую таблицу, которую пишут устройства, акты, вложения (в `chat_migration.rs:114` её очищают в тесте); фильтры журнала («Беседа», «Кто», группы действий) превращаются в `json_extract`. **Рекомендация — своя таблица.** |
| Надгробие `purged_at_utc` | `DELETE FROM im_messages` | `DELETE` не доносится дельтой (`messages_after_rev_on` ищет по `rev`); цитата на стёртое стала бы «недоступно», а не «удалено» (`build_dtos_on` ветка `None`). **Рекомендация — надгробие.** |
| Состояние режима в сессии `tower-sessions` | in-memory реестр | сессии лежат в SQLite (`rusqlite_session_store.rs`) и переживают перезапуск — нарушило бы D-01. **Реестр в памяти.** |

**Installation:** новых пакетов нет → `npm install` / `cargo add` не выполняются.

## Package Legitimacy Audit

Фаза не устанавливает внешних пакетов (ни crates, ни npm). `slopcheck` не запускался: проверять нечего. Если планировщик вдруг добавит зависимость (например, `hdrhistogram` для замеров), её нужно пройти по протоколу legitimacy gate и поставить за `checkpoint:human-verify`; **рекомендация — обойтись `std::time::Instant` и сортировкой выборки**, внешней библиотеки гистограмм не требуется.

| Package | Registry | Age | Downloads | Source Repo | slopcheck | Disposition |
|---------|----------|-----|-----------|-------------|-----------|-------------|
| — (новых нет) | — | — | — | — | — | — |

**Packages removed due to slopcheck [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none

## Architecture Patterns

### System Architecture Diagram

```
Браузер (LAN, cookie-сессия)                 Десктоп Trackly (Tauri)
 UI «Модерация» (ДС Trackly)                  те же экраны, apiCall → invoke(name)
 + остров LkRoot (чужая лента)                       │
        │ POST /api/v1/chatmod_*                     │ #[tauri::command] chatmod_*
        │ GET  /attachments/{id}/file                │ trackly-att://…/{id}/file
        ▼                                            ▼
 http/chat_moderation.rs ──session_identity──►  tauri_cmds/chat_moderation.rs ──resolve_tauri_identity──►
        │ ModActor { identity, via=Browser, key=session.id() }     ModActor { identity, via=Desktop, key="desktop" }
        └──────────────────────────────┬──────────────────────────────┘
                                       ▼
                     ImModerationService  (новый файл services/im_moderation_service.rs)
        ┌────────────┬───────────────┬─────────────────┬──────────────────────┐
        ▼            ▼               ▼                 ▼                      ▼
 ModerationRegistry  Журнал       Чтение чужого     Удаление/стирание     Комнаты
 (в памяти: ключ →   im_moderation_log  history/info/   delete_as_admin_on     assign_author_on
  {user, via, mode_id, (append-only,     revisions/     purge_message_on      archive_on / unarchive_on
  since, last_seen})  триггеры)          deleted-list   (tx писателя)         (im_ops)
        │ require_mode(): роль Admin → ключ найден → now-last_seen<3600, иначе InvestigationOff
        │            ▲ чистильщик (тик 60 с) + хук logout/flush + восстановление при старте
        ▼
 WriterHandle (единственный писатель) ── tx: изменение + строка журнала ── commit
        │                                                         │
        │ после commit: publish_effect(recipients = активные члены)│ после commit: удаление blob по хэшу, если ссылок 0
        ▼                                                         ▼
   ImHub → ws (im_changed rev) → клиенты участников        attachments/<hash> + thumbs
        ▼
 im_sync(rev-дельта): строка с purged=true → клиент выкидывает из ленты; история/ресинк-страница purged не содержит
```
Читатели-модераторы не подписаны на `ImHub` по чужим беседам: получатели сигналов — активные члены (`active_member_ids_on`), поэтому живого обновления чужой ленты нет (UI-SPEC §5.4: «Обновить»).

### Recommended Project Structure

```
migrations/V072__im_moderation.sql                      # журнал + триггеры (+ индексы); user_version = 72
crates/trackly-core/src/auth.rs                          # Action::ModerateChat (Admin only) + строка матрицы/тесты
crates/trackly-core/src/error.rs                         # AppError::InvestigationOff (409, код INVESTIGATION_OFF)
crates/trackly-core/src/domain/im.rs                     # ImSystemEvent::{AuthorAssignedByAdmin, RoomUnarchived}, коды журнала
crates/trackly-infra/src/repos/im_ops.rs                 # delete_message_as_admin_on, purge_message_on, assign_author_on, archive/unarchive_on
crates/trackly-infra/src/repos/im_moderation_sqlite.rs   # журнал: insert/list/filters/unpaired-modes
crates/trackly-app/src/services/im_moderation_service.rs # сервис + ModerationRegistry
crates/trackly-app/src/http/chat_moderation.rs           # маршруты chatmod_* (НЕ в im.rs и НЕ с префиксом im_)
crates/trackly-app/src/tauri_cmds/chat_moderation.rs     # команды-близнецы (D-02/D-17)
crates/trackly-app/src/dto/chat_moderation.rs
crates/trackly-app/tests/chatmod_*.rs                    # регистрируются в tests/suites/server.rs (autotests=false)
ui/src/features/link/moderation/                         # 4 вкладки + стор режима + чужая лента (UI-SPEC §2)
ui/src/features/layout/Layout.svelte                     # баннер режима (строка сетки)
packages/chat/src/…                                      # purged в mergeMessages, ветка messageMenu, copyText, режим «только чтение» компонентов
```

### Pattern 1: Реестр режима (в памяти) + журнал-как-источник-парности

**What:** `ModerationRegistry { Mutex<HashMap<ModKey, ModState>> }`, `ModKey = Session(String) | Desktop`; `ModState { actor_user_id, via, mode_id (uuid v4), since, last_seen }`. Включение: в одной транзакции писателя запись журнала `mode_on(mode_id)`, затем вставка в реестр. Любое выключение (кнопка, выход, таймаут, потеря роли, закрытие) — запись `mode_off(mode_id, reason)`.
**Парность после перезапуска:** при старте (`AppCtx::build`, до приёма запросов) `SELECT mode_id FROM im_moderation_log WHERE action='mode_on' AND mode_id NOT IN (SELECT mode_id … WHERE action='mode_off')` → для каждой пишется `mode_off(reason='restart')` с `at_utc = last известный at_utc записи по этому mode_id` (или `now`). Это закрывает и аварийное завершение, которое не пройдёт через `shutdown.rs` (граф. остановка только по Ctrl-C/`CancellationToken`, закрытие окна десктопа этим путём не идёт `[VERIFIED: shutdown.rs:12-24]`).
**When to use:** единственный способ выполнить D-01 («перезапуск режим не сохраняет») и UI-SPEC §6 («нет включения без выключения»).

### Pattern 2: Ключ сеанса и точки выключения

Ключ — `session.id()` `[ASSUMED]` (проверить `Option<Id>` в tower-sessions 0.15). Точки, где сеанс умирает и режим обязан закрыться:
- `build_auth_logout` → `session.flush()` (`http/auth.rs:246`) — перед flush вызвать `registry.close(key, Logout)`;
- `refresh_session_role` flush при расхождении эпохи/удалении (`http/mod.rs:80-99`) и смена роли (`:84`) — `close(…, NoAdminRights)`; гейт `require_mode` дополнительно сверяет `Identity.role == Admin` на каждом вызове;
- `establish_session` делает `flush()` + `cycle_id()` (`http/auth.rs:150-158`) — новый вход = новый id, старая запись закрывается чистильщиком по `last_seen` либо хуком;
- чистильщик (тик 60 с, рядом с `run_supervisor`, `supervisor.rs:36`): записи с `now - last_seen >= 3600` → `close(Timeout)` с `at_utc = last_seen + 3600`.

### Pattern 3: Один путь удаления, две обёртки

`im_ops::delete_message_on` (`im_ops.rs:1158`) проверяет `kind='text'` и `author == user_id`. Выделить ядро `delete_message_core_on(conn, conv, mid, deleted_by, now)` (снимок → `bump_last_seq_on` → затирание тела → FTS → упоминания → реакции → закреп); автор вызывает с проверкой владения, админ — без неё и без `require_can_write_on` (D-12: архив и отключённый собеседник не мешают). Тело `deleted_by_user_id = admin` даёт «удалил администратор» (`deleted_by <> author`).

### Pattern 4: Чужая лента — те же страницы, другое окно и другой DTO

`history_page_on(&tx, conv, &member_window(0, None), pointer, limit)` (`im_sqlite.rs:1580`) — окно «всё», без `advance_read_on`; `build_dtos_on` берёт `user_id = админ` (в чужой беседе он не автор → `is_own=false`, реакции `mine=false`). Для режима «показать удалённое» (D-04) добавить **отдельный DTO** `ChatModMessageDto = ImMessageDto + {deletedAtUtc, deletedByAdmin, deletedBody{bodyJson, bodyText, attachments}}`: текст берётся из **последнего живого снимка** (`im_message_revisions` с `deleted=0`, `MAX(rev)`), вложения — `attachments_of_docs_on(&[(mid, snapshot.body_json)])` (`im_ops.rs:745`, игнорирует `deleted_at_utc`, поэтому видит и убранные правкой). Не усложнять `to_dto`: обычный путь продолжает зачищать удалённое (`im_service.rs:72-85`).

### Anti-Patterns to Avoid
- **Проверять режим только в UI** — D-01/D-09 требуют серверной проверки; сервер без режима не отдаёт текст даже в «Показать».
- **Класть id чужой беседы в адрес** (UI-SPEC §2) и открывать ленту без промежуточного экрана.
- **Класть состояние режима в сессию `tower-sessions`** — переживёт перезапуск.
- **Писать маршруты в `src/http/im.rs` или называть `im_*`** — Link-прокси пропустит их администратору в Link (`api_proxy.rs:22-35`: любое имя `im_*` разрешено, остальное запрещено по умолчанию → `chatmod_*` закрыт автоматически; закрепить тестом).
- **Отвечать 403 на «режим выключен»** — общий `onForbidden` покажет тост «Недостаточно прав» (`packages/transport/src/client.ts:~108`); нужен отдельный статус/код (§F1).
- **Заводить `DELETE FROM im_messages`** для стирания — гейт D краснеет и доставка ломается (§F3).

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Новый seq/rev для надгробия и системных строк | свой счётчик | `repo.bump_last_seq_on` (`im_sqlite.rs:925`) | единый `UPDATE … RETURNING` на соединении писателя (D-04 Фазы 43) |
| Системные строки комнаты | ручной INSERT | `push_system_on` (`im_ops.rs:74`) + новые `ImSystemEvent` | текст готовит сервер, `SystemRow` рисует `bodyText` как есть — клиент не меняется (`SystemRow.svelte`) |
| Добавление участника (вставка/возврат, системная строка, метка «вас добавили», курсор) | копия цикла из `add_members_on` | вынести тело цикла (`im_ops.rs:276-340`) в `add_one_member_on` и вызвать из двух мест | иначе расхождение с CHT-06 (видит всю историю) и `added_notice` |
| Рассылка | прямые вызовы hub | `publish_effect(&ImEffect)` (`im_service.rs:1608`) только после `.await` писателя | позиционный гейт `im_changed_gate` |
| Подсчёт ссылок на blob | `COUNT` вручную | `count_by_hash_on(hash, None)` (`attachments_sqlite.rs:204`) + `store.remove_blob(hash)` (удаляет и превью, `attachment_store.rs:187`) | поведение как у `AttachmentService::purge` (`attachment_service.rs:934-983`): удаление файла только если ссылок 0, после коммита |
| Версии сообщения и файлы версий | собственный разбор | `im_message_revisions` + `attachments_of_docs_on` | уже используется окном вышедшего |
| Копирование текста | второй `navigator.clipboard` | `copyText` из `packages/chat/src/render/copyText.ts` (запасной путь `execCommand`) | закрывает C-IN-02 заодно |
| Нагрузочная оснастка | своя | `tests/im_support/mod.rs` (`build_ctx`, `seed_user`, `cookie`) + `serve()`/`connect()` из `im_ws_fanout.rs` | готовые куки и реальный WS |
| Резервная копия для замера | `cp` | `BackupService::backup_to_path` (`backup_service.rs:189`) | реальный `rusqlite::backup` |

**Key insight:** почти вся «новая» механика — композиция существующих `*_on`-функций под новой проверкой доступа; новое только состояние режима, журнал и стирание.

## Findings by Research Item (1–10)

### F1. Режим расследования: сеансы, гварды, десктоп

- **Сессии:** cookie-сессия `tower-sessions`, хранилище `RusqliteSessionStore` (в SQLite) `[VERIFIED: http/mod.rs:168-172, server/rusqlite_session_store.rs]`; `SessionIdentity{user_id, role}` в сессии, роль обновляется на каждом запросе `refresh_session_role` (`http/mod.rs:70-106`); `session_identity()` (`http/auth.rs:122`) — единственный extractor личности; отдельного extractor «админ» нет — роль проверяют сервисы (`authorize(&identity, &Action::…)`, `trackly-core/src/auth.rs:163`).
- **Новое право:** `Action::ModerateChat` (Admin only) — рядом с `ManageUsers` (`auth.rs:96-135`); не использовать `ManageUsers` повторно (grep-ность и отдельная строка матрицы).
- **Реестр:** `ctx.chatmod: Arc<ModerationRegistry>` в `AppCtx` (`context.rs:148-160`, рядом с `im`, `im_hub`). Где проверять: `ImModerationService::require_mode(actor)` вызывается **первой строкой** каждой операции чтения/удаления чужого (кроме `mode_get`, `mode_set`, `log_list`, списка «Удалённые»/«Комнаты»; последние и действия над комнатами/стиранием от режима **не зависят** — D-09, UI-SPEC §3/§4).
- **Что продлевает срок (`last_seen`):** открытие беседы, подгрузка истории, «Информация», «История правок», выдача файла, «Показать» (UI-SPEC §5.1 *[умолчание]*); список бесед и просто открытая лента — нет.
- **Выключен по таймауту/потере роли:** `require_mode` возвращает `AppError::InvestigationOff` → **новый вариант** (409, код `INVESTIGATION_OFF`): правки `error.rs:73+` (ручной `Serialize` и ручной `specta::Type`), `error_axum.rs:31-50`, TS `packages/transport/src/errors.ts`, гейт `check-transport-tauri` [C4] (сверка кодов с `error.rs`). 409, а не 403, чтобы `client.ts` не вызвал `onForbidden`. Файл `ui/src/main.ts` — обработчик: тост «Режим расследования выключен…» (UI-SPEC §5.1).
- **Автовыключение и журнал:** каждая точка закрытия (Pattern 2) пишет `mode_off` с причиной `button|timeout|logout|no_admin_rights|restart` в одной записи; при `timeout` время — `last_seen+3600`.
- **Десктоп (D-02/D-17):** у `im_*` команд Tauri нет — `http_route_parity.rs` держит это явными вердиктами `ROUTE_WITHOUT_CMD` (`im_send` … `im_emoji_use`, «в десктопе чат скрыт»). Для `chatmod_*` нужны **команды-близнецы** в `tauri_cmds/chat_moderation.rs` (зарегистрировать в `specta_export.rs:18` → перегенерируется `ui/src/bindings.ts` тестом `export_bindings`), иначе `http_route_parity` краснеет по обоим направлениям. Identity: `resolve_tauri_identity` (`tauri_cmds/users.rs:~35`): lock=OFF → `system_admin_identity()` (системный «Администратор», `services/auth.rs:2363`); lock=ON → `desktop_identity()` = **единственный настоящий админ, если он ровно один**, иначе системный (`services/auth.rs:2328`). **Следствие:** при включённой блокировке десктопа `actor_user_id` может быть реальным человеком, а D-02 требует подпись «Администратор (десктоп)» — подпись выводить из колонки `via='desktop'`, а не из `users.is_system` (см. Q3). `Identity.user_id == None` (`trusted_admin`, аварийный) — отказывать: журнал требует актёра.
- **Файлы чужих бесед:** `authorize_im` для `ImMessage` требует членства (`attachment_service.rs:242-286`: «администратор без членства не читает»), `open_for_read` отдаёт 404 скрытым/удалённым (`:595-604`). Десктоп читает через `trackly-att` (`attachments_protocol.rs:130-160`, `resolve_tauri_identity`, строгий парсер `/<id>/file|thumb`, `:26-45`), LAN — через `GET /api/v1/attachments/{id}/file` (`http/attachments.rs:265-336`). **Рекомендация:** оба `serve` при отказе членства и включённом режиме (`registry.is_active(key)` + роль Admin) вызывают новый `AttachmentService::open_for_moderation(id, kind)` (читает любой файл `parent_kind='im_message'`, включая удалённые и убранные правкой), **не трогая** `open_for_read`; для администратора без режима поведение прежнее (отказ). Просмотр картинки/превью `last_seen` продлевает; журнальная запись «Скачан файл» — отдельным явным вызовом (Q4).
- **WS/прочтения:** чужую беседу админ не читает через `im_sync` (список строится от членства, `im_service.rs:2640-2656`) и не подписывается на `ImHub` (`http/ws.rs:196`, получатели — активные члены). Прочтения двигают только `mark_read`/`advance_read_on` — новый путь их не вызывает. «Информация о сообщении» строится из `im_read_advances`/членов, админа-нечлена там нет **структурно** — закрепить тестом (до/после просмотра `im_read_advances` и `im_members.last_read_seq` не меняются).

### F2. Журнал: `audit_log` против своей таблицы

`audit_log` (V008): `entity_type, entity_id INTEGER NOT NULL, action, user_id REFERENCES users, before/after/payload_json, created_at_utc`; индексы V012 `(entity_type, entity_id, created_at_utc)` и `(user_id, created_at_utc)`; «hard-delete table», чистка «Phase 7» не реализована (в коде единственный `DELETE FROM audit_log` — тест `chat_migration.rs:114`). Чат заявок читает её слиянием (`chat_sqlite.rs:227,265`) — чужой `entity_type` не помешает, но фильтры вкладки «Журнал» и неизменяемость неудобны.

**Рекомендация — V072 (следующий свободный номер; последняя миграция `V071__link_notify_sound_set.sql`, `user_version = 71`):**
```sql
-- V072: журнал модерации чата (Phase 52, ADM-03..06). Только добавление: UPDATE/DELETE запрещены триггерами (D-08).
-- Без FK (как V058/V050: запись переживает удаление учётной записи и беседы). Текста сообщений и имён файлов нет.
CREATE TABLE im_moderation_log (
  id               INTEGER PRIMARY KEY AUTOINCREMENT,
  at_utc           INTEGER NOT NULL,
  actor_user_id    INTEGER NULL,
  via              TEXT    NOT NULL CHECK (via IN ('browser', 'desktop')),
  action           TEXT    NOT NULL,       -- mode_on, mode_off, conv_open, revisions_open, file_download, deleted_show,
                                           -- message_delete, message_purge, author_assign, room_archive, room_unarchive
  conversation_id  INTEGER NULL,
  mode_id          TEXT    NULL,           -- парность mode_on / mode_off
  detail_json      TEXT    NULL            -- причина выключения; created_at и author_user_id сообщения; target_user_id; БЕЗ текста и имён файлов
);
CREATE INDEX idx_im_moderation_log_at   ON im_moderation_log (at_utc DESC, id DESC);
CREATE INDEX idx_im_moderation_log_conv ON im_moderation_log (conversation_id, id DESC);
CREATE INDEX idx_im_moderation_log_mode ON im_moderation_log (mode_id);
CREATE TRIGGER trg_im_moderation_log_no_update BEFORE UPDATE ON im_moderation_log
  BEGIN SELECT RAISE(ABORT, 'im_moderation_log is append-only'); END;
CREATE TRIGGER trg_im_moderation_log_no_delete BEFORE DELETE ON im_moderation_log
  BEGIN SELECT RAISE(ABORT, 'im_moderation_log is append-only'); END;
PRAGMA user_version = 72;
```
`PRAGMA user_version = 72;` — **последняя строка обязательна** (иначе 10 красных в `ci-full`, память `migration_user_version_pragma`). Прецеденты триггеров в миграциях: V013, V016, V038, V043, V045, V064. Колонка «Беседа» в журнале — `LEFT JOIN im_conversations` на чтении (диалог → «A — B» по участникам, как в списке бесед); автор сообщения и время для строки «сообщение от … · автор: …» кладутся в `detail_json` **в момент записи**, потому что после стирания строка сообщения и автор обнулены. Тест миграции — по образцу `im_notify_migration.rs:167-188` (пара «файл, user_version») и `im_migration.rs`.

**Запись журнала — в той же транзакции писателя, что и действие** (стирание, удаление, комнаты, включение) — атомарно; «просмотры» — отдельная короткая транзакция. Запрет обновления/удаления проверять тестом (`UPDATE`/`DELETE` через writer → ошибка ABORT) и мутацией (снять триггер → тест краснеет).

### F3. «Удалить навсегда» (D-10, D-11, D-13, D-14)

Предусловие: стирать можно только уже удалённое (`deleted_at_utc IS NOT NULL`, `purged_at_utc IS NULL`). Вся операция — **одна транзакция писателя**, затем сигнал, затем файлы.

| Что | Таблица / место | Действие в `purge_message_on` |
|-----|-----------------|-------------------------------|
| Тело | `im_messages.body_json/body_text` | уже `EMPTY_DOC_JSON` / `''` после удаления (`im_ops.rs:1189-1194`); оставить |
| Метаданные | `author_user_id`, `client_msg_id`, `fwd_author_*`, `reply_to_id` | обнулить (`client_msg_id=NULL` освобождает `UNIQUE(conversation_id, author_user_id, client_msg_id)`); `kind` оставить `'text'` (фильтры `kind='text'` уже есть) |
| Надгробие | `im_messages.purged_at_utc = now`, `rev = bump_last_seq_on(conv)` | строка остаётся ради доставки; `seq` прежний |
| Версии | `im_message_revisions WHERE message_id=?` | `DELETE` (включая «сохранённые версии вышедших», D-11) |
| Поиск | `im_messages_fts` | `fts_delete_on` (уже снят при удалении; повторить для идемпотентности — требует гейт D) |
| Вложения | `attachments WHERE parent_kind='im_message' AND parent_id=?` | `DELETE` **всех** строк (и живых, и убранных правкой, `deleted_at_utc IS NOT NULL`); по каждому `content_hash` после `DELETE` — `count_by_hash_on(hash, None)==0` → после коммита `store.remove_blob(hash)` (удаляет и `thumbs/`) |
| Пересланные копии | `attachments` с тем же `content_hash`, свои строки (`copy_attachments_on`, `im_ops.rs:1426`) | **не трогаются**; blob остаётся, пока есть хотя бы одна ссылка — D-13 выполняется автоматически |
| Цитаты | `im_messages.reply_to_id` других сообщений | не менять; `visible_original` (`im_service.rs:225`) возвращает строку-надгробие, `build_dtos_on` даёт `ImReplyToDto{deleted:true, available:false}` — клиентская ветка `reply.deleted` уже есть (UI-SPEC §3.1) |
| Закреп, упоминания, реакции, непрочитанные реакции | `pinned_message_id`, `im_mentions`, `im_reactions`, `im_reaction_unread` | уже очищены при удалении (`im_ops.rs:1195-1219`) |
| Счётчики непрочитанного | `unread_count_on`/`unread_mention_count_on` (`im_sqlite.rs:548-588`) | уже исключают удалённые (`deleted_at_utc IS NULL`) — стирание ничего не меняет |
| Превью последнего | `preview_last_on` (`im_service.rs:559`) | добавить `purged_at_utc IS NULL` («предыдущее неисчезнувшее», UI-SPEC §3.1) |
| Журнал | `im_moderation_log` | `message_purge` с `{msg_created_at, msg_author_user_id}` в `detail_json` |

**Чтения, где надгробие обязано быть отфильтровано** (добавить `AND purged_at_utc IS NULL`): `messages_last_page_on` (`im_sqlite.rs:1501`), `messages_window_on` (1478), `history_page_on` (1580) и `history_exists_on`/`history_range_on` (1526/1551, иначе `hasOlder` врёт), `left_view_*` (1705-1790: у вышедшего снимок исчезает), `search_*` (FTS уже пуст), `pinned_of_on`, `attention_for_page_on`. **Где оно обязано остаться видимым:** `messages_after_rev_on` (1447), `count_after_rev_on` (1808), `last_rev_on` (592) — это дельта по `rev`. В DTO добавить `purged: bool` (поле в `ImMessageRow`, `MSG_COLS` `im_sqlite.rs:117`, `ImMessageDto`, **golden-фикстура** `ui/scripts/fixtures/chat-messages/dto-visibility.json` и `im_dto_golden.rs`); у надгробия в дельте `deleted:true, purged:true`, пустое тело.

**Доставка:**
- Онлайн: `publish_effect` с `recipients = active_member_ids_on(conv)` (получатели — по членству, `im_service.rs:1608`); клиент по `im_changed` делает `im_sync` (`messages.svelte.ts:402`, независимо от `rev`, ADR §7).
- Офлайн/ресинк: дельта `rev > cursor` приносит надгробие; если дельта больше `SYNC_RELOAD_THRESHOLD` (200) — `reload=true` и **страница истории без надгробий** (клиент заменяет окно целиком, `messages.svelte.ts:358-363`). Вышедшему участнику дельта идёт через `left_view_*`: надгробие в нём должно приходить с `purged:true`, а не молча отфильтровываться, иначе вышедший с окном `rev ≤ left_seq` не узнает (D-11) — **этот случай нужен отдельный тест** (проверить, что строка с `rev > left_seq` не отдаётся: окно вышедшего режет по `rev`, а замороженное сообщение «подменяется снимком»; после стирания снимка нет → строка выпадает из его окна при следующей полной загрузке, а в онлайн-дельте он её и не получает; допустимо и достаточно, но тест нужен).
- **Клиент:** `mergeMessages` (`packages/chat/src/policies/merge.ts`) удаляет `purged`; `mergeAccepted/dropDeletedReply` (`messages.svelte.ts:128-150`) — снять ответ/правку/«Информацию»/результат поиска; ленты уведомителя Link — трактовать как удаление (`deleted` уже true). Скролл-якорь при удалении **выше** видимой области (UI-SPEC §3.1) — отдельная работа: сейчас якорь есть только для догрузки вверх (WR-15 Фазы 48).
- **Старые клиенты** (развёрнутые Link ≤ 0.0.8): неизвестное поле `purged` игнорируется (`isMessage` проверяет только `id/seq/rev`, `messages.svelte.ts:101-104`), строка остаётся заглушкой «Сообщение удалено» до перезагрузки ленты, после чего пропадает — деградация приемлема, зафиксировать в ADR 0003.
- **Seq-дыры:** `lowestSeq > 1 → hasOlder` при `reload` (`messages.svelte.ts:360`): если стёрто первое сообщение комнаты, клиент один раз запросит пустую страницу выше — безвредно.

**Гейты:** `im_changed_gate.rs` — (1) гейт D (`check_revisions`, `:585-683`) краснит любой `UPDATE im_messages SET … purged_at_utc/rev` без `snapshot_message_revision_on(` ДО записи и `DELETE FROM im_messages` без `fts_delete_on(` ПОСЛЕ → нужны запись в `REVISION_EXEMPT` (`:230`, ровно одно место, причина «стирание: единственный писатель, удаляющий историю») **плюс собственный под-гейт**: внутри `purge_message_on` обязательны `DELETE FROM im_message_revisions` и `fts_delete_on(`, а `snapshot_message_revision_on(` отсутствует (иначе «хак» со снимком-перед-удалением проходит гейт, но бессмыслен); (2) `OPS_MUTATORS` (`:141`) и `OPS_CALL_SITES` (`:166`) — внести `delete_message_as_admin_on`, `purge_message_on`, `assign_author_on`, `archive_room_on`, `unarchive_room_on` с местом вызова; (3) `VERDICTS` (`:32`) читается только из `im_service.rs` → **расширить гейт на список файлов** (`SERVICES: &[&str]`), иначе новый сервис вне охвата; (4) `REPO_MUTATORS`/`REPO_CALLERS` (`:197-219`) — разрешить вызовы из нового файла. Мутационные доказательства по образцу существующих (якорь должен быть уникальным, память `mutation_test_anchor_must_be_unique`).

### F4. Удаление чужого, Автор, архив

- **Удаление (D-12):** см. Pattern 3; публикация сигнала членам после коммита; тот же `im_changed`-вердикт «публикует». Журнал: `message_delete`.
- **Назначить Автора (D-15), `assign_author_on(conn, admin_actor_id, conv, target, now)`:** условия — `kind='room'`, не в архиве, `is_eligible_user_on(target)` (`im_ops.rs:41`, отсекает `is_system`, отключённых, удалённых). Шаги в порядке (UNIQUE-индекс `uq_im_members_one_creator` V063 допускает одного действующего Автора, **сначала понижать**): (1) если цель не активный член — `add_one_member_on` (insert или `rejoin_member_on`, `MemberAdded`, `added_notice_insert_on`, курсор, `record_system_cursor_on`) — первая системная строка «В комнату добавлен участник: …»; (2) понизить текущего Автора до `member` (`set_member_role_on`, `im_sqlite.rs:415`) — он остаётся участником; (3) повысить цель; (4) `push_system_on(ImSystemEvent::AuthorAssignedByAdmin, Some(admin_id), Some(target))` — «Администратор назначил Автора: {ФИО}» (UI-SPEC O-12; **новый вариант enum**: `code()`, `system_text()`, юнит-тест `system_text_d06`, `im.rs:176-216`); (5) `effect_on(conn, conv)` — получатели = активные члены **после** изменения (включая нового). Актёр-админ не член → сигнала не получает (и не должен). Журнал `author_assign{target_user_id}`.
- **Архив:** уже есть `set_archived_on` (`im_sqlite.rs:399`) и системная строка `RoomArchived` (`archive_if_empty_on`, `im_ops.rs:378`, только для пустой комнаты). Нужен `archive_room_on` для непустой: `kind='room'`, не в архиве → `set_archived_on` + `RoomArchived` + effect. Идемпотентно: повторное архивирование = «Состояние комнаты изменилось» (409 → UI-SPEC §4.2 тост).
- **Вернуть из архива:** `unset_archived_on` (UPDATE `archived_at_utc = NULL`; в `REPO_MUTATORS` добавить) + новая системная строка `RoomUnarchived` «Комната возвращена из архива». Правило D-16: если в комнате **нет действующего Автора** — обязателен `authorUserId` (сервер отвечает `Validation`/спец-кодом «нужен Автор», UI открывает ту же модалку, UI-SPEC §4.2); выбор Автора = `assign_author_on` без архивной проверки внутри той же транзакции. Рекомендация к Q5: условие «нет действующего Автора» (надмножество «нет активных участников») — иначе возможна активная бесхозная комната: участники в архивной комнате могут выйти (`leave_on` архив не проверяет, `im_ops.rs:429-452`), а Автор — выйти раньше админа.
- **События участникам:** все три операции возвращают `ImEffect` и публикуются `publish_effect` после коммита; клиенты получают системные строки через `im_sync` обычным путём (клиент не меняется). `im_hide`/скрытая беседа у вышедшего: после возврата в комнату `rejoin_member_on` сбрасывает скрытие (ADR §Дополнения 48).
- **Система `is_system`:** актёр-админ может быть системным пользователем десктопа; `push_system_on` пишет `actor` как есть (без членства).

### F5. Чтение чужой беседы: что именно добавить

Операции сервиса (все `require_mode` + `require_active_caller_on(admin)`, **кроме** списков): `conversations_list(search, kind, cursor)` (последнее сообщение — **только дата/время**, O-11; участники — первые три ФИО + «и ещё N»; метка «чужая» = админ не активный член), `conversation_open(conv)` (журнал `conv_open`, возвращает сводку + участников полным списком + первую страницу), `history(conv, pointer, limit)` (без журнала, продлевает `last_seen`), `message_info(conv, mid)`, `revisions(conv, mid)` (журнал `revisions_open`), `deleted_list(search, cursor)` и `deleted_show(mid)` (журнал `deleted_show`; **только в режиме**), `log_list(filters, cursor)`.
- **История правок (ADM-05):** версии = текущая строка (если не удалена) либо последний живой снимок (если удалена) + более ранние снимки. Снимок делается на **каждый** бамп `rev` (в том числе реакции/закреп, `ADR §Дополнения 50 п.2`), поэтому одинаковые тела повторяются → **дедуплицировать по `edited_at_utc`** (`NULL` = исходный текст, его время — `created_at_utc`). Вложения версии — `attachments_of_docs_on`; «Убрано при правке» = id есть в предыдущей (более старой) версии и нет в следующей (UI-SPEC §5.6 *[решение]*).
- **Пагинация списков:** серверная, по 50, курсор по `(at_utc|last_message_at, id)` — шаблон `ui/src/lib/components/Table.svelte` + «Показано N из M» (UI-SPEC §2).
- **Реакции и закреп в чужой ленте** — только чтение (`interactive=false`); `pinned` плашка из `pinned_of_on`.
- **DTO golden:** новый `ChatModMessageDto` держать в отдельной фикстуре (не ломать `dto-visibility.json`) либо расширить ту же с `purged`.

### F6. Долг D-18: сверка с кодом

Статусы — по текущему коду (HEAD `c4423615`). «take» = брать в фазу, «defer» = переносить с причиной. Размеры: S ≤ 1 час/один файл, M — несколько файлов + гейт, L — миграция/клиент/сервер.

| id | Где | Статус сейчас | Рекомендация | Размер |
|----|-----|---------------|--------------|--------|
| 43-WR-01 | `ui/src/features/requests/chat/RequestChat.svelte:321-333` (`onToDraft`) | **open**: запись снимается до проверки `draft.requestId`, нет гарда `canPost`; пузырь на закрытой заявке без блокировки кнопок | take; гейт `check-chat-pending-behavior` + кейс | S |
| 43-WR-02 | `ChatComposer.svelte:154,174,181,210` | **open**: `sentChipIds` считается ПОСЛЕ цикла загрузки (`:174`) | take: один снимок `[...draft.chips]` до цикла | S |
| 43-WR-03 | `pendingStore.svelte.ts:123` (`reconcileWithFeed` только из `load()`) | **open**: нет `seenByRequest`, двойник «Не отправлено» достижим | take: помнить id ленты по заявке, сверять при переходе в `failed` | S–M |
| 43-IN-04…08 | V058 `kind DEFAULT 'user'`, `messages_window_on` только в тестах, двойной `refreshUnread`, `subscribe` до `on_upgrade` | open (info) | defer: без пользовательского эффекта | — |
| 44-W-1 | серверные пути обновления не берутся из `link_proto` (`link-proto/src/update.rs:10` только на клиенте), контрактного теста против `build_router` нет | **open (частично)** | take: сервер использует константы + тест «клиентские пути отвечают на `build_router`» | M |
| 44-W-2 | `link-app/src/ws_client.rs:264-275` не сверяет `protocol` из hello (`ws.rs:307`) | **open** | take: при несовпадении версии — состояние «обновите Link» (поведение согласовать, Q7) | S–M |
| 44-W-3 | `http/link.rs:436-462` `handler_device_status` проверяет устройство, не пользователя | **open** (смягчено `session_epoch`, V064) | take: учесть `is_active` владельца входа либо зафиксировать «намеренно» и закрыть | S |
| 44-W-4 | HTTP Link идёт через системный прокси, WS — напрямую (в `link-app` нет `no_proxy`) | **open** | take: единая политика `no_proxy()` для LAN-клиента (Q8) | S |
| 44-VALIDATION | `44-VALIDATION.md: status: draft` (`nyquist_compliant: true`) | open (бумага) | take: привести статус при закрытии | S |
| 47-CHT-03/06 | ни один SUMMARY фазы 47 не заявляет в `requirements-completed` | open (бумага; REQUIREMENTS уже `[x]`) | take: дописать в нужный SUMMARY | S |
| 47-GWR-01 | ADR 0003 §7 «сигнал … независимо от `rev`», клиент `onFrame` перечитывает всегда | **fixed** (`adr:65`, `messages.svelte.ts:402`) | закрыть без работ | — |
| 47-GWR-02 | `users.session_epoch` V064 | **fixed** | закрыть | — |
| 47-GWR-03/04 | `strip_spoofing`, `is_hidden_text_char` (`im_doc.rs:150-159,214`), `im.rs:137`, JS-зеркало `docSchema.ts:356`, тест `im_text_hygiene.rs` | **fixed** | закрыть | — |
| 47-GIN-01 | системный «Администратор» может открыть диалог (`im_ops.rs` ~224) | не проверено в этой сессии | проверить вместе с новой работой над identity десктопа | S |
| 48-IN-03 | «Вас исключили» для добровольно вышедшего | open: текст заморожен UI-SPEC | defer: нужен новый раунд согласования текста | S+решение |
| 48-IN-04 (сервер) | исключение состоящих в `im_people_search` | open | defer: меняет контракт | M |
| 48-frozen tab | замороженная вкладка не отвечает по BroadcastChannel | accepted residual | defer: принято | — |
| 48-CHT-11 остаток | `EmployeeLayout.svelte:189` — теперь `{#if !isTauri}` | **fixed**; `routes.ts:50` `'/chat'` без гарда, но недостижим (пункта нет) | закрыть; по желанию гард в `routes.ts` | S |
| 49-Nyquist | `49-VALIDATION.md` draft, `nyquist_compliant: false` | open | take: `/gsd-validate-phase 49` (команда, не код) | S |
| 49-бандл эмодзи +135 КБ | принято | accepted | defer (атрибуция Twemoji — D-19) | — |
| 49-R-17a / WR-07 | причина не найдена, вживую не воспроизводится (49-28-SUMMARY) | open (нет повода) | defer: записать «не воспроизведено» | — |
| 50-S-WR-02 | `im_ops.rs record_system_cursor_on`: участник, поставленный системой, числится «прочитавшим с неизвестным временем»; полное решение — новая колонка | **partial** | take вместе с V073 (колонка `im_read_advances.synthetic`) либо defer (косметика «Информации»); решить с R-WR-04 | M |
| 50-S-WR-04 | `forward_copy_on` сверяет подпись, текст и число файлов (`im_ops.rs:1488-1507`), тест `im_forward_replay_requires_copy_of_the_same_source` | **fixed** (аудит устарел) | закрыть | — |
| 50-S-IN-04 | `has_more` по числу совпадений, не по упору в `SEARCH_SHORT_SCAN_MAX` (`im_sqlite.rs:~1076`, `im_service.rs:2054`) | **open** | take: `has_more=true`, если скан упёрся в потолок | S |
| 50-C-IN-02 | `MessageGroup.svelte:122-131` зовёт `navigator.clipboard` напрямую; рабочий `render/copyText.ts` не используется | **open** | take: заменить на `copyText` (нужно и чужой ленте) | S |
| 50-«Все прочитали» у вышедшего | `MessageInfoModal.svelte:87` (у DTO нет признака «вышел») | **open** | take: флаг `frozen` в `ImMessageInfoDto` (сервер знает `frozen_at`, `im_service.rs:1904`), текст «Нет данных после выхода» | S |
| 50-висящий результат поиска | `messageSearch.svelte.ts` сбрасывается только по `registerUserScopedReset` и очистке | **не воспроизведено чтением** | take: сначала воспроизвести; снять результаты при смене беседы | S |
| 50-прочие info (S-IN-01..03,05; C-IN-01,03..07) | см. 50-REVIEW | open (info) | defer; взять C-IN-03 (сырой код ошибки пересылки), если рядом правится | S |
| 51-R-WR-04 | упоминание, добавленное правкой прочитанного, не в `unread_mention_count_on` (`im_sqlite.rs:569-588`; `readTracker` не шлёт повтор, гейт T3) | **open (skipped)** | take как **изолируемый** план: V073 `im_members.mention_seen_rev` + сигнал «увидел» (клиент) + снятие; если сроки поджимают — defer с решением пользователя, что поведение «только живое уведомление» намеренно (Q6) | L |
| 51-U-WR-09 | тосты ОС не снимаются | **excluded D-19** | — | — |
| 51-R-IN-01..06, U-IN-01..06 | info (U-IN-02 закрыт попутно) | open | defer | — |
| 42-NSIS-путь | сценарий установки | **obsolete** (passed 2026-12-02, `42-HUMAN-UAT` №4) | закрыть | — |
| 42-403 в LAN | «сценарий 403 отдельно не прогонялся» | open (принят со слов) | UAT-пункт либо принять | S |
| 42-ADR 0004 «Accepted (provisional)» | RDS не проверен | open | после RDS-UAT поменять статус на Accepted | S |
| WARNING-1 | автоповтор в Link | **closed в коде** (261218-e2x) | живая проверка в UAT (D-22) | — |

### F7. Интеграция UI и гейты

- **Страница:** `ui/src/features/link/LinkPage.svelte` — вкладки разбираются из hash `?tab=` (`:41-46`), `replaceState` (`:154-156`); `Tabs` и `PageBody scroll="self"` (`:469-475`). Добавить вкладку первого уровня `moderation` **последней**, вторым уровнем `mod=deleted|rooms|investigation|journal`; для «Модерации» `PageBody scroll="contain"`. Гейты затронуты: `check-link-section`, `check-page-body`, `check-link-frame`.
- **Баннер:** `ui/src/features/layout/Layout.svelte` — `.app-layout` (`:172-190`: `grid-template-columns: var(--sidebar-width) 1fr; grid-template-rows: minmax(0,1fr); height: 100vh`), `.sidebar-container` и `.content` тоже `100vh` (`:184,230`); skip-link `#main` (`:134`). Баннер — первая строка сетки (UI-SPEC §5.1). `EmployeeLayout` без баннера. Токены `--tr-warning-*` существуют (`packages/design/src/styles/_tokens.scss:47-53,134`). Иконка `eye` — единственное добавление в `packages/link-design/src/icons.ts` (сейчас нет): гейты `check-lk-island`, `check-lk-tokens`.
- **Хост чата:** `getChatHost()` бросает, если `setChatHost` не вызван (`packages/chat/src/host.ts:42`); `ChatScreen` задаёт хост при монтировании, а «Модерация» живёт вне чата — чужая лента либо ставит хост сама (идемпотентно), либо компоненты получают обработчики снаружи (UI-SPEC §5.4: `PinnedBar`, `ReplyQuote`, `MessageGroup`, `MessageInfoModal`, `MembersPanel` привязаны к общим сторам — нужны внедряемые обработчики/режим «только чтение»; ветка удалённых в `messageMenu.ts`/`menuable`/`liveMessage` меняется на обратную для чужой ленты).
- **Транспорт:** `apiCall` (`packages/transport/src/client.ts:36-130`) — один вызов на два транспорта; `HTML_COMMANDS` не затронут. `onWsResync`-потребители вкладок обязаны регистрироваться в `check-ws-resync-registry`.
- **Гейты `pnpm lint` (список — `ui/package.json:16`), которые заденет эта фаза (ожидаемо):** `check-chat-menu`, `check-chat-feed`, `check-chat-messages`, `check-chat-reply`, `check-chat-info`, `check-chat-render-safety`, `check-chat-section`, `check-link-section`, `check-page-body`, `check-ws-resync-registry`, `check-transport-hooks`, `check-transport-tauri`, `check-workspace-boundaries`, `check-employee-api` (новые `chatmod_*` не должны попасть в набор команд сотрудника), `check-privacy` (в строках журнала), `check-contrast`, `check-tokens`, `check-lk-*`, `check-gate-coverage`, `check-lint-selftest-wiring` (любой новый `check-*.mjs` с `--selftest` подключить в `pnpm lint`). Отдельно: `pnpm --dir ui exec svelte-check`, `pnpm --dir link-ui lint`, `pnpm --dir link-ui exec svelte-check`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`.
- **Rust-гейты, которые новый код заденет:**

  | Гейт | Файл | Что нужно сделать |
  |------|------|-------------------|
  | роль-матрица | `tests/role_endpoint_matrix.rs`, список `include_str!` (`:7338-7370`) | **добавить `../src/http/chat_moderation.rs`** (иначе WARNING-2 повторится: статический список, проверка каталога отсутствует); кейс на каждый маршрут: без сессии 401, Manager/Employee 403, Admin 200 (по образцу `link_prefs_set_role_matrix`); exempt-запись с причиной допустима только для read-only с профильным тестом |
  | паритет Tauri↔HTTP | `tests/http_route_parity.rs` | команды-близнецы в `specta_export.rs` → `CMD_WITHOUT_ROUTE`/`ROUTE_WITHOUT_CMD` менять не надо; если файл-маршрут оставить без команды — вердикт с причиной |
  | активный вызывающий | `tests/im_caller_active_gate.rs` (`SERVICE = im_service.rs`, `TOTAL=32/CHECKED=31`) | гейт слеп к новому файлу → параметризовать список файлов или завести копию для `im_moderation_service.rs`; каждая функция с `caller` — `require_active_caller_on(` первым действием |
  | `im_changed` | `tests/im_changed_gate.rs` | см. §F3 «Гейты» |
  | отключение пользователя | `tests/im_disable_paths_gate.rs` | вряд ли заденется; проверить |
  | привязка тест-файлов к suite | `tests/suites/*.rs` (`autotests=false`), `suite_wiring` в `app_gates` | новые `tests/chatmod_*.rs` — в `suites/server.rs` (алфавитно, `#[path = "../x.rs"] mod x;`) и в `suites/gates.rs` для гейтов; `suite_wiring` поймает забытое |
  | границы пакетов Link | `link-app::api_proxy::api_name_allowed` | тест: `chatmod_*` отклоняется (по умолчанию так и есть) |
  | bindings | `export_bindings` | регенерация `ui/src/bindings.ts` при новых Tauri-командах (`pnpm build` вызывает `prebuild`) |
  | матрица ролей ядра | `trackly-core/src/auth.rs` тесты `authorize` | строка `ModerateChat` |

### F8. Нагрузочный тест (D-24)

- **Оснастка:** `crates/trackly-app/tests/im_support/mod.rs` (`build_ctx`, `seed_user`, `seed_room`, `cookie`), `im_ws_fanout.rs` (`serve()` поднимает `build_router` на `127.0.0.1:0`, `connect()` с cookie и ожиданием `hello`, `tokio-tungstenite 0.29`). Стенд браузерной проверки — `tests/stand_ui_move.rs` (`#[ignore]`, память `browser_uat_harness`).
- **Форма:** один `#[ignore]`-тест `chatmod_load` (отдельная цель `[[test]]`, как `stand_ui_move`, чтобы не попадать в `cargo test --workspace` и не нарушать «один cargo test»). Запуск вручную, в фоне: `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test -p trackly-app --test chatmod_load --release -- --ignored --nocapture`.
- **Данные:** 300 пользователей (Employee), куки через `im_support::cookie` (минуя `auth_login`, у которого governor 1/с, `http/mod.rs:176-191`); сценарий A «худший fan-out» — одна комната на 300 участников; сценарий B «реалистичный» — ~60 комнат по 5–10 + диалоги. **50 000 сообщений**, заливка одним `writer.execute` с подготовленным `INSERT` + `INSERT INTO im_messages_fts` (сервисный `send_request` на 50k слишком медленный и сам замеряется отдельно на 1–2 тыс.).
- **Замеры (`Instant`, сортировка выборки, p50/p95/max):** (1) холодное открытие комнаты: `im_history` последняя страница на новой сессии/соединении читателя; (2) FTS-поиск ≥3 знаков и короткий (2 знака, скан 5000, `SEARCH_SHORT_SCAN_MAX`); (3) доставка: время от `im_send` до получения `im_changed` всеми 300 WS-клиентами и до завершения `im_sync` у всех (одновременно 300 запросов при пуле читателей 8 — `context.rs:244`); (4) очередь записи: число `WriteQueueBusy` (5 с, `AppError::WriteQueueBusy`) при 300 одновременных `im_send`; (5) рост БД на 50k сообщений (размер файла + `-wal`); (6) время `BackupService::backup_to_path` (`backup_service.rs:189`); (7) RSS процесса и число `Lagged` (канал на пользователя 256, `im_hub.rs:14`) и `resync_required`.
- **Пороги** `[ASSUMED — согласовать, Q9]`: холодное открытие p95 < 150 мс; FTS p95 < 300 мс (короткий < 600 мс); доставка до последнего из 300 p95 < 2 с; `WriteQueueBusy` = 0; потеря кадров = 0 (иначе `resync` без ошибок); backup 50k < 30 с; результат — таблица цифр в `52-LOAD-RESULT.md` **без** хостов и имён.
- **Подводные камни:** лимит дескрипторов (300 WS = 600+ fd в одном процессе; на macOS проверить `ulimit -n`, сейчас в этой оболочке 1 048 576 — но GUI/CI могут иметь 256); не мерить в debug (в 10–30 раз медленнее — только `--release`); результаты macOS ориентировочны для Windows-сервера — зафиксировать железо и ОС; если пользователь хочет цифры с Windows — запуск того же теста потребует cargo на этой машине (нет, `[ASSUMED]`).

### F9. Живая проверка на Windows: инвентарь и сборки

**Источники отложенного:** `.planning/v1.5-WINDOWS-UAT/00-START.md` (порядок, сервер на копии БД), `01-CHAT-47-48.md` (разделы 1–10), `02-LINK-UPDATES-45.1.md` (П.1–П.5, A1–5, B6–12, C13–15), `03-LINK-DEPLOY-45.md` (1.1–7.3); HUMAN-UAT 42 (№1 пилот DST-06: RDS+GPO; №6 403 в LAN), 44 (№12 автозапуск, №17 RDS, №18–19 Linux), 45 (задачи 1–7 GPO, DMG, AppImage), 45.1 (1–12 + раздел C), 48 (1–17).

**Дедуплицированный реестр для нового чек-листа (с требованием):**

| Группа | Пункты (источник) | Требования | Примечание |
|--------|-------------------|------------|------------|
| Доверие к подписи, GPO-реестр, тихая установка, политика главнее, чужой отпечаток | 03 §1.1–1.2, 2.1–2.2, 3.1–3.8; 45-UAT 1–7 | DST-01, DST-03, DST-05, DST-06 | администратор домена; чистый ПК |
| ПК вне домена | 03 §4.1–4.2 | DST-02 | |
| Автозапуск после перезагрузки + единственный экземпляр | 03 §5.1–5.2; 44 №12 | LNK-03, LNK-05 | |
| RDS, два пользователя | 03 §6.1–6.2; 44 №17; 42 №1 | LNK-05, DST-06 | 51-H8 (карточка/точка в другом сеансе) проходил — повтор по «значок/вход/мьютекс» нужен |
| macOS DMG | 03 §7.1 | DST-04 | Linux (03 §7.2–7.3, 44 №18–19) **исключён D-23** |
| Доставка обновлений Link, откат | 02 A1–A5 (45.1 №1–5) | UPD-01…03, UPD-05…07 | |
| «Компьютеры» | 02 B6–B12 (45.1 №6–12) | (45.1) | |
| Приоритет назначения компьютеру | 02 C13–C15 (45.1 раздел C) | UPD-04 | |
| Чат: вход/место, поиск/написать, лента, прочтение диалога, обрыв, черновики, роль Автора, отключение пользователя, оформление | 01 §1–§9 (47+48) | CHT-07…11, CHT-03/06 (подтверждение), LNK-13 | **не перепроверять то, что прошли UAT 49–51** (отправка/правка/удаление/реакции/закреп/пересылка/вложения/уведомления); вероятно ещё нужны: §5.2–5.5 (обрыв и F5), §6.2–6.4 (черновик на другом ПК, смена пользователя), §8 (отключение), §7.3–7.5 (исключение и возврат), §9.1 (тема); планировщику — сверить с 49/50/51-HUMAN-UAT построчно |
| Новый облик Link, «О программе» | 01 §10 (48 №15–17) | LNK-13 | 51-UAT частично покрывал оформление |
| Обрыв связи в Link с автоповтором | WARNING-1 (аудит) | DLV-03, CHT-09, ALR-02 | живьём не проверен |
| Модерация (новое) | включение/выключение режима, автовыключение, журнал, чужие беседы помечены, стирание у онлайн и офлайн клиента, цитата, вышедший, вложения, назначение Автора неучастнику, архив/возврат с выбором Автора, десктоп «Администратор (десктоп)» | ADM-03…06 | RDS не нужен |

**Сборки.** Trackly: `release.yml` — триггер тег `v*.*.*` или `workflow_dispatch` с `version` (`release.yml:8-16`); Link: `release-link.yml` — тег `link-v*.*.*` или `workflow_dispatch` (`version`, по умолчанию 0.1.0), артефакты 7 дней, подпись Authenticode внутри сборки, дескриптор подписывается ключом обновлений из секретов CI (`release-link.yml:1-20`); тегов `link-v*` и `v1.5*` в репозитории нет (`git tag`). Принятая схема предыдущих проверок: Trackly `1.5.0-phaseNN` (`workflow_dispatch`, черновик релиза), Link `0.0.X` из `workflow_dispatch` (последняя проверенная на Windows — **0.0.8**, фаза 51). **Рекомендация:** Trackly `1.5.0-phase52`; Link — пара **0.0.9** (новая) и **0.0.8** как «старая/откат» (0.0.8 уже стоит на ПК пользователя после фазы 51, поэтому для проверки обновления ставить 0.0.8, назначать 0.0.9, затем откат на 0.0.8; **0.0.10** — для проверки приоритета компьютер/пользователь, если нужна третья версия) `[ASSUMED]`. Версия Link — в `link-app/Cargo.toml` и `tauri.conf.json`; рабочие версии тянуть из `workflow_dispatch`-входа, как в прежних фазах. Откат сервера — только восстановлением копии БД: новая версия обновляет БД, старая её не откроет (`downgrade_protection.rs`, `00-START.md` «Подготовка сервера»). Проверка идёт на **отдельном экземпляре с копией БД** (никогда поверх рабочей).

### F10. Приватность артефактов

Существующий гейт: `scripts/check-privacy.mjs` — режим 1 (ключи реквизитов вне ALLOWED), режим 2 (n-граммы 1–3 слова, SHA-256 по `scripts/privacy-tokens.sha256`, 59 токенов; окна через перенос строки), контроль бинарных расширений, чанки tEXt/zTXt/iTXt в PNG; fail-closed при нечитаемой цели; вывод — только «путь:строка — класс». Подключён: `.githooks/pre-commit` (staged, локально, обходится `--no-verify`) и `ci-fast.yml` (HEAD, обязательный шаг + selftest). **Пределы:** ловит только заранее известные токены (новое ФИО/хост/отпечаток, не внесённый в список, пройдёт); история git не чистится; текст внутри скриншотов (пиксели) не читается; `.planning/` сканируется как весь HEAD. **На HEAD сейчас: PASS, 0 нарушений** (запущено в этой сессии). Эвристический обход ФИО в `.planning docs crates packages ui link-ui`: все найденные «фамилия и два инициала» — из вымышленного набора (Иванов И.И., Петров П.П., Сидоров С.С. и т.п.); хвост редких (например, Образцов О.О.) считать вымышленными, но в аудите проверить глазами.

**Рекомендованный аудит артефактов фазы:** (1) `check-privacy` на HEAD и на `--staged` перед каждым коммитом; (2) регулярное сканирование `.planning/phases/52-*`, `.planning/v1.5-WINDOWS-UAT/*`, `docs/**`, новых тестов и фикстур на: ФИО-подобные строки вне вымышленного списка, IPv4 не из `192.0.2.0/24|198.51.100.0/24|203.0.113.0/24|127.*`, FQDN не `*.example.local`, 40-значные hex (отпечатки), SPN, имена ПК не `PC-EXAMPLE-*`; (3) результаты UAT пишутся обезличенно (CLAUDE.md); (4) новые строки интерфейса и журнала не содержат реквизитов; (5) агентские REVIEW/VERIFICATION могут процитировать реальное из истории git (память `generated_artifacts_privacy_trap`) — грепать ДО коммита. Ссылки на GitHub-запуски (`actions/runs/…`) допустимы (идентификаторы публичного репозитория, не данные организации).

## Common Pitfalls

### Pitfall 1: Гейты-инвентари слепы к новым файлам
**What goes wrong:** новый сервис/маршрут не попадает ни в `im_caller_active_gate`, ни в `im_changed_gate`, ни в `role_endpoint_matrix`, и «зелёный» прогон ничего не доказывает (аудит WARNING-2 именно так прошёл для `im.rs`).
**How to avoid:** первым же планом расширить инвентари (список файлов), в каждом плане с новым маршрутом — кейс в матрице и мутационное доказательство.
**Warning signs:** число функций/маршрутов в гейте не изменилось после добавления кода.

### Pitfall 2: Гейт D требует снимок перед стиранием
**What goes wrong:** `purge_message_on` пишет `rev`/`purged_at_utc` без `snapshot_message_revision_on(` → `im_changed_gate` краснеет; «лечится» фиктивным снимком, который тут же удаляется.
**How to avoid:** явное `REVISION_EXEMPT` + отдельный под-гейт «в функции стирания есть `DELETE FROM im_message_revisions` и `fts_delete_on(`, а снимка нет» (§F3).

### Pitfall 3: `DELETE` вместо надгробия
**What goes wrong:** клиент, бывший офлайн, не узнаёт об исчезновении (дельта по `rev`); цитаты и счётчики расходятся.
**How to avoid:** надгробие, DTO `purged`, фильтр в страничных запросах, тест «офлайн-клиент с курсором до стирания получает purged в дельте» и «клиент после reload не видит строки».

### Pitfall 4: Режим сохраняется перезапуском через сессию
**What goes wrong:** состояние в `tower-sessions` переживает рестарт (D-01 нарушен), «включён без выключения» в журнале.
**How to avoid:** реестр в памяти + `mode_id` + восстановление парности при старте (Pattern 1).

### Pitfall 5: Отказ «режим выключен» как 403
**What goes wrong:** общий `onForbidden` показывает «Недостаточно прав» и клиент не закрывает ленту. **How to avoid:** `AppError::InvestigationOff` (409), отдельная обработка в `main.ts`.

### Pitfall 6: Link-прокси пропускает `im_*`
**What goes wrong:** `chatmod_*` с префиксом `im_` оказался бы доступен через Link-сессию администратора. **How to avoid:** префикс `chatmod_` + тест «`api_name_allowed("chatmod_…") == false`».

### Pitfall 7: Дубликаты в «Истории правок»
**What goes wrong:** снимок на каждый бамп `rev` (реакции, закреп) даёт одинаковые версии. **How to avoid:** дедупликация по `edited_at_utc`.

### Pitfall 8: Вложения и общие blob
**What goes wrong:** удаление файла при стирании ломает пересланную копию (общий `content_hash`). **How to avoid:** удалять blob только когда `count_by_hash_on == 0` после `DELETE` строк, после коммита; тест с копией.

### Pitfall 9: `getChatHost()` бросает вне экрана чата
**What goes wrong:** повторно используемые компоненты (`MessageGroup`, `AttachmentViewer`) падают в «Модерации». **How to avoid:** внедряемые обработчики/установка хоста; тест на отсутствие обращений к общему стору (UI-SPEC §5.4 «запасной заслон»).

### Pitfall 10: Новые тест-файлы вне suite
**What goes wrong:** `autotests = false` — файл `tests/x.rs` без `#[path]` в `suites/*.rs` не собирается и не бежит. **How to avoid:** добавлять в корень suite; `suite_wiring` в `app_gates` краснит забытое; после добавления реально убедиться, что тест присутствует в `--list`.

### Pitfall 11: Веб-«Скачать» неотличимо от просмотра
**What goes wrong:** сервер отдаёт один и тот же файл на просмотр и на скачивание; журнал фиксирует только то, что клиент сообщил. **How to avoid:** явный вызов `chatmod_file_download_log` перед сохранением; в документации честно: журнал — подотчётность добросовестного администратора, а не защита от злонамеренного (Q4).

### Pitfall 12: Окно/стенд и кэш `ui/dist`
**What goes wrong:** проверка LAN-браузера по устаревшему `ui/dist`. **How to avoid:** `pnpm --dir ui build` перед остановкой D-20 (память `dev_browser_testing_needs_ui_build`); исправления на ветке-ворктри не видны в `cargo tauri dev` (память `worktree_fix_not_in_running_app`).

### Pitfall 13: Миграция без `PRAGMA user_version`; `embed_migrations` не пересобран
**How to avoid:** последняя строка `PRAGMA user_version = 72;`; тест «user_version ≥ 72»; признак забытого пересбора — `user_version` на 1 меньше (память `embed_migrations_stale_build`; `build.rs` теперь это исправляет).

### Pitfall 14: Исполнители уводят cargo в фон
**How to avoid:** по памяти `executors_background_cargo_and_stall`: один `cargo test` одновременно, добивать через SendMessage, не респавнить; гейты «зелёное по своим файлам» ≠ зелёный пакет (`executor_file_scope_vs_package_gate`) — полный прогон на границе волны.

## Code Examples

### Реестр режима (эскиз)
```rust
// Source: паттерн ImHub (crates/trackly-app/src/services/im_hub.rs) + решение D-01; сигнатуры — рекомендация.
pub const MODE_IDLE_SECS: i64 = 3600;
#[derive(Clone, Hash, PartialEq, Eq)]
pub enum ModKey { Session(String), Desktop }
pub struct ModState { pub actor_user_id: i64, pub via: Via, pub mode_id: String, pub since: i64, pub last_seen: i64 }

impl ModerationRegistry {
    /// Проверка на каждой операции чтения чужого: роль Admin (из Identity) + ключ в реестре + не истёк.
    pub fn check(&self, key: &ModKey, now: i64) -> Result<ModState, AppError> {
        let g = self.lock();
        match g.get(key) {
            Some(s) if now - s.last_seen < MODE_IDLE_SECS => Ok(s.clone()),
            _ => Err(AppError::InvestigationOff),
        }
    }
    /// Только операции, которые UI-SPEC §5.1 считает «просмотром чужого содержимого».
    pub fn touch(&self, key: &ModKey, now: i64) { /* last_seen = now */ }
}
```

### Стирание: порядок внутри транзакции (эскиз)
```rust
// Source: поверх im_ops::delete_message_on (im_ops.rs:1158) и AttachmentService::purge (attachment_service.rs:934)
pub fn purge_message_on(conn: &Connection, conv: i64, mid: i64, now: i64) -> Result<PurgeOutcome, AppError> {
    let row = repo.get_message_on(conn, mid)?.ok_or_else(not_found)?;
    if row.conversation_id != conv { return Err(not_found()); }          // чужая беседа неотличима от несуществующей
    if !row.deleted { return Err(validation("messageId", "Сначала удалите сообщение")); }
    if row.purged { return Ok(PurgeOutcome::already()); }                  // идемпотентно: 4xx-тост «уже стёрто»
    let rev = repo.bump_last_seq_on(conn, conv)?;
    // файлы: собрать хэши ДО удаления строк
    let hashes: Vec<String> = hashes_of_message_attachments(conn, mid)?;
    conn.execute("DELETE FROM im_message_revisions WHERE message_id = ?1", [mid])?;
    conn.execute("DELETE FROM attachments WHERE parent_kind='im_message' AND parent_id=?1", [mid])?;
    conn.execute("UPDATE im_messages SET purged_at_utc=?2, rev=?3, author_user_id=NULL, client_msg_id=NULL, \
                  fwd_author_user_id=NULL, fwd_author_name=NULL WHERE id=?1", params![mid, now, rev])?;
    fts_delete_on(conn, mid)?;
    let orphan: Vec<String> = hashes.into_iter().filter(|h| count_by_hash_on(conn, h, None).unwrap_or(1) == 0).collect();
    Ok(PurgeOutcome { rev, orphan_hashes: orphan })   // после commit: store.remove_blob(h)
}
```

### Сервер «режим» → 409
```rust
// error_axum.rs: AppError::InvestigationOff => StatusCode::CONFLICT, JSON { code: "INVESTIGATION_OFF", … }
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Удаление = надгробие навсегда (Фаза 50 D-06) | + стирание навсегда (надгробие `purged`) | Фаза 52 | ADR 0003 дополнить (D-11) |
| Доступ к IM по членству | + параллельный путь модерации (режим расследования) | Фаза 52 | отдельные маршруты и гейты |
| `audit_log` для сущностей | отдельный неизменяемый журнал чата | Фаза 52 | общий журнал — отдельная будущая фаза (Deferred) |

**Deprecated/outdated:** строки аудита v1.5 «S-WR-04 — эвристика повтора пересылки» и «CHT-11 остаток EmployeeLayout:189» устарели (исправлено в коде).

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `tower_sessions::Session::id()` возвращает `Option<Id>` в 0.15 и пригоден как ключ реестра (после `cycle_id` меняется) | F1, Pattern 2 | реестр придётся ключевать собственным токеном в сессии |
| A2 | Типы запросов/ответов Tauri-команд `chatmod_*` можно оставить `serde_json::Value`/обычным serde (без specta на `ImMessageDto`) | Standard Stack | придётся вешать `specta::Type` на DTO чата, растёт `bindings.ts` |
| A3 | Пороги нагрузки (150 мс / 300 мс / 2 с / 30 с) приемлемы пользователю | F8 | пересогласование критериев приёмки |
| A4 | Нагрузочный тест гоняется на macOS dev-машине, на Windows cargo не запускается | F8 | нужен отдельный прогон на Windows |
| A5 | Версии сборок: Trackly `1.5.0-phase52`, Link `0.0.9` (+ `0.0.8` как откат) | F9 | поменять входы `workflow_dispatch` |
| A6 | Закрытие окна десктопа не вызывает `ctx.shutdown.cancel()` (пишется «restart» при старте) | F1, Pattern 1 | если вызывает — добавить запись `mode_off('closed')` в graceful-путь |
| A7 | Надгробие допустимо хранить с `created_at_utc`, `seq`, `conversation_id` (метаданные без автора и текста) | F3 | если пользователь хочет полное исчезновение метаданных — потребуется иной механизм доставки (список `purged_ids` в `im_sync`) |
| A8 | В журнале «Кто» для десктопа подписывается по `via='desktop'`, даже когда `actor_user_id` — реальный единственный админ (lock=ON) | F1, Q3 | подпись расходится с D-02 |
| A9 | `GIN-01` (системный админ открывает диалог) ещё актуален | F6 | пропущенная дыра identity |
| A10 | Данные UAT 49–51 покрывают базовые операции чата (отправка/правка/удаление/реакции/закреп/пересылка/вложения/уведомления) — по содержимому HUMAN-UAT 50/51; построчное сопоставление не сделано | F9 | лишние повторные пункты или пропуск |

## Open Questions

1. **Q1: надгробие или `DELETE` для «Удалить навсегда»?**
   - Known: `purged_at_utc` в V058 заложена «без логики»; дельта-синхронизация строится по `rev` строки.
   - Unclear: допустимо ли хранить метаданные надгробия (id, seq, время создания).
   - **Recommendation:** надгробие; автор, client_msg_id, fwd-поля обнуляются (A7).
2. **Q2: журнал — отдельная таблица?** — **Recommendation:** да, `im_moderation_log` (V072) + триггеры.
3. **Q3: подпись «Кто» для десктопа при включённой блокировке?** — `desktop_identity()` возвращает единственного реального админа. **Recommendation:** подписывать по каналу (`via`), всегда «Администратор (десктоп)»; `actor_user_id` писать для фильтра «Кто».
4. **Q4: журнал скачивания файла.** Просмотр и скачивание технически одно. **Recommendation:** явный вызов `chatmod_file_download_log` из «Скачать» (в `saveFile`-обёртке модерации), не пытаться различать по HTTP; записать ограничение в документ.
5. **Q5: правило «нужен Автор» при возврате.** **Recommendation:** «нет действующего Автора» (надмножество «нет участников»), сервер требует `authorUserId`.
6. **Q6: R-WR-04 — брать или переносить?** Требует V073, сигнала «увидел» и правки `readTracker` (гейт T3). **Recommendation:** отдельный изолируемый план в хвосте волны долга; если не укладывается — перенос с явным решением пользователя «упоминание правкой — только живое уведомление».
7. **Q7: поведение W-2 (несовпадение `protocol` из hello).** **Recommendation:** показать «Требуется обновление Link» и запросить проверку обновления; не рвать соединение молча.
8. **Q8: W-4 `no_proxy`.** **Recommendation:** единая политика без системного прокси для адреса сервера (LAN, закреплённый отпечаток, ADR 0002); подтвердить, что в сети нет обязательного прокси к серверу Trackly.
9. **Q9: пороги и площадка нагрузочного теста.** **Recommendation:** пороги из F8; macOS-release; при желании пользователя повторить на Windows.
10. **Q10: версии сборок UAT и «старая версия» для отката.** **Recommendation:** F9.
11. **Q11: S-WR-02 вместе с R-WR-04 (одна миграция V073) или перенос.** **Recommendation:** брать только если берётся R-WR-04.
12. **Q12: сколько жить `last_seen` у «открытая, но не читаемая» чужая лента.** UI-SPEC: не продлевает; единственный источник продления — серверные операции чтения. Без вопроса.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust toolchain | сборка, тесты, нагрузка | ✓ | 1.92.0 (`rust-toolchain.toml`) | — |
| Node / pnpm | UI-гейты, сборки | ✓ | node 24.21 (CI — 20; воспроизводить через nvm v20.11.0, память `ci_node20_vs_local_node24_harness`), pnpm 10.17 | — |
| `gh` CLI | `workflow_dispatch` сборок | ✓ | 2.79.0 | запуск из UI GitHub |
| sqlite3 (Apple) | инспекция БД | ✓ (3.54.0) | системный `sqlite3` может не парсить БД с индексом V044 — брать brew/python (память `devdb_wal_swap_and_sqlite_cli`) | python `sqlite3` |
| Windows-ПК (домен, GPO) | UAT | ✗ на dev-машине | — | только пользователь; администратор домена для GPO |
| Второй ПК вне домена | UAT DST-02 | ✗ | — | пользователь |
| RDS-сервер с двумя пользователями | UAT LNK-05, DST-06 | ✗ | — | пользователь (D-22 требует) |
| macOS (DMG) | UAT DST-04 | ✓ (dev-машина) | — | — |
| AD / SNMP | тесты | ✗ реальный | — | `TRACKLY_AD_MOCK=1`, `TRACKLY_SNMP_MOCK=1` |
| Linux | — | не нужен (D-23) | — | — |

**Missing dependencies with no fallback:** Windows-доменный ПК, ПК вне домена, RDS — только пользователь; UAT блокируется до его доступности (как 2026-12-05).
**Missing dependencies with fallback:** AD/SNMP — моки.

## Validation Architecture

> `workflow.nyquist_validation` в `.planning/config.json` не отключён → раздел включён.

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust: `cargo test` (suite-бинарники `autotests=false`); UI: Node-гейты `ui/scripts/check-*.mjs` на рун-стенде `_rune-harness.mjs`; `svelte-check` |
| Config file | `crates/trackly-app/Cargo.toml` (`[[test]]`, `tests/suites/*.rs`), `ui/package.json` (`lint`) |
| Quick run command | `DEVELOPER_DIR=/Library/Developer/CommandLineTools TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test -p trackly-app --test app_server -- chatmod_` (скоуп по фильтру; один `cargo test` одновременно) |
| Full suite command | команда CI из `docs/TESTING.md`: `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test --workspace --no-fail-fast -- --test-threads=1` — **раз на границе волны, в фоне**; нужен собранный `ui/dist` (`pnpm --dir ui build`) |

Цели: `app_server` (im_*, chatmod_*), `app_gates` (гейты + `suite_wiring`), `app_auth` (`role_endpoint_matrix`), `app_attachments` (выдача файла), `infra_tests` (`-p trackly-infra --test infra_tests -- im_`/миграции), `export_bindings` (`cargo test -p trackly-app --test export_bindings`), `trackly-core` (`cargo test -p trackly-core`). Env: `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1`; на macOS — `DEVELOPER_DIR=/Library/Developer/CommandLineTools` (память `xcode_license_linker_workaround`). UI: `pnpm --dir ui lint` (~10 мин; **не** включает svelte-check), `pnpm --dir ui exec svelte-check`, `pnpm --dir link-ui lint`/`build`/`svelte-check`; локально Node 24, для CI-паритета Node 20.11 через nvm.

### Phase Requirements → Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| ADM-04 | режим выключен → чтение чужого = `InvestigationOff` (409), включён → читает; админ без режима по-прежнему не читает | integration | `cargo test -p trackly-app --test app_server -- chatmod_mode` | ❌ Wave 0 (`tests/chatmod_mode.rs`) |
| ADM-04 | таймаут 1 ч / выход / потеря роли / рестарт → `mode_off` с причиной, парность в журнале | integration (часы подменяемы `Clock`) | `… -- chatmod_mode_pairing` | ❌ Wave 0 |
| ADM-04 | просмотр не двигает `last_read_seq`, `im_read_advances`, не виден в `message_info` | integration | `… -- chatmod_no_read_effect` | ❌ Wave 0 |
| ADM-04 | журнал: «Открыть беседу» = одна запись, история/догрузка — ноль | integration | `… -- chatmod_log_counts` | ❌ Wave 0 |
| ADM-03 | «Показать» без режима → отказ; с режимом → текст из снимка и вложения, запись журнала | integration | `… -- chatmod_deleted_show` | ❌ Wave 0 |
| ADM-03 | стирание: тело/версии/вложения/blob, копия-пересылка нетронута, цитата `deleted`, журнал без текста | integration + `app_attachments` | `… -- chatmod_purge` | ❌ Wave 0 |
| ADM-03 | доставка: онлайн-член получает `im_changed`; офлайн-курсор получает `purged` в дельте; reload-страница без надгробия; вышедший не видит снимка | integration (`im_support`, настоящий WS) | `… -- chatmod_purge_delivery` | ❌ Wave 0 |
| ADM-03 | удаление чужого (D-12): архивная комната, диалог с отключённым; `deleted_by≠author` | integration | `… -- chatmod_admin_delete` | ❌ Wave 0 |
| ADM-05 | история правок: дедупликация по `edited_at_utc`, вложения версий, «Убрано при правке» | integration | `… -- chatmod_revisions` | ❌ Wave 0 |
| ADM-06 | assign Author: неучастник — две строки, прежний остаётся участником, исключены system/отключённые | integration | `… -- chatmod_author_assign` | ❌ Wave 0 |
| ADM-06 | archive/unarchive, обязательный Автор без активного Автора, гонка → «нужен Автор» | integration | `… -- chatmod_room_archive` | ❌ Wave 0 |
| D-08 | `UPDATE/DELETE im_moderation_log` → ABORT; мутация «снять триггер» краснит тест | infra | `cargo test -p trackly-infra --test infra_tests -- im_moderation` | ❌ Wave 0 |
| все | роли: без сессии 401, Manager/Employee 403, Admin 200; Tauri-путь | `app_auth` | `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix` | ✅ расширить |
| все | паритет команд/маршрутов, `chatmod_*` не проходит Link-прокси | `app_gates` | `cargo test -p trackly-app --test app_gates -- http_route_parity` / `cargo test -p link-app api_name` | ✅ расширить |
| все | инвентари `im_changed`/`im_caller_active` охватывают новый файл | `app_gates` | `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate` | ✅ расширить |
| D-18 | каждая «take»-позиция долга | по месту (UI-гейты, `app_server`) | см. F6 | частично ✅ |
| D-24 | нагрузка 300 подключений / 50k | `#[ignore]` | `cargo test -p trackly-app --test chatmod_load --release -- --ignored --nocapture` | ❌ Wave 0 |
| SC-4 | живая UAT | manual-only (Windows/RDS/macOS) | чек-лист `52-UAT-CHECKLIST.md` | ❌ создаётся в фазе |

### Sampling Rate
- **Per task commit:** точечный `cargo test -p trackly-app --test <suite> -- <фильтр>` (одна цель) + соответствующий `node ui/scripts/check-*.mjs [--selftest]`.
- **Per wave merge:** `app_server`, `app_gates`, `app_auth`, `infra_tests`, `trackly-core`, `export_bindings`; `pnpm --dir ui lint` + `svelte-check` + `link-ui` (отдельные команды); полный `cargo test --workspace` — один раз в фоне на границе волны.
- **Phase gate:** сплошной прогон зелёный, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `check-privacy` на HEAD, затем остановка D-20 → сборки → UAT → `/gsd-verify-work`.

### Wave 0 Gaps
- [ ] `crates/trackly-app/tests/chatmod_*.rs` (см. таблицу) + подключение в `tests/suites/server.rs`; `chatmod_load.rs` — отдельный `[[test]]`
- [ ] расширение `im_changed_gate`/`im_caller_active_gate` на список файлов
- [ ] `crates/trackly-infra/tests/` тест V072 (по образцу `im_notify_migration.rs`) и триггеров журнала
- [ ] фикстура DTO `purged` для `ui/scripts/fixtures/chat-messages/dto-visibility.json` + `im_dto_golden.rs`
- [ ] UI: `check-chat-moderation.mjs` (мутационные кейсы: чужая лента не касается общих сторов; баннер сверяет режим; 409 ≠ onForbidden) + подключение в `pnpm lint`/`check-lint-selftest-wiring`
- [ ] Framework install: не требуется

## Security Domain

> `security_enforcement` не отключён.

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | да (косвенно) | существующие сессии (`tower-sessions`), `session_epoch`; новых способов входа нет |
| V3 Session Management | да | ключ режима = идентификатор сеанса; закрытие при `flush`/`cycle_id`; режим не в cookie/сессии |
| V4 Access Control | **да (главное)** | `Action::ModerateChat` (Admin only) + режим в реестре на сервере; `require_active_caller_on`; чужая беседа: NotFound/Forbidden без раскрытия; режим «по умолчанию выключен» |
| V5 Input Validation | да | `serde` DTO с ограничениями (id > 0, лимиты страниц ≤ 200, длина поиска), параметризованный SQL; `fts_phrase` не используется для списков |
| V6 Cryptography | нет | нового нет |
| V7 Error/Logging (журнал) | да | неизменяемость триггерами; в журнал не идёт текст и имя файла (D-08); `tracing` не логирует тела |
| V8 Data Protection | да | стирание тела, версий и blob; метаданные надгробия минимальны; ответы без `Cache-Control` утечек (`private, no-store` у файлов уже) |
| V12 Files | да | выдача чужого файла только в режиме; те же заголовки `nosniff`, `Content-Disposition`, `X-Frame-Options: SAMEORIGIN` только у `/file` |

### Known Threat Patterns for axum + SQLite + Svelte

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Горизонтальное повышение (Manager/Employee зовёт `chatmod_*`) | Elevation | `authorize(Action::ModerateChat)` первым действием; роль-матрица на каждый маршрут |
| Обход режима прямым обращением к API/файлу | Elevation/Info disclosure | проверка режима в сервисе, а не в UI; файл — отдельная ветка с проверкой режима |
| IDOR по `conversation_id`/`message_id` | Info disclosure | проверять принадлежность сообщения беседе (как T-50-19 `delete_message_on`) |
| Admin через Link-прокси | Elevation | префикс `chatmod_`, default-deny `api_name_allowed` |
| Подмена/стирание журнала | Tampering/Repudiation | триггеры ABORT + нет маршрутов записи/удаления; тест-мутация |
| Утечка текста через журнал/логи/уведомления | Info disclosure | в `detail_json` только id и времена; U-WR-09 вне охвата |
| XSS из текста чужой ленты | Tampering | рендер только через `DocView` (схема), `check-chat-render-safety`; `{@html}` запрещён |
| CSRF | Tampering | `SameSite=Strict` cookie + JSON-тело (`http/mod.rs:168-172`); токена нет — достаточно, как у остальных мутаций |
| Долгоживущий режим на брошенной вкладке | Elevation | серверный таймаут 1 ч, выключение при выходе/потере роли |
| Гонка «режим выключили, запрос в пути» | Tampering | `require_mode` и запись журнала в одной транзакции писателя |
| DoS списком «Удалённые»/журнал | DoS | пагинация по 50, индексы V072, потолок страницы |

## Suggested Split: планы и волны

Исполнители идут **последовательно**, один `cargo test` одновременно; номера планов не равны порядку волн (память `plan_depends_on_inline_comment`: в `depends_on` комментарии не писать). Предложение (≈ 22–26 планов; точное число уточняет планировщик):

| Волна | Планы | Содержание | Зависимости |
|-------|-------|-----------|-------------|
| **W0 — контракт и инвентари** | 52-01 | V072 + тест миграции/триггеров, `Action::ModerateChat`, `AppError::InvestigationOff` (+ error_axum, TS-ошибки), новые `ImSystemEvent`, ADR 0003 (текст) | — |
| | 52-02 | расширение инвентарей: `im_changed_gate`/`im_caller_active_gate` на список файлов; добавить `chat_moderation.rs` в `role_endpoint_matrix`; заглушки vердиктов | 01 |
| **W1 — сервер: режим и журнал** | 52-03 | `ModerationRegistry`, чистильщик, хуки logout/flush, восстановление при старте, `chatmod_mode_get/set`, `chatmod_log_list` (HTTP + Tauri) | 01, 02 |
| **W2 — сервер: стирание и удаление** | 52-04 | `purge_message_on`, надгробие, фильтры во всех чтениях, DTO `purged` + golden, доставка, вложения/blob | 03 |
| | 52-05 | `delete_message_as_admin_on` (ядро + обёртки), список «Удалённые», «Показать» (режим + журнал), маршруты и команды | 03, 04 |
| **W3 — сервер: чужие беседы и комнаты** | 52-06 | чтение чужого: список бесед, открытие (журнал), история, «Информация», «История правок» (дедуп), выдача файла (`open_for_moderation` для LAN и `trackly-att`), лог скачивания | 03, 05 |
| | 52-07 | комнаты: `assign_author_on`, `archive_room_on`, `unarchive_room_on` (+ `add_one_member_on`), список комнат, поиск людей | 03 |
| **W4 — клиент: пакеты и Link** | 52-08 | `packages/chat`: `purged` в `mergeMessages`/сторах/уведомителе, `copyText` в меню (C-IN-02), «Все прочитали» у вышедшего, ветка `messageMenu` для чужой ленты, режим «только чтение» компонентов | 04 |
| | 52-09 | ui: стор режима, баннер в `Layout.svelte`, обработка 409 `INVESTIGATION_OFF`, вкладка «Модерация» в `LinkPage` (каркас, адрес, `PageBody contain`) | 03 |
| | 52-10 | вкладки «Удалённые», «Комнаты», «Журнал» (таблицы, модалки §3–§7) | 05, 07, 09 |
| | 52-11 | вкладка «Расследование», промежуточный экран, чужая лента на `LkRoot`, «История правок», иконка `eye`, `check-chat-moderation` | 06, 08, 09 |
| | 52-12 | десктоп: Tauri-команды (все `chatmod_*`), регистрация в `specta_export`, bindings, проверка в desktop-режиме | 03–07 |
| **W5 — долг D-18** (можно параллельно по смыслу, но исполняется по одному) | 52-13 | ряд заявок: 43 WR-01…03 | — |
| | 52-14 | поиск S-IN-04, висящий результат, `routes.ts` гард | — |
| | 52-15 | Link: W-1 (контрактный тест + константы сервера), W-2, W-3, W-4 | — |
| | 52-16 | бумага: CHT-03/06 в SUMMARY 47, статусы VALIDATION 44/49, `/gsd-validate-phase 49`, трассировка REQUIREMENTS, ADR 0004 после RDS | — |
| | 52-17 (опц.) | R-WR-04 (+ S-WR-02) с V073 | 52-08 |
| **W6 — нагрузка и приватность** | 52-18 | `chatmod_load` + замеры + `52-LOAD-RESULT.md` | 04–07 |
| | 52-19 | аудит приватности артефактов (скрипт-эвристика, `check-privacy`, чистка), обезличенный шаблон записи UAT | все |
| **W7 — остановка D-20** | 52-20 | (человек) пользователь смотрит экраны в браузере на Mac; обязательно показать D-07, D-09, D-12, D-16; правки — до сборок; `pnpm --dir ui build` перед показом | 10–12 |
| **W8 — сборки и UAT** | 52-21 | чек-лист `52-UAT-CHECKLIST.md` (дедуп из §F9, сопоставление с 49–51), сборки `workflow_dispatch`, подготовка копии БД | 20, 18, 19 |
| | 52-22 | (человек) живая проверка: домен/вне домена/GPO/подпись/автовход/чат/уведомления/обновление+откат/UPD-04/RDS/автозапуск/macOS/обрыв | 21 |
| | 52-23 | закрытие: запись результатов обезличенно, обновление REQUIREMENTS/HUMAN-UAT 42/44/45/45.1/48, 48-VERIFICATION, финал аудита вехи, привести `LINK_PHASE_DIR` в `ci-fast.yml` при архивации | 22 |

Риски исполнения: (1) W2 → W3 одним хвостом правок `im_sqlite.rs` — планы идут строго по очереди; (2) любое изменение `ImMessageDto` каскадом задевает golden, `check-chat-*` и Link — W4 после W2; (3) human-verify чекпоинты не закрывать без запуска приложения (память `auto_advance_auto_approves_human_verify`); (4) «зелёно по своим файлам» ≠ зелёный пакет — полный прогон на границе волны.

## Sources

### Primary (HIGH confidence — код репозитория, прочитан в этой сессии)
- `crates/trackly-app/src/http/{mod.rs,im.rs,auth.rs,attachments.rs,ws.rs,link.rs}`, `error_axum.rs`, `attachments_protocol.rs`, `desktop_event_bridge.rs`, `shutdown.rs`, `context.rs`
- `crates/trackly-app/src/services/{im_service.rs,im_hub.rs,attachment_service.rs,attachment_store.rs,auth.rs,supervisor.rs,backup_service.rs}`, `tauri_cmds/{users.rs,auth.rs,mod.rs}`, `specta_export.rs`
- `crates/trackly-infra/src/repos/{im_ops.rs,im_sqlite.rs,audit_log_sqlite.rs,attachments_sqlite.rs}`, `db/{migrations.rs,pools.rs}`
- `crates/trackly-core/src/{auth.rs,error.rs,domain/im.rs,domain/im_doc.rs}`
- `crates/link-app/src/{api_proxy.rs,ws_client.rs}`, `crates/link-proto/src/update.rs`
- `migrations/V008, V012, V050, V058, V063, V067, V069, V071`
- Тесты и гейты: `tests/{http_route_parity,im_changed_gate,im_caller_active_gate,role_endpoint_matrix,im_ws_fanout,im_dto_golden}.rs`, `tests/im_support/mod.rs`, `tests/suites/*.rs`, `docs/TESTING.md`
- UI/пакеты: `ui/src/features/{link/LinkPage.svelte,layout/Layout.svelte,layout/EmployeeLayout.svelte,chat/}`, `ui/src/routes.ts`, `ui/package.json`, `packages/transport/src/{client.ts,ws.ts}`, `packages/chat/src/{host.ts,stores/messages.svelte.ts,components/{MessageGroup,MessageInfoModal,SystemRow}.svelte,render/copyText.ts}`, `packages/design/src/styles/_tokens.scss`
- Документы: `52-CONTEXT.md`, `52-UI-SPEC.md`, `v1.5-MILESTONE-AUDIT.md`, `docs/adr/0003…`, `docs/LINK-DEPLOY.md`, `.planning/v1.5-WINDOWS-UAT/*`, HUMAN-UAT 42/44/45/45.1/48/51, REVIEW/REVIEW-FIX 43/47/48/49/50/51, `.planning/research/PITFALLS.md`, `scripts/check-privacy.mjs`, `.github/workflows/{ci-fast,ci-full,release,release-link}.yml`
- Запуск `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` → PASS (0 нарушений, 2026-12-19)

### Secondary (MEDIUM confidence)
- Память проекта (`MEMORY.md`): уроки гейтов, миграций, стенда, окружения

### Tertiary (LOW confidence — помечено `[ASSUMED]` в Assumptions Log)
- API `tower-sessions 0.15::Session::id()`; пороги нагрузки; версии сборок UAT.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — новых зависимостей нет, всё сверено с кодом
- Architecture: HIGH — решения опираются на конкретные строки; Q1–Q5 нуждаются в подтверждении
- Pitfalls: HIGH — большинство уже стоили инцидентов (WARNING-2, user_version, suite wiring)
- Нагрузочные пороги: MEDIUM-LOW — предложены, не согласованы

**Research date:** 2026-12-19
**Valid until:** 2027-01-18 (код вехи быстро меняется — перепроверить строки перед планированием, если до старта планирования пройдут новые коммиты в `im_*`/`packages/chat`)
