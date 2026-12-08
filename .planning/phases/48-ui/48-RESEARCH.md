# Phase 48: Чат — UI-ядро (браузер) - Research

**Researched:** 2026-12-08
**Domain:** браузерный клиент мессенджера на Svelte 5 + серверные дополнения (axum/rusqlite) + перерисовка служебных экранов Link в ДС `--lk-*`
**Confidence:** HIGH по инвентарю кода и реестровым гейтам (снято с исходников), MEDIUM по поведению браузеров (прокрутка, видимость), LOW только там, где помечено `[ASSUMED]`

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

**Черновики (CHT-10)**
- **D-01:** Черновик беседы хранится **на сервере**, по паре (пользователь, беседа): черновик из браузера виден в Link и на другом ПК; на общем компьютере ничего не остаётся.
- **D-02:** Конфликт двух мест (браузер + Link открыты одновременно) — **«последний писавший»**. Превью «Черновик:» в сайдбаре другого места обновляется живьём; в редактор, где человек сейчас печатает (открытая беседа), чужая версия **не вталкивается**. Отправка сообщения стирает черновик везде.
- **D-03:** При потере связи черновик держится **локальной копией до синхронизации**: пока сервер недоступен — лежит локально (браузер — хранилище страницы, по пользователю), при переподключении уходит на сервер, после успешной записи локальная копия удаляется; при выходе из учётной записи локальные копии стираются.
- **D-04:** Сохранение — с задержкой ~500 мс после изменения (UI-SPEC §9 / строка 832); заметной индикации в редакторе нет, только «Черновик:» в сайдбаре (вытесняет превью, UI-SPEC §6.2).

**Прочтение и непрочитанное (CHT-07, CHT-08)**
- **D-05:** Сообщение считается прочитанным, **когда оно попало в видимую область ленты И вкладка/окно на переднем плане** (не по факту открытия беседы). Длинная пачка дочитывается по мере прокрутки; от этого считаются счётчики и ✓/✓✓ в 1:1.
- **D-06:** Разделитель «Новые сообщения»: при открытии беседы — перед первым непрочитанным (UI-SPEC §7.3). Дополнительно: если беседа открыта, вкладка была в фоне и пришли новые сообщения — при возврате разделитель **ставится перед первым новым непрочитанным** (сдвигается на новое место).
- **D-07:** Серверная отметка прочтения (курсор прочитанного участника, счётчики непрочитанного по беседам и суммарный для пункта «Чат» в сайдбаре Trackly) — если Фаза 47 её не даёт, она входит в Фазу 48 (маршрут + событие доставки по ADR 0003, чтобы ✓✓ и счётчики обновлялись в других местах того же пользователя).

**Цветовое оформление (направление ДС Link)**
- **D-08:** Направление (Сланец / Терракота / Малина) — **настройка пользователя на сервере**, общая для Link и браузерного чата: выбрал в Link — остров чата в браузере того же цвета. В браузере выбора нет (как в прототипе, UI-SPEC §14.1); без выбора — А «Сланец».
- **D-09:** Окно «Настройки» Link с разделом «Оформление» (переключатели направления и значка) — **в Фазе 51**, как решено в D-35 Фазы 46. В 48 `link-ui` содержит токены всех трёх направлений и все три значка, но работает с умолчаниями А / значок 3 (или с серверным значением, если оно уже задано).
- **D-10:** Хранение и маршруты настройки оформления (чтение и запись) делаются в **Фазе 48**; UI выбора появляется в 51. Тема острова следует теме Trackly (ДС §12 п.3), не настройке Link.

**Отправка и неотправленные (CHT-09)**
- **D-11:** При потере связи сообщение висит «Отправляется…» и **уходит само при возврате связи, пока недолго — порядка 1 минуты** (без дублей — идемпотентный `clientMsgId`, ADR 0003 §6, D-11 Фазы 43). Не ушло за это время или сервер отказал (4xx) — «Не отправлено · Повторить · Удалить» (UI-SPEC §7.1). Это расширение D-12 Фазы 43 (три повтора 1/2/4 с) для чата: окно ожидания покрывает переподключение сокета.
- **D-12:** При перезагрузке страницы / перезапуске Link неотправленные сообщения **возвращаются в черновик беседы** (как `restoreText` в чате заявок: склеиваются с набранным через перевод строки), сами не уходят. Исследователь проверяет риск дубля: сообщение могло дойти до сервера до перезагрузки — сверка по `clientMsgId` при ресинке, прежде чем возвращать текст в черновик.

**Серверные дополнения в этой фазе**
- **D-13:** Миграция и маршруты для черновиков (D-01) и настройки оформления (D-10) — в Фазе 48, Фаза 47 не расширяется. Маршруты — `/api/v1/*` с авторизацией по членству в беседе (черновики) и по самому пользователю (оформление); новая миграция обязана ставить `PRAGMA user_version`.

**Перенесено из прежних фаз (не переспрашивалось)**
- Чат в браузере — остров `.lk-root` в ДС Link; пункт «Чат» в сайдбаре Trackly у всех ролей с бейджем непрочитанного; в десктопном Trackly пункта нет (UI-SPEC §14.1, D-06 Фазы 46).
- Плоская лента, группировка автора, системные строки, аватары-инициалы (D-11…D-15 Фазы 46).
- Enter — отправить, Shift+Enter — новая строка (D-19 Фазы 46).
- Один список бесед, закреплённые блоком сверху; «Написать» — один диалог выбора людей (D-20, D-21 Фазы 46). Поиск в сайдбаре — беседы и люди (§6.2.2); секция «Сообщения» (§6.2.3) — Фаза 50.
- Доставка «сигнал + догрузка», ресинк тихий и не трогает несохранённый ввод (D-04, D-08…D-10 Фазы 43).
- Общие компоненты чата — в общем фронтенд-пакете монорепо (решение вехи v1.5, ADR 0001), чтобы Фаза 51 смонтировала тот же чат в окне Link.
- Изоляцию острова проверяет тест компонента — перенос `assertIsolation()` прототипа (ДС §12 п.5).

### Claude's Discretion
- Порог «видимости» для прочтения (доля сообщения на экране, задержка) и пакетирование отметок.
- Точная длительность окна автоповтора (~1 мин) и связь с состоянием сокета.
- Имя и состав нового пакета (`packages/chat` или иное) и граница с `link-ui`.
- Формат локальной копии черновика и неотправленных (ключи, очистка).

### Deferred Ideas (OUT OF SCOPE)
- Выбор оформления в браузерном Trackly — не берём (отступление от прототипа); выбор только в «Настройках» Link (Фаза 51).
- Очередь неотправленных, переживающая перезагрузку и досылаемая сама, — отвергнута в пользу возврата в черновик (D-12).
- Не входит в фазу (раздел Phase Boundary): редактор с форматированием, эмодзи, вложения, @, ответы (Фаза 49); правка, удаление, реакции, меню сообщений, информация, пересылка, закрепление сообщений, поиск по сообщениям (Фаза 50); чат в окне Link, уведомления, окно «Настройки» Link (Фаза 51); модерация (Фаза 52).
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| CHT-07 | Сайдбар: поиск, «Написать», список бесед с превью, временем, счётчиком | Серверу не хватает `unreadCount`, имени автора в превью и серверного черновика в списке (раздел «Что сервер должен добавить»); клиент: пакет `@trackly/chat`, `im_list` + `im_people_search` + `im_open_dialog`/`im_room_create` уже есть |
| CHT-08 | Лента: группы, разделители дней, «Новые сообщения», переход к первому непрочитанному | Нужен `im_history` (страницы вокруг/до/после seq): `im_sync` отдаёт только последнюю страницу и дельту по rev; ручное якорение прокрутки; чистые функции группировки |
| CHT-09 | Enter / самолётик; «отправляется» / «ошибка с повтором» | `im_send` + `clientMsgId` готовы; клиент: `sendWithRetry` с длинным графиком задержек (~63 с), персистентная запись неотправленного для D-12 |
| CHT-10 | Черновик на беседу переживает перезапуск | Новые `im_drafts` (V065) + маршруты + сигнал; локальная копия в localStorage по пользователю (D-03) |
| CHT-11 | Чат всем ролям в браузере; в десктопе скрыт | Пункт сайдбара + вкладка сотрудника + маршрут `/chat` в обоих наборах; `isTauri` скрывает; гейты `check-employee-routes/tabs/api`, фикстура команд сотрудника |
| LNK-13 | «О программе» из меню учётной записи и трея; служебная строка убрана | `link_info` расширить полем `computer`; пункт трея + Tauri-событие; `StatusLine`/`LinkLogo` удалить; переписать `check-link-layout` |
</phase_requirements>

## Summary

Фаза 47 исполнена и даёт полноценную серверную модель (12 маршрутов `im_*`, миграции V058/V059/V063/V064), но **клиентского потребителя `im_*` в репозитории нет вообще** (`ui/`, `packages/`, `link-ui/` не содержат ни `im_sync`, ни `im_changed`) [VERIFIED: grep по ui/src, packages, link-ui/src]. Сервер при этом не умеет ровно того, на чём стоят CHT-07/08/10 и D-05/D-07: **нет маршрута отметки прочтения** (`last_read_seq` пишется только при создании/входе участника), **нет счётчиков непрочитанного**, **нет страничной подгрузки истории** (есть только «последняя страница» и «дельта по rev»), **нет имён авторов** в DTO сообщений и превью, **нет прочитанности собеседника** для ✓✓, **нет черновиков и настройки оформления**. Все эти серверные дополнения входят в Фазу 48 (D-07, D-13) и пройдут через набор реестровых гейтов (раздел «Реестровые гейты»), которые заранее известны.

Фронтенд собирается как **два новых source-пакета** по правилам ADR 0001: `@trackly/link-design` (токены `--lk-*` трёх направлений × двух тем, `LkRoot`, примитивы, значки; генерируется из утверждённого прототипа и сверяется гейтом) и `@trackly/chat` (типы DTO, адаптер хоста, сторы, чистые политики, компоненты). Остров `.lk-root` изолируется статически (гейт) и чистой функцией атрибутов; **`assertIsolation()` как DOM-тест перенести нечем** (в репозитории нет jsdom/Playwright), поэтому перенос = структурный гейт + поведенческий тест чистой функции + ручная проверка в реальном LAN-браузере. Link-часть (служебные экраны, «О программе») — отдельная ветка работ в `link-ui` и `link-app` с известными гейтами, закрепляющими старый облик (`check-link-layout` [L1] прямо требует `LinkLogo`, `StatusLine`, `Tabs «Чат»`).

Переименование «Создатель» → «Автор» в `46-UI-SPEC.md`/прототипе упирается в заморозку: `check-prototype.mjs --approval` сверяет sha256 `index.html` с файлом **и с содержимым в указанном коммите**. Безопасный порядок — два коммита (правка прототипа → обновление APPROVAL с хэшем этого коммита); `rubezh-1.html` трогать не нужно (раздел «Переименование»).

