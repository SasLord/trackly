---
phase: 47
slug: chat-server-model
status: draft
threats_open: 1
asvs_level: 1
created: 2026-12-08
---

# Фаза 47 — Безопасность

> Контракт безопасности фазы: реестр угроз, принятые риски, журнал аудита.
> Реестр составлен при планировании (`register_authored_at_plan_time: true`): 18 планов, 77 уникальных угроз.
> Решения: 65 `mitigate`, 12 `accept`, `transfer` нет.
> **Итог: закрыто 76, открыта 1 — T-47-11-01, серьёзность medium** (раздел «Открытые угрозы»). Порог блокировки проекта — high.
> Каждая угроза `mitigate` проверена по коду HEAD (`60d59019`), а не по SUMMARY. Названные тесты существуют в репозитории.
> Планы 47-11..47-18 меняли поведение ранних планов, поэтому доказательства взяты из текущего кода.

Правило вердикта. `open` — объявленная защита в HEAD отсутствует или объявленное поведение достижимо нарушается. `closed` с замечанием — объявленное выполнено, а остаток либо не объявлялся, либо проявится только в будущем коде.

---

## Границы доверия

| Граница | Описание | Что пересекает |
|---------|----------|----------------|
| браузер / Link -> `/api/v1/im_*` (12 маршрутов) | недоверенные id бесед, людей и сообщений, строка поиска, название | `conversationId`, `userIds`, `query`, `title`, `replyToId` |
| клиент -> `im_send` | документ сообщения — недоверенный JSON | `doc` / `text`, упоминания, ссылки |
| хранилище -> рендер (Фазы 48/49) | сохранённое тело увидят все участники | канонический JSON, `body_text` |
| cookie сессии -> личность | cookie несёт снимок личности на момент входа, он устаревает | `user_id`, роль |
| админ-действие -> сессии, комнаты, собеседники | отключение и удаление должны отзывать сессии, выводить из комнат, извещать собеседников | `is_active`, `deleted_at_utc`, сигналы |
| AD -> `reject_ad_register` | отклонение принятой регистрации мягко удаляет пользователя | статус учётной записи |
| исключённый участник -> `im_sync` / `im_list` | после выхода содержимое не выдаётся | окно `[visible_from_seq, left_seq]`, снимки ревизий |
| WS-сигнал -> клиент | сигнал чата несёт только id беседы и ревизию | `conversationId`, `rev` |
| сервис -> SQLite | значения клиента попадают в запросы только параметрами | SQL-параметры |
| `users.full_name`, название комнаты -> сообщения и системные строки | имя и название видят все участники | ФИО, название |
| JS-зеркало -> редактор Фазы 49 | вердикт клиента ничего не гарантирует | результат `validateDoc` |
| тесты и гейты -> исходники | гейты читают исходники и держат инварианты | — |
| артефакты -> публичный репозиторий | утечка остаётся в истории git | риск реальных данных |

---

## Открытые угрозы

### T-47-11-01 — старая cookie оживает после повторного включения (medium)

**Что объявлено.** Граница доверия плана 47-11: «отключение/удаление должно отзывать уже выданные сессии». Поведение Test 4 того же плана: «после отключения cookie остаётся мёртвой и после повторного включения».

**Что в коде.** Митигация из колонки реестра на месте: `http/mod.rs:78-97` проверяет активность на каждом запросе и делает `flush()`. Пока пользователь отключён или удалён, доступа к чату у него нет. Но отзыв ленивый:

- `update_user` (`auth.rs:2053`) и `delete_user` (`:2152`) отзывают только входы Link; строки `sessions` не трогает никто;
- `SessionIdentity` хранит только `user_id` и роль, поэтому отличить сессию «до отключения» нечем;
- если за время отключения с cookie не пришло ни одного запроса, строка остаётся. После включения `refresh_session_role` видит активного пользователя и сам обновляет роль до текущей;
- `create_user` оживляет мягко удалённый логин под **тем же id** (`auth.rs:2609-2619`). Старая cookie получает права новой учётной записи, вплоть до admin. Смена пароля не помогает;
- ошибка самого `flush()` проглатывается (`let _ =`), строка тогда тоже переживёт отключение.

