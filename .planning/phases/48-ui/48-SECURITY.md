---
phase: 48
slug: ui
status: verified
threats_open: 0
asvs_level: 1
block_on: high
created: 2026-12-09
---

# Фаза 48 — Безопасность

> Контракт безопасности фазы: реестр угроз, принятые риски, журнал аудита.
> Реестр составлен при планировании: 33 плана, 98 угроз, из них 90 `mitigate` и 8 `accept`, `transfer` нет.
> **Итог: закрыто 98 из 98.** T-48-33-03 аудитор открыл, а затем её закрыли правкой чек-листа живой проверки (см. «Закрытые после аудита»).
> Каждая `mitigate`-угроза проверена по коду HEAD (`12656029`), а не по SUMMARY. Названные тесты и гейты существуют. Гейты подключены к `pnpm lint` (`ui/package.json`, шаг `pnpm lint` в `ci-fast.yml:166-168`) или к `pnpm --dir link-ui lint` (`ci-fast.yml:174-175`). Cargo-тесты подключены через suite-бинарники `crates/trackly-app/tests/suites/{server,gates}.rs`.
> Исправления по ревью (`48-REVIEW-FIX.md`, коммиты `5cdd2b64`..`9e4a6071`) меняли поведение планов 15–19 и 22. Поэтому доказательства взяты из текущего кода.

**Коллизия ID.** В исходных `48-31-PLAN.md` и `48-32-PLAN.md` угрозы ошибочно названы `T-48-25-0x` и `T-48-26-0x` и совпадают с ID планов 25 и 26. Здесь они переименованы в `T-48-31-01..03` и `T-48-32-01..03`. Сами планы не правились.

Правило вердикта. `open` — объявленной защиты в HEAD нет, или объявленное поведение достижимо нарушается. `closed` с замечанием — объявленное выполнено, а остаток не объявлялся.

---

## Границы доверия

| Граница | Описание | Что пересекает |
|---------|----------|----------------|
| браузер / Link -> `/api/v1/im_*`, `link_prefs_*` (7 новых маршрутов) | недоверенные id бесед, указатели истории, тексты черновиков, значения оформления | `conversationId`, `upToSeq`, `beforeSeq/afterSeq/aroundSeq`, `limit`, `body`, `direction`, `icon` |
| cookie сессии -> личность | `user_id` берётся только из сессии | `user_id` |
| WS `im_state_changed` -> клиент | сигнал без тела | `conversationId`, `scope` |
| вышедший участник -> `im_history` / `im_sync` | окно `[visible_from_seq, left_seq]`, снимки ревизий | сообщения, имена |
| сервер -> рендер Svelte | тексты сообщений, названия, ФИО | строки |
| localStorage общего ПК | локальные копии черновиков и неотправленного | тексты пользователя |
| ДС Link <-> ДС Trackly | токены и глобальный CSS не протекают в обе стороны | `--lk-*`, `--tr-*` |
| webview Link -> Rust | у webview нет сети, права по capabilities | события, команды |
| артефакты -> публичный репозиторий | утечка остаётся в истории git | реальные данные |

---

## Закрытые после аудита

### T-48-33-03 — живая проверка на рабочей БД (Information disclosure, low)

**Объявлено.** Живая проверка идёт на тестовой БД стенда, а не на рабочей.

**Что нашёл аудитор.** Отложенный чек-лист `.planning/v1.5-WINDOWS-UAT/00-START.md` ставил `1.5.0-phase48` поверх рабочей установки сервера. Защитой была только резервная копия папки. Стенд на тестовой БД поднимался только для прохода оркестратора в Chromium (`48-VALIDATION.md:168`).

**Решение пользователя (2026-12-09).** Поправить чек-лист. Раздел «Подготовка сервера» в `00-START.md` переписан так:
- проверка идёт на отдельном экземпляре: `portable.zip` распаковывается в новую папку, `setup.exe` запрещён;
- в новую папку копируются БД с `-wal`/`-shm`, конфиг, ключ, сертификат и `attachments`, рабочая папка не меняется;
- **до первого запуска** проверяется, что `[paths] db_path`, `attachments_path`, `[server] cert_path`, `key_path` в скопированном конфиге пустые или ведут в новую папку. Это нужно, потому что `PathsConfig` (`crates/trackly-infra/src/config.rs:79-91`) позволяет абсолютный путь к рабочей БД;
- после проверки рабочий Trackly снова запускается из прежней папки на прежней версии.

Всё, что меняется в проверке (чаты, отключённая учётка, назначенные версии Link), остаётся в копии. **Статус: closed.**

