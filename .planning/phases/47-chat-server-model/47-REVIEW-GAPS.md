---
phase: 47-chat-server-model
reviewed: 2026-12-08T02:23:26Z
depth: standard
scope: "git diff 95ad7642..HEAD -- crates ui scripts (планы 47-11..47-18)"
files_reviewed: 28
files_reviewed_list:
  - crates/trackly-app/src/http/mod.rs
  - crates/trackly-app/src/services/auth.rs
  - crates/trackly-app/src/services/im_service.rs
  - crates/trackly-app/src/services/request_service.rs
  - crates/trackly-app/tests/im_caller_active.rs
  - crates/trackly-app/tests/im_caller_active_gate.rs
  - crates/trackly-app/tests/im_changed_gate.rs
  - crates/trackly-app/tests/im_disable_paths_gate.rs
  - crates/trackly-app/tests/im_doc_xss.rs
  - crates/trackly-app/tests/im_http.rs
  - crates/trackly-app/tests/im_idempotent_send.rs
  - crates/trackly-app/tests/im_membership.rs
  - crates/trackly-app/tests/im_read_only.rs
  - crates/trackly-app/tests/im_session_revocation.rs
  - crates/trackly-app/tests/im_support/mod.rs
  - crates/trackly-app/tests/im_sync.rs
  - crates/trackly-app/tests/im_user_disable.rs
  - crates/trackly-app/tests/im_ws_fanout.rs
  - crates/trackly-app/tests/suites/gates.rs
  - crates/trackly-app/tests/suites/server.rs
  - crates/trackly-core/src/domain/im.rs
  - crates/trackly-core/src/domain/im_doc.rs
  - crates/trackly-core/src/domain/im_link.rs
  - crates/trackly-infra/src/repos/im_ops.rs
  - crates/trackly-infra/tests/im_ops.rs
  - scripts/fixtures/chat-doc/cases.json
  - ui/scripts/check-chat-doc-parity.mjs
  - ui/src/lib/chat/docSchema.ts
findings:
  critical: 0
  warning: 4
  info: 6
  total: 10
status: issues_found
---

# Фаза 47: ревью закрытия пробелов (планы 47-11..47-18)

## Сводка

CR-01 закрыт: пути, которым отключённый или удалённый пользователь читал бы чат, не найдено.
Критических дефектов нет. Четыре предупреждения: противоречие WR-01 с ADR 0003, «воскресающая»
cookie, отказ на вставленный текст с невидимым символом, неполный набор невидимых символов.

Метод: чтение кода. Тесты Rust не запускались (шёл полный прогон); тестовые файлы вне гейтов,
отзыва сессии, `im_http` и `im_sync` просмотрены не построчно. JS-гейт паритета запущен: 173
документа и 111 ссылок без расхождений, 9 мутантов краснят гейт.

## Narrative Findings (AI reviewer)

### Что проследено в коде

**CR-01, пути входа**

| Путь | Результат |
|------|-----------|
| Порядок слоёв (`http/mod.rs:264-284`) | сессия, затем `link_guard`, затем `refresh_session_role`; все маршруты API слиты до слоёв |
| `flush()` и тот же запрос | tower-sessions чистит данные в памяти до удаления из БД: identity нет, даже если удаление не удалось |
| Trackly Link | та же cookie-сессия; `is_login_valid` проверяет `is_active` и `deleted_at_utc` на каждом запросе |
| Канал устройства `link_device_ws` | содержимого чата не несёт |
| «Запомнить меня» | это срок той же сессии, отдельного токена, перевыпускающего её, нет |
| Пароль, AD, SSO | отключённому сессия не выдаётся; исключение — `admin_logins`, оживление задумано (D-07 Фазы 32) |
| Рукопожатие WS | проходит `refresh_session_role`, отключённый получает 401 |
| Ошибка БД в middleware | сессия сохраняется (принято планом); 13 методов ImService проверяют вызывающего сами |

**Живой WS отключённого (принято, T-47-11-04).** Тел сообщений не несёт. Кадр чата — только
`conversationId` и `rev`, и после отключения их нет: из комнат он выведен, в диалог писать нельзя,
`dialog_effects_of_user_on` пропускает негодных получателей. Общий канал `WsEvent` продолжает идти
по роли на момент рукопожатия: id и статусы, а бывшему admin/manager ещё `requester_name`,
`actor_name`, `printer_name` и тип тревоги. Простой соединение не рвёт: браузер сам отвечает на
Ping. Формулировка «только id» в T-47-11-04 верна для чата, но не для общего канала.

