# Фаза 47: Чат — серверная модель - Карта паттернов

**Составлено:** 2026-12-05
**Файлов проанализировано:** 24 (новых и изменяемых)
**Аналогов найдено:** 22 / 24 (2 файла — частично, см. «Аналог не найден»)

Все примеры и имена в этом документе вымышленные. Реальных названий организации и ФИО здесь нет.

## Классификация файлов

| Новый / изменяемый файл | Роль | Поток данных | Ближайший аналог | Качество совпадения |
|---|---|---|---|---|
| `migrations/V063__im_rooms.sql` | migration | batch (DDL) | `migrations/V058__im_core.sql` | exact |
| `crates/trackly-core/src/domain/im.rs` (изменить: `can_post`, тексты системных строк) | utility | transform | он же (текущая версия) | exact |
| `crates/trackly-core/src/domain/im_doc.rs` (новый: схема, `validate_doc`) | utility | transform | `domain/im.rs::body_doc_json` + `domain/places.rs` (golden-тест) | role-match |
| `crates/trackly-core/src/domain/im_link.rs` (или внутри `im_doc`) | utility | transform | `domain/im.rs::is_valid_client_id` (чистый предикат по символам) | partial |
| `crates/trackly-infra/src/repos/im_sqlite.rs` (дополнить: пины, ревизии, FTS, участники) | repository | CRUD | он же | exact |
| `crates/trackly-infra/src/repos/im_ops.rs` (новый: композиты `*_on`) | repository / service-core | CRUD (транзакция писателя) | `ImService::create_conversation/add_member/remove_member` (замыкания писателя) | role-match |
| `crates/trackly-app/src/services/im_service.rs` (изменить: новые методы, `send` с `doc`) | service | request-response + event-driven | он же (`send`) | exact |
| `crates/trackly-app/src/services/auth.rs` (изменить: `update_user`, `delete_user`, `with_im_hub`) | service | CRUD + event-driven | он же (`revoke_link_logins`, `with_link`) | exact |
| `crates/trackly-app/src/services/request_service.rs` (изменить, ~1133: отклонение AD-регистрации) | service | CRUD | он же | exact |
| `crates/trackly-app/src/http/im.rs` (новые маршруты `im_*`) | controller / route | request-response | он же (`handler_send`, `handler_sync`) | exact |
| `crates/trackly-app/src/dto/im.rs` (новые DTO, расширение `ImConversationDto`) | model (DTO) | request-response | он же | exact |
| `scripts/fixtures/chat-doc/cases.json` | config (golden-фикстура) | batch | `scripts/fixtures/place-path/shorten-cases.json` | exact |
| `ui/src/lib/chat/docSchema.ts` (JS-зеркало валидатора) | utility | transform | `ui/src/lib/utils/placePath.ts` | exact |
| `ui/scripts/check-chat-doc-parity.mjs` | test (гейт паритета) | batch | `ui/scripts/check-placepath-parity.mjs` | exact |
| `ui/package.json` (добавить в `lint`) | config | — | строка `check-placepath-parity.mjs` в `lint` | exact |
| `crates/trackly-app/tests/im_people.rs` | test | request-response | `tests/im_http.rs` | exact |
| `crates/trackly-app/tests/im_rooms.rs`, `im_author_role.rs`, `im_system_messages.rs`, `im_pins.rs` | test | request-response | `tests/im_http.rs`, `tests/im_membership.rs` | exact |
| `crates/trackly-app/tests/im_user_disable.rs` | test | event-driven | `tests/im_ws_fanout.rs`, `tests/im_membership.rs` | role-match |
| `crates/trackly-app/tests/im_doc_xss.rs` | test | request-response | `tests/im_http.rs` (+ `count_messages` из `im_support`) | role-match |
| `crates/trackly-app/tests/im_disable_paths_gate.rs` | test (positional source gate) | batch | `tests/chat_changed_gate.rs` | exact |
| `crates/trackly-app/tests/im_changed_gate.rs` | test (positional source gate) | batch | `tests/chat_changed_gate.rs` | exact |
| `crates/trackly-app/tests/im_support/mod.rs` (расширить хелперы) | test-support | — | он же | exact |
| `crates/trackly-app/tests/im_membership.rs`, `crates/trackly-infra/tests/im_repo.rs`, `tests/im_sync.rs` (править ожидания окна) | test | request-response | они же | exact |
| `crates/trackly-infra/tests/im_migration.rs` (расширить: V063, FTS5 trigram) | test | batch | он же | exact |
| `crates/trackly-core/src/domain/` юнит-тест `im_doc` по фикстуре | test | batch | `domain/places.rs` ~стр. 905–935 | exact |