**Почему это не закрыто тестом.** `im_session_revocation.rs::revoked_cookie_stays_dead_after_reenable` между отключением и включением сам шлёт `im_list`, и этот запрос удаляет сессию. Объявленное поведение проверено только в частном случае.

**Почему medium, а не high.** Нужны одновременно: старая cookie на руках, простой всё время отключения, включение той же записи администратором до истечения срока (30 дней без активности). Отключённый доступа не получает. Link не затронут: входы отзываются сразу, `link_guard` проверяет их на каждом запросе.

**Минимальное исправление.** Счётчик поколения сессий у пользователя (колонка в `users`): увеличивать при отключении, удалении и всех оживлениях (желательно и при смене пароля), хранить в `SessionIdentity`, при расхождении делать `flush()`. Тест: отключить, включить, **затем** первый запрос — 401; то же для удаления и повторного создания логина.

**Статус.** В ROADMAP (Фаза 48) записано «GWR-02: до выкладки в LAN». Это обязательство исправить, а не принятие риска. Аудитор риск за пользователя не принимает.

---

## Реестр угроз

Сокращения: `im` = `crates/trackly-core/src/domain/im.rs`, `doc` = `…/domain/im_doc.rs`, `lnk` = `…/domain/im_link.rs`, `ops` = `crates/trackly-infra/src/repos/im_ops.rs`, `sql` = `…/repos/im_sqlite.rs`, `svc` = `crates/trackly-app/src/services/im_service.rs`, `auth` = `…/services/auth.rs`, `req` = `…/services/request_service.rs`, `hm` = `crates/trackly-app/src/http/mod.rs`, `at/` = `crates/trackly-app/tests/`, `it/` = `crates/trackly-infra/tests/`, `par` = `ui/scripts/check-chat-doc-parity.mjs`. «З.N» — номер замечания аудитора.

### Планы 01–10

