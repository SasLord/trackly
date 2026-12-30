---
phase: 56
slug: request-chat-im
status: verified
threats_total: 149
threats_closed: 149
threats_open: 0
asvs_level: 1
created: 2026-12-30
---

# Phase 56 — Security

> Реестр угроз, принятые риски, остатки и журнал проверки.
> Код проверен на `234589f8`: вся фаза вместе с доработками 261230-r56, e56, lnk и prg.

Реестр взят из `<threat_model>` 40 планов: 149 угроз, 105 с мерой защиты и 44 с принятым риском.
Проверка статическая: код прочитан, `cargo` и приложения не запускались. «Есть тест» и «есть гейт»
значит, что проверка существует и по тексту проверяет нужное, а не что она сейчас зелёная. Запускался
только гейт приватности: 0 нарушений. Флагов угроз в SUMMARY планов нет.

## Trust Boundaries

| Граница | Описание | Планы |
|---------|----------|-------|
| webview → команды Tauri | аргументы недоверенные, права проверяет `build_chatmod_*` | 01 |
| старая база → новая схема | миграция исполняется на рабочих данных | 02 |
| старый текст → документ новой модели | текст писали пользователи | 03 |
| перенос → рабочая база | ошибка портит единственную копию переписки в приложении | 04 |
| клиент → im_message_pin, im_send, im_forward | роль и состояние заявки недоверенные | 05 |
| общий канал событий → каждый клиент | фильтр `is_visible_to` решает, кто что видит | 06 |
| сервис → каналы доставки | ошибка канала раскрывает переписку Link или посторонним | 07 |
| браузер, webview → request_chat_* | requestId и upToAuditId недоверенные | 08, 38 |
| клиент → im_sync, im_history, im_message_info | id беседы подбирается перебором | 09 |
| клиент → все im_* маршруты | id беседы и сообщения недоверенные | 10 |
| HTTP-обработчик → сервис | перенос тела не должен потерять проверку сессии | 11 |
| webview десктопа → команды im_* | действует системная учётная запись Администратора | 12 |
| прямая ссылка на файл → хранилище | id файла перебирается | 13 |
| смена статуса → право писать | закрытая заявка не должна принимать сообщения | 14 |
| заявка-источник → заявка-цель | у бесед разный круг читателей | 15 |
| строка запроса → SQL и FTS | ввод пользователя | 16 |
| Администратор вне режима / в режиме | в режиме открывается больше, всё журналируется | 17, 39 |
| файл базы и её копии | доступны вне приложения | 18 |
| тексты заявки → разметка | имена файлов и комментарии вводят люди | 19 |
| коды и тексты сервера → экран | сырой код и чужой текст не должны выйти наружу | 20 |
| сетевой кадр, ответ сервера → сторы | беседа вне списка не должна влиять на раздел «Чат» | 21, 40 |
| видимость в DOM → серверный курсор | ошибка помечает непрочитанное прочитанным | 22 |
| список людей → упоминание | клиентский список - подсказка, решает сервер | 23 |
| клиентское меню → операции | скрытие пункта не защита, решает сервер | 24 |
| переключение заявок → общие сторы | ответ прежней беседы может попасть в новую | 25 |
| событие WsEvent → сторы чата | событие другой заявки не должно менять открытую | 26 |
| текст сообщения → тост и уведомление ОС | текст виден на экране | 27 |
| параметр seq в адресе → переход | значение из ссылки недоверенное | 28 |
| удаление гейтов → будущие регрессии | вместе с кодом может уйти защита | 29 |
| запуск программы → рабочая база | ошибка не должна лишить людей учёта | 30 |
| удаление кода → сохранность старых данных | таблицы остаются источником при повторе переноса | 31 |
| сниппет сообщения → разметка | текст пользователя | 32 |
| режим расследования → экран | удалённый текст виден только в режиме | 33 |
| Администратор → необратимое стирание | действие нельзя отменить | 34 |
| артефакты проверки → публичный репозиторий | реальные данные и снимки | 35 |
| коммиты фазы → публичный репозиторий | проверка до публикации | 36 |
| рабочая база пользователя → проверка | настоящие данные не покидают его компьютер | 37 |

## Открытые угрозы

Нет.

## Threat Register: сервер

Сокращения: `infra/` = `crates/trackly-infra/src/repos/`, `infra-t/` = `crates/trackly-infra/tests/`,
`svc/` = `crates/trackly-app/src/services/`, `app/` = `crates/trackly-app/src/`,
`app-t/` = `crates/trackly-app/tests/`, `core/` = `crates/trackly-core/src/`,
`proxy` = `crates/link-app/src/api_proxy.rs`.