---

## Реестр угроз

Сокращения:
- `im` = `crates/trackly-core/src/domain/im.rs`
- `ops` = `crates/trackly-infra/src/repos/im_ops.rs`
- `sql` = `crates/trackly-infra/src/repos/im_sqlite.rs`
- `svc` = `crates/trackly-app/src/services/im_service.rs`
- `hub` = `crates/trackly-app/src/services/im_hub.rs`
- `http` = `crates/trackly-app/src/http/im.rs`
- `at/` = `crates/trackly-app/tests/`
- `ch/` = `packages/chat/src/`
- `ld/` = `packages/link-design/src/`
- `us/` = `ui/scripts/`
- `ll` = `link-ui/scripts/check-link-layout.mjs`

Гейт `us/check-*.mjs` означает пару «`--selftest` + прогон» в `pnpm lint`.

### Планы 01–08 (сервер)

| Threat ID | Кат. | Компонент | Решение | Доказательство | Статус |
|-----------|------|-----------|---------|----------------|--------|
| T-48-01-01 | S | normalize_room_title | mitigate | `im:118-149`: `is_invisible_title_char`, отказ, если нет ни одного видимого символа. Вызов `ops:168`. Тесты `im.rs::room_title_rejects_invisible_only` (цикл по каждому коду набора), `at/im_text_hygiene.rs::invisible_room_titles_are_rejected` | closed |
| T-48-01-02 | T | ветка `text` в send_request | mitigate | `svc:337-343`: `is_spoofing_char` вычищается до проверок длины и `validate_doc`, в БД идёт очищенный `body_doc_json`. Тесты `bidi_control_is_stripped_from_pasted_text`, `text_of_only_spoofing_chars_is_rejected` | closed |
| T-48-01-03 | R | ADR и код | mitigate | `docs/adr/0003-chat-model-fts-delivery.md`: «независимо от» стоит на строках 65 и 99, `rev <= cursor` встречается 0 раз. Контракт Фазы 48 и `im_state_changed` описан на строках 107-114 | closed |
| T-48-02-01 | T | advance_read_on | mitigate | `ops:532-574`: `MAX(last_read_seq, MIN(?3, last_seq))` в SQL, вышедший не меняется. Тесты `at/im_read.rs::mark_read_is_monotonic_and_idempotent`, `mark_read_clamps_to_last_seq` | closed |
| T-48-02-02 | E | link_user_prefs | mitigate | `migrations/V065__im_client_state.sql:17-22` CHECK `direction IN ('A','B','V')`, `icon BETWEEN 1 AND 3`. Белый список `ops:646-668`. `user_id` берётся только из `caller` (`svc:889-891`) | closed |
| T-48-02-04 | T | hidden_at_utc | mitigate | `ops:682-693`: `AND left_at_utc IS NOT NULL`. Сброс при возврате: `sql:259-261` `hidden_at_utc = NULL`. Тесты `at/im_hide.rs::hide_active_member_is_400_and_stranger_is_404`, `rejoin_resets_hide` | closed |
| T-48-02-03 | I | im_drafts | accept | AR-01 | closed |
| T-48-03-01 | I | conversationIds | mitigate | `svc:1296-1300` фильтр с `take(MAX_CURSORS)`. Список строится от членства (`svc:1309`), чужие id не попадают в выдачу. Тест `at/im_unread.rs::sync_conversation_ids_ignores_foreign_conversation` | closed |
| T-48-03-02 | I | authorFullName / memberNames | mitigate | `svc:106-142`: `member_names` только для комнаты и только для невышедшего. Имя превью берётся от `last` в окне (`svc:1393-1396`). Имена авторов — только для сообщений окна (`svc:84-94`). `to_dto` отдаёт имя только для `kind == "text"` (`svc:76-80`) | closed |
| T-48-03-03 | D | conversationIds | mitigate | `svc:40` `MAX_CURSORS = 500`, `svc:1300` `take(MAX_CURSORS)` | closed |
| T-48-04-01 | E | im_mark_read | mitigate | `svc:1117` `require_active_caller_on` первым в замыкании писателя. Нечлен получает NotFound (`svc:1125-1129`). Гейт `at/im_caller_active_gate.rs`: в `CALLER_FNS` есть `mark_read`, TOTAL 20 / CHECKED 19, подключён в `suites/gates.rs:50`. Тест `mark_read_non_member_is_404_without_session_401_without_user_403` | closed |
| T-48-04-02 | T | курсор | mitigate | то же, что T-48-02-01 | closed |
| T-48-04-03 | I | im_state_changed | mitigate | `hub:22-27` — только `conversation_id` и `scope`. Адресаты: сам вызывающий и собеседник диалога (`svc:1132-1137`). Тест `at/im_ws_fanout.rs::im_state_changed_reaches_self_everywhere_and_peer_only` | closed |
| T-48-04-04 | D | шторм отметок | mitigate | Сервер публикует только при `advanced` (`svc:1143`). Клиентский дебаунс — см. T-48-14-02 | closed |
| T-48-05-01 | I | IDOR по conversationId | mitigate | `svc:1247-1253`: членство проверяется до чтения, нечлен получает NotFound. Тест `at/im_history.rs::im_history_non_member_is_404_and_no_session_is_401` | closed |
| T-48-05-02 | I | окно видимости | mitigate | `sql` `history_range_on`: `lo.max(w.lo_seq)`, `w.hi_seq.min(hi)` и `seq >= ?2 AND seq <= ?3` в SQL. Тесты `im_history_respects_visible_from_seq`, `left_member_last_page_ends_at_left_seq` | closed |
| T-48-05-03 | D | limit | mitigate | `sql` `history_page_on`: `limit.clamp(1, HISTORY_PAGE_MAX=200)`. Больше одного указателя — 400 (`svc:1228-1238`). Тесты `im_history_limit_is_clamped`, `im_history_two_pointers_is_400` | closed |
| T-48-06-01 | I | left_view_page_on | mitigate | `sql:1159-1177` требует `hi_seq`. Все указатели идут через `history_range_on` с `seq <= hi`. Тест `left_member_pointers_never_cross_left_seq` | closed |
| T-48-06-02 | I | снимок ревизии | mitigate | `history_page_on` -> `left_effective_on`: снимок на `left_seq`, без снимка — надгробие. Тест `left_member_sees_snapshot_or_tombstone_of_edited_message` | closed |
| T-48-06-03 | E | выбор ветки | mitigate | `svc:1255-1266`: ветку выбирают `left_at_utc` и `left_seq` строки участника, а не запрос. Вышедший без `left_seq` получает Forbidden (IN-02, `9e4a6071`) | closed |
| T-48-07-01 | I | im_draft_list | mitigate | `ops` `list_drafts_on`: `WHERE user_id = ?1`. В запросе нет полей (`http` `handler_draft_list`), `user_id` берётся из `session_identity`. Тест `at/im_drafts.rs::im_drafts_other_users_are_invisible` | closed |
| T-48-07-02 | I | кадр im_state_changed | mitigate | `hub:22-27` без тела. Тест `im_draft_put_signals_author_places_only_without_body` | closed |
| T-48-07-03 | T | im_draft_put | mitigate | `svc:977-983`: формат только `text`, не больше `IM_MAX_TEXT_CHARS`. Членство и `can_post_in` проверяются внутри писателя (`svc:994-1023`). Тесты `im_drafts_bad_format_and_too_long_are_400`, `im_drafts_foreign_conversation_is_404`, `im_drafts_left_member_is_forbidden_and_not_listed` | closed |
| T-48-07-04 | D | частые put | accept | AR-02 | closed |
| T-48-08-01 | S | link_prefs_set | mitigate | В `LinkPrefsSetRequestDto` (`crates/trackly-app/src/dto/im.rs:289-297`) поля `userId` нет. Тест `at/link_prefs.rs::link_prefs_are_per_user_and_user_id_in_body_is_ignored` | closed |
| T-48-08-02 | T | direction, icon | mitigate | Белый список в `ops:653-662` и CHECK V065. Тест `link_prefs_set_rejects_values_outside_whitelist` | closed |
| T-48-08-04 | E | im_hide | mitigate | `svc:932` `require_active_caller_on` первым. Нечлен получает NotFound (`svc:933-938`), действующий участник — 400 (`svc:939-944`). Тесты `at/im_hide.rs::hide_active_member_is_400_and_stranger_is_404`, `hide_requires_session_and_user_id` | closed |
| T-48-08-03 | I | сигнал prefs | mitigate | `svc:907-915` публикует только `&[user_id]`. Тест `at/im_ws_fanout.rs::prefs_and_hide_signal_owner_only` | closed |