| Threat ID | Кат. | Компонент | Решение | Доказательство | Статус |
|-----------|------|-----------|---------|----------------|--------|
| T-47-01 | T | normalize_room_title | mitigate | `im:119-134` trim, 1..=80 знаков, `is_control`; вызов `ops:168`. Тест `im.rs::room_title_rules` | closed |
| T-47-02 | I | name_matches | mitigate | `im:110-116` принимает только ФИО; вызов `svc:493`. Тест `at/im_people.rs::im_people_response_has_no_login` | closed |
| T-47-03 | D | ADD_MEMBERS_MAX_PER_OP | mitigate | `im:88`; проверки `svc:537,571`, `ops:178,267`. Тест `at/im_rooms.rs::im_room_member_limits` | closed |
| T-47-04 | T/E | validate_doc | mitigate | `doc:173-192` узлы, `:230,357` ключи, `:308-329` метки, `:370-379` атрибуты; любое нарушение — `Err`. Тесты `im_doc.rs::golden_chat_doc_fixture`, `at/im_doc_xss.rs::external_image_and_event_handlers_rejected_by_name` | closed |
| T-47-05 | T | is_allowed_href | mitigate | `lnk:27-38` явные кодовые точки, `:87` `.`/`?`, `:99-118` file с хостом, `:165-170` allowlist схем. Тесты `im_link.rs::golden_href_cases`, `at/im_doc_xss.rs::dangerous_hrefs_rejected_by_name` | closed |
| T-47-06 | I | image/attachment | mitigate | `doc:377` единственный атрибут `attachmentId`, иной — `unknown_attr` (`:246`). Тест тот же, что у T-47-04. Привязка id к беседе — вход Фазы 49 | closed |
| T-47-07 | T | дубли ключей JSON | mitigate | `doc:584` `value.to_string()`; в БД идёт он (`svc:268,401`). Тесты `canonical_json_collapses_duplicate_keys`, `at/im_doc_xss.rs::duplicate_keys_rejected` | closed |
| T-47-08 | D | размер/глубина/узлы | mitigate | `doc:550` байты до парсинга, `:347` глубина до рекурсии, `:351` узлы, `:576` знаки. Тест `oversized_raw_rejected_before_parse`, gen-кейсы фикстуры | closed |
| T-47-09 | S | userinfo / bidi в ссылке | mitigate | `lnk:47-49,127` `@` в authority, `:109` в file, `:27-38` управляющие и bidi. Мутант «userinfo» в `par` | closed |
| T-47-10 | T | V063 | mitigate | `migrations/V063__im_rooms.sql`: только ADD COLUMN / CREATE / INSERT в FTS, последняя строка `PRAGMA user_version = 63;`. Тесты `it/im_migration.rs::migration_files_end_with_user_version`, `v063_file_is_additive_and_backfills_fts` | closed |
| T-47-11 | E | uq_im_members_one_creator | mitigate | V063:12-14. Тест `it/im_migration.rs::v063_one_active_creator_per_room` | closed |
| T-47-12 | I | active_users_on | mitigate | `sql:402-418`: `id, full_name`, четыре исключения в SQL. Тест `it/im_repo.rs::successors_and_people_filter_inactive_system_deleted` | closed |
| T-47-13 | I | im_message_revisions | accept | AR-01 | closed |
| T-47-14 | T | im_messages_fts | accept | AR-02 | closed |
| T-47-15 | T | расхождение Rust/JS | mitigate | общая `scripts/fixtures/chat-doc/cases.json`; `par` и `--selftest` в `ui` lint, шаг `pnpm lint` в `ci-fast.yml:166`. Прогон аудитора: 173 + 111, 0 расхождений; 9 мутантов краснят | closed |
| T-47-16 | T | ослабленный гейт | mitigate | `ui/scripts/check-lint-selftest-wiring.mjs` [W1]/[W2]. Прогон аудитора: OK, 88 гейтов | closed |
| T-47-17 | E | зеркало вместо защиты | accept | AR-03 | closed |
| T-47-18 | E | require_author_on | mitigate | `ops:122-156` роль из `im_members` на той же транзакции. Тест `at/im_rooms.rs::im_room_only_author_manages_membership` | closed |
| T-47-19 | I | чужая беседа | mitigate | `ops:138` не участник — NotFound. Тест `at/im_membership.rs::non_member_gets_not_found_even_admin` | closed |
| T-47-20 | T | порядок UPDATE ролей | mitigate | `ops:332-335,448-449` сначала member, затем creator. Тест `it/im_ops.rs::transfer_author_demotes_before_promoting`: обратный порядок падает на UNIQUE | closed |
| T-47-21 | D | add_members_on | mitigate | `ops:267`, `svc:571`. Тесты `im_room_member_limits`, `im_room_150_members_is_fine` | closed |
| T-47-22 | R | история состава | mitigate | `ops:74-109` `push_system_on`: ФИО на момент события, actor/target. Тест `at/im_system_messages.rs::im_system_chain_matches_d06_literals_in_order`. З.8 | closed |
| T-47-23 | E | отключённый в комнате | mitigate | `ops:464-483` `detach_user_on`; кандидаты `sql:370` только активные. Тест `it/im_ops.rs::detach_skips_disabled_successor_candidates` | closed |
| T-47-24 | E | add/remove/transfer | mitigate | `ops:260,380,435` `require_author_on` внутри писателя. Тесты `at/im_http.rs::im_room_lifecycle_roles_and_members`, `at/im_author_role.rs::im_author_transfer_rejects_bad_targets_and_non_author` | closed |
| T-47-25 | I | im_people_search | mitigate | `svc:490-499` только `userId` + `fullName`; фильтр `sql:409`. Тест `at/im_http.rs::im_people_search_filters_and_hides_login` | closed |
| T-47-26 | I | IDOR conversationId | mitigate | `svc:283,690,730`, `ops:138,413` не участник — 404; `svc:695` вышедший — 403. Тесты `at/im_sync.rs::foreign_conversation_is_not_disclosed`, `at/im_pins.rs::im_pin_foreign_conversation_is_404` | closed |
| T-47-27 | D | members_add, people_search | mitigate | `svc:571`, `:481-483` clamp 1..=50 (`im:92`) | closed |
| T-47-28 | T | гонка закрепления | mitigate | `svc:727-747` счёт и вставка в одной транзакции единственного писателя; `im:90`. Тест `at/im_pins.rs::im_pin_limit_is_ten_with_d16_text` | closed |
| T-47-29 | R | подмена маршрута | mitigate | `at/im_http.rs:45-50` помощник `post` требует JSON (кроме 401). `new_routes_require_session_and_user_id` обходит 10 маршрутов с cookie без user_id (403 + JSON), `im_send`/`im_sync` покрыты своими тестами: все 12 | closed |
| T-47-30 | E | отключённый участник | mitigate | `detach_user_on` до commit: `auth:2038,2143`, `req:1170`. Аудитор поискал `UPDATE users` по всем `crates/*/src`: других файлов нет. Тесты `at/im_disable_paths_gate.rs::gate_on_real_sources`, `mutation_new_disabling_site_is_red`. Границы гейта — З.4 | closed |
| T-47-31 | T | комната без Автора | mitigate | `ops:330-346` автопередача и автоархив; UNIQUE V063. Тесты `at/im_user_disable.rs::disabled_author_hands_role_to_oldest_member_after_disable_line`, `sole_member_disabled_archives_room` | closed |
| T-47-32 | I | отключённый получает сообщения | mitigate | `sql:222-224` `left_at_utc` + `left_seq` вместе; получатели `sql:203` только действующие; в диалог с отключённым писать нельзя (`svc:320`). Тест `member_leaves_rooms_with_line_and_signal_on_every_path` | closed |
| T-47-33 | R | отключение без следа | mitigate | `ops:476` `MemberDisabled`, `im:179`. Тест `at/im_system_messages.rs::im_system_disabled_member_line_and_signal` | closed |
| T-47-34 | T | гейт ослаблен | mitigate | `at/im_disable_paths_gate.rs`: `mutation_drop_call_*`, `mutation_move_after_commit_*`; якорь `count == 1` в `mutate_in_fn`; вакуум — `gate_on_real_sources` (n >= 3) | closed |
| T-47-35 | T/E | stored XSS | mitigate | `svc:263` `validate_doc` до писателя; канонический JSON. Тест `at/im_doc_xss.rs::fixture_corpus_through_im_send` сверяет число строк и `last_seq` | closed |
| T-47-36 | I | чужой replyToId | mitigate | `svc:328-333` + `sql:651-667`. Тест `at/im_read_only.rs::reply_to_must_be_in_same_conversation_window` | closed |
| T-47-37 | E | @все | mitigate | `svc:336-340` внутри замыкания писателя. Тест `mention_all_only_author_or_admin` | closed |
| T-47-38 | T | архив / отключённый собеседник | mitigate | `svc:303-327` `can_post_in` в писателе по актуальному `users`. Тесты `archived_room_rejects_send_and_lists_reason`, `dialog_with_disabled_peer_is_read_only_both_ways_and_recovers` | closed |
| T-47-39 | S | клиентский body_text | mitigate | `svc:268-269,401-402` пишутся канон и проекция сервера. Тест `at/im_doc_xss.rs::client_body_text_is_ignored_and_projection_is_server_side` | closed |
| T-47-40 | D | огромный документ | mitigate | см. T-47-08; ветка text — `svc:255`; тело запроса ограничено умолчанием axum | closed |
| T-47-41 | I | правка после выхода | mitigate | `sql:787-806` снимок на `left_seq` либо надгробие; превью — `svc:128-129`. Тесты `at/im_sync.rs::edit_after_leaving_is_not_delivered`, `removed_member_list_preview_shows_pre_edit_text` | closed |
| T-47-42 | I | сообщения после left_seq | mitigate | `svc:830,839-869` от членства вызывающего; `sql:828-831` `seq <= hi`. Тест `it/im_repo.rs::left_view_hides_messages_after_exit` | closed |
| T-47-43 | T | UPDATE без снимка | mitigate | гейт D `at/im_changed_gate.rs::gate_revisions_on_real_sources`, `mutation_content_update_without_snapshot_is_red` | closed |
| T-47-44 | T | регрессия публикации | mitigate | `gate_changed_is_published_after_the_writer_await_on_real_source`; мутации удаления и перестановки (`mutation_removing_publish_in_leave_is_red`, `mutation_permuting_publish_before_the_writer_in_leave_is_red`) | closed |
| T-47-45 | I | Фаза 50 без снимка | mitigate | гейт D обходит все `crates/*/src`; `mutation_snapshot_after_update_is_red`, `mutation_message_delete_without_snapshot_is_red` | closed |
| T-47-46 | I | реальные данные в тестах | mitigate | `check-privacy --hashes` — PASS, 0 (прогон аудитора); имена в просмотренных `at/im_*` вымышленные | closed |
| T-47-47 | T | вакуумный гейт | mitigate | `gate_changed_inventory_is_not_vacuous`, n >= 1 в `gate_revisions_on_real_sources`, `reviving_inventory_is_not_vacuous` | closed |

