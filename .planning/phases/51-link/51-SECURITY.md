---
phase: 51
slug: link
status: verified
threats_total: 99
threats_closed: 99
threats_open: 0
asvs_level: 1
block_on: high
register_authored_at_plan_time: true
created: 2026-12-18
---

# Фаза 51 — Безопасность

> Контракт безопасности фазы: реестр угроз, принятые риски, журнал аудита.
> Реестр: 94 угрозы из `<threat_model>` планов 51-01..51-25 (76 mitigate, 18 accept)
> плюс 5 поверхностей, появившихся после планов (T-51-POST-01..05, проверены как mitigate).
> Проверка по коду (grep/чтение исходника) и запуском node-гейтов; cargo не запускался.

---

## Границы доверия

| Граница | Описание | Что пересекает |
|---------|----------|----------------|
| webview Link → команды Rust | недоверенный JS (в т.ч. XSS из текста сообщения) вызывает команды | имена маршрутов, аргументы, байты файлов |
| окно `notify` → команды Rust | окно показывает чужой текст | действие и ключ карточки, высота |
| webview → `trackly-att` | URI из DOM | id вложения, вид file/thumb |
| link-app → сервер | закреплённый TLS, cookie в jar Rust | запросы `/api/v1/*`, вложения |
| клиент → `im_mute` / `im_reactions_seen` / `link_prefs_set` | тело запроса недоверенное, идентичность из сессии | id беседы, messageIds, значения настроек |
| сервер → UI / уведомления | тексты сообщений, ФИО, названия | рендер только текстом |
| браузер → Notification API | текст выходит на уровень ОС | только в secure context с разрешением |
| миграции → боевая БД | необратимое изменение схемы | V068/V069 |
| администратор → загрузка сборки Link | установщик и подписанный дескриптор | файл, sha256, подпись |
| артефакты фазы → публичный репозиторий | планы, SUMMARY, UAT | только вымышленные данные |

---

## Реестр угроз

Статус всех строк: **closed**.

