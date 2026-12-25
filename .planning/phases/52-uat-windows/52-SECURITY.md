---
phase: 52
slug: uat-windows
status: verified
threats_total: 157
threats_closed: 157
threats_open: 0
asvs_level: 1
register_authored_at_plan_time: true
created: 2026-12-25
---

# Phase 52 — Security

> Контракт безопасности фазы: реестр угроз, принятые риски, журнал аудита.
> Реестр составлен при планировании (52 PLAN.md, блоки `<threat_model>`); аудит проверял наличие каждой
> объявленной меры в коде, тестах и гейтах. Новые уязвимости вслепую не искались.

Сокращения в доказательствах:
- `svc` — `crates/trackly-app/src/services/im_moderation_service.rs`
- `ops` — `crates/trackly-infra/src/repos/im_ops.rs`
- `t/` — `crates/trackly-app/tests/`, `it/` — `crates/trackly-infra/tests/`
- `M*`, `F*` — кейсы `ui/scripts/check-chat-moderation.mjs`; `LM*` — `link-ui/scripts/check-link-moderation.mjs`;
  `S*` — `ui/scripts/check-mode-sync-effect.mjs`; `K*` — `ui/scripts/check-chat-mention-seen.mjs`
- Каждый node-гейт ниже прогнан при аудите (`--selftest` с мутациями реальных файлов + основной прогон): зелёные.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| администратор → журнал модерации | журнал неизменяем даже для администратора | метаданные действий (id, времена, коды), без текстов и имён файлов |
| клиент (браузер / десктоп / Link) → `chatmod_*` | роль и режим решает сервер; клиентский стор только отображает | чужие сообщения, удалённые тексты, файлы |
| брошенный сеанс / процесс → режим расследования | режим не живёт дольше сеанса, часа бездействия, запуска Link и процесса | состояние режима (только в памяти) |
| стирание навсегда → хранилище и клиенты | текст, версии, FTS, вложения и производные состояния клиента не переживают стирание | содержимое сообщений, blob-файлы |
| Link webview → Rust-прокси → HTTP API | прокси пропускает только точный список маршрутов; канал определяется серверным сеансом | имена маршрутов, заголовок запуска |
| клиент Link → сервер LAN | прямое соединение без системного прокси, закреплённый отпечаток | трафик Link |
| артефакты фазы → публичный репозиторий | реальные данные не попадают в историю git | отчёты UAT, сборок, нагрузки |
| код → сборки | непроверенный код и ослабленные гейты не доходят до установщиков | бинарники, контрольные суммы |

---

## Threat Register