## Назначение паттернов

### `migrations/V063__im_rooms.sql` (migration, batch)

**Аналог:** `migrations/V058__im_core.sql`

Правила: только аддитивные изменения (`ALTER TABLE … ADD COLUMN`, `CREATE …`), без DROP и перестроек существующих таблиц; последняя строка — `PRAGMA user_version = 63;`. Перед созданием перепроверить `ls migrations | tail` (последняя на момент картирования — `V062__link_device_update_state.sql`).

**Образец оформления** (V058, конец файла):
```sql
CREATE INDEX idx_im_messages_rev ON im_messages (conversation_id, rev);

PRAGMA user_version = 58;
```

**Что добавить** (по RESEARCH, раздел «Схема миграции V063»): `ALTER TABLE im_conversations ADD COLUMN archived_at_utc INTEGER NULL`, частичный UNIQUE-индекс `uq_im_members_one_creator ON im_members (conversation_id) WHERE role='creator' AND left_at_utc IS NULL`, `im_pins`, `im_message_revisions`, `CREATE VIRTUAL TABLE im_messages_fts USING fts5(body_norm, tokenize='trigram')` и бэкфилл. Роль в БД остаётся `'creator'` (D-01).

**Тест миграции** — расширить `crates/trackly-infra/tests/im_migration.rs`. Готовые хелперы (стр. 1–60):
```rust
use trackly_infra::test_support::test_db;
fn cols(conn: &Connection, table: &str) -> Vec<String> { /* pragma_table_info */ }
fn last_line(file: &str) -> String { /* читает migrations/{file}, последняя строка */ }
```
Существующая проверка `assert!(v >= 59, ...)` — мягкая; для V063 добавить `last_line("V063__im_rooms.sql") == "PRAGMA user_version = 63;"` (урок: миграция без `user_version` даёт красный `ci-full`, точечные тесты слепы). Список колонок `im_conversations` в тесте (`["id","kind","title","dialog_key","created_by_user_id","created_at_utc","last_seq"]`, стр. ~70) после ALTER изменится — обновить, добавив `archived_at_utc`.

---

### `crates/trackly-core/src/domain/im.rs` (utility, transform) — изменяемый

**Аналог:** он же. Структура: константы -> чистые функции -> `#[cfg(test)] mod tests` в том же файле.

**Окно видимости и право писать** (стр. 57–81) — то, что меняется:
```rust
pub fn member_window(visible_from_seq: i64, left_seq: Option<i64>) -> VisibleWindow { ... }

/// Писать в беседу может только не вышедший участник.
pub fn can_post(left_at_utc: Option<i64>) -> bool {
    left_at_utc.is_none()
}
```
Расширить `can_post` до `(left_at_utc, archived_at_utc, kind, peer_active)` (RESEARCH, «Запись и read-only»): единый вычислитель для `send`, `sync` и `im_list`. Тесты в том же модуле по образцу `can_post_only_for_active`. Тексты системных строк D-06 — константы/функции форматирования здесь же (чистые, тестируются без БД). Добавить `norm_fts(s) -> String` (`ё→е`, `Ё→Е`).

Обёртка документа (стр. 27–41) — `body_doc_json` остаётся для простого текста; `im_doc` валидирует именно эту форму `{"v":1,"doc":{"type":"doc","content":[...]}}`.

---

### `crates/trackly-core/src/domain/im_doc.rs` (utility, transform) — новый

**Ближайший аналог по форме:** `domain/im.rs` (чистый модуль, без IO, тесты внутри) + golden-тест из `domain/places.rs`.