**Primary recommendation:** идти сервер → переименование/ADR → `link-design` → `chat` → интеграция в `ui/` → Link; серверные новшества делать **аддитивными** (`#[serde(default)]`, новые маршруты, один новый сигнал `im_state_changed`), каждый новый маршрут сразу регистрировать во всех реестровых гейтах (таблица ниже), иначе они покраснеют на границе волны.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Авторизация, окно видимости, членство | API / Backend | — | Правила не обходимы клиентом (Фаза 47); клиент только показывает |
| Счётчики непрочитанного, ✓✓, превью | API / Backend | Browser | Считает сервер (`unreadCount`, `peerLastReadSeq`); клиент не считает локально (как `unreadStore` заявок, 41.5) |
| Отметка прочтения (когда «видно») | Browser / Client | API | Видимость знает только клиент (IntersectionObserver + фокус окна); сервер хранит монотонный курсор |
| Черновики | API / Backend | Browser | Истина на сервере (D-01); локальная копия — страховка при обрыве (D-03) |
| Неотправленные сообщения | Browser / Client | API | Очередь и «Не отправлено» — клиентские; идемпотентность `clientMsgId` — серверная |
| Направление оформления / значок | API / Backend | Browser | Настройка пользователя на сервере (D-08/D-10); остров применяет `data-dir` |
| Изоляция острова (`--lk-*` vs `--tr-*`) | Browser / Client | CDN / Static (CSS) | Чистая верстка + статический гейт |
| Скрытие «Чат» в десктопе | Browser / Client | — | `isTauri`; сервер для десктопа и так не даёт личности IM (admin-sentinel без `user_id` получает 403) |
| «О программе» (версия, WebView2, папка, компьютер) | Link: Rust (`link-app`) | Link: webview | Данные только у Rust; webview рисует (ADR 0002: сети в webview нет) |

## Standard Stack

Новых внешних зависимостей **нет**: всё в стеке проекта (Svelte 5.55, Vite 6, sass, TS 5, vite-plugin-svelte 5) [VERIFIED: ui/package.json]. Версии Cargo — из `Cargo.toml`, не из CLAUDE.md (дрейф: rusqlite 0.41, refinery 0.10) [CITED: память claude_md_stack_versions_drift; подтверждено 47-VERIFICATION].

### Core (внутренние пакеты монорепо)
| Пакет | Назначение | Почему так |
|-------|-----------|------------|
| `@trackly/link-design` (новый, `packages/link-design`) | токены `--lk-*`, `LkRoot.svelte`, примитивы `Lk*`, значки, `islandAttrs()` | ДС Link не должна жить в `@trackly/design` (там `--tr-*`); DS §12.1: `--lk-*` объявляются только на `.lk-root` |
| `@trackly/chat` (новый, `packages/chat`) | DTO-типы, `ChatHost`, сторы, политики, компоненты чата | ADR 0001 + CONTEXT: общий пакет, чтобы Фаза 51 смонтировала тот же чат в Link |
| `@trackly/transport` (есть) | `sendWithRetry`, `newClientId`, `onWsEvent`/`onWsResync` | переиспользуется; `apiCall`/WS в пакет чата — через адаптер хоста, не импортом (в Link сети в webview нет, ADR 0002) |
| `@trackly/kit` (есть) | только `utils/*`, `stores/userScoped`, `stores/theme` | компоненты kit рисуют `--tr-*` и внутрь острова не допускаются (DS §12.1) |

### Alternatives Considered
| Вместо | Можно | Компромисс |
|--------|-------|-----------|
| Два пакета | один `@trackly/chat` с токенами внутри | Link служебные экраны (без чата) тоже на `--lk-*`; отдельный `link-design` не тянет чат в `link-ui` |
| Виртуализация ленты | `content-visibility`/библиотека | Не нужна: страницы по 50, потолок в памяти ~500 (см. Pitfalls); библиотек не добавляем |
| Один сигнал `im_state_changed` | три сигнала (draft/read/prefs) | Один — меньше правок гейтов и union'ов; поле `scope` различает |

**Installation:** `pnpm install` (только workspace-ссылки; `pnpm-lock.yaml` обновится и коммитится — в CI `--frozen-lockfile`). В `ui/package.json` и `link-ui/package.json` добавить `"@trackly/link-design": "workspace:*"`, в `ui` ещё `"@trackly/chat": "workspace:*"`.

## Package Legitimacy Audit

Внешние пакеты в этой фазе **не устанавливаются** (только workspace-пакеты `@trackly/*`, `private: true`). slopcheck не требуется. **Packages removed / flagged: none.**

## Инвентарь `im_*` в КОДЕ (вопрос 1)

[VERIFIED: crates/trackly-app/src/http/im.rs, dto/im.rs, services/im_service.rs, im_hub.rs, http/ws.rs, migrations/V058,V063,V064]

**Маршруты** (все `POST /api/v1/<имя>`, JSON camelCase, `session_identity` + `require_active_caller_on`; Tauri-близнецов нет): `im_send`, `im_sync`, `im_people_search`, `im_open_dialog`, `im_room_create`, `im_members_add`, `im_member_remove`, `im_leave`, `im_transfer_author`, `im_members_list`, `im_pin`, `im_list`. Тела:
- `im_send {conversationId, clientMsgId, text? | doc?, replyToId?}` → `{message, replay}`; ровно одно из `text`/`doc`; 20 000 знаков (`IM_MAX_TEXT_CHARS`); `clientMsgId` 1..64 `[A-Za-z0-9_-]`; ошибки 404 (не участник) / 403 (read-only) / 400.
- `im_sync {cursors:[{conversationId, rev}], limit?}` → `{conversations:[{conversation, messages, reload}]}`; страница 50 (макс 200), до 500 курсоров, порог reload 200.
- `im_list {}` → `{conversations:[ImConversationDto]}`: закреплённые первыми, затем по времени последнего сообщения.
- `im_people_search {query, limit?}` → `[{userId, fullName}]` (только ФИО; лимит 20/макс 50; пустой запрос = первые по алфавиту).
- `im_open_dialog {peerUserId}` → `ImConversationDto` (идемпотентно по `dialog_key`); `im_room_create {title, memberUserIds}`; `im_members_add/remove/leave/transfer_author/members_list/pin`.

**DTO**
- `ImConversationDto`: `id, kind('dialog'|'room'), title, lastSeq, lastReadSeq, readOnly, leftSeq, myRole('creator'|'member'; подпись «Автор» рисует клиент), archived, readOnlyReason('left'|'archived'|'peer_disabled'), pinnedAtUtc, peerUserId, peerFullName, lastMessage{kind, authorUserId, bodyText, createdAtUtc}`.
- `ImMessageDto`: `id, conversationId, seq, rev, kind('text'|'system'), authorUserId, clientMsgId(только автору), isOwn, bodyJson, bodyText, createdAtUtc, replyToId`. Времена — **секунды** unix.
- Системные строки приходят **готовым русским текстом в `bodyText`** с уже переименованным «Автор» (`Комната «X» создана · Автор: N`, `Новый Автор: N`, `Роль Автора передана: N`) [VERIFIED: trackly-core/src/domain/im.rs:175-181]. Клиент рисует `bodyText` как есть.

**Чего НЕТ (подтверждено чтением кода):**
| Нужное | Есть? | Следствие |
|--------|-------|-----------|
| Запись курсора прочтения | **нет**: `last_read_seq` пишется только в `create_room_on`, `add_members_on`, `rejoin_member_on`, `insert_member_joined_on` | маршрут `im_mark_read` (D-07) |
| Автор не «непрочитывает» своё | `send_request` `last_read_seq` автора не двигает | счётчик обязан исключать `author_user_id = me` |
| `unreadCount` в DTO | нет (только `lastSeq` и `lastReadSeq`) | считать на сервере (SQL ниже) |
| Прочитанность собеседника (✓✓) | нет (DTO отдаёт только мой `lastReadSeq`) | `peerLastReadSeq` у диалога |
| Страницы истории | нет: `im_sync` = последняя страница или дельта `rev > cursor`; «вверх» и «вокруг первого непрочитанного» не умеет | маршрут `im_history` |
| Имя автора | нет: `members_list` не отдаёт вышедших, у сообщения только `authorUserId` | `authorFullName` в `ImMessageDto` и `ImLastMessageDto` |
| Черновики, настройка оформления | нет | V065 + маршруты |
| Клиентская дедупликация `clientMsgId` | серверная есть (replay); клиентского потребителя нет | реализуется в сторе чата (сверка по `clientMsgId` в синке) |
| Фильтр `im_sync` по беседам | нет: беседы без курсора отдаются **все** (по странице), см. ниже | необязательное поле `conversationIds` (аддитивно) |

**WS:** кадр `{"type":"im_changed","conversationId":N,"rev":M}` — единственный IM-сигнал (`ImSignal::Changed`), канал на пользователя (ёмкость 256, `Lagged` → `resync_required`); ветка `select!` в `http/ws.rs` (~строка 394). `WsEvent` в `ws.ts` его **не содержит** (`packages-compat.ts` требует взаимной присваиваемости с bindings, поэтому `im_*` в union добавлять нельзя): кадр доходит до обработчиков `onWsEvent` как есть (через `dispatch(msg)`), клиент приводит тип сам.

**Таблицы:** `im_conversations, im_members(last_read_seq, muted, visible_from_seq, left_*), im_messages, im_pins, im_message_revisions, im_messages_fts` (+ идемпотентные индексы V059). Последняя миграция — **V064** (`users.session_epoch` + триггер); следующая — **V065**.

## Что сервер должен добавить (вопрос 2)

Всё аддитивно: старые клиенты (Link, Фаза 44) продолжают разбирать ответы; новые поля с `#[serde(default)]`.

### 2.1 Миграция `V065__im_client_state.sql` (последняя строка `PRAGMA user_version = 65;`)
- `im_drafts(user_id INTEGER NOT NULL, conversation_id INTEGER NOT NULL, body TEXT NOT NULL, format TEXT NOT NULL DEFAULT 'text' CHECK(format IN ('text','doc')), updated_at_utc INTEGER NOT NULL, PRIMARY KEY (user_id, conversation_id))`. Колонка `format` заводится сейчас, чтобы Фаза 49 (редактор, `doc`) не перестраивала таблицу (урок V042: перестройка в refinery-транзакции опасна) `[ASSUMED: формат для Ф.49]`.
- `link_user_prefs(user_id INTEGER PRIMARY KEY, direction TEXT NOT NULL DEFAULT 'A' CHECK(direction IN ('A','B','V')), icon INTEGER NOT NULL DEFAULT 3 CHECK(icon BETWEEN 1 AND 3), updated_at_utc INTEGER NOT NULL)`; без FK на `users` (как V058: записи переживают удаление).
- `ALTER TABLE im_members ADD COLUMN last_read_at_utc INTEGER NULL` — запас для «когда прочитал» (MOP-05, Фаза 50); аддитивно `[ASSUMED]`.
- Тест миграции: добавить строку в `migration_files_end_with_user_version` (`crates/trackly-infra/tests/im_migration.rs`); `test_db` берёт ожидаемую версию из `max_known_version()` — править не надо. `build.rs` пересобирает крейт при новом `.sql` (иначе тесты шли бы без миграции — см. память embed_migrations).

