---
phase: 55-conversation-kinds-access
reviewed: 2026-12-26T16:13:25Z
depth: standard
files_reviewed: 40
files_reviewed_list:
  - crates/trackly-app/Cargo.toml
  - crates/trackly-app/src/services/attachment_service.rs
  - crates/trackly-app/src/services/chat_service.rs
  - crates/trackly-app/src/services/im_moderation_service.rs
  - crates/trackly-app/src/services/im_service.rs
  - crates/trackly-app/tests/attachments_draft.rs
  - crates/trackly-app/tests/chat_access.rs
  - crates/trackly-app/tests/chat_drafts.rs
  - crates/trackly-app/tests/chat_http.rs
  - crates/trackly-app/tests/chat_mute.rs
  - crates/trackly-app/tests/chat_send.rs
  - crates/trackly-app/tests/chat_unread.rs
  - crates/trackly-app/tests/chatmod_mode.rs
  - crates/trackly-app/tests/im_access_gate.rs
  - crates/trackly-app/tests/im_attachments.rs
  - crates/trackly-app/tests/im_caller_active_gate.rs
  - crates/trackly-app/tests/im_changed_gate.rs
  - crates/trackly-app/tests/im_conv_access.rs
  - crates/trackly-app/tests/im_kind_matrix.rs
  - crates/trackly-app/tests/im_support/mod.rs
  - crates/trackly-app/tests/role_endpoint_matrix.rs
  - crates/trackly-app/tests/stand_chat_access.rs
  - crates/trackly-app/tests/suites/gates.rs
  - crates/trackly-app/tests/suites/server.rs
  - crates/trackly-core/src/domain/chat.rs
  - crates/trackly-core/src/domain/im.rs
  - crates/trackly-infra/src/repos/im_access.rs
  - crates/trackly-infra/src/repos/im_moderation_sqlite.rs
  - crates/trackly-infra/src/repos/im_ops.rs
  - crates/trackly-infra/src/repos/im_sqlite.rs
  - crates/trackly-infra/src/repos/mod.rs
  - crates/trackly-infra/tests/im_access.rs
  - crates/trackly-infra/tests/im_kinds_migration.rs
  - crates/trackly-infra/tests/im_migration.rs
  - crates/trackly-infra/tests/im_repo.rs
  - crates/trackly-infra/tests/suites/infra.rs
  - migrations/V075__im_conversation_kinds.sql
  - packages/attachments/src/api.ts
  - ui/src/features/requests/chat/ChatComposer.svelte
  - ui/src/features/requests/chat/RequestChat.svelte
findings:
  critical: 0
  warning: 5
  info: 6
  total: 11
status: issues_found
---

# Phase 55: Code Review Report

**Reviewed:** 2026-12-26T16:13:25Z
**Depth:** standard
**Files Reviewed:** 40
**Status:** issues_found

## Narrative Findings (AI reviewer)

## Summary

Проверены изменения `271010d9..HEAD`: перестройка `im_conversations` (V075), enum
`ConversationKind`, единый вычислитель `im_access::access_on` / `recipients_on`, перевод
`im_service`, `im_ops`, `im_moderation_service`, `attachment_service` и `chat_service` на
него, смена 403→404 в `chat_*`, правки UI и гейты/матрицы тестов.

Ядро сделано добротно. Каждый путь `im_service` по беседе идёт через `require_access_on`.
Получатели сигналов (`send/edit/delete/react/pin/forward`) берутся из `recipients_on`, а
адресный сигнал реакции дополнительно фильтруется по `recipients.contains(o)`. Модерация
закрыта `require_moderated_on`, а операции комнаты для `request`/`announcement` отвечают
NotFound через `room_row_on` и `require_author_on`. Миграция V075 сохраняет все колонки
V058/V063/V067, переносит `main.sqlite_sequence`, явно указывая схему, и ставит
`PRAGMA user_version = 75`. Внешних ключей и индексов на старой таблице нет, поэтому DROP
ничего не каскадирует. Тест `im_conv_access::assert_same_as_missing` сравнивает ответ по
чужой беседе с ответом после удаления строки, и это сильная проверка D-04.