**Golden-тест — копировать как есть** (`crates/trackly-core/src/domain/places.rs`, стр. ~905–935):
```rust
const RAW: &str =
    include_str!("../../../../scripts/fixtures/place-path/shorten-cases.json");
let fixture: Fixture = serde_json::from_str(RAW).expect("фикстура — валидный JSON");
assert!(
    fixture.cases.len() >= 20,
    "фикстура подозрительно похудела ({} кейсов) — её урезали вместо того, \
     чтобы починить формулу?",
    fixture.cases.len()
);
for case in &fixture.cases { /* вызвать боевую функцию, сравнить с case.expected */ }
```
Для `im_doc` путь — `../../../../scripts/fixtures/chat-doc/cases.json`; нижняя граница числа кейсов выше (RESEARCH: ≥25 валидных и ≥60 отказных). Сверять и `ok/reject`, и `plainText`.

**Ядро:** `validate_doc(&str) -> Result<ValidDoc{canonical_json, plain_text, mentions}, DocError>`: проверка размера сырой строки до парсинга -> `serde_json::from_str::<Value>` -> обход по таблице `NODE_SPECS` со счётчиками глубины/узлов/знаков -> `to_string(&value)` (канонизация). Таблица узлов, меток и грамматика `href` — в RESEARCH, разделы «Схема rich-документа» и «Грамматика href»; явный набор кодовых точек пробелов, не `char::is_whitespace`.

**Ошибка:** `AppError::Validation { field, message }` — как в `im_service.rs` (`validation("text", "...")`), HTTP-слой отдаёт 400.

---

### `crates/trackly-infra/src/repos/im_sqlite.rs` (repository, CRUD) — дополнение

**Аналог:** он же. Нулевой по размеру репозиторий, функции `*_on(&self, conn: &Connection, ...) -> Result<_, AppError>`, все запросы параметризованы, ошибки через `.map_err(map_rusqlite)`.

**Импорты** (стр. 7–11):
```rust
use rusqlite::{params, Connection, OptionalExtension, Row};
use trackly_core::domain::im::VisibleWindow;
use trackly_core::error::AppError;
use crate::error_conversions::map_rusqlite;
```

**Шаблон новой функции** (стр. 189–205, `mark_left_on`):
```rust
pub fn mark_left_on(&self, conn: &Connection, conversation_id: i64, user_id: i64,
                    now: i64, left_seq: i64) -> Result<(), AppError> {
    conn.execute(
        "UPDATE im_members SET left_at_utc = ?3, left_seq = ?4 \
         WHERE conversation_id = ?1 AND user_id = ?2",
        params![conversation_id, user_id, now, left_seq],
    )
    .map_err(map_rusqlite)?;
    Ok(())
}
```

**Изменения существующих функций (Фаза 47 владеет ими):**
- `rejoin_member_on` (стр. 207–221) сейчас пишет только `left_*=NULL, visible_from_seq=?3`. По D-02/D-11/D-12 должна ещё: `joined_at_utc = now`, `visible_from_seq = 0`, `last_read_seq = last_seq`, `role = 'member'`.
- `insert_member_on` (стр. 138–154) принимает `visible_from_seq` параметром; для входа в Фазе 47 всегда 0, `last_read_seq` — `last_seq` при добавлении в существующую комнату.
- `ImConversationRow` (стр. 19–27) и `map_conv` (стр. 86–96) получают `archived_at_utc: Option<i64>`; `conversations_of_user_on` (стр. 307–327) читает колонки по позиции (`map_member(r, 7)`) — при добавлении колонки сдвигать смещение аккуратно.
- `insert_message_on` (стр. 267–290): для `kind='text'` дописать запись в `im_messages_fts` (с `norm_fts`); системные (`kind='system'`) не индексируются.

**Seq/rev** — копировать как есть (стр. 225–237), единственный источник `seq`:
```rust
conn.query_row(
    "UPDATE im_conversations SET last_seq = last_seq + 1 WHERE id = ?1 RETURNING last_seq",
    [conversation_id], |r| r.get(0),
).map_err(map_rusqlite)
```

**Передача роли** (RESEARCH, Pitfall 6): сначала `UPDATE role='member'` прежнему Автору, затем `role='creator'` новому — иначе нарушится `uq_im_members_one_creator`. Выбор преемника: `ORDER BY joined_at_utc ASC, user_id ASC` среди активных участников с `JOIN users` (`is_active=1 AND deleted_at_utc IS NULL AND is_system=0`).