### 2.2 Прочтение (D-05, D-07)
- **`im_mark_read {conversationId, upToSeq}`** → `ImConversationDto` (свежая сводка). `last_read_seq = MAX(last_read_seq, MIN(upToSeq, last_seq окна))`, монотонно; `last_read_at_utc` ставится при реальном продвижении. Вышедший участник (`left_at_utc`) → no-op (непрочитанного у него нет); архивная комната и `peer_disabled` читать можно. Права: членство, `require_active_caller_on`.
- **Не двигать курсор автора при `im_send`** (решение: клиент сам отчитывается о видимых сообщениях, включая свои; сервер проще и соответствует D-05) `[ASSUMED]`.
- **`unreadCount`** в `ImConversationDto`: `COUNT(*)` сообщений окна с `seq > last_read_seq`, `kind='text'`, `author_user_id IS NOT me`; системные строки **не считаются** (иначе «Комната создана» даёт бейдж) `[ASSUMED]`; у вышедшего = 0. Индекс `UNIQUE(conversation_id, seq)` покрывает выборку.
- **`peerLastReadSeq`** (только диалог): `last_read_seq` собеседника → клиент рисует ✓ при `seq > peerLastReadSeq`, ✓✓ иначе (только свои сообщения).
- **`authorFullName`** в `ImMessageDto` и `ImLastMessageDto` (JOIN `users.full_name`; для превью комнаты «Петров П.П.: …»).
- Суммарный счётчик пункта «Чат» = сумма `unreadCount` по `im_list` (заглушённых нет до Фазы 51).

### 2.3 История (CHT-08)
- **`im_history {conversationId, beforeSeq?, afterSeq?, aroundSeq?, limit?}`** → `{messages, hasOlder, hasNewer}`; не более одного из трёх указателей (иначе 400); пусто = последняя страница; `limit` по умолчанию 50, максимум 200 (`clamp`, как `SYNC_PAGE_MAX`); сообщения по возрастанию `seq`; `around` даёт ~limit/2 до и после (разделитель в верхней трети).
- Окно видимости обязательно: `member_window(visible_from_seq, left_seq)`. Для вышедшего участника (`left_seq`) нужен вариант `left_view` со снимками ревизий (D-13, `left_effective_on`): существующий `left_view_rows_on` приватный и фильтрует по `rev`, его надо расширить границами `seq` — **самая рискованная серверная часть**, требует мутационных тестов (правки появятся только в Фазе 50, но гейт D `im_changed_gate` уже следит за снимками).
- Обоснование: клиент открывает беседу с непрочитанным по `aroundSeq = lastReadSeq + 1`; листание вверх — `beforeSeq`; дочитывание вниз — `afterSeq`.

### 2.4 Черновики (D-01..D-04)
- **`im_draft_put {conversationId, body, format?}`** → `{updatedAtUtc}`; пустое тело = удаление строки; членство + `can_post` (иначе 404/403, существование чужой беседы не раскрывается); лимит тела `IM_MAX_TEXT_CHARS` (формат `doc` — `MAX_RAW_BYTES` 262 144 после проверки схемы в Ф.49; в 48 только `text`).
- **`im_draft_list {}`** → `[{conversationId, body, format, updatedAtUtc}]` только для бесед, где пользователь ещё может писать.
- **Отправка стирает черновик** в той же транзакции `send_request` (`DELETE FROM im_drafts`), сигнал `scope:"draft"` в свой канал (D-02: «Отправка стирает черновик везде»).
- Конфликт: «последний писавший» — сервер ставит `updated_at_utc = max(now, prev+1)`; клиент **не** вталкивает чужую версию в открытый редактор (D-02), только обновляет превью.

### 2.5 Настройка оформления (D-08, D-10)
- **`link_prefs_get {}`** → `{direction:"A"|"B"|"V", icon:1|2|3}` (нет строки → `A`/`3`); **`link_prefs_set {direction?, icon?}`** с белым списком значений (400 на остальное). Только своя строка (`user_id` берётся из сессии, не из тела). Сигнал `scope:"prefs"` в свой канал (остров в другом браузере перекрашивается живьём).
- Имя маршрута — `link_prefs_*`, а не `im_*`: настройка общая для Link и чата.

### 2.6 Сигнал синхронизации между местами одного пользователя
Один новый вариант `ImSignal::StateChanged {conversationId: Option<i64>, scope: "draft"|"read"|"prefs"}` → кадр `{"type":"im_state_changed","conversationId":N,"scope":"read"}`; **без тела** (текст черновика не летит по сокету). Получатели: сам пользователь (все его места); для `scope:"read"` в диалоге — ещё собеседник (обновить ✓✓). Реакция клиента: `draft` → `im_draft_list`; `read` → сводка беседы (`im_list` или `im_sync` по ней); `prefs` → `link_prefs_get`. Публикация — только ПОСЛЕ коммита писателя, как у `im_changed` (гейт A/B это держит). Всплеск сигналов черновика гасит клиентский дебаунс 500 мс; при переполнении канала 256 клиент получает `resync_required` (шумно, но безопасно).

### 2.7 `im_sync`: необязательное `conversationIds`
Сейчас беседы без курсора отдаются **все** постранично (`None => messages_last_page_on`). Клиент, который держит ленту одной открытой беседы, не хочет получать по 50 сообщений из каждой. Добавить `conversationIds: Option<Vec<i64>>` (аддитивно; нет поля = старое поведение, контракт Link не меняется). Альтернатива без серверной правки — слать курсор `lastSeq` для всех неоткрытых бесед (работает, но хрупко) `[ASSUMED: выбираем поле]`.

### 2.8 GWR-01/03/04 — что нужно ДО клиента
| Находка | Нужно до клиента 48? | Решение |
|---------|---------------------|---------|
| **GWR-01** (ADR 0003 §7 противоречит коду) | **ДА** — клиент пишется по ADR | Первый план фазы: переписать §7 и §11: сигнал `im_changed` вызывает догрузку **независимо от `rev`** (для диалога `rev = last_seq` при отключении/включении собеседника); сводка диалога в `im_sync` приходит всегда; «пустой ответ» не признак завершения; добавить описание `im_state_changed`, `im_history`, `im_mark_read`. Клиентское правило: при любом `im_changed` перечитать сводку беседы; истина — ответ сервера |
| **GWR-04** (комната с «пустым» названием) | **Частично ДА** — «Написать» создаёт комнаты | В 48: сервер отклоняет название без видимого символа (U+3164, U+115F/1160, U+180E, U+206A..206F, U+00AD, одиночный U+200D); клиент зеркалит проверку для кнопки. Полный набор для `doc` (общая фикстура Rust/JS, гейт `check-chat-doc-parity`) — Фаза 49 |
| **GWR-03** (вставка с U+202A отклоняется) | НЕТ — в 48 поле простое, но Windows-вставки реальны | Дёшево и безопасно: в ветке `text` вычищать `is_spoofing_char` до проверок (серверная правка в одном месте); иначе «Не отправлено» повторяется вечно. Рекомендация: сделать в том же плане, что GWR-04 |
| GWR-02 | закрыто (`2d161363`, V064) | — |

## Architecture Patterns

### System Architecture Diagram

```
LAN-браузер (любая роль)                           Сервер Trackly (axum, single-writer)
┌──────────────────────────────────┐
│ ui/ App (Layout | EmployeeLayout)│  cookie-сессия + session_epoch (refresh_session_role)
│  └ ChatScreen (маршрут /chat)    │
│     └ <LkRoot dir=prefs theme=tr>│   ← островок: --lk-* только здесь
│        └ @trackly/chat           │
│           ChatHost (адаптер) ────┼──POST /api/v1/im_list ───────────────► im_service.list  (+unreadCount, peerLastReadSeq)
│           stores:                │  POST im_history (around/before/after)► история в окне видимости
│            conversations ◄───────┼──POST im_sync {cursors,conversationIds}► дельта rev / reload
│            messages (по беседе)  │  POST im_send {clientMsgId} ──────────► replay-идемпотентность, DELETE draft
│            read-tracker (IO+focus)──POST im_mark_read {upToSeq} ────────► MAX(last_read_seq), сигнал read
│            drafts (500 мс) ──────┼──POST im_draft_put / im_draft_list ───► im_drafts (user, conv)
│            pending (localStorage)│  POST link_prefs_get/set ─────────────► link_user_prefs
│                                  │
│  WS (refcount-singleton ws.ts) ◄─┼── im_changed{conv,rev}  (после коммита, по членству)
│   onWsEvent + onWsResync         │   im_state_changed{conv?,scope}  (свои места / ✓✓ собеседнику)
│                                  │   resync_required / hello / pong
└──────────────────────────────────┘
Link (Фаза 48 — без чата): link-ui (shell+служебные экраны в --lk-*) ◄── Tauri: link_info{+computer}, событие link-open-about (трей)
```

### Recommended Project Structure
```
packages/
├── link-design/                 # @trackly/link-design
│   ├── package.json             # exports: "./*.svelte", "./*" (.ts), "./tokens.scss", "./global.scss"
│   └── src/
│       ├── styles/tokens.scss   # СГЕНЕРИРОВАНО из prototype/index.html (`.lk-root[data-dir][data-theme]`)
│       ├── styles/island.scss   # локальный сброс внутри .lk-root (box-sizing, шрифт, focus-visible)
│       ├── LkRoot.svelte, islandAttrs.ts, prefs.ts
│       ├── LkButton.svelte, LkInput.svelte, LkModal.svelte, LkToast*.svelte, Avatar.svelte, Callout.svelte …
│       └── icons/ (inline <symbol>), logo/ (три значка)
└── chat/                        # @trackly/chat
    ├── package.json
    └── src/
        ├── types.ts             # DTO im_* (вручную: specta для IM нет, D-02 ф.43)
        ├── host.ts              # ChatHost: call(name,args), user, platform, now
        ├── policies/            # чистый TS: groupMessages, dayLabels, preview, unread, draftMerge, retry
        ├── stores/*.svelte.ts   # conversations, messages, readTracker, drafts, pending, unreadTotal
        └── components/*.svelte  # ChatShell, ConversationList/Row, SearchBar, NewChatModal, Feed, MessageGroup, DayDivider, NewDivider, JumpButtons, Composer, ReadOnlyBar
ui/src/features/chat/ChatScreen.svelte   # тонкая обвязка: setChatHost, LkRoot, ws wiring
```

