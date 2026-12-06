---
phase: 47-chat-server-model
reviewed: 2026-12-06T04:34:23Z
depth: standard
files_reviewed: 40
files_reviewed_list:
  - migrations/V063__im_rooms.sql
  - crates/trackly-core/src/domain/im.rs
  - crates/trackly-core/src/domain/im_doc.rs
  - crates/trackly-core/src/domain/im_link.rs
  - crates/trackly-core/src/domain/mod.rs
  - crates/trackly-infra/src/repos/im_ops.rs
  - crates/trackly-infra/src/repos/im_sqlite.rs
  - crates/trackly-infra/src/repos/mod.rs
  - crates/trackly-app/src/context.rs
  - crates/trackly-app/src/dto/im.rs
  - crates/trackly-app/src/http/im.rs
  - crates/trackly-app/src/services/auth.rs
  - crates/trackly-app/src/services/im_service.rs
  - crates/trackly-app/src/services/request_service.rs
  - ui/src/lib/chat/docSchema.ts
  - ui/scripts/check-chat-doc-parity.mjs
  - ui/package.json
  - scripts/fixtures/chat-doc/cases.json
  - crates/trackly-app/tests/http_route_parity.rs
  - crates/trackly-app/tests/im_changed_gate.rs
  - crates/trackly-app/tests/im_disable_paths_gate.rs
  - crates/trackly-app/tests/im_doc_xss.rs
  - crates/trackly-app/tests/im_read_only.rs
  - crates/trackly-app/tests/im_sync.rs
  - crates/trackly-app/tests/im_user_disable.rs
  - crates/trackly-app/tests/im_http.rs
  - crates/trackly-app/tests/im_membership.rs
  - crates/trackly-app/tests/im_people.rs
  - crates/trackly-app/tests/im_pins.rs
  - crates/trackly-app/tests/im_rooms.rs
  - crates/trackly-app/tests/im_author_role.rs
  - crates/trackly-app/tests/im_system_messages.rs
  - crates/trackly-app/tests/im_support/http.rs
  - crates/trackly-app/tests/im_support/mod.rs
  - crates/trackly-app/tests/suites/gates.rs
  - crates/trackly-app/tests/suites/server.rs
  - crates/trackly-infra/tests/im_migration.rs
  - crates/trackly-infra/tests/im_ops.rs
  - crates/trackly-infra/tests/im_repo.rs
  - crates/trackly-infra/tests/suites/infra.rs
findings:
  critical: 1
  warning: 7
  info: 5
  total: 13
status: issues_found
---

# Фаза 47: отчёт код-ревью

**Проверено:** 2026-12-06T04:34:23Z
**Глубина:** standard
**Файлов:** 40
**Статус:** issues_found

## Сводка

Проверена серверная модель чата: миграция V063, композитные операции `im_ops` (создание комнаты,
состав, роль Автора, выход/исключение, автоархив, каскад отключения), окно вышедшего со снимками
ревизий, валидатор документа `validate_doc` и грамматика ссылок `is_allowed_href`, их JS-зеркало
и гейт паритета, маршруты `/api/v1/im_*` и каскад отключения в `AuthService`/`RequestService`.

Что проверено и в порядке:
- Членство проверяется в писателе (TOCTOU нет). Не участник получает NotFound, вышедший —
  Forbidden. Права Автора проверяются в `require_author_on`. Ответ на сообщение
  (`replyToId`) и упоминания проверяются внутри беседы.
- Сигналы `im_changed` публикуются только после `commit()` во всех мутаторах и во всех трёх
  путях отключения. При ошибке транзакция откатывается целиком, частичного каскада нет.
- Частичный UNIQUE-индекс «один действующий Автор» с порядком «сначала понизить, потом
  повысить» согласован. На существующих БД миграция не упадёт: в Фазе 43 роль `creator`
  получал один человек на комнату.
- Окно вышедшего (`left_view_*`) новых сообщений не отдаёт. Сообщение, изменённое после
  выхода, приходит снимком ревизии или надгробием.
- Я прогнал JS-зеркало на граничных входах (дубли ключей, `-0`, `1e0`, большие целые,
  одиночные суррогаты, null в attrs/content). Расхождения вердиктов Rust↔JS не нашёл.
- Все новые тестовые файлы подключены к suite-бинарникам (`gates.rs`, `server.rs`, `infra.rs`).

Главные проблемы:
1. Браузерная сессия отключённого или удалённого пользователя продолжает работать с чатом.
   `ImService` нигде не проверяет, активен ли сам вызывающий.
2. Отключение и включение собеседника по диалогу не доходит до клиента: `sync` пропускает
   беседу, сигнала нет.
