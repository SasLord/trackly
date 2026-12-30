# Phase 57: Вкладка «Заявки» в Link: подача, просмотр, переписка - Research

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Внешний вид
- **D-01:** У Link **свои экраны заявок в дизайне Link** (компоненты `link-design`, токены `--lk-*`,
  вид как у чата). Общая с Trackly - только логика: вызовы API, сторы, правила, подписи, тексты
  уведомлений. Перекраска экранов Trackly через токены отвергнута. Пользователь выбрал это, зная, что
  работы больше здесь и в Фазе 58 и что правку экрана придётся делать в двух местах.
- **D-02:** Экраны заявок в Trackly **остаются в `ui/` и выглядят как раньше**; меняются только
  импорты вынесенной логики и поиск (D-12).
- **D-03:** **Сначала макет, потом код.** Кликабельный макет (список, карточка с обеими вкладками,
  форма, раздел «Уведомления») утверждает пользователь; до его ответа код экранов не пишется.
  Утверждение даёт только сам пользователь, автоматически оно не проставляется. Образец будет
  действовать и для Фазы 58.
- **D-04:** По щелчку на заявку открывается **та вкладка, что была открыта последней**, как в
  Trackly. Переход из уведомления или поиска задаёт вкладку сам (D-13, D-22).
- **D-05:** «Создать» открывает **окно поверх экрана** с теми же полями, проверками и правилами, что
  в Trackly (в том числе присоединение к уже открытой заявке на ремонт). После отправки новая заявка
  сразу открывается.

#### Список
- **D-06:** Строка: сверху **тип и предмет** (устройство, принтер или начало описания), ниже
  **последнее сообщение или событие** с автором, номер и статус, время последнего и счётчик
  непрочитанного. Сервер должен отдавать последнее в списке заявок.
- **D-07:** Порядок - **по последней активности**: сообщение или событие поднимает заявку наверх,
  как беседу. Только в Link; порядок списка в Trackly не меняется.
- **D-08:** Фильтр - переключатель **«Активные / Закрытые / Все»**, при входе «Активные». Активные:
  `open`, `in_progress`, `in_repair`; закрытые: `completed`, `rejected`, `cancelled`.
- **D-09:** Сотрудник видит свои заявки и те, где он участник; Менеджер и Администратор - все, кроме
  `ad_register` (D-26). Доступны все заявки, а не первые 100, как сейчас в Trackly.

#### Поиск
- **D-10:** Поиск раздела **«Заявки» - только по заявкам**: номер, описание, устройство или принтер,
  автор и прочая информация заявки, **а также сообщения её чата**.
- **D-11:** Поиск раздела **«Чат» - только по сообщениям бесед, людям и комнатам**. Секции «Заявки»
  в нём нет. Это **отменяет D-16 Фазы 56** и обещание включить секцию в Link.
- **D-12:** То же **в Trackly**: в разделе «Заявки» появляется поиск (D-10), из «Чата» браузерной
  версии секция «Заявки» уходит. Серверный поиск по сообщениям заявок из Фазы 56 переезжает в новый
  поиск, возможность не теряется. Раздел «Заявки» общий, поэтому поиск будет и в десктопном Trackly.
- **D-13:** Щелчок по найденному сообщению открывает чат заявки на этом сообщении; по найденной
  заявке - её карточку. Ищется только по заявкам, к которым у пользователя есть доступ.

#### Уведомления и счётчики
- **D-14:** Поводы в Link: сообщения, упоминания и ответы мне, реакции на моё (Ф.56 D-10), **новая
  заявка** (Менеджерам и Администраторам), **смена статуса** (автору и участникам; итог - вместе с
  комментарием специалиста), **прочие события** (файл, перемещение, новый участник и т.п.). О своих
  действиях не уведомляем. Работает и при окне Link в трее.
- **D-15:** **Число на значке в трее общее**: беседы плюс заявки с непрочитанным. На вкладках «Чат» и
  «Заявки» счётчики отдельные. Заглушённые учитываются по правилу чата.
- **D-16:** **Заглушение заявки гасит всё**: сообщения, любую смену статуса, итог, прочие события.
  Пробивают его только упоминание и ответ мне. Заглушение одно и то же в Link и в Trackly.
- **D-17:** Вид, звук, стопка, снятие прочитанного и сводка после переподключения - как у чата
  (Ф.51). Одно действие не даёт двух уведомлений (например, смена статуса и строка события о ней).
- **D-18:** В «Настройках → Уведомления» Link под общими настройками (включение, вид, звук) - **две
  группы с выключателем на каждый повод**:
  - «Чат»: сообщения; упоминания и ответы мне; реакции;
  - «Заявки»: сообщения в заявках; упоминания и ответы мне; реакции; новые заявки; смена статуса;
    прочие события.
- **D-19:** **Всё включено по умолчанию, в том числе «Прочие события»** - выбор пользователя против
  рекомендации, хотя специалисты будут получать их по всем заявкам. Нынешняя настройка реакций при
  обновлении переходит в обе группы.
- **D-20:** «Новые заявки» видят в настройках только Менеджер и Администратор.
- **D-21:** Настройки хранятся на сервере и действуют **и в браузерном Trackly**. Новых поводов там
  не появляется: выключатели только гасят те уведомления, которые Trackly уже показывает.
- **D-22:** Щелчок: сообщение, упоминание, реакция - «Чат» заявки; **новая заявка - «Информация»**;
  смена статуса и прочие события - «Чат».

#### Специалист до Фазы 58
- **D-23:** Менеджер и Администратор в чужой заявке могут **смотреть, переписываться и работать с
  вложениями** по правам Trackly. Кнопок обработки нет.
- **D-24:** На их месте строка **«Обработка заявки пока в Trackly»**; в Фазе 58 она исчезает.
- **D-25:** Действия автора доступны любой роли в собственной заявке: подать, «Отменить заявку» по
  правилам Trackly.
- **D-26:** Заявок `ad_register` в Link **нет до Фазы 58**: ни в списке, ни в поиске, ни в
  уведомлениях, в том числе у Администратора.

#### Перенесено из прежних фаз (не переспрашивалось)
- Чат заявки - готовая лента Фазы 56 со всеми её правилами: полоса состояния, события двух уровней,
  закрытая заявка только для чтения, закреп, пересылка, аудио и видео, черновики на сервере.
- Беседы заявок не появляются в списке бесед «Чата».
- Права решает сервер, прокси только транспорт; маршруты открываются точным списком.
- `ConfirmExternal` и открытие ссылок в Link - как после доработки 261230-lnk.

### Claude's Discretion
- Состав и границы общего пакета логики; какие файлы переезжают, как устроен адаптер хоста.
- Как сервер отдаёт последнее событие и порядок по активности; форма поиска (один маршрут или два),
  подгрузка следующих заявок, раскладка результатов (заявки сверху, сообщения ниже).
- Чем считать упоминание, если его выключатель снят, а «Сообщения» включены: по умолчанию - обычное
  сообщение, которое подчиняется заглушению.
- Сводка «Мои заявки» сотрудника (есть в Trackly) в Link не нужна: её заменяют фильтр и счётчики.
- Поведение вкладки «Заявки» при обрыве связи и рядом с «Модерацией» - как у «Чата».
- Число волн и порядок; живая проверка - на сборках Windows (Trackly и Link вместе).

### Deferred Ideas (OUT OF SCOPE)

- Обработка заявок и `ad_register` в Link - Фаза 58. Из-за D-01 окна ремонта, картриджа и актов
  нужно рисовать в дизайне Link заново: объём фазы вырастет, при планировании проверить разделение
  на 58 и 58.1.