### Планы 09–13 (ДС Link, политики)

| Threat ID | Кат. | Компонент | Решение | Доказательство | Статус |
|-----------|------|-----------|---------|----------------|--------|
| T-48-09-01 | T | прототип / APPROVAL | mitigate | Два коммита: `04979dd0` (правка) -> `d28e1015` (sha256). `scripts/check-prototype.mjs --approval` сверяет sha256 с файлом и с коммитом из строки «Коммит прототипа». Прогон аудитора: PASS. Подключено в `ci-fast.yml:58`. Последний коммит `rubezh-1.html` — `dc5d7a7b` (Фаза 46) | closed |
| T-48-09-02 | I | тексты спеки | mitigate | `check-prototype.mjs --privacy` (`ci-fast.yml:60`) и `check-privacy --hashes` (`ci-fast.yml:31`, `.githooks/pre-commit:31`). Прогон аудитора: оба PASS | closed |
| T-48-10-01 | T | tokens.scss | mitigate | Генератор `scripts/gen-lk-tokens.mjs`. Гейт паритета `us/check-lk-tokens.mjs` с мутантами в `pnpm lint`. Прогон аудитора: selftest и run = 0 | closed |
| T-48-10-02 | I | токены на :root | mitigate | `us/check-lk-tokens.mjs:90-91` запрещает правило вне `.lk-root` и `:root/html/body`, мутант «токен на :root». Второй эшелон: `us/check-lk-island.mjs:87` [B] | closed |
| T-48-11-01 | T | глобальный CSS | mitigate | `ld/styles/island.scss:2-30` перекрывает `focus-visible` и скроллбар. `us/check-lk-island.mjs` [A]-[D], `us/check-workspace-boundaries.mjs:204-212` [B7]. Прогон аудитора: 0 | closed |
| T-48-11-02 | I | модалки вне острова | mitigate | `us/check-lk-island.mjs:96-99` [E] запрещает append в `document.body` (скан `ld/` и `ch/`). `ld/portal.ts` и `ld/LkModal.svelte:33-37` монтируют в `closest('.lk-root')` | closed |
| T-48-11-03 | T | зависимости | accept | AR-03 | closed |
| T-48-12-01 | T | Avatar, подписи | mitigate | `{@html` в `ch/`, `ld/`, `link-ui/src` нет (греп аудитора). Постоянные гейты: `us/check-lk-avatar.mjs:81-82` [S2] (`ld/`), `us/check-chat-search.mjs:167,174-181` [C1] (все `ch/components/*.svelte`), `ll` [L4] | closed |
| T-48-12-02 | I | LkModal в body | mitigate | `ld/LkModal.svelte:33-37,81` `use:mountInIsland`; гейт [E] | closed |
| T-48-13-01 | T | превью и подписи | mitigate | Политики `ch/policies/preview.ts` возвращают строки. Рендер — см. T-48-12-01 | closed |
| T-48-13-02 | S | название комнаты | mitigate | Зеркало `ch/policies/roomTitle.ts`. `us/check-chat-search.mjs:20-21,37-38,111` [T2] сверяет `INVISIBLE_RANGES` / `SPOOFING_RANGES` с Rust-исходниками; мутанты «набор … расходится с сервером» | closed |
| T-48-13-03 | I | chat -> transport | mitigate | В `ch/` нет `fetch(`, `WebSocket`, `XMLHttpRequest`, `@tauri-apps`. Импорты `@trackly/transport` — только `errors`, `sendWithRetry`, подписка `ws`. Сеть идёт через `getChatHost().call`. Гейты [B7] и `us/check-chat-section.mjs` [S5]/[C1] | closed |