### Pattern 1: Остров `.lk-root` (DS §12, UI-SPEC §14.1)
**What:** `LkRoot` рисует `<div class="lk-root" data-dir={dir} data-theme={theme}>`; `theme` берётся из `themeStore.resolved` Trackly (не из темы Link), `dir` — из серверной настройки (`A` по умолчанию). Токены объявлены **только** в селекторах `.lk-root[data-dir=…][data-theme=…]` и `.lk-root[data-theme=…]` (общие). Модалки острова портируются **внутрь** `.lk-root` (не в `body`): иначе `kit/utils/portal.ts` вынес бы их в зону `--tr-*`.
**Gotchas:** `packages/design/src/styles/global.scss` задаёт `*:focus-visible { box-shadow: 0 0 0 3px var(--tr-focus-ring) }` и стили скроллбара — они просочатся в остров; перекрыть `.lk-root *:focus-visible { box-shadow: 0 0 0 2px var(--lk-focus) }` (специфичность выше). `check-tokens` Rule 2/4 запрещает hex и `rgba()` в `<style>` `.svelte` — токены остаются в `.scss`, компоненты берут только `var(--lk-*)`.

### Pattern 2: Сигнал + догрузка (ADR 0003, D-04 Ф.43)
**What:** на `im_changed` клиент **всегда** перечитывает: открытая беседа → `im_sync {cursors:[...], conversationIds:[открытая]}`; остальные → `im_list` (дебаунс 500 мс). Сигнал не отбрасывается по `rev <= известного` (условие клиента из Фазы 47). Дельта дописывается в ленту только при `!hasNewer`; иначе обновляется лишь сводка (пробел в окне закроет `afterSeq`). Сообщения мержатся по `id` (для Ф.50), своё сообщение — ещё и по `clientMsgId` (эхо раньше ответа `im_send` не создаёт дубля).
**Подписка:** хранилища используют **прямо** `onWsEvent(` + `onWsResync(` в одном файле (иначе красный `check-ws-resync-registry`); число подписчиков растёт → поднять `MIN_SUBSCRIBERS` (сейчас 14), не опускать.

### Pattern 3: Прочтение (D-05/D-06)
- `IntersectionObserver` на сообщениях ленты, `threshold ≈ 0.6`, `root` = контейнер ленты; «видно» = пересечение удержалось ≥ 300 мс И `document.visibilityState === 'visible'` И `document.hasFocus()`. Одного `visibilityState` мало: при переключении между приложениями вкладка остаётся `visible` (память employee_notification_visibility_nuance) `[CITED: память проекта]`.
- Накопленный `maxVisibleSeq` отправляется `im_mark_read` с дебаунсом ~500 мс, только если больше уже отправленного; отказ — повтор при следующем триггере (монотонный сервер идемпотентен).
- Разделитель «Новые сообщения» фиксируется при открытии по `lastReadSeq` сводки на момент открытия (не живой); при возврате фокуса, если за время ухода пришли новые чужие сообщения (`seq > lastReadSeq`), — переставляется перед первым из них.

### Pattern 4: Отправка и автоповтор (D-11/D-12)
- `sendWithRetry(fn, {delaysMs: CHAT_RETRY_DELAYS_MS})`, где `[1000,2000,4000, 8000×7]` (сумма ≈ 63 с) — окно «порядка 1 минуты» без нового механизма; `sleep` подменить на прерываемый: `online` и открытие WS (`onopen` через `onWsResync`) будят ожидание. Неповторяемые коды (400/403/404) → сразу «Не отправлено». 401 → хук `onUnauthorized`.
- Запись об отправке пишется в `localStorage` (`trackly:chat:pending:<userId>`) **до** сетевого вызова и снимается по успеху. После перезагрузки: `reconcile` по `clientMsgId` против первой же загрузки беседы (`isOwn && clientMsgId` приходит автору): совпало → запись удалить, текст НЕ возвращать (сообщение дошло); нет → текст через `restoreText(sent, current)` в черновик. Если страница истории не дотягивается до `createdAt` записи — вернуть текст в черновик (риск показанного дубля принят, он видим пользователю) `[ASSUMED]`.

### Pattern 5: Якорение прокрутки
При подгрузке вверх запомнить `scrollHeight` до вставки и после `tick()` прибавить разницу к `scrollTop`; на ленте `overflow-anchor: none`, чтобы Chromium не сдвинул дважды. Браузерный `overflow-anchor` Safari не поддерживает (caniuse: iOS Safari 3.2–26.5 — нет; для десктопного Safari данные расходятся) [CITED: caniuse.com/mdn-css_properties_overflow-anchor] — ручное якорение обязательно и для Link на macOS (Фаза 51). Автопрокрутка к низу — только когда пользователь был у низа (допуск ~40 px); иначе растёт счётчик на «↓» (UI-SPEC §7.4).

### Anti-Patterns to Avoid
- **`var(--tr-*)` или `@trackly/kit/components/*` внутри `packages/chat`/`link-design`** — нарушает DS §12.1; гейт [B7] ниже.
- **`{@html}` для текста сообщения** — рендерить только текстовыми узлами (XSS; ссылки/форматирование — Фаза 49).
- **Реэкспорт/файл `Button.svelte` в новом пакете** — [B3] `check-workspace-boundaries` требует ровно один `Button.svelte`; называть `LkButton.svelte`.
- **Файл `*Page.svelte` без `<PageBody`** в `ui/src/features/chat` — красный `check-page-body` [P2]; назвать `ChatScreen.svelte` либо добавить запись в EXEMPT с причиной (предпочтительно явная запись, остров по контракту занимает всю область без отступов).
- **Счёт непрочитанного на клиенте.** Только серверные `unreadCount`.
- **Подписчик WS без `onWsResync`** и **стор без `registerUserScopedReset`** — оба закрыты реестровыми гейтами.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Повторы отправки | свой цикл с таймерами | `sendWithRetry` + длинный `delaysMs` | идемпотентность и `isNetworkFailure` уже проверены гейтом `check-send-retry` |
| Клиентский id | свой UUID | `newClientId()` | формат `^[A-Za-z0-9_-]{1,64}$`, запасные пути |
| Подписка на сокет, backoff, проба живости | свой WebSocket | `connectWs`/`onWsEvent`/`onWsResync` | refcount-singleton, GAP-12-10, CR-03 |
| Возврат текста в поле | своя склейка | `restoreText` (порт из `draftPolicy.ts`) | политика D-12 Ф.43 уже описана и проверена |
| Сброс при смене пользователя | свой слушатель | `registerUserScopedReset` | единый реестр, гейт [A] |
| Склонения | своё | `@trackly/kit/utils/pluralize` | уже есть |
| Дата/время ленты | `toLocaleString` | чистые функции в `@trackly/chat/policies/dates` (порт `chatDates.ts`, локальное время) | предметные форматы §6.2 («вчера», «пн», «03.12.25») и §7.3 («Среда, 3 декабря») отличаются от `chatDates` заявок — переписать, не копировать молча |
| Токены ДС | ручной перенос значений | генератор из прототипа + гейт паритета | значения заморожены APPROVAL |

**Key insight:** в этой фазе нельзя «просто написать» ни одного значения цвета и ни одной строки реестра — всё сверяется с замороженным прототипом и реестровыми гейтами; ручной перенос = красный CI на границе волны.

## Реестровые гейты, которые сработают (вопрос 1)

### Rust (серверные дополнения)
| Гейт / тест | Файл | Что потребуется |
|-------------|------|-----------------|
| Паритет маршрутов Tauri↔HTTP | `tests/http_route_parity.rs` (таблица `Verdict`) | по записи на `im_mark_read`, `im_history`, `im_draft_put`, `im_draft_list`, `link_prefs_get`, `link_prefs_set` с причиной «только браузерный/Link-транспорт»; без записи гейт краснеет (точное сравнение множеств) |
| Позиционный гейт сигнала | `tests/im_changed_gate.rs` (`VERDICTS`, `REPO_MUTATORS`, `OPS_*`) | каждая новая функция с `writer.execute(` — запись вердикта (`mark_read`, `draft_put`, `link_prefs_set` публикуют; чтение — нет); новые мутирующие методы репозитория (`.advance_read_on(`, `.upsert_draft_on(`, `.delete_draft_on(`, prefs) — в `REPO_MUTATORS`; публикация обязана стоять ПОСЛЕ `.await` писателя (маркеры `hub.publish(`/`self.publish_effect(`) |
| Активный вызывающий (CR-01) | `tests/im_caller_active_gate.rs` (`CALLER_FNS`, `TOTAL=13`, `CHECKED=12`) | каждая новая функция сервиса с `caller: &Identity` вызывает `require_active_caller_on(` ПЕРВЫМ действием; обновить инвентарь и счётчики. **Если prefs-сервис вынести в отдельный `link_prefs_service.rs`, гейт его не увидит — решить осознанно**: рекомендация — оставить в `im_service.rs` или добавить файл в гейт |
| Роль-матрица / сотрудник | `tests/role_endpoint_matrix.rs`: `employee_ui_commands()` (отсортирован) + `ui/scripts/fixtures/employee-allowed-commands.json` | все `im_*`/`link_prefs_*`, которые вызывает код, достижимый сотруднику (бейдж в `EmployeeLayout`, страница чата), с рабочим payload; пересоздание фикстуры: `TRACKLY_UPDATE_FIXTURES=1 cargo test -p trackly-app --test app_auth role_endpoint_matrix::employee_allowed_fixture_sound` |
| Подключение тестов | `tests/suites/server.rs`, `gates.rs`, `crates/trackly-infra/tests/suites/infra.rs`; `suite_wiring` | `autotests=false`: каждый новый файл `im_read.rs`, `im_history.rs`, `im_drafts.rs`, `link_prefs.rs` подключить `#[path]`-строкой в алфавитном порядке, иначе тест молча не запускается |
| Фанаут WS | `tests/im_ws_fanout.rs` | кейсы `im_state_changed`: только себе, ✓✓ — собеседнику, чужому — нет; `im_hub.rs::signal_serializes_exact_json` — добавить точный JSON нового варианта |
| Миграция | `crates/trackly-infra/tests/im_migration.rs` | `migration_files_end_with_user_version` + схема V065 |
| bindings / specta | `export_bindings`, `specta_roundtrip` | **не затрагиваются**: DTO IM — обычный serde без specta (D-02 Ф.43); новые DTO так же не регистрировать в `collect_commands!` |
| ACL/capabilities | — | `capabilities` Tauri не меняются (маршруты браузерные); у Link — см. ниже |
| Мост десктопа | `desktop_event_bridge` | IM-сигналы десктоп не получает (системный «Администратор» без `user_id`, 403); новых фильтров не надо, но тест «не доходит до десктопа» уместен |
| `im_disable_paths_gate` | `tests/im_disable_paths_gate.rs` | не затрагивается (пути отключения пользователя не меняются) |
| `entities_changed_gate` | — | не затрагивается (IM не использует `entities_changed`) |