### Планы 11–18 (закрытие пробелов)

| Threat ID | Кат. | Компонент | Решение | Доказательство | Статус |
|-----------|------|-----------|---------|----------------|--------|
| T-47-11-01 | E/I | refresh_session_role, im_* | mitigate | Есть: `hm:78-97`, тесты `at/im_session_revocation.rs::disabled_user_session_is_revoked`, `deleted_user_session_is_revoked`. Нет: отзыва сессии, не использованной за время отключения. См. «Открытые угрозы» | **open (medium)** |
| T-47-11-02 | D | сбой БД | mitigate | `hm:100` `Err(_) => {}` сессию не трогает. Второй эшелон — T-47-12-01 | closed |
| T-47-11-03 | D | публичные маршруты | mitigate | `hm:82,97,104` flush и `next.run`. Тест `public_route_not_broken_by_stale_cookie` | closed |
| T-47-11-04 | I | открытый WS отключённого | accept | AR-04, формулировка уточнена | closed |
| T-47-12-01 | E | caller-методы ImService | mitigate | `require_active_caller_on` (`ops:55`) первым в 12 методах: `svc:281,489,519,550,583,610,636,662,687,729,761,824`; `send` делегирует. Тесты `at/im_caller_active_gate.rs::every_caller_method_checks_active_caller`, `at/im_caller_active.rs::disabled_caller_is_unauthorized_everywhere_and_changes_nothing` | closed |
| T-47-12-02 | S | новый метод без проверки | mitigate | `mutant_new_caller_fn_without_check_is_red`: любая функция с `caller: &Identity` вне инвентаря краснит. Границы — З.4 | closed |
| T-47-12-03 | I | open_dialog к существующему | accept | AR-05 | closed |
| T-47-12-04 | T | TOCTOU активности | accept | AR-06, формулировка уточнена | closed |
| T-47-13-01 | T | is_allowed_href | mitigate | `lnk:53-60,142`. Мутант «кавычки и скобки в пути http(s)» в `par` | closed |
| T-47-13-02 | I | NTLM через UNC/file | accept | AR-07 | closed |
| T-47-13-03 | S | localhost. / 0.0.0.0 | mitigate | `lnk:64-77`. Тест `im_link.rs::trailing_dot_loopback_normalised`, мутант «хвостовая точка». З.7 | closed |
| T-47-13-04 | T | расхождение Rust/JS | mitigate | `par` `MIN_HREF = 111` равно фактическому числу; мутанты | closed |
| T-47-14-01 | S | check_text, подпись | mitigate | `doc:128-141` — точный перечень из must_haves плана, bidi покрыт полностью; `:143,435,467,491`; мутант «bidi/невидимые». Неполнота перечня — З.2 | closed |
| T-47-14-02 | S | normalize_room_title | mitigate | `im:128-130` тот же предикат. Тест `room_title_rejects_spoofing_chars_allows_zwj`. З.2 | closed |
| T-47-14-03 | T | расхождение набора | mitigate | `docSchema.ts:273-285` совпадает с `doc:130-140`; `MIN_OK 41 + MIN_REJECT 132 = 173`; мутант «ZWJ» | closed |
| T-47-14-04 | S | гомоглифы | accept | AR-08 | closed |
| T-47-14-05 | S | U+200D разрешён | accept | AR-09 | closed |
| T-47-15-01 | S | подпись упоминания | mitigate | `svc:356-390` имена из `users` в той же транзакции; `doc:609-640`. Тест `at/im_http.rs::im_send_mention_label_comes_from_users_not_client` | closed |
| T-47-15-02 | T | имя нарушает схему | mitigate | `doc:594-607` очистка и обрезка, `:658` повторный `validate_doc`. Тест `relabel_sanitizes_and_truncates_names` | closed |
| T-47-15-03 | I | сообщения об ошибке | mitigate | `svc:265,386` в журнал только `code`; `error_axum.rs` ответы не логирует. Тест `im_send_text_normalizes_line_endings_and_reports_field` | closed |
| T-47-15-04 | D | CRLF-раздувание | accept | AR-10 | closed |
| T-47-16-01 | E/T | публичные мутаторы | mitigate | в `svc` функций нет; гейт `gate_no_bypass_mutators_in_production_service`, `mutation_returned_bypass_mutator_is_red`. Устаревшая шапка `svc:4` — З.8 | closed |
| T-47-16-02 | T | тестовые помощники | accept | AR-11 | closed |
| T-47-17-01 | R | рассинхрон read-only диалога | mitigate | публикация после commit `auth:756,800,1554,2051,2150`, `req:1088,1218`; сводка `svc:881`. Тесты `at/im_sync.rs::dialog_summary_reflects_peer_disable_and_return_at_current_cursor`, `at/im_user_disable.rs::dialog_peer_gets_changed_on_reenable_via_update`. Объявлена серверная сторона; ADR — З.1 | closed |
| T-47-17-02 | I | сигнал отключённому | mitigate | `ops:502-508`. Тест `dialog_peer_gets_changed_on_every_disable_path_and_disabled_gets_none` | closed |
| T-47-17-03 | T | новый путь оживления | mitigate | `REVIVES`/`EXEMPT`, тесты `mutation_new_reviving_site_is_red`, `mutation_drop_dialog_call_is_red_on_every_path`. В HEAD покрыты все места. Слова «ОТ репозитория» неточны — З.4 | closed |
| T-47-17-04 | D | рост ответа sync | accept | AR-12 | closed |
| T-47-18-01 | I | тесты, фикстуры, артефакты | mitigate | `check-privacy --hashes` — PASS (прогон аудитора); шаг в `ci-fast.yml:31` | closed |
| T-47-18-02 | R | отложенное теряется | mitigate | `.planning/ROADMAP.md:664` (WR-03, IN-01), `:688` (WR-06, IN-03) | closed |
| T-47-18-03 | T | «зелено по своим файлам» | mitigate | `47-VERIFICATION.md`: полный прогон workspace на HEAD, 3777 passed, 0 failed. Аудитор полный прогон не повторял | closed |