### Планы 14–23 (сторы и компоненты чата)

| Threat ID | Кат. | Компонент | Решение | Доказательство | Статус |
|-----------|------|-----------|---------|----------------|--------|
| T-48-14-01 | R | ложное «прочитано» | mitigate | `ch/policies/readDecision.ts:24-31`: порог 0.6, удержание 300 мс, `visible && focused`. Источник: `ch/readObserver.ts:84-86` (`visibilityState`, `hasFocus`). `us/check-chat-read-policy.mjs:95-165` — 11 мутантов | closed |
| T-48-14-02 | D | шторм отметок | mitigate | `READ_DEBOUNCE_MS = 500`, `nextReadMark` монотонна (`readDecision.ts:9,34-36`). Мутанты «дебаунс 500 -> 0», «курсор откатывается назад» | closed |
| T-48-14-03 | T | ключи элементов ленты | accept | AR-04 | closed |
| T-48-15-01 | I | список после смены пользователя | mitigate | `ch/stores/conversations.svelte.ts:39` `registerUserScopedReset`. `us/check-user-scoped-reset.mjs` [A] сканирует `packages/*/src` (`_roots.mjs`). Мутант `check-chat-realtime.mjs:265` «пропуск сброса». Прогон аудитора: OK | closed |
| T-48-15-02 | T | форма кадра / ответа | mitigate | `conversations.svelte.ts:54-56,82` `isConversation` + `Array.isArray(conv) && conv.every(...)`. Не-массив возвращает, не затирая данные | closed |
| T-48-15-03 | D | шторм сигналов | mitigate | `REFRESH_DEBOUNCE_MS = 500`, `REFRESH_MAX_WAIT_MS = 2000` (IN-06), токен `conversations.svelte.ts:77-88`. Гейт `check-chat-realtime` R9 | closed |
| T-48-16-01 | I | лента после смены пользователя | mitigate | `ch/stores/messages.svelte.ts:82` `registerUserScopedReset`. Мутант `us/check-chat-messages.mjs:592` | closed |
| T-48-16-02 | T | гонка ответов | mitigate | `messages.svelte.ts:42-44,137-147,178-212`: `token` и поколение окна `gen` отбрасывают ответ чужой беседы и устаревшего окна | closed |
| T-48-16-03 | D | рост ленты | mitigate | `ch/policies/merge.ts:5` `FEED_CEILING = 500`, `messages.svelte.ts:106` `trimToCeiling`. `check-chat-messages` [M3]/[S6] | closed |
| T-48-16-04 | T | тексты сообщений | mitigate | см. T-48-12-01 ([C1] покрывает `MessageGroup.svelte`, `SystemRow.svelte`) | closed |
| T-48-17-01 | R | ложное «прочитано» | mitigate | см. T-48-14-01. Использование: `ch/stores/readTracker.svelte.ts:139`. Живая проверка Плана 33 отложена (см. T-48-33-03); защита держится кодом и мутантами | closed |
| T-48-17-02 | D | шторм im_mark_read | mitigate | см. T-48-14-02 и T-48-04-04 | closed |
| T-48-17-03 | I | состояние после выхода | mitigate | `readTracker.svelte.ts:70` `registerUserScopedReset`. Мутант `check-chat-read-tracker.mjs:400` | closed |
| T-48-18-01 | I | копии на общем ПК | mitigate | `ch/storage.ts`: ключи `trackly:chat:{draft,pending}:{userId}`. `noteUser` стирает копии прежнего владельца, `releaseUser` стирает их при входе другого, `forgetLocalUser` — при явном выходе. Вызовы: `ui/src/features/layout/Sidebar.svelte:42`, `EmployeeLayout.svelte:153`. `us/check-chat-shell.mjs` L6 + мутанты «выход не стирает копии». `check-chat-drafts` мутанты «копии не стираются при смене пользователя», «стирание по текущему id вместо запомненного». Замечание 1 | closed |
| T-48-18-02 | T | эхо сигнала затирает ввод | mitigate | `check-chat-drafts.mjs:471` мутант «чужая версия вталкивается в редактор (D-02)» | closed |
| T-48-18-03 | I | текст черновика по сокету | mitigate | `hub:22-27` без тела. Клиент перечитывает через `im_draft_list` | closed |
| T-48-19-01 | T | дубль при повторе | mitigate | `ch/stores/pending.svelte.ts:212-247`: один `clientMsgId` на все попытки `sendWithRetry`, сверка по `clientMsgId` через `im_history`. Мутанты `check-chat-send.mjs:499,582` («новый clientMsgId на попытку»), `check-chat-pending.mjs:323-434` | closed |
| T-48-19-02 | I | pending на общем ПК | mitigate | `pendingKey(userId)` и `registerUserScopedReset` (`pending.svelte.ts:91`). Сессия проверяется перед каждой попыткой (`:216,224`, CR-04). Мутанты `check-chat-send.mjs:617,631,638` | closed |
| T-48-19-03 | S | 401 как сбой сети | mitigate | `ch/policies/sendPolicy.ts:46-54`: `isRetryableForChat` = `isNetworkFailure`, то есть `NETWORK_ERROR`, 502, 503 и 504 (`packages/transport/src/sendWithRetry.ts:14-18`). 401 не повторяется, вызывается `host.onUnauthorized` (`pending.svelte.ts:246`). Мутант «401 без хука» | closed |
| T-48-20-01 | T | названия и превью | mitigate | см. T-48-12-01 | closed |
| T-48-20-02 | D | поиск людей | mitigate | `ch/stores/peopleSearch.svelte.ts:11-14,84-91`: 250 мс, лимит 20 (в выборе людей 50 после IN-04), токен `:58,68`. Сервер ограничивает лимит диапазоном 1..=50 (`svc:596-597`) | closed |
| T-48-20-03 | I | поиск после смены пользователя | mitigate | `peopleSearch.svelte.ts:44` `registerUserScopedReset(clearAll)`. Мутант `check-chat-search.mjs:394` | closed |
| T-48-21-01 | S | невидимое название | mitigate | Клиент: `newChat.ts` и `roomTitle.ts` + [T2]. Сервер: T-48-01-01 | closed |
| T-48-21-02 | T | двойной щелчок | mitigate | `ch/components/NewChatModal.svelte:29,49-66`: `if (busy …) return`, `loading={busy}` | closed |
| T-48-21-03 | E | себя / чужие id | mitigate | `NewChatModal.svelte:31` и `ch/policies/newChat.ts:27` исключают `meId`. Состав проверяет сервер (Фаза 47, T-47-24/T-47-25) | closed |
| T-48-22-01 | T | MessageGroup, SystemRow | mitigate | [C1] в `check-chat-search` сканирует все `ch/components/*.svelte`. `{@html` нет | closed |
| T-48-22-02 | D | бесконечная подгрузка | mitigate | `messages.svelte.ts:174-175`: при `busy`, `loading` или `!hasOlder` возврат. Потолок 500 | closed |
| T-48-22-03 | I | ✓✓ раскрывает прочтение | accept | AR-05 | closed |
| T-48-23-01 | T | Enter при IME | mitigate | `ch/policies/composerKeys.ts:20` `isComposing \|\| keyCode === 229` -> `none`. Мутант `check-chat-send.mjs:651` | closed |
| T-48-23-02 | D | гигантский текст | mitigate | `composerKeys.ts:5,27` `COMPOSER_MAX_CHARS = 20000`, равно `IM_MAX_TEXT_CHARS` (`im:84`). Сервер проверяет сам (`svc:347`) | closed |
| T-48-23-03 | I | ввод после выхода | mitigate | `Composer.svelte:28-31` хранит только ссылку на элемент, значение берёт из `chatDrafts.editorValue`. `drafts.svelte.ts:95-98` сбрасывает его по `registerUserScopedReset` | closed |

