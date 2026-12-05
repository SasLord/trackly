# Phase 47: Чат — серверная модель - Research

**Researched:** 2026-12-05
**Domain:** серверная модель мессенджера `im_*` (Rust/axum/rusqlite): состав и роли комнат, системные строки, закрепление, схема rich-text документа и защита от XSS, задел FTS5
**Confidence:** HIGH по стеку и точкам расширения (прочитан код репозитория); MEDIUM по деталям грамматики ссылок (нужна golden-фикстура на обеих сторонах)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions
D-01 Роль владельца комнаты называется «Автор» во всём тексте; `im_members.role = 'creator'` в БД НЕ переименовывается.
D-02 «Самый давний» — по последнему входу; `joined_at_utc` перезаписывается при возврате.
D-03 Автор отключён → роль автоматически к самому давнему активному участнику.
D-04 Автор может вручную передать роль; бывший Автор остаётся участником.
D-05 Ушли все активные → комната сама уходит в архив (только чтение); «Вернуть из архива» — только администратор (Фаза 52); в 47 — состояние архива и запрет записи.
D-06 Тексты системных строк (создание, добавлен, вышел, исключён, отключён, «Новый Автор», «Роль Автора передана», «Администратор назначил Автора» (Фаза 52), архив). При отключении Автора порядок: «Участник отключён», затем «Новый Автор».
D-07 Поиск людей: все активные пользователи любой роли; исключены `is_system`, `is_active=0`, `deleted_at_utc`, сам ищущий. В AD не ходим.
D-08 Поиск только по ФИО: подстрока без регистра, `ё = е`.
D-09 Диалога с самим собой нет — сервер отклоняет.
D-10 Отключённого сервер выводит из ВСЕХ комнат с системной строкой (+ передача роли); автовозврата нет; диалоги 1:1 не трогаются — только чтение, снова пишутся после включения. Исследователь находит все пути отключения.
D-11 Вернувшийся видит всю историю, включая время отсутствия; непрочитанные — только после возвращения.
D-12 Вернуть в комнату может только Автор; сам вышедший/исключённый не может.
D-13 Обязательство ADR 0003 §8: история до выхода видна и для сообщений, изменённых после выхода (снимок ревизии или надгробие — выбор исследователя/планировщика).
D-14 Лимита участников нет; допустим технический потолок на одну операцию добавления.
D-15 Одинаковые названия допустимы; название 1…80 знаков после обрезки.
D-16 Закрепление личное, не более 10; 11-я — отказ с понятным текстом; порядок внутри блока — по последнему сообщению.
D-17 Документ вне разрешённой схемы отклоняется ЦЕЛИКОМ (400), без «вычистки».
D-18 Схема сразу полная под редактор Фазы 49 (RTE-01…08) + общая golden-фикстура Rust/JS + корпус XSS-примеров.
D-19 Ссылки: `http`, `https`, `mailto`, сетевые папки (UNC `\\сервер\ресурс\…`, `file://сервер/…` с непустым хостом). Запрещены локальные пути (`C:\…`, `file:///…`, `file://localhost/…`), `javascript:`, `data:`, `vbscript:` и прочие.
D-20 Картинка — только ссылка на вложение, не внешний адрес.
D-21 Длина ≈ 20 000 знаков текста + потолок размера JSON и глубины; точные числа — планировщику.
Перенесено: модель `im_*`, протокол ADR 0003; FTS5 trigram + `ё→е` в индексе и запросе, запрос всегда с членством в SQL, тест миграции «FTS5+trigram доступен» — в 47; новая миграция ставит `PRAGMA user_version`, без DROP/перестроек существующих таблиц.

### Claude's Discretion
Хранение системных сообщений (готовый текст vs событие + id) и фиксация ФИО на момент события; ничья «самого давнего»; снимок ревизии или надгробие (D-13); путь для запросов <3 символов (LIKE или запрет); форма маршрутов `/api/v1/im_*`, DTO, точные лимиты D-14/D-21; отметка прочтения на сервере — если естественно ложится в 47.

### Deferred Ideas (OUT OF SCOPE)
«Избранное» (диалог с собой); поиск по каталогу AD; самостоятельное возвращение вышедшего; переименование комнаты Автором. Вне фазы: UI (48), редактор (49), правка/удаление/реакции/поиск по сообщениям (50), уведомления (51), ручное назначение Автора админом/возврат из архива/модерация (52).
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| CHT-01 | Поиск коллеги + диалог 1:1 | `im_people_search`, `im_open_dialog`; фильтры D-07; регистронезависимость ТОЛЬКО в Rust (SQLite `lower()`/`LIKE` не знают кириллицы) |
| CHT-02 | Комната с названием и приглашением | `im_room_create`, валидация названия 1…80, системные строки |
| CHT-03 | Добавление/исключение/выход | `im_members_add`, `im_member_remove`, `im_leave`; серверная авторизация по роли в строке участника |
| CHT-04 | Передача роли «Автор» | авто-передача (давность по `joined_at_utc`, ничья по `user_id`), ручная `im_transfer_author`, частичный UNIQUE-индекс «один Автор на комнату» |
| CHT-05 | Системные сообщения | `kind='system'`, готовый текст в `body_text` + событие в `body_json` |
| CHT-06 | Вернувшийся/новый видит всю историю | `visible_from_seq = 0` (меняет Фазу 43: сейчас `last+1`) |
| CHT-12 | Диалог с отключённым — чтение; комната не бесхозная | вычисляемый `read_only` по `users`, вывод отключённого из комнат, автоархив |
| CHT-13 | Закрепление бесед | таблица `im_pins`, лимит 10 в транзакции писателя |
| RTE-09 | Только документ разрешённой схемы | Rust-валидатор (обход `serde_json::Value`) в `trackly-core`, JS-зеркало, golden-фикстура, корпус XSS, 400 + проверка «в БД ничего нет» |
</phase_requirements>

## Summary

Фаза 47 надстраивает серверные правила над готовым ядром Фазы 43 (V058, `ImService.send/sync`, `ImHub`, окно видимости). Новых внешних зависимостей не требуется: всё делается на `rusqlite` 0.41 (bundled SQLite 3.54.1, FTS5 включён флагом `-DSQLITE_ENABLE_FTS5` в `libsqlite3-sys 0.39.1/build.rs`; trigram подтверждён экспериментом ADR 0003 на тех же версиях) и `serde_json`. Версии в CLAUDE.md устарели: фактически `rusqlite 0.41`, `refinery 0.10` [VERIFIED: Cargo.toml, Cargo.lock].

