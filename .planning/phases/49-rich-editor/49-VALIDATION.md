---
phase: 49
slug: rich-editor
status: validated
nyquist_compliant: true
wave_0_complete: true
created: 2026-12-10
---

# Phase 49 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Источник: `49-RESEARCH.md` §Validation Architecture.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust `cargo test` (`crates/trackly-app/tests/*`, `trackly-core --lib`); фронтенд — Node-гейты `ui/scripts/check-*.mjs` с `--selftest` (Vitest/Playwright в проекте нет) |
| **Config file** | `ui/package.json` (цепочка `lint`), `scripts/fixtures/chat-doc/cases.json` |
| **Quick run command** | `node ui/scripts/check-chat-doc-parity.mjs && cargo test -p trackly-core --lib domain::im_` |
| **Full suite command** | `pnpm --dir ui lint && pnpm --dir ui svelte-check && cargo clippy --workspace -- -D warnings && cargo fmt --check` + сплошной cargo по команде CI (`ci-full`), один прогон, в фоне |
| **Estimated runtime** | quick ~60 с; сплошной cargo — часы (см. память проекта), только на границе волны |

---

## Sampling Rate

- **After every task commit:** релевантный `check-*.mjs --selftest` + `cargo test` по затронутой цели (по одной цели, не параллельно)
- **After every plan wave:** `pnpm --dir ui lint`, `svelte-check`, clippy, fmt; сплошной cargo — один раз на границе волны
- **Before `/gsd-verify-work`:** `ci-full` зелёный + живая UAT на Windows и macOS
- **Max feedback latency:** ~120 с для точечных проверок

---

## Per-Task Verification Map