| Threat ID | Category | Severity | Disposition | Status | Что в коде |
|---|---|---|---|---|---|
| T-56-01-01 | Elevation of Privilege | high | mitigate | closed | Команды `app/tauri_cmds/chat_moderation.rs` изменили только форму аргументов: `authorize(ModerateChat)` остался в `build_chatmod_*` и повторён в сервисе (`svc/im_moderation_service.rs:1554`). Право есть только у Администратора (`core/auth.rs:172-178`). |
| T-56-01-02 | Denial of Service | medium | mitigate | closed | `app-t/tauri_flat_args_gate.rs:30-34,341,366` сверяет аргументы команд с полями DTO и однократную регистрацию; там же мутанты на опечатку и пропущенное поле. |
| T-56-02-01 | Tampering | high | mitigate | closed | В `migrations/V080__request_chat_im.sql` только ADD COLUMN, CREATE INDEX и CREATE TABLE. Тест `infra-t/request_chat_migration.rs:154` сравнивает все прежние строки и колонки всех таблиц до и после, `:235` запрещает DROP, DELETE и UPDATE. |
| T-56-02-02 | Information Disclosure | high | mitigate | closed | `infra/request_chat.rs:905-921` добавляет условие видимости (`visibility_sql`, `:1085`) всем, кроме персонала; роль берётся из БД (`svc/request_chat_service.rs:49`). Есть тест `infra-t/request_chat_repo.rs:300`. |
| T-56-02-03 | Tampering | medium | mitigate | closed | `infra/request_chat.rs:328-343`: значение ограничено `max_audit_id_on` этой заявки, курсор назад не идёт. Функция ещё и сама проверяет доступ, это строже плана. |
| T-56-03-01 | Tampering | medium | mitigate | closed | `infra/request_chat_backfill.rs:107,311-328`: старый текст кладётся текстовыми узлами, документ проходит `validate_doc`. Отличие: у сообщения без текста и файлов берётся постоянный пустой документ без проверки, данных пользователя в нём нет. |
| T-56-03-02 | Tampering | high | mitigate | closed | `infra/request_chat_backfill.rs:340-345`: связь идёт только через `legacy_chat_id` и id, полученный при вставке. Есть тест на фикстуре с пересекающимися номерами `infra-t/request_chat_backfill.rs:327`. |
| T-56-03-03 | Repudiation | high | mitigate | closed | Файлы делятся по 10 (`infra/request_chat_backfill.rs:305`). Сверка INV-4 требует, чтобы каждый файл был назван ровно в одном документе своей части (`infra/request_chat_verify.rs:218-246`). |
| T-56-03-04 | Information Disclosure | medium | mitigate | closed | `failed()` пишет только id сообщения и код (`infra/request_chat_backfill.rs:117-121,328`). Есть тест `infra-t/request_chat_backfill.rs:492`. |
| T-56-04-01 | Tampering | high | mitigate | closed | Снимок, перенос, сверка и флаг идут в одной транзакции (`infra/request_chat_backfill.rs:82`), коммит только при успехе (`app/context.rs:59-75`). Тесты `infra-t/request_chat_backfill_verify.rs:235,244` сравнивают полный дамп после отката. |
| T-56-04-02 | Repudiation | high | mitigate | closed | Восемь инвариантов в `infra/request_chat_verify.rs:77-305`, на каждый есть тест с порчей одной строки (`infra-t/request_chat_backfill_verify.rs:59-207`). INV-8 сверяет у старых таблиц число строк и последний номер, а содержимое сообщений сверяет INV-2. |
| T-56-04-03 | Information Disclosure | medium | mitigate | closed | `ensure()` отдаёт код, число и несколько id (`infra/request_chat_verify.rs:370`), в журнал идут счётчики (`app/context.rs:78-97`). Тест порчи проверяет, что имён и текстов в ошибке нет. |
| T-56-04-04 | Denial of Service | medium | mitigate | closed | Замер на 20 000 сообщений с порогом 30 секунд есть: `infra-t/request_chat_backfill_verify.rs:459`. Он помечен `#[ignore]` и запускается вручную в `--release`, в обычный прогон и CI не входит. |
| T-56-05-01 | Elevation of Privilege | high | mitigate | closed | `svc/im_service.rs:1977-2017`: доступ, затем роль из БД, затем `require_can_write`, всё в транзакции записи. Есть тесты `app-t/request_chat_ops.rs:118-210`, в том числе на роль из БД и закрытую заявку. |
| T-56-05-02 | Information Disclosure | high | mitigate | closed | `svc/im_service.rs:975-1010`: упомянуть можно только годного сотрудника с доступом к заявке, отказ один для всех случаев. Правка сохраняет уже стоявшее упоминание потерявшего доступ, но уведомления ему нет (тест `app-t/request_chat_ops.rs:308`). |
| T-56-05-03 | Information Disclosure | low | accept | closed | Решение D-15 в `56-CONTEXT.md:79-82` прямо принимает этот риск. Предупреждение в окне пересылки есть: `ui/src/features/requests/chat/RequestThread.svelte:92`, `packages/chat/src/components/Thread.svelte:317`. |
| T-56-05-04 | Information Disclosure | medium | mitigate | closed | Список «Беседы» и открытие по id используют разные фильтры (`infra/im_sqlite.rs:2403-2406,2662-2667`), в списке заявок нет. `is_listed(Request)` = false (`core/domain/im.rs:111`). |
| T-56-06-01 | Information Disclosure | high | mitigate | closed | `app/dto/printer.rs:672-684`: событие с `userId` видит только этот пользователь, проверка стоит раньше роли. В том же файле есть тест `request_chat_personal_state_visible_only_to_owner`; десктоп использует тот же фильтр (`app/desktop_event_bridge.rs:23`). |
| T-56-06-02 | Information Disclosure | high | mitigate | closed | Событие несёт автора и участников заявки, фильтр `sees_request_chat` (`app/dto/printer.rs:580,666-693`) применяется перед отправкой (`app/http/ws.rs:514`). Текста сообщения в событиях нет. |
| T-56-06-03 | Denial of Service | medium | mitigate | closed | Ёмкость канала 512 (`app/context.rs:103,329`), набор текста проходит ограничитель (`svc/im_service.rs:1212-1243`), отставший клиент получает `resync_required` (`app/http/ws.rs:539-548`). |
| T-56-07-01 | Information Disclosure | high | mitigate | closed | `svc/im_publish.rs:94-215`: при заполненном `request` сигнал уходит только в общий канал, в `ImHub` не попадает. Есть тест `request_goes_to_ws_only` (`:302`) и гейт единственного издателя `app-t/im_changed_gate.rs:1202`. |
| T-56-07-02 | Information Disclosure | high | mitigate | closed | Черновик, заглушение, события, реакции и упоминания публикуются с владельцем (`svc/im_publish.rs:117-168`). Прочтение уходит без имени намеренно, ради отметки ✓✓; тест `app-t/request_chat_ws.rs:284` проверяет `userId = null`. |
| T-56-07-03 | Repudiation | medium | mitigate | closed | Гейт `app-t/im_changed_gate.rs` охватывает `RequestChatService` и проверяет порядок «запись, затем сигнал» (`:1306-1325`). В нём есть мутанты на ранний сигнал и на запись без вердикта. |
| T-56-07-04 | Denial of Service | medium | mitigate | closed | `svc/typing_limiter.rs` за фазу не менялся. Вызовы `would_drop` и `admit` стоят перед публикацией (`svc/im_service.rs:1228,1242`). |
| T-56-08-01 | Information Disclosure | high | mitigate | closed | `svc/request_chat_service.rs:56-63,245`: доступ и роль читаются из БД, отказ всегда `NotFound` заявки. Тест `app-t/request_chat_open.rs:186` сравнивает ответы на чужую, несуществующую и удалённую заявку. |
| T-56-08-02 | Information Disclosure | high | mitigate | closed | `svc/request_chat_service.rs:422-460`: сначала доступ вызывающего, затем только люди с доступом к заявке (`infra/request_chat.rs:560`). |
| T-56-08-03 | Information Disclosure | medium | mitigate | closed | Во всех методах `require_viewer_on` стоит раньше чтения признака переноса (`svc/request_chat_service.rs:245-246,286-287,313-315,477-479`). |
| T-56-08-04 | Tampering | medium | mitigate | closed | Предел считается по событиям этой же заявки (`infra/request_chat.rs:313,337`), доступ проверен раньше (`svc/request_chat_service.rs:313`). Есть тест `app-t/request_chat_open.rs:403`. |
| T-56-09-01 | Information Disclosure | high | mitigate | closed | `access_on` вызывается в истории (`svc/im_service.rs:3420`), «Информации» (`:2668`) и `im_sync` (`:3590`, недоступная беседа молча пропускается). Есть тест `app-t/request_chat_reads.rs:130`. |
| T-56-09-02 | Information Disclosure | high | mitigate | closed | Удаление очищает текст в БД (`infra/im_ops.rs:2229-2251`), ответ собирается без тела (`svc/im_service.rs:87`), исключения для Администратора нет. Есть тест `app-t/request_chat_reads.rs:488`. |
| T-56-09-03 | Tampering | medium | mitigate | closed | Отличие от плана: у запросов `im_*` нет `deny_unknown_fields`, он стоит только у `request_chat_*` (`app/dto/request_chat.rs:121-147`). Подделка невозможна: этих полей нет в `ImSendRequestDto` (`app/dto/im.rs:183`), лишние ключи отбрасываются; тест `app-t/request_chat_reads.rs:446` проверяет, что в БД они не попали. |
| T-56-10-01 | Information Disclosure | high | mitigate | closed | Доступ проверяется в самих методах `svc/im_service.rs` через `require_access_on` (`:1092`). Тест `app-t/request_chat_ops.rs:758` перебирает все маршруты роутера, новый маршрут без строки краснеет (`:732`). |
| T-56-10-02 | Tampering | high | mitigate | closed | `require_can_write` стоит в транзакции записи: `svc/im_service.rs:1348,1517,1634,1698,2017,3188`. Тесты `app-t/request_chat_ops.rs:911-921` проверяют шесть операций в трёх закрытых статусах. |
| T-56-10-03 | Spoofing | high | mitigate | closed | `infra/im_ops.rs:2059,2213`: автор должен совпасть с вызывающим, сообщение без автора не меняет никто. Есть тесты `app-t/request_chat_ops.rs:1066,1078`. |
| T-56-10-04 | Information Disclosure | medium | mitigate | closed | Общий список черновиков исключает заявки и отбирает по пользователю в SQL (`infra/im_ops.rs:1740-1744`). Черновик заявки отдаётся только своему владельцу (тест `app-t/request_chat_drafts.rs:113`). |
| T-56-11-01 | Elevation of Privilege | high | mitigate | closed | Все 39 обработчиков `app/http/im.rs` вызывают `session_identity`. Файл `app-t/im_http.rs` за фазу не менялся, `app-t/im_caller_active_gate.rs` только расширен сервисом чата заявок. |
| T-56-12-01 | Spoofing | high | mitigate | closed | Команды `app/tauri_cmds/im.rs` и `request_chat.rs` берут личность только из `resolve_tauri_identity`. Тест `app-t/request_chat_desktop.rs:400` проверяет, что при блокировке автор - вошедший человек. |
| T-56-12-02 | Denial of Service | medium | mitigate | closed | Гейт охватывает `chat_moderation.rs`, `im.rs` и `request_chat.rs` (`app-t/tauri_flat_args_gate.rs:30-34`). |
| T-56-12-03 | Repudiation | low | accept | closed | D-30 в `56-CONTEXT.md:158` прямо устанавливает общую запись «Администратор (десктоп)» для всех десктопов. |
| T-56-13-01 | Information Disclosure | high | mitigate | closed | `svc/attachment_service.rs:297-308`: доступ к заявке проверяется раньше состояния сообщения, посторонний получает 404, вид ответа выравнивает `as_missing_attachment` (`:473`). Файл удалённого сообщения открыт имеющим доступ намеренно (D-18), стёртого - никому (`:365`). |
| T-56-13-02 | Tampering | medium | mitigate | closed | `restore()` внутри записи отказывает, если документ сообщения на файл не ссылается (`svc/attachment_service.rs:1416-1423`). Отличие от плана: по уточнению D-18 от 2026-12-30 Администратор видит такой файл в «Удалённых» и может стереть, но не вернуть (тест `app-t/request_chat_files.rs:373`). |
| T-56-13-03 | Denial of Service | medium | mitigate | closed | Предел видео прежний: `min(настройка, VIDEO_MAX_BYTES_CEILING)` (`svc/attachment_service.rs:148,772-782`). Есть тест `app-t/request_chat_media.rs:220`. |
| T-56-14-01 | Tampering | high | mitigate | closed | Статус читается в той же транзакции, что и вставка (`svc/im_service.rs:1322-1348`), порядок держит гейт `app-t/im_changed_gate.rs:2094`. Загрузка файла перепроверяет право внутри записи (`svc/attachment_service.rs:1162-1176`). |
| T-56-14-02 | Information Disclosure | medium | mitigate | closed | `clear_drafts_on` (`infra/request_chat.rs:118`) удаляет черновики и строки их файлов при закрытии (`infra/requests_sqlite.rs:270`, `infra/repairs_sqlite.rs:222`) и удалении заявки (`svc/request_service.rs:860`). |
| T-56-14-03 | Repudiation | medium | mitigate | closed | Беседа создаётся в транзакции вставки заявки: `svc/request_service.rs:551`, `svc/repair_service.rs:2150`. Новую вставку без беседы ловит `app-t/request_status_write_gate.rs:396`. |
| T-56-15-01 | Tampering | high | mitigate | closed | `infra/request_chat_merge.rs:96-160`: одна транзакция, новые номера выше обоих прежних. Тест `infra-t/request_chat_merge.rs:511` на 40 случайных наборах сверяет прочитанное и счётчики независимым расчётом. |
| T-56-15-02 | Information Disclosure | low | accept | closed | D-29 (`56-CONTEXT.md:144`) подтверждает прежнее правило 41.5 D-09: сообщения переходят в целевую заявку с пометкой источника. |
| T-56-15-03 | Tampering | high | mitigate | closed | `svc/repair_service.rs:1885-1888`: до переноса работает прежний путь `legacy_move_messages_on`, после - новый. Тест `app-t/repair_chat_merge.rs:280` объединяет заявки до переноса и затем переносит. |
| T-56-16-01 | Information Disclosure | high | mitigate | closed | Фильтр видимости стоит в самом запросе (`infra/request_chat.rs:1016-1024`), роль берётся из БД. Есть тесты `app-t/request_chat_search.rs:126,158`, второй на понижение роли. |
| T-56-16-02 | Information Disclosure | high | mitigate | closed | Удалённые и стёртые сообщения исключены в запросе (`infra/request_chat.rs:1020`), их строки убираются и из поискового индекса. |
| T-56-16-03 | Tampering | medium | mitigate | closed | Значения передаются параметрами, запрос проходит `fts_phrase` и `escape_like` (`infra/request_chat.rs:1033,1047`). Отличие: параметры нумерованные (`?1`), а не именованные, на защиту это не влияет. |
| T-56-16-04 | Denial of Service | medium | mitigate | closed | Короткий запрос просматривает не больше 5000 последних сообщений (`core/domain/im.rs:246`, `infra/request_chat.rs:1036-1059`). Есть тест `app-t/request_chat_search.rs:302`. |
| T-56-17-01 | Information Disclosure | high | mitigate | closed | `require_mode` стоит раньше чтения данных: `svc/im_moderation_service.rs:1118,1255,1568,1665,1701,1787`. Есть тест `app-t/chatmod_requests.rs:205`. |
| T-56-17-02 | Repudiation | high | mitigate | closed | Запись `conv_open` вставляется в той же транзакции, что и чтение (`svc/im_moderation_service.rs:1577-1588`); тест `app-t/chatmod_requests.rs:246` требует ровно одну. Остаток: прямой вызов `chatmod_history` записи не создаёт (`:1637`, решение 52 D-05), но режим для него обязателен. |
| T-56-17-03 | Information Disclosure | high | mitigate | closed | `infra/im_access.rs:39-55`: у удалённой заявки доступа нет ни у кого, файлы идут тем же путём. Вне обычного доступа файл открывает только Администратор в режиме (`svc/attachment_service.rs:902-911`). |
| T-56-17-04 | Elevation of Privilege | high | mitigate | closed | `ModerateChat` разрешён только Администратору (`core/auth.rs:172-178`, проверка ролей `:275-281`). |
| T-56-18-01 | Information Disclosure | high | mitigate | closed | `infra/im_ops.rs:2446-2550` в одной транзакции стирает версии, поисковый индекс, прочтения, исходную строку `chat_messages`, файлы и их имена в «Истории». Тест `app-t/chatmod_requests_purge.rs:217` ищет слово по всем таблицам. |
| T-56-18-02 | Tampering | high | mitigate | closed | Исходная строка выбирается только через `legacy_chat_id` (`infra/im_ops.rs:2505-2510`). Тест `app-t/chatmod_requests_purge.rs:217` намеренно создаёт пересечение номеров и проверяет соседа. |
| T-56-18-03 | Information Disclosure | low | accept | closed | По сути верно: стирание меняет только рабочую базу, в сделанных раньше копиях текст остаётся. В `52-CONTEXT.md` и `52-SECURITY.md` это ограничение явно не записано, поэтому оно внесено сюда как R-05. |
| T-56-30-01 | Denial of Service | high | mitigate | closed | `app/context.rs:59-97,665`: ошибка и паника переноса не мешают запуску, пишется запись в журнал. Есть тесты `app-t/request_chat_migration_state.rs:315,331`. |
| T-56-30-02 | Tampering | high | mitigate | closed | Прежние маршруты, команды и сервис `chat_*` удалены, в `app/` их путей нет. Порядок внутри плана по итоговому коду не проверяется, но на HEAD записать старым путём нельзя. |
| T-56-30-03 | Information Disclosure | medium | mitigate | closed | `app/context.rs:78-97`: в журнал идут числа, длительность и ошибка с кодом и id. Тест `app-t/request_chat_migration_state.rs:202` проверяет, что переписки в ошибке нет. |
| T-56-30-04 | Spoofing | low | mitigate | closed | Неизвестный путь `/api/` получает 404 с JSON (`app/http/mod.rs:381-392`). Шесть прежних путей перечислены в тесте `app-t/http_route_parity.rs:839`. |
| T-56-31-01 | Tampering | medium | mitigate | closed | `app-t/legacy_chat_write_gate.rs:215` допускает ровно две записи: стирание и объединение до переноса. Поиск по коду других не нашёл. |
| T-56-31-02 | Denial of Service | medium | mitigate | closed | `message_draft` разбирается как неизвестный вид (`core/domain/attachments.rs:87-89`) и даёт `NotFound` только для этой строки (`svc/attachment_service.rs:810,1288`). Есть тест `app-t/attachments_draft.rs:245`. |
| T-56-38-01 | Information Disclosure | high | mitigate | closed | HTTP и десктоп вызывают одни и те же `build_request_chat_*` (`app/http/request_chat.rs`, `app/tauri_cmds/request_chat.rs`). Тест `app-t/role_endpoint_matrix.rs:5557` сравнивает ответы обоих путей по ролям. |
| T-56-38-02 | Spoofing | medium | mitigate | closed | Отсутствующий маршрут отвечает 404 с JSON (`app/http/mod.rs:381-392`). Вспомогательная функция матрицы требует `application/json` (`app-t/im_support/http.rs:47`). |
| T-56-38-03 | Elevation of Privilege | medium | mitigate | closed | Прокси пропускает только разрешённые имена, `request_chat_*` среди них нет. Тест `proxy:327` берёт все семь маршрутов из серверного файла. |
| T-56-39-01 | Information Disclosure | high | mitigate | closed | Защита та же, что в T-56-17-01 и T-56-17-03. Тесты `app-t/chatmod_requests.rs:205,321` проверяют четыре маршрута под Администратором и удалённую заявку вместе с файлами. |
| T-56-39-02 | Repudiation | high | mitigate | closed | Запись вставляется при открытии (`svc/im_moderation_service.rs:1577`), тесты `app-t/chatmod_requests.rs:145,246` сверяют число записей. Остаток тот же, что в T-56-17-02. |
| T-56-39-03 | Elevation of Privilege | high | mitigate | closed | Менеджер получает 403 (`core/auth.rs:172-178`, тест `app-t/chatmod_requests.rs:110`), список заявок закрыт в прокси Link (`proxy:273-297`). Остаток: Администратор в режиме может открыть заявку из Link по id беседы через `chatmod_conversation_open`; новых прав это не даёт, открытие пишется в журнал. |
| T-56-{01..18,30,31,38,39}-SC (22 строки) | Tampering | low | accept | closed | В планах фазы новых пакетов нет: `package.json` менял только скрипты, `pnpm-lock` не менялся. `Cargo.lock` изменил отдельный коммит `e6862675` для cargo-deny (zbus, zvariant, field-offset и их зависимости). После фазы `41067f3f` добавил прямую зависимость `open` в `crates/link-app/Cargo.toml`; сам пакет 5.4.5 уже был в `Cargo.lock` до фазы. |