Ключевые находки, меняющие план: (1) Фаза 43 выдаёт новому/вернувшемуся участнику `visible_from_seq = last_seq + 1` — это ПРЯМО противоречит CHT-06/D-11 (вся история), правится в `add_member`/`rejoin_member_on` и в тестах `im_membership.rs`; (2) пути отключения учётной записи — ТРИ, и все лежат вне `ImService`: `AuthService::update_user` (`is_active=false`), `AuthService::delete_user` (soft-delete) и `RequestService` (отклонение AD-регистрации при auto-accept, `UPDATE users SET deleted_at_utc…, is_active = 0`); каскад должен идти в той же транзакции писателя; (3) `im_sync` не вернёт беседу, у которой не вырос `last_seq` (`cursor >= last_seq → continue`), поэтому КАЖДОЕ изменение состава/роли/архива обязано порождать системное сообщение (bump seq/rev), а закрепление (не меняет seq) нужно отдавать отдельным маршрутом `im_list`; (4) SQLite `lower()` и `LIKE` регистронезависимы только для ASCII — поиск людей по ФИО фильтровать в Rust; (5) единственный Rust+JS паритет-механизм проекта — golden-фикстура в `scripts/fixtures/…` + `ui/scripts/check-*.mjs` в `pnpm lint` (образец `check-placepath-parity.mjs`).

**Primary recommendation:** одна миграция `V063__im_rooms.sql` (аддитивная: `ALTER TABLE … ADD COLUMN archived_at_utc`, `im_pins`, `im_message_revisions`, FTS5-таблица, частичный UNIQUE-индекс Автора, `PRAGMA user_version = 63;`); новый чистый модуль `trackly-core::domain::im_doc` (валидатор-обход `Value` + проекция в `body_text`); модуль композитных операций `…_on(conn)` в `trackly-infra` (чтобы `ImService`, `AuthService` и `RequestService` делили один код каскада в своей транзакции); новые маршруты — тонкие адаптеры в `http/im.rs`; positional-гейт по образцу `chat_changed_gate.rs`.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Правила членства, ролей, архива | API / Backend (`ImService` + infra `_on`) | Database (UNIQUE-индекс Автора) | клиент не должен обходить правила; решения принимаются в писателе (TOCTOU) |
| Каскад отключения пользователя | API / Backend (`AuthService`/`RequestService` вызывают infra-функцию в своей tx) | — | «в той же транзакции писателя» (D-10) |
| Валидация rich-документа | API / Backend (`trackly-core::domain::im_doc`) | Browser (JS-зеркало, только UX/редактор Фазы 49) | сервер — граница доверия; JS-зеркало не защита |
| Поиск людей | API / Backend (фильтр в Rust над `users`) | Database (выборка активных) | регистр/`ё` в SQLite не работают для кириллицы |
| Закрепление | Database (`im_pins`) | API (лимит 10 в tx) | личное состояние пользователя |
| FTS5 задел | Database | API (запись индекса при вставке) | поиск — Фаза 50 |
| Сигнал доставки | API (`ImHub` после коммита) | — | протокол Фазы 43 без изменений |

## Standard Stack

### Core (всё уже в репозитории, новых зависимостей НЕТ)
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| rusqlite (bundled) | 0.41 | SQL, FTS5 | [VERIFIED: Cargo.toml `rusqlite = 0.41`, feature `bundled`, `functions`] |
| refinery | 0.10 | миграции V063 | [VERIFIED: Cargo.toml]; `build.rs` инфра-крейта следит за `../../migrations` |
| serde_json | workspace | обход документа, канонизация | уже зависимость `trackly-core` |
| axum 0.8 / tower-sessions | workspace | маршруты `/api/v1/im_*` | существующий `http/im.rs` |
| typescript (devDep ui) | workspace | снятие типов в `check-*-parity.mjs` | прецедент `check-placepath-parity.mjs` |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Обход `serde_json::Value` с таблицей `NODE_SPECS` | Типизированные enum `#[serde(tag="type")]`+`deny_unknown_fields` (STACK.md) | enum короче, но поведение `deny_unknown_fields` на internally-tagged вариантах нужно отдельно проверять [ASSUMED]; обход «таблица разрешённого» зеркалится в JS 1-в-1 и даёт понятные причины отказа |
| Своя грамматика URL | крейт `url` 2.5.9 (есть в Cargo.lock транзитивно) | `url` (WHATWG) и JS `URL` расходятся на краях; своя короткая грамматика + golden-фикстура детерминированна на обеих сторонах |
| Снимок ревизии | Надгробие | см. «Решения для дискреции», п.4 |

**Package Legitimacy Audit:** новых внешних пакетов фаза не устанавливает — аудит не требуется (slopcheck не запускался). Рекомендация: НЕ добавлять `ammonia`, `jsonschema`, `schemars`, `prosemirror` (отвергнуто в `.planning/research/STACK.md`).

## Architecture Patterns

### System Architecture Diagram
```
 Браузерный клиент (Фаза 48)           Админка пользователей / заявки AD
        │ POST /api/v1/im_*                    │ users_update(is_active=false) | users_delete | reject register
        ▼                                      ▼
  http/im.rs (тонкие адаптеры, session_identity)   AuthService / RequestService (свой writer.execute)
        │                                      │  в той же tx вызывает infra::im_ops::detach_user_on
        ▼                                      │
  ImService  ── writer.execute(tx) ────────────┘
        │   1. членство/роль/архив читаются В ПИСАТЕЛЕ (TOCTOU)
        │   2. im_doc::validate(doc) ДО входа в писатель (чистая функция, 400)
        │   3. composite *_on(tx): строки im_members, bump seq/rev, системное сообщение, FTS, автоархив
        ▼
  SQLite (WAL, один писатель): im_conversations(+archived_at_utc) im_members im_messages
        │                       im_pins im_message_revisions im_messages_fts
        ▼  после COMMIT, вне замыкания писателя
  ImHub.publish(recipients = активные участники после изменения, ImSignal::Changed{conv, rev})
        ▼
  WS im_changed → клиент делает im_sync / im_list
```

### Recommended Project Structure
```
migrations/V063__im_rooms.sql
crates/trackly-core/src/domain/im.rs            # + can_post(left, archived, peer_disabled), тексты системных строк
crates/trackly-core/src/domain/im_doc.rs        # НОВЫЙ: схема, validate_doc() -> Result<ValidDoc{canonical_json, plain_text, mentions}>
crates/trackly-core/src/domain/im_link.rs       # (или внутри im_doc) грамматика href
crates/trackly-infra/src/repos/im_sqlite.rs     # + запросы пинов/участников/ревизий/FTS
crates/trackly-infra/src/repos/im_ops.rs        # НОВЫЙ: *_on(conn) композиты: create_room_on, add_members_on, remove_on, leave_on, transfer_on, detach_user_on, archive_if_empty_on; возвращают ImEffect
crates/trackly-app/src/services/im_service.rs   # методы-обёртки + publish после await
crates/trackly-app/src/http/im.rs               # новые маршруты
crates/trackly-app/src/dto/im.rs                # новые DTO (обычный serde, specta не нужна — десктоп чат скрыт)
scripts/fixtures/chat-doc/cases.json            # golden: valid + reject + xss корпус (вымышленные имена)
packages/chat-doc/src/validate.ts               # JS-зеркало (новый пакет) ИЛИ ui/src/lib/chat/docSchema.ts
ui/scripts/check-chat-doc-parity.mjs            # гейт паритета (в `pnpm lint`)
crates/trackly-app/tests/im_*.rs                # см. Validation Architecture
```
Если JS-зеркало кладётся в новый `packages/chat-doc` — обновить `packages/README.md`, ADR 0001 (перечень пакетов) и учесть, что `check-workspace-boundaries.mjs` сканирует `packages/*/src` по маске (новый пакет подхватится, но правила B1/B2 применятся) [VERIFIED: grep скрипта]. Проще и достаточно для 47: файл в `ui/src/lib/` без зависимостей, пакет — решение Фазы 49 (там он понадобится и `link-ui`).