---

## Журнал принятых рисков

Обоснования сверены с кодом HEAD. Новых принятий аудитор не добавлял.

| Risk ID | Угроза | Обоснование и проверка | Кто принял | Дата |
|---------|--------|------------------------|------------|------|
| AR-01 | T-47-13 | Таблицу ревизий пишут только тесты: у `snapshot_message_revision_on` нет вызовов в `crates/*/src`. Чтение уже есть (`sql:796`) и ограничено окном самого участника | план 47-03 | 2026-12-08 |
| AR-02 | T-47-14 | FTS — производный индекс. `MATCH` по нему в коде нет, есть только INSERT (`sql:627`). Экранирование ввода — задача Фазы 50 | план 47-03 | 2026-12-08 |
| AR-03 | T-47-17 | Зеркало не защита: это сказано в `docSchema.ts:3,628`; в `ui/src` его никто не импортирует | план 47-04 | 2026-12-08 |
| AR-04 | T-47-11-04 | Живой WS отключённого держится до разрыва. Принято **для сигналов чата**: только `conversationId` и `rev`, после отключения не приходят. **Уточнение:** «только id» неверно для общего канала `WsEvent`: бывший admin/manager продолжит получать `requester_name`, `actor_name`, `printer_name` (тел сообщений нет). Общий отзыв WS план вынес за Фазу 47. З.3 | план 47-11 | 2026-12-08 |
| AR-05 | T-47-12-03 | `dialog_key` строится от id вызывающего (`ops:238`), отдаётся сводка его собственного диалога | план 47-12 | 2026-12-08 |
| AR-06 | T-47-12-04 | Писатели проверяют активность в своей транзакции. **Уточнение:** читатели (`svc:489,687,761,824`) проверяют до открытия транзакции чтения, то есть не в одном снимке. Окно — доли миллисекунды, следующий запрос закрывает middleware; риск прежний | план 47-12 | 2026-12-08 |
| AR-07 | T-47-13-02 | NTLM-хэш при переходе на внешний UNC/file грамматикой не закрыть. Записано в `lnk:15-17` и во входных условиях Фазы 49 (`ROADMAP.md:664`). Рендера ссылок ещё нет | план 47-13 | 2026-12-08 |
| AR-08 | T-47-14-04 | Гомоглифы вне границы валидатора схемы; закрытая LAN-организация | план 47-14 | 2026-12-08 |
| AR-09 | T-47-14-05 | ZWJ порядок не меняет и нужен составным эмодзи. Одиночный ZWJ как «пустое название» обоснование не рассматривало — З.2 | план 47-14 | 2026-12-08 |
| AR-10 | T-47-15-04 | Длина считается после нормализации (`svc:250-257`), лимит прежний. Тест порядка вакуумен — З.6 | план 47-15 | 2026-12-08 |
| AR-11 | T-47-16-02 | Помощники живут только в `at/im_support/mod.rs:200,267,294`; продакшн проверяют тесты через маршруты | план 47-16 | 2026-12-08 |
| AR-12 | T-47-17-04 | Сводка диалога при актуальном курсоре идёт без сообщений (`svc:881-883`), но с превью последнего. Число диалогов ограничено составом организации | план 47-17 | 2026-12-08 |