3. Схема документа пропускает bidi- и zero-width-символы в тексте, подписях упоминаний и
   названиях комнат. Также пропускаются `attachmentId` без привязки к беседе и кавычки или
   угловые скобки в пути http-ссылки.

## Critical Issues

### CR-01: Браузерная сессия отключённого или удалённого пользователя сохраняет доступ к чату

**Файлы:** `crates/trackly-app/src/http/im.rs:22-142`, `crates/trackly-app/src/services/im_service.rs:541-572, 776-862, 865-995`, `crates/trackly-app/src/http/auth.rs:109-116`, `crates/trackly-app/src/http/mod.rs:66-90`
**Проблема:** `session_identity` берёт идентичность только из cookie-сессии. Слой
`refresh_session_role` обновляет роль, но `is_active` и `deleted_at_utc` не проверяет.
`link_guard` проверяет только Link-сессии, браузерные проходят рано. `ImService` тоже не
проверяет, активен ли вызывающий: `people_search`, `list`, `sync`, `pin`, `members_list`.

Каскад D-10 выводит отключённого из комнат, но его открытая вкладка браузера продолжает:
- читать все свои диалоги, включая новые сообщения собеседников (`sync`/`list`: для диалога
  окно не ограничено, отключение не ставит `left_seq`);
- перебирать справочник всех активных сотрудников через `im_people_search`;
- закреплять и откреплять беседы.

Запись закрыта: для диалогов проверкой `self_active`, для комнат — тем, что после каскада он
числится вышедшим. Чтение и перебор справочника остаются открыты. По D-10 и CHT-12 «только для
чтения» относится к оставшемуся собеседнику, а не к самому отключённому. Это дыра в
авторизации, до которой можно достучаться через новые маршруты фазы.
**Исправление:** проверять активность вызывающего на сервере. Лучше один раз в middleware,
рядом с `refresh_session_role`: неактивного или удалённого пользователя разлогинивать
(`session.flush()` + 401). Минимум — общий хелпер в `ImService`, вызываемый в начале каждого
публичного метода:
```rust
fn require_active_caller_on(conn: &Connection, user_id: i64) -> Result<(), AppError> {
    let ok: bool = conn.query_row(
        "SELECT is_active = 1 AND deleted_at_utc IS NULL FROM users WHERE id = ?1",
        [user_id], |r| r.get(0)).optional().map_err(map_rusqlite)?.unwrap_or(false);
    if ok { Ok(()) } else { Err(AppError::Unauthorized) }
}
```
Нужен тест: отключить пользователя при живой сессии, после этого `im_sync`/`im_list`/
`im_people_search` должны отвечать 401/403.

## Warnings

### WR-01: Отключение или включение собеседника не меняет состояние диалога у клиента

**Файлы:** `crates/trackly-app/src/services/im_service.rs:937`, `crates/trackly-infra/src/repos/im_ops.rs:447-466`, `crates/trackly-app/src/services/auth.rs` (`update_user`, `delete_user`)
**Проблема:** `detach_user_on` трогает только комнаты. Диалоги с отключённым по D-10 становятся
read-only (`peer_disabled`), но `seq` беседы не растёт и сигнал собеседнику не публикуется.
В `sync` для действующего участника стоит `Some(c) if c >= conv.last_seq => continue`, поэтому
сводка с `readOnly: true, readOnlyReason: "peer_disabled"` до клиента не доходит, пока в
диалоге не появится новое сообщение. А писать в такой диалог нельзя. Клиент показывает
поле ввода и получает 403 на отправку. Обратное включение («снова доступны для записи», D-10)
тоже не доходит. Для вышедших эту проблему уже решили (CR-01 Фазы 47: сводка на каждый
sync), а для диалогов нет.
**Исправление:** в каскаде отключения и в пути включения (`update_user` с
`is_active: Some(true)`, восстановление удалённого) собрать id диалогов пользователя и
опубликовать собеседникам `ImSignal::Changed` после коммита. В `sync` не пропускать беседу
при `c >= last_seq`, если вычисленный `read_only_reason` равен `PeerDisabled` (или отдавать
сводку диалога всегда). Добавить путь включения в гейт `im_disable_paths_gate`.

### WR-02: Простой текст с `\r` (CRLF) отклоняется как «doc: control_char»