### Pattern 1: Композитные операции `*_on(conn)` в infra, публикация — в сервисе
**What:** вся мутация состояния беседы (строки участников + bump seq + системное сообщение + автоархив) — одна функция над `&Connection`, возвращающая `ImEffect { conversation_id, rev, recipients }`. Сервис (`ImService`, `AuthService`, `RequestService`) публикует сигнал ПОСЛЕ коммита.
**When to use:** любой путь, меняющий состав. Иначе каскад отключения пришлось бы дублировать в `auth.rs`.
**Example:**
```rust
// Паттерн существующего кода (im_service.rs::send): seq одним UPDATE…RETURNING на писателе
let seq = repo.bump_last_seq_on(&tx, conversation_id)?;
repo.insert_message_on(&tx, &ImMessageNew { kind: "system", author_user_id: None, client_msg_id: None,
    body_json: &event_json, body_text: &text, seq, rev: seq, .. })?;
// …после tx.commit() и .await: hub.publish(&recipients, ImSignal::Changed { conversation_id, rev });
```
`AuthService` сегодня не имеет `ImHub` — добавить `with_im_hub(Arc<ImHub>)` по образцу `ImService::with_im_hub` и публиковать после коммита (рядом с существующим `revoke_link_logins`).

### Pattern 2: Валидатор — таблица разрешённого + канонизация
`validate_doc(&str) -> Result<ValidDoc, DocError>`: 1) проверка размера сырой строки ДО парсинга; 2) `serde_json::from_str::<Value>`; 3) обход с таблицей `NODE_SPECS` (тип → разрешённые атрибуты/дети/метки), счётчики глубины/узлов/знаков; 4) на выходе — **перезаписанный** `serde_json::to_string(&value)` (канонический JSON: убирает дубликаты ключей «last wins» и пробелы) и плоский текст для `body_text`. В БД пишется канонический JSON, никогда клиентская строка. Клиентскому `body_text` не доверять (ARCHITECTURE.md).

### Anti-Patterns to Avoid
- **Вычищать и сохранять** (D-17 запрещает): любое нарушение → 400, ничего не пишется.
- **`lower()`/`LIKE` по ФИО в SQLite**: работает только для ASCII — «иванов» не найдёт «Иванов» [CITED: sqlite.org/lang_corefunc.html — `lower()` по умолчанию только ASCII] ; фильтровать в Rust (`to_lowercase()` + `ё→е`), выборка активных пользователей мала.
- **Состояние архива/членства читать вне писателя** при решении о записи.
- **Системная строка с `author_user_id` = актёр** и `client_msg_id`: UNIQUE `(conversation_id, author_user_id, client_msg_id)` терпит NULL, но проще `author_user_id = NULL`, актёр — в `body_json`.

## Решения для областей дискреции (рекомендации)

1. **Системные сообщения.** `kind='system'`, `author_user_id = NULL`, `client_msg_id = NULL`. `body_text` — готовый русский текст по D-06 (ФИО зафиксировано на момент события из `users.full_name`; клиентам и превью достаточно). `body_json` — событие: `{"v":1,"system":{"event":"room_created|member_added|member_left|member_removed|member_disabled|author_auto|author_transferred|room_archived","actorUserId":N|null,"targetUserId":N|null,"title":"…"}}`. Системные сообщения НЕ индексируются в FTS и не считаются непрочитанными для автора действия (учёт — Фаза 48). Пользовательские сообщения остаются `kind='text'` (как сейчас в `send`).
2. **Окно видимости выходящего.** Вставить системную строку «вышел/исключён» ПЕРВОЙ, затем `mark_left_on(left_seq = seq этой строки)` — тогда уходящий видит и собственную строку выхода, а всё последующее — нет. Для архива: строка «Комната перенесена в архив» пишется после последнего выхода, видимой не будет никому (админ — Фаза 52).
3. **Ничья «самого давнего».** `ORDER BY joined_at_utc ASC, user_id ASC` среди `left_at_utc IS NULL` + `JOIN users` с `is_active=1 AND deleted_at_utc IS NULL AND is_system=0`. Секундное разрешение `joined_at_utc` делает ничьи частыми (создание комнаты с N участниками в одной tx) — детерминизм через `user_id` обязателен.
4. **D-13: снимок ревизии (рекомендуется), не надгробие.** Таблица `im_message_revisions(message_id, rev, body_json, body_text, deleted INTEGER, PRIMARY KEY(message_id, rev))`; репозиторий `snapshot_message_revision_on(conn, message_id)` (пишет ТЕКУЩЕЕ состояние перед любой правкой/удалением). Окно исключённого: сообщение с `seq <= left_seq` и `rev <= left_seq` — из `im_messages`; с `rev > left_seq` — из `im_message_revisions` последняя запись с `rev <= left_seq`. В 47 правок нет (Фаза 50), поэтому тестировать прямым `INSERT`-ом «правки» через функцию снимка + гейт на Фазу 50 («каждый UPDATE im_messages, меняющий body_/deleted_, вызывает snapshot»). Запасной вариант (проще, но теряет текст): надгробие — отдавать такие строки с `body_json={"v":1,"tombstone":true}`; решить на планировании.
5. **Запросы короче 3 символов (для Фазы 50).** Рекомендация: ≥3 символов → FTS5 trigram; <3 → отдельный путь `LIKE` по нормализованному тексту с тем же JOIN по членству и жёстким `LIMIT`. В 47 — только индекс и тест доступности.
6. **Отметка прочтения.** Не брать в 47: `last_read_seq` уже есть в `im_members`, но маршрут + событие синхронизации между устройствами — Фаза 48 (её D-07). Единственное, что 47 обязан сделать для CHT-06: при (пере)входе `last_read_seq = last_seq` (пропущенное «лежит в ленте», непрочитанным не считается — D-11).
7. **Создание комнаты и инвайты.** Одна tx: комната → Автор (`role='creator'`) → системная «создана · Автор: ФИО» → участники (`member`) → по строке «добавлен участник» на каждого → один `publish` с итоговым `rev`.
8. **Лимиты (предложение, [ASSUMED] — подтвердить в планировании):** название 1…80 символов после `trim` (без управляющих); добавление ≤ 200 пользователей за операцию; текст сообщения ≤ 20 000 символов (новая константа `IM_MAX_TEXT_CHARS`, существующая `MAX_TEXT_CHARS = 4000` принадлежит чату заявок и остаётся); сырой JSON ≤ 262 144 байт; глубина ≤ 12; узлов ≤ 5 000; marks на текстовом узле ≤ 8 без дублей; `href` ≤ 2 048 символов; упоминаний ≤ 100; `indent` 0..=4 (UI-SPEC §7.7).