| Threat ID | Категория | Компонент | Disposition | Доказательство |
|-----------|-----------|-----------|-------------|----------------|
| T-51-01-01 | Tampering | V068/V069 | mitigate | `migrations/V068__link_notify_prefs.sql` только ADD COLUMN с CHECK на каждом поле; V069 только CREATE; `crates/trackly-infra/tests/im_notify_migration.rs:130-143` запрещает DROP/REPLACE |
| T-51-01-02 | DoS | user_version | mitigate | последние строки `PRAGMA user_version = 68/69`; тест `im_notify_migration.rs:135` сверяет последнюю строку |
| T-51-01-03 | Info Disclosure | REQUIREMENTS/ROADMAP | mitigate | `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` → PASS, 0 нарушений; pre-commit `.githooks/pre-commit:31`, CI `ci-fast.yml:31` |
| T-51-02-01 | Elevation | link_api | mitigate | `crates/link-app/src/api_proxy.rs` `api_name_allowed`: `^[a-z0-9_]+$`, префиксы `im_`, `link_prefs_get/set`, `attachments_*` без `ADMIN_ATTACHMENTS`; прочее (users_*, link_invites_*) → false; вызов в `proxy_call` до сети |
| T-51-02-02 | Info Disclosure | api_proxy/commands | mitigate | `tracing` нет в `api_proxy.rs`/`commands.rs`; гейт `tests/commands_contract.rs:97` (`!src.contains("tracing::")`); ProxyError несёт только code/message/details |
| T-51-02-03 | Tampering | proxy_upload | mitigate | `commands.rs` `link_upload`: только `InvokeBody::Raw` + заголовки, путь не принимается |
| T-51-02-04 | DoS | proxy_upload | mitigate | `api_proxy.rs` `UPLOAD_TIMEOUT = 120 s`, передаётся в `post_file_raw` |
| T-51-03-01 | Tampering | setApiTransport | mitigate | `packages/transport/src/client.ts:24` `injectedTransport = null`; внедрение только `link-ui/src/lib/chatHost.ts:22`; гейт `check-transport-hooks` OK |
| T-51-04-01 | Tampering | notifyCards.systemText | mitigate | строки без HTML; `check-chat-render-safety` OK; `{@html`/`innerHTML` в link-ui/packages/chat нет (только в комментариях) |
| T-51-04-03 | DoS | foldBurst/stackView | mitigate | `policies/notifyPolicy.ts:8` `MAX_STACK = 3`; `policies/notifyCards.ts:49` `CARD_TEXT_MAX = 160` |
| T-51-05-01 | Elevation | im_mute | mitigate | `im_service.rs` `mute`: user_id из Identity, транзакция писателя; `im_ops.rs` `mute_set_on` UPDATE по (conversation_id, user_id), 0 строк → NotFound |
| T-51-05-02 | Tampering | link_prefs_set | mitigate | `im_ops.rs` `prefs_set_on`: белые списки direction/icon/theme/notif_kind/notif_mode → validation (400); CHECK в V068 |
| T-51-05-03 | Info Disclosure | сигнал mute | mitigate | `hub.publish(&[user_id], StateChanged{scope:"mute"})` после коммита |
| T-51-05-04 | Repudiation | реестровый гейт | mitigate | `crates/trackly-app/tests/im_changed_gate.rs:124,156,180` — вердикт и мутационные проверки для `mute`/`mute_set_on` |
| T-51-06-01 | Tampering | parse_uri | mitigate | `att_protocol.rs` `parse_uri`: ровно `/<цифры≤18>/(file|thumb)`; тесты `/../12/file`, `/12%2F../file` |
| T-51-06-02 | Tampering | Content-Disposition | mitigate | `content_disposition`: фильтр CR/LF/`"`/`\`/`;`, `filename*=UTF-8''` percent-encoded |
| T-51-06-03 | Info Disclosure | кэш | mitigate | `build_response`: file `private, no-store`, thumb `private, max-age=3600`; журнала нет |
| T-51-06-04 | DoS | размер ответа | mitigate | `MAX_SERVE_BYTES = 100 MiB` (по content-length и фактически), `TOTAL_TIMEOUT = 120 s` |
| T-51-06-05 | Elevation | CSP | mitigate | `crates/link-app/tauri.conf.json:28`: добавлены только `trackly-att:` и `http://trackly-att.localhost`; нет `*`, нет `unsafe-eval`, `script-src 'self'` |
| T-51-07-01 | DoS | soundPlayer | mitigate | `notifyPolicy.ts:6` `SOUND_GAP_MS = 3000`, `nextSound`; ошибки глотаются (`soundPlayer.ts` catch); `check-chat-sound` OK |
| T-51-07-04 | DoS | запасной нативный путь | mitigate | `soundPlayer.ts`: fallback только после `enabled` и throttle; гейт S3 в `check-chat-sound` OK |
| T-51-08-01 | Elevation | @все | mitigate | `im_service.rs:696-701` `resolve_mentions_on`: All → только creator или admin, иначе Forbidden |
| T-51-08-02 | Info Disclosure | attention | mitigate | `im_sqlite.rs:611` `attention_for_page_on`: `user_id IN (?, 0)`, user_id из сессии |
| T-51-08-03 | Tampering | упоминание не-участника | mitigate | `resolve_mentions_on`: `member_row_on` + `left_at_utc.is_none()` до `mentions_replace_on` |
| T-51-08-04 | DoS | запросы счётчиков | mitigate | индексы `idx_im_mentions_conv_seq`, `idx_im_mentions_user`, `idx_im_reaction_unread_owner` в V069; один запрос на страницу |
| T-51-09-01 | Elevation | link_api/link_upload из notify | mitigate | `is_main_window` в `link_api`/`link_upload`; `guard_invoke` (`main.rs:78`); `capabilities/notify.json` = `["core:default"]` |
| T-51-09-02 | Tampering | HTML-инъекция | mitigate | CSP `script-src 'self'` (без unsafe-inline скриптов); гейт N2 `check-link-notify` (нет `{@html`, `innerHTML` в link-ui/src/notify) PASS |
| T-51-09-03 | DoS | захват ввода | mitigate | `notify.rs:141` `.focusable(false).focused(false)`; `show_without_focus` = только `show()`; HUMAN-UAT passed |
| T-51-09-04 | Tampering | link_notify_action | mitigate | `notify.rs` `valid_action_kind` (open/read/close/more); ключ пересылается строкой `emit_to(MAIN_WINDOW)` |
| T-51-09-05 | Info Disclosure | журнал | mitigate | в `notify.rs`/`commands.rs` нет tracing; гейт `commands_do_not_return_secrets` |
| T-51-10-01 | Elevation/IDOR | im_reactions_seen | mitigate | `im_service.rs` `reactions_seen`: транзакция, `member_row_on`; `im_ops.rs` `reactions_seen_on`: только свои сообщения беседы, DELETE по owner_user_id |
| T-51-10-02 | DoS | messageIds | mitigate | `im_ops.rs:1611` `REACTIONS_SEEN_MAX = 200`, проверка в сервисе и в repo |
| T-51-10-03 | Info Disclosure | im_reactions_unread | mitigate | `reactions_unread_list_on`: `owner_user_id = ?1`, `left_at_utc IS NULL`, `seq >= visible_from_seq`, `deleted_at_utc IS NULL` |
| T-51-10-04 | Repudiation | реестр гейтов | mitigate | `im_changed_gate.rs:84,160,185` — `reactions_seen`/`reactions_seen_on` |
| T-51-11-01 | Tampering | link_set_look | mitigate | `commands.rs` `normalize_look` → `normalize_prefs` (A/B/V, 1..3, иначе A/3); тест `look_whitelist` |
| T-51-11-02 | DoS | link_set_unread | mitigate | `MAX_UNREAD = 9999`, `clamp_unread`; `tray.rs` `set_look` выходит при `!changed` |
| T-51-11-03 | Elevation | команды | mitigate | `is_main_window` в `link_set_unread`/`link_set_look` + `guard_invoke` |
| T-51-12-01 | DoS | clock_gap | mitigate | `ws_client.rs:32-34` период 5 с, порог 30 с; срабатывание → переподключение |
| T-51-12-03 | Info Disclosure | журнал | mitigate | `ws_client.rs` без tracing содержимого |
| T-51-13-01 | Tampering | ключ клика | mitigate | `system_notify.rs` `sanitize_key` (`[A-Za-z0-9:_-]`, ≤64); клик `emit_to(MAIN_WINDOW, CLICK_EVENT)` (`:192`) |
| T-51-13-02 | Info Disclosure | журнал | mitigate | `system_notify.rs:159-204` — только статические строки (`shown/suppressed/failed`) |
| T-51-13-03 | Elevation | команда | mitigate | `link_system_notify`: `is_main_window` + `guard_invoke` |
| T-51-14-01 | Tampering | рендер строки и шапки | mitigate | `check-chat-render-safety` OK |
| T-51-14-03 | Repudiation | откат при ошибке | mitigate | `packages/chat/src/stores/conversations.svelte.ts:163-171`: откат на `prev` (только последний запрос `muteReq`) + `showChatToast('error', MUTE_ERROR_TEXT)` |
| T-51-15-01 | Tampering | текст карточки | mitigate | рендер интерполяцией; `check-chat-render-safety` OK |
| T-51-15-02 | DoS | догонка и шквал | mitigate | `notifier.svelte.ts:41` `SYNC_CURSOR_CAP = 50`; `MAX_STACK = 3`; throttle звука; `check-chat-notifier-behavior` OK |
| T-51-15-03 | Info Disclosure | журнал | mitigate | `console.*` в notifier/notify-мосте нет |
| T-51-16-01 | Elevation | ChatHost.call | mitigate | `chatHost.ts`: `call` → `api` (link_api + allowlist); `role: 'employee'`, isAdmin не задаётся |
| T-51-16-02 | Tampering | CSP | mitigate | `media-src 'self' trackly-att: … blob: data:`; `connect-src` без адреса сервера |
| T-51-16-04 | Tampering | рендер сообщений | mitigate | `check-chat-render-safety` OK; `{@html` нет |
| T-51-17-02 | DoS | пакеты seen | mitigate | `reactionSeen.svelte.ts:25` 500 мс, `MAX_BATCH = 200`, множество `sent` против повторов |
| T-51-17-03 | Tampering | тексты кнопки | mitigate | текстовые узлы; render-safety OK |
| T-51-18-01 | Tampering | normalizePrefs | mitigate | `check-link-prefs-mirror` OK (golden-фикстура `ui/scripts/fixtures/link-prefs-golden.json`, `crates/link-app/tests/link_prefs.rs:109`) |
| T-51-18-02 | Tampering | link_prefs_set | mitigate | серверная валидация `prefs_set_on` + CHECK V068 |
| T-51-18-03 | DoS | серия set | mitigate | `packages/link-design/src/prefsSync.ts` очередь; `check-link-prefs-mirror` [M4] OK |
| T-51-19-01 | Tampering/XSS | NotifyCard | mitigate | `check-chat-render-safety` R1 OK |
| T-51-19-02 | DoS | стопка | mitigate | `MAX_STACK = 3` (+ плашка), `CARD_TEXT_MAX = 160` |
| T-51-20-01 | Tampering/XSS | NotifyApp | mitigate | гейт N2 PASS; окно без link_api (`window_may_invoke`) |
| T-51-20-02 | Elevation | capability notify | mitigate | `capabilities/notify.json` = `["core:default"]`; гейт N4 PASS |
| T-51-20-03 | Info Disclosure | журнал/системные уведомления | mitigate | мост без логирования; тексты тоста — решение D-11 |
| T-51-20-04 | DoS | захват фокуса | mitigate | `focusable(false)`; HUMAN-UAT passed |
| T-51-20-06 | DoS | звук при отказе автовоспроизведения | mitigate | гейт N7 (`setNativeFallback(playSoundNative)`) PASS; `link_play_sound` в `linkApi.ts:80` |
| T-51-20-05 | Tampering | ключ действия | mitigate | Rust `valid_action_kind`; `notifyBridge.svelte.ts:191-206` — `typeof key === 'string'` и поиск в своей стопке |
| T-51-21-01 | Info Disclosure | уведомление браузера | mitigate | `ui/src/lib/platform/systemNotify.ts:40` `isSecureContext`; `permission === 'granted'`; `check-chat-browser-notify` OK |
| T-51-21-02 | Tampering | тексты тостов | mitigate | NotifyCard интерполяцией; render-safety OK |
| T-51-21-04 | DoS | шквал | mitigate | стопка 3, сводка, `SOUND_GAP_MS` |
| T-51-22-01 | Info Disclosure | .planning-артефакты | mitigate | check-privacy PASS на HEAD; pre-commit-хук |
| T-51-22-02 | Repudiation | живая проверка | mitigate | `51-HUMAN-UAT.md` status: passed, пункты закрыты пользователем (3 раунда на Windows, коммит 51a61a18) |
| T-51-22-03 | Tampering | пропущенный красный пакет | mitigate | журнал гейтов в `51-REVIEW.md` Fix log (fmt, clippy, cargo test, lint, svelte-check, build — отдельными командами) |
| T-51-23-02 | Tampering | контракт Rust↔TS | mitigate | `check-link-state` S1/S2 PASS (145 признаков) |
| T-51-24-01 | Tampering | значения настроек | mitigate | значения из белых списков элементов + серверная `prefs_set_on` |
| T-51-24-03 | Tampering | порталы модалок | mitigate | `packages/link-design/src/LkModal.svelte:78` `use:mountInIsland`; `check-link-layout` PASS |
| T-51-25-01 | Tampering | link_play_sound kind | mitigate | `sound.rs` `parse_kind` (normal/call), иное → false; тест `parse_kind_whitelist` |
| T-51-25-02 | Elevation | вызов из notify | mitigate | `link_play_sound`: `is_main_window` до работы + `guard_invoke` |
| T-51-25-03 | DoS | частые вызовы | mitigate | throttle в soundPlayer до вызова; `SND_ASYNC` |
| T-51-25-04 | Tampering | unsafe PlaySoundW | mitigate | `sound.rs`: `include_bytes!` `'static`, `SND_MEMORY|SND_ASYNC|SND_NODEFAULT`, SAFETY-комментарий |
| T-51-POST-01 | Tampering/Info | link_save_file | mitigate | `commands.rs` `link_save_file`: `is_main_window`; байты из `InvokeBody::Raw`; путь только из `blocking_save_file()` (Rust, в `spawn_blocking`); имя через `safe_file_name` (разделители, `:*?"<>|`, управляющие → `_`, обрезка точек); ошибки — `CmdErrorCode::Internal` без деталей |
| T-51-POST-02 | Elevation | guard_invoke | mitigate | `commands.rs` `window_may_invoke`/`guard_invoke`; `main.rs:78` `.invoke_handler(guard_invoke(generate_handler![…]))`; notify → только `NOTIFY_WINDOW_COMMANDS`, main → остальные из `COMMAND_NAMES`, прочие окна → ничего; тест `notify_window_gets_only_its_commands`; контракт `tests/commands_contract.rs:48` |
| T-51-POST-03 | Elevation/Tampering | trackly-att ответы | mitigate | `att_protocol.rs`: `served_mime` белый список (jpeg/png/webp/gif/pdf), иначе octet-stream + attachment; `SANDBOX_CSP` на всех ответах кроме PDF (и на всех ошибках); ACAO только `allowed_origin` из `APP_ORIGINS`, `Vary: Origin`, `nosniff` |
| T-51-POST-04 | DoS | link_notify_state / resize | mitigate | `commands.rs` `pub async fn link_notify_state` (не в главном потоке); `notify.rs` `clamp_height`: нечисловое/≤0 → None, `min(720).min(work area)`; `resize` дополнительно отбрасывает нечисловое |
| T-51-POST-05 | Tampering/Elevation | повторная загрузка сборки Link | mitigate | `tauri_cmds/link.rs:348` `require_admin(caller)` + HTTP `link_builds.rs` require_admin; `link_build_service.rs` `add_build`: `verify_descriptor` (подпись), версия, размер, sha256 файла считается сервером (`link_build_frame.rs:89,160`) и сверяется с дескриптором, PE-заголовок — до ветки замены; прежний блоб удаляется после коммита, если на sha больше нет ссылок (`remove_blob`); путь блоба только из `valid_hash` (`attachment_store.rs:123`); имя файла `Path::file_name()` из подписанного дескриптора, на диске не используется |