**relabel_mentions.** Документ перевалидируется целиком (размер, 20000 знаков, подпись до 100).
Повтор с тем же UUID после переименования безопасен: replay ищется раньше подстановки. Невидимые
символы из `full_name` вычищаются по тому же набору (см. GWR-04).

**WR-01.** Сбор до `commit`, публикация после — на всех отключающих и оживляющих путях, включая
вход через AD/SSO (`force_admin_*`) и одобрение AD-заявки. `bootstrap_first_admin` оживлять не умеет.
Серверного цикла нет: `sync` ничего не публикует. Потребителя `im_sync` в `ui/` пока нет.

## Warnings

### GWR-01: WARNING. Сигнал WR-01 обязан игнорироваться клиентом по действующему ADR 0003

**Файлы:** `crates/trackly-infra/src/repos/im_ops.rs:507`, `crates/trackly-app/src/services/im_service.rs:881`, `docs/adr/0003-chat-model-fts-delivery.md:64-65`
**Проблема:** эффект диалога несёт `rev = last_seq`. ADR 0003 §7 требует: «сигнал с `rev <= cursor`
игнорируется» и «актуальные беседы в ответе отсутствуют». Код теперь нарушает оба правила, ADR не
обновлён. Верное условие записано лишь в ROADMAP для Фазы 48 (браузер), хотя ADR — контракт и для Link.
**Сценарий:** у клиента курсор 5, собеседника отключают, приходит `rev: 5`. Клиент по ADR отбрасывает
сигнал, поле ввода остаётся, отправка даёт 403: исходный WR-01. Клиент, повторяющий `im_sync` «до
пустого ответа» на основании второго правила, при любом диалоге зациклится.
**Исправление:** обновить ADR §7: сигнал вызывает `im_sync` независимо от `rev`; сводка диалога
приходит всегда; пустой ответ не служит признаком завершения.

### GWR-02: WARNING. Старая cookie оживает после повторного включения пользователя

**Файлы:** `crates/trackly-app/src/http/mod.rs:78-103`, `crates/trackly-app/tests/im_session_revocation.rs:149`
**Проблема:** сессия удаляется, только если с ней пришёл запрос за время отключения. Само отключение
строки `sessions` не трогает. Тест `revoked_cookie_stays_dead_after_reenable` делает такой запрос,
поэтому случай не виден.
**Сценарий:** на чужом ПК осталась cookie «запомнить меня» (30 дней). Учётную запись удаляют, через
неделю создают тот же логин с новым паролем (`create_user` оживляет тот же id) и ролью admin. Cookie
снова действует, а `refresh_session_role` повышает её до admin. Смена пароля не помогает.
**Исправление:** ввести у пользователя счётчик поколения сессий, увеличивать при отключении, удалении
и оживлении (желательно и при смене пароля), хранить его в `SessionIdentity`, при расхождении делать
`flush()`. Тест: отключить, включить, затем первый запрос — ожидать 401.

### GWR-03: WARNING. Вставленный обычный текст с невидимым символом отклоняется целиком

**Файлы:** `crates/trackly-app/src/services/im_service.rs:246-267`, `crates/trackly-core/src/domain/im_doc.rs:143`
**Проблема:** запрет WR-04 действует и на ветку `text`, где CRLF уже нормализуется, а U+200B, U+200E,
U+202A, U+FEFF дают отказ. Тот же класс, что WR-02: законный ввод из Windows.
**Сценарий:** сотрудник копирует путь из свойств файла Windows (вкладка «Безопасность» добавляет в
начало U+202A) и отправляет. Ответ 400 «text: управляющий или невидимый символ». Найти символ глазами
нельзя, повтор из очереди отправки падает всегда.
**Исправление:** в ветке `text` удалять символы `is_spoofing_char` до проверки на пустоту и длину.
Строгий отказ для `doc` (D-17) оставить; чистку при вставке записать во входные условия Фазы 49.

### GWR-04: WARNING. Набор невидимых символов неполон: возможна комната с пустым на вид названием