Блокеров не найдено. Найденные недочёты относятся к двум группам. Первая: D-04 выполнен
не везде. Вложения диалогов и комнат по-прежнему отвечают 403, а `requests_get` отдаёт
403 и тем самым выдаёт существование заявки. Вторая: D-09 и гейты не держат часть
ветвлений по виду. Это `matches!` с неявным `_` и строковые виды в SQL, которых гейт не
видит.

## Warnings

### WR-01: Вложения диалога и комнаты по-прежнему отвечают постороннему 403, а не 404: по ответу видно, что беседа существует, и какого она вида

**File:** `crates/trackly-app/src/services/attachment_service.rs:183-188` (`no_access`), а также `:215-217` и `:258-262`
**Issue:** `no_access` намеренно оставляет `Forbidden` для `Dialog | Room` и отдаёт NotFound
только для `Request | Announcement`. Посторонний вызывает список или загрузку вложений с
`parentKind = im_draft` и произвольным `parentId`. Ответ различает три случая:
несуществующая беседа или беседа заявки (404 `conversation`), чужой диалог или комната (403).
Получается оракул сразу на существование и на вид беседы. Для сравнения, `im_history`,
`im_send` и остальные пути `im_service` по тем же id отвечают 404. D-04 требует 404
«везде, ... вложения». `as_missing_attachment` (`:303-318`) тоже переписывает только
NotFound, поэтому пути по id вложения (`download/delete/restore/purge`) для диалога и
комнаты сохраняют 403.
**Fix:** отвечать NotFound на любой вид, в котором нет доступа:
```rust
fn no_access(kind: ConversationKind, missing: AppError) -> AppError {
    match kind {
        ConversationKind::Dialog
        | ConversationKind::Room
        | ConversationKind::Request
        | ConversationKind::Announcement => missing,
    }
}
```
Тесты `im_attachments.rs`, которые ждут `Forbidden` для нечлена диалога или комнаты,
нужно перевести на сравнение «чужая vs отсутствующая», как в `assert_same_as_missing`.

### WR-02: 404 в `chat_*` не скрывает заявку, потому что соседний `requests_get` отвечает постороннему 403

**File:** `crates/trackly-app/src/services/request_service.rs:165-170` (вне диффа, но обесценивает изменение в `chat_service.rs:217-227`)
**Issue:** `ChatService::load_access` теперь отвечает постороннему `NotFound{request}`, по
D-04 «неотличимо от несуществующего id». Однако `RequestService::get` для сотрудника, не
являющегося автором или участником, по-прежнему возвращает `AppError::Forbidden`, а для
несуществующего id возвращает NotFound. Тот же посторонний получает ответ о
существовании заявки одним вызовом `requests_get`. Посылка D-04 «тело и код ответа
неотличимы» для заявки не выполняется. Заявочные вложения (`ParentKind::Request` в
`decide`) тоже отвечают 403.
**Fix:** в `RequestService::get` (и в `decide` для `ParentKind::Request`) отвечать
постороннему тем же `AppError::NotFound { entity: "request", id }`, что и на отсутствующую
заявку, через общий предикат `request_chat_can_access`. Иначе сузить формулировку D-04 в
CONTEXT/VERIFICATION и явно записать, что существование заявки остаётся известным.

### WR-03: `matches!(kind, ConversationKind::Request)` — ветвление по виду с неявным `_`, вопреки D-09

**File:** `crates/trackly-app/src/services/attachment_service.rs:223`
**Issue:** D-09 требует ветвить по виду только через `match` без `_`, чтобы новый вид не
получал поведение молча. `matches!` раскрывается в `match … { Request => true, _ => false }`.
Когда Фаза 59 откроет `Announcement`, правило «закрытая беседа без права записи: черновика
нет ни на чтение, ни на запись» на объявление не распространится, и компилятор об этом не
предупредит. Гейт `check_kind_strings` ловит только сравнения со строковыми литералами,
поэтому `matches!` по варианту проходит его зелёным.
**Fix:**
```rust
let closed_parent_blocks_draft = match access.conv.kind {
    ConversationKind::Request => true,
    ConversationKind::Dialog | ConversationKind::Room | ConversationKind::Announcement => false,
};
if closed_parent_blocks_draft && !access.can_write {
    return Err(AppError::Forbidden);
}
```
Дополнительно стоит научить `im_access_gate` краснеть на `matches!(` с `ConversationKind::`.

