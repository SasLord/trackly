---
phase: 50
slug: message-operations
status: verified
threats_open: 0
asvs_level: 1
created: 2026-12-16
---

# Фаза 50: безопасность

> Контракт безопасности фазы: реестр угроз, принятые риски и журнал аудита.
> Фаза добавляет операции над сообщениями чата: правку, удаление, реакции, закрепление,
> пересылку, «Информацию о сообщении» и поиск по сообщениям.

Реестр составлен при планировании (`register_authored_at_plan_time: true`). В нём
57 угроз: T-50-01..T-50-56 и сквозная T-50-SC. Каждая проверена по коду после
исправлений ревью (`50-REVIEW-FIX-server.md`, `50-REVIEW-FIX-client.md`, HEAD `294b0572`).
Номера строк ниже относятся к этому коммиту.

---

## Границы доверия

| Граница | Описание | Что пересекает |
|---------|----------|----------------|
| Клиент (Link / LAN-браузер / десктоп) → `/api/v1/im_{edit,delete,react,message_pin,forward,message_info,search}` | Тело запроса недоверенное: `conversationId`, `messageId`, документ, эмодзи, цели пересылки, строка поиска | Текст и документ сообщения, id вложений, эмодзи, запрос поиска |
| Сервис → писатель SQLite (одна транзакция) | Права, окно видимости и запись проверяются в одной транзакции писателя | Строки `im_messages`, `im_message_revisions`, `im_reactions`, `im_read_advances`, `attachments`, FTS |
| Сервер → читатель (DTO, WS-сигнал, файл вложения) | Удалённое, вне окна и изменённое после выхода не должно утечь | Тело сообщения, вложения, реакции, ФИО читателей и время прочтения |
| Данные сервера → DOM клиента | ФИО, эмодзи, сниппет, превью и подпись копии выводятся текстом | Пользовательские строки |

---

## Реестр угроз