### JS (`pnpm --dir ui lint` — цепочка `&&`, первый красный скрывает остальные)
| Гейт | Что сработает |
|------|---------------|
| `check-workspace-boundaries` | новые пакеты скан-покрыты автоматически (`packages/*/src`); [B1] запрет импорта `ui/`; [B2] `@tauri-apps/*` только из allowlist (чат и link-design Tauri не используют); [B3] один `Button.svelte`; **добавить [B7]**: в `packages/chat`, `packages/link-design` нет `var(--tr-` и `@trackly/kit/components/` (контракт DS §12.1) + мутанты selftest |
| `check-gate-coverage` | новые файлы только увеличивают счёт; baseline `pinned`/move-map не трогать |
| `check-tokens` | Rule 1 (старые имена `--color-*` и т.п.), Rule 2/4 (hex/`rgba` в `<style>` `.svelte`), Rule 3 закрытый мир только для `--tr-*`; **нужен парный гейт для `--lk-*`** (см. «Валидация») |
| `check-contrast`, `check-focus-outline` | читают `_tokens.scss` Trackly; новый пакет вне охвата, но `check-focus-outline` обходит все `.svelte` через `walk()` — `outline: none` без парного `box-shadow` в новых компонентах красный |
| `check-ws-resync-registry` | каждый файл с `onWsEvent(` обязан иметь не меньше `onWsResync(`; `MIN_SUBSCRIBERS` поднять |
| `check-user-scoped-reset` [A] | любой модуль с модульным состоянием И обращением к API вызывает `registerUserScopedReset()` (в `packages/chat/src/stores/*`) |
| `check-employee-routes` | `EXPECTED/ALLOWLIST/IMPORTS` — добавить `['/chat','ChatScreen']`; [R3] точное соответствие, поэтому правится и гейт, и его selftest |
| `check-employee-tabs` | `MIN_TABS=2` → вкладки «Заявки», «Устройства», «Чат»; [T1] порядок href, [T3] бейдж только у «Заявок»/«Чата» |
| `check-employee-api` | замыкание от `EmployeeLayout` включит стор счётчика → все его команды в фикстуре сотрудника |
| `check-sidebar-active` [S2] | каждый маршрут `SIDEBAR_ITEMS` совпадает с `route+'?id=1'` — `'/chat'` пройдёт; **счётчик «PINNED: 14 items + 4 dividers»** в комментарии обновить (его держит `check-groups-section`: пункт `/groups` между разделителями) |
| `check-page-body` | см. анти-паттерны |
| `check-lint-selftest-wiring` | каждый новый `check-*.mjs` обязан иметь `--selftest` и быть в цепочке `lint` (`ui/package.json`) |
| `check-chat-ui`, `check-chat-*` | закрепляют чат заявок, нового чата не касаются; `check-chat-doc-parity` — только в части GWR-04 title (если зеркалить в JS) |
| `pnpm svelte-check` (`--fail-on-warnings`) | отдельная команда, **не входит в `pnpm lint`**; на `css_unused_selector` для `:has(...)` на внутренностях дочерних компонентов — `:global(...)` внутри `:has` (память svelte_global_in_has_dead_rule) |

### Link / корень
- `link-ui/package.json lint` = `check-link-layout` + `check-link-state`: [L1] прямо требует `LinkLogo`, `Tabs «Чат»`, `<aside`, `<main`, заглушку и `StatusLine` в `App.svelte` — переписывать правила **и** их selftest-мутанты (строки ~76-84, ~168); [L3] список прав `capabilities/main.json` не менять; [L2] размеры окна не менять; [S3] `check-link-state`: каждая команда из `link_commands.json` вызывается в `linkApi.ts`.
- Rust `link-app`: `commands_contract` сверяет `COMMAND_NAMES` ↔ `tests/fixtures/link_commands.json` ↔ `main.rs`; `tray.rs` тесты `connected_menu_matches_ui_spec`, `no_autostart_item_in_any_menu`; `link_info` тест `build_link_info` (main.rs:149, 161). Если пункт «О программе» трея добавляется без новой команды (событие) — фикстура команд не меняется.
- `scripts/check-prototype.mjs` + шаг CI «Link prototype gate» (`LINK_PHASE_DIR=.planning/phases/46-link-design-gate`, `ci-fast.yml:49-60`) — см. «Переименование».
- Приватность: `scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` (в pre-commit и CI): ловит занесённые реквизиты; ФИО в тестах — только вымышленные «Иванов И.И.», «Петров П.П.», «Сидорова А.В.», «Кузнецов Д.О.».

## Фронтенд: устройство и решения (вопрос 3)

**Устройство монорепо** [VERIFIED]: `pnpm-workspace.yaml` = `ui`, `link-ui`, `packages/*`; source-пакеты с wildcard-`exports` без алиасов; SCSS-токены — глобально через `import '@trackly/design/global.scss'` в `main.ts`, не через `scss.prependData` (иначе Svelte хэширует `:root`). Для `--lk-*` та же форма: `import '@trackly/link-design/global.scss'` в `ui/src/main.ts` и `link-ui/src/main.ts` — токены выдаются **один раз** в глобальный CSS (в `<style>` компонента селектор `.lk-root[...]` получил бы хэш-класс).

**Изоляция и `assertIsolation()` (D-«Перенесено», DS §12 п.5).** В репозитории нет jsdom/Playwright/vitest [VERIFIED: ui/node_modules, pnpm store]; рантайм-харнесс `_rune-harness.mjs` исполняет `.ts/.svelte.ts` без DOM. Поэтому «тест компонента» = три слоя:
1. **Статический гейт** `check-lk-island.mjs` (с `--selftest`): (а) `--lk-*` объявлены только в селекторах, начинающихся с `.lk-root`; (б) нигде нет `:root`/`html`/`body` с `--lk-*`; (в) `LkRoot.svelte` берёт `data-theme` из `themeStore.resolved`/пропса, а `data-dir` из пропса, но не читает тему окна Link; (г) в острове нет `--tr-*` (парно [B7]); (д) модалки острова не порталятся в `body`.
2. **Поведенческий тест чистой функции** `islandAttrs({trackleTheme, linkTheme, prefs})` через рун-харнесс: (1) смена направления меняет только `data-dir`; (2) смена темы Link не меняет `data-theme` острова; (3) смена темы Trackly меняет его (положительный контроль); это буквальный перенос трёх проверок `assertIsolation()`.
3. **Реальный браузер**: чек-лист в плане UAT (смена направления/темы, снимок вычисленных стилей `getComputedStyle` оболочки до/после). Честно: слои 1–2 не доказывают рендер; проверка живая — как `browser_uat_harness` (временный `#[ignore]`-стенд на `build_router` + `ui/dist`, после `pnpm --dir ui build`).

**Раннер и Node.** CI гоняет **Node 20**, на Mac — 24; новые рун-гейты с ленивым `import()` обязаны проходить под `~/.nvm/versions/node/v20.11.0/bin/node` (паузы настоящие, не один `setImmediate`) [CITED: память ci_node20_vs_local_node24_harness].

**Лента.** Виртуализация **не нужна**: страницы по 50, потолок ~500 сообщений в памяти (при добавлении снизу, пока пользователь у низа, обрезать самые старые и ставить `hasOlder=true`) `[ASSUMED: порог]`. Группировка: смена автора, системная строка, смена дня или пауза > 5 минут (UI-SPEC §7.1, `sameGroup`). Прилипающая подпись дня и «К непрочитанным»/«↓» — по §7.3/7.4.

**Скрытие в десктопе.** `isTauri` из `@trackly/transport/transport.svelte`; `getVisibleItems` дополнить фильтром (`if (isTauri && entry.route==='/chat')` — не показывать), `routes['/chat']` в десктопе → `NotFound`. Сервер дополнительно: у системного «Администратора» нет `user_id` → 403 на `im_*`.

**Сброс при смене пользователя.** Каждый стор регистрирует сброс; `localStorage` ключи `trackly:chat:*:<userId>` стираются в этом же сбросе. Первая загрузка страницы (`prevUserId === undefined`) сброс **не** вызывает — локальные копии переживают перезагрузку (нужно для D-03/D-12). Принято: принудительный 401 (истёк срок сессии) → `authStore` обнуляется → копии стираются (D-03 «при выходе»); потеря незасинхронизированного черновика в этом редком случае — осознанный компромисс.

**CSP.** Серверная CSP `default-src 'self'; script-src 'self' 'sha256-…'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self' wss:` [VERIFIED: http/mod.rs:335]. Для 48 (inline SVG `<symbol>`, шрифты системные, Twemoji — Фаза 49) **изменений CSP не нужно**; `tests/security_headers.rs` остаётся зелёным. Стили `style-src 'unsafe-inline'` нужны для Svelte; inline-скриптов нет.

**WKWebView/WebView2.** Браузерный чат живёт в LAN-браузерах (Edge/Chrome/Firefox); десктоп-webview чат скрыт, так что WKWebView здесь не цель (в отличие от Link-экранов в WebView2 на Windows). Нюансы: `Enter` при `event.isComposing` не отправлять (IME); `textarea` растёт до 40% ленты; `navigator.clipboard` в «О программе» — `catch` без ошибки (WebView2 по http не даёт буфер); `crypto.randomUUID` в небезопасном контексте (http по LAN без TLS) отсутствует — `newClientId()` имеет запасной путь [VERIFIED: sendWithRetry.ts].

## Link: служебные экраны и «О программе» (вопрос 4)

**Что есть** [VERIFIED]: `link-ui/src/components/{ConnectingScreen,SetupScreen,PinMismatchScreen,LoginScreen,OfflineBanner,AccountMenu,ResetEnrollmentModal,AdminPinBlock,StatusLine,LinkLogo}.svelte`, `lib/{linkApi,linkState,linkInfo}.ts`; каркас `App.svelte` с `Tabs`/`ThemeSwitcher` из kit на `--tr-*`; webview без сети (ADR 0002): всё через `invoke` и событие `link-event`.

**План переноса.**
1. Токены: `link-ui/src/main.ts` импортирует `@trackly/link-design/global.scss`; корень приложения — `<LkRoot dir="A" theme={темa окна}>` (по умолчанию А; значок 3). Тема окна Link — как сейчас через `themeStore` kit (`html[data-theme]`), в `LkRoot` передаётся `themeStore.resolved`. Серверное значение направления Link в 48 **не подтягивает** (нужна Rust-команда, поход по HTTP — Фаза 51 вместе с «Настройками»); допустимо по D-09 («или с серверным значением, если оно уже задано») `[ASSUMED: отложено в 51]`.
2. Служебные экраны: поведение и тексты — **дословно** `44-UI-SPEC.md` §6–§7; меняется облик по UI-SPEC §12 (карточка 400px, `--lk-surface`, радиус `--lk-radius-lg`, знак Link 40px, «Сервер:» внизу). Перерисовать на примитивах `Lk*`.
3. Удалить `StatusLine.svelte` и `LinkLogo.svelte` (последний заменяют три значка `logo-1/2/3` из `link-design`; по умолчанию `3`); убрать подвал.
4. Переписать `check-link-layout` [L1] под новый каркас (Тема ≠ «Tabs из kit»; правила для «О программе»: меню учётной записи и трея, нет слов UPD-05: «канал», «стабильный», «тестовый», «beta», «test» — `scripts/check-link-no-channel-words.mjs` уже в CI).
5. «О программе» (UI-SPEC §11.2): модалка 480px; поля «Версия», «WebView2» (только Windows), «Папка программы», «Сервер», «Компьютер»; «Скопировать диагностику» → «Скопировано» на 2 с; атрибуция «Эмодзи: Twemoji, лицензия CC-BY 4.0» (из §11.2; набор в 49). Данные: `link_info` расширить **полем `computer`** (Windows: `COMPUTERNAME`, иначе `HOSTNAME`/пусто; `enroll.rs:47` уже читает `COMPUTERNAME`) — аддитивно, `link_commands.json` не меняется; `server` берётся из `LinkState.server` в webview. Строка диагностики — многострочный текст «Подпись: значение» без путей профиля пользователей за пределами папки программы.
6. Открытие: пункт «О программе» в меню учётной записи (`AccountMenu`, §6.1 п.4) и в трее (`menu_model`: добавить `MenuItemModel::About`, `ID_ABOUT`, `TrayHandlers.on_about`); обработчик показывает окно и эмитит Tauri-событие `link-open-about`, которое слушает `App.svelte` (по образцу `link-event`). «Настройки» в трее/меню — Фаза 51 (в 48 пункта нет; тесты меню правятся: порядок `Открыть · — · статус · — · О программе · — · [Выйти · —] · Закрыть`).
7. Версия/релиз: `crates/link-app/Cargo.toml` и `tauri.conf.json` держат литерал `0.1.0` (D-10, `version.workspace` запрещён); теги `link-v*.*.*` запускают `release-link.yml`; пилотные сборки 0.0.4/0.0.5 — отдельная история. **В 48 версию не менять**; поднять патч при выпуске (решение пользователя, не блокирует планирование) `[ASSUMED]`.