---

### `crates/trackly-infra/src/repos/im_ops.rs` (repository / composite, транзакция писателя) — новый

**Ближайший аналог:** замыкания писателя в `ImService::create_conversation`, `add_member`, `remove_member` (`im_service.rs` стр. 209–327): `conn.transaction()` -> набор `repo.*_on(&tx, …)` -> `tx.commit()`.

**Цель модуля:** вынести эту последовательность в функции над `&Connection`, возвращающие `ImEffect { conversation_id, rev, recipients }`, чтобы `ImService`, `AuthService` и `RequestService` вызывали один код каскада в СВОЕЙ транзакции (D-10). Публикация сигнала — не здесь, а в сервисе после коммита.

**Порядок внутри `leave/remove`** (RESEARCH, решение 2): вставить системную строку первой (`bump_last_seq_on` -> `insert_message_on(kind:"system", author_user_id: None, client_msg_id: None)`), затем `mark_left_on(..., left_seq = seq этой строки)`. Для отключённого Автора: «Участник отключён» -> «Новый Автор».

**Образец вставки системного сообщения** (по форме `send`, `im_service.rs` стр. 147–160):
```rust
let seq = repo.bump_last_seq_on(&tx, conversation_id)?;
repo.insert_message_on(&tx, &ImMessageNew {
    conversation_id, seq, rev: seq, kind: "system",
    author_user_id: None, client_msg_id: None,
    body_json: &event_json, body_text: &text, created_at_utc: now,
})?;
```
Любое изменение состава, роли или архива обязано порождать системное сообщение, иначе `im_sync` не доставит беседу (`cursor >= last_seq -> continue`, Pitfall 2).

---

### `crates/trackly-app/src/services/im_service.rs` (service, request-response + event-driven) — изменяемый

**Аналог:** он же, метод `send` (стр. 99–207).

**Импорты** (стр. 8–27) — добавить `im_doc::validate_doc`, `norm_fts`, новые DTO.

**Шаблон метода-мутатора** (копировать скелет `send`):
```rust
let repo = self.repo.clone();
let now = self.clock.unix_seconds();
let written = self.writer.execute(move |conn| {
    let tx = conn.transaction().map_err(map_rusqlite)?;
    // Всё, от чего зависит решение (роль, архив, активность собеседника), читается здесь, в писателе.
    let member = repo.member_row_on(&tx, conversation_id, user_id)?
        .ok_or(AppError::NotFound { entity: "im_conversation", id: conversation_id })?;
    if !can_post(member.left_at_utc) { return Err(AppError::Forbidden); }
    ...
    tx.commit().map_err(map_rusqlite)?;
    Ok(...)
}).await?;
// D-04: только после коммита, вне замыкания писателя
if let Some(hub) = &self.hub {
    hub.publish(&recipients, ImSignal::Changed { conversation_id, rev });
}
```

**Правила, которые нельзя ломать:**
- Replay (`find_by_client_id_on`) стоит ДО `can_post` (стр. 136–143) — контракт D-11 Фазы 43.
- Публикация — только после `.await` писателя, не внутри замыкания; при replay сигнала нет. Именно это проверяет positional-гейт (см. ниже).
- `to_dto` (стр. 50–66): `client_msg_id` отдаётся только автору.
- `send` расширить: ровно одно из `text`/`doc`; `doc` -> `validate_doc` ДО входа в писатель (400, в БД ничего не пишется); в БД пишется `canonical_json`, а не клиентская строка; `body_text` — проекция сервера. Лимит текста 20 000 — новая константа `IM_MAX_TEXT_CHARS` (существующий `exceeds_limit` из `domain::chat` принадлежит чату заявок и остаётся нетронутым).
- Методы `create_conversation`/`add_member`/`remove_member` (только для тестов, D-02 Фазы 43) в 47 становятся боевыми: либо заменить, либо оставить как тонкие обёртки над `im_ops`. `add_member` сейчас пишет `last + 1` (стр. 277–302) — менять на 0.

**Валидация-хелпер** (стр. 38–43):
```rust
fn validation(field: &str, message: &str) -> AppError {
    AppError::Validation { field: field.to_string(), message: message.to_string() }
}
```