#### Reviewed Todos (not folded)
- «Супервизор - фоновая задача может навсегда остаться в статусе running» - к заявкам в Link не
  относится (совпадение по общим словам).

</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Описание (REQUIREMENTS.md) | Чем закрывается |
|----|----------------------------|-----------------|
| LRQ-01 | Вкладка «Заявки» в Link со своими экранами на общей с Trackly логике: сайдбар с поиском, «Создать», список с предпросмотром | Пакет `@trackly/requests` (Pattern 1), маршрут `requests_feed` (Pattern 2), одна живая лента (Pattern 4), экраны в `link-ui/src` |
| LRQ-02 | Сотрудник подаёт заявку (ремонт, картридж, прочее) и видит свои | Логика формы из `RequestFormModal.svelte` выносится в пакет; маршруты создания уже есть, их нужно открыть в прокси |
| LRQ-05 | Уведомления, счётчики и заглушение - как у чата | Pattern 5, расширение `request_chat_unread`, V081 |
| LRQ-06 | Права Link совпадают с Trackly на обоих транспортах, прокси пропускает только нужное | Pattern 3: точный список и сверка с маршрутами сервера; роли проверяет сервер |
| LRQ-07 | Поиск «Заявок» по данным и чату; поиск «Чата» без заявок | Новый `requests_search` и перенос `request_chat_search` из пакета чата |
| LRQ-08 | Выключатель на каждый повод в группах «Чат» и «Заявки», действует и в браузере | V081, `LinkPrefsDto`, `prefs.ts`, политика `decideNotify`, три места в Trackly |
| RCH-07 | Чат заявки работает в браузере, десктопе и Link | В браузере и десктопе уже работает (Фаза 56); для Link - прокси и `Thread.svelte`; доставка событий Link уже есть |

</phase_requirements>

**Researched:** 2026-12-31
**Domain:** Link (Tauri 2 + Svelte 5), общий пакет логики, лента заявок на SQLite, уведомления
**Confidence:** HIGH по коду; MEDIUM по объёму фазы и ленте на рабочей базе

Обозначения: `[VERIFIED: файл:строка]` - прочитано в коде в этой сессии; `[ASSUMED]` - вывод или
предложение без проверки. Номера строк верны на коммит `21a70ddd`.

## Summary

Почти вся серверная часть для карточки, подачи и чата уже существует. Не хватает двух чтений: ленты
заявок по активности с предпросмотром и поиска по данным заявки. Прокси Link сейчас отклоняет всё, что
относится к заявкам, и отдельный тест это закрепляет, его надо заменить, а не обойти. События заявок до
Link уже доходят, на Rust-стороне доставку менять не нужно.

Главный технический риск - **две ленты**. Сторы `@trackly/chat` держат ровно одну открытую беседу, а в Link
экран «Чат» никогда не выгружается. Фоновые части ленты считают ссылки и спокойно живут вдвоём, конфликтует
только сессия открытой беседы. Поэтому сторы переписывать не нужно: достаточно приостанавливать сессию
скрытой вкладки и восстанавливать её при возврате. Это проверяется отдельным первым планом.

Вторая по риску часть - уведомления. Текст и автора прочих событий сервер в сигнале не передаёт, а одно
действие порождает несколько сигналов. Предлагаемая схема: сигнал только будит клиент, событие берётся из
`request_chat_events`, повтор отсекается по `auditId`.

**Primary recommendation:** сначала сервер (V081, `requests_feed`, `requests_search`, поля событий) и пакет
`@trackly/requests` без экранов, затем пробный план «одна живая лента», и только потом экраны Link.
Исследование предлагало разделить фазу на 57 и 57.1; пользователь 2026-12-31 решил НЕ делить.

### Объём фазы

| Показатель | Значение | Источник |
|------------|----------|----------|
| Фаза 56 (сопоставимая) | 40 планов | [VERIFIED: .planning/STATE.md] |
| `ui/src/features/requests` | 7505 строк, 35 файлов | [VERIFIED: wc -l] |
| Гейты, привязанные к этим путям | около 25 скриптов плюс `gate-coverage.baseline.json` | [VERIFIED: grep ui/scripts] |
| Новые компоненты Link | вкладка, список, строка, карточка, форма, вложения, поиск, `LkSegment`, `LkTextarea`, `LkCombobox` | [VERIFIED: 57-UI-SPEC.md] |
| Оценка | 30-40 планов | [ASSUMED] |

Если делить, чистый разрез такой:

- **57:** пакет, лента и карточка, подача и отмена, чат, вложения, прокси, счётчики, иконки
  (LRQ-01, LRQ-02, LRQ-06, RCH-07, часть LRQ-05: счётчики и заглушение).
- **57.1:** поиск в обоих приложениях и уборка его из «Чата» (LRQ-07), уведомления заявок, V081 и группы
  настроек (LRQ-08, остаток LRQ-05).

До 57.1 поле поиска в «Заявках» пришлось бы скрыть. Если не делить, порядок волн ниже оставляет этот разрез
возможным в середине фазы.

## Расхождения с CONTEXT, UI-SPEC и CLAUDE.md

1. **`spa_fallback` больше не отдаёт HTML на неизвестный `/api/v1/*`:** с Фазы 41.7 это 404 с JSON, тест
   `unknown_api_path_answers_json_404_not_spa` [VERIFIED: crates/trackly-app/tests/http_route_parity.rs:9-15].
   CONTEXT и ROADMAP описывают прежнее поведение. HTTP-тест на каждый маршрут всё равно нужен.
2. **«Удалить навсегда» в Link сейчас невозможно.** UI-SPEC §3.5 требует пункт, а прокси запрещает
   `attachments_purge` [VERIFIED: crates/link-app/src/api_proxy.rs:21-26]. Это тот самый вызов на один файл,
   которым пользуется блок «Вложения» [VERIFIED: packages/attachments/src/api.ts:40, AttachmentsBlock.svelte:400].
   Маршрут нужно открыть. Право проверяет сервер (`Intent::ManageDeleted`)
   [VERIFIED: attachment_service.rs:1463-1465], для файлов бесед он отказывает всем [VERIFIED: там же:283].
3. **Версии в CLAUDE.md устарели:** `rusqlite 0.41`, `refinery 0.10` [VERIFIED: Cargo.toml:35-36].
4. **`request_chat_search` - только HTTP.** Причина в гейте паритета - «раздел «Чат» в десктопе скрыт»
   [VERIFIED: http_route_parity.rs, `ROUTE_WITHOUT_CMD`]. По D-12 поиск нужен и в десктопе, поэтому нужны
   команда Tauri, `bindings.ts` и снятие этого вердикта.
5. Девять расхождений UI-SPEC §13 подтверждаются; их решения - в паттернах ниже.

## Architectural Responsibility Map

