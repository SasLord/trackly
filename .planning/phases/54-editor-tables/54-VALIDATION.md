---
phase: 54
slug: editor-tables
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-12-26
---

# Phase 54 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Источник: 54-RESEARCH.md § Validation Architecture.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test` (suite-бинарники), `ui/scripts/check-*.mjs` с `--selftest`, `svelte-check`, clippy, fmt |
| **Config file** | `ui/package.json` (`pnpm lint`), `.github/workflows/ci-fast.yml` |
| **Quick run command** | `cargo test -p trackly-core --lib domain::im_doc && node ui/scripts/check-chat-doc-parity.mjs` |
| **Full suite command** | `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test --workspace --no-fail-fast -- --test-threads=1` (в фоне, один cargo test за раз) |
| **Estimated runtime** | quick ~60 s; full — часы, только на границе фазы |

---

## Sampling Rate

- **After every task commit:** quick run + гейт затронутого модуля (`check-chat-*.mjs`).
- **After every plan wave** (гейты — РАЗНЫЕ команды, `pnpm lint` не включает svelte-check):
  `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets -- -D warnings`;
  `pnpm --dir ui svelte-check`; `pnpm --dir ui lint`;
  `pnpm --dir link-ui lint && pnpm --dir link-ui build && pnpm --dir link-ui svelte-check`.
- **Before `/gsd-verify-work`:** всё выше + `pnpm --dir ui build` + full suite.
- **Max feedback latency:** ~120 s на точечных целях.

---

## Per-Task Verification Map

| Req | Behavior | Test Type | Automated Command | File Exists | Status |
|-----|----------|-----------|-------------------|-------------|--------|
| RTE-10..12 | команды таблиц (вставка, строки/столбцы, merge/split, удаление) дают принимаемые сервером документы | gate + unit | `node ui/scripts/check-chat-table.mjs --selftest && node ui/scripts/check-chat-table.mjs` | ❌ W0 | ⬜ pending |
| RTE-10 | схема редактора ⊆ серверной; strip хвостового абзаца; открытие не меняет документ | gate | `node ui/scripts/check-chat-editor-schema.mjs` | расширить | ⬜ pending |
| RTE-13 | отказы сетки и лимиты (D-24 площадь) | unit | `cargo test -p trackly-core --lib domain::im_doc` | расширить | ⬜ pending |
| RTE-13 | отказ мимо редактора на `im_send` и `im_edit` | integration | `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test -p trackly-app --test app_server im_doc_xss` | расширить | ⬜ pending |
| RTE-13 | паритет JS-зеркала с Rust (общий корпус) | gate | `node ui/scripts/check-chat-doc-parity.mjs --selftest && node ui/scripts/check-chat-doc-parity.mjs` | расширить | ⬜ pending |
| RTE-14 | очистка HTML Word/Excel | gate | `node ui/scripts/check-chat-linkify-editor.mjs` | переписать P5 | ⬜ pending |
| RTE-14 | файлы из буфера против таблицы | gate | `node ui/scripts/check-chat-file-transfer.mjs` | расширить | ⬜ pending |
| RTE-15 | Enter/Ctrl+Enter/Tab в таблице | gate | `node ui/scripts/check-chat-send.mjs` | расширить | ⬜ pending |
| RTE-15 | рендер без HTML-строк; меню «Скопировать таблицу» (D-23 экранирование) | gate | `node ui/scripts/check-chat-render-safety.mjs && node ui/scripts/check-chat-menu.mjs` | расширить | ⬜ pending |
| D-15 | превью Rust и JS | unit + gate | `cargo test -p trackly-core --lib domain::im` ; `node ui/scripts/check-chat-preview.mjs` | новая фикстура | ⬜ pending |
| RTE-16 | заглушка неизвестного узла | gate | `node ui/scripts/check-chat-render-safety.mjs` | расширить | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `ui/scripts/check-chat-table.mjs` (с `--selftest`, подключён в `pnpm lint`)
- [ ] `scripts/fixtures/chat-doc/table-corpus.json` + Rust-тест, читающий тот же файл
- [ ] фикстура превью таблиц в `scripts/fixtures/chat-preview/`
- [ ] вымышленные фрагменты HTML по структуре Word/Excel (план 54-10, вручную); реальный буфер Windows — в HUMAN-UAT (план 54-13), обезличивать до коммита

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Вставка из реального буфера Word/Excel, меню «⋯», фокус, правый клик, прокрутка широкой таблицы, undo | RTE-10..16 | гейты не видят DOM WebView2/WKWebView и рантайм рун | HUMAN-UAT: стенд браузера + десктоп Windows/macOS + Link |
| Заметки выпуска: предупреждение macOS/Linux о ручном обновлении Link | RTE-16 | текст релиза | проверить release notes перед тегом |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 120s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