---

### `crates/trackly-app/src/services/auth.rs` и `request_service.rs` (service, CRUD + event) — каскад отключения (D-10)

**Аналог:** `AuthService::revoke_link_logins` и `with_link` (auth.rs стр. ~235–250), `update_user` (стр. 1827–2010).

**Образец builder-а с опциональной зависимостью** — повторить для хаба:
```rust
pub fn with_link(mut self, link: ...) -> Self { self.link = Some(link); self }

async fn revoke_link_logins(&self, user_id: i64, caller: &Identity) {
    if let Some(link) = &self.link {
        if let Err(e) = link.revoke_user_logins(user_id, caller.user_id.unwrap_or(0), false).await {
            tracing::warn!("link: не удалось отозвать входы пользователя {user_id}: {e}");
        }
    }
}
```
Добавить `with_im_hub(Arc<ImHub>)` по образцу `ImService::with_im_hub` (стр. 93–97) и публиковать `ImSignal::Changed` ПОСЛЕ коммита, рядом с существующим блоком (стр. 2003–2006):
```rust
// D-12: блокировка (is_active -> false) отзывает входы Link ПОСЛЕ коммита.
if deactivates_user { self.revoke_link_logins(id, caller).await; }
```

**Три пути отключения** (RESEARCH, таблица): `update_user` при `patch.is_active == Some(false)` (переменная `deactivates_user`, стр. 1837), `delete_user` (soft-delete, ~стр. 2012), `request_service.rs` ~стр. 1133 (отклонение AD-регистрации при auto-accept):
```rust
tx.execute(
    "UPDATE users SET deleted_at_utc = ?1, is_active = 0, \
     updated_at_utc = ?1, version = version + 1 WHERE id = ?2",
    rusqlite::params![now, target_user_id],
).map_err(map_rusqlite)?;
```
В каждом: внутри той же `tx`, после `UPDATE users`, вызвать `im_ops::detach_user_on(&tx, user_id, now)` и вернуть `Vec<ImEffect>` из замыкания; публикация — после `.await`. Оживляющие `UPDATE users` (`is_active = 1`, стр. ~689, ~743, ~921, ~994) каскада не требуют — автовозврата нет (D-10).

---

### `crates/trackly-app/src/http/im.rs` (route, request-response) — новые маршруты

**Аналог:** он же, целиком (44 строки).

**Хендлер — копировать структуру** (стр. 18–29):
```rust
pub async fn handler_send(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImSendRequestDto>,
) -> Result<Json<ImSendOutcomeDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.send(&who, p.conversation_id, &p.client_msg_id, &p.text).await?))
}
```
**Регистрация** (стр. 40–44) — каждый новый маршрут добавить в `router()`:
```rust
Router::new()
    .route("/api/v1/im_send", post(handler_send))
    .route("/api/v1/im_sync", post(handler_sync))
```
`im::router()` уже подмешан в `http/mod.rs` (стр. 240: `.merge(im::router())`) — менять не нужно. Хендлеры тонкие: никакой логики, авторизации по роли нет — членство и роль «Автор» проверяет `ImService` внутри писателя. Заголовок модуля («Наружу выставлены только im_send и im_sync») обновить. Список маршрутов — RESEARCH, раздел «Маршруты».

---

### `crates/trackly-app/src/dto/im.rs` (model, request-response)

**Аналог:** он же. Обычный serde, specta не нужна (десктоп чат скрыт); `#[serde(rename_all = "camelCase")]` на каждой структуре; запросы — `Deserialize`, ответы — `Serialize`; все derive: `Debug, Clone, PartialEq, Serialize, Deserialize`.

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImConversationDto {
    pub id: i64, pub kind: String, pub title: Option<String>,
    pub last_seq: i64, pub last_read_seq: i64,
    pub read_only: bool, pub left_seq: Option<i64>,
}
```
Расширять аддитивно (`myRole`, `archived`, `readOnlyReason`, `pinnedAtUtc`, `peerUserId`, `peerFullName`); поле `read_only` оставить (Link её ждёт). В `ImSendRequestDto` (стр. 25–29) `text: String` заменить на `Option<String>` + `doc: Option<...>` + `reply_to_id` с `#[serde(default)]` — иначе старые клиенты Link сломаются; шаблон `#[serde(default)]` см. `ImSyncRequestDto.cursors` (стр. 47–51).