## Threat Register: клиент и процесс

Файлы без пути лежат в `packages/chat/src`, `packages/chatmod/src`, `ui/src/features/requests` (и `chat/`),
`ui/src/features/link/moderation`. `EventRow` = `packages/chat/src/components/EventRow.svelte`.
`DeletedTab` и `JournalTab` в T-56-34-02 из `link-ui/src/components/moderation`. `im_service.rs`,
`im_moderation_service.rs`, `attachment_service.rs` из `crates/trackly-app/src/services`;
`api_proxy.rs`, `commands.rs` из `crates/link-app/src`; гейты `check-*` из `ui/scripts`.

| Threat ID | Category | Severity | Disposition | Status | Что в коде |
|---|---|---|---|---|---|
| T-56-19-01 | Tampering | high | mitigate | closed | EventRow:109-123 (комментарий) и :65-66 (имя файла) выводят текстовые узлы. Поиск по `packages`, `ui/src`, `link-ui/src`: вставки разметки в коде чата нет, только упоминания в комментариях. Гейт check-chat-render-safety есть. |
| T-56-19-02 | Tampering | medium | mitigate | closed | EventRow:33,109-123: `<a>` получают только `web` и `mail` (linkPolicy.ts:10-18), остальное идёт через окно подтверждения. Отличие: после 261230-lnk открывает linkOpen.ts:64 с повторной проверкой вида, в Link ещё `open_url_precheck` (commands.rs:307). Защита не ослаблена. |
| T-56-20-01 | Information Disclosure | low | mitigate | closed | В ленте неизвестный код даёт «Изменение заявки» (historyLabels.ts:175-176). Гейт check-request-statebar читает коды из исходников Rust. Закрыто для ленты и полосы; остаток во вкладке заявки «История» — U-1. |
| T-56-20-02 | Repudiation | medium | mitigate | closed | stateBar.ts:72 берёт последнее событие с текущим статусом, :46 отбрасывает чужой ремонт. Случай двух заходов в ремонт есть в гейте check-request-statebar. |
| T-56-21-01 | Information Disclosure | medium | mitigate | closed | openContext.svelte.ts:16 и threadEvents.svelte.ts:30 регистрируют сброс при смене пользователя. |
| T-56-22-01 | Repudiation | high | mitigate | closed | readObserver.ts:40-47 ведёт отдельные `Map` для `data-seq` и `data-audit-id`, EventRow:85 ставит только второй. В readTracker.svelte.ts:53,230-240 отдельные кандидаты и курсор. Случай с событием 500 есть в check-chat-read-policy:173-202. |
| T-56-22-02 | Denial of Service | low | mitigate | closed | readTracker.svelte.ts:164 отправляет прочтение событий через `createReadBatcher` с задержкой 500 мс (readDecision.ts:9,60). |
| T-56-23-01 | Elevation of Privilege | medium | mitigate | closed | Editor.svelte:233,422-424: `canAll` включается только в ветке бесед, для заявки остаётся false. Сервер отказывает и Администратору: im_service.rs:967-968, core im.rs:190-194. |
| T-56-23-02 | Information Disclosure | medium | mitigate | closed | Editor.svelte:413,420 сверяет `membersRequest` и `alive`; Thread.svelte:279,303 пересоздаёт поле по `{#key conversation.id}`. |
| T-56-24-01 | Information Disclosure | low | accept | closed | D-15 действует (56-CONTEXT.md:79). Предупреждение DSN-10 задано в RequestThread.svelte:92 и показано над списком до отправки: ForwardModal.svelte:64. Принятый риск R-02. |
| T-56-24-02 | Tampering | medium | mitigate | closed | Имена выводятся текстовыми узлами или атрибутами: ForwardModal.svelte:76-82, MessageMedia.svelte:105-118, MessageGroup.svelte:268. |
| T-56-25-01 | Information Disclosure | high | mitigate | closed | threadSession.ts:83 и проверки `gone()` после ожиданий (:90,100,106); Thread.svelte:279,303 `{#key conversation.id}`. Случаи гонки есть в check-thread-session. |
| T-56-25-02 | Denial of Service | medium | mitigate | closed | drafts.svelte.ts:330,355-363: серверный черновик не затирает набранное, расхождение сливает `mergeRestore`. |
| T-56-26-01 | Information Disclosure | high | mitigate | closed | requestThreadStore.svelte.ts:240 (`access_changed`), :194,222 (404 или запрет), :252-256 (удаление) очищают ветку. Если проверить доступ не удалось, ветка тоже снимается (:199). |
| T-56-26-02 | Information Disclosure | high | mitigate | closed | requestThreadStore.svelte.ts:163,186,191,222 сверяет `session` и порядок ответов; RequestThread.svelte:72 показывает только текущую заявку. |
| T-56-26-03 | Spoofing | medium | mitigate | closed | requestChatApi.ts:36-50: ответ неверной формы даёт ошибку «неверный ответ», а не пустой чат. |
| T-56-27-01 | Information Disclosure | high | mitigate | closed | Текст приходит только из `im_sync` (chatNotifications.svelte.ts:125,280). Сервер отдаёт беседу заявки после `access_on`, недоступную пропускает (im_service.rs:3584-3591). Без доступа тост снимается (:284-287). |
| T-56-27-02 | Tampering | medium | mitigate | closed | Toast.svelte:23 выводит `{message}` текстовым узлом; случай с разметкой есть в check-request-notify:305. |
| T-56-27-03 | Denial of Service | medium | mitigate | closed | chatNotifications.svelte.ts:280 запрашивает от `rev - 1`, :246 отбрасывает перенесённые сообщения. Правка 78cacba6 после фазы только сокращает число тостов. |
| T-56-28-01 | Tampering | low | mitigate | closed | requestTarget.ts:39,50: только целое больше нуля и только при вкладке «Чат» с номером заявки. Доступ проверяет сервер (im_access.rs). |
| T-56-28-02 | Tampering | high | mitigate | closed | Порядок по git: клиент 69f11d73, затем удаление маршрутов 0be24059, затем подключение переноса 5f333ca2. Вызовов старых маршрутов в клиентах и сервере не найдено; есть тест legacy_chat_write_gate. |
| T-56-29-01 | Repudiation | medium | mitigate | closed | Таблицы преемников есть в 56-29-SUMMARY.md. Гейты check-chat-render-safety, check-open-external и check-chat-linkify-editor существуют и подключены в `ui/package.json`, последний проверяет и новый `openWebHref`. |
| T-56-32-01 | Tampering | high | mitigate | closed | RequestSearchResults.svelte:48 выводит три текстовых узла и `<mark>`; `splitSnippet` (policies/search.ts:70) возвращает строки. Правка bc6a99e3 меняла только листание. |
| T-56-32-02 | Information Disclosure | medium | mitigate | closed | requestSearch.svelte.ts:64 регистрирует сброс, :98 отбрасывает поздний ответ. |
| T-56-33-01 | Information Disclosure | high | mitigate | closed | `registerClear` есть у списка (RequestsModList.svelte:140), ленты (foreignFeedStore.svelte.ts:84, ForeignFeedBody.svelte:383) и вкладки (InvestigationTab.svelte:83-91). События рисуются только внутри `{#if conv}` (ForeignFeedBody:447). |
| T-56-33-02 | Repudiation | medium | mitigate | closed | В `packages/chatmod/src` нет ни `readTracker`, ни вызовов прочтения: лента читает `chatmod_history` в своё хранилище. Случай есть в check-request-investigation. |
| T-56-34-01 | Repudiation | medium | mitigate | closed | Текст подтверждения: deletedView.ts:35, texts.ts:133, показан в обеих программах. Журнал `message_purge` пишется в той же транзакции (im_moderation_service.rs:945-953). После 4e92fcdd запись о стирании файла остаётся в `audit_log` (attachment_service.rs:1495), скрыт только показ. |
| T-56-34-02 | Information Disclosure | medium | mitigate | closed | В CHATMOD_ALLOWED (api_proxy.rs:30) нет `chatmod_requests_list`; подписи заявок в Link это текст без перехода (DeletedTab.svelte:268, JournalTab.svelte:147). Общий список бесед заявки исключает (im_sqlite.rs:2667). Остаток — ниже, «Остатки». |
| T-56-35-01 | Information Disclosure | high | mitigate | closed | STAND-CHECK, ADR 0003 и стенд содержат только вымышленные имена, снимков нет. Гейт приватности запущен на HEAD: 0 нарушений. |
| T-56-35-02 | Elevation of Privilege | medium | mitigate | closed | Адреса `/stand/...` есть только в stand_chat_access.rs:860-862, тест под `#[ignore]` (:825), сервер слушает 127.0.0.1. В `crates/trackly-app/src` их нет. |
| T-56-36-01 | Information Disclosure | high | mitigate | closed | Гейт с хэшами стоит в .githooks/pre-commit:31 и ci-fast.yml:32-33. Запущен на HEAD: 0 нарушений; просмотр файлов фазы реальных данных не нашёл. |
| T-56-36-02 | Repudiation | medium | mitigate | closed | 56-36-SUMMARY.md:46-53: 292 шага из 292, 51 бинарник и 52 процесса, число тестов сверено с `--list`. Проверена запись, прогон не повторялся. |
| T-56-37-01 | Information Disclosure | high | mitigate | closed | 56-HUMAN-UAT.md:27 запрещает имена и снимки, люди условные; реальных данных в файле не найдено. |
| T-56-37-02 | Tampering | high | mitigate | closed | 56-HUMAN-UAT.md:17-20: сделать копию базы с `-wal` и `-shm`, проверять на копии, «Назад дороги нет». То же в ADR 0003:178. |
| T-56-37-03 | Repudiation | medium | mitigate | closed | 56-37-PLAN.md:10 `autonomous: false`, :69 `gate="blocking-human"`. 56-HUMAN-UAT.md:248 приписывает «Одобрено» пользователю и честно указывает, что ответ был один на весь список. |
| T-56-37-SC | Tampering | medium | mitigate | closed | 56-HUMAN-UAT.md:31 называет один коммит d3152236. На GitHub сверено: release, release-link (Windows) и ci-full (Windows) шли на нём и зелёные. Результат `require-ci-run` в документах не записан, см. «Остатки». |
| T-56-40-01 | Spoofing | low | mitigate | closed | realtime.svelte.ts:31 собирает кадр по полям без `origin`; случай и мутант есть в check-chat-realtime:163,364. |
| T-56-40-02 | Denial of Service | medium | mitigate | closed | conversations.svelte.ts:269 и notifier.svelte.ts:560 выходят при `origin === 'request'`; метку ставит requestChatFrames.ts:17-20. |
| T-56-40-03 | Information Disclosure | medium | mitigate | closed | messages.svelte.ts:215,233,259 сверяет токен после ожиданий; случай позднего ответа есть в check-chat-open-context. |
| T-56-19-SC, T-56-20-SC, T-56-21-SC, T-56-22-SC, T-56-23-SC, T-56-24-SC, T-56-25-SC, T-56-26-SC, T-56-27-SC, T-56-28-SC, T-56-29-SC, T-56-32-SC, T-56-33-SC, T-56-34-SC, T-56-35-SC, T-56-36-SC, T-56-40-SC | Tampering | low | accept | closed | `pnpm-lock.yaml` и зависимости во всех `package.json` за 8fbb841d..HEAD не менялись. Изменения Rust внесены вне планов фазы, см. R-06. |