## Схема миграции V063 (аддитивная)

```sql
-- Без DROP/перестроек (урок V042: FK OFF не действует в refinery-tx).
ALTER TABLE im_conversations ADD COLUMN archived_at_utc INTEGER NULL;       -- D-05
-- Ровно один действующий Автор в комнате (CHT-04/CHT-12); вышедший получает role='member'
CREATE UNIQUE INDEX uq_im_members_one_creator
  ON im_members (conversation_id) WHERE role = 'creator' AND left_at_utc IS NULL;
CREATE TABLE im_pins (user_id INTEGER NOT NULL, conversation_id INTEGER NOT NULL,
  pinned_at_utc INTEGER NOT NULL, PRIMARY KEY (user_id, conversation_id));   -- D-16
CREATE TABLE im_message_revisions (...);                                      -- D-13
CREATE VIRTUAL TABLE im_messages_fts USING fts5(body_norm, tokenize='trigram'); -- rowid = im_messages.id
PRAGMA user_version = 63;
```
- Последняя строка — `PRAGMA user_version` [VERIFIED: V058 + память «migration_user_version_pragma»; последняя миграция V062, `last_line()`-проверка есть в `im_migration.rs`].
- `ALTER TABLE … ADD COLUMN` не пересобирает таблицу — безопасно с точки зрения урока V042. Для `im_conversations.dialog_key UNIQUE` ничего не меняется.
- Следующий номер миграции — V063 (последняя `V062__link_device_update_state.sql`) [VERIFIED: ls migrations]. Перед написанием перепроверить `ls migrations | tail`.
- FTS: обычная (не external-content) таблица с `rowid = im_messages.id`, текст нормализован `ё→е` (в Rust при вставке и в запросе). Заполняется при вставке `kind='text'` в `insert_message_on`. Бэкфилл существующих V058-сообщений в миграции: `INSERT INTO im_messages_fts(rowid, body_norm) SELECT id, replace(replace(body_text,'ё','е'),'Ё','Е') FROM im_messages WHERE kind IN ('text','user')`. Регистр trigram по умолчанию нечувствителен, русский подтверждён экспериментом ADR 0003 (rusqlite 0.41, SQLite 3.54.1) [VERIFIED: docs/adr/0003, build.rs libsqlite3-sys]. Тест миграции «FTS5+trigram доступен» = `MATCH`-запрос по русской подстроке в `im_migration.rs`.
- DTO `rowid`-связь с правкой/удалением (Фаза 50) — её обязанность: DELETE+INSERT в FTS.

## Маршруты (все `POST /api/v1/…`, тонкие адаптеры; Tauri-близнецов нет — D-02 Фазы 43)

| Маршрут | Тело | Ответ | Правила |
|---------|------|-------|---------|
| `im_people_search` | `{query, limit?}` | `[{userId, fullName}]` | D-07/D-08; limit ≤ 50; пустой query — первые N по алфавиту; нет `user_id` → 403 |
| `im_open_dialog` | `{peerUserId}` | `ImConversationDto` | self → 400 (D-09); peer неактивен/`is_system`/удалён → 404; идемпотентно по `dialog_key`; `visible_from_seq=0` обоим |
| `im_room_create` | `{title, memberUserIds[]}` | `ImConversationDto` | название D-15; участники ≤ потолка; неактивные отброшены → 400 |
| `im_members_add` | `{conversationId, userIds[]}` | `ImConversationDto` | только Автор (403 иначе, D-12); архив → 403; возврат вышедшего: `joined_at_utc=now`, `visible_from_seq=0`, `last_read_seq=last_seq`, `role='member'`, `left_*=NULL` |
| `im_member_remove` | `{conversationId, userId}` | то же | только Автор; цель ≠ сам (для себя — `im_leave`); цель должна быть активным участником |
| `im_leave` | `{conversationId}` | то же | только комнаты (диалог → 400); если Автор — передача роли, если некому — автоархив |
| `im_transfer_author` | `{conversationId, userId}` | то же | только Автор; цель — активный участник (JOIN users активен); прежний Автор → `member` |
| `im_members_list` | `{conversationId}` | `[{userId, fullName, role, joinedAtUtc}]` | только активные участники; вышедшему — 403 |
| `im_pin` | `{conversationId, pinned}` | `{pinnedCount}` | членство есть (в т.ч. read-only); >10 → 400 «Можно закрепить не более 10 бесед»; в одной tx с проверкой счёта |
| `im_list` | `{}` | `{conversations:[ImConversationSummaryDto]}` | сводка без сообщений: роль, `pinnedAtUtc`, `archived`, `readOnlyReason`, для диалога `peerUserId/peerFullName/peerDisabled`, превью последнего сообщения. Порядок: закреплённые, затем по последнему сообщению (D-16) |
| `im_send` (расширить) | `{…, text?, doc?, replyToId?}` | как сейчас | ровно одно из `text`/`doc`; `doc` → `im_doc::validate` → 400; `text` → как сейчас, но с лимитом 20 000; `replyToId` — сообщение той же беседы из видимого окна |

`ImConversationDto` дополнить аддитивно (`myRole`, `archived`, `readOnlyReason: "left"|"archived"|"peer_disabled"|null`, `pinnedAtUtc`, `peerUserId`, `peerFullName`) — клиентов `im_*` пока нет (grep: только `ui/src/bindings.ts` упоминание, Link не потребляет) [VERIFIED: grep crates/link-app, link-proto, link-ui, packages]. `read_only` оставить (Link 44 ждёт его).

**Закрепление и `im_sync`:** `pin` не меняет `last_seq`, поэтому `im_sync` его не доставит (`cursor >= last_seq → continue`). Решение: `pinnedAtUtc` отдаёт `im_list`; клиент вызывает его при ресинке и после локального закрепления. Синхронизация закрепа между устройствами одного пользователя «вживую» — открытый вопрос (нужен новый кадр WS, а это меняет протокол Link).

**Запись и read-only (вычисляется, не хранится):** `can_post = member.left_at IS NULL AND conv.archived_at IS NULL AND (kind='room' OR peer_active)`, где `peer_active` — второй участник диалога с `users.is_active=1 AND deleted_at_utc IS NULL`. Решение принимается ВНУТРИ писателя (расширить `domain::im::can_post`). Replay остаётся раньше `can_post` (контракт D-11 Фазы 43). Для `sync`/`im_list` `read_only` — тот же вычислитель (один источник правды).