### WR-04: Гейт обхода вычислителя слеп к SQL-видам и к получателям в обход `recipients_on`

**File:** `crates/trackly-app/tests/im_access_gate.rs:17-18, 252-286`; источники: `crates/trackly-infra/src/repos/im_sqlite.rs:579` (`c.kind = 'room'`), `:1181`, `:1246`, `:1622`, `:2402`; `crates/trackly-infra/src/repos/im_ops.rs:114-120` (`effect_on`), `:2213`, `:2358`; `crates/trackly-app/src/services/im_moderation_service.rs:988, 1262`
**Issue:** проверка `check_kind_strings` ищет только литералы в двойных кавычках (`"room"`).
SQL-литералы в одинарных кавычках (`c.kind IN ('dialog', 'room')`, `c.kind = 'room'`) ей не
видны, а это и есть реальная реализация политик `is_listed` / `is_moderated`. Инвентарь
считает только `member_row_on`. Прямые `active_member_ids_on` для адресатов сигналов
(`im_ops::effect_on`, `message_delete` в модерации) идут мимо `recipients_on`, и гейт этого
не замечает. Сегодня это безопасно: все эти пути ограничены диалогом и комнатой. Но в
Фазе 56/59 смена политики вида (например, `is_listed(Request) = true`) не сдвинет SQL, а
новый путь сигналов с `active_member_ids_on` по беседе заявки не покраснеет. Перекрёстный
тест `stray_member_row_is_listed_only_by_kind_policy` (`crates/trackly-infra/tests/im_access.rs:408`)
закрывает списки, поиск, реакции и расследование, но не `active_rooms_of_user_on` и не
получателей.
**Fix:** (1) добавить в `im_access_gate` инвентарь `active_member_ids_on` с вердиктами:
`recipients_on`, `archive_if_empty_on`, `effect_on` (только комнаты), модерация (после
`require_moderated_on`). Новое обращение должно краснить гейт. (2) Искать в SQL-строках
`'dialog'`, `'room'`, `'request'`, `'announcement'` и вести их инвентарь. Либо собирать
список видов из политики:
`ConversationKind::ALL.iter().filter(|k| k.is_listed()).map(|k| k.as_str())`.

### WR-05: Один пользователь с нестандартной ролью ломает любую запись в беседу заявки

**File:** `crates/trackly-infra/src/repos/im_access.rs:198-222`
**Issue:** `request_recipients_on` перебирает всех активных пользователей и для каждого
вызывает `Role::from_str(&role)?`. На `users.role` нет CHECK (ограничение `CHECK (role IN …)`
есть только у `im_members`). Если хоть одна строка содержит неизвестное значение (ручная
правка, импорт, будущая роль), `recipients_on` вернёт `Validation{field:"role"}`. Тогда
`send/edit/delete/react` в любой беседе заявки откатываются с 400 у всех пользователей,
хотя сам вызывающий корректен. Отказ одного чужого аккаунта не должен ронять запись
остальных.
**Fix:** пропускать неразбираемую роль (fail-closed для этого пользователя), не прерывая
весь расчёт:
```rust
for (id, role) in users {
    let Ok(role) = Role::from_str(&role) else {
        tracing::warn!(user_id = id, "unknown role, skipped in request recipients");
        continue;
    };
    if request_chat_can_access(&role, Some(id), parent.requested_by, &parent.participants) {
        out.push(id);
    }
}
```
Либо фильтровать роли прямо в SQL: `role IN ('admin','manager') OR id = ?requested_by OR id IN (participants)`.

## Info

### IN-01: Политики `is_listed()` и `has_members()` не используются в рабочем коде