**Файлы:** `crates/trackly-core/src/domain/im_doc.rs:128`, `crates/trackly-core/src/domain/im.rs:119`, `ui/src/lib/chat/docSchema.ts` (`isSpoofingCp`)
**Проблема:** не входят U+00AD, U+115F, U+1160, U+180E, U+206A..U+206F, U+3164, U+FFA0. U+200D
разрешён ради эмодзи, но и в одиночку. `trim()` их не срезает.
**Сценарий:** `im_room_create` с `title = "\u{3164}"` или `"\u{200D}"` проходит все проверки: у
участников строка без видимого названия. Так же отправляется видимо пустое сообщение, а подпись
упоминания из `full_name` может сохранить U+3164.
**Исправление:** дополнить набор в Rust, JS и фикстуре; U+200D принимать только между символами
эмодзи; для названия требовать хотя бы один видимый символ.

## Info

### GIN-01: системный «Администратор» теперь может открыть диалог

**Файл:** `crates/trackly-infra/src/repos/im_ops.rs:224-245`
**Проблема:** проверка вызывающего `is_eligible_user_on` (исключала `is_system`) заменена на
`require_active_caller_on`. Раньше был NotFound, теперь диалог создаётся, но сигналов об отключении
собеседника системный не получает. `create_room_on` его по-прежнему не пускает. Достижимо, если
системной записи задать пароль (`update_user` это не запрещает).
**Исправление:** при создании нового диалога вернуть `is_eligible_user_on(caller)`.

### GIN-02: границы позиционных гейтов

**Файлы:** `crates/trackly-app/tests/im_caller_active_gate.rs:138,173`, `crates/trackly-app/tests/im_disable_paths_gate.rs`
**Проблема:** на текущем коде гейты не вакуумны, но обходятся так: (1) `let _ =
require_active_caller_on(..)` без `?` зелёный; (2) новый метод с параметром не `caller: &Identity`
в инвентарь не попадает; (3) проверяется только первое замыкание функции; (4) гейт отключения читает
лишь `auth.rs` и `request_service.rs`, `UPDATE users` в третьем файле невидим; (5) замена условия
`patch.is_active.is_some()` на `deactivates_user` гейт не краснит. Пункты 1 и 5 сейчас держат
поведенческие тесты.
**Исправление:** требовать `)?` после вызова, искать любой `&Identity`, обходить весь `src`.

### GIN-03: вакуумный случай n4 в тесте CRLF

**Файл:** `crates/trackly-app/tests/im_http.rs:810`
**Проблема:** 10000 CRLF стоят в начале строки, их срезает `trim()`. Остаётся 10000 знаков и без
нормализации, порядок «нормализация, затем длина» не проверен; комментарий «20000 пар» неверен.
**Исправление:** поместить CRLF внутрь текста, чтобы до нормализации длина превышала 20000, а после нет.

### GIN-04: в сообщения пользователю попали служебные слова

**Файл:** `crates/trackly-core/src/domain/im_doc.rs:143-153,326`
**Проблема:** `e.message` теперь показывается пользователю: «ссылка не по грамматике D-19»,
«text: управляющий…», «kind: user или all».
**Исправление:** отдельный русский текст для пользователя по `code`.

### GIN-05: числовые формы loopback проходят

**Файл:** `crates/trackly-core/src/domain/im_link.rs:64`
**Проблема:** `\\2130706433\share`, `file://0x7f000001/x`, `file://0177.0.0.1/x` разрешены. Rust и JS
согласованы, запрет объявлен косметическим (внешний UNC и так допустим), нового риска нет.
**Исправление:** не требуется; при желании закрепить случаи в фикстуре.

### GIN-06: SSO не меняет идентификатор сессии (вне диффа)

**Файл:** `crates/trackly-app/src/http/sso.rs:66`
**Проблема:** `issue_sso_session` делает `flush` и `insert` без `cycle_id()`. Комментарий в
`establish_session` описывает следствие: сессия создаётся под старым id, подложенная до входа cookie
остаётся валидной. Существовало до этих планов.
**Исправление:** вызвать `establish_session`.

---

_Ревьюер: Claude (gsd-code-reviewer). Глубина: standard. WR-03, WR-06, IN-03 отложены намеренно и не повторяются._