| Threat ID | Category | Component | Disposition | Mitigation / Evidence | Status |
|-----------|----------|-----------|-------------|------------------------|--------|
| T-52-01-01 | Tampering/Repudiation | im_moderation_log | mitigate | `migrations/V072__im_moderation.sql:28-38` триггеры BEFORE UPDATE/DELETE RAISE(ABORT); пересозданы в `V074:31-41`; тесты `it/im_moderation_migration.rs::v072_log_is_append_only`, `it/im_moderation_via_link_migration.rs::v074_log_stays_append_only_with_indexes`, `t/chatmod_mode.rs::chatmod_mode_log_is_immutable` | closed |
| T-52-01-02 | Information disclosure | detail_json | mitigate | колонок под текст/имя файла нет (`V072:13-22`, комментарий `:7-8`); `im_moderation_sqlite.rs:105-110` detail только объект; тест `t/chatmod_mode.rs::chatmod_mode_log_has_no_message_text_or_file_name_keys` | closed |
| T-52-01-03 | Elevation | Action::ModerateChat | mitigate | `crates/trackly-core/src/auth.rs:174` в ветке только Admin; тест матрицы `auth.rs:275-281` | closed |
| T-52-01-04 | Spoofing | 409 vs 403 | mitigate | `error.rs:110,216` код INVESTIGATION_OFF, `error_axum.rs:38` → 409; гейт `check-transport-hooks` T6 (+мутация), `check-transport-tauri`, M2 | closed |
| T-52-02-01 | Elevation | link-app api_proxy | mitigate | `crates/link-app/src/api_proxy.rs:27-45,63-64` точный список `CHATMOD_ALLOWED` (ужесточение D-25 вместо префикса); тесты `api_name_rejects_other_chatmod_names`, `chatmod_allowed_matches_server_routes`; сервер всё равно проверяет роль (T-52-42-01) | closed |
| T-52-02-02 | Elevation | роль-матрица | mitigate | `t/role_endpoint_matrix.rs:7380` include `chat_moderation.rs`; `:7342` тест каталога `src/http/*.rs`; `chatmod_*_role_matrix` с `:7657` | closed |
| T-52-02-03 | Tampering | гейт im_caller_active | mitigate | `t/im_caller_active_gate.rs:15,59-90` инвентарь `CALLER_FNS_MOD` (19 проверяемых, 1 исключение с делегатом), `mode_order`, `mutate_in_fn` | closed |
| T-52-03-01 | Elevation | ModerationRegistry | mitigate | `svc:261-278` require_mode: Admin + тот же actor + не просрочен; таймаут `svc:176`, sweep `supervisor.rs:48`; закрытие при flush/смене роли `http/mod.rs:86-147`, `http/auth.rs:146` | closed |
| T-52-03-02 | Repudiation | журнал режима | mitigate | mode_id в каждой записи; `svc:1829` restore_unpaired, вызов `context.rs:635`; тест `t/chatmod_mode_pairing.rs` (assert_paired, 7 сценариев) | closed |
| T-52-03-03 | Tampering | гонка выключения | mitigate | require_mode и `repo.insert_on` внутри одной `writer.execute` tx (`svc:1057-1077`, `1400-1438`, `1580-1610`, `1683-1715`) | closed |
| T-52-03-04 | Elevation | режим в cookie | mitigate | реестр `Mutex<HashMap>` в памяти (`svc:136-139`); тест `t/chatmod_mode_pairing.rs::chatmod_pairing_mode_is_never_written_into_session_data` | closed |
| T-52-04-01 | Elevation | chatmod_mode_set | mitigate | `svc:747` authorize; `t/role_endpoint_matrix.rs::chatmod_mode_set_role_matrix`; `t/chatmod_mode.rs::chatmod_mode_set_by_non_admin_is_forbidden_and_leaves_no_trace` | closed |
| T-52-04-02 | Information disclosure | log_list | mitigate | `svc:758-866` строки без тел; тест обхода ключей `chatmod_mode_log_has_no_message_text_or_file_name_keys` | closed |
| T-52-04-03 | Tampering | журнал через API | mitigate | в `http/chat_moderation.rs:239+` нет маршрутов записи/удаления журнала; триггеры (T-52-01-01); тест `chatmod_mode_log_is_immutable` | closed |
| T-52-04-04 | DoS | log_list | mitigate | `svc:331` 50 по умолчанию, `im_moderation_sqlite.rs:48` потолок 200 (clamp `svc:776-779`); индексы `V072:24-26`/`V074:27-29`; тест `chatmod_mode_log_paginates_120_rows_as_50_50_20` | closed |
| T-52-05-01 | Information disclosure | версии / FTS / вложения | mitigate | `ops:1525-1535` DELETE revisions, fts_delete_on, DELETE attachments; под-гейт `t/im_changed_gate.rs:363-369` (PURGE_EXEMPT, check_purge_bodies); тест `it/im_purge.rs::purge_message_wipes_text_versions_fts_and_attachments` | closed |
| T-52-05-02 | Information disclosure | общий blob | mitigate | `ops:1537-1540` удаление только при `count_by_hash_on == 0`; тесты `it/im_purge.rs::purge_keeps_blob_referenced_by_forwarded_copy`, `t/chatmod_purge.rs::chatmod_purge_keeps_forwarded_copy_and_shared_blob` | closed |
| T-52-05-03 | Information disclosure | надгробие в дельте | accept | см. Accepted Risks AR-52-01 | closed |
| T-52-05-04 | Tampering | IDOR conversation_id | mitigate | `ops:1493` сообщение другой беседы → NotFound; тест `it/im_purge.rs::purge_rejects_foreign_conversation_not_deleted_and_repeat` | closed |
| T-52-06-01 | Elevation | modeStore | mitigate | стор не хранит прав, 'on' только из ответа сервера (M1); каждое чтение проверяет сервер (`svc` require_mode) | closed |
| T-52-06-02 | Information disclosure | тексты после выключения | mitigate | `packages/chatmod/src/modeStore.svelte.ts:56,62` onModeOff/registerClear; потребители `foreignFeedStore.svelte.ts:84`, `ForeignFeedBody.svelte:284`, DeletedTab; M9, M16, M26, LM8 | closed |
| T-52-06-03 | Spoofing | main.ts | mitigate | `ui/src/main.ts:24` ветка onInvestigationOff раньше onForbidden; гейт M2 | closed |
| T-52-06-04 | Information disclosure | id беседы в адресе | mitigate | гейт M3 (в адрес не кладётся id беседы) | closed |
| T-52-07-01 | Elevation | purge / delete | mitigate | `svc:876,934` authorize + require_active_caller_on; delete — `svc:948` require_mode; `chatmod_message_purge_role_matrix`, `chatmod_message_delete_role_matrix`; `t/chatmod_admin_delete.rs::..._requires_mode_then_soft_deletes...` | closed |
| T-52-07-02 | Information disclosure | остаточный текст | mitigate | тело чистится при мягком удалении (`ops:1397-1398`), purge — версии/FTS/вложения/диск; `t/chatmod_purge.rs::chatmod_purge_works_with_mode_off_and_erases_every_carrier` | closed |
| T-52-07-03 | Tampering | IDOR id сообщения | mitigate | `ops:1493` (purge), delete_message_as_admin_on; тесты `chatmod_purge_rejects_live_message_foreign_conversation_and_non_admin`, `chatmod_admin_delete_rejects_foreign_conversation_id_and_non_admin` | closed |
| T-52-07-04 | Repudiation | действия без записи | mitigate | `svc:895-910`, `953-967` insert_on до `tx.commit()` в той же tx | closed |
| T-52-08-01 | Information disclosure | производные состояния клиента | mitigate | `packages/chat/src/policies/merge.ts:12-21` purged удаляет запись; `stores/messages.svelte.ts:130-150` снимает ответ/правку/инфо/поиск; гейт `check-chat-messages` S20 | closed |
| T-52-08-02 | Information disclosure | карточки уведомителя Link | mitigate | `packages/chat/src/stores/notifier.svelte.ts:386-409` isGone (deleted или purged); правка в общем notifier, не в notifyBridge (отклонение задокументировано 52-08-SUMMARY) | closed |
| T-52-08-03 | Information disclosure | системное уведомление ОС | accept | см. AR-52-02 | closed |
| T-52-09-01 | Information disclosure | chatmod_deleted_show | mitigate | `svc:1059-1060` активность, затем require_mode до чтения тела; `t/chatmod_deleted_show.rs::chatmod_deleted_show_without_mode_gives_no_text`, `..._after_mode_off_is_conflict_again` | closed |
| T-52-09-02 | Information disclosure | список удалённых | mitigate | `dto/chat_moderation.rs:130-142` DeletedRowDto без тела | closed |
| T-52-09-03 | Repudiation | просмотр без записи | mitigate | `svc:1062-1076` deleted_show в той же tx; тест `chatmod_deleted_show_writes_one_journal_row_per_press_without_text` | closed |
| T-52-09-04 | Tampering | IDOR сообщения | mitigate | `ops:2306` conv/kind/deleted/purged → NotFound; тест `chatmod_deleted_show_purged_is_absent_and_not_found` | closed |
| T-52-10-01 | Tampering | общие сторы в foreign | mitigate | `foreign = false` проп + запрет общих сторов в foreign-ветке: гейт F1 (с мутациями), M15 | closed |
| T-52-10-02 | Elevation | меню у чужого | mitigate | `packages/chat/src/policies/messageMenu.ts:52-65,80` foreignMenuItems без «Ответить/Переслать»; 9 foreign-кейсов `fixtures/chat-menu/cases.json`, гейт `check-chat-menu` | closed |
| T-52-10-03 | Tampering (XSS) | чужие тексты | mitigate | гейт `check-chat-render-safety` (без `{@html}`), M24 DocView | closed |
| T-52-11-01 | Elevation | чтение без режима | mitigate | require_mode в conversations_list/open/history/message_info (`svc:1139,1403,1479,1517`); `t/chatmod_no_read_effect.rs::chatmod_read_without_mode_is_409_for_all_four_and_leaves_no_trace` | closed |
| T-52-11-02 | Information disclosure | список бесед | mitigate | `dto/chat_moderation.rs:220-236` только `last_message_at_utc`; гейт M12 | closed |
| T-52-11-03 | Repudiation | открытие без записи | mitigate | `svc:1411-1422` conv_open в той же tx; `t/chatmod_log_counts.rs::chatmod_open_writes_exactly_one_record_and_scrolling_writes_none` | closed |
| T-52-11-04 | Information disclosure | присутствие администратора | mitigate | в `svc` нет advance_read*; админ не добавляется в участники; `t/chatmod_no_read_effect.rs::chatmod_view_leaves_reads_info_and_counters_unchanged` | closed |
| T-52-11-05 | Tampering | IDOR conversationId | mitigate | `svc:1404-1406` conversation_mod_row_on → not_found_conv; history `conversation_row_on`; message_info conv-проверка; `chatmod_own_conversation_is_not_foreign_and_unknown_id_is_404` | closed |
| T-52-12-01 | Information disclosure | тексты после выключения | mitigate | registerClear в DeletedTab (оба клиента); гейты M9, M10, LM8 | closed |
| T-52-12-02 | Tampering | кнопки журнала | mitigate | гейт M8 (с мутантом), LM9 | closed |
| T-52-12-03 | Tampering | случайное стирание | mitigate | `ui/src/features/link/moderation/DeletedTab.svelte:440` initialFocus «Отмена»; Link — `packages/link-design/src/LkConfirm.svelte:35` фокус на «Отмена»; M9, LM7 | closed |
| T-52-13-01 | Elevation | история правок без режима | mitigate | `svc:1585` require_mode; `t/chatmod_revisions.rs::chatmod_revisions_without_mode_is_409_and_leaves_no_trace` | closed |
| T-52-13-02 | Information disclosure | журнал revisions_open | mitigate | `svc:1596-1607` detail только msg_created_at/msg_author_user_id; `chatmod_revisions_writes_one_journal_row_per_open_without_text` | closed |
| T-52-14-01 | Information disclosure | список бесед | mitigate | гейт M12; DTO без текста (T-52-11-02) | closed |
| T-52-14-02 | Repudiation/Elevation | случайный вход | mitigate | гейты M13 (единственный вызов open), M14 (loading + ранний возврат) | closed |
| T-52-14-03 | Information disclosure | id беседы в адресе | mitigate | гейт M3 | closed |
| T-52-15-01 | Elevation | Автор системный/отключённый | mitigate | `ops:41-51` is_eligible_user_on (is_active, не удалён, is_system=0), вызов `ops:517`; `t/chatmod_author_assign.rs::system_and_disabled_users_are_rejected_and_nothing_changes` | closed |
| T-52-15-02 | Tampering | двойной Автор | mitigate | `ops:507-536` порядок «добавить → понизить → повысить» под UNIQUE `uq_im_members_one_creator` (V063); `it/im_rooms_admin.rs` | closed |
| T-52-15-03 | Tampering | бесхозная комната | mitigate | `ops:602-603` AUTHOR_REQUIRED; `t/chatmod_room_archive.rs::unarchive_race_author_left_after_display_gives_the_same_code` | closed |
| T-52-16-01 | Information disclosure | тексты после выключения | mitigate | `foreignFeedStore.svelte.ts:84` registerClear(clear); гейты M16, M26 (M19 плана реализован как M26) | closed |
| T-52-16-02 | Tampering | чужая лента → «Чат» | mitigate | отдельный foreignFeedStore; гейт M15 | closed |
| T-52-16-03 | Tampering (XSS) | отрисовка чужого текста | mitigate | DocView; `check-chat-render-safety`, M15 | closed |
| T-52-17-01 | Elevation | author_assign и др. | mitigate | `svc:1262,1303,1346` authorize; `t/role_endpoint_matrix.rs` chatmod-матрицы | closed |
| T-52-17-02 | Elevation | назначение системного | mitigate | `ops:517` is_eligible_user_on; тест как T-52-15-01 | closed |
| T-52-17-03 | Repudiation | действие без записи | mitigate | `svc:1276-1287` author_assign в той же tx (аналогично room_archive/unarchive) | closed |
| T-52-17-04 | Information disclosure | people_search | mitigate | `svc:1217-1250` active_users_on (`im_sqlite.rs:557-559` активные, не системные) + потолок `PEOPLE_SEARCH_LIMIT_MAX=50`; `people_search_marks_members_and_applies_the_chat_rules` | closed |
| T-52-18-01 | Elevation | chatmod_* в десктопе | mitigate | `tauri_cmds/chat_moderation.rs:34-200` authorize в каждом из 18 хелперов; `:211+` resolve_tauri_identity; `t/chatmod_desktop.rs::chatmod_desktop_identity_without_user_id_is_forbidden` | closed |
| T-52-18-02 | Repudiation | подпись канала | mitigate | `svc:316-324` actor_label по via на сервере; `chatmod_desktop_signature_by_channel_when_lock_on_and_single_real_admin` | closed |
| T-52-18-03 | Elevation | режим браузер ↔ десктоп | mitigate | `ModKey::Session` vs `ModKey::Desktop` (`svc:52-60`); `chatmod_desktop_mode_is_isolated_from_browser_session_and_signed_by_channel` | closed |
| T-52-19-01 | Tampering | случайный архив | mitigate | `RoomsTab.svelte:359` initialFocus «Отмена» (Trackly), LkConfirm (Link); M21 | closed |
| T-52-19-02 | Tampering | возврат без Автора | mitigate | модалка с обязательным выбором (M21, LM12); сервер AUTHOR_REQUIRED (`ops:603`) | closed |
| T-52-19-03 | Information disclosure | список людей | accept | см. AR-52-03 | closed |
| T-52-20-01 | Tampering | очередь неотправленных | mitigate | `check-chat-pending-behavior` P16/W1/W2 + мутации WR-01..03 | closed |
| T-52-20-02 | Information disclosure | — | accept | см. AR-52-04 | closed |
| T-52-21-01 | Information disclosure | артефакты UAT и планов | mitigate | `scripts/audit-artifacts-privacy.mjs` (selftest OK; `--scope phase52`: 141 файл, находок нет); `check-privacy` в `.githooks/pre-commit:31` и `ci-fast.yml:31` (PASS на HEAD) | closed |
| T-52-21-02 | Information disclosure | отчёт аудита | mitigate | `audit-artifacts-privacy.mjs:8-9` вывод только «путь:строка — класс»; selftest | closed |
| T-52-21-03 | Information disclosure | пиксели скриншотов | accept | см. AR-52-05 | closed |
| T-52-22-01 | Elevation | диалог системного | mitigate | is_eligible_user_on в создании диалога/комнаты/добавлении (`ops:262,269,291`); `t/im_system_admin_dialog.rs` | closed |
| T-52-22-02 | Information disclosure | «Информация» вышедшего | mitigate | `im_service.rs:1972-2009` frozen + окно по моменту выхода; `t/im_info_frozen.rs` | closed |
| T-52-22-03 | DoS | короткий поиск | accept | см. AR-52-06 | closed |
| T-52-23-01 | Elevation | link_device_status | mitigate | `link_service.rs:814` device_owner_blocked, вызов `http/link.rs:531`; `t/link_device_status_owner.rs` (disabled/deleted owner) | closed |
| T-52-23-02 | Spoofing/Info | системный прокси | mitigate | `crates/link-app/src/http_client.rs:122` `.no_proxy()`; `crates/link-app/tests/http_no_proxy.rs` | closed |
| T-52-23-03 | DoS | несовместимый протокол | mitigate | `link-app/src/connection.rs:181,822` update_required; `tests/connection_loop.rs::loop_incompatible_protocol_sets_update_required_and_requests_check` | closed |
| T-52-23-04 | Tampering | пути клиента/сервера | mitigate | константы `link_proto::PATH_*`; `t/link_contract_paths.rs::every_client_path_hits_a_real_route` | closed |
| T-52-24-01 | Information disclosure | сырой код пересылки | mitigate | `packages/chat/src/policies/forwardPolicy.ts:73` forwardFailReason, неизвестное → общий текст; `check-chat-forward` | closed |
| T-52-24-02 | Information disclosure | «Информация» вышедшего | mitigate | `packages/chat/src/policies/infoPolicy.ts:10` FROZEN_INFO_TEXT; `check-chat-info` | closed |
| T-52-24-03 | Elevation | '/chat' в десктопе | mitigate | `ui/src/routes.ts:37` `isTauri ? NotFound`; гейт `check-chat-section` S6 + мутация | closed |
| T-52-25-01 | Elevation/Tampering | im_mentions_seen | mitigate | `im_service.rs:1420-1427` активность + членство; `ops:1985-1995` DELETE только `user_id = caller`; `t/im_mentions_edit.rs::mentions_seen_clears_only_callers_rows_and_membership_is_required` | closed |
| T-52-25-02 | Information disclosure | счётчик упоминаний | accept | см. AR-52-07 | closed |
| T-52-25-03 | Tampering | миграция V073 | mitigate | `V073` только CREATE/ADD COLUMN, `user_version = 73`; `it/im_mention_unread_migration.rs::v073_file_is_additive_and_ends_with_user_version` | closed |
| T-52-26-01 | Tampering | подделка сигнала | mitigate | `packages/chat/src/stores/mentionSeen.svelte.ts:48` шлёт только conversationId; сервер чистит строки вызывающего (T-52-25-01) | closed |
| T-52-26-02 | DoS | спам сигналами | mitigate | дедупликация `mentionSeen.svelte.ts:30-34`; гейт K3 | closed |
| T-52-27-01 | Information disclosure | отчёт нагрузки | mitigate | `52-LOAD-RESULT.md` без хостов/IP; аудит приватности phase52 — находок нет | closed |
| T-52-27-02 | DoS | очередь записи | mitigate | `t/chatmod_load.rs:553-564` порог WriteQueueBusy = 0; результат `52-LOAD-RESULT.md:24` (0, пройден) | closed |
| T-52-27-03 | Tampering | тест в обычном прогоне | mitigate | `t/chatmod_load.rs:274` `#[ignore]`; отдельная `[[test]]` `crates/trackly-app/Cargo.toml:149-151` | closed |
| T-52-28-01 | Tampering | ослабление гейтов | mitigate | `52-BOUNDARY-RUN.md:37` освобождений нет, файлы гейтов не менялись | closed |
| T-52-28-02 | Information disclosure | протокол прогона | mitigate | `52-BOUNDARY-RUN.md` только команды/счётчики; аудит приватности | closed |
| T-52-28-03 | Repudiation | «зелёное по своим файлам» | mitigate | `52-BOUNDARY-RUN.md:12-25` отдельные строки svelte-check/fmt/clippy + сплошной прогон | closed |
| T-52-29-01 | Repudiation | потеря позиции долга | mitigate | `52-DEBT-DISPOSITION.md` построчная таблица по фазам с источником и доказательством | closed |
| T-52-29-02 | Tampering | ложный Nyquist | mitigate | `52-DEBT-DISPOSITION.md:36,71`, `52-29-SUMMARY.md:40` статус по перезапущенным командам | closed |
| T-52-29-03 | Information disclosure | артефакт долга | mitigate | аудит приватности + check-privacy PASS | closed |
| T-52-30-01 | Information disclosure | пароли стенда | mitigate | `t/stand_moderation.rs:686-688` только println, пароли случайные; `52-D20-STAND.md:18-19` | closed |
| T-52-30-02 | Elevation | with_idle_secs | mitigate | `svc:155-159` `#[doc(hidden)]`, вызов только `svc:537` (new_with_idle_secs), тесты и стенд; из конфига/env не читается (grep) | closed |
| T-52-30-03 | Repudiation | «проверено» без запуска | mitigate | `52-30-SUMMARY.md:39-47` раздел «проверено API / НЕ проверено» | closed |
| T-52-31-01 | Information disclosure | чек-лист и результаты | mitigate | `52-UAT-CHECKLIST.md:6-14` правило обезличивания, скриншоты не коммитятся; аудит приватности | closed |
| T-52-31-02 | Tampering | проверка поверх рабочей БД | mitigate | `52-UAT-CHECKLIST.md:25-34` только копия, откат восстановлением | closed |
| T-52-31-03 | Repudiation | потеря отложенных пунктов | mitigate | `52-UAT-CHECKLIST.md:45` «Карта дедупликации» | closed |
| T-52-32-01 | Repudiation | автоодобрение | mitigate | `52-32-PLAN.md:9` `autonomous: false` | closed |
| T-52-32-02 | Information disclosure | замечания | mitigate | аудит приватности phase52 + check-privacy PASS | closed |
| T-52-33-01 | Tampering | нечистое дерево | mitigate | `52-BUILDS.md:10` коммит сборки = origin/main | closed |
| T-52-33-02 | Information disclosure | секреты подписи | mitigate | в `52-BUILDS.md`/`52-33-SUMMARY.md` секретов нет (grep), подпись в CI | closed |
| T-52-33-03 | Elevation | случайный релиз | mitigate | `52-BUILDS.md:3,65` тегов нет, черновик; `git tag -l` без 1.5.0/phase52 | closed |
| T-52-33-04 | Tampering | подмена артефакта | mitigate | `52-BUILDS.md:75+` SHA-256 действующих сборок | closed |
| T-52-34-01 | Information disclosure | имена ПК, адреса | mitigate | правило обезличивания; аудит приватности; check-privacy PASS | closed |
| T-52-34-02 | Repudiation | автоодобрение | mitigate | `52-34-PLAN.md:9` `autonomous: false` | closed |
| T-52-34-03 | Tampering | рабочая БД | mitigate | `52-UAT-CHECKLIST.md:25-34` отдельный сервер с копией | closed |
| T-52-35-01 | Information disclosure | ФИО в результатах | mitigate | правило обезличивания; аудит приватности; check-privacy PASS | closed |
| T-52-35-02 | Repudiation | автоодобрение | mitigate | `52-35-PLAN.md:9` `autonomous: false` | closed |
| T-52-35-03 | Elevation | режим остаётся включённым | mitigate | пункт `52-UAT-CHECKLIST.md:598-600`; сервер гасит режим при выходе/перезапуске/таймауте (T-52-40-01/02) | closed |
| T-52-36-01 | Information disclosure | итоговые документы | mitigate | аудит приватности phase52 + check-privacy PASS | closed |
| T-52-36-02 | Repudiation | ложный Complete | mitigate | `.planning/REQUIREMENTS.md:23,162` LNK-11 Pending | closed |
| T-52-36-03 | Tampering | ADR 0004 без RDS | mitigate | `docs/adr/0004-updates-distribution-rds.md:3-6` Accepted со ссылкой на A-12; `52-UAT-RESULTS.md:46` A-12 пройден | closed |
| T-52-37-01 | Elevation | файл без режима | mitigate | `attachments_protocol.rs:140-155` обычная проверка, затем require_mode; `attachment_service.rs:658` Admin + тот же actor; `t/chatmod_attachments.rs::..._admin_without_mode_is_refused...`, `..._manager_and_employee_are_refused...` | closed |
| T-52-37-02 | Information disclosure | заголовки выдачи | mitigate | общий `serve` `http/attachments.rs:265-305` (nosniff, Content-Disposition); `chatmod_attachments_thumb_in_mode_headers_equal_member_branch` | closed |
| T-52-37-03 | Repudiation | скачивание без записи | accept | см. AR-52-08 | closed |
| T-52-37-04 | Information disclosure | имя файла в журнале | mitigate | `svc:1705-1709` detail без имени (только attachment_id и метаданные); `chatmod_attachments_download_log_needs_mode_and_writes_no_file_name` | closed |
| T-52-38-01 | Elevation/Tampering | im_mentions_seen | mitigate | как T-52-25-01 | closed |
| T-52-38-02 | Information disclosure | счётчик упоминаний | accept | см. AR-52-07 | closed |
| T-52-38-03 | Tampering | колонка synthetic | mitigate | `V073:23` DEFAULT 0; реальный mark_read пишет synthetic=0 (`ops:770`), системный — 1 (`ops:169`); `it/im_mention_unread_migration.rs::v073_existing_advances_get_synthetic_zero`, `t/im_message_info.rs` | closed |
| T-52-39-01 | Information disclosure | тексты после выключения | mitigate | registerClear в ForeignFeedBody/store; гейт M26 (+M16) | closed |
| T-52-39-02 | Repudiation | скачивание без записи | mitigate | `packages/attachments/src/host.ts:27-39` страж; `ForeignFeedBody.svelte:289` setDownloadGuard(logDownload); гейт M25 | closed |
| T-52-40-01 | Elevation | ModerationRegistry | mitigate | sweep `supervisor.rs:48`; закрытие при flush/смене роли/отзыве Link (`http/mod.rs:86,92,108,146`, `auth.rs:210,311`, `link.rs:794`); инвентарь `t/session_flush_sites.rs` с мутациями | closed |
| T-52-40-02 | Repudiation | журнал режима | mitigate | `svc:1829` + `context.rs:635`; `t/chatmod_mode_pairing.rs::chatmod_pairing_restart_gets_mode_off_restart_and_desktop_too` | closed |
| T-52-40-04 | Elevation | режим в cookie | mitigate | тест `chatmod_pairing_mode_is_never_written_into_session_data`; комментарий `auth.rs:141-145` | closed |
| T-52-41-01 | Tampering | перестройка журнала | mitigate | `V074` перенос с id, индексы и триггеры заново; `it/im_moderation_via_link_migration.rs::v074_existing_rows_survive_and_ids_are_not_reused`, `v074_log_stays_append_only_with_indexes` | closed |
| T-52-41-02 | Repudiation | Link записан как браузер | mitigate | `V074:11` CHECK с 'link'; `ModKey::Link → Via::Link` (`svc:65-70`); `im_moderation_service_tests.rs::link_key_writes_via_link_with_suffixed_label` | closed |
| T-52-41-03 | Elevation | режим другому пользователю | mitigate | `svc:56-60` user_id в ключе Link + проверка actor в require_mode; `im_moderation_service_tests.rs::close_link_modes_closes_only_stale_modes_of_device` | closed |
| T-52-42-01 | Elevation | модерация из Link не-админа | mitigate | authorize в сервисе; `t/chatmod_link.rs::chatmod_link_manager_and_employee_get_403_on_every_route` | closed |
| T-52-42-02 | Spoofing | подмена канала | mitigate | `http/auth.rs:114` mod_key только по отметке устройства в серверном сеансе; `chatmod_link_key_comes_only_from_the_server_session` | closed |
| T-52-42-03 | Tampering | мусорный заголовок | mitigate | `http/link.rs:72,176-180` длина ≤ 64 и ASCII; `chatmod_link_header_neither_selects_the_channel_nor_accepts_garbage` | closed |
| T-52-42-04 | Repudiation | режим после закрытия Link | mitigate | `http/link.rs:227` close_link_modes при входе; sweep; `chatmod_link_new_run_and_logout_close_the_mode_with_their_reasons` | closed |
| T-52-43-01 | Elevation | лишние маршруты прокси | mitigate | `api_proxy.rs:27-45` точный список; тесты `:197-223` | closed |
| T-52-43-02 | Spoofing | can_moderate в webview | accept | см. AR-52-09 | closed |
| T-52-43-03 | Information disclosure | id запуска на диске/в логе | mitigate | `link-app/src/http_client.rs:24` LazyLock в памяти, единственное использование — заголовок `:188` | closed |
| T-52-44-01 | Information disclosure | переезд потерял очистку | mitigate | гейты M16, M26 на путях `packages/chatmod`; selftest с мутантами зелёный | closed |
| T-52-44-02 | Tampering | гейт ослаб после переезда | mitigate | selftest `check-chat-moderation` (мутации реальных файлов, уникальные якоря) | closed |
| T-52-45-01 | Repudiation | скачивание после переноса стража | mitigate | M25 на `ForeignFeedBody.svelte:289` | closed |
| T-52-45-02 | Information disclosure | чужие тексты после выключения | mitigate | M16, M26 на теле ленты (`ForeignFeedBody.svelte:284`) | closed |
| T-52-46-01 | Information disclosure | чужое в скрытом DOM | mitigate | `link-ui/src/lib/moderation.svelte.ts`; гейт S9 (трей/уход с экрана стирают чужое) | closed |
| T-52-46-02 | DoS | зацикливание эффекта | mitigate | поведенческий гейт `check-mode-sync-effect` S1-S8 (R-1) | closed |
| T-52-46-03 | Elevation | пункт виден не админу | mitigate | гейт LM1 (`{#if canModerate}` от сервера), `link-app/tests/auth_flow.rs::can_moderate_comes_from_the_login_response_on_every_path`; права на сервере | closed |
| T-52-47-01 | Information disclosure | раскрытый текст | mitigate | `link-ui/src/components/moderation/DeletedTab.svelte:130` registerClear; LM8 | closed |
| T-52-47-02 | Tampering | стирание по Enter | mitigate | `LkConfirm.svelte:35` фокус на «Отмена» | closed |
| T-52-48-01 | Tampering | не тот Автор | mitigate | гейт LM10 (только явный выбор строки) | closed |
| T-52-48-02 | Elevation | назначение без прав | accept | см. AR-52-10 | closed |
| T-52-49-01 | Information disclosure | чужое в чате Link | mitigate | гейт LM13 (изолированный стор, общая ForeignFeedBody) | closed |
| T-52-49-02 | Repudiation | скачивание без записи | mitigate | общий страж `ForeignFeedBody.svelte:289`; M25 | closed |
| T-52-49-03 | Repudiation | двойная запись открытия | mitigate | гейт LM14 (loading + ранний возврат) | closed |
| T-52-50-01 | Information disclosure | чек-лист | mitigate | аудит приватности phase52 + check-privacy PASS | closed |
| T-52-51-01 | Tampering | ослабление гейтов | mitigate | `52-51-SUMMARY.md:29` код/гейты/белые списки не менялись; `52-BOUNDARY-RUN.md:37` | closed |
| T-52-51-02 | Repudiation | «проверено» без наблюдения | mitigate | `52-51-SUMMARY.md:44` явная строка UNVERIFIED | closed |
| T-52-52-01 | Repudiation | прочитано, но не показано | mitigate | гейт LM17 (chatHidden, syncOpenId) | closed |
| T-52-52-02 | DoS | ошибки модерации не видны | mitigate | гейт LM16 (ChatToastHost/NotifyToastHost вне скрытого узла) | closed |