---

### `scripts/fixtures/chat-doc/cases.json` (config, golden-фикстура)

**Аналог:** `scripts/fixtures/place-path/shorten-cases.json` — поле `_about` (массив строк с назначением, обеими сторонами и командами запуска) + `cases`.

```json
{
  "_about": [
    "Golden-фикстура ... ЕДИНСТВЕННЫЙ источник истины для ДВУХ независимых реализаций ...",
    "  Rust — trackly_core::domain::im_doc::validate_doc;",
    "  JS   — ui/src/lib/chat/docSchema.ts",
    "Проверяется с обеих сторон: cargo test -p trackly-core domain::im_doc ...; node ui/scripts/check-chat-doc-parity.mjs",
    "Имена здесь вымышленные и обязаны такими остаться (репозиторий публичный)."
  ],
  "cases": [ { "id": "...", "doc": ..., "expect": "ok", "plainText": "..." } ]
}
```
Только вымышленные имена и хосты (`Иванов И.И.`, `srv-demo`). Перед коммитом — `node scripts/check-privacy.mjs` (он не ловит ФИО, нужен ручной греп).

---

### `ui/src/lib/chat/docSchema.ts` и `ui/scripts/check-chat-doc-parity.mjs` (утилита + гейт паритета)

**Аналог:** `ui/src/lib/utils/placePath.ts` + `ui/scripts/check-placepath-parity.mjs` (257 строк).

Ключевые приёмы скрипта (копировать):
- Импорты (стр. 40–45): `fs`, `path`, `fileURLToPath`, `createRequire`, `Buffer`.
- Константы: `UI_ROOT`, `REPO_ROOT`, `DEFAULT_IMPL`, `FIXTURE`, `TAG = '[check-placepath-parity]'`, `MIN_CASES`.
- Флаг `--impl=<path>` для самотеста на копии (стр. 52–61).
- `transpileToEsm` через `ts.transpileModule` и `typescript` как devDependency, Node 20-совместимо (стр. ~63–85):
```js
const out = ts.transpileModule(tsSource, {
  compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext },
  fileName: label, reportDiagnostics: false,
});
```
- Загрузка модуля через `data:`-URL без временного файла (стр. ~88–96) — поэтому `docSchema.ts` обязан быть самодостаточным (без `import`).
- Проверка, что модуль экспортирует нужную функцию, иначе FAIL с объяснением.
- `loadFixture()` с нижней границей числа кейсов.

**Подключение к `pnpm lint`:** `ui/package.json`, поле `lint` — одна длинная строка `&&`-цепочки; пары `--selftest` + боевой запуск идут подряд, например `node scripts/check-reorder.mjs --selftest && node scripts/check-reorder.mjs`. Добавить пару для `check-chat-doc-parity.mjs`. Если `scripts/check-lint-selftest-wiring.mjs` требует регистрации новых скриптов — зарегистрировать там же.

Урок Node 20 против Node 24: прогонять гейт и на Node 20.11 (`nvm`), ленивый `import()` ведёт себя по-разному.

---

### Тесты уровня роутера: `im_people.rs`, `im_rooms.rs`, `im_author_role.rs`, `im_system_messages.rs`, `im_pins.rs`, `im_doc_xss.rs`, `im_user_disable.rs`

**Аналог:** `crates/trackly-app/tests/im_http.rs`, `im_membership.rs`, `im_ws_fanout.rs`.

**Каркас** (`im_http.rs` стр. 5–57) — копировать целиком:
```rust
mod im_support;
use im_support::{build_ctx, cookie, seed_user};

fn app(ctx: &AppCtx) -> axum::Router {
    build_router(ctx, RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()))
}

async fn post(ctx: &AppCtx, name: &str, cookie: Option<&str>, body: Value) -> (StatusCode, Value) {
    // POST /api/v1/{name}, content-type JSON, опциональный cookie
    // внутри: если статус != 401, assert, что content-type содержит application/json
    //         ("ожидался JSON ... (spa_fallback?)")
}
```
Проверка `application/json` обязательна в КАЖДОМ новом маршруте (Pitfall 3: `spa_fallback` маскирует отсутствующие маршруты).