| Возможность | Основной уровень | Второй уровень | Почему |
|-------------|------------------|----------------|--------|
| Лента, порядок по активности, предпросмотр | API / Backend (SQL в `trackly-infra`) | клиент переставляет строку по сигналу | «Все заявки», а не первые 100: сортировать на клиенте нечего |
| Права и видимость | API / Backend | - | Прокси и скрытые кнопки прав не дают |
| Список маршрутов Link | Link Rust (`api_proxy.rs`) | гейт в его тестах | Транспортный заслон, не авторизация |
| Поиск по данным заявки и по чату | API / Backend | пакет: пауза, токен гонок, страницы | Доступ входит в SQL |
| Правила, подписи, тексты, сторы | `packages/requests` | - | D-01: общая только логика |
| Экраны Link | `link-ui/src` | `packages/link-design` - общие элементы | D-01, D-02 |
| Лента чата заявки | `packages/chat` (`Thread.svelte`) | - | Готова с Фазы 56 |
| Решение «показать карточку» | клиент: `packages/chat/policies`, `packages/requests` | сервер даёт событие и настройки | Фокус окна знает только клиент |
| Настройки поводов | Database + API (`link_user_prefs`) | зеркало `link-design/prefs.ts` | D-21 |
| Окно над треем, точка, подсказка | Link Rust (`notify.rs`, `tray.rs`) | - | Уже так |

## Standard Stack

Новых зависимостей нет: ни npm, ни cargo.

### Core
| Библиотека | Версия в репозитории | Для чего |
|------------|----------------------|----------|
| `rusqlite` | 0.41, `bundled` [VERIFIED: Cargo.toml:35] | SQL ленты и поиска |
| `refinery` | 0.10 [VERIFIED: Cargo.toml:36] | V081 |
| `axum` | 0.8 [VERIFIED: Cargo.toml:46] | маршруты |
| `tauri` / `tauri-specta` | 2 / =2.0.0-rc.21 [VERIFIED: Cargo.toml:42-44] | команды, `bindings.ts` |
| `svelte` | ^5.55.0 [VERIFIED: ui/package.json, link-ui/package.json] | экраны |
| `@trackly/chat`, `kit`, `transport`, `attachments`, `link-design` | `workspace:*` [VERIFIED: link-ui/package.json] | лента, сторы, сеть, ДС |

### Alternatives Considered
| Вместо | Можно было бы | Почему нет |
|--------|---------------|------------|
| Активность вычислять в SQL | колонка `last_activity` | Денормализацию пришлось бы обновлять во всех местах записи аудита и сообщений. Замер ниже показывает, что она не нужна |
| `LIKE` через `tr_fold` по данным заявки | FTS-таблица | Заявок тысячи, а не миллионы; FTS не ищет с одного знака и требует триггеров |
| Приостановка сессии ленты | сторы на экземпляр | Переписать пришлось бы около десяти сторов `@trackly/chat` |

**Замер** (синтетика, упрощённая схема с теми же индексами, 20 тыс. заявок, 200 тыс. сообщений, 160 тыс.
записей аудита, SQLite 3.55, Mac): первая страница «Все» - 47 мс, «Активные» - 5 мс, список сотрудника -
2 мс, `LIKE` по описанию - 2 мс. [VERIFIED: разовый скрипт, в репозиторий не входит] На Windows и на рабочей
базе не мерилось.

**Installation:** пакетов не ставим. После добавления `packages/requests` выполнить `pnpm install`, чтобы
обновился `pnpm-lock.yaml`: CI ставит с `--frozen-lockfile` [VERIFIED: .github/workflows/ci-fast.yml].

## Package Legitimacy Audit

Внешние пакеты не устанавливаются, поэтому slopcheck не запускался и таблица пуста. Новый
`@trackly/requests` - внутренний пакет репозитория (`private`, `workspace:*`).