| Req | Behavior | Test Type | Automated Command | File Exists | Status |
|-----|----------|-----------|-------------------|-------------|--------|
| RTE-01/02/03 | Выводимая из расширений схема ⊆ серверной; `toWireDoc` режет `type:null`, `target/rel`, `horizontalRule` | gate (Node) | `node ui/scripts/check-chat-editor-schema.mjs --selftest && node ui/scripts/check-chat-editor-schema.mjs` | ✅ | ✅ green |
| RTE-03 | Автоссылка UNC/file/mailto/http = `isAllowedHref` | gate (Node) | `node ui/scripts/check-chat-linkify-editor.mjs` | ✅ | ✅ green |
| RTE-04 / WR-03 | Чужой/несуществующий/удалённый `attachmentId` → отказ; повтор по `clientMsgId` идемпотентен | Rust integration | `cargo test -p trackly-app --test im_attachments` | ✅ | ✅ green |
| RTE-05 | `@все` только Автор/админ; диалог без упоминаний; релейбл ушедшего | Rust integration | `cargo test -p trackly-app --test im_http` | ✅ | ✅ green |
| RTE-06 | `replyTo` не раскрывает текст до `visible_from_seq` | Rust integration | `cargo test -p trackly-app --test im_reply` | ✅ | ✅ green |
| RTE-07 | Набор ↔ SVG ↔ данные; русский поиск; конверсия системного эмодзи | gate (Node) | `node ui/scripts/check-chat-emoji.mjs` | ✅ | ✅ green |
| RTE-07 / D-18 | «Часто используемые» на сервере по пользователю | Rust integration | `cargo test -p trackly-app --test im_emoji_recent` | ✅ | ✅ green |
| RTE-08 | Лимит файла, ≤10 файлов (клиент+сервер), перенос на отправке, права чтения `ImMessage` | Rust integration | `cargo test -p trackly-app --test im_attachments` | ✅ | ✅ green |
| GWR-03/04 | Чистка невидимых в `text`, U+3164/U+115F/одиночный U+200D | фикстура Rust+JS | `cargo test -p trackly-core --lib domain::im_doc && node ui/scripts/check-chat-doc-parity.mjs` | ✅ | ✅ green |
| Рендер | Нет `{@html}`/`innerHTML`; UNC/file без `href`; ссылки через атрибуты | grep-gate + мутация | `node ui/scripts/check-chat-render-safety.mjs --selftest` | ✅ | ✅ green |
| Миграция | V066 ставит `PRAGMA user_version = 66` | Rust | тест последней строки миграции | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] `ui/scripts/check-chat-editor-schema.mjs` — схема расширений ⊆ серверной; `toWireDoc` на враждебных входах; мутационный `--selftest` по реальному исходнику
- [x] `ui/scripts/check-chat-emoji.mjs` — набор ↔ SVG ↔ данные; поиск; конверсия
- [x] `ui/scripts/check-chat-render-safety.mjs` — греп-гейт + мутация-перестановка (не только удаление)
- [x] Перенос `docSchema.ts` в `packages/chat/src/doc/` кодемодом; обновить `DEFAULT_IMPL` в `check-chat-doc-parity.mjs` и `pinned` в `gate-coverage.baseline.json`
- [x] Расширить `cases.json` (GWR-03/04, `MAX_MEDIA`, дубликат id) и счётчики `MIN_OK/MIN_REJECT/MIN_HREF`
- [x] Rust-тесты `im_attachments`, `im_reply`, `im_emoji_recent` + паритет маршрутов и матрица ролей
- [x] Гейты проверены под Node 20 (`nvm use 20.11.0`)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| IME, русская/английская раскладка, Ctrl+B/I/U/K на русской раскладке | RTE-01, D-11 | WKWebView/WebView2 ≠ Chromium-харнесс | Набрать текст на русской раскладке, выделить, Ctrl+(физ. B) → жирный; переключить раскладку посреди слова — ok, UAT 2026-12-10 |
| Enter/Shift+Enter/Ctrl+Enter в списке и блоке кода | RTE-01 | поведение клавиатуры в живом WebView | Создать список и блок кода, проверить продолжение блока и отправку Ctrl+Enter — пробел G-2 (UAT 2026-12-10) |
| Вставка из Word/Outlook со списком, таблицей, картинкой; Ctrl+Shift+V | RTE-01..03, D-07 | реальный буфер ОС | Вставить вымышленное письмо; формат сохранён, таблица — строками, внешняя картинка не вставлена — ok, UAT 2026-12-10 |
| Drag&drop файла/картинки, Ctrl+V скриншота, Ctrl+V файла из Проводника | RTE-08 | DnD/буфер зависят от движка | Перетащить файл, вставить скриншот; 11-й файл и файл > лимита — понятный текст в чипе — ok, UAT 2026-12-10 |
| Подтверждение UNC/file:// с полным адресом | RTE-03, IN-01 | UX-диалог | Щёлкнуть ссылку `\\сервер\папка` — ok, UAT 2026-12-10 |
| Кнопка «Ответить» при наведении + контекстное меню | RTE-06, D-19 | новый элемент облика, согласовать с пользователем | Навести на сообщение, ответить, щёлкнуть цитату → переход к оригиналу — ok, UAT 2026-12-10 |
| Эмодзи одинаковы в браузере по LAN и в десктопе | RTE-07 | рендер SVG в разных WebView | Отправить эмодзи, открыть по LAN — ok, UAT 2026-12-10 |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 120s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** автоматика зелёная 2026-12-22 (план 52-29); раздел Manual-Only закрыт живой UAT фазы 49 (р.5) и проверкой фазы 52

---

## Аудит Nyquist 2026-12-22 (план 52-29)

Каждая автоматическая команда карты выполнена на HEAD, `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1`:

| Команда | Результат |
|---------|-----------|
| `check-chat-editor-schema`, `check-chat-emoji`, `check-chat-render-safety`, `check-chat-doc-parity`, `check-chat-linkify-editor` (`--selftest` и основной прогон, Node 24) | код 0 |
| `cargo test -p trackly-app --test app_attachments -- im_attachments` | 16 passed |
| `cargo test -p trackly-app --test app_server -- im_http im_reply im_emoji_recent` | 29 passed |
| `cargo test -p trackly-core --lib domain::im_doc` | 12 passed |
| `cargo test -p trackly-infra --test infra_tests -- im_migration` (V066, `user_version = 66`) | 20 passed |

Строки карты, у которых в таблице стоял «❌ W0», больше не содержат отсутствующих файлов: все Wave 0 артефакты существуют. Расхождение: в карте проверка гейтов под Node 20 не повторялась в этом аудите (CI-паритет Node 20.11 пройден на рубеже 52-28, см. 52-BOUNDARY-RUN.md).

## Что не покрыто

Автоматикой не покрыто и остаётся ручным (раздел Manual-Only): IME и раскладки, Enter-поведение в списках и блоке кода, вставка из Word/Outlook, drag-and-drop и буфер ОС, кнопка «Ответить» при наведении. Эти пункты проверены живой UAT фазы 49 и повторяются в сквозной проверке фазы 52.