| Threat ID | Категория | Компонент | Disposition | Митигация и доказательство | Статус |
|-----------|-----------|-----------|-------------|----------------------------|--------|
| T-50-01 | Tampering | V067 | mitigate | `migrations/V067__im_message_ops.sql`: только `CREATE TABLE/INDEX` и `ADD COLUMN`, `DROP` нет; `PRAGMA user_version = 67;` в последней строке (стр. 49). Тесты: `crates/trackly-infra/tests/im_migration.rs:166` (`migration_files_end_with_user_version`, V067 на стр. 186), `:376` (`v067_message_ops_schema`), `:420` (`v067_file_is_additive_and_backfill_keeps_time_unknown`) | closed |
| T-50-02 | Information Disclosure | бэкфилл `im_read_advances` | mitigate | V067 стр. 33: бэкфилл пишет `at_utc = NULL`, время не выдумывается; системная строка курсора тоже с `NULL` (`im_ops.rs:164` `record_system_cursor_on`, S-WR-02). Тест `im_migration.rs:420` | closed |
| T-50-03 | Tampering | `remap_attachment_ids` | mitigate | `crates/trackly-core/src/domain/im_doc.rs:802`: id, которого нет в карте, даёт ошибку (`remap_walk`, ветка `None => return err(...)`, стр. 779); результат заново проходит `validate_doc` (стр. 812). Тест `im_doc.rs:898` | closed |
| T-50-04 | Information Disclosure | `left_effective_on` | mitigate | `crates/trackly-infra/src/repos/im_sqlite.rs:1508`: `deleted`, `edited_at_utc` и тело берутся из снимка `revision_as_of_on(.., hi)`; если снимка нет, отдаётся пустая обёртка удалённого. Тесты A–D: `crates/trackly-infra/tests/im_message_ops.rs:73, 85, 102, 115` | closed |
| T-50-05 | Information Disclosure | `unread_count_on` | mitigate | `im_sqlite.rs:545-556`: `AND deleted_at_utc IS NULL`. Тест E: `im_message_ops.rs:125` | closed |
| T-50-06 | Tampering | FTS-индекс | mitigate | `im_ops.rs:610` `fts_update_on`, `:620` `fts_delete_on`; вставка индекса в `insert_message_on` (`im_sqlite.rs:997-1003`). Позиционный гейт с мутациями: `crates/trackly-app/tests/im_changed_gate.rs:571` (`check_revisions`), обязательный `fts_update_on(`/`fts_delete_on(` рядом с записью тела (стр. 628-633) | closed |
| T-50-07 | Information Disclosure | `to_dto` / `build_dtos_on` / превью | mitigate | `crates/trackly-app/src/services/im_service.rs:71-115`: единственный `to_dto`, у удалённого тело `EMPTY_DOC_JSON`, вложений и реакций нет. Сканер маркера по всем ответам: `crates/trackly-app/tests/im_visibility.rs:36-39` (`assert_no_marker`), тесты стр. 124, 182, 246, 331, 380, 419 | closed |
| T-50-08 | Information Disclosure | `authorize_im` | mitigate | `crates/trackly-app/src/services/attachment_service.rs:265-279`: текущему участнику `message_live_in_window_on`, вышедшему окно без `max_rev` плюс `left_effective_on(..).deleted`. Иначе `Forbidden`. Тест `im_delete.rs:380` (`im_delete_keeps_attachment_rows_but_file_is_not_served`) | closed |
| T-50-09 | Elevation of Privilege | `require_can_write_on` | mitigate | `im_service.rs:696` `can_write_on`, `:734` `require_can_write_on`. Grep-критерий плана: `grep -c "can_post_in(" im_service.rs` = 1 (стр. 725). Сама `can_post_in` реализована один раз (`trackly-core/src/domain/im.rs:271`). `attachment_service.rs:218` вызывает её же, своей копии там нет | closed |
| T-50-10 | Tampering | `prepare_doc` / `resolve_mentions_on` | mitigate | `im_service.rs:593` `prepare_doc` (`strip_spoofing`, `normalize_text`, лимит, `validate_doc`) и `:630` `resolve_mentions_on`. Их вызывают и send, и edit (`edit` стр. 995, 1016). Тесты `im_text_hygiene.rs`, `im_doc_xss.rs` | closed |
| T-50-11 | Elevation of Privilege | edit | mitigate | `im_service.rs:1008-1015`: активный вызывающий, членство, `require_can_write_on`; `im_ops.rs:955-957`: `author_user_id == Some(user_id)` и `kind == "text"`, иначе `Forbidden`; копия под чужой подписью тоже `Forbidden` (стр. 958-963, S-CR-03). Тесты `im_edit.rs:178` (чужое), `:290` (read-only), `:455` (копия) | closed |
| T-50-12 | Tampering | `conversationId` против `messageId` | mitigate | `im_ops.rs:951-954`: сообщение читается по id, если `row.conversation_id != conv`, ответ `NotFound`. Тест `im_edit.rs:324` (`im_edit_spoofed_conversation_id_is_rejected`) | closed |
| T-50-13 | Tampering | вложения правки | mitigate | `im_ops.rs:991` вызывает `claim_draft_attachment_on` (стр. 653: один `UPDATE` с условиями `parent_kind='im_draft'`, беседа, `uploaded_by_user_id`, не удалён); иначе `validation`. Тест `im_edit.rs:372` | closed |
| T-50-14 | Spoofing | упоминания и эмодзи в правке | mitigate | Тот же путь, что у send: `prepare_doc` → `strip_spoofing` (`im_doc.rs:216`), `resolve_mentions_on` → `relabel_mentions` (`im_doc.rs:755`), «@все» только Автору или админу (`im_service.rs:643`) | closed |
| T-50-15 | Information Disclosure | старый текст в FTS | mitigate | `im_ops.rs:986`: `fts_update_on` в той же транзакции сразу после `UPDATE im_messages`. Позиционный гейт `im_changed_gate.rs:571`. Тесты `im_edit.rs:276`, `im_search.rs:234` | closed |
| T-50-16 | Information Disclosure | кеш удалённого на клиенте | mitigate | `packages/chat/src/stores/messages.svelte.ts:126-151`: `mergeAccepted` → `mergeMessages` заменяет объект, `requoteReplies`, `dropDeletedReply` сбрасывает ReplyBar, правку, результаты поиска и «Информацию» (C-WR-05). Гейты `check-chat-reply` (R6, R8) и `check-chat-messages` зелёные | closed |
| T-50-17 | Tampering (XSS) | рендер удалённого и цитаты | mitigate | В `packages/chat/src` нет `{@html}` и `innerHTML`, совпадения только в комментариях. `ui/scripts/check-chat-render-safety.mjs --selftest`: PASS, 9 мутантов красные (прогон 2026-12-16) | closed |
| T-50-18 | Information Disclosure | текст удалённого | mitigate | `im_ops.rs:1055-1067`: `body_json = EMPTY_DOC_JSON`, `body_text = ''`, затем `fts_delete_on`; реакции и закреп удаляются. Сканер маркера `im_visibility.rs` (см. T-50-07); тест `im_delete.rs:273` | closed |
| T-50-19 | Elevation of Privilege | удаление чужого | mitigate | `im_ops.rs:1040-1046`: другая беседа даёт `NotFound`, чужой автор или не `text` даёт `Forbidden`; `im_service.rs:1098` `require_can_write_on`. Тесты `im_delete.rs:199` (чужое), `:216` (read-only), `:446` (подмена беседы) | closed |
| T-50-20 | Information Disclosure | прямой адрес файла | mitigate | `authorize_im` (T-50-08) плюс `im_left_files_on` (`attachment_service.rs:296`, S-CR-01) для `list` и `open_for_read` (стр. 452, 588). Тесты `im_delete.rs:380`, `im_attachments::left_member_sees_files_as_of_leaving_after_edit` | closed |
| T-50-21 | Repudiation | отмена удаления | accept | См. журнал принятых рисков. Оригинал сохраняется: перед затиранием `snapshot_message_revision_on` (`im_ops.rs:1053`); тест `im_delete.rs:273` | closed |
| T-50-22 | Elevation of Privilege | пункты меню в read-only | accept | См. журнал. Сервер отказывает: `require_can_write_on` в edit/delete/react/message_pin (`im_service.rs:1015, 1098, 1165, 1243`) | closed |
| T-50-23 | Tampering | буфер обмена | accept | См. журнал | closed |
| T-50-24 | Tampering | гонка лимита реакций | mitigate | `im_ops.rs:1100` `react_on` в транзакции единственного писателя (`im_service.rs:1155-1182`); лимит одним `DELETE ... LIMIT -1 OFFSET REACTIONS_PER_USER_MAX` (стр. 1158-1163). Тест `im_react.rs:186` (`tokio::join!` пяти реакций) | closed |
| T-50-25 | Spoofing | эмодзи-мусор | mitigate | `trackly-core/src/domain/im.rs:307` `validate_emoji` (разметка, управляющие, `contains_spoofing`/ZWJ) и `:325` `canonical_emoji`: только набор чата, S-WR-03. Вызов `im_service.rs:1147`. Тесты `im_react.rs:324, 394`, `im.rs:378, 387` | closed |
| T-50-26 | Information Disclosure | реакции после выхода | mitigate | `im_sqlite.rs:1044-1061`: `rev <= max_rev` в `reactions_of_messages_on`; `reaction_users_on(.., w.max_rev)` в «Информации» (`im_service.rs:1830`); снимок перед каждым бампом (`im_ops.rs:1143`). Тест `im_react.rs:350` | closed |
| T-50-27 | Elevation of Privilege | реакции в read-only | mitigate | `im_service.rs:1165` `require_can_write_on`. Тест `im_react.rs:254` | closed |
| T-50-28 | Tampering | брошенные файлы правки | mitigate | `packages/chat/src/stores/edit.svelte.ts`: `cancelEdit` удаляет только файлы правки (DeleteOwn), а файлы в полёте (`inFlight`, C-CR-02) не трогает. Гейт `check-chat-edit` E6, E10: `--selftest` PASS, 26 мутантов красные | closed |
| T-50-29 | Information Disclosure | черновик при входе в правку | accept | См. журнал | closed |
| T-50-30 | Elevation of Privilege | закрепление рядовым участником | mitigate | `im_service.rs:1244-1246`: в комнате только `creator` или админ, иначе `Forbidden`. Тесты `im_message_pin.rs:117, 136` | closed |
| T-50-31 | Information Disclosure | плашка вне окна | mitigate | Установка: `im_ops.rs:1223` `message_live_in_window_on`. Плашка: `im_service.rs:402-427` `pinned_message_on` (`seq >= visible_from_seq`, `seq <= left_seq`, `left_effective_on`, удалённое не показывается). Тесты `im_message_pin.rs:280, 303` | closed |
| T-50-32 | Tampering | подмена `conversationId` в закрепе | mitigate | `im_ops.rs:1221-1225`: `row.conversation_id != conv` даёт `NotFound`. Тест `im_message_pin.rs:341` | closed |
| T-50-33 | Tampering (XSS) | чипы реакций | mitigate | `packages/chat/src/components/ReactionChips.svelte:38-40`: `<img src={url}>` из набора `svgUrl` или текстовый `{r.emoji}`; `{@html}` нет. render-safety зелёный | closed |
| T-50-34 | Elevation of Privilege | реакции в read-only (клиент) | accept | См. журнал. Сервер: `im_service.rs:1165` | closed |
| T-50-35 | Information Disclosure | пересылка вне окна или удалённого | mitigate | `im_service.rs:1313-1320`: источник через `visible_original` (окно вызывающего, у вышедшего снимок на `left_seq`); `deleted` даёт `NotFound`, не `text` даёт `Forbidden`. Тесты `im_forward.rs:403, 462, 528`; `im_visibility.rs:331` | closed |
| T-50-36 | Tampering | привязка чужого файла | mitigate | `im_ops.rs:1265` `copy_attachments_on`: копируются только id из документа источника с `parent_id = src.id` (S-CR-02); `uploaded_by_user_id = caller` (стр. 1297); `remap_attachment_ids` отвергает неизвестные (стр. 1359). Тесты `im_forward.rs:312, 608` | closed |
| T-50-37 | Denial of Service | массовая пересылка | mitigate | `im_service.rs:1279`: пусто или больше `FORWARD_MAX_TARGETS*10` отклоняется до дедупликации; дедупликация стр. 1282-1287; больше 10 уникальных отклоняется (стр. 1288). Размер тела ограничен лимитом JSON-экстрактора axum по умолчанию. Тест `im_forward.rs:199` | closed |
| T-50-38 | Elevation of Privilege | пересылка без права записи в цель | mitigate | `im_service.rs:1344`: `require_can_write_on` на каждую цель в своём SAVEPOINT. До проверки права только replay, который ничего не пишет (S-WR-04, `im_ops.rs` `forward_copy_on`). Тесты `im_forward.rs:261, 666` | closed |
| T-50-39 | Spoofing | инертные упоминания | accept | См. журнал | closed |
| T-50-40 | Tampering (XSS) | превью плашки | mitigate | `packages/chat/src/components/PinnedBar.svelte:47` выводит `{pinned.preview}` текстом. render-safety зелёный | closed |
| T-50-41 | Elevation of Privilege | крестик закрепа у не-Автора | accept | См. журнал. Сервер: `im_service.rs:1244` | closed |
| T-50-42 | Information Disclosure | «Информация» вне окна или нечлену | mitigate | `im_service.rs:1708-1734`: нет членства — `NotFound`; окно `message_live_in_window_on` или (вышедший) окно без `max_rev` плюс снимок; удалённое и не `text` дают `NotFound`; вышедшему состав заморожен (`frozen_at`, стр. 1739, S-CR-04). Тесты `im_message_info.rs:273, 381`; `im_visibility.rs:380` | closed |
| T-50-43 | Information Disclosure | выдуманное время прочтения | mitigate | `im_service.rs:1800`: `time_unknown: at.is_none()`; `peer_read_time_unknown`; у вышедшего прочтения без времени не показываются. Тесты `im_message_info.rs:207, 442` | closed |
| T-50-44 | Denial of Service | огромные комнаты | mitigate | `trackly-core/src/domain/im.rs:100` `MESSAGE_INFO_ROWS_MAX = 200`; усечение и флаги `readers_more` / `unread_more` (`im_service.rs:1740-1826`). Тест `im_message_info.rs:334` | closed |
| T-50-45 | Elevation of Privilege | цели без права записи (клиент) | accept | См. журнал. Сервер: `im_service.rs:1344` | closed |
| T-50-46 | Tampering (XSS) | подпись исходного автора | mitigate | `packages/chat/src/components/MessageGroup.svelte:217-218`: `{m.forwardedFrom.authorName}` текстом | closed |
| T-50-47 | Information Disclosure | поиск вне членства, окна или по удалённому | mitigate | `im_sqlite.rs:910-916`: `JOIN im_members ... user_id = :me`, `deleted_at_utc IS NULL`, `hidden_at_utc IS NULL`, `seq >= visible_from_seq`, у вышедшего `seq <= left_seq AND rev <= left_seq`. Изменённое после выхода ищется по снимку (`search_left_changed_on`, стр. 832-893, S-WR-01). Тесты `im_search.rs:106, 122, 198`; `trackly-infra/tests/im_search.rs:133, 144, 156, 175, 194` | closed |
| T-50-48 | Tampering | инъекция операторов FTS5 | mitigate | `im_sqlite.rs:187` `fts_phrase`: всё в кавычках, кавычки удваиваются; передаётся параметром `:phrase` (стр. 933-944). Тесты `im_search.rs:302`, infra `im_search.rs:94` | closed |
| T-50-49 | Tampering | LIKE-метасимволы | mitigate | `im_sqlite.rs:195` `escape_like` экранирует `\ % _`; `LIKE :like ESCAPE '\\'` (стр. 955). Тесты те же | closed |
| T-50-50 | Denial of Service | тяжёлый короткий запрос | mitigate | `SEARCH_SHORT_SCAN_MAX = 5000` (`im.rs:102`) в подзапросе `LIMIT :scan` (`im_sqlite.rs:953, 962`) и в `search_left_changed_on`; запрос длиннее 200 знаков отклоняется (`im_service.rs:1863`, `SEARCH_QUERY_MAX_CHARS` стр. 2558). Тест `im_search.rs:325` | closed |
| T-50-51 | Tampering (XSS) | ФИО и эмодзи в списках | mitigate | `packages/chat/src/components/MessageInfoModal.svelte:72, 84` выводит `{r.fullName}` текстом; `{@html}` нет. render-safety зелёный | closed |
| T-50-52 | Information Disclosure | выдуманное время на клиенте | mitigate | `check-chat-info` I1: `timeUnknown` или `null` показывается как «время неизвестно», мутанты стр. 124-134. `--selftest` PASS, 8 мутантов красные | closed |
| T-50-53 | Tampering (XSS) | сниппет с подсветкой | mitigate | `packages/chat/src/components/MessageSearchResults.svelte:48`: `splitSnippet` даёт три текстовых узла. Гейт `check-chat-search` MS7 (стр. 368) проверяет, что `{@html}` нет; `--selftest` PASS, 31 мутант красный | closed |
| T-50-54 | Information Disclosure | клиентская фильтрация поиска | accept | См. журнал. Видимость решает SQL сервера: `im_sqlite.rs:910-916` | closed |
| T-50-55 | Information Disclosure | реальные данные в артефактах | mitigate | Стенд UAT засеян вымышленными именами (`50-HUMAN-UAT.md`). `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256`: PASS, 0 нарушений (прогон 2026-12-16); гейт стоит в pre-commit и в `ci-fast.yml:31` | closed |
| T-50-56 | Repudiation | автоодобрение human-verify | mitigate | `50-19-PLAN.md:10` `autonomous: false`; `50-HUMAN-UAT.md:57, 92`: раунды 3 и 4 приняты пользователем 2026-12-16 | closed |
| T-50-SC | Tampering | установки пакетов (npm/cargo) | accept | См. журнал. `git diff 592eac27^ HEAD` по `Cargo.lock`, `pnpm-lock.yaml`, `**/Cargo.toml`, `**/package.json`: изменён только скрипт `lint` в `ui/package.json`, зависимостей не добавлено | closed |

