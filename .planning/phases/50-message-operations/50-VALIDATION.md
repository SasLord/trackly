---
phase: 50
slug: message-operations
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-12-15
---

# Phase 50 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Источник: `50-RESEARCH.md` § Validation Architecture.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust `cargo test` (suite-бинарники `app_server`, `app_gates`, `app_chat`, `infra_tests`) + Node-гейты `ui/scripts/check-chat-*.mjs` |
| **Config file** | `tests/suites/*.rs` (новый `tests/*.rs` подключать строкой `#[path]`, иначе красен `suite_wiring`) |
| **Quick run command** | `cargo test -p trackly-app --test app_server -- im_` (один cargo за раз) |
| **Full suite command** | команда `ci-full` (один раз на рубеже фазы, в фоне) |
| **Estimated runtime** | точечно ~60–120 с; полный — часы |

---

## Sampling Rate

- **After every task commit:** точечный `cargo test ... -- <имя>` + соответствующий `node ui/scripts/check-*.mjs`
- **After every plan wave:** `cargo clippy`, `cargo fmt --check`, `pnpm --dir ui lint`, `pnpm --dir ui exec svelte-check` — каждая отдельной командой
- **Before `/gsd-verify-work`:** полный `ci-full` зелёный
- **Max feedback latency:** ~120 с на точечный прогон

---

## Per-Task Verification Map

| Req | Behavior | Test Type | Automated Command | File Exists | Status |
|-----|----------|-----------|-------------------|-------------|--------|
| MOP-01 | правка автора, чужой 403, снимок, `editedAtUtc`, FTS обновлён | integration | `cargo test -p trackly-app --test app_server -- im_edit` | ❌ W0 | ⬜ pending |
| MOP-01 | клиент правки (↑, Esc, «Сохранить») | JS-гейт | `node ui/scripts/check-chat-edit.mjs --selftest && node ui/scripts/check-chat-edit.mjs` | ❌ W0 | ⬜ pending |
| MOP-02 | удаление: надгробие везде, FTS удалён, закреп снят, файл 403/404 | integration | `cargo test -p trackly-app --test app_server -- im_delete` | ❌ W0 | ⬜ pending |
| MOP-02 | слой видимости: маркер текста не встречается ни в одном JSON-ответе | integration | `cargo test -p trackly-app --test app_server -- im_visibility` | ❌ W0 | ⬜ pending |
| MOP-02/D-10/D-30 | окно вышедшего: снимок на `left_seq` (удалённое после выхода — текст на момент выхода) | repo | `cargo test -p trackly-infra --test infra_tests -- im_history im_message_ops` | ❌ W0 | ⬜ pending |
| MOP-02 (гейт) | снимок → запись → FTS в одной функции; мутационные доказательства | gate | `cargo test -p trackly-app --test app_gates -- im_changed_gate` | расширить | ⬜ pending |
| MOP-03 | лимит 3 реакций, снятие старейшей, rev+снимок | integration | `cargo test -p trackly-app --test app_server -- im_react` | ❌ W0 | ⬜ pending |
| MOP-03 | облачко/чипы | JS-гейт | `node ui/scripts/check-chat-reactions.mjs --selftest && node ui/scripts/check-chat-reactions.mjs` | ❌ W0 | ⬜ pending |
| MOP-04 | политика пунктов меню (golden-таблица) | JS-гейт | `node ui/scripts/check-chat-menu.mjs --selftest && node ui/scripts/check-chat-menu.mjs` | расширить | ⬜ pending |
| MOP-05 | `im_message_info`, `im_read_advances`, бэкфилл «время неизвестно» (D-31) | integration + migration | `cargo test -p trackly-app --test app_server -- im_message_info im_read` ; `cargo test -p trackly-infra --test infra_tests -- im_migration` | ❌ W0 | ⬜ pending |
| MOP-06 | пересылка (автор, до 10 целей, вложения-копии, replay) | integration | `cargo test -p trackly-app --test app_server -- im_forward` | ❌ W0 | ⬜ pending |
| MOP-06 | `remap_attachment_ids` + `validate_doc` | unit | `cargo test -p trackly-core -- im_doc` | расширить | ⬜ pending |
| MOP-07 | закреп: права, замена, системная строка, видимость плашки (D-32) | integration | `cargo test -p trackly-app --test app_server -- im_message_pin` | ❌ W0 | ⬜ pending |
| MOP-08 | поиск: членство, окно, ё/регистр, 2 символа, пагинация | integration + repo | `cargo test -p trackly-app --test app_server -- im_search` ; `cargo test -p trackly-infra --test infra_tests -- im_search` | ❌ W0 | ⬜ pending |
| MOP-08 | клиент поиска (секция, «Показать ещё», переход) | JS-гейт | `node ui/scripts/check-chat-search.mjs --selftest && node ui/scripts/check-chat-search.mjs` | расширить | ⬜ pending |
| сквозное | реестры маршрутов/ролей/активного вызывающего | gate | `cargo test -p trackly-app --test app_server -- http_route_parity role_endpoint_matrix` ; `cargo test -p trackly-app --test app_gates -- im_caller_active_gate` | расширить | ⬜ pending |
| сквозное | DTO-схема/зеркало/golden-фикстура | JS-гейт | `node ui/scripts/check-chat-messages.mjs --selftest && node ui/scripts/check-chat-messages.mjs` | расширить | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `V067__im_message_ops.sql` + тест миграции (`user_version == 67`, бэкфилл)
- [ ] Новые тестовые файлы из таблицы + подключение в `tests/suites/*.rs`
- [ ] Расширение `im_changed_gate.rs` (FTS + снимок рядом с записью тела; `SET rev` после снимка; мутации с уникальными якорями)
- [ ] Общая golden-фикстура DTO для Rust и JS-зеркала
- [ ] Вынос общей подготовки документа (send/edit), `validate_emoji`, `require_can_write_on`

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Кнопка «☺+» при наведении и мультивыбор «Переслать» (отклонения от UI-SPEC 46) | MOP-03, MOP-06 | Облик, утверждается пользователем | В Link/браузере навести на сообщение → «☺+»; «Переслать» → выбрать 2+ беседы |
| Галочки ✓/✓✓ в диалоге 1:1 | MOP-05 | Визуальная проверка в живом приложении | Отправить в 1:1, прочитать со второй учётки |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 120s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
