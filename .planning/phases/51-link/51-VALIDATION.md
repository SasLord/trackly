---
phase: 51
slug: link
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-12-16
---

# Phase 51 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Источник: `51-RESEARCH.md` §Validation Architecture.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust: `cargo test` по целям (`crates/*/tests/`, `--lib`); JS: поведенческие гейты `ui/scripts/check-*.mjs` на `_rune-harness.mjs` (Node), без vitest/jest |
| **Config file** | нет единого; гейты подключаются в строку `lint` `ui/package.json` / `link-ui/package.json` |
| **Quick run command** | целевая команда задачи (одна `cargo test -p <крейт> --test <цель>` или один `node ui/scripts/check-*.mjs`) |
| **Full suite command** | `cargo test --workspace -- --test-threads=1` — ТОЛЬКО на границе фазы, в фоне, один раз (~4,5–6 ч) + `pnpm --dir ui lint` + `pnpm --dir link-ui lint` |
| **Estimated runtime** | целевая команда: ~60–300 с; сплошной прогон: 4,5–6 ч |

Оговорки: `cargo test` — один за раз; при exit 69 на macOS — префикс `DEVELOPER_DIR=/Library/Developer/CommandLineTools`; для `trackly-app` нужны `TRACKLY_AD_MOCK`/`TRACKLY_SNMP_MOCK` и собранный `ui/dist`.

---

## Sampling Rate

- **After every task commit:** целевая команда из карты ниже.
- **After every plan wave:** все затронутые `--test`/`--lib` цели пакета + `pnpm --dir link-ui lint && pnpm --dir link-ui build && pnpm --dir link-ui svelte-check` + `pnpm --dir ui svelte-check` + нужные `check-*.mjs`; `cargo fmt --all -- --check`; `cargo clippy -p <крейт> --all-targets -- -D warnings` (отдельными командами).
- **Before `/gsd-verify-work`:** сплошной прогон зелёный + живая проверка Windows.
- **Max feedback latency:** ~300 с (целевая команда).

---

## Per-Task Verification Map

Task ID заполняются планировщиком; ниже — карта требование → команда.

| Requirement | Behavior | Test Type | Automated Command | File Exists | Status |
|-------------|----------|-----------|-------------------|-------------|--------|
| ALR-03 | `im_mute` пишет `muted`, сигнал только себе, чужая беседа → отказ, DTO `muted` | integration | `cargo test -p trackly-app --test im_mute` | ❌ W0 | ⬜ pending |
| ALR-03 (гейт) | новая функция записи в VERDICTS, публикация после `.await` | gate | `cargo test -p trackly-app --test im_changed_gate` | ✅ дополнить | ⬜ pending |
| ALR-05 | упоминание/@все/ответ → `attention`, `unreadMentionCount`; правка с новым упоминанием | integration | `cargo test -p trackly-app --test im_mentions` | ❌ W0 | ⬜ pending |
| ALR-08 (реакции) | реакция → `im_reaction_unread`, сигнал автору; seen и удаление стирают | integration | `cargo test -p trackly-app --test im_reaction_unread` | ❌ W0 | ⬜ pending |
| ALR-02 | `unreadCount`/`unreadMentionCount` в list/sync; заглушённые | integration | `cargo test -p trackly-app --test im_unread` | ✅ дополнить | ⬜ pending |
| LNK-12 / ALR-07 | prefs: новые поля, белый список, частичная запись, сигнал `prefs` | integration | `cargo test -p trackly-app --test link_prefs` | ✅ дополнить | ⬜ pending |
| миграции | новые миграции аддитивны, `PRAGMA user_version` выставлен | integration | `cargo test -p trackly-infra --test im_notify_migration` | ❌ W0 | ⬜ pending |
| DTO/маршруты | golden DTO, паритет маршрутов | gate | `cargo test -p trackly-app --test im_dto_golden` ; `--test http_route_parity` ; `--test im_http` | ✅ дополнить | ⬜ pending |
| доставка | кадры mute/reaction/mention доходят только адресату | integration | `cargo test -p trackly-app --test im_ws_fanout` | ✅ дополнить | ⬜ pending |
| LNK-01 | прокси `link_api`: allowlist, ошибки с `details`, 401, таймаут загрузки, пин | integration | `cargo test -p link-app --test api_proxy` | ❌ W0 | ⬜ pending |
| LNK-01 | контракт команд (fixture + `generate_handler!`) | contract | `cargo test -p link-app --test commands_contract` | ✅ обновить fixture | ⬜ pending |
| LNK-01 | схема `trackly-att` в Link: парсер пути, заголовки, Range | unit | `cargo test -p link-app --lib att_protocol` | ❌ W0 | ⬜ pending |
| ALR-01 | геометрия окна уведомления `place()` по work_area/DPI | unit | `cargo test -p link-app --lib notify` | ❌ W0 | ⬜ pending |
| ALR-02 / LNK-12 | значок трея: маска×цвет×состояние; подсказка с числом | unit | `cargo test -p link-app --lib tray` ; `cargo test -p link-app --lib badge_icons` | ✅ tray / ❌ W0 badge_icons | ⬜ pending |
| LNK-09 | обнаружение сна (`clock_gap`) | unit | `cargo test -p link-app --lib` (модуль connection/ws) | ❌ W0 | ⬜ pending |
| ALR-10 | запасной нативный путь звука: choose_sound_path, parse_kind, link_play_sound | unit | `cargo test -p link-app --lib sound` ; `cargo test -p link-app --test commands_contract` | ❌ W0 | ⬜ pending |
| ALR-10 | плеер вызывает запасной путь при отказе play(); мост подключает его | behavior gate | `node ui/scripts/check-chat-sound.mjs --selftest && node ui/scripts/check-chat-sound.mjs` ; `node link-ui/scripts/check-link-notify.mjs --selftest` | ❌ W0 | ⬜ pending |
| ALR-01/04/05/06, ALR-10, ALR-11 | политика уведомлений: кому/как/сводка/снятие/звук | behavior gate | `node ui/scripts/check-chat-notify-policy.mjs --selftest && node ui/scripts/check-chat-notify-policy.mjs` | ❌ W0 | ⬜ pending |
| ALR-09 (браузер) | «(N) Trackly», фокус vs hidden, secure context | behavior gate | `node ui/scripts/check-chat-browser-notify.mjs --selftest && node ui/scripts/check-chat-browser-notify.mjs` | ❌ W0 | ⬜ pending |
| LNK-12 | зеркало нормализации prefs JS ↔ Rust (общая фикстура) | fixture gate | `node ui/scripts/check-link-prefs-mirror.mjs --selftest && node ui/scripts/check-link-prefs-mirror.mjs` | ❌ W0 | ⬜ pending |
| LNK-01 / LNK-09 | link-ui подключает пакеты, слушает кадры/ресинк, нет `fetch(` | static gate | `pnpm --dir link-ui lint` (дополнить `check-link-state.mjs`) | ✅ дополнить | ⬜ pending |
| ALR-03 / D-03 / D-23 | «Заглушить» в меню беседы, серый счётчик, «Чат» = число бесед | behavior gate | `node ui/scripts/check-chat-menu.mjs` ; `node ui/scripts/check-chat-section.mjs` | ✅ дополнить | ⬜ pending |
| ресинк | новые `onWsResync` в реестре | gate | `node ui/scripts/check-ws-resync-registry.mjs` | ✅ | ⬜ pending |
| гейтовость | новые гейты подключены и покрыты selftest | gate | `node ui/scripts/check-lint-selftest-wiring.mjs` ; `node ui/scripts/check-gate-coverage.mjs` | ✅ | ⬜ pending |
| компиляция UI | сборка и типы (рантайм рун — только поведенческие гейты) | build | `pnpm --dir link-ui build` ; `pnpm --dir link-ui svelte-check` ; `pnpm --dir ui svelte-check` | ✅ | ⬜ pending |
| Rust-стиль | fmt/clippy по крейтам | lint | `cargo fmt --all -- --check` ; `cargo clippy -p link-app --all-targets -- -D warnings` ; `cargo clippy -p trackly-app --all-targets -- -D warnings` | ✅ | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