## Переименование «Создатель» → «Автор» (вопрос 5)

**Охват** [VERIFIED: grep]: `46-UI-SPEC.md` 15 вхождений (§6.4.2, §7.5, §13, §14.2, §15 и др.), `prototype/index.html` 13, `prototype/rubezh-1.html` 1 (строка системного текста в мок-данных Рубежа 1), `prototype/README.md` 1, `scripts/check-prototype.mjs` 1 (`'Назначить Создателя'` в `KEY_STRINGS_INDEX`, V-05 только `--final`).

**Как устроена заморозка.** `checkApproval` (V-14): в разделе «Рубеж 2» нужны строки `sha256 index.html: <64hex>` и `sha256 rubezh-1.html: <64hex>` (**первое** совпадение в разделе), цитата со словом «утверждаю», строка `Коммит прототипа: <hash>`; затем sha256 файла на диске обязан совпасть с записанным, а содержимое файла **в указанном коммите** — тоже (в shallow-клоне CI коммит недоступен → только предупреждение).

**Порядок без поломки гейта (два коммита):**
1. Правка `prototype/index.html` (все 13 → «Автор»/«Автора»/«Авторе»; «Назначить Создателя» → «Назначить Автора»; фраза «Роль Создателя перейдёт участнику» → «Роль Автора…»; «нет Создателя» → «нет Автора»), правка `KEY_STRINGS_INDEX` в `check-prototype.mjs`, правки `46-UI-SPEC.md`, `README.md`. **`rubezh-1.html` не трогать** — это артефакт Рубежа 1 (выбор направлений), его sha256 остаётся прежним, а слово в мок-данных не влияет на утверждённое. Коммит **H1**.
2. Второй коммит: в `46-APPROVAL.md` в разделе «Рубеж 2» заменить `sha256 index.html:` на новый хэш и `Коммит прототипа:` на `H1`; прежний хэш сохранить строкой, **не** начинающейся с `sha256 index.html:` (например «прежний sha256 index.html (до поправки): …»), иначе первое совпадение возьмёт старый; добавить подраздел «Поправка 1 (дата)» с основанием (**не** блоком «Цитата пользователя» — тот ищется первым): решение пользователя 2026-12-05 (обсуждение Фазы 47): роль называется «Автор»; пункт «Сделать Автором» в панели участников — отступление от прототипа, одобрено, описано в UI-SPEC §6.4.2 и в прототипе **не рисуется**. Обновить строку sha256 в шапке `46-LINK-DESIGN-SYSTEM.md` (ссылка, не проверяется гейтом).
3. Прогнать: `node scripts/check-prototype.mjs --selftest`, `--final --dir=<proto>`, `--contrast --final`, `--approval <APPROVAL>`, `--ds-coverage <DS.md> --dir=<proto>`, `--privacy --dir=<proto>`, `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256`. Selftest строит мутанты из реальных файлов — после правки он обязан остаться зелёным (якоря единичны).
4. Тексты UI-SPEC после правки обязаны совпасть с серверными системными строками: «Комната «X» создана · Автор: N», «Новый Автор: N», «Роль Автора передана: N» (ручная передача); «Администратор назначил Автора комнаты: N» остаётся за Фазой 52. Подпись бейджа — «Автор»; в §13 «Вернуть его сможет Автор»; «Роль Автора перейдёт участнику: N».
5. Каталог фазы `46-link-design-gate` при архивации вехи переедет — обновить `LINK_PHASE_DIR` в `ci-fast.yml` в том же коммите (комментарий в workflow).

## Common Pitfalls

### Pitfall 1: Миграция без `PRAGMA user_version` последней строкой
**What goes wrong:** 10 красных тестов в `ci-full`, точечные прогоны слепы. **How to avoid:** последняя строка V065 — `PRAGMA user_version = 65;`; тест `migration_files_end_with_user_version`. **Warning:** `test_db` ожидает `max_known_version()`.

### Pitfall 2: Новый тест-файл «не запускается»
**What goes wrong:** `autotests = false` — файл вне агрегаторов не компилируется и не гоняется. **How to avoid:** `#[path]` в `suites/server.rs|gates.rs|infra.rs`; `suite_wiring` проверяет. Команды плана вида `--test im_draft` не работают: только `--test app_server im_draft`.

### Pitfall 3: Забытый маршрут маскируется под успех
`spa_fallback` теперь отвечает 404 JSON для `/api/*` (F17), но `apiCall` на `text/html` вне `HTML_COMMANDS` всё равно бросает `NOT_FOUND`. Маршрут, объявленный и не смердженный в `build_router`, ловит `http_route_parity` (проба по живому роутеру). **How to avoid:** добавлять в `http/im.rs::router()` и в таблицу вердиктов в одном коммите.

### Pitfall 4: Гейты, закрепляющие старый облик Link
`check-link-layout` [L1] краснеет сразу при удалении `StatusLine`/`LinkLogo`. Править гейт и мутанты selftest в том же плане, что и `App.svelte`.

### Pitfall 5: Рантайм-ошибки рун не видны компиляторным гейтам
`svelte-check`/eslint/`vite build` не видят `effect_update_depth_exceeded` (эффект читает и пишет один `$state`). **How to avoid:** запись в `$state` из `$effect` — через `untrack`; сторы чата покрыть рун-гейтами (поведение), компонентный рендер — живой проверкой в браузере.

### Pitfall 6: `:global` внутри `:has`
Селектор на внутренность дочернего компонента внутри `:has()` Svelte вырезает; правило мертво, `svelte-check` даёт лишь warning. Писать `:has(:global(...))` и проверять, что `svelte-check | grep css_unused_selector` по новым файлам пуст.

### Pitfall 7: Эхо собственного сигнала затирает ввод
Место-автор получает `im_state_changed scope:draft` на собственную запись. Правило: для **открытой** беседы серверная версия в редактор не попадает вовсе (D-02); для неоткрытых — в карту превью. Стор не должен переписывать `textarea` на сигнал.

### Pitfall 8: Ложные «прочитано»
Без `hasFocus()` сообщения «читаются» в неактивном окне; без `threshold` — при первом касании пикселя. Тестируются чистой политикой `readDecision(visibleRatio, dwellMs, visible, focused)`.

### Pitfall 9: Автор исключён/собеседник отключён
Для вышедшего `unreadCount = 0`, `read_only=true`; редактор заменяется полосой §7.12; `im_mark_read` для него — no-op; `im_draft_put` — 403/404; в `im_draft_list` его беседы нет. Для `peer_disabled` пишет никто, но читать можно.

### Pitfall 10: Параллельный `cargo test`
Один `cargo test` за раз; сплошной прогон 4,5–6 ч (память cargo_full_suite_warm_vs_cold) → в планах только скоупленные цели, сплошной — один раз на границе волны в фоне, вывод сырым в файл вне репо; перед этим при линковке exit 69 — `DEVELOPER_DIR=/Library/Developer/CommandLineTools` (память xcode_license).

### Pitfall 11: Исполнители закрывают human-verify без запуска
`auto_advance` авто-одобряет чекпоинты; живую проверку собирать в **один финальный план** и отдавать пользователю; одобрение «через пересказ» исполнитель не принимает (память auto_advance_auto_approves_human_verify).

## Code Examples

### Серверный счётчик непрочитанного (набросок)
```sql
-- окно: seq >= visible_from_seq [AND seq <= left_seq]; для вышедшего вызывающий возвращает 0 без запроса
SELECT COUNT(*) FROM im_messages
WHERE conversation_id = ?1 AND seq >= ?2 AND (?3 IS NULL OR seq <= ?3)
  AND seq > ?4            -- last_read_seq
  AND kind = 'text' AND author_user_id IS NOT ?5;
```

### Монотонный курсор
```sql
UPDATE im_members
SET last_read_seq = MAX(last_read_seq, MIN(?3, (SELECT last_seq FROM im_conversations WHERE id = ?1))),
    last_read_at_utc = CASE WHEN ?3 > last_read_seq THEN ?4 ELSE last_read_at_utc END
WHERE conversation_id = ?1 AND user_id = ?2 AND left_at_utc IS NULL;
```

### Клиент: приведение WS-кадра IM (union `WsEvent` не расширяем)
```ts
// packages/chat/src/stores/conversations.svelte.ts — прямые onWsEvent + onWsResync (гейт реестра)
import { onWsEvent, onWsResync } from '@trackly/transport/ws';
type ImFrame =
  | { type: 'im_changed'; conversationId: number; rev: number }
  | { type: 'im_state_changed'; conversationId: number | null; scope: 'draft' | 'read' | 'prefs' };
export function startChatRealtime(onFrame: (f: ImFrame) => void, onResync: () => void) {
  const off = onWsEvent((e) => {
    const t = (e as { type: string }).type;
    if (t === 'im_changed' || t === 'im_state_changed') onFrame(e as unknown as ImFrame);
  });
  const offR = onWsResync(onResync);
  return () => { off(); offR(); };
}
```

### Чистая функция атрибутов острова (перенос `assertIsolation`)
```ts
// packages/link-design/src/islandAttrs.ts
export type Dir = 'A' | 'B' | 'V';
export function islandAttrs(i: { trackly: 'light'|'dark'; linkWindow: 'light'|'dark'; dir: Dir }) {
  return { 'data-theme': i.trackly, 'data-dir': i.dir }; // linkWindow сознательно не используется (DS §12.3)
}
```

## State of the Art

