---
phase: 55
slug: conversation-kinds-access
status: verified
threats_open: 0
asvs_level: 1
created: 2026-12-27
---

# Фаза 55: безопасность

> Контракт безопасности фазы: реестр угроз, принятые риски, журнал аудита.
> Реестр составлен при планировании (`register_authored_at_plan_time: true`), 14 планов, 34 угрозы.
> В `## Threat Flags` ни одного SUMMARY находок нет.

---

## Границы доверия

| Граница | Описание | Что пересекает |
|---------|----------|----------------|
| роль и id вызывающего -> правило доступа | решение принимается по данным сервера (`users`), не по сессии клиента | роль, активность учётной записи |
| старая БД пользователя -> схема V075 | необратимая перестройка `im_conversations` при обновлении | все строки `im_%`, `chat_%`, `attachments` |
| значение `kind` из БД -> политика вида | неизвестное значение не должно читаться как комната | тип беседы |
| HTTP / Tauri invoke -> `im_*`, `chat_*`, вложения | id беседы, сообщения, заявки и вложения недоверенны | содержимое переписки и файлы |
| Администратор -> расследование | расширенные права только для модерируемых видов | переписка диалогов и комнат |
| сервер -> WS-клиент, долгоживущий сокет | событие получает только тот, кому оно положено; права меняются при открытом соединении | id заявок, роль |
| клиент -> сервер | UI лишь отражает права, решает сервер | роль в `authStore` |
| копия живой БД и отчёты -> публичный репозиторий | персональные данные не попадают в `.planning/` | ФИО, реквизиты |

---

## Реестр угроз