## Accepted Risks Log

| Risk ID | Threat Ref | Обоснование | Основание | Дата |
|---------|------------|-------------|-----------|------|
| R-01 | T-56-05-03 | Пересланная из заявки копия видна людям без доступа к заявке | D-15 | 2026-12-28 |
| R-02 | T-56-24-01 | То же на клиенте; до отправки окно пересылки предупреждает об этом (DSN-10) | D-15 | 2026-12-28 |
| R-03 | T-56-12-03 | Все десктопы пишут от одной записи «Администратор (десктоп)», человек по журналу не различим | D-30 | 2026-12-28 |
| R-04 | T-56-15-02 | После объединения сообщения источника видны участникам целевой заявки | D-29 (41.5 D-09) | 2026-12-28 |
| R-05 | T-56-18-03 | «Удалить навсегда» чистит только рабочую базу. В копиях, сделанных раньше, текст остаётся. План ссылается на ограничение Фазы 52, но в её документах оно не записано, поэтому зафиксировано здесь | План 56-18 | 2026-12-28 |
| R-06 | T-56-NN-SC, 39 строк | Планы фазы не добавляли пакетов. `e6862675` обновил `zbus`, `zvariant` и `field-offset` из-за RUSTSEC; пришедший с ними `zocket` 0.3.0 от автора `zbus`, без скрипта сборки. `41067f3f` сделал прямой зависимостью Link пакет `open`, который уже был в `Cargo.lock` | Планы 56-01..56-40 | 2026-12-30 |