### Планы 24–33 (оболочки, Link, закрытие)

| Threat ID | Кат. | Компонент | Решение | Доказательство | Статус |
|-----------|------|-----------|---------|----------------|--------|
| T-48-24-01 | I | десктопный «Администратор» | mitigate | `ui/src/features/chat/chatBadge.svelte.ts:15` `if (isTauri …) return`. `ui/src/routes.ts:37` в десктопе отдаёт NotFound. Сервер: `caller.user_id` равен None -> Forbidden (`svc:868,889`). Тест `link_prefs_forbidden_without_user_id`. Tauri-близнецов `im_*` нет (`http:5`). Замечание 2 | closed |
| T-48-24-02 | T | выбор направления в браузере | mitigate | `ChatScreen.svelte:21-22,44`: только `link_prefs_get` -> `normalizePrefs` (`ld/prefs.ts:19-26`), выбора в UI нет | closed |
| T-48-24-03 | I | данные прошлого пользователя | mitigate | `host.userId()` + `rememberedId` / `OWNER_KEY` в `ch/storage.ts`. Мутант «стирание по текущему id вместо запомненного» | closed |
| T-48-25-01 | I | пункт «Чат» в десктопе | mitigate | `ui/src/features/layout/sidebar-config.ts:50`, `routes.ts:37`, `EmployeeLayout.svelte:187`. `us/check-chat-section.mjs` [S3]/[S4] | closed |
| T-48-25-02 | E | маршрут без роли | accept | AR-06 | closed |
| T-48-26-01 | E | команды чата сотрудника | mitigate | `at/role_endpoint_matrix.rs:6554` `employee_ui_commands()` содержит `im_*` и `link_prefs_*`. `us/check-chat-section.mjs` [C1]-[C3]: литералы `host.call` ⊆ фикстура ⊆ `employee_ui_commands()` | closed |
| T-48-26-02 | R | вакуумный гейт | mitigate | `check-chat-section.mjs` отдельно разбирает `getChatHost().call` (шапка `:3-5`), `--selftest` с мутантами реальных исходников в `pnpm lint` | closed |
| T-48-27-01 | I | link_info в диагностике | accept | AR-07 | closed |
| T-48-27-02 | T | событие link-open-about | mitigate | `crates/link-app/src/runtime.rs:476` `emit("link-open-about", ())` без полезной нагрузки. `link-ui/src/App.svelte:31` только открывает модалку. `crates/link-app/capabilities/main.json` не менялся с `c14fd054` (2026-11-26); [L3] в `ll` | closed |
| T-48-28-01 | I | диагностика в буфер | mitigate | `link-ui/src/lib/linkInfo.ts:31-40`: версия, WebView2, папка программы, сервер, компьютер. [L7] в `ll` исполняет `formatDiagnostics` и сверяет текст. Копирование только по кнопке: `AboutModal.svelte:37` | closed |
| T-48-28-02 | T | сеть в webview | mitigate | `ll:304` [L4]. Прогон аудитора `check-link-layout`: PASS, 235 признаков | closed |
| T-48-28-03 | E | права webview | mitigate | `ll` [L3]: ровно три permission. Файл не менялся в фазе | closed |
| T-48-29-01 | I | поле пароля | mitigate | `link-ui/src/components/LoginScreen.svelte:207-214`: `type="password"`, `autocomplete="current-password"`. До `4a602798` атрибуты были те же. Проброс через `Field.svelte` -> `LkInput.svelte:38-40` (`{type}`, `...rest`). Замечание 3 | closed |
| T-48-29-02 | S | принятие недоверенного сертификата | mitigate | `ll:293-295` [L6] запрещает «Доверять» во всём `link-ui/src` | closed |
| T-48-29-03 | T | сеть из webview | mitigate | [L4], см. T-48-28-02 | closed |
| T-48-30-01 | T | значения от сервера | mitigate | Rust: `crates/link-app/src/commands.rs:168-178` `normalize_prefs`, вызов `:186`. Webview: `link-ui/src/lib/linkPrefs.ts:28` `normalizePrefs` | closed |
| T-48-30-02 | E | расширение прав webview | mitigate | [L3] и [L4]. Чтение настройки идёт только в Rust (`commands.rs:181-189`) | closed |
| T-48-30-03 | I | ошибки чтения | accept | AR-08 | closed |
| T-48-31-01 | E | выход / закрепление чужой беседы | mitigate | `svc:750` -> `ops` `leave_on`: нечлен получает NotFound (`ops:406-414`). `pin`: `svc:844-845` NotFound | closed |
| T-48-31-02 | T | случайный выход | mitigate | `ch/components/ConversationMenu.svelte:105-112` `LkConfirm`. `ld/LkConfirm.svelte:30-35` ставит фокус на «Отмена», Esc = «Отмена» | closed |
| T-48-31-03 | T | меню вне острова | mitigate | `ld/LkMenu.svelte:3,122` `use:mountInIsland` -> `ld/portal.ts` `closest('.lk-root')`. Гейт [E] | closed |
| T-48-32-01 | E | управление составом | mitigate | `ch/policies/memberActions.ts:35-54`: действия только у Автора, без себя и не в замороженной беседе. Мутанты `us/check-chat-menu.mjs:153-174`. Барьер — `require_author_on` Фазы 47 (T-47-24) | closed |
| T-48-32-02 | T | случайное исключение | mitigate | `MembersPanel.svelte:6,13` `LkConfirm` + `removeConfirm`; фокус на «Отмена» | closed |
| T-48-32-03 | I | состав вышедшему | mitigate | Клиент: `ChatShell.svelte:140-142` `canShowMembers` при `readOnlyReason !== 'left'`. Сервер: `svc:803-811` нечлен получает NotFound, вышедший — Forbidden | closed |
| T-48-33-01 | I | стенд, чек-лист, VALIDATION | mitigate | `check-privacy --hashes`: прогон аудитора PASS. В `48-33-SUMMARY.md`, `48-HUMAN-UAT.md`, `48-VALIDATION.md`, `48-VERIFICATION.md` нет паролей и учётных данных (греп аудитора) | closed |
| T-48-33-02 | R | человеческое одобрение | mitigate | `48-33-SUMMARY.md` status `deferred`, решение «отсрочка, а не одобрение». `48-HUMAN-UAT.md` пункты 1–17 ⏳. VERIFICATION `human_needed` | closed |
| T-48-33-03 | I | живая проверка на реальных данных | mitigate | `00-START.md`, «Подготовка сервера», пп. 0.1–0.5: отдельный экземпляр с копией БД, проверка путей конфига до запуска. Закрыта после аудита правкой чек-листа, см. «Закрытые после аудита» | closed |