| ID | Кат. | Компонент | Решение | Мера и доказательство | Статус |
|----|------|-----------|---------|-----------------------|--------|
| T-55-01 | E | `ConversationKind` | mitigate | `PartialEq` не выводится (`trackly-core/src/domain/im.rs:59-65`), все политики (`is_listed`, `is_moderated`, `has_members`, `allows_forward`, `allows_personal_pin`, `allows_mentions`) написаны как `match` без `_` (`im.rs:73-158`). Остаточный риск R-1 | closed |
| T-55-02 | I | `request_chat_can_access` | mitigate | `trackly-core/src/domain/chat.rs:47-59`: для Employee стоит `user_id.is_some_and(...)`, то есть fail-closed. Таблица истинности `request_chat_access_truth_table` (`chat.rs:146-169`) перебирает `user_id ∈ {Some, None}` | closed |
| T-55-03 | T | перестройка с DROP (V075) | mitigate | `migrations/V075__im_conversation_kinds.sql`. Тесты в `trackly-infra/tests/im_kinds_migration.rs`: `v075_existing_rows_survive_column_for_column` (:171) построчно сверяет дампы всех `im_%`, `chat_%` и `attachments` (:38-80); `v075_no_table_references_im_conversations` (:266) проверяет `pragma_foreign_key_check` и отсутствие `REFERENCES im_conversations` | closed |
| T-55-04 | I | переиспользование id беседы | mitigate | V075 переносит `main.sqlite_sequence` с явной схемой `main`. Тесты `v075_deleted_max_id_is_not_reused` (:217) и `..._on_the_same_connection` (:225) проверяют, что следующий id больше удалённого максимума | closed |
| T-55-05 | D | незавершённая миграция | accept | Refinery 0.9 выполняет каждую миграцию одной транзакцией (`trackly-infra/src/db/migrations.rs:285`). См. журнал принятых рисков, AR-55-01 | closed |
| T-55-06 | E | `message_pin`, `room_row_on`, `require_author_on` | mitigate | Явные ветки для всех четырёх видов: `im_service.rs:1503-1510` (`message_pin`), `im_ops.rs:521-527` (`room_row_on`), `im_ops.rs:141-153` (`require_author_on`, доступ проверяется раньше вида) | closed |
| T-55-07 | T | `map_conv` | mitigate | `im_sqlite.rs:178-192`: `conv_kind_at` на неизвестном значении возвращает `FromSqlConversionFailure`, значения по умолчанию нет. Тест `im_repo.rs:494` `unknown_conversation_kind_is_read_error` | closed |
| T-55-08 | E | остаточная строка `im_members` | mitigate | `access_on` (`im_access.rs:123-147`) для Request уходит в `request_access_on` до `member_row_on`, Announcement сразу получает `None`. SQL-фильтры `c.kind IN ('dialog','room')` (`im_sqlite.rs:1181,1246,1622,2402`; `im_ops.rs:2213,2358`). Пробы: `stray_member_row_grants_nothing_outside_dialog_and_room` (`trackly-infra/tests/im_access.rs:222`), `stray_member_row_is_listed_only_by_kind_policy` (:408) и подброшенная строка в `assert_same_as_missing` (`trackly-app/tests/im_conv_access.rs:235`) | closed |
| T-55-09 | E | устаревшая роль в сессии | mitigate | `active_role_on` (`im_access.rs:69-80`) читает роль из `users WHERE is_active = 1 AND deleted_at_utc IS NULL`. Тест `request_access_follows_current_role_and_account_state` (`trackly-infra/tests/im_access.rs:147`) | closed |
| T-55-10 | I | `recipients_on` | mitigate | `im_access.rs:184-222` применяет тот же `request_parent_on` и `request_chat_can_access`. Парный тест `request_recipients_are_active_staff_author_and_participants` (:294) проверяет, что у каждого получателя есть доступ и посторонний получателем не становится | closed |
| T-55-11 | T | запись в `im_reader_state` | mitigate | `advance_reader_state_on` (`im_ops.rs:844-866`) и `mute_set_on` (`im_ops.rs:1254-1280`) вызывают `access_on` внутри операции. Тест `personal_state_is_refused_without_access` (`trackly-infra/tests/im_access.rs:533`) | closed |
| T-55-12 | I | IDOR history/message_info/send | mitigate | `require_access_on` (`im_service.rs:792-800`) на беседу без доступа отвечает `NotFound` с entity пути. `assert_same_as_missing` (`im_conv_access.rs:235-256`) сравнивает ответы по 9 маршрутам с ответами после удаления строки беседы | closed |
| T-55-13 | T | отзыв между проверкой и записью | mitigate | `require_access_on` вызывается внутри `self.writer.execute(...)` в send (:918/923), edit (:1098/1102), delete (:1205/1209), react (:1273/1277), message_pin (:1491/1495), forward (:1567/1576,1606), mark_read (:2607/2612), mute, hide, pin, draft_put, reactions_seen, mentions_seen | closed |
| T-55-14 | I | пересылка из беседы заявки наружу | mitigate | `im_service.rs:1576-1579` и `:1606-1609`: `allows_forward()` проверяется у источника и у цели. Тест `request_kind_policy_applies_to_insiders` (`im_conv_access.rs:430`) ждёт FORBIDDEN в обе стороны | closed |
| T-55-15 | I | сигнал WS постороннему | mitigate | Получателей send/edit/delete/react/pin/forward даёт `im_access::recipients_on` (`im_service.rs:1007,1153,1219,1296,1521,1626`). Тест `removed_participant_loses_access_and_signals` (`im_conv_access.rs:372`) проверяет, что снятому участнику не уходит ни одного сигнала | closed |
| T-55-16 | I | отказ по виду раньше доступа | mitigate | Порядок «сначала доступ, потом вид»: `forward` (`im_service.rs:1575-1579`), `require_author_on` (`im_ops.rs:130-141`), `authorize_im` для ImMessage (`attachment_service.rs:250-257`). Сравнение «чужая против отсутствующей» по маршрутам состояния и состава: `state_paths_equal_missing_for_outsider` (:540), `roster_paths_equal_missing_for_outsider` (:730) | closed |
| T-55-17 | E | комнатные операции над беседой заявки | mitigate | `room_row_on` и `require_author_on` отвечают явным отказом. Тест `request_insider_gets_room_operations_refused` (`im_conv_access.rs:777`) проверяет 4xx с полем `conversationId` и неизменность `roster_snapshot` | closed |
| T-55-18 | I | 403 вместо 404 / чужой `entity` на файле | mitigate | Для Request и Announcement `no_access` (`attachment_service.rs:183-188`) отвечает NotFound пути. `as_missing_attachment` (:306-318) переписывает его на `attachment` с id вложения в `open_for_read` (:633), `delete` (:994,1004), `restore` (:1044) и `purge` (:1087). Тест `request_attachments_equal_missing_for_outsider` (`im_attachments.rs:865`) сравнивает тела через `assert_all_missing` (:835). Остаточный риск R-3 | closed |
| T-55-19 | E | админ читает announcement через расследование | mitigate | `require_moderated_on` и `moderated_conversation_on` стоят на всех путях по id в `im_moderation_service.rs`: :910, 971, 1084, 1259, 1434, 1512, 1548, 1613, 1727. Те же проверки в `open_for_moderation` (`attachment_service.rs:742`). Комнатные операции идут через `room_row_on`, списки через `MOD_CONV_FILTER` (`im_sqlite.rs:2402`) и `deleted_list_on` (`im_ops.rs:2358`). Тест `chatmod_mode_does_not_reach_request_and_announcement` (`chatmod_mode.rs:726`) | closed |
| T-55-20 | I | 403 против 404 в `chat_*` и MessageDraft | mitigate | `ChatService::load_access` (`chat_service.rs:217-227`) отвечает NotFound `request`. В `AttachmentService::authorize` доступ к MessageDraft проверяется раньше статуса и типа (`attachment_service.rs:447-456`). Тела сравниваются в `chat_http_access_by_role` (`chat_http.rs:197-208`, пять маршрутов `chat_*`). Тесты `attachments_draft_http_stranger_not_found` (`attachments_draft.rs:462`) и «посторонний на закрытой заявке получает NotFound» (`attachments_draft.rs:206-222`) | closed |
| T-55-21 | I | вложения самой заявки и `requests_get` отвечают 403 | accept | Вне чата; решение пользователя 2026-12-26 (A3), записано в `55-08-PLAN.md:54`. См. AR-55-02 | closed |
| T-55-22 | E | новый вид наследует комнатные права | mitigate | `im_kind_matrix.rs:211-217` `expected()` написан как `match kind` без `_` и проходит `ConversationKind::ALL` (:952) по настоящим HTTP-маршрутам. Остаточный риск R-1 | closed |
| T-55-23 | E | новый маршрут мимо вычислителя | mitigate | Инвентарь маршрутов строится от `src/http` (`im_kind_matrix.rs:467-531`, `every_chat_route_has_a_row_or_a_verdict` и мутант `route_inventory_is_load_bearing`). Позиционный гейт `im_access_gate.rs`: инвентарь `member_row_on` по функциям (`enclosing_fn`, :174) и мутанты `mutant_member_row_in_history_is_red` (:355) и `mutant_allowed_call_moved_to_another_fn_is_red` (:363). Остаточный риск R-4 | closed |
| T-55-24 | I | отчёт о живой проверке | mitigate | Копия БД лежала вне репозитория (`55-10-PLAN.md:51`), сейчас её нет. `55-10-SUMMARY.md` содержит только числа строк и обезличенные описания. `check-privacy.mjs` дал PASS, 0 нарушений. Эвристика `audit-artifacts-privacy.mjs` по каталогу фазы и стенду нашла 3 ФИО-подобные строки: все из вымышленного набора тестов, реальных данных нет | closed |
| T-55-25 | T | обновление рабочей dev-БД | mitigate | Процедура в `55-10-PLAN.md:51`: копия вместе с `-wal` и `-shm` при закрытом приложении. Проверено чтением в режиме `mode=ro`: рабочая dev-БД (`target/debug/trackly.db`) осталась на `user_version = 74`, V075 к ней не применялась | closed |
| T-55-26 | I | access_changed | mitigate | Видимость задана в `dto/printer.rs:572` (`identity.user_id == Some(user_id)`). Событие несёт только `userId` (`access_broadcast.rs:15-17`). Тесты `access_changed_visible_only_to_its_user` и `access_events_serialize_camel_case` (`printer.rs:948-1024`) | closed |
| T-55-27 | I | request_removed | mitigate | Событие несёт только id: `requestId`, `requestedByUserId`, `participantUserIds`. `admin_only` с пометкой `serde(skip)` не сериализуется (`printer.rs:477-489`). Видимость (`printer.rs:573-585`) повторяет `RequestStatusChanged`, а по `ad_register` событие получает только Администратор (quick-261227-1st). Тесты `request_removed_*` (`printer.rs:960-990`) и `request_removed_reaches_only_those_with_access` (`request_access_ws.rs:425`) | closed |
| T-55-28 | T | отправка из замыкания писателя | mitigate | Все 8 вызовов `send_access_changed` и `send_request_removed` стоят после `.await?` писателя и после `tx.commit()`: `auth.rs:807,861,911,2160,2277`, `request_service.rs:924,1129,1281`. Гейт `request_access_signal_gate.rs` запрещает сигнал внутри `writer.execute(...)` (:380-392), мутант `mutation_send_inside_the_writer_closure_turns_the_inventory_red` (:506). Остаточный риск R-5 | closed |
| T-55-29 | E | устаревшая роль сокета после понижения | mitigate | `AccessCheck::refresh` (`http/ws.rs:233-249`) записывает роль из `session_state` и вызывается в трёх местах: после кадра `AccessChanged` (:469-474), при `Lagged` общего канала (:479-487) и на `ping_tick` (:413-417). Тест `demoted_manager_stops_receiving_foreign_requests` (`request_access_ws.rs:242`). Остаточный риск R-6 | closed |
| T-55-30 | I | сокет заблокированного | mitigate | Сначала уходит кадр, затем `still_allowed` возвращает false и вызывается `send_revoked_close` (`ws.rs:465-474`; Link получает код 4401). Тесты `disabled_user_gets_the_signal_and_is_disconnected` (:315) и `deleted_user_gets_the_signal_and_is_disconnected` (:346) | closed |
| T-55-31 | D | чтение `session_state` на кадр | accept | Чтение идёт только по адресному `AccessChanged`, при `Lagged` и раз в `ping_interval`, а не на каждый кадр (`ws.rs:413,469,484`). См. AR-55-03 | closed |
| T-55-32 | I | карточка с данными после потери доступа | mitigate | Карточка закрывается по событию (`requestsAccess.ts` `handleAccessEvent`: `request_removed` закрывает её, `access_changed` перечитывает сессию и карточку), по FORBIDDEN и NOT_FOUND (`selectedErrorAction`) и при ресинке (`RequestsPage.svelte`, `onWsResync`: перечитываются список и выбранная заявка). Поздние ответы отбрасываются поколениями `listGeneration` и `detailGeneration` и проверкой `current()` (`RequestsPage.svelte:46-48,119-130,159-175`). `check-request-access.mjs`: OK. Остаточный риск R-7 | closed |
| T-55-33 | E | роль в authStore | accept | Роль на клиенте служит только для отображения, каждый запрос сервер проверяет сам. См. AR-55-04 | closed |
| T-55-34 | I | SUMMARY и UAT-отчёт | mitigate | Стенд `stand_chat_access.rs` засевает чистую временную БД только вымышленными учётными записями. Хэш-гейт `check-privacy.mjs` дал PASS. Эвристика по артефактам фазы нашла только имена из вымышленного тестового набора | closed |

