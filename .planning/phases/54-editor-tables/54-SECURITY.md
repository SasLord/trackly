---
phase: 54
slug: editor-tables
status: verified
threats_open: 0
asvs_level: 1
created: 2026-12-26
---

# Фаза 54 — Безопасность

> Контракт безопасности фазы: реестр угроз, принятые риски, журнал аудита.
> Проверялось наличие объявленных мер в коде (греп по файлам, чтение функций, прогон гейтов),
> а не заявления в SUMMARY/PLAN.

---

## Границы доверия

| Граница | Описание | Что пересекает |
|---------|----------|----------------|
| клиент → `im_send` / `im_edit` | сервер получает произвольный JSON документа; клиентские пределы защитой не считаются | документ сообщения (≤ 256 КБ) |
| `body_json` из БД → превью | превью сайдбара, цитаты, закрепа, непрочитанных реакций строится из чужого содержимого | текст сообщений; окно видимости вышедшего участника |
| npm-реестр → сборка | новая зависимость `@tiptap/extension-table` | код третьей стороны |
| документ чужого пользователя → DOM | отображение таблицы получателю | `colspan`/`rowspan`, текст ячеек |
| чужое сообщение → буфер обмена → Excel | «Копировать таблицу» отдаёт `text/plain` и `text/html` во внешнюю программу | значения ячеек (возможные формулы) |
| буфер обмена (Word/Excel/браузер) → редактор | вставка HTML со стилями, скриптами, объединениями | недоверенный HTML |
| клавиатура → отправка | Enter внутри таблицы | недописанное сообщение |

---

## Реестр угроз