**Сидирование** (`im_http.rs` стр. 70–90, `env()`): `seed_user(&ctx, "ih_a", "Иванов И.И.", "employee")`, `ctx.im.create_conversation(...)`, `cookie(&ctx, user_id, Role::Employee)`. Имена в тестах только вымышленные.

**Подсчёт «в БД ничего не появилось»** для XSS-корпуса — `im_support::count_messages(&ctx, conv)` и `last_seq(&ctx, conv)` (после 400 оба не меняются).

**Сигналы** (`im_support::drain(&mut rx)` + `ctx.im_hub.subscribe(user_id)` по образцу `im_ws_fanout.rs`) — для `im_user_disable.rs`: после `users_update(isActive=false)` участник комнаты получает `ImSignal::Changed` (Pitfall 7).

**Расширить `im_support/mod.rs`** (стр. 1–120): `seed_user` сейчас не умеет `is_active`/`is_system`; добавить `seed_user_with(ctx, login, full, role, is_active)`, `seed_room`, чтение системных сообщений (`SELECT kind, body_text FROM im_messages WHERE conversation_id=?1 ORDER BY seq`).

**Тесты, чьи ожидания окна меняются (Pitfall 1):** `im_membership.rs::dialog_is_idempotent_and_rejoin_hides_gap` (стр. 147+, название тоже устарело — «прячет пропуск»), `im_repo.rs` (стр. ~121, кортеж `(left_at_utc, left_seq, visible_from_seq)`), `im_sync.rs`. Новая семантика: вернувшийся видит всю историю, `visible_from_seq = 0`, непрочитанные считаются только после возвращения.

---

### `crates/trackly-app/tests/im_disable_paths_gate.rs` и `im_changed_gate.rs` (positional-гейты)

**Аналог:** `crates/trackly-app/tests/chat_changed_gate.rs` (534 строки) — точная модель.