*Принятые риски не поднимаются повторно в следующих аудитах.*

---

## Флаги угроз из SUMMARY

| Источник | Флаг | Сопоставление |
|----------|------|---------------|
| 47-17 | «Нет новых поверхностей» | информационно; соответствует T-47-17-02 |

В остальных SUMMARY раздела `## Threat Flags` нет. Незарегистрированных флагов нет.

---

## Замечания аудитора (угроз реестра не открывают)

1. **GWR-01, ADR 0003 §7 противоречит коду.** ADR велит игнорировать сигнал с `rev <= cursor` и не ждать актуальных бесед в sync; код для диалогов делает обратное. T-47-17-01 объявляла серверную сторону, она есть. Клиент, написанный по ADR, вернёт рассинхрон; сервер при этом по-прежнему ответит 403. Условие записано для Фазы 48, но по ADR пойдёт и Link: исправить до первого клиента.
2. **GWR-04, набор невидимых символов неполон.** План объявил точный перечень, код его выполняет, поэтому T-47-14-01/02 закрыты. Вне перечня остались U+00AD, U+115F, U+1160, U+180E, U+206A..U+206F, U+3164, U+FFA0 и одиночный U+200D: комната с пустым на вид названием или видимо пустое сообщение возможны. Порядок текста они не меняют, подпись упоминания всё равно из `users`. Серьёзность low, вход Фазы 49.
3. **Живой WS бывшего admin/manager** (см. AR-04). Имена из общего канала идут до разрыва соединения. Этот остаток никем отдельно не принят; разумно закрыть вместе с T-47-11-01: рвать WS пользователя при отключении.
4. **GIN-02, границы гейтов.** (а) `im_disable_paths_gate` читает только `auth.rs` и `request_service.rs`; слова «инвентарь ОТ репозитория» (T-47-17-03) и «ловит новый путь» (T-47-30) верны лишь внутри них. Сегодня третьего файла нет, проверено поиском. Обход всех `src` уже написан в `im_changed_gate::workspace_sources`, его можно переиспользовать. (б) `im_caller_active_gate` не требует `?` после вызова и видит только параметр `caller: &Identity`. Текущие методы держат поведенческие тесты `im_caller_active`.
5. **GWR-03.** Вставленный текст с U+202A и подобными отклоняется целиком. Это удобство ввода, а не угроза реестра; вход Фазы 49.
6. **GIN-03, вакуумный тест.** В `im_send_text_normalizes_line_endings_and_reports_field` случай n4 ставит CRLF в начало, их срезает `trim`. Порядок «нормализация, затем длина» подтверждён чтением кода, не тестом.
7. **GIN-01, GIN-05, GIN-06 и GIN-04.** GIN-01: системный «Администратор» может открыть диалог (угрозы реестра нет). GIN-05: числовые формы loopback проходят; T-47-13-03 объявляла только `localhost.` и `0.0.0.0`. GIN-06: `issue_sso_session` не вызывает `cycle_id()` — риск фиксации сессии существовал до фазы, стоит закрыть отдельной задачей. GIN-04: служебные слова в текстах ошибок, на безопасность не влияет.
8. **Мелочи.** Шапка `svc:4` ещё описывает удалённые мутаторы. У строки «Участник отключён» `actorUserId` пуст: кто отключил, видно в `audit_log`, а не в чате (T-47-22).