Предлагаемые исследованием ID расширений (утверждаются при планировании, D-22): ALR-08 реакции, ALR-09 браузерный чат, ALR-10 два звука, ALR-11 снятие/обновление уведомлений и «добавили в комнату».

---

## Wave 0 Requirements

- [ ] `crates/trackly-app/tests/im_mute.rs`, `im_mentions.rs`, `im_reaction_unread.rs`
- [ ] `crates/trackly-infra/tests/im_notify_migration.rs` (user_version, аддитивность, последняя строка SQL)
- [ ] `crates/link-app/tests/api_proxy.rs` + модульные тесты `notify.rs`, `badge_icons.rs`, `att_protocol.rs`, `clock_gap`
- [ ] `ui/scripts/check-chat-notify-policy.mjs`, `check-chat-browser-notify.mjs`, `check-link-prefs-mirror.mjs` (+ фикстура в `ui/scripts/fixtures/`)
- [ ] фикстура `link_commands.json` обновляется вместе с `COMMAND_NAMES` и `generate_handler!`
- Framework install: не требуется.

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Окно уведомления не крадёт фокус, принимает клик/наведение | ALR-01 | поведение Win32 `WS_EX_NOACTIVATE` | печатать в другом приложении, прислать сообщение из браузера — ввод не прерывается; щелчок открывает беседу |
| Позиция над треем: панель снизу/сверху/сбоку, DPI 125/150%, два монитора | ALR-01 | зависит от work_area Windows | переставить панель задач/масштаб, прислать сообщение |
| Своё уведомление при отключённых политикой уведомлениях Windows; системный тост и клик (AUMID) | ALR-01 | политика ОС, установленная сборка | выключить уведомления Windows → своё окно видно; переключить вид на «системное» → тост, клик открывает беседу |
| Точка в трее, подсказка с числом, overlay на кнопке панели задач | ALR-02 | Shell Windows | непрочитанное → точка + «N бесед»; прочитать в браузере → гаснет |
| Звуки при окне, скрытом в трее >10 мин | ALR-10 | автовоспроизведение/троттлинг WebView2 | свернуть в трей, ждать 10 мин, прислать обычное и @упоминание — два разных звука; затем повторить при отказе автовоспроизведения webview — звук играет нативный запасной путь (план 25) |
| Сон/пробуждение → одна сводка + отдельные упоминания | ALR-06, LNK-09 | реальный сон ПК | усыпить ПК, прислать несколько сообщений и упоминание, разбудить |
| RDS: два сеанса, прочтение в одном снимает в другом | D-12, D-18 | многосеансовый сервер | открыть Link в двух сеансах, прочитать в одном |
| Вложения через `trackly-att` в Link, «Открыть в Проводнике» | LNK-01, G-11 | файловая система Windows | открыть картинку/PDF, загрузить файл, «Открыть в Проводнике» |
| Notification API браузера по HTTPS/localhost и молчание по HTTP | ALR-09 | разрешения браузера | открыть чат по HTTPS и по HTTP, увести вкладку в фон |

Чек-лист пунктов называет существующий компонент UI и готовит условие воспроизведения; одобрение через пересказ не принимается.

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 300s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