---

## Принятые риски

| Risk ID | Threat Ref | Обоснование (из плана) | Принято | Дата |
|---------|------------|------------------------|---------|------|
| AR-01 | T-48-02-03 | `im_drafts` читается только по `user_id`. Изоляцию обеспечивают сервисы Планов 07/08 (проверено: T-48-07-01) | план 48-02 | 2026-12-09 |
| AR-02 | T-48-07-04 | Частые `im_draft_put`: на клиенте дебаунс 500 мс, на пару одна строка, она перезаписывается | план 48-07 | 2026-12-09 |
| AR-03 | T-48-11-03 | Зависимости острова — только workspace-пакеты, внешних нет. Проверено по `packages/chat/package.json` | план 48-11 | 2026-12-09 |
| AR-04 | T-48-14-03 | Ключи элементов ленты строятся только из id и времени, не из текста. После WR-17 ключ разделителя дня включает id сообщения | план 48-14 | 2026-12-09 |
| AR-05 | T-48-22-03 | ✓✓ видит только собеседник в диалоге. Поимённых отметок в комнатах нет (MOP-05 — Фаза 50) | план 48-22 | 2026-12-09 |
| AR-06 | T-48-25-02 | Маршрут `/chat` открыт любой роли. Барьер — серверная авторизация по членству в беседе | план 48-25 | 2026-12-09 |
| AR-07 | T-48-27-01 | `computer` и `install_path` в диагностике — данные собственного ПК пользователя. Он копирует их сознательно, других путей профиля нет | план 48-27 | 2026-12-09 |
| AR-08 | T-48-30-03 | Ошибка чтения оформления не показывается и не журналируется, берутся умолчания (`commands.rs:180-189`) | план 48-30 | 2026-12-09 |