**Файл:** `crates/trackly-app/src/services/im_service.rs:246-260`, `crates/trackly-core/src/domain/im_doc.rs:119-129`
**Проблема:** для поля `text` вызывается только `normalize_text`, а это просто `trim()`.
Затем `body_doc_json` → `validate_doc`, где `\r` (0x0D) — запрещённый управляющий символ.
Текст `"строка1\r\nстрока2"` от Windows-клиента или API получает 400 с полем `doc`, хотя
клиент поле `doc` не присылал. В Фазе 43 такой текст принимался, так что это регрессия
контракта `text`.
**Исправление:** в ветке `text` до проверки длины нормализовать переводы строк
(`text.replace("\r\n", "\n").replace('\r', "\n")`). Ошибку валидации текстового пути
отдавать с `field = "text"`. Добавить кейс CRLF в `im_http`.

### WR-03: `attachmentId` в узлах image/attachment ничем не привязан

**Файл:** `crates/trackly-core/src/domain/im_doc.rs:446-455`, `crates/trackly-app/src/services/im_service.rs:260-345`
**Проблема:** валидатор проверяет только, что `attachmentId` — целое больше 0, и ставит
`has_media = true`. Поэтому сообщение из одного узла `{"type":"image","attrs":{"attachmentId":N}}`
проходит проверку пустоты (проверено на зеркале: `{ok:true, plainText:''}`). Сервис не проверяет,
что вложение существует, принадлежит этой беседе или отправителю. В БД уже есть вложения других
сущностей (Фаза 41.3, заявки и устройства). Когда рендер чата начнёт подтягивать файл по id,
это станет IDOR: пользователь сошлётся на чужое вложение и заставит клиентов собеседников
его загрузить и показать.
**Исправление:** пока вложений чата нет, отклонять image/attachment в `send_request`. Как
вариант — проверять в писателе принадлежность id к таблице вложений чата этой беседы и автору
и не засчитывать `has_media` для непроверенных id.

### WR-04: Bidi- и zero-width-символы разрешены в тексте, подписях упоминаний и названиях комнат

**Файлы:** `crates/trackly-core/src/domain/im_doc.rs:119-129, 406-433`, `crates/trackly-core/src/domain/im.rs:114-128`, `ui/src/lib/chat/docSchema.ts:242-247`
**Проблема:** `check_text` отсекает только C0 и DEL. `normalize_room_title` отсекает только
`char::is_control` (категория Cc). U+202E (RLO), U+2066..2069, U+200B..200F и U+FEFF
проходят. В грамматике ссылок те же точки запрещены (`is_forbidden_cp`), а в видимом тексте
нет. Так можно подделать отображаемое имя: подпись упоминания задаёт отправитель
(`label: "\u202eАдминистратор"` принимается, проверено на зеркале), а `userId` с подписью не
сверяется. Можно и переставить видимый текст ссылки или системной строки с названием комнаты.
**Исправление:** запретить bidi-override/isolate и zero-width (как минимум U+200B..U+200F,
U+202A..U+202E, U+2066..U+2069, U+FEFF) в `check_text` и `normalize_room_title`, синхронно в
JS-зеркале и в фикстуре. Подпись упоминания на сервере заменять ФИО из `users`
(или проверять совпадение), а не доверять клиенту.

### WR-05: Грамматика http(s) пропускает `"`, `'`, `<`, `>` и обратную кавычку в пути, запросе и фрагменте

**Файл:** `crates/trackly-core/src/domain/im_link.rs:84-106`, `ui/src/lib/chat/docSchema.ts:125-149`
**Проблема:** `is_bad_authority_char` применяется только к authority. Для остальной части
проверяется только список «пробельных» точек. Поэтому `https://srv/"><svg/onload=alert(1)>`
и `https://srv/'onmouseover='alert(1)` признаются допустимыми (проверено). D-17 заявляет, что
валидатор — единственная граница доверия и «сырой HTML отклоняется». Фактически безопасность
держится на том, что каждый будущий рендер (Link-клиент, уведомления, печать, предпросмотр)
выставляет `href` через DOM, а не строковой интерполяцией.
**Исправление:** запретить в href `"`, `'`, `<`, `>`, обратную кавычку и `\` во всех
схемах, кроме UNC и пути `file://`. Их можно встретить закодированными (`%22`, `%3C`),
и браузер их так и отправит. Добавить кейсы в `hrefCases`.

### WR-06: Снимок ревизии теряет признак `deleted`, а надгробие не соответствует схеме документа