| Старое | Текущее | Влияние |
|--------|---------|---------|
| Link на токенах Trackly (D-12/D-13 Ф.42) | своя ДС `--lk-*`, три направления (D-04.. Ф.46) | `link-ui` переводится на `@trackly/link-design` |
| «Создатель» | «Автор» (решение 2026-12-05) | тексты UI/спеки; в БД `role='creator'` остаётся |
| ADR 0003 §7: «сигнал с `rev <= cursor` игнорируется» | сигнал диалога несёт `rev=last_seq`, догрузка всегда | GWR-01: переписать ADR до клиента |
| DS §6: оформление «локально, на пользователя» | **серверная** настройка (D-08/D-10 Ф.48) | D-08 приоритетнее; поправить DS §6 при случае |

**Deprecated/outdated:** память `spa_fallback_masks_missing_api_routes` устарела в части 200+html: с Фазы 41.7 (F17) `/api/*` без маршрута → 404 JSON; клиентская защита в `client.ts` остаётся.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Системные строки не входят в `unreadCount`; считаются только `kind='text'` от других | Что сервер добавит 2.2 | Бейджи расходятся с ожиданием пользователя; правится одним предикатом |
| A2 | `im_send` не двигает курсор автора; читает клиент по видимости | 2.2 | Лишний бейдж после своей отправки, пока сообщение не «увидено» (на практике видно сразу) |
| A3 | Один сигнал `im_state_changed` со `scope` вместо трёх | 2.6 | Переделка union/гейтов при пересмотре |
| A4 | `format` у черновика и `last_read_at_utc` заводятся в V065 «впрок» | 2.1 | Лишние колонки; их отсутствие потребует ALTER в Ф.49/50 (дёшево, но лучше сейчас) |
| A5 | Поле `conversationIds` в `im_sync` | 2.7 | Без него клиент шлёт курсоры всех бесед (работает, хрупко) |
| A6 | Направление Link в 48 не подтягивается из сервера (только умолчания), чтение из Rust — Фаза 51 | Link | Если пользователь ждёт цвет Link по серверному значению уже в 48 — +1 Rust-команда и план |
| A7 | Версия Link в 48 не меняется | Link п.7 | Пилотные ПК не получат обновление без отдельного выпуска |
| A8 | Потолок ленты ~500 сообщений в памяти | Фронтенд | Иной порог; логика отсечения общая |
| A9 | Поиск в сайдбаре: по названию комнаты и имени собеседника диалога; **участники комнат не ищутся** (нет данных в `im_list`) | Open Questions | Отступление от UI-SPEC §6.2.2 «по названию и участникам»; обходится полем `memberNames` в `im_list` |
| A10 | Пункт «Чат» стоит в сайдбаре Trackly после «Заявок» (коммуникации), у сотрудника — третья вкладка | Фронтенд | Иное место = правка `sidebar-config` и гейтов позиции |
| A11 | Порог видимости 0,6 площади сообщения + 300 мс; дебаунс отметки 500 мс | Pattern 3 | Подгонка по живой проверке |
| A12 | Возврат неотправленного: если страница истории не дотягивается до времени записи, текст возвращается в черновик (возможен видимый дубль) | Pattern 4 | Редкий дубль вместо потери текста |

## Open Questions (RESOLVED)

1. **Управление комнатой** — RESOLVED 2026-12-08, решение пользователя: входит в Фазу 48 последними планами (D-14 в CONTEXT).
2. **Поиск по участникам комнат (A9)** — RESOLVED: UI-SPEC §6.2.2 заморожен и требует «по названию и участникам»; делаем по спеке, `memberNames` в `im_list`. Допущение A9 отменено.
3. **Серверное направление в Link (A6)** — RESOLVED: D-09 требует «или серверное значение, если оно уже задано»; после входа Link читает `link_prefs_get`, до входа/при ошибке — умолчания. Допущение A6 отменено.
4. **Версия Link** — RESOLVED: в фазе не меняется.
5. **`im_mark_read` вышедшего** — RESOLVED: no-op с возвратом сводки.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust toolchain / cargo | серверные планы, link-app | ✓ (`rust-toolchain.toml`, 1.88 в CI) | — | — |
| Node (локально) | гейты `ui/scripts`, сборка | ✓ | 24 (локально), CI 20 | `~/.nvm/versions/node/v20.11.0/bin/node` для проверки под CI |
| pnpm | сборка/линт | ✓ | 10.17.1 (`packageManager`) | — |
| Браузер для живой проверки (Chromium/Edge) | UAT чата по LAN | ✓ на dev-Mac (стенд `build_router` + `ui/dist`) | — | Windows-ПК пользователя для Link и WebView2 |
| AD / Windows-принтеры | не требуются в 48 | — | — | — |
| Windows с Link | UAT служебных экранов и «О программе» | пользователь (отдельная машина) | — | экраны проверяются в `pnpm --dir link-ui dev` на Mac; WebView2-строка и трей — только Windows (`UNVERIFIED` до проверки) |

**Missing with no fallback:** живая проверка трея и WebView2 без Windows-ПК — планировать как отложенный пункт UAT (так уже сделано с 44/45.1).

## Validation Architecture

> `workflow.nyquist_validation` = true [VERIFIED: .planning/config.json].

### Test Framework
| Property | Value |
|----------|-------|
| Rust | `cargo test`, агрегаторы `app_server`, `app_gates`, `app_auth`, `infra_tests`; `link-app` — обычные `tests/*.rs` |
| JS | нет vitest/jsdom; поведенческие гейты `ui/scripts/check-*.mjs` на `_rune-harness.mjs` (+ `--selftest` мутанты) |
| Config | `ui/package.json` `lint` (цепочка `&&`), `link-ui/package.json` `lint`, `.github/workflows/ci-fast.yml` |
| Quick run | `cargo test -p trackly-app --test app_server im_` ; `node ui/scripts/check-<имя>.mjs` |
| Full suite | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --no-fail-fast -- --test-threads=1` (раз на границе волны, в фоне); `pnpm --dir ui lint && pnpm --dir ui svelte-check && pnpm --dir link-ui lint && pnpm --dir link-ui svelte-check && pnpm --dir ui build && pnpm --dir link-ui build` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| CHT-07 | `unreadCount`, `authorFullName`, `peerLastReadSeq` в `im_list`/`im_sync` | integration | `cargo test -p trackly-app --test app_server im_unread` | ❌ Wave 0 (`tests/im_unread.rs`) |
| CHT-07 | превью/время/«Черновик:» (чистые функции) | JS behaviour | `node ui/scripts/check-chat-preview.mjs --selftest && node ui/scripts/check-chat-preview.mjs` | ❌ Wave 0 |
| CHT-07 | поиск беседы/людей, диалог «Написать», фильтр существующих диалогов | JS behaviour | `node ui/scripts/check-chat-search.mjs` | ❌ Wave 0 |
| CHT-08 | `im_history` before/after/around, окно видимости, вышедший | integration | `cargo test -p trackly-app --test app_server im_history` и `cargo test -p trackly-infra --test infra_tests im_history` | ❌ Wave 0 |
| CHT-08 | группировка (5 мин, автор, система, день), разделители, дельта при `hasNewer` | JS behaviour | `node ui/scripts/check-chat-feed.mjs` | ❌ Wave 0 |
| CHT-08 | `im_mark_read` монотонность, no-op для вышедшего, сигнал | integration | `cargo test -p trackly-app --test app_server im_read` | ❌ Wave 0 |
| D-05/D-06 | решение «прочитано» (видимость × фокус × задержка), позиция разделителя | JS behaviour | `node ui/scripts/check-chat-read-policy.mjs` | ❌ Wave 0 |
| CHT-09 | отправка: окно ~63 с, replay, неповторяемые коды, сверка по `clientMsgId` | JS behaviour (+ существующий `check-send-retry`) | `node ui/scripts/check-chat-send.mjs && node ui/scripts/check-send-retry.mjs` | ❌ / ✅ |
| D-12 | возврат неотправленного в черновик после «перезагрузки» без дубля | JS behaviour | `node ui/scripts/check-chat-pending.mjs` | ❌ Wave 0 |
| CHT-10 | `im_draft_put/list`, стирание при `im_send`, права, сигнал | integration | `cargo test -p trackly-app --test app_server im_drafts` | ❌ Wave 0 |
| CHT-10 | локальная копия → сервер при реконнекте, очистка при смене пользователя | JS behaviour | `node ui/scripts/check-chat-drafts.mjs` | ❌ Wave 0 |
| D-08/D-10 | `link_prefs_get/set`: умолчания, белый список, только своя строка | integration | `cargo test -p trackly-app --test app_server link_prefs` | ❌ Wave 0 |
| CHT-11 | маршруты `/chat` в обоих наборах, скрытие в Tauri, вкладка сотрудника | structural | `node ui/scripts/check-employee-routes.mjs && node ui/scripts/check-employee-tabs.mjs && node ui/scripts/check-sidebar-active.mjs && node ui/scripts/check-chat-section.mjs` | ✅ (правка) / ❌ |
| CHT-11 | команды сотрудника ↔ фикстура | integration | `cargo test -p trackly-app --test app_auth role_endpoint_matrix::employee_allowed_fixture_sound` и `node ui/scripts/check-employee-api.mjs` | ✅ (правка) |
| Изоляция | токены только на `.lk-root`, нет `--tr-*` в острове; `islandAttrs` | structural + behaviour | `node ui/scripts/check-lk-island.mjs --selftest && node ui/scripts/check-lk-island.mjs` | ❌ Wave 0 |
| ДС Link | паритет `tokens.scss` ↔ прототип (имена и значения, 3×2) | structural | `node ui/scripts/check-lk-tokens.mjs --dir=.planning/phases/46-link-design-gate/prototype` | ❌ Wave 0 |
| Реестры | сигнал, роутинг, активность вызывающего | gates | `cargo test -p trackly-app --test app_gates im_` ; `… --test app_gates http_route_parity` ; `… suite_wiring` | ✅ (правка) |
| Миграция | V065 схема и `user_version` | infra | `cargo test -p trackly-infra --test infra_tests im_migration` | ✅ (правка) |
| WS | `im_state_changed` адресаты | integration | `cargo test -p trackly-app --test app_server im_ws_fanout` | ✅ (правка) |
| GWR-01 | ADR 0003 §7 описывает догрузку независимо от `rev` | doc review | `grep -n "независимо от" docs/adr/0003-chat-model-fts-delivery.md` | ❌ Wave 0 |
| LNK-13 | `link_info.computer`, трей «О программе», нет `StatusLine` | Rust + structural | `cargo test -p link-app` и `pnpm --dir link-ui lint` | ✅ (правка) |
| LNK-13 (облик) | служебные экраны и «О программе» на `--lk-*` | structural + manual | `node link-ui/scripts/check-link-layout.mjs` (+ UAT на Windows) | ✅ (правка) |
| Переименование | прототип/APPROVAL/спека | structural | `node scripts/check-prototype.mjs --selftest && node scripts/check-prototype.mjs --final --dir=.planning/phases/46-link-design-gate/prototype && node scripts/check-prototype.mjs --approval .planning/phases/46-link-design-gate/46-APPROVAL.md` | ✅ (правка) |
| Приватность | нет реквизитов/ФИО в новых файлах | gate | `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ |

### Sampling Rate
- **Per task commit:** точечный `node …check-*.mjs` для затронутого гейта и один скоупленный `cargo test … <фильтр>` (не параллельно).
- **Per wave merge:** `pnpm --dir ui lint && pnpm --dir ui svelte-check && pnpm --dir link-ui lint && pnpm --dir link-ui svelte-check`; `cargo test -p trackly-app --test app_gates`; для рун-гейтов — прогон под Node 20 (`PATH=~/.nvm/versions/node/v20.11.0/bin:$PATH`).
- **Phase gate:** сплошной `ci-full` (fmt + clippy + `cargo test --workspace -- --test-threads=1`) один раз, в фоне, вывод в файл вне репо; затем `/gsd-verify-work`.

### Wave 0 Gaps
- [ ] `crates/trackly-app/tests/{im_unread,im_history,im_read,im_drafts,link_prefs}.rs` + подключение в `suites/server.rs` (и `crates/trackly-infra/tests/im_history.rs` в `suites/infra.rs`)
- [ ] `ui/scripts/check-chat-{preview,search,feed,read-policy,send,pending,drafts,section}.mjs`, `check-lk-island.mjs`, `check-lk-tokens.mjs` (каждый с `--selftest`, подключены в `ui/package.json lint`; `check-lint-selftest-wiring` это проверит)
- [ ] фикстура `ui/scripts/fixtures/chat-*/cases.json` (вымышленные ФИО) для политик группировки/превью/дат
- [ ] Расширение `_rune-harness` стабами для `@trackly/chat` (если нужны новые) — проверить, что `inRoots` покрывает `packages/chat/src`
- [ ] Генератор токенов `scripts/gen-lk-tokens.mjs` (одноразовый, коммитится) + golden `tokens.scss`

Ручное (нельзя автоматизировать, фиксировать как `UNVERIFIED` до живой проверки): рендер и раскладка острова в Edge/Chrome по LAN; прокрутка/якорение; смена направления/темы; трей и WebView2 на Windows; горячие клавиши.

## Security Domain

> `security_enforcement` включён (ключ в конфиге отсутствует = включено), `security_asvs_level: 1`, `security_block_on: high` [VERIFIED: config.json].

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | косвенно | сессия cookie, `session_epoch` (V064, закрывает GWR-02); новых путей входа нет |
| V3 Session Management | да | все новые маршруты за `session_identity` + `require_active_caller_on` (гейт `im_caller_active_gate`) |
| V4 Access Control | да | черновики/прочтение/история — по членству и окну видимости (404, не 403, для чужой беседы — не раскрывать существование); `link_prefs_*` — `user_id` только из сессии |
| V5 Input Validation | да | белые списки (`direction`, `icon`), границы `limit`/`upToSeq`/`beforeSeq`, длина черновика, исключительность указателей истории, `clientMsgId`; название комнаты без невидимых символов (GWR-04) |
| V6 Cryptography | нет | не вводится; пароли/сессии прежние |
| V7/V8 Data Protection | да | серверные черновики приватны (только владельцу, не в сигналах); локальные копии `localStorage` по пользователю и стираются при выходе |
| V13/V14 API / Config | да | CSP не ослабляется; `Content-Type: application/json` на POST; лимит тела по общим настройкам |

### Known Threat Patterns for this stack

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| XSS через текст сообщения | Tampering | рендер только текстовыми узлами Svelte, **без `{@html}`**; сервер уже валидирует документ (Ф.47, RTE-09); в 48 автоссылки не создаются |
| IDOR: чужая беседа в `im_history`/`im_draft_put`/`im_mark_read` | Information disclosure | членство проверяется в SQL до чтения; нечлен → `NotFound` |
| Утечка содержимого вышедшему (после `left_seq`) в новой истории | Information disclosure | `left_view` с окном и снимками ревизий; мутационные тесты (Gate D) |
| Отключённый пользователь с живой вкладкой читает чат | Elevation of privilege | `refresh_session_role` + `session_epoch` + `require_active_caller_on` — не обходить в новых маршрутах |
| Чужая настройка/черновик через подмену `user_id` в теле | Spoofing | идентичность только из сессии; поля `userId` в запросах нет |
| Шторм сигналов/отметок (DoS) | Denial of service | дебаунс 500 мс; монотонный курсор (повтор идемпотентен); клэмп `limit`; канал 256 → `resync_required` |
| Чужие данные после смены пользователя в той же вкладке | Information disclosure | `registerUserScopedReset` для всех сторов + стирание `localStorage` по пользователю |
| Остатки на общем ПК | Information disclosure | при выходе стираются локальные копии (D-03); `localStorage` читаем XSS-ом, потому XSS-защита выше обязательна |
| Раскрытие факта прочтения | Information disclosure | `peerLastReadSeq` только участнику диалога; в комнатах поимённых отметок в 48 нет (MOP-05 — Фаза 50) |

## Предлагаемое разбиение на планы (вопрос: parallelization=false, последовательно)

Нумерация условная; сквозной порядок = порядок исполнения (память: номер плана ≠ волна; **не писать комментарии в строку `depends_on`**).

**Серверная часть (Rust)**
1. **48-01** ADR 0003 §7/§11 (GWR-01) + описание новых маршрутов/сигнала; серверная правка GWR-03/GWR-04 (ветка `text`, название комнаты).
2. **48-02** V065 + репозиторий (`im_drafts`, `link_user_prefs`, `last_read_at_utc`) + тест миграции.
3. **48-03** Прочтение: `im_mark_read`, `unreadCount`, `peerLastReadSeq`, `authorFullName`, `conversationIds` в sync; сигнал `im_state_changed`; WS-фанаут; все реестры (вердикты, `CALLER_FNS`, `http_route_parity`).
4. **48-04** `im_history` (обычное окно + `left_view`) и мутационные тесты окна.
5. **48-05** Черновики: `im_draft_put/list`, стирание при `im_send`, сигнал.
6. **48-06** `link_prefs_get/set` + фикстура/матрица сотрудника.

**Спека и дизайн-пакет**
7. **48-07** Переименование «Создатель» → «Автор»: UI-SPEC, прототип, `check-prototype`, APPROVAL (два коммита).
8. **48-08** `packages/link-design`: генератор токенов, `tokens.scss`, `LkRoot`, `islandAttrs`, гейты `check-lk-tokens`/`check-lk-island`, [B7].
9. **48-09** Примитивы `Lk*` (кнопка, поле, модалка внутри острова, тост, аватар, значки/иконки) по ДС §10.

**Пакет чата**
10. **48-10** `@trackly/chat` ядро: типы, `ChatHost`, политики (даты/группировка/превью/решение о прочтении/слияние черновика), рун-гейты.
11. **48-11** Сторы: беседы + realtime (`im_changed`/`im_state_changed`, ресинк), сообщения и история, сброс при смене пользователя.
12. **48-12** Прочтение (IO + фокус) и счётчики; разделитель «Новые сообщения»; суммарный счётчик.
13. **48-13** Черновики (дебаунс, локальная копия, реконнект) и неотправленные (окно ~1 мин, D-12 + сверка).
14. **48-14** Компоненты: сайдбар (строка, поиск, пустые состояния) и диалог «Написать».
15. **48-15** Компоненты: лента (группы, дни, разделители, «↑/↓», якорение), редактор-поле, состояния отправки, полосы «только чтение».
16. **48-16** Интеграция в `ui/`: `ChatScreen`, маршрут, пункт сайдбара, вкладка сотрудника, бейдж, скрытие в десктопе, правки гейтов (`employee-*`, `page-body`, `ws-resync-registry`), реестр команд сотрудника.
17. **48-17** *(зависит от решения по Open Question 1)* меню ⋯ беседы и панель «Участники» («Сделать Автором»).

**Link**
18. **48-18** `link-ui` на `--lk-*`: каркас, служебные экраны, значки, удаление `StatusLine`/`LinkLogo`, переписанный `check-link-layout`.
19. **48-19** `link-app`: `link_info.computer`, пункт трея «О программе» + событие; тесты.
20. **48-20** «О программе» (модалка, диагностика) и пункт меню учётной записи.

**Закрытие**
21. **48-21** Сквозная живая проверка в LAN-браузере (пользователю) и в Link; чек-лист вида «компонент UI + условие, при котором дефект воспроизводим»; границы волны — сплошной прогон один раз.

## Sources

### Primary (HIGH confidence)
- Код репозитория (чтение): `crates/trackly-app/src/http/{im.rs,ws.rs,mod.rs}`, `dto/im.rs`, `services/{im_service.rs,im_hub.rs}`, `trackly-infra/src/repos/{im_sqlite.rs,im_ops.rs}`, `trackly-core/src/domain/im.rs`, `migrations/V058,V063,V064`, `crates/trackly-app/tests/{http_route_parity,im_changed_gate,im_caller_active_gate,role_endpoint_matrix}.rs`, `tests/suites/*`
- `packages/{transport,kit,design,attachments}`, `ui/scripts/*` (гейты), `link-ui/**`, `crates/link-app/**`, `scripts/check-prototype.mjs`, `.github/workflows/ci-fast.yml`
- `docs/adr/0001`, `0003`; `packages/README.md`
- `.planning/phases/46-link-design-gate/{46-UI-SPEC,46-LINK-DESIGN-SYSTEM,46-APPROVAL}.md`; `47-REVIEW-GAPS.md`, `47-VERIFICATION.md`; `43-CONTEXT.md`; `48-CONTEXT.md`

### Secondary (MEDIUM confidence)
- caniuse.com/mdn-css_properties_overflow-anchor — `overflow-anchor` не поддержан в iOS Safari 3.2–26.5; по десктопному Safari источники расходятся (поэтому ручное якорение); MDN: якорение включено по умолчанию там, где поддержано
- Память проекта (подтверждена чтением кода там, где это возможно): ci_node20_vs_local_node24_harness, compile_gates_miss_svelte_runtime, svelte_global_in_has_dead_rule, browser_uat_harness, employee_notification_visibility_nuance, cargo_full_suite_warm_vs_cold, auto_advance_auto_approves_human_verify

### Tertiary (LOW confidence)
- Нет: все допущения вынесены в Assumptions Log.

## Metadata

**Confidence breakdown:**
- Standard stack / инвентарь `im_*`: HIGH — снято с исходников
- Реестровые гейты: HIGH — перечислены по чтению тестов и скриптов; точный состав правок уточнится при компиляции
- Серверные дополнения: MEDIUM — дизайн предложен, подтверждение исполнением
- Архитектура фронтенда и поведение браузеров: MEDIUM — паттерны проверены в проекте, браузерные нюансы нужно подтвердить живьём
- Link/трей/WebView2: MEDIUM — Windows-часть непроверяема на dev-Mac

**Research date:** 2026-12-08
**Valid until:** 2026-12-22 (быстро меняется: Фаза 48 планируется сразу; при появлении правок в 47-долге пересверить `im_service.rs`)