*Статус: open · closed*
*Disposition: mitigate (нужна реализация) · accept (задокументированный риск) · transfer (третья сторона)*

---

## Журнал принятых рисков

| Risk ID | Угроза | Обоснование | Кем принято | Дата |
|---------|--------|-------------|-------------|------|
| AR-50-01 | T-50-SC | Фаза не устанавливает новых пакетов. Проверено по диффу манифестов и lock-файлов за фазу: добавлений нет | план (все 19 планов), подтверждено аудитом | 2026-12-16 |
| AR-50-02 | T-50-21 | Отмены удаления нет по решению D-05. Оригинал не теряется: снимок `im_message_revisions` пишется до затирания (`im_ops.rs:1053`) и остаётся для истории правок Фазы 52 | план 06 | 2026-12-16 |
| AR-50-03 | T-50-22 | Клиент скрывает пункты меню в read-only (D-11) ради удобства, но это не механизм защиты. Сервер отказывает сам: `require_can_write_on` в `edit`/`delete`/`react`/`message_pin` (`im_service.rs:1015, 1098, 1165, 1243`); тесты `im_edit.rs:290`, `im_delete.rs:216`, `im_react.rs:254`, `im_message_pin.rs:323` | план 07 | 2026-12-16 |
| AR-50-04 | T-50-23 | «Копировать текст» копирует только текст, который читатель и так видит в ленте. Новых данных клиенту не передаётся | план 07 | 2026-12-16 |
| AR-50-05 | T-50-29 | При входе в правку черновик нового сообщения сохраняется локально и на сервер вместе с правкой не уходит | план 09 | 2026-12-16 |
| AR-50-06 | T-50-34 | Клиент скрывает реакции в read-only (D-11). Сервер отказывает: `im_service.rs:1165`; тест `im_react.rs:254` | план 11 | 2026-12-16 |
| AR-50-07 | T-50-39 | Упоминания в пересланной копии инертны: при пересылке не пересчитываются и не рассылаются (D-22). Признак копии `fwd_author_name` / `fwd_author_user_id` зафиксирован для уведомлений Фазы 51. Тест `im_forward.rs:374` | план 12 | 2026-12-16 |
| AR-50-08 | T-50-41 | Клиент скрывает крестик и пункт «Открепить» у не-Автора (D-16). Сервер отказывает: `im_service.rs:1244-1246` (только `creator` или админ в комнате); тест `im_message_pin.rs:117` | план 13 | 2026-12-16 |
| AR-50-09 | T-50-45 | Клиент фильтрует цели пересылки (D-18). Сервер проверяет каждую цель отдельно: `require_can_write_on` в SAVEPOINT цели (`im_service.rs:1344`); тест `im_forward.rs:261` | план 15 | 2026-12-16 |
| AR-50-10 | T-50-54 | Клиент только показывает выдачу сервера и ничего не расширяет. Видимость (членство, окно, удалённое, скрытые беседы) решает SQL: `im_sqlite.rs:910-916`, `:845-855` | план 18 | 2026-12-16 |