**Файл:** `crates/trackly-infra/src/repos/im_sqlite.rs:517-530, 787-805`
**Проблема:** `snapshot_message_revision_on` сохраняет `deleted`, но `left_effective_on`
его игнорирует и подставляет `body_json/body_text` снимка как живое сообщение. В
`ImMessageRow`/`ImMessageDto` признака удаления нет вообще. Когда появится удаление с
сохранением тела до purge, вышедший увидит снимок удалённого до выхода сообщения как обычное.
Отдельно: надгробие `{"v":1,"tombstone":true}` не проходит `validate_doc` (обёртка требует
ровно `v` и `doc`), то есть клиенту отдаётся документ вне объявленной схемы. Сейчас в
продакшн-коде нет ни одного вызова `snapshot_message_revision_on`, поэтому вся ветка снимков
не проверена реальным путём правки.
**Исправление:** если `rev.deleted`, отдавать надгробие. Добавить в DTO явное поле
`deleted`/`tombstone`, а не кодировать это в `body_json`. Формат надгробия описать в ADR,
в JS-зеркале и в фикстуре.

### WR-07: Публичные «только для тестов» мутаторы `ImService` обходят инварианты фазы

**Файл:** `crates/trackly-app/src/services/im_service.rs:411-523`
**Проблема:** `create_conversation`, `add_member` и `remove_member` — `pub` в продакшн-крейте,
без проверки прав и мимо `im_ops`. `remove_member` ставит `left_seq = last_seq` без системной
строки. Он не понижает роль `creator` у вышедшего Автора, не передаёт роль и не архивирует
опустевшую комнату. `add_member` не пишет строку «добавлен» и не шлёт сигнал. Любой новый
вызывающий (например, будущая модерация Фазы 52) молча получит беседу без Автора и без
архива, а тесты на этих функциях проверяют не ту модель, что маршруты.
**Исправление:** перевести их на `im_ops::{create_room_on, add_members_on, remove_member_on}`
или закрыть `#[cfg(any(test, feature = "test-support"))]` / `#[doc(hidden)] pub(crate)`.

## Info

### IN-01: Запрет loopback-хостов в UNC и `file://` обходится

**Файл:** `crates/trackly-core/src/domain/im_link.rs:41-44`
**Проблема:** `\\localhost.\c$`, `\\0.0.0.0\c$`, `file://localhost./c$/a` принимаются
(проверено). Также `*.ipv6-literal.net` и собственное имя ПК получателя. Запрет носит
косметический характер. Реальный риск UNC и `file://` (утечка NTLM-хэша при клике на
внешний хост) грамматикой не закрывается.
**Исправление:** нормализовать хвостовую точку и блокировать `0.0.0.0` и
`*.ipv6-literal.net`. В UI Фазы 49 показывать полный адрес ссылки и подтверждать переход
на UNC/`file://`.

### IN-02: Комментарий V063 расходится с `norm_fts`

**Файл:** `migrations/V063__im_rooms.sql:35-36`, `crates/trackly-core/src/domain/im.rs:96-98`
**Проблема:** комментарий утверждает, что «регистр и ё=е нормализуются в Rust (norm_fts)», но
`norm_fts` регистр не трогает. Регистр складывает сам токенайзер trigram (`case_sensitive 0`
по умолчанию). Фаза 50 может опереться на неверное утверждение.
**Исправление:** поправить комментарий или явно задать `tokenize='trigram case_sensitive 0'`.

### IN-03: FTS-индекс не будет очищаться при удалении или purge

**Файл:** `crates/trackly-infra/src/repos/im_sqlite.rs:602-633`
**Проблема:** `im_messages_fts` хранит копию текста (не external-content). Будущие пути
правки, удаления и purge обязаны обновлять или удалять строку FTS, иначе удалённый текст
останется доступен поиску. Гейт `im_changed_gate` этого не требует.
**Исправление:** зафиксировать требование в гейте (функция, меняющая `body_text`, обязана
трогать `im_messages_fts`) или перейти на триггеры/`content='im_messages'`.

### IN-04: `open_dialog` к существующему диалогу с отключённым собеседником отвечает NotFound

**Файл:** `crates/trackly-infra/src/repos/im_ops.rs:218-227`
**Проблема:** проверка `is_eligible_user_on(peer)` идёт раньше поиска по `dialog_key`.
Открыть уже существующий read-only диалог через «Написать» нельзя, хотя он есть в списке.
**Исправление:** сначала искать существующий диалог, проверку годности применять только
при создании.

### IN-05: Ошибка валидации текстового пути и подпись упоминания вводят в заблуждение

**Файл:** `crates/trackly-app/src/services/im_service.rs:260`
**Проблема:** все отказы `validate_doc` отдаются с `field: "doc"` и внутренним кодом
(`control_char: text: управляющий символ`), даже если пришёл `text`. Связано с WR-02.
**Исправление:** выбирать поле по ветке (`text`/`doc`) и показывать пользователю русское
сообщение без машинного кода.

---

_Проверено: 2026-12-06T04:34:23Z_
_Ревьюер: Claude (gsd-code-reviewer)_
_Глубина: standard_