---

## Журнал принятых рисков

| Risk ID | Threat Ref | Обоснование (из плана) | Принял | Дата |
|---------|------------|------------------------|--------|------|
| AR-51-01 | T-51-02-SC | новых пакетов нет, только feature `multipart` уже подключённого reqwest | план 51-02 | 2026-12-18 |
| AR-51-02 | T-51-03-02 | имя команды загрузки фиксирует приложение Link (`link_upload`), allowlist и проверки сервера — план 02 | план 51-03 | 2026-12-18 |
| AR-51-03 | T-51-04-02 | D-11: начало текста в уведомлении — решение пользователя; текст не пишется в журнал | план 51-04 | 2026-12-18 |
| AR-51-04 | T-51-07-02 | звуковые ассеты собственные и детерминированы; `--check` ловит расхождение | план 51-07 | 2026-12-18 |
| AR-51-05 | T-51-07-03 | новых внешних пакетов нет | план 51-07 | 2026-12-18 |
| AR-51-06 | T-51-11-04 | подсказка трея содержит число бесед, не текст (D-23) | план 51-11 | 2026-12-18 |
| AR-51-07 | T-51-12-02 | значки собственные, строятся из масок, данные извне не принимаются | план 51-12 | 2026-12-18 |
| AR-51-08 | T-51-13-04 | AUMID выбирается по виду запуска (как Ф.41.5); портативная сборка его не регистрирует | план 51-13 | 2026-12-18 |
| AR-51-09 | T-51-14-02 | членство при заглушении проверяет сервер (T-51-05-01, закрыто) | план 51-14 | 2026-12-18 |
| AR-51-10 | T-51-15-04 | при сбое повтор по следующему кадру/ресинку; счётчик беседы с сервера | план 51-15 | 2026-12-18 |
| AR-51-11 | T-51-16-03 | onUnauthorized сбрасывает состояние Link, текст ошибки не показывается | план 51-16 | 2026-12-18 |
| AR-51-12 | T-51-17-01 | сервер проверяет членство и стирает только строки вызывающего (T-51-10-01, закрыто) | план 51-17 | 2026-12-18 |
| AR-51-13 | T-51-19-03 | aria-label содержит те же сведения, что на экране | план 51-19 | 2026-12-18 |
| AR-51-14 | T-51-21-03 | клик лишь фокусирует вкладку и открывает беседу в уже авторизованном сеансе | план 51-21 | 2026-12-18 |
| AR-51-15 | T-51-22-SC | новых внешних пакетов фаза не вводила | план 51-22 | 2026-12-18 |
| AR-51-16 | T-51-23-01 | числовой id собственного пользователя не секрет | план 51-23 | 2026-12-18 |
| AR-51-17 | T-51-24-02 | «Прослушать» — локальный ассет без сети, без троттлинга по замыслу | план 51-24 | 2026-12-18 |
| AR-51-18 | T-51-25-SC | windows-sys уже в Cargo.lock, новых пакетов нет | план 51-25 | 2026-12-18 |