## Все пути отключения учётной записи (D-10) — нашёл по коду

| Путь | Файл | Что делает | Действие |
|------|------|-----------|----------|
| `users_update` с `isActive=false` | `crates/trackly-app/src/services/auth.rs::update_user` (~1827) | `UPDATE users SET is_active = COALESCE(…)` | в той же tx, если `deactivates` — `detach_user_on` |
| `users_delete` | `auth.rs::delete_user` (~2012) | soft-delete `deleted_at_utc` | то же |
| Отклонение AD-регистрации (auto-accept) | `services/request_service.rs` (~1133) | `UPDATE users SET deleted_at_utc = ?1, is_active = 0` | то же |
Остальные `UPDATE users` — оживление (`is_active=1`, `deleted_at_utc=NULL`: `auth.rs` ~689/743, `request_service.rs` ~988/995) — каскада не требуют (автовозврата нет). Системного администратора деактивировать/удалить нельзя (проверки уже есть). [VERIFIED: grep «UPDATE users SET» по crates/*/src]. Гейт: исходный positional-тест в духе `chat_changed_gate.rs` — каждое `UPDATE users`, выставляющее `is_active = 0`/`deleted_at_utc = ?`, обязано быть в одной функции с вызовом `detach_user_on`; мутационная проверка на реальном исходнике, якорь неуникален — проверять `count == 1` (уроки `mutation_test_anchor_must_be_unique`, `counting_gate_blind_to_order`).

Порядок для отключённого Автора (D-06): «Участник отключён: ФИО» → затем «Новый Автор: ФИО». `detach_user_on` обходит все комнаты, где пользователь активен: строка отключения → `mark_left_on` → если был Автор — передача (или автоархив, если никого не осталось). Возвращает `Vec<ImEffect>`; сервис-вызыватель публикует после коммита.

## Схема rich-документа (RTE-09, D-17…D-21)

Обёртка уже существует: `{"v":1,"doc":{"type":"doc","content":[…]}}` (`body_doc_json`). Именование узлов — совместимое с ProseMirror/TipTap JSON (ARCHITECTURE.md, STACK.md; Фаза 49 использует TipTap 3). Таблицы в RTE-01…08 нет — НЕ включать.

| Узел | Атрибуты (всё остальное — отказ) | Дети |
|------|----------------------------------|------|
| `doc` | — | блоки ≥ 1 |
| `paragraph` | `textAlign` ∈ left/center/right, `indent` 0..4 | inline* |
| `heading` | `level` 1..6, `textAlign`, `indent` | inline* |
| `blockquote` | — | блоки |
| `bulletList` / `orderedList` | `start` (целое ≥ 1, только ordered) | `listItem`+ |
| `listItem` | — | блоки |
| `codeBlock` | `language` (`^[a-z0-9+#.-]{0,20}$`) | один `text` без marks |
| `hardBreak` | — | — |
| `text` | `text` (непустая строка) + `marks` | — |
| `mention` | `kind` ∈ user/all, `userId` (целое, для user), `label` (строка ≤ 100) | — |
| `emoji` | `char` (эмодзи-последовательность ≤ 16 знаков, без `<>&"'` и управляющих) | — |
| `image` | `attachmentId` (целое > 0) — НИКАКОГО `src`/`url` (D-20) | — |
| `attachment` | `attachmentId` (целое > 0) (плитка файла, RTE-08) | — |
Marks: `bold`, `italic`, `underline`, `strike`, `subscript`, `superscript`, `code` (без атрибутов); `link` (`href`). `subscript`+`superscript` вместе — отказ. «Ответ» (RTE-06) — НЕ узел документа: он хранится колонкой `reply_to_id` (есть в V058); сервер проверяет принадлежность беседе и окно видимости. «@все» — только Автор или администратор (решение вехи v1.5): проверять в `send` при `mention.kind='all'`. `mention.userId` должен быть активным участником комнаты (иначе 400) — извлечённый список возвращается для будущей таблицы `im_mentions` (Фаза 51; в 47 не создавать).

**Грамматика `href` (D-19) — одна на Rust и JS:**
1. Любой код ≤ U+0020, U+007F–U+009F, U+00A0, U+1680, U+2000–U+200F, U+2028–U+202F, U+205F–U+206F, U+3000, U+FEFF в строке — отказ, кроме пробела внутри пути UNC/`file://` (пробел U+0020 разрешён там; прочее — всё равно отказ). Явный список, не `char::is_whitespace`/`\s` — они расходятся (JS `\s` включает U+FEFF, Rust — U+0085). Длина ≤ 2 048.
2. Схема — до первого `:`; сравнение без регистра; допустимы только `http`, `https`, `mailto`, `file`. Строка без схемы (`//evil`, `/x`, `#x`, `\\…` обрабатывается п.4) — отказ.
3. `http(s)://` + непустой authority: нет userinfo (`@`), нет `\`, `<>"'` и backtick; хост непустой. `mailto:` + непустой адрес без управляющих. Юникод в хосте допустим (интранет-имена).
4. UNC: `\\` + хост + `\` + ресурс (оба непусты). Отказ: хост `.`/`?` (`\\.\`, `\\?\C:\` — устройство/локальный путь), `localhost`, `127.x.x.x`, `::1`. Прямой слэш-UNC (`//host/share`) НЕ принимать.
5. `file://` + непустой хост ∉ {`localhost`, `127.*`, `::1`, одиночная буква диска}; `file:///…` и `file://localhost/…` — отказ.
6. Локальные пути `C:\…`, `C:/…` — схема из 1 буквы → отказ (они не из списка).

**Проекция `body_text`:** обход дерева, блоки через `\n`, `mention` → `@label`, `emoji` → `char`, `image`/`attachment` → пусто (превью «Изображение»/«Файл» строит клиент); ограничение 20 000 знаков считается по проекции.

Обычный текст `<script>alert(1)</script>` внутри `text`-узла — допустимое содержимое (это данные, рендер — через текстовые узлы Svelte, не `{@html}`); отказывают структурные нарушения: узел `html`/`script`/`iframe`, неизвестный атрибут (`onclick`, `style`, `src`, `class`), неразрешённая метка, `javascript:` в `href`. Гейт для Фазы 48/49: запрет `{@html` в коде рендера чата (грепгейт с мутацией).

**Golden-фикстура и паритет.** Файл `scripts/fixtures/chat-doc/cases.json`: `[{ "name", "doc" (строка JSON или объект), "expect": "ok"|"reject", "reason"?, "plainText"? }]` — минимум 25 валидных (каждый узел/метка/атрибут) и ≥ 60 отказных, из них корпус XSS (`javascript:`, `JaVaScRiPt:`, `java\tscript:`, `&#106;avascript:`, `data:text/html`, `vbscript:`, `file:///C:/…`, `file://localhost/…`, `\\?\C:\…`, `//evil.com`, `<img onerror>` как неизвестный узел/атрибут, `image.src=http://…`, лишние ключи, глубина 13, 5 001 узел, дубль ключей, `userinfo`, bidi-метки в `href`, NUL в тексте, не-объект в `content` и т.п.). ТОЛЬКО вымышленные имена и хосты (`srv-demo`, `Иванов И.И.`) — требование приватности; `scripts/check-privacy.mjs` запустить до коммита. Rust читает фикстуру как `include_str!("../../../../scripts/fixtures/…")` (образец `domain/places.rs:918`); JS — `ui/scripts/check-chat-doc-parity.mjs` (транспиляция TS в data:-URL как в `check-placepath-parity.mjs`, `--selftest` и мутация, подключить в `ui/package.json` `lint`; Node 20-совместимо — урок `ci_node20_vs_local_node24`). Дополнительно: проверка `plainText` обеими сторонами.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Атомарный счётчик seq/rev | свой счётчик | `bump_last_seq_on` (`UPDATE … RETURNING`) | уже в писателе |
| Идемпотентность отправки | своя | существующий replay `im_send` | контракт Link |
| Рассылка сигнала | свой WS-кадр | `ImHub.publish` после коммита | протокол Фазы 43; новые кадры ломают клиент Link |
| Дедупликация диалога | поиск по участникам | `dialog_key` (`dialog_key(a,b)`) + UNIQUE | уже есть |
| Паритет Rust/JS | сверка «на глаз» | golden-фикстура + `check-*-parity.mjs` | прецедент 39.1: зеркало разошлось и никто не заметил |
| Санитизация HTML | `ammonia`/regex | отказ по схеме JSON | HTML в БД не хранится |
| Регистронезависимый поиск кириллицы | SQL `lower()`/`LIKE` | Rust-фильтр (либо trigram FTS в Фазе 50) | SQLite lower ASCII-only |

## Runtime State Inventory
Не rename/refactor-фаза — не применимо. Но поведенческое изменение данных: существующие строки `im_members` Фазы 43 (dev-БД, тесты) имеют `visible_from_seq = last+1` для «новых» — миграция НЕ переписывает их; новая семантика действует с V063 (в проде чат ещё не использовался: UI — Фаза 48) [ASSUMED, подтвердить: Link/клиентов `im_*` в эксплуатации нет].

## Common Pitfalls

### Pitfall 1: `visible_from_seq` Фазы 43 противоречит CHT-06
**What goes wrong:** `add_member`/`rejoin_member_on` ставят `last+1` — вернувшийся не видит историю.
**How to avoid:** `visible_from_seq = 0` во всех путях входа; обновить `crates/trackly-app/tests/im_membership.rs`, `im_repo.rs`, `im_sync.rs` (они фиксируют старое поведение); `last_read_seq = last_seq` при входе.
**Warning signs:** красные тесты окна видимости.

### Pitfall 2: изменение не доезжает до клиента (нет роста `last_seq`)
**What goes wrong:** смена Автора/архив/состава без системного сообщения — `im_sync` «актуальные беседы отсутствуют в ответе».
**How to avoid:** каждое такое событие = системное сообщение (bump seq/rev). Закрепление — отдельно через `im_list`.

### Pitfall 3: spa_fallback маскирует маршруты
Новый маршрут без регистрации в `router()` вернёт JSON 404 (после F17 это уже не index.html 200), но тест всё равно обязан бить КАЖДЫЙ маршрут и проверять `application/json` (как `im_http.rs`) [VERIFIED: `spa_fallback` в `http/mod.rs`].

### Pitfall 4: регистронезависимость кириллицы в SQLite
Поиск людей через `LIKE`/`lower()` не найдёт «иванов». Фильтр в Rust; тест на «ИВАНОВ»/«иванов»/«Ёлкин»↔«елкин».

### Pitfall 5: Рассинхрон «границы вне писателя»
Проверка `is Author`/`archived`/`peer active` вне `writer.execute` — гонка с отключением. Всё читать внутри замыкания.

### Pitfall 6: частичный UNIQUE Автора и порядок UPDATE
При передаче роли сначала `UPDATE role='member'` старому Автору, затем `role='creator'` новому — иначе нарушение `uq_im_members_one_creator` (проверяется на каждую строку). При выходе Автора его строка получает `role='member'` и `left_*`.

### Pitfall 7: каскад отключения теряет сигнал
Вызывающие `AuthService`/`RequestService` не имеют хаба; без `with_im_hub` комнаты изменятся молча. Тест через `ImHub.subscribe` на участнике после `users_update(is_active=false)` (образец `im_ws_fanout.rs`).

### Pitfall 8: расхождение «пробела» между Rust и JS
См. грамматику href п.1: явный набор кодовых точек, golden-кейсы с U+0085, U+FEFF, U+00A0.

### Pitfall 9: канонизация и дубликаты ключей
`{"type":"paragraph","type":"script"}` — `serde_json::Value` берёт последнее. Хранить канонический JSON из проверенного `Value`, а не исходную строку; кейс в корпусе.

### Pitfall 10: executors сдают «зелено по своим файлам»
Прогон скоупить по целям, полный — один раз на границе волны (уроки `executor_file_scope_vs_package_gate`, `cargo_no_concurrent_test`); UI-гейты (`pnpm lint`, `svelte-check`) — отдельные команды.

## Code Examples

### Проверка FTS5 trigram в тесте миграции
```rust
// Source: паттерн crates/trackly-infra/tests/im_migration.rs + эксперимент ADR 0003
let conn = trackly_infra::test_support::test_db();
conn.execute("INSERT INTO im_messages_fts(rowid, body_norm) VALUES (1, 'принтер в бухгалтерии')", []).unwrap();
let n: i64 = conn.query_row(
    "SELECT COUNT(*) FROM im_messages_fts WHERE im_messages_fts MATCH ?1", ["\"бухгалт\""], |r| r.get(0)).unwrap();
assert_eq!(n, 1);                 // подстрока ≥ 3 символов, регистр не важен
// запрос из 2 символов trigram не находит — подтверждено ADR 0003
```
Запрос оборачивать в кавычки FTS-строки (экранировать `"` → `""`) — иначе пользовательский ввод становится синтаксисом FTS5 (Фаза 50, но helper нормализации `norm_yo()` создать в 47 в `trackly-core` и использовать при индексации).

### Нормализация `ё→е`
```rust
pub fn norm_fts(s: &str) -> String { s.replace('ё', "е").replace('Ё', "Е") }
```

## State of the Art

| Old | Current | Impact |
|-----|---------|--------|
| CLAUDE.md: rusqlite 0.39 / refinery 0.8 | фактически 0.41 / 0.10 | брать версии из Cargo.toml |
| Фаза 43: окно новичка `last+1` | Фаза 47: вся история (D-11) | правка кода и тестов |
| Роль «Создатель» (UI-SPEC 46) | «Автор» (D-01) | тексты 47 — «Автор»; `role='creator'` в БД не меняется |

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `deny_unknown_fields` на internally-tagged enum работает как ожидается | Alternatives | выбран обход `Value`, риск нулевой |
| A2 | Конкретные лимиты (200 участников, 256 КиБ, глубина 12, 5 000 узлов, 100 упоминаний, indent ≤ 4) | Решения п.8 | D-14/D-21 отдали числа планировщику; подтвердить |
| A3 | Проверку существования `attachmentId` откладываем (вложений чата `im_*` ещё нет); 47 проверяет только форму | Схема | если нужна проверка сейчас — нужна таблица/владелец вложений для `im` (Фаза 49) |
| A4 | Клиентов `im_*` в эксплуатации нет → изменение `visible_from_seq` безопасно | Runtime State | иначе нужна миграция данных |
| A5 | Список кодовых точек «пробелов» в грамматике href достаточен | Схема | пробел в обходе — расхождение Rust/JS; закрыть golden-кейсами |
| A6 | Диалог нельзя «покинуть» (`im_leave` → 400); «Убрать из списка» — Фаза 48 | Маршруты | если нужен выход из диалога — отдельное решение |
| A7 | Системная строка выхода/исключения видна уходящему (left_seq = её seq) | Решения п.2 | косметика окна |

## Open Questions

1. **Живая синхронизация закрепа между устройствами пользователя.**
   - Известно: `im_changed` несёт только `conversationId`/`rev`; `pin` не меняет seq; клиентов Link ждёт протокол Фазы 43.
   - Неясно: нужен ли новый кадр WS (например `im_list_changed` в личный канал).
   - Рекомендация: в 47 — только `im_list`; новый кадр — решение Фазы 48 при необходимости (согласовать с Link: он должен игнорировать неизвестные кадры — проверить в `link-app`).
2. **Существование вложения для `image`/`attachment`.** Рекомендация: форма в 47, владелец/существование — Фаза 49 (A3).
3. **Снимок или надгробие (D-13).** Рекомендован снимок; планировщик может выбрать надгробие, если нужно уменьшить объём.
4. **Объём `im_list` превью:** какой вид превью для системных/удалённых/вложений отдавать сервером (§6.2 UI-SPEC) — рекомендация: `lastMessage {kind, authorUserId, bodyText, createdAtUtc}`, остальное решает клиент Фазы 48.
5. **specta-типы для Фазы 48.** DTO — обычный serde (как Фаза 43); TS-типы клиент пишет сам. Если Фаза 48 захочет specta — дополнить DTO атрибутами.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust toolchain + cargo | все тесты | ✓ (в репозитории `rust-toolchain.toml`) | — | — |
| Node + pnpm | JS-зеркало, `check-*.mjs` | ✓ (workspace) | CI использует Node 20 — гейты гонять и на 20 | — |
| SQLite FTS5 trigram | задел поиска | ✓ | 3.54.1 (bundled `libsqlite3-sys 0.39.1`, `-DSQLITE_ENABLE_FTS5`) | — |
| slopcheck / новые пакеты | — | не требуется | — | — |
Системный `sqlite3` macOS эту БД не парсит (индекс V044) — для ручной проверки брать brew/python (память `devdb_wal_swap_and_sqlite_cli`). Xcode-лицензия: при exit 69 при линковке — `DEVELOPER_DIR=/Library/Developer/CommandLineTools`.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | cargo test (Rust, tokio-тесты на `AppCtx`/`build_router` + `oneshot`); Node-скрипты `check-*.mjs` |
| Config file | `crates/trackly-app/tests/im_support/mod.rs` (хелперы `build_ctx`, `seed_user`, `ident`), `crates/trackly-infra::test_support::test_db` |
| Quick run command | `cargo test -p trackly-core --lib domain::im` (и `domain::im_doc`) |
| Full suite command | НЕ гонять сплошной cargo локально; на границе волны — одна команда `ci-full` (см. память `cargo_full_suite_warm_vs_cold`), в фоне, одним процессом |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| CHT-01 | поиск людей (фильтры D-07, регистр/ё, self-диалог 400, дедуп диалога) | router + unit | `cargo test -p trackly-app --test im_people` | ❌ Wave 0 |
| CHT-02 | создание комнаты: название 1…80, участники, системные строки | integration | `cargo test -p trackly-app --test im_rooms` | ❌ Wave 0 |
| CHT-03 | add/remove/leave: права Автора, возврат только Автором, историю видно целиком | integration | `cargo test -p trackly-app --test im_membership` (расширить) | ✅ (править: `last+1`→0) |
| CHT-04 | авто-передача (давность, ничья), ручная передача, один Автор (UNIQUE) | integration + repo | `cargo test -p trackly-app --test im_author_role` ; `cargo test -p trackly-infra --test im_repo` | ❌ Wave 0 / ✅ расширить |
| CHT-05 | тексты D-06, порядок «отключён → Новый Автор», `left_seq` включает строку выхода | integration | `cargo test -p trackly-app --test im_system_messages` | ❌ Wave 0 |
| CHT-06 | вернувшийся видит всё, непрочитанных нет до возврата; снимок ревизии для исключённого | repo + integration | `cargo test -p trackly-infra --test im_repo` ; `cargo test -p trackly-app --test im_sync` | ✅ расширить |
| CHT-12 | отключение (3 пути) → вывод из комнат + передача; диалог read-only и снова пишется; автоархив, запись в архив 403 | integration | `cargo test -p trackly-app --test im_user_disable` | ❌ Wave 0 |
| CHT-12 (гейт) | каждый `UPDATE users` с отключением вызывает `detach_user_on` | source gate | `cargo test -p trackly-app --test im_disable_paths_gate` | ❌ Wave 0 |
| CHT-13 | закреп, лимит 10 (11-я 400), личность закрепа, порядок `im_list` | router | `cargo test -p trackly-app --test im_pins` | ❌ Wave 0 |
| RTE-09 | валидатор по golden-фикстуре (ok/reject/plainText) | unit | `cargo test -p trackly-core --lib domain::im_doc` | ❌ Wave 0 |
| RTE-09 | XSS-корпус через `im_send`: 400 и `COUNT(*) FROM im_messages` не вырос | router | `cargo test -p trackly-app --test im_doc_xss` | ❌ Wave 0 |
| RTE-09 | паритет JS↔Rust | node | `node ui/scripts/check-chat-doc-parity.mjs --selftest && node ui/scripts/check-chat-doc-parity.mjs` | ❌ Wave 0 |
| FTS/схема | V063: `user_version=63`, FTS5+trigram доступен, `ALTER`-колонка, индексы | migration | `cargo test -p trackly-infra --test im_migration` | ✅ расширить |
| Сигналы | im_changed после каждого мутатора; не публикуется при отказе | integration | `cargo test -p trackly-app --test im_ws_fanout` ; `--test im_changed_gate` (positional) | ✅ расширить / ❌ gate Wave 0 |
| Маршруты | каждый новый `/api/v1/im_*` отвечает JSON (не index.html), 401 без сессии, 403 без `user_id` | router | `cargo test -p trackly-app --test im_http` | ✅ расширить |

### Sampling Rate
- **Per task commit:** точечный `cargo test -p <crate> --test <файл>` по затронутому; `node ui/scripts/check-chat-doc-parity.mjs` при правке схемы
- **Per wave merge:** все `im_*` тесты `trackly-app` по одному (`--test` по очереди, не параллельно с другим cargo), `cargo test -p trackly-core --lib`, `cargo test -p trackly-infra --test im_repo --test im_migration`
- **Phase gate:** один сплошной прогон `ci-full` на границе волны в фоне; затем `cargo fmt --check`, `cargo clippy -D warnings`, `pnpm --dir ui lint` (включает parity-гейт), `pnpm --dir ui check` (svelte-check — отдельная команда)

### Wave 0 Gaps
- [ ] `scripts/fixtures/chat-doc/cases.json` — golden + XSS корпус (RTE-09)
- [ ] `crates/trackly-core/src/domain/im_doc.rs` с тестом по фикстуре
- [ ] `ui/scripts/check-chat-doc-parity.mjs` + JS-зеркало + строка в `ui/package.json` `lint` (+ `--selftest`, и пункт в `check-lint-selftest-wiring.mjs`, если он требует регистрации новых скриптов)
- [ ] тест-файлы `im_people`, `im_rooms`, `im_author_role`, `im_system_messages`, `im_user_disable`, `im_pins`, `im_doc_xss`, гейты `im_disable_paths_gate`, `im_changed_gate`
- [ ] расширить `im_support` хелперами (`seed_user` с `is_active`, `seed_room`, чтение системных сообщений)
- [ ] мутационная проверка гейтов на реальном исходнике, якорь `count == 1`

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no (используется существующая сессия) | `session_identity` |
| V3 Session Management | косвенно | существующий `tower-sessions` |
| V4 Access Control | yes | членство + роль «Автор» проверяются в писателе; админ НЕ получает доступ к чужим беседам (режим расследования — Фаза 52); IDOR: чужой `conversationId` → 404 |
| V5 Input Validation | yes | `im_doc::validate` (allowlist), лимиты, нормализация названия; параметризованный SQL |
| V6 Cryptography | no | — |
| V12/V13 (файлы/API) | частично | `attachmentId` только целое; `file:`/UNC ссылки не исполняются клиентом (Фазы 49/51) |

### Known Threat Patterns

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Stored XSS через rich-текст | Tampering/Elevation | схема-allowlist + отказ целиком; рендер без `{@html}`; CSP `img-src 'self' data: blob:` остаётся |
| `javascript:`/`data:`/`vbscript:` в `href` | Tampering | схема только http/https/mailto/UNC/`file://host` |
| Запуск локального файла/устройства (`file:///`, `\\?\C:\`, `\\.\`) | Elevation | отказ; клиент открывает только Проводник на папке, ничего не запускает (Фазы 49/51) |
| Внешняя картинка / трекинг-пиксель | Information Disclosure | у `image` нет `src`, только `attachmentId` |
| Обход прав клиентом (кик не-Автором, запись в архив, чужая беседа) | Elevation | все проверки на сервере внутри tx писателя |
| Утечка содержимого после исключения (правка после выхода) | Information Disclosure | окно + снимок ревизии (D-13) |
| Поиск раскрывает пользователей | Information Disclosure | выдача только `userId`/`fullName`, без логина (D-08); исключены `is_system`/отключённые |
| Дубли ключей JSON / обфускация | Tampering | хранится канонический JSON из проверенного `Value` |
| DoS: огромный/глубокий документ, 10⁵ участников | DoS | лимиты размера/глубины/узлов, потолок добавления; проверка размера ДО парсинга; лимит тела axum |
| Спуф ссылки (userinfo, bidi) | Spoofing | отказ `@` в authority, отказ управляющих/bidi кодов в `href` |

## Project Constraints (from CLAUDE.md)
- Приватность: репозиторий публичный — в фикстурах/тестах/XSS-корпусе только вымышленные имена и хосты (`Иванов И.И.`, `srv-demo`); `scripts/check-privacy.mjs` запускать до коммита; REVIEW/VERIFICATION агентов грепать до коммита.
- Стек зафиксирован: Rust, Tauri, Svelte 5, SCSS, SQLite; одна точка записи (писатель), WAL; тонкие адаптеры над общим сервисом.
- Portable: пути относительно exe — к фазе не относится.
- Язык UI — русский; тексты системных строк — по D-06.
- GSD-процесс: правки только через GSD-команды.
- Версии из CLAUDE.md устарели: смотреть `Cargo.toml` (rusqlite 0.41, refinery 0.10).

## Sources

### Primary (HIGH confidence — код репозитория)
- `migrations/V058__im_core.sql`, `docs/adr/0003-chat-model-fts-delivery.md` (§8, §11, эксперимент FTS5)
- `crates/trackly-infra/src/repos/im_sqlite.rs`, `crates/trackly-app/src/services/im_service.rs`, `im_hub.rs`, `http/im.rs`, `dto/im.rs`, `crates/trackly-core/src/domain/im.rs`, `domain/chat.rs`
- `crates/trackly-app/src/services/auth.rs` (update_user/delete_user), `request_service.rs` (~1133), `http/mod.rs::spa_fallback`
- `Cargo.toml`, `Cargo.lock` (libsqlite3-sys 0.39.1), `libsqlite3-sys-0.39.1/build.rs` (`SQLITE_ENABLE_FTS5`), `sqlite3.h` (3.54.1)
- `ui/scripts/check-placepath-parity.mjs`, `crates/trackly-core/src/domain/places.rs:918` (прецедент golden-фикстуры), `crates/trackly-app/tests/chat_changed_gate.rs` (прецедент positional-гейта)
- `.planning/research/ARCHITECTURE.md` (стр. 197), `.planning/research/STACK.md` (валидация rich-text), `46-UI-SPEC.md` §7.5/§7.7/§7.12

### Secondary (MEDIUM)
- sqlite.org core functions (`lower()` ASCII-only) — из знаний, не перепроверено в этой сессии [ASSUMED→ подтвердить тестом `lower('Иванов')` в миграционном тесте]

### Tertiary (LOW)
- Конкретные числа лимитов (A2), набор кодовых точек пробелов (A5)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — зависимости уже в репозитории, версии сверены по Cargo.toml/lock
- Architecture: HIGH — построена на прочитанном коде Фазы 43
- Pitfalls: HIGH для 1–7 (найдены по коду), MEDIUM для грамматики href
- FTS5: HIGH по доступности (флаг сборки + эксперимент ADR); живой `cargo`-пробник в этой сессии НЕ запускался (избегал сборки; тест миграции Wave 0 закроет это)

**Research date:** 2026-12-05
**Valid until:** 30 дней или до изменения V058/ADR 0003