*Status: open · closed*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| AR-52-01 | T-52-05-03 | В надгробии остаются только id, seq, created_at и conversation_id; автор, client_msg_id, пересылка, ответ и тексты обнулены (`ops:1518-1523`, RESEARCH A7) | план 52-05 | 2026-12-25 |
| AR-52-02 | T-52-08-03 | Уже показанное системное уведомление ОС не отзывается при стирании (U-WR-09, исключено D-19); новых уведомлений по стёртому нет | план 52-08 | 2026-12-25 |
| AR-52-03 | T-52-19-03 | Администратор видит ФИО сотрудников в поиске Автора — те же правила отбора, что в обычном чате | план 52-19 | 2026-12-25 |
| AR-52-04 | T-52-20-02 | Изменений доступа нет, только клиентская логика очереди заявок | план 52-20 | 2026-12-25 |
| AR-52-05 | T-52-21-03 | Скрипт аудита не читает изображения; скриншоты с реальными данными не коммитятся (правило `52-UAT-CHECKLIST.md:14`; в каталоге фазы изображений нет) | план 52-21 | 2026-12-25 |
| AR-52-06 | T-52-22-03 | Потолок скана короткого поиска сохранён; меняется только признак has_more | план 52-22 | 2026-12-25 |
| AR-52-07 | T-52-25-02, T-52-38-02 | Счётчик упоминаний раскрывает пользователю только его собственные упоминания | планы 52-25, 52-38 | 2026-12-25 |
| AR-52-08 | T-52-37-03 | Просмотр и скачивание неотличимы по HTTP; журнал скачивания пишется по явному вызову клиента (страж M25), ограничение задокументировано (Q4) | план 52-37 | 2026-12-25 |
| AR-52-09 | T-52-43-02 | Подмена can_moderate в webview влияет только на видимость пункта; права проверяет сервер (T-52-42-01) | план 52-43 | 2026-12-25 |
| AR-52-10 | T-52-48-02 | Права на назначение Автора проверяет сервер (authorize ModerateChat, T-52-17-01) | план 52-48 | 2026-12-25 |

---

## Unregistered Flags

Нет. Все 17 секций `## Threat Flags` в SUMMARY (52-04…52-40) сообщают «нет новой поверхности» и ссылаются на
существующие ID реестра.

Информационно (не блокер): план 52-02 объявлял пропуск модерации в Link-прокси по префиксу `chatmod_`; по решению
D-25 (план 52-43) это заменено более строгим точным списком `CHATMOD_ALLOWED`. План 52-08 указывал правку в
`notifyBridge.svelte.ts`, фактически мера стоит в общем `packages/chat/src/stores/notifier.svelte.ts` (отклонение
описано в 52-08-SUMMARY). Гейт «M19» из планов 52-16/52-39 реализован под номером M26.

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-25 | 157 | 157 | 0 | gsd-security-auditor (ASVS L1; grep/Read по коду и тестам; node-гейты check-chat-moderation, check-link-moderation, check-mode-sync-effect, check-chat-mention-seen, check-transport-hooks, check-transport-tauri, check-chat-render-safety, check-chat-menu, check-chat-pending-behavior, check-chat-info, check-chat-forward, check-workspace-boundaries, check-link-state, check-link-notify, audit-artifacts-privacy --scope phase52, check-privacy — все зелёные; cargo test не запускался) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-25