*Статус: open · closed*
*Решение: mitigate (нужна реализация) · accept (задокументированный риск) · transfer (третья сторона)*

---

## Журнал принятых рисков

| Риск | Угроза | Обоснование | Кто принял | Дата |
|------|--------|-------------|------------|------|
| AR-55-01 | T-55-05 | V075 выполняется одной транзакцией refinery, так что при сбое откатывается целиком и полуперестроенной таблицы не остаётся. `PRAGMA user_version = 75` стоит последней строкой файла (`v075_file_ends_with_user_version`) | планировщик фазы 55 (реестр плана 55-02) | 2026-12-26 |
| AR-55-02 | T-55-21 | 404 действует только на путях чата: `chat_*`, `MessageDraft` и `im_*` через вычислитель. Собственные вложения заявки (`ParentKind::Request`) и `requests_get` отвечают постороннему 403 и тем самым выдают, что заявка существует. Решение пользователя A3. Severity low: раскрывается только факт существования id, содержимое нет. После quick-261227-1st `requests_get` по `ad_register` отвечает 403 и Менеджеру | пользователь (решение A3) | 2026-12-26 |
| AR-55-03 | T-55-31 | Одно чтение `users` на адресное событие и одно на пинг. При 20 пользователях LAN нагрузка пренебрежимо мала | планировщик фазы 55 (реестр плана 55-12) | 2026-12-26 |
| AR-55-04 | T-55-33 | `authStore.role` влияет только на то, что показывается в UI. Права проверяет сервер на каждом запросе (`access_on`, `RequestService::get`, `is_visible_to`) | планировщик фазы 55 (реестр плана 55-13) | 2026-12-26 |