| Threat ID | Category | Component | Disposition | Mitigation / Evidence | Status |
|-----------|----------|-----------|-------------|-----------------------|--------|
| T-54-01 | D | проверка сетки, `im_doc.rs` | mitigate | `check_grid` (`crates/trackly-core/src/domain/im_doc.rs:482`): занятость — `[0u32; MAX_TABLE_ROWS]` фиксированного размера; площадь через `checked_mul`/`checked_add` (стр. 512–513); число строк `> MAX_TABLE_ROWS` и `MAX_TABLES` отклоняются до обхода детей (стр. 703–709); `colspan` 1..20 и `rowspan` 1..100 проверяются на ячейке до вызова `check_grid` (стр. 711–722); `MAX_RAW_BYTES` до разбора JSON (стр. 798), `MAX_NODES` в `walk` (стр. 526). Тест `hostile_tables_rejected_on_send_and_edit` (`crates/trackly-app/tests/im_doc_xss.rs`) — кейсы `colspan-1e9`, `rowspan-1e9`, `cells-501` | closed |
| T-54-02 | T | дыры/наложения | mitigate | `check_grid`: `table_overlap` (стр. 499), `table_rowspan` (стр. 496), `table_ragged` — все строки равны первой, первая — сплошная маска (стр. 509–510); отказ всего документа. Тест: кейсы `overlap`, `ragged`, `table-in-list`; проверяется, что ни отправка, ни правка не меняют БД (count/seq/тело) | closed |
| T-54-03 | T | XSS через атрибуты ячейки | mitigate | allowlist `Kind::TableCell \| Kind::TableHeader => &["colspan", "rowspan"]` (`im_doc.rs:562`) через `attrs_of`; значения — только целые (`as_int`, стр. 136, дробные отклоняются). Тест: кейсы `cell-style`, `cell-onclick` → 400 | closed |
| T-54-04 | I | превью вышедшего участника | mitigate | `preview_last_on` (`crates/trackly-app/src/services/im_service.rs:567`) берёт `left_view_last_page_on` для вышедшего; закреп — `left_effective_on(conn, row, hi)` (стр. 459); цитата — стр. 250; непрочитанные реакции вышедшим не выдаются (`mb.left_at_utc IS NULL`, `im_ops.rs`). Тест `table_preview_of_left_member_uses_snapshot` (`crates/trackly-app/tests/im_reply.rs:448`) проверяет отсутствие утечки поздней правки | closed |
| T-54-05 | D | разбор JSON на каждую строку сайдбара | accept | см. журнал принятых рисков AR-54-01; предфильтр существует: `body_json.contains("\"table\"")` в `preview_text` (`crates/trackly-core/src/domain/im.rs:414`) | closed |
| T-54-06 | T | XSS через текст превью | accept | см. AR-54-02 | closed |
| T-54-SC | T | `@tiptap/extension-table` | mitigate | `packages/chat/package.json:23` — `"@tiptap/extension-table": "3.35.0"` без диапазона (как и остальные `@tiptap/*`); `pnpm-lock.yaml` в git (`git ls-files`), разрешено в 3.35.0 (стр. 92–94), закоммичено в `4198f2f2` | closed |
| T-54-07 | T | редактор производит документ, отклоняемый сервером | mitigate | гейт `ui/scripts/check-chat-editor-schema.mjs` (в `pnpm lint`): PASS, 34 враждебных входа, selftest — 59 мутантов красные; корпус команд `scripts/fixtures/chat-doc/table-corpus.json` принимается сервером (`golden_table_corpus`, `im_doc.rs:1196`, прогон 2026-12-26 — ok) | closed |
| T-54-08 | D | таблица растёт мимо кнопок | mitigate | плагин `Limits` — `filterTransaction` → `docLimitViolation(tr.doc)` на весь документ (`packages/chat/src/editor/extensions/limits.ts:119`); зарегистрирован в `Editor.svelte:410` | closed |
| T-54-09 | T | расхождение формул клиента и сервера | mitigate | `check-chat-table.mjs` сверяет `MAX_TABLE_COLS/ROWS/CELLS`, `MAX_TABLES` в `limits.ts`, `docSchema.ts`, `im_doc.rs` (стр. 69, 1644+); `check-chat-doc-parity.mjs`: 263 кейса документа, 0 расхождений; selftest обоих гейтов красит мутанты | closed |
| T-54-10 | T | XSS через рендер | mitigate | `packages/chat/src/render/TableView.svelte`: span — только число, зажатое в 1..100 (стр. 14–17), содержимое — через `DocView` текстовыми узлами; гейт `check-chat-render-safety.mjs` R1 (нет `{@html}`/`innerHTML`/…) и R6, мутант `{@html в таблице` краснит гейт; прогон PASS | closed |
| T-54-11 | R | молчаливая потеря содержимого старым клиентом | mitigate | клиент: `isEditable` запрещает правку при неизвестных узлах (`policies/editPolicy.ts:46`, `unknownNodes.ts`); сервер (WR-01): `!tables_supported && has_table(old) && !has_table(new)` → отказ (`crates/trackly-infra/src/repos/im_ops.rs:1290`), новый клиент шлёт `tablesSupported: true` (`stores/edit.svelte.ts:306`); тест `edit_without_table_support_cannot_drop_table` | closed |
| T-54-12 | T | formula injection | mitigate | `policies/tableCopy.ts`: `FORMULA = /^(?:[\t\r]\|[\s"]*[=+\-@])/`, `cellValue` добавляет `'`; одно и то же `value` идёт и в TSV (`grid`), и в HTML (стр. 66–76) — оба формата по D-23. Гейт `check-chat-menu.mjs` [K1], PASS | closed |
| T-54-13 | T | внедрение разметки в `text/html` | mitigate | `escapeHtml` по `[&<>"']` для каждого значения; теги фиксированы (`table/tbody/tr/th/td`), span — числа из `span()` (`tableCopy.ts:24–79`) | closed |
| T-54-14 | I | Ctrl+C обычным выделением | accept | см. AR-54-03 | closed |
| T-54-15 | I | преждевременная отправка по Enter из таблицы | mitigate | `composerKeyAction`: `if (ctx.inTable) return 'continue'` (`policies/composerKeys.ts:92`), `Editor.svelte` передаёт `inTable` (стр. 258–269, 450–454); `check-chat-send.mjs` — мутанты удаления и перестановки ветки (стр. 1288–1299), selftest PASS | closed |
| T-54-16 | D | вставка сверх пределов из интерфейса | mitigate | `TableGridPicker.svelte`: `allowed()` по `MAX_TABLE_CELLS` (стр. 40–41), клик и Enter игнорируются (стр. 68, 113), `aria-disabled`; плюс `filterTransaction` (T-54-08) | closed |
| T-54-17 | D | команды меню сверх пределов | mitigate | `policies/tableMenu.ts:54–68` — `disabled` с подсказкой при `MAX_TABLE_ROWS/COLS/CELLS`; плюс `filterTransaction` | closed |
| T-54-18 | T | случайное удаление таблицы | accept | см. AR-54-04 | closed |
| T-54-19 | T | скрипты и атрибуты из HTML | mitigate | `cleanPastedHtml` (`policies/pasteClean.ts:240`): `dropBlocks` (`script/style/iframe/object/embed/svg/…` с содержимым, стр. 36–44), `stripAttributes` — снимаются все атрибуты, у `a` только `href` через `isAllowedHref`, у `td/th` только `colspan/rowspan` (стр. 211–235); внутренняя вставка (`data-pm-slice`) идёт мимо очистки, но разбирается только правилами схемы ProseMirror (третий слой объявленной меры) и проходит `oversizedHtmlRefusal` | closed |
| T-54-20 | D | огромные span в HTML | mitigate | `spanValue` — только цифры, зажим `Math.min(n, MAX_SPAN=101)` (`pasteClean.ts:87, 97–103`); отказ до разбора — T-54-21 | closed |
| T-54-21 | D | зависание вкладки на `computeMap` | mitigate | `transformPastedHTML` вызывает `oversizedHtmlRefusal(html)` первым, до проверки `isInternalPaste` (`editor/extensions/paste.ts:47–53`); функция (`policies/tableGrid.ts:211`) суммирует span по всем тегам ячеек и по контексту `data-pm-slice` (стр. 228–230), декодирует числовые сущности | closed |
| T-54-22 | D | рост таблицы вставкой в ячейку | mitigate | `fillCells`/`insertIntoCell` строят транзакцию без отправки и прогоняют `checked()` → `docLimitViolation` (`editor/extensions/tablePaste.ts:224–245, 272–297`); `filterTransaction` как второй рубеж | closed |
| T-54-23 | T | частичная вставка или потеря при отказе | mitigate | `checked()` проверяет итог обоих шагов до первого `dispatch` (стр. 223–245); при `refuse` — `onRefuse/onLimit`, документ не меняется (стр. 453–457); второй шаг только если первый принят (WR-04, стр. 459–465) | closed |
| T-54-24 | R | старый Link молча не показывает таблицы | accept | см. AR-54-05; предупреждение в заметках выпуска: `.github/workflows/release.yml:63–67` (только для выпуска, где появились таблицы, WR-02) | closed |
| T-54-25 | I | реальные данные в фикстурах | mitigate | в фикстурах и тестах (`scripts/fixtures/chat-doc/*`, `im_doc_xss.rs`, `im_reply.rs`, гейты) только вымышленные имена; гейт `scripts/check-privacy.mjs` в `.githooks/pre-commit` (`core.hooksPath=.githooks`) и в `.github/workflows/ci-fast.yml:32–33`; прогон по HEAD 2026-12-26 — PASS, 0 нарушений | closed |
| T-54-26 | I | реальное содержимое Word/Excel в UAT-артефактах | mitigate | артефакты фазы (`54-HUMAN-UAT.md`, `54-VERIFICATION.md` и др.) — только вымышленные имена и обезличенные описания; тот же гейт приватности (pre-commit + CI), PASS | closed |
| T-54-27 | T | потеря неотправленного при отказе склейки | mitigate | `mergeRestore` (`policies/draftDoc.ts:199`): при отказе склейки таблицы возвращённого разворачиваются в абзацы (`unfoldTables`) и склейка повторяется; гейт `check-chat-drafts.mjs` T14 (стр. 617), selftest PASS | closed |