---

## Замечания (не открывают угрозу)

1. **T-48-18-01, WR-12.** После отзыва сессии (401) локальные копии остаются в `localStorage` до явного выхода или до входа другого пользователя: `noteUser` / `releaseUser` стирают их по запомненному владельцу. Это объявленное поведение, оно закреплено мутантами «отзыв сессии стирает копии (WR-12)» и «вход другого не стирает копии прежнего». Если на общем ПК сессию отозвали и браузер закрыли без выхода, следующий пользователь сотрёт копии при входе. Кто-то, кто открывает `localStorage` без входа, их увидит. Так задумано, и плану это не противоречит.
2. **T-48-24-01 / T-48-25-01.** В `employeeRoutes` (`ui/src/routes.ts:50`) `/chat` ведёт на `ChatScreen` без проверки `isTauri`. В десктопе это недостижимо: `desktop_identity` (`crates/trackly-app/src/services/auth.rs:2328`) всегда даёт администратора, поэтому выбирается таблица `routes` с NotFound. Tauri-команд `im_*` нет.
3. **T-48-29-01.** Атрибуты поля пароля верны и не менялись, но постоянный гейт их не держит: фикстура `link-ui/scripts/fixtures/screen-texts.json` проверяет строки, а не `type` и `autocomplete`.
4. **Ревью.** Все CR и WR из `48-REVIEW.md` исправлены (`48-REVIEW-FIX.md`). Пропущены IN-03 (текст) и серверная часть IN-04 (контракт поиска), к угрозам реестра они не относятся. CR-04 (отправка от имени следующего пользователя) закрыт кодом `pending.svelte.ts:216,224` и мутантами `check-chat-send.mjs:631,638`.