*Принятые риски не поднимаются повторно в следующих аудитах.*

---

## Флаги угроз из SUMMARY

Во всех 19 SUMMARY в разделе `## Threat Flags` написано «Нет новой поверхности». Каждое
упоминание указывает на ID из реестра. Незарегистрированных флагов нет.

Новые маршруты фазы (`im_edit`, `im_delete`, `im_react`, `im_message_pin`, `im_forward`,
`im_message_info`, `im_search`) есть в `role_endpoint_matrix.rs` и `http_route_parity.rs`,
по 7 вхождений в каждом.

---

## Наблюдения, не блокирующие фазу

- **T-50-31.** Плашка закрепа (`pinned_message_on`) проверяет окно своей логикой
  (`seq`, `left_seq`, `left_effective_on`, `deleted`), а не через `message_live_in_window_on`.
  По смыслу проверка эквивалентна D-32, тесты `im_message_pin.rs:280, 303` её держат.
  Единой точки здесь нет.
- **S-WR-02 (остаток из ревью).** Участник, которого поставила система, по-прежнему
  числится среди прочитавших старые сообщения с пометкой «время неизвестно». Время при
  этом не выдумывается, поэтому T-50-43 закрыта. Это продуктовый долг, а не угроза.
- **T-50-37.** «Ограничение размера запроса» обеспечивает лимит JSON-экстрактора axum по
  умолчанию плюс ранний отказ при числе целей больше `FORWARD_MAX_TARGETS*10`. Отдельного
  `DefaultBodyLimit` на маршруте нет, план его не требовал.

---

## Журнал аудита

| Дата аудита | Всего угроз | Закрыто | Открыто | Кто проводил |
|-------------|-------------|---------|---------|--------------|
| 2026-12-16 | 57 | 57 | 0 | gsd-security-auditor (Claude), чтение кода по HEAD 294b0572 и прогон гейтов `check-chat-{render-safety,edit,search,info,reactions,forward,pin,messages,menu,reply}` и `check-privacy`. `cargo test` не запускался: опора на ci-full из `50-VERIFICATION.md` (4081 passed / 0 failed) |

---

## Подпись

- [x] У всех угроз есть disposition (mitigate / accept / transfer)
- [x] Принятые риски внесены в журнал принятых рисков
- [x] `threats_open: 0` подтверждено
- [x] `status: verified` в frontmatter

**Одобрение:** verified 2026-12-16