*Status: open · closed*
*Disposition: mitigate (нужна реализация) · accept (документированный риск) · transfer (третья сторона)*

---

## Журнал принятых рисков

| Risk ID | Threat Ref | Обоснование | Accepted By | Date |
|---------|------------|-------------|-------------|------|
| AR-54-01 | T-54-05 | Полный разбор JSON выполняется только для сообщений, где встречается подстрока `"table"` (предфильтр в `preview_text`); размер документа ограничен 256 КБ при записи, поэтому стоимость разбора ограничена сверху и масштабируется числом строк сайдбара, а не размером ввода атакующего. | план 54-02 (владелец проекта) | 2026-12-26 |
| AR-54-02 | T-54-06 | Превью — строка, выводимая в UI только текстовыми узлами (существующее правило рендера, гейт `check-chat-render-safety` R1 запрещает `{@html}`/`innerHTML` в пакете чата). Новой поверхности фаза не добавляет. | план 54-02 | 2026-12-26 |
| AR-54-03 | T-54-14 | Обычное выделение и Ctrl+C — штатное копирование браузера/WebView, вмешательство в него ломает ожидаемое поведение. Экранирование формул (D-23) ограничено явным пунктом «Копировать таблицу». Пользователь сам вставляет текст во внешнюю программу. | план 54-06, решение D-23 | 2026-12-26 |
| AR-54-04 | T-54-18 | Удаление таблицы в редакторе касается только локального черновика, не отправлено и отменяется Ctrl+Z. | план 54-09 | 2026-12-26 |
| AR-54-05 | T-54-24 | Следствие D-17 (без отдельного формата для старых клиентов): старый Link не видит таблицы до обновления. Компенсация: предупреждение в заметках выпуска (`release.yml:63–67`) и серверный запрет старому клиенту стирать таблицу правкой (T-54-11, WR-01). | план 54-12, решение D-17 | 2026-12-26 |