---

## Флаги угроз из SUMMARY

| Источник | Флаг | Сопоставление |
|----------|------|---------------|
| 51-10-SUMMARY | «Нет новой поверхности вне threat_model плана» | информационно |
| 51-21-SUMMARY | Notification API под isSecureContext + granted; тексты интерполяцией | T-51-21-01, T-51-21-02 (информационно) |

Незарегистрированных флагов нет. Поверхности, добавленные после планов (ревью и живая UAT), зарегистрированы как T-51-POST-01..05.

## Замечания (не блокеры)

- R-WR-04 из `51-REVIEW.md` (упоминание, добавленное правкой прочитанного сообщения, не попадает в `unread_mention_count`) пропущен фиксером. Это функциональный пробел, к угрозам из реестра он не относится.
- `safe_file_name` не переименовывает зарезервированные имена Windows (`CON`, `NUL` и т. п.). Имя только предлагается в нативном диалоге, окончательный путь выбирает пользователь, поэтому риск низкий.

---

## Журнал аудита

| Дата | Угроз всего | Закрыто | Открыто | Кто проводил |
|------|-------------|---------|---------|--------------|
| 2026-12-18 | 99 | 99 | 0 | gsd-security-auditor (ASVS L1; node-гейты: render-safety, notify-policy, sound, browser-notify, notifier-behavior, read-tracker, transport-hooks, transport-tauri, link-prefs-mirror, link-notify, link-state, link-layout, check-privacy — все зелёные) |

---

## Подтверждение

- [x] У каждой угрозы есть disposition (mitigate / accept)
- [x] Принятые риски внесены в журнал принятых рисков
- [x] `threats_open: 0` подтверждено
- [x] В frontmatter стоит `status: verified`

**Утверждение:** verified 2026-12-18