**File:** `crates/trackly-core/src/domain/im.rs:100-130`
**Issue:** вне тестов нет ни одного вызова `is_listed()` и `has_members()`. Список, sync и
поиск фильтруются SQL-литералами (см. WR-04), а «членство» в `access_on` задано отдельным
`match`. Получается, что источник истины объявлен, но решения принимаются не им. Политика
держится только перекрёстным тестом.
**Fix:** при Фазе 56 строить SQL-фильтр из `is_listed()` / `is_moderated()`, а в `access_on`
опираться на `has_members()`, либо удалить неиспользуемые методы.

### IN-02: Правило «родитель-заявка» реализовано трижды

**File:** `crates/trackly-infra/src/repos/im_access.rs:38-66`, `crates/trackly-app/src/services/chat_service.rs:186-229`, `crates/trackly-app/src/services/attachment_service.rs:1316-1351`
**Issue:** общий у трёх мест только предикат `request_chat_can_access`. Загрузка заявки,
проверка `deleted_at_utc`, `request_type_has_chat` и участников продублированы. Результаты
уже расходятся. `ad_register`: `chat_*` отвечает «своему» 403 Forbidden, а `access_on`
отвечает всем None, то есть 404. Роль: `chat_service` берёт её из сессии, `im_access` из
БД. Это Pitfall 2 «две модели доступа». К Фазе 56, когда `chat_*` переедет в беседу заявки,
расхождение станет видимым пользователю.
**Fix:** вынести `request_parent_on` в публичный API `im_access` (или `repairs`) и вызывать
его из `chat_service` и `attachment_service`.

### IN-03: Беседа заявки игнорирует `archived_at_utc`

**File:** `crates/trackly-infra/src/repos/im_access.rs:147-177`
**Issue:** у `Request` `can_write = can_post_status(&parent.status)`, а архив беседы в
расчёт не входит, хотя у диалога и комнаты `can_post_in` его учитывает. Сейчас беседы
заявок не архивируются, но схема это позволяет.
**Fix:** `can_write: can_post_status(&parent.status) && conv.archived_at_utc.is_none()`.

### IN-04: Непрочитанные реакции в беседе заявки копятся без доступа владельца

**File:** `crates/trackly-infra/src/repos/im_ops.rs:1753-1760`
**Issue:** `react_on` пишет `im_reaction_unread` владельцу сообщения независимо от того,
есть ли у него сейчас доступ к беседе заявки. Сигнал отфильтрован по `recipients`, а список
`reactions_unread_list_on` по виду, так что утечки сегодня нет. Однако строки с
`message_preview` остаются и откроются, как только Фаза 56 включит беседы заявок в выдачу
непрочитанных реакций, в том числе бывшему участнику.
**Fix:** при Фазе 56 фильтровать `reactions_unread_list_on` и `reaction_unread_count_on`
через `access_on`/`recipients_on`, а не через JOIN `im_members`.

### IN-05: Черновики закрытой заявки нельзя убрать

**File:** `crates/trackly-app/src/services/attachment_service.rs:222-225`, `crates/trackly-app/src/services/im_service.rs:2512-2518`
**Issue:** после закрытия заявки `draft_put` (включая очистку) и `DeleteOwn` файла
черновика отвечают Forbidden, а `draft_list` такие черновики скрывает. Строки
`im_drafts` и файлы черновика остаются навсегда, если их не собирает фоновая очистка.
**Fix:** разрешить очистку черновика (`draft_empty`) и `Intent::DeleteOwn` без права записи
или чистить черновики беседы заявки при её закрытии.

### IN-06: `uploadAttachment` превращает любой 404 в «нет прав»

**File:** `packages/attachments/src/api.ts:121-124, 131-138`
**Issue:** правило общее для всех родителей: устройство, картридж, заявка. Удалённый
родитель, отсутствующий маршрут (JSON 404 на `/api/*`) и отказ доступа теперь неотличимы
и показываются как `forbidden`. Раньше отсутствующий маршрут проявлялся как `network`.
Регресс в диагностике возможен, но не в безопасности.
**Fix:** различать 404 только для чатовых родителей (`im_draft`, `im_message`,
`message_draft`), а для остальных оставить прежнее поведение.

---

_Reviewed: 2026-12-26T16:13:25Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