**Packages removed due to slopcheck [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none

Контур иконки `wrench` берётся из Feather (MIT) копированием SVG; записать в `THIRD-PARTY-NOTICES.md`.

## Инвентарь `ui/src/features/requests`

### Что куда

| Файлы | Что мешает переезду | Решение |
|-------|---------------------|---------|
| `requestIdPolicy.ts`, `historyLabels.ts`, `chat/eventPresentation.ts`, `chat/requestChatFrames.ts`, `chat/requestNotifyText.ts`, `chat/tabStore.svelte.ts` | ничего (нет импортов или только `@trackly/chat`) | в пакет как есть |
| `api.ts`, `requestsAccess.ts`, `chat/stateBar.ts`, `chat/threadEvent.ts`, `chat/requestChatApi.ts` | типы `bindings*`; у `requestsAccess.ts` ещё `UserRole` из `$lib` | в пакет, типы - в `src/types.ts` пакета (образец `packages/attachments/src/types.ts`) |
| `chat/unreadStore.svelte.ts`, `chat/requestThreadStore.svelte.ts` | те же типы и `pushToast` из kit | в пакет, тост - через адаптер хоста |
| `requestTarget.ts` | `push` из `svelte-spa-router` | чистый `parseRequestTarget` - в пакет, переход остаётся в `ui/` |
| `repairLocks.ts` | роутер, `authStore`, группы | в пакет только `requestStatusLabel` и `requestStatusVariant` |
| `chat/openExternal.ts`, `chat/chatNotifications.svelte.ts` | плагин shell, системные уведомления | остаются |
| все `.svelte` | D-02 | остаются, меняются импорты |
| `RequestFormModal.svelte` (677) | экран | вынести правила: выбор и сортировка устройств, «Другое», присоединение, тексты проверок, подпись и id создания |

Подписи типа и статуса сейчас продублированы в `RequestDetail`, `RequestsPage`, `RequestSearchResults`,
`repairLocks`, `stateBar`. Свести в одно место пакета. [VERIFIED: чтение файлов]

### Гейты, которые заденет переезд

[VERIFIED: grep `features/requests` по `ui/scripts`]

- **Читают переезжающие файлы, перенацелить:** `check-request-notify`, `check-unread-store-behavior`,
  `check-request-create-idempotency`, `check-request-statebar`, `check-request-chat-frames`,
  `check-request-access`, `check-history-labels`, `check-chat-ui`, `check-employee-api`,
  `check-request-chat-tab`, `check-user-scoped-reset`, `check-request-flow`, `check-request-prefill`,
  `check-request-investigation`, `check-request-search`, `check-device-status-menu`, `check-place-path-short`,
  `check-my-requests-compact`.
- **Читают места, где меняются уведомления:** `check-employee-status-toast`.
- **Освобождение по пути:** `check-device-status-labels` пропускает `src/features/requests/`. Подписи с
  «В работе» после переезда это освобождение потеряют [VERIFIED: check-device-status-labels.mjs:191].
- **Экраны, не трогаем:** `check-repair-modal-focus`, `check-repair-card-device`, `check-group-vocabulary`,
  `check-place-tree-invalidation`, `check-open-external`.
- `ui/scripts/fixtures/gate-coverage.baseline.json`: обновить `pinned` и список файлов.

### Подключение нового пакета

1. `packages/requests/package.json`: `exports` подстановками, как у `@trackly/chat`; зависимости `chat`, `kit`,
   `transport`, `attachments`.
2. Добавить в `dependencies` `ui/package.json` и `link-ui/package.json`, обновить `pnpm-lock.yaml`.
   `pnpm-workspace.yaml`, `ui/tsconfig.json`, eslint и prettier подхватят пакет сами.
3. `[B7]` в `ui/scripts/check-workspace-boundaries.mjs` держит жёсткий список из трёх пакетов
   [VERIFIED: :24, :206-218]. Добавить `requests` с запретом `--tr-*`, `@trackly/kit/components` и тостов kit,
   плюс мутант.
4. Переезд только через `node ui/scripts/_move-codemod.mjs --classify` и `--apply`: он делает `git mv`, правит
   импорты и `move-map.json`, но **пути внутри гейтов не трогает** [VERIFIED: _move-codemod.mjs:7-24].
5. Обновить `packages/README.md` и ADR 0001.

## Маршруты Link

Все - `POST /api/v1/<имя>`. Роль «С» - Сотрудник, «М/А» - Менеджер и Администратор.

| Маршрут | Есть | Проверка на сервере | Прокси |
|---------|------|---------------------|--------|
| `requests_feed` | **новый** | видимость в SQL, роль из БД, `ad_register` нет никому | открыть |
| `requests_search` | **новый** | то же | открыть |
| `requests_get`, `requests_get_history` | да | С - автор или участник, иначе 403; `ad_register` только А [VERIFIED: request_service.rs:147] | открыть |
| `requests_create` | да | `CreateRequest`, повтор по `clientRequestId` | открыть |
| `requests_cancel` | да | `CancelOwnRequest` и доступ; только `open`, не ремонт [VERIFIED: request_service.rs:953] | открыть |
| `requests_list_categories`, `request_printer_options` | да | `CreateRequest` | открыть |
| `repairs_device_options`, `repairs_get_state`, `repairs_create` | да | `CreateRequest` [VERIFIED: repair_service.rs:277, 430, 671] | открыть |
| `repairs_cancel_by_author` | да | `CancelOwnRequest` [VERIFIED: repair_service.rs:1580] | открыть |
| `request_chat_open`, `_events`, `_events_read`, `_unread`, `_search`, `_people`, `_mute` | да | роль из БД; чужая, удалённая и `ad_register` одинаково 404 | открыть |
| `attachments_*` | да | по родителю | уже открыты; добавить `attachments_purge` |
| `im_*`, `link_prefs_get/set` | да | по беседе и владельцу | уже открыты |

**Остаются закрытыми до Фазы 58:** `requests_list` (отдал бы `ad_register` Администратору), `requests_counts`,
`requests_transition`, `requests_delete`, `requests_approve_ad_register`, `repairs_last_places`,
`repairs_open_for_devices`, `repairs_accept`, `repairs_move_to_storage`, `repairs_send`, `repairs_receive`,
`repairs_complete`, `repairs_cancel_repair`, `repairs_reject`, `repairs_assign_device`,
`repairs_merge_into_open`, `repairs_device_history`, `repairs_link_scans`, `repairs_render_act`,
`repairs_render_device_report` [VERIFIED: http/requests.rs:264-286, http/repairs.rs:422-458].

**Файлы.** `link_upload` передаёт `parent_kind` серверу как есть, поэтому `request` работает без правок Rust
[VERIFIED: commands.rs:393-422, api_proxy.rs:178-189]. Просмотр, видео с Range и «Скачать» идут по номеру
вложения и вида родителя не знают [VERIFIED: att_protocol.rs:62, :364].

**Отмена:** сервер разрешает Менеджеру и Администратору отменить через `requests_cancel` любую открытую
заявку, не только свою. Это прежнее поведение Trackly. В Link кнопку показывает только автору клиент (D-25).

## Architecture Patterns

### System Architecture Diagram

```
 Link webview                         Link Rust              Сервер Trackly
 ┌───────────────────────┐
 │ App.svelte: Чат|Заявки│
 │  ├ ChatShell (живёт)  │
 │  └ RequestsView       │
 │     список, карточка, │  link_api   ┌───────────────┐    ┌──────────────────────┐
 │     форма, поиск ─────┼────────────►│ api_proxy     ├───►│ http/requests, repairs│
 │        │              │             │ точный список │    │ request_chat          │
 │  @trackly/requests    │             └──────┬────────┘    └─────────┬────────────┘
 │   сторы, правила      │          нет в списке: 403                 ▼
 │        │              │                                 сервис: роль из БД, доступ
 │  @trackly/chat Thread │                                            │
 │        ▲              │                                            ▼
 │        │ trackly-event│  ws_client  ◄────── WsEvent ◄── запись ► SQLite
 │  @trackly/transport/ws│                    is_visible_to   requests + audit_log
 │        │              │                                    + im_messages
 │  сигнал заявки        │
 │        ▼              │
 │  request_chat_events ─┼──► новые auditId, не мои ──► decideNotify(настройки, заглушение)
 │                       │                                   │
 │  стопка notifier ◄────┼───────────────────────────────────┘
 └────────┬──────────────┘
          ▼ link_notify_state / link_set_unread
   тост | окно над треем | системное | точка и подсказка
```

### Recommended Project Structure
```
packages/requests/src/
├── host.ts               # setRequestsHost: тост, пользователь и роль, открыть заявку
├── types.ts              # свои типы вместо bindings*
├── api.ts                # requests_*, repairs_* (создание, чтение, отмена), request_chat_*
├── labels.ts             # тип, статус, тон, предмет строки
├── form/                 # правила формы, id создания
├── chat/                 # stateBar, threadEvent, eventPresentation, нить, непрочитанное
├── feed.svelte.ts        # лента: страницы, перестановка строк, фильтр
├── search.svelte.ts      # две независимые секции
└── notify/               # разбор сигналов, повод, повторы по auditId
link-ui/src/components/requests/   # RequestsView, список, строка, карточка, форма, поиск
packages/link-design/src/          # LkSegment, LkTextarea, LkCombobox
packages/link-design/icons/        # SVG-файлы (DSN-17)
crates/trackly-infra/src/repos/request_feed.rs   # SQL ленты и поиска по данным
```

Зависимость только в одну сторону: `@trackly/requests` знает `@trackly/chat`, обратно нельзя.

### Pattern 1: пакет без сети и интерфейса приложения
Вызовы - через `apiCall` из `@trackly/transport/client`: Link уже подставляет свой транспорт
[VERIFIED: link-ui/src/lib/chatHost.ts, `setApiTransport`]. Всё остальное, что зависит от приложения, - через
`setRequestsHost`. Образцы: `packages/chat/src/host.ts`, `setModToast` в `packages/chatmod/src/modeStore.svelte.ts:44`.

### Pattern 2: лента `requests_feed`
Вход: `{ group: 'active'|'closed'|'all', cursor?: { activityAtUtc, id }, limit: 50, requestIds?: number[] }`.
`requestIds` нужен, чтобы по сигналу перечитать одну строку, а не страницу.

Строка: данные заявки, `activityAtUtc`, последнее (сообщение или событие с автором), непрочитанное,
упоминания, реакции, `muted`, черновик. Черновик обязателен здесь: `list_drafts_on` заявки исключает
[VERIFIED: im_ops.rs:1740].

- Активность: максимум из времени создания, последнего живого сообщения и последнего видимого события.
- Условия **не переписывать**, а взять готовые из `request_chat.rs`: `event_filter()`, `UNREAD_MESSAGES_SQL`,
  `visibility_sql()` [VERIFIED: request_chat.rs:46-66, 1085]. Иначе строка и счётчик разойдутся.
- `r.request_type <> 'ad_register'` стоит безусловно, как в остальных запросах чата заявок [VERIFIED: :921].
- Страница по ключу `(activity, id)`, порядок по обоим убыванием, запрос `limit + 1`. OFFSET при живой
  перестановке теряет и повторяет строки.
- `requests_list` не меняется: порядок в Trackly прежний (D-07).
- Индексы есть: `idx_audit_log_entity`, `UNIQUE (conversation_id, seq)`, `uq_im_conversations_request`
  [VERIFIED: migrations V012:13, V058:53, V076:53]. Новые не нужны.

### Pattern 3: гейт «прокси = сервер минус закрытое»
Сейчас тест `api_name_rejects_every_request_chat_route` требует, чтобы все семь маршрутов чата отклонялись
[VERIFIED: api_proxy.rs:327-341]. Заменить тестом по образцу `avatar_allowed_matches_server_routes` (:350):
прочитать через `include_str!` `requests.rs`, `repairs.rs`, `request_chat.rs`, собрать имена и потребовать
точного равенства `REQUESTS_ALLOWED ∪ REQUESTS_CLOSED` множеству сервера при пустом пересечении. Новый
маршрут сервера тогда красит тест, пока о нём не решат. Имена резать по `"/api/v1/`, а не по
`.route("/api/v1/`: часть вызовов записана в несколько строк.

### Pattern 4: одна живая лента
**Что известно:** `startChatRealtime`, `startChatPresence`, `startChatTyping`, `startChatDrafts` считают ссылки,
второй запуск безопасен [VERIFIED: realtime:106, presence:156, typing:79, drafts:682]. Единственны
`chatMessages`, открытый черновик, правка, ответ, `readTracker`, `openContext`. `ChatShell` и `Thread` создают
каждый свою `createThreadSession` над этим общим состоянием [VERIFIED: ChatShell.svelte:78, Thread.svelte:111].

**Решение:** сессию держит только видимая вкладка.
- Уход с «Чата» в чат заявки: `ChatShell` запоминает верхнее видимое сообщение и вызывает `session.close()`
  (черновик при этом закрывается штатно), `selectedId` сохраняет.
- Возврат: сначала закрывается нить заявки, затем `session.select(selectedId)` и переход к запомненному месту.
- Просто переключение на «Заявки» с открытой «Информацией» сессию «Чата» не трогает.
- Сейчас `chatHidden` снимает только `openId` и прочтение [VERIFIED: ChatShell.svelte:110, 191]; нужен второй
  признак «приостановлен».

Сделать отдельным ранним планом с тестом. Если место в ленте восстановить не удастся, вернуться к выбору до
начала экранов.

### Pattern 5: уведомление по записи аудита
1. `new_request` - карточка «Новая заявка». В событие добавить `requestedByUserId`: сейчас автора нет, и
   специалист получил бы карточку о своей заявке [VERIFIED: dto/printer.rs:322-327].
2. `request_status_changed` и `attachments_changed` только будят клиент. Он через короткую паузу читает
   `request_chat_events` и берёт записи с `auditId` больше уже показанного, не свои.
3. Запись `create` карточку не даёт никогда: её заменяет «Новая заявка».
4. Вид повода - по действию записи (`eventPresentation`), итог берёт `resolution_notes`.
5. Начальная граница: `request_chat_unread` дополнительно отдаёт наибольший `auditId` на сервере. Без неё
   первый сигнал после запуска покажет старые события.
6. Карточки кладёт в общую стопку `notifier`: образец внешнего повода - `raiseAvatarNotice`
   [VERIFIED: notifier.svelte.ts:372]. Сообщения заявок он пропускает намеренно (`origin === 'request'`)
   [VERIFIED: :560]; этот пропуск заменить обработкой, а не оставить вторую подписку рядом.
7. Статус - только автору и участникам (UI-SPEC §9.2), хотя сигнал видит и весь персонал
   [VERIFIED: dto/printer.rs:634-645].

Для тоста «Ваша заявка…» в Trackly в `RequestStatusChanged` полезен необязательный `actorUserId`. Новые поля
обоих событий - `#[serde(default)]`; номер протокола WS (1) не меняется, старый Link лишнего не читает.

**Сводка после обрыва:** `request_chat_unread` расширить курсорами `lastSeq`, `lastAuditId` и числом
упоминаний и реакций по каждой заявке. Клиент сравнивает снимок до обрыва и после и строит одну карточку на
чат и заявки (DSN-12).

### Pattern 6: настройки поводов (V081)
Девять колонок `notif_chat_{messages,mentions,reactions}` и
`notif_req_{messages,mentions,reactions,new,status,other}`, `INTEGER NOT NULL DEFAULT 1 CHECK (… IN (0,1))`.
Перенос: обе `*_reactions` получают прежнее `notif_reactions` (D-19). Старая колонка остаётся.

Совместимость:
- **Старый Link, новый сервер:** он читает и пишет `notifReactions`. Поле оставить в DTO; запись его ставит обе
  новые, чтение отдаёт значение группы «Чат».
- **Новый Link, старый сервер:** `LinkPrefsSetRequestDto` лишние поля молча отбрасывает
  [VERIFIED: dto/im.rs:584], переключатель вернётся назад. Приемлемо: Link обновляется с того же сервера.

Менять вместе: `LinkPrefsRow`, `Default`, `PrefsPatch`, `prefs_get_on`, `prefs_set_on` (im_ops.rs:1757-1900),
`LinkPrefsDto` (dto/im.rs:562), `packages/link-design/src/prefs.ts`, `link-prefs-golden.json`,
`check-link-prefs-mirror.mjs`, `crates/link-app/tests/link_prefs.rs:108`, `NotifyPrefs` в `notifyPolicy.ts`.

### Pattern 7: поиск двумя маршрутами
`requests_search` (новый, по данным) и `request_chat_search` (есть, по сообщениям). Секции независимы: UI-SPEC §7
требует, чтобы сбой одной не ломал другую, и пороги у них разные (1 и 2 знака).
- Сравнение через `tr_fold` и `escape_like`: обычный `LIKE` SQLite не сворачивает регистр кириллицы.
- Ответ называет поле совпадения и отдаёт фрагмент (`build_snippet`), плюс строку ленты из Pattern 2: по
  UI-SPEC §8 Trackly рисует тот же `RequestListRow`.
- Точный номер - только на первой странице и первым; дальше ключ активности.
- Из чата удалить: `requestSearch.svelte.ts`, `RequestSearchResults.svelte`, вставки в `SidebarPanel.svelte`,
  поле `requestSearch` в `host.ts` и `ui/src/features/chat/chatHost.ts`. `check-request-search` перенацелить и
  добавить проверку «в поиске чата секции заявок нет».

### Pattern 8: роль в Link
`LinkUserView` роли не содержит [VERIFIED: link-app/src/state.rs:40-47], вложениям всем передаётся
`role: 'employee'` [VERIFIED: chatHost.ts]. `can_moderate` отличает только Администратора. Предложение: поле
`role` в ответе `requests_feed` (роль из БД). Оно обновляется с каждой загрузкой и по `access_changed`, а
`link-proto` и вход не меняются. Нет ответа - считать Сотрудником. Роль управляет только видимостью
(D-20, D-24), прав не даёт.

### Порядок волн (предложение)

| Волна | Содержание |
|-------|------------|
| 1 | V081 и настройки на сервере; поля событий WS; SQL ленты и поиска |
| 2 | Маршруты, команды Tauri, HTTP-тесты, паритет; расширение `request_chat_unread` |
| 3 | Пакет `@trackly/requests`: переезд файлов и гейтов; проба «одна живая лента» |
| 4 | Прокси и его гейт; иконки SVG; `LkSegment`, `LkTextarea`, `LkCombobox`; роль |
| 5 | Экраны Link: вкладка, лента, карточка, вложения |
| 6 | Чат заявки в Link, форма, отмена, заглушение, счётчики |
| 7 | Поиск в Link и Trackly, уборка из «Чата» |
| 8 | Уведомления, сводка, трей, настройки; выключатели в Trackly |
| 9 | Полный прогон, стенд в браузере, сборки Windows, живая проверка |

### Anti-Patterns to Avoid
- **Вставить в Link `AttachmentsBlock` или экран Trackly:** `--tr-*` и тосты kit в Link не работают.
- **Открыть префикс `requests_` или `repairs_`:** нарушает LRQ-06.
- **Второй уведомитель рядом с `notifier`:** две стопки, два звука, двойные карточки.
- **Скрывать `ad_register` только на клиенте.**
- **Считать непрочитанное в ленте своим SQL.**
- **Монтировать `Thread`, пока жива сессия `ChatShell`.**

## Don't Hand-Roll

| Задача | Не писать | Взять |
|--------|-----------|-------|
| Доступ к заявке в SQL | своё условие | `request_visibility_clause` (repairs_sqlite.rs:37), `visibility_sql` |
| Видимые события | свой фильтр аудита | `event_filter()` |
| Лента чата, полосы, ввод | новую | `Thread.svelte` |
| Повтор отправки формы | свой флаг | `createRequestIdIssuer`, `requestSignature` |
| Значки строки | свои пилюли | `rowBadges` (notifyBadge.ts:34) |
| Стопка, складывание, звук | свои | `notifier`, `notifyCards`, `notifyPolicy` |
| Просмотр файлов | свой | `AttachmentViewer`, `packages/attachments/src/*` |
| Переезд файлов | `git mv` вручную | `_move-codemod.mjs` |
| Генерация `icons.ts` | вручную | скрипт по образцу `scripts/gen-lk-tokens.mjs` |

## Runtime State Inventory

| Категория | Найдено | Действие |
|-----------|---------|----------|
| Stored data | `link_user_prefs.notif_reactions` у существующих пользователей. Переписка и `im_reader_state` не меняются | перенос значения в V081 |
| Stored data (клиент) | `localStorage` `trackly:request-detail-tab`: последняя вкладка карточки | ключ при переезде не менять |
| Live service config | Нет: внешних сервисов с именами заявок нет | - |
| OS-registered state | Нет: автозапуск и регистрация Link имён маршрутов и пакетов не содержат | - |
| Secrets/env vars | Нет: новых и переименованных нет. `TRACKLY_AD_MOCK`, `TRACKLY_SNMP_MOCK` прежние | - |
| Build artifacts | `ui/src/bindings.ts` (собирает `export_bindings`), `pnpm-lock.yaml`, `move-map.json`, `gate-coverage.baseline.json`, новый генерируемый `icons.ts` | пересобрать и закоммитить |
| Build artifacts (мусор) | `.claude/worktrees/*` содержат старые копии `ui/` и `crates/` | исключать из grep-инвентарей |

Установленные Link 0.0.x продолжают работать с новым сервером: поля только добавляются.

## Common Pitfalls

### Pitfall 1: две ленты портят друг друга
**Что ломается:** сообщение или черновик уходит не в ту беседу, чужая лента помечается прочитанной.
**Как избежать:** Pattern 4.
**Чем ловить:** новый `check-link-two-threads.mjs` на рун-харнессе. Открыть беседу, набрать черновик, открыть чат
заявки, набрать другой, вернуться. Проверить оба черновика, `openId`, отсутствие `im_mark_read` скрытой ленты.
Мутант: убрать `session.close()`.

### Pitfall 2: две карточки на одно действие
**Почему:** ремонт с завершением шлёт несколько сигналов; файл в сообщении даёт и сообщение, и
`attachments_changed`.
**Чем ловить:** таблица случаев UI-SPEC §9.3 в `check-link-notify` с мутантом «повтор не отсекается».

### Pitfall 3: лавина старых событий после запуска
**Почему:** нет границы `auditId`. **Чем ловить:** сценарий «50 непрочитанных событий, один новый сигнал -
одна карточка».

### Pitfall 4: `ad_register` просочился к Администратору
**Где:** лента, поиск, `new_request` (Администратору он виден [VERIFIED: dto/printer.rs:629-633]), сводка.
**Чем ловить:** Rust-тест под Администратором с заявкой `ad_register` для каждого нового маршрута; случай в
`check-link-notify`.
`requests_get` по номеру Администратору её отдаст, как и в браузере: прав это не расширяет, номера в Link
взять неоткуда.

### Pitfall 5: гейт после переезда проверяет пустоту
**Почему:** кодмод пути в гейтах не меняет. **Чем ловить:** на каждый перенацеленный гейт - `--selftest` и ручная
порча нового файла; `check-gate-coverage` с обновлённым `pinned`.

### Pitfall 6: миграция без номера версии
V081 обязана кончаться `PRAGMA user_version = 81;`. **Чем ловить:** `cargo test -p trackly-infra --lib` и
`--test infra_tests migration`. Точный список колонок `link_user_prefs` записан в `im_migration.rs:235-252`,
его нужно дополнить; рядом проверить `im_notify_migration.rs` и `im_client_state.rs`. Тесты Фазы 56 идут через
`run_up_to(…, 80)` и не упадут [VERIFIED: request_chat_migration.rs:164].

### Pitfall 7: страницы теряют строки
Заявка поднялась наверх между запросами. **Как избежать:** ключ вместо OFFSET, склейка по id на клиенте.
**Чем ловить:** Rust-тест: одинаковая активность у границы страницы и событие между страницами.

### Pitfall 8: поиск не находит кириллицу в другом регистре
**Чем ловить:** «ноутбук» находит «Ноутбук»; `%` и `_` в запросе ищутся буквально; «№118» и «118» дают одно.

### Pitfall 9: дубль заявки на ремонт
У `repairs_create` нет id повтора. **Как избежать:** не повторять автоматически, текст UI-SPEC §4.5, кнопка
неактивна во время отправки.

### Pitfall 10: выключатели расходятся между приложениями
В Trackly настройки читают только чат и `chatNotifications`; тосты «Новая заявка» (`RequestsPage.svelte:207`) и
«Ваша заявка» (`EmployeeLayout.svelte:83`) их не читают. **Чем ловить:** `check-employee-status-toast` и
`check-request-notify` дополнить случаями «выключено» и «заглушено».

### Pitfall 11: зелено на Node 24, красно на Node 20
CI идёт на Node 20 [VERIFIED: ci-fast.yml]. Новые рун-гейты прогонять под обоими и ждать настоящими паузами, а не
одним `setImmediate`.

### Pitfall 12: счётчик в трее дважды учитывает открытое
`unreadConvCount` исключает открытую беседу [VERIFIED: notifyBadge.ts:12-16]. Для заявок правило должно быть тем
же. Подсказка меняется на «непрочитанное: N», тесты `tooltip_counts_conversations_with_declension` и
`tooltips_follow_ui_spec` поправить [VERIFIED: tray.rs:612-647].

### Pitfall 13: новый Rust-тест не запускается вовсе
Файл в `tests/` без строки в suite не компилируется. **Чем ловить:** `cargo test -p trackly-app --test app_gates
suite_wiring::` и ненулевое число тестов в выводе прицельного запуска.

## Code Examples

### V081
```sql
-- по образцу migrations/V068__link_notify_prefs.sql
ALTER TABLE link_user_prefs ADD COLUMN notif_chat_messages INTEGER NOT NULL DEFAULT 1
  CHECK (notif_chat_messages IN (0, 1));
-- … ещё восемь колонок
UPDATE link_user_prefs
   SET notif_chat_reactions = notif_reactions, notif_req_reactions = notif_reactions;

PRAGMA user_version = 81;
```

### Лента: активность и страница по ключу
```sql
-- {events} = event_filter(), {visibility} = visibility_sql(staff): готовые функции request_chat.rs
SELECT * FROM (
  SELECT r.id AS id, MAX(r.created_at_utc,
    COALESCE((SELECT m.created_at_utc FROM im_messages m
               WHERE m.conversation_id = c.id AND m.kind = 'text' AND m.deleted_at_utc IS NULL
               ORDER BY m.seq DESC LIMIT 1), 0),
    COALESCE((SELECT a.created_at_utc FROM audit_log a
               WHERE a.entity_id = r.id AND {events}
               ORDER BY a.created_at_utc DESC, a.id DESC LIMIT 1), 0)) AS activity
    FROM requests r
    LEFT JOIN im_conversations c ON c.request_id = r.id
   WHERE r.deleted_at_utc IS NULL AND r.request_type <> 'ad_register'{visibility}
     AND r.status IN ('open', 'in_progress', 'in_repair'))
 WHERE ?2 IS NULL OR (activity, id) < (?2, ?3)
 ORDER BY activity DESC, id DESC LIMIT ?4
```
Замер выполнен на запросе этой формы. Тяжёлые поля строки дочитывать отдельно, только для id страницы.

### Гейт прокси
```rust
// по образцу avatar_allowed_matches_server_routes, crates/link-app/src/api_proxy.rs:350
let server: BTreeSet<&str> = [SERVER_REQUESTS, SERVER_REPAIRS, SERVER_REQUEST_CHAT]
    .iter()
    .flat_map(|s| s.split("\"/api/v1/").skip(1))
    .filter_map(|s| s.split('"').next())
    .collect();
let open: BTreeSet<&str> = REQUESTS_ALLOWED.iter().copied().collect();
let closed: BTreeSet<&str> = REQUESTS_CLOSED.iter().copied().collect();
assert!(open.is_disjoint(&closed));
assert_eq!(open.union(&closed).copied().collect::<BTreeSet<_>>(), server);
```
Если в этих файлах путь `/api/v1/…` встретится в их собственных тестах, отрезать `#[cfg(test)]` до разбора.

## State of the Art

| Было | Стало | Когда | Значение |
|------|-------|-------|----------|
| Экраны заявок в общий пакет (исследование вехи) | Общая только логика | D-01, 2026-12-31 | Не возвращать |
| Секция «Заявки» в поиске чата (Ф.56 D-16) | Поиск в разделе «Заявки» | D-11, D-12 | Убрать из пакета чата |
| 200 с HTML на неизвестный маршрут | 404 с JSON | Фаза 41.7 | Прежнее предупреждение устарело |
| Одна настройка реакций | Выключатель на повод | V081 | `notifReactions` только для старых Link |
| Старый чат `chat_*` | `im_*` | Фаза 56 | В `chat_*` ничего не добавлять |

## Assumptions Log

| # | Утверждение | Раздел | Риск, если неверно |
|---|-------------|--------|--------------------|
| A1 | Объём фазы 30-40 планов | Объём фазы | Деление окажется лишним или недостаточным |
| A2 | Приостановки сессии хватит, чтобы вернуть место в ленте и черновик | Pattern 4 | Сторы на экземпляр: заметно больше работы. Поэтому проба в волне 3 |
| A3 | 47 мс на синтетике означают приемлемую скорость на рабочей базе Windows | Standard Stack | Понадобится колонка активности. Замерить на стенде |
| A4 | Чтение `request_chat_events` на каждый сигнал не нагрузит сервер, когда в сети около 20 специалистов | Pattern 5 | Передавать `auditId` и текст в самом событии |
| A5 | Имена `requests_feed`, `requests_search`, `@trackly/requests` | везде | Только переименование |
| A6 | Последняя собранная версия Link - 0.0.25 (по записям проекта; выпущена 0.0.22) | Environment | Апдейтер не понижает версию |

## Open Questions (RESOLVED)

1. **Делить ли фазу на 57 и 57.1?** **РЕШЕНО (пользователь, 2026-12-31): НЕ делить**, одна фаза и одна живая проверка в конце.
2. **Новый Link и старый сервер.** РЕШЕНО по рекомендации: `requests_feed` ответит 404, а текста для этого в UI-SPEC нет. Рекомендация:
   обычная «Не удалось загрузить заявки.» с «Повторить»; отдельный экран не делать.
3. **Отмена чужой открытой заявки персоналом через `requests_cancel`.** РЕШЕНО по рекомендации: Так работает и Trackly. Рекомендация: в
   этой фазе сервер не менять, записать в модель угроз как принятое.
4. **Карточка при открытой заявке, если окно Link активно, но видна вкладка «Чат».** РЕШЕНО по рекомендации: По §9.3 заявка не «открыта»,
   карточка нужна. Зафиксировать в тесте.

## Environment Availability

| Зависимость | Для чего | Есть | Версия | Запасной путь |
|-------------|----------|------|--------|---------------|
| cargo | сервер, Link | да | 1.92.0 (CI Trackly - 1.88) | не использовать API новее 1.88 в `trackly-*` |
| Node | гейты | да | 24.21.0; v20.11.0 в nvm | - |
| pnpm | пакеты | да | 10.17.1 | - |
| gh | запуск сборок | да | 2.79.0 | - |
| sqlite3 | просмотр базы | да | системный | - |
| Windows с AD | живая проверка | нет на машине разработки | - | сборки CI, проверяет пользователь |

**Блокирующих нет.** Живая проверка требует обеих сборок: `release.yml` с версией `1.6.0-phase57` (черновик) и
`release-link.yml` с номером выше 0.0.25. Номер перед запуском сверить с последним собранным. На этой же сборке
проверить отложенные пункты `261230-prg` и U-1.

## Validation Architecture

### Test Framework
| Свойство | Значение |
|----------|----------|
| Rust | `cargo test`, по одному запуску за раз; для `trackly-app` нужны `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1` |
| Интерфейс | гейты `ui/scripts/check-*.mjs` и `link-ui/scripts/check-*.mjs` с `--selftest` (рун- и компонентный харнессы) |
| Быстрый запуск | один гейт или `cargo test -p <crate> --test <suite> <файл>::` |
| Полный прогон | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast -- --test-threads=1`, `pnpm --dir ui svelte-check`, `pnpm --dir ui lint:pool`, `pnpm --dir link-ui lint`, `pnpm --dir link-ui build`, `pnpm --dir link-ui svelte-check` |

**Тесты `trackly-app` и `trackly-infra` собраны в suite-бинарники** (`autotests = false`): `--test <имя файла>` для
большинства из них не существует. Новый файл обязательно подключить парой `#[path]` / `mod` в
`tests/suites/*.rs`, иначе он молча не соберётся; следит `suite_wiring` [VERIFIED: tests/suite_wiring.rs:1-16,
trackly-app/Cargo.toml:12]. У `link-app` тесты обычные, по файлу.

### Phase Requirements → Test Map
| Req | Поведение | Вид | Команда | Файл |
|-----|-----------|-----|---------|------|
| LRQ-01 | порядок, группы, страницы, предпросмотр, черновик, без `ad_register` | integration | `cargo test -p trackly-app --test app_server requests_feed::` | ❌ Wave 0 |
| LRQ-01 | вкладки сохраняют состояние, одна живая лента | harness | `node link-ui/scripts/check-link-two-threads.mjs` | ❌ Wave 0 |
| LRQ-01 | поведение ленты: перестановка, состояния, подгрузка | harness | `node link-ui/scripts/check-link-requests.mjs` | ❌ Wave 0 |
| LRQ-01 | границы пакета | static | `node ui/scripts/check-workspace-boundaries.mjs --selftest` | ✅ дополнить |
| LRQ-02 | правила формы и повтор отправки | harness | `node ui/scripts/check-request-create-idempotency.mjs` | ✅ перенацелить |
| LRQ-02 | участник не отменяет чужую | integration | `cargo test -p trackly-app --test app_auth role_endpoint_matrix::` | ✅ |
| LRQ-05 | поводы, повторы, заглушение, сводка | harness | `node link-ui/scripts/check-link-notify.mjs` | ✅ дополнить |
| LRQ-05 | кому видны события, новые поля | unit | `cargo test -p trackly-app --lib dto::printer` | ✅ дополнить |
| LRQ-05 | подсказка трея | unit | `cargo test -p link-app --lib tray` | ✅ изменить |
| LRQ-06 | прокси = сервер минус закрытое | unit | `cargo test -p link-app --lib api_proxy` | ✅ заменить тест |
| LRQ-06 | роли на новых маршрутах; HTTP и Tauri | integration | `cargo test -p trackly-app --test app_auth role_endpoint_matrix::`, `--test app_gates http_route_parity::` | ✅ дополнить |
| LRQ-07 | поиск по данным: поля, кириллица, доступ | integration | `cargo test -p trackly-app --test app_server requests_search::` | ❌ Wave 0 |
| LRQ-07 | секции в Link и Trackly, в чате секции нет | harness | `node ui/scripts/check-request-search.mjs` | ✅ перенацелить |
| LRQ-08 | перенос реакций, версия 81 | integration | `cargo test -p trackly-infra --test infra_tests request_notify_prefs_migration::` | ❌ Wave 0 |
| LRQ-08 | зеркало настроек | static, unit | `node ui/scripts/check-link-prefs-mirror.mjs`; `cargo test -p link-app --test link_prefs` | ✅ дополнить |
| LRQ-08 | выключатели в Trackly | harness | `check-request-notify`, `check-employee-status-toast` | ✅ дополнить |
| RCH-07 | чат заявки в десктопе и по WS | integration | `cargo test -p trackly-app --test app_chat request_chat_desktop::`, `--test app_chat request_chat_ws::` | ✅ |
| RCH-07 | три клиента вместе | manual | живая проверка: Link, браузер, десктоп | человек |

Живьём также: вид в трёх направлениях и двух темах, окно над треем, системные уведомления и звук на Windows.

### Sampling Rate
- **Per task commit:** гейты и тесты изменённых файлов, `cargo fmt --check`.
- **Per wave merge:** `cargo build --workspace --tests`, `svelte-check` обоих приложений, `pnpm --dir ui lint:pool`,
  `pnpm --dir link-ui lint`. Параллельный lint не совмещать с cargo.
- **Phase gate:** полный прогон. Он идёт часами, запускать отдельно от сессии, вывод - в файл вне репозитория.

### Wave 0 Gaps
- [ ] `crates/trackly-app/tests/requests_feed.rs` - LRQ-01
- [ ] `crates/trackly-app/tests/requests_search.rs` - LRQ-07
- [ ] `crates/trackly-infra/tests/request_notify_prefs_migration.rs` - LRQ-08
- [ ] подключение трёх новых файлов в `tests/suites/server.rs` и `tests/suites/infra.rs`
- [ ] `link-ui/scripts/check-link-two-threads.mjs`, `check-link-requests.mjs` и их вызов в `lint` link-ui
- [ ] гейт «`icons.ts` совпадает с SVG-файлами» с `--selftest` в `ui` lint

## Security Domain

### Applicable ASVS Categories
| Категория | Применимо | Чем закрыто |
|-----------|-----------|-------------|
| V2 Authentication | нет | вход и привязка Link не меняются |
| V3 Session Management | да | сторы пакета сбрасываются при смене пользователя: `registerUserScopedReset`, гейт `check-user-scoped-reset` |
| V4 Access Control | да | роль из БД, видимость в SQL, точный список прокси |
| V5 Input Validation | да | serde, белый список `group`, пределы `limit`, длины запроса и числа `requestIds`, параметры SQL |
| V6 Cryptography | нет | - |

### Known Threat Patterns
| Угроза | STRIDE | Мера |
|--------|--------|------|
| Сотрудник читает чужую заявку через ленту, `requestIds` или поиск | Information Disclosure | видимость в самом SQL; чужой id просто не возвращается; тест на каждый маршрут |
| `ad_register` в Link | Information Disclosure | безусловное исключение в новых запросах, фильтр события |
| Новый маршрут сервера сам открылся Link | Elevation of Privilege | Pattern 3 |
| Обработка заявки через Link до Фазы 58 | Elevation of Privilege | закрытый список; права сервера остаются вторым заслоном |
| `attachments_purge` открыт в прокси | Tampering | `ManageDeleted` на сервере; тесты отказа Сотруднику и Менеджеру |
| Роль подменена в webview | Elevation of Privilege | роль управляет только видимостью |
| SQL или LIKE-инъекция в поиске | Tampering | параметры и `escape_like` |
| Разметка в тексте уведомления, фрагменте, имени файла | Tampering | только текстовые узлы; `{@html}` в link-ui запрещён гейтом |
| Тяжёлый поиск с одного знака | Denial of Service | предел 20, пауза 250 мс, чтение вне писателя |
| Тексты заявок в журнале | Information Disclosure | в `tracing` только id и коды |
| Событие ушло тому, у кого доступ отобран | Information Disclosure | `is_visible_to`, `access_changed` закрывает карточку и убирает уведомления |

## Project Constraints (from CLAUDE.md)

- Репозиторий публичный: никаких реальных данных организации и людей в коде, тестах, снимках и `.planning/`. В
  примерах - вымышленные имена. Живую проверку описывать обезличенно.
- Стек фиксирован: Rust, Tauri 2, Svelte 5 без SvelteKit, SCSS, SQLite.
- Portable: данные рядом с программой, не в `%APPDATA%`. Это относится к Trackly; размещение Link - ADR 0005.
- Запись в SQLite только через один писатель, WAL. Лента и поиск - через читателей.
- Одна бизнес-логика на оба транспорта: команда Tauri и маршрут HTTP - тонкие обёртки над сервисом.
- Интерфейс только на русском.
- `clippy -D warnings`, `fmt`, `svelte-check`, eslint, prettier - обязательны в CI.
- Правки файлов - через шаги GSD.

## Sources

### Primary (HIGH confidence)
- Код репозитория на `21a70ddd`: `crates/link-app`, `crates/link-proto`, `crates/trackly-app`,
  `crates/trackly-infra`, `migrations/`, `packages/*`, `ui/`, `link-ui/`, `.github/workflows/`
- `57-CONTEXT.md`, `57-UI-SPEC.md` (утверждены 2026-12-31), `REQUIREMENTS.md`, `ROADMAP.md`, `STATE.md`,
  артефакты Фазы 56

### Secondary (MEDIUM confidence)
- Синтетический замер ленты (условия - в «Alternatives Considered»)

### Tertiary (LOW confidence)
- Записи проекта о номерах сборок и длительности прогонов

Внешняя документация не запрашивалась: новых библиотек и API в фазе нет.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - прочитано в манифестах
- Architecture: HIGH для сервера, прокси и пакета; MEDIUM для Pattern 4 до пробы
- Pitfalls: HIGH - почти все видны в коде или уже случались в проекте
- Объём: MEDIUM - оценка по соседней фазе

**Research date:** 2026-12-31
**Valid until:** 2027-01-30 или до первых правок `features/requests` и `packages/chat`