## Остатки

Угрозы закрыты, но мера действует не до конца или иначе, чем в плане.

| Угроза | Остаток |
|--------|---------|
| T-56-39-03, T-56-34-02 | Прокси Link закрывает список заявок, но пропускает `chatmod_conversation_open` и `chatmod_history`. Администратор с включённым режимом может запросить заявку из Link по id беседы. В интерфейсе Link такого пути нет, новых прав это не даёт, открытие пишется в журнал |
| T-56-17-02, T-56-39-02 | Прямой вызов `chatmod_history` без открытия беседы не оставляет записи `conv_open` (решение 52 D-05). Режим обязателен, его включение журналируется |
| T-56-04-04 | Замер переноса 20 000 сообщений запускается только вручную, CI его не сторожит |
| T-56-09-03 | У запросов `im_*` лишние поля отбрасываются, а не отклоняются. В базу они не попадают |
| T-56-13-02 | Администратор видит файл, убранный правкой, в «Удалённых» и может его стереть, но не восстановить (уточнение D-18 от 2026-12-30) |
| T-56-37-SC | Результат `require-ci-run` в документах не записан. Сборки и `ci-full` шли на одном `d3152236`, их Windows-части зелёные; `ci-full` там целиком не завершён, полностью зелёный был на `7a9dc891` |
| T-56-37-03 | Ответ пользователя «Одобрено» был один на весь список проверки |

## Вне реестра

| ID | Важность | Находка | Статус |
|----|----------|---------|--------|
| U-1 | low, было до фазы | В «Истории» одобренной заявки «Регистрация в AD» виден сырой код `ad_register_approve` (`request_service.rs:1126` → `historyLabels.ts:28`). Данных не раскрывает. Исправление: подпись в `actionLabel`, запасной текст «Изменение заявки», код в `check-history-labels` | исправлено в `e048cb0c`, вживую не проверено |

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-30 | 149 | 149 | 0 | gsd-security-auditor ×2 (сервер 93, клиент и процесс 56), выборочная перепроверка оркестратором |

## Sign-Off

- [x] У каждой угрозы есть решение (mitigate / accept / transfer)
- [x] Принятые риски записаны в Accepted Risks Log
- [x] `threats_open: 0` подтверждено
- [x] `status: verified` в frontmatter

**Approval:** verified 2026-12-30