---

## Журнал аудита безопасности

| Дата аудита | Всего угроз | Закрыто | Открыто | Кто проводил |
|-------------|-------------|---------|---------|--------------|
| 2026-12-08 | 77 | 76 (64 mitigate + 12 accept) | 1 (medium) | gsd-security-auditor (ASVS L1, block_on: high) |

Метод: чтение кода HEAD `60d59019` и поиск по репозиторию. T-47-11-01 установлена чтением кода, отдельный воспроизводящий тест не писался (исходники для аудитора только на чтение). Прогоны аудитора, по одному процессу cargo:

| Команда | Результат |
|---------|-----------|
| `cargo test -p trackly-core --lib domain::im` | 26 passed, 0 failed |
| `cargo test -p trackly-infra --test infra_tests im_` | 48 passed, 0 failed |
| `cargo test -p trackly-app --test app_gates im_` | 43 passed, 0 failed |
| `cargo test -p trackly-app --test app_server im_` | 112 passed, 0 failed |
| `check-chat-doc-parity.mjs` и `--selftest` | PASS; 9 мутантов краснят |
| `check-lint-selftest-wiring.mjs` | OK, 88 гейтов |
| `check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | PASS, 0 нарушений |

---

## Подпись

- [x] У всех угроз есть решение (mitigate / accept / transfer)
- [x] Принятые риски записаны в журнал
- [ ] `threats_open: 0` подтверждено — открыта T-47-11-01 (medium)
- [ ] `status: verified` выставлен во frontmatter

**Утверждение:** pending. Нужно исправить T-47-11-01 либо явное принятие риска пользователем.