---

## Остаточные риски (не блокируют, известны по ревью)

Ниже то, что объявленные меры не перекрывают целиком. Сами меры в коде есть, поэтому угрозы закрыты. Каждый пункт повторяет незакрытое предупреждение ревью.

| # | Угроза | Суть | Источник |
|---|--------|------|----------|
| R-1 | T-55-01, T-55-22 | `attachment_service.rs:223`: `matches!(access.conv.kind, ConversationKind::Request)` раскрывается в `match` с неявным `_`. Если появится новый вид, правило «у закрытого родителя черновика нет» на него не распространится, и компилятор не предупредит. `im_access_gate` ловит `matches!` только со строковыми литералами. Прав комнаты новый вид от этого не получает: доступ всё равно идёт через исчерпывающий `access_on` | 55-REVIEW WR-03 |
| R-2 | T-55-10 | `request_recipients_on` (`im_access.rs:217`): одна строка `users.role` с нераспознанной ролью ломает запись во все беседы заявок (`?` на `Role::from_str`). Это отказ в обслуживании, утечки нет: решение fail-closed | 55-REVIEW WR-05 |
| R-3 | T-55-18 | Вложения диалогов и комнат по-прежнему отвечают постороннему 403 (`no_access`, `attachment_service.rs:185`), так что ответ выдаёт существование и вид беседы. По плану 55-07 это не меняли («поведение прежнее, включая 403 вложений») | 55-REVIEW WR-01 |
| R-4 | T-55-23 | Гейт не видит SQL-литералы видов в одинарных кавычках и прямые вызовы `active_member_ids_on` в обход `recipients_on`. Сейчас все такие пути ограничены диалогом и комнатой | 55-REVIEW WR-04 |
| R-5 | T-55-28 | Гейт запрещает сигнал только внутри скобок `writer.execute(...)`. Отправку до вызова писателя он не ловит, мутанта-перестановки нет. Сейчас все 8 вызовов стоят после коммита (проверено вручную) | 55-REVIEW-GAPS WR-03 |
| R-6 | T-55-29 | Мутационная проверка держит только путь «после кадра AccessChanged». Обновление роли при `Lagged` и на `ping_tick` в коде есть, но ни одним тестом не удерживается (`55-12-SUMMARY.md:77`). Кроме того, между коммитом понижения и обработкой кадра остаётся окно, в котором чужие события фильтруются по прежней роли | 55-REVIEW-GAPS WR-04, WR-02 |
| R-7 | T-55-32 | У `loadCounts` и `loadDashboard` нет поколения, поэтому поздний ответ может вернуть счётчики, посчитанные по прежней роли. При понижении роли не сбрасываются пользовательские сторы и тосты. UI-гейт проверяет только наличие строк | 55-REVIEW-GAPS WR-05, WR-06, WR-07 |

## Незарегистрированные флаги

Нет. Раздела `## Threat Flags` нет ни в одном из 14 SUMMARY.

---

## Журнал аудита безопасности

| Дата | Угроз | Закрыто | Открыто | Кто проводил |
|------|-------|---------|---------|--------------|
| 2026-12-27 | 34 | 34 | 0 | gsd-security-auditor (статическая проверка по коду и тестам, сверка с коммитами quick-261227-1st; тесты не запускались, запускались `check-privacy.mjs`, `audit-artifacts-privacy.mjs`, `check-request-access.mjs`) |

---

## Подпись

- [x] У каждой угрозы есть решение (mitigate / accept / transfer)
- [x] Принятые риски внесены в журнал принятых рисков
- [x] `threats_open: 0` подтверждено
- [x] В frontmatter стоит `status: verified`

**Утверждение:** verified 2026-12-27