## Неучтённые флаги

Нет. `## Threat Flags` есть только в `48-16-SUMMARY.md`, и там написано «Нет новых поверхностей».

---

## Журнал аудита

| Дата | Угроз | Закрыто | Открыто | Кто |
|------|-------|---------|---------|-----|
| 2026-12-09 | 98 | 97 | 1 (T-48-33-03, low) | gsd-security-auditor |
| 2026-12-09 | 98 | 98 | 0 | оркестратор: T-48-33-03 закрыта правкой `00-START.md` по решению пользователя |

Прогоны аудитора на HEAD `12656029`:
- `check-prototype --approval` / `--privacy`: PASS.
- `check-privacy --hashes`: 0.
- `link-ui check-link-layout`: PASS, 235 признаков.
- `--selftest` и прогон, все с кодом 0: `check-lk-tokens`, `check-lk-island`, `check-lk-avatar`, `check-chat-search`, `check-chat-read-policy`, `check-chat-drafts`, `check-chat-send`, `check-chat-pending`, `check-chat-messages`, `check-chat-menu`, `check-chat-section`, `check-chat-shell`, `check-workspace-boundaries`, `check-user-scoped-reset`.
- Cargo не запускался. Тесты найдены по имени и проверено, что они подключены в suite-бинарники. Сплошной прогон — `48-VALIDATION.md` (План 33, Task 1).

---

## Подпись

- [x] У всех угроз есть решение (mitigate / accept)
- [x] Принятые риски внесены в журнал
- [x] `threats_open: 0`
- [x] `status: verified`

**Одобрение:** verified 2026-12-09.