**Структура** (стр. 1–60):
```rust
const SERVICE: &str = "src/services/chat_service.rs";

/// Function name -> (sends WS event after the writer await, reason) for every `writer.execute(` owner.
const VERDICTS: &[(&str, bool, &str)] = &[
    ("send", true, "new message: ChatMessage (+ AttachmentsChanged)"),
    ("mark_read", true, "read mark moves: ChatReadChanged to own devices"),
    ("delete_drafts", false, "drafts are invisible to everybody but the author; no counter moves"),
];
const SILENT: &[&str] = &["discard_drafts", "discard_inner", "purge_stale_drafts"];

fn read(rel: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}
fn normalize(src: &str) -> String { /* убрать // комментарии, схлопнуть пробелы, приклеить ведущую '.' */ }
```
**Адаптация:**
- `im_changed_gate`: `SERVICE = "src/services/im_service.rs"`, `VERDICTS` — каждая функция с `writer.execute(` (`send`, `create_*`, `add_*`, `remove_*`, `leave`, `transfer_author`, `pin` …) с письменным вердиктом «публикует / нет». Позиционное правило: `hub.publish(` стоит ТЕКСТУАЛЬНО ПОСЛЕ конца `writer.execute(...).await`, не внутри замыкания. `pin` — вердикт «не публикует» (seq не растёт).
- `im_disable_paths_gate`: каждая функция в `auth.rs` / `request_service.rs`, содержащая `UPDATE users SET ... is_active = 0` или `deleted_at_utc = ?`, обязана содержать вызов `detach_user_on(` внутри того же замыкания писателя, до `.commit()`.
- **Мутационные доказательства:** каждый гейт показан красным на мутации исходника в памяти, и якорь мутации проверяется `count == 1` (уроки «якорь мутационной проверки обязан быть уникальным» и «счётный гейт слеп к порядку» — нужна мутация-перестановка, а не удаление).

---

## Общие паттерны

### Единственный писатель и публикация после коммита
**Источник:** `crates/trackly-app/src/services/im_service.rs` стр. 125–206 (`send`).
**Применять к:** все новые мутирующие методы `ImService`, `AuthService::update_user/delete_user`, `RequestService` (отклонение AD-регистрации).
Решение о праве записи принимается внутри `writer.execute` (TOCTOU), а `ImHub::publish` вызывается только после `.await`. Получатели — `active_member_ids_on` после изменения (для исключённого сигнал не нужен, он узнает при sync).

### Ошибки и коды ответа
**Источник:** `im_service.rs` стр. 32–43 и `http/im.rs` (`AppErrorResponse`).
**Применять к:** весь новый серверный код чата.
`AppError::Validation { field, message }` -> 400; `AppError::Forbidden` -> 403; `AppError::NotFound { entity, id }` -> 404 (чужая беседа даёт 404, а не 403, чтобы не раскрывать существование); `internal(JoinError)` для `spawn_blocking`.

### Авторизация маршрута
**Источник:** `crates/trackly-app/src/http/im.rs` стр. 23.
**Применять к:** все новые хендлеры. `let who = session_identity(&session).await?;`, затем делегирование в сервис. Нет `user_id` -> `AppError::Forbidden` (стр. 107–109 `im_service.rs`). Роль «Автор» проверяется по строке `im_members`, а не по `Role` сессии; администратор не получает доступа к чужим беседам (режим расследования — Фаза 52).

### Паритет Rust и JS через golden-фикстуру
**Источник:** `scripts/fixtures/place-path/shorten-cases.json`, `domain/places.rs` ~905–935, `ui/scripts/check-placepath-parity.mjs`.
**Применять к:** `im_doc` (RTE-09). Пришпилены обе стороны; урезанная фикстура краснеет по нижней границе числа кейсов.

### Миграции
**Источник:** `migrations/V058__im_core.sql` (последняя строка `PRAGMA user_version = 58;`), `crates/trackly-infra/tests/im_migration.rs::last_line`.
**Применять к:** `V063`. Аддитивность, `user_version` в последней строке, пересборка крейта подхватывается `build.rs` (новый `.sql` без `build.rs` когда-то не пересобирал крейт).

### Приватность тестовых данных
**Применять к:** все фикстуры, тесты, XSS-корпус, комментарии. Только вымышленные имена (`Иванов И.И.`, `Петров П.П.`, `Сидорова А.А.`, `Кузнецов К.К.`) и хосты (`srv-demo`); греп всего нового до коммита.

## Аналог не найден

| Файл | Роль | Поток данных | Причина |
|---|---|---|---|
| `crates/trackly-core/src/domain/im_link.rs` (грамматика `href`) | utility | transform | В репозитории нет разбора URL/путей с запретными схемами; ближайшее — посимвольный предикат `is_valid_client_id` (`domain/im.rs` стр. 20–25). Брать грамматику из RESEARCH, раздел «Грамматика href (D-19)» |
| FTS5-запись и запрос (`im_messages_fts`) | repository | CRUD | FTS5 в проекте ещё не использовался. Брать RESEARCH, «Проверка FTS5 trigram в тесте миграции»; запрос соединять с членством в SQL; пользовательский ввод экранировать как FTS-строку (`"` -> `""`) — задача Фазы 50, в 47 только индекс и тест доступности |
| Поиск людей без учёта регистра по кириллице | service | request-response | SQLite `lower()`/`LIKE` не работают с кириллицей — фильтровать в Rust (`to_lowercase()` + `norm_fts`); готового аналога нет. Выборка: `users` с `is_active=1`, `deleted_at_utc IS NULL`, `is_system=0`, исключая самого ищущего |

## Метаданные

**Область поиска аналогов:** `crates/trackly-core/src/domain`, `crates/trackly-infra/src/repos` и `tests`, `crates/trackly-app/src/{services,http,dto}`, `crates/trackly-app/tests`, `migrations`, `scripts/fixtures`, `ui/scripts`, `ui/package.json`.
**Прочитано целиком или частично:** `im_sqlite.rs`, `im_service.rs` (стр. 1–330), `http/im.rs`, `dto/im.rs`, `domain/im.rs`, `im_support/mod.rs`, `im_http.rs`, `im_migration.rs`, `chat_changed_gate.rs` (начало), `check-placepath-parity.mjs`, `auth.rs` (фрагменты), `request_service.rs` (фрагмент), `im_hub.rs` (начало).
**Дата извлечения паттернов:** 2026-12-05