*Принятые риски не поднимаются повторно в следующих аудитах.*

---

## Флаги угроз из SUMMARY

Ни один из `54-01…54-14-SUMMARY.md` не содержит раздела `## Threat Flags`. Незарегистрированных флагов нет.

Замечание (не блокер, информационно): внутренняя вставка с атрибутом `data-pm-slice` минует `cleanPastedHtml` (`paste.ts:53`), а атрибут подделывается любым источником буфера. Это покрыто объявленной мерой T-54-19 («схема ProseMirror») и T-54-21 (отказ по размеру действует и на `data-pm-slice`); документ, полученный таким путём, дополнительно проходит `filterTransaction` и серверную `validate_doc`.

---

## Журнал аудита

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-26 | 28 | 28 | 0 | gsd-security-auditor |

Проверки при аудите:
- `node ui/scripts/check-chat-{doc-parity,editor-schema,table,render-safety,edit,menu,send,linkify-editor,file-transfer,drafts,preview}.mjs` с `--selftest` и без — все 22 прогона exit 0.
- `cargo test -p trackly-core --lib im_doc` — 13 passed (в т. ч. `golden_table_corpus`).
- `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` — PASS, 0 нарушений.
- Интеграционные тесты `trackly-app` (`im_doc_xss.rs`, `im_reply.rs`) прочитаны, но в этом аудите не запускались (ограничение на один процесс cargo); их прогон зафиксирован в `54-VERIFICATION.md` (status: passed).

---

## Подпись

- [x] У каждой угрозы есть disposition (mitigate / accept / transfer)
- [x] Принятые риски записаны в журнал
- [x] `threats_open: 0` подтверждено
- [x] `status: verified` в frontmatter

**Approval:** verified 2026-12-26
