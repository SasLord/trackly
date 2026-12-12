---
phase: 49-rich-editor
fixed_at: 2026-12-12T08:40:00Z
review_path: .planning/phases/49-rich-editor/49-REVIEW.md
iteration: 2
findings_in_scope: 17
fixed: 17
skipped: 0
status: all_fixed
---

# Phase 49: отчёт об исправлениях по ревью кода

**Исправлено:** 2026-12-12T08:40:00Z
**Источник:** .planning/phases/49-rich-editor/49-REVIEW.md
**Итерация:** 2 (итерация 2: только WR-08, по решению пользователя 2026-12-12)

**Итог:**
- Находок в объёме: 17 (fix_scope: all)
- Исправлено: 17 (WR-07 исправлен частично, см. ниже)
- Пропущено: 0

Каждое исправление поведения держится гейтом: проверкой в `ui/scripts/check-chat-*.mjs` с
мутантом `--selftest`, который краснеет без исправления, или Rust-тестом, который падает на
прежнем коде (проверено откатом исходника).
Модальное окно в WebView, буфер обмена и Enter в живом редакторе гейты в Node не исполняют.
Поэтому CR-01, CR-02, WR-01, WR-03 и WR-07 требуют живой проверки (см. «Требует проверки человеком»).

## Исправлено

### CR-01: окно подтверждения ссылки (LinkConfirm) никогда не открывалось

**Файлы:** `packages/chat/src/render/linkOpen.ts` (новый), `packages/chat/src/render/DocView.svelte`, `ui/scripts/check-chat-linkify-editor.mjs`
**Коммит:** 54b11e2a
**Что сделано:** состояние окна живёт только в корневом DocView. Потомки получают через
`ctx.openConfirm` открыватель корня: `confirmOpener(root, openOwn, ctx.openConfirm)`. Клик и
Enter идут через чистые `activateLink` / `keyActivateLink`.
**Гейт:**
- [L5] исполняет `linkOpen.ts` по цепочке экземпляров doc → paragraph → text. Клик и Enter по
  UNC, file://, подменённой и недопустимой ссылке из экземпляра `text` пишут состояние корня,
  потомков не трогают.
- [L6] проверяет текст DocView.svelte, то есть проводку:
  - окно стоит только в `{#if root}` и читает состояние корня;
  - потомки получают `ctx={childCtx}` с `openConfirm: opener`;
  - обработчики зовут `opener`;
  - `confirmHref` пишут только `openOwn` и `onClose`.
- 8 мутантов, среди них исходный дефект `const opener = openOwn`.
**Статус:** fixed: requires human verification. Компонент в DOM гейт не монтирует (DOM-стенда
для .svelte в проекте нет), поэтому открытие окна по клику в WebView проверяет живая UAT.

### CR-02: отправка уходила со старым телом, если зеркало отвергло живой документ

**Файлы:** `packages/chat/src/components/Composer.svelte`, `packages/chat/src/policies/composerKeys.ts`, `packages/chat/src/doc/wireDoc.ts`, `ui/scripts/check-chat-send.mjs`, `ui/scripts/check-chat-editor-schema.mjs`
**Коммит:** 913050f4
**Что сделано:**
- В Composer появился флаг `liveInvalid`. `onDoc` выставляет его при отказе зеркала до выхода,
  `canSendDoc(..., liveInvalid)` при нём запрещает отправку, под полем показывается нейтральный
  текст.
- `wireDoc` оставляет первый из дублей `image` с одним `attachmentId`. Это случай копирования
  картинки внутри поля.
- `wireDoc` вычищает управляющие символы, кроме `\t` и `\n` (`\v`/`\f` из Word). Одиночный `\r`
  по-прежнему становится переводом строки.
**Гейт:**
- S15: `canSendDoc` при `liveInvalid`.
- S17: проводка Composer.
- check-chat-editor-schema: кейсы с дублем картинки, управляющими символами и одиночным CR,
  мутанты.
**Статус:** fixed: requires human verification (логика состояния поля ввода).

### WR-01: автоссылка не срабатывала на последнем слове перед Enter-отправкой

**Файлы:** `packages/chat/src/editor/extensions/linkify.ts`, `packages/chat/src/editor/Editor.svelte`, `ui/scripts/check-chat-send.mjs`
**Коммит:** 1c1891a4
**Что сделано:** `linkWordBefore` теперь экспортируется. Ветка `send` в `handleKeyDown` вызывает
его до `onSubmit()`.
**Гейт:** S18.
- Настоящий плагин на `EditorState` из схемы редактора делает последнее слово ссылкой.
- Текстом проверяется порядок «linkWordBefore до onSubmit».
- Мутант-перестановка тоже краснеет.
**Статус:** fixed: requires human verification (Enter в живом редакторе).

### WR-02: проверку подмены обходило разбиение текста ссылки метками

**Файлы:** `packages/chat/src/render/linkOpen.ts`, `packages/chat/src/render/DocView.svelte`, `ui/scripts/check-chat-linkify-editor.mjs`
**Коммит:** 6e4743c1
**Что сделано:** `linkRunTexts` склеивает соседние text-узлы с одним `href`. DocView передаёт
потомку склейку (`linkText={runs[i]}`), клик сравнивает адрес с `linkText ?? t`.
**Гейт:** [L7]. Проверяются склейка (`bank.r`+`u` → `bank.ru`), `needsLinkConfirm` по склейке и
проводка; 3 мутанта.

### WR-03: невидимые блоки attachment ломали отправку после удаления чипа

**Файлы:** `packages/chat/src/policies/draftDoc.ts`, `ui/scripts/check-chat-send.mjs`
**Коммит:** 942fb61e
**Что сделано:**
- `buildSendWire` снимает из тела блоки `attachment` и картинки `image`, которых нет среди
  готовых чипов. Блоки затем дописывают сами чипы.
- `mergeRestore` не возвращает в поле невидимые блоки `attachment`.
**Гейт:** S19, 3 мутанта.
**Примечание:** узел картинки удалённого чипа по-прежнему виден в поле до отправки и при
отправке молча отбрасывается. Удаление узла из редактора по крестику не сделано.

### WR-04: рассинхрон чипов файлов

**Файлы:** `packages/chat/src/stores/draftFiles.svelte.ts`, `packages/chat/src/stores/pending.svelte.ts`, `packages/chat/src/components/Composer.svelte`, `ui/scripts/check-chat-draft-files.mjs` (новый гейт, подключён в `pnpm lint`), `ui/scripts/check-chat-pending.mjs`, `ui/package.json`
**Коммит:** d59e119b
**Что сделано:**
- Если чип сняли во время загрузки, после её окончания файл удаляется на сервере.
- `clearAfterSend(conv, sentIds)` снимает только ушедшие id.
- Исход `CLAIMED` вызывает новый хук `onUnknown`, Composer по нему сверяет чипы через
  `refreshDraftFiles`. Эта функция не меняет открытую беседу.
- Слоты лимита занимают только чипы в состоянии `uploading`/`ready`.
**Гейт:**
- check-chat-draft-files [F1..F5], 5 мутантов.
- check-chat-pending [P9]: `onUnknown` вызывается ровно раз.
**Примечание:** сверка после перезагрузки (reconcile) чипы не перечитывает. После перезагрузки их
берёт с сервера `loadForConversation` при монтировании Composer.

### WR-05: ответ оставался выбранным, пока сообщение было в пути

**Файлы:** `packages/chat/src/stores/pending.svelte.ts`, `packages/chat/src/stores/reply.svelte.ts`, `ui/scripts/check-chat-send.mjs`
**Коммит:** ee8de1fa
**Что сделано:**
- Ответ снимается синхронно в `send()` после `beginSend`.
- «Удалить» неотправленного возвращает выбор ответа (`restoreReply`), если за это время не
  выбрали другой. Раньше в этом сценарии ответ просто оставался выбранным, так что поведение для
  него сохранено.
**Гейт:** S20. Второе сообщение, пока первое в пути, уходит без `replyToId`; после «Удалить» выбор
возвращается. 2 мутанта.

### WR-06: отказ транзакции по лимитам документа был молчаливым

**Файлы:** `packages/chat/src/components/Composer.svelte`, `packages/chat/src/policies/composerKeys.ts`, `ui/scripts/check-chat-send.mjs`
**Коммит:** 63da4a87
**Что сделано:** Composer передаёт Editor `onLimit` и показывает `limitText(reason)` в `.foot`.
Текст снимается следующей правкой.
**Гейт:** S15 и S17, 2 мутанта.

### WR-07: признак «внутренняя вставка» подделывается (исправлено частично)

**Файлы:** `packages/chat/src/policies/fileTransfer.ts`, `packages/chat/src/doc/wireDoc.ts`, `ui/scripts/check-chat-file-transfer.mjs`, `ui/scripts/check-chat-editor-schema.mjs`
**Коммит:** c1100695
**Что сделано:**
- `shouldAcceptPastedFiles` отбрасывает файлы только при копии картинки самого редактора:
  `data-pm-slice` вместе с `data-attachment-id`. Настоящие файлы, скопированные вместе со срезом
  чужого ProseMirror, больше не теряются.
- `wireDoc.pickAttrs` снимает `language` и `start` меньше 1 (или не целое).
**Гейт:**
- check-chat-file-transfer F2: новый кейс и 3 мутанта.
- check-chat-editor-schema: 3 кейса и 3 мутанта.
**Не сделано:** надёжная метка собственного буфера редактора (через `clipboardSerializer`, с id
сессии), поэтому для чужого HTML с `data-pm-slice` очистка `cleanPastedHtml` по-прежнему
пропускается. Сериализатор буфера ProseMirror без живой проверки в WebView2/WKWebView легко
сломает внутреннее копирование картинок и упоминаний (G-9). Последствия обхода уже закрыты:
- отказ зеркала больше не теряет набранное (CR-02);
- `language` и `start` чистятся;
- «@все» проверяет сервер.
**Статус:** fixed: requires human verification (частичное исправление).

### WR-09: «@все» в UI было доступно только Автору

**Файлы:** `packages/chat/src/policies/mentionList.ts`, `packages/chat/src/host.ts`, `packages/chat/src/editor/Editor.svelte`, `ui/src/features/chat/chatHost.ts`, `ui/scripts/check-chat-editor-schema.mjs`
**Коммит:** 2c54994c
**Что сделано:**
- Новая функция `canMentionAllFor(members, me, isAdmin)`.
- В `ChatHost` добавлен необязательный `isAdmin()`. Trackly берёт его из
  `authStore.user.role === 'admin'`.
- Editor вычисляет право через эту функцию.
**Гейт:** часть C check-chat-editor-schema: кейсы права и проводка Editor; 2 мутанта.
**Примечание:** Link (`link-ui`) хост чата пока не ставит. Когда начнёт, ему нужно передать
`isAdmin`.

### IN-01: валидация im_emoji_use слабее узла emoji; вытеснение не по смыслу списка

**Файлы:** `crates/trackly-app/src/services/im_service.rs`, `crates/trackly-infra/src/repos/im_ops.rs`, `crates/trackly-app/tests/im_emoji_recent.rs`
**Коммит:** 0f3cda2e
**Что сделано:**
- `im_emoji_use` проверяет `im_doc::contains_spoofing`: хангыль-филлеры, мягкий перенос, ZWJ
  вне пары пиктограмм.
- Вытеснение идёт в порядке списка: `uses DESC, last_used DESC`. Только что использованное
  эмодзи не вытесняется никогда (`emoji <> ?3`), иначе новое не могло бы попасть в заполненный
  список и копить счёт.
**Гейт:** Rust-тесты `frequent_emoji_survives_many_new_ones`, `zwj_sequence_is_accepted` и
расширенный `invalid_emoji_is_rejected`. Два из них падают на прежнем коде (проверено откатом
исходника).
**Статус:** fixed: requires human verification. Порядок вытеснения меняет семантику D-18: частые
старые эмодзи теперь держатся дольше недавних разовых.

### IN-02: дубль списка MIME с миниатюрой

**Файлы:** `crates/trackly-core/src/domain/attachments.rs`, `crates/trackly-app/src/services/attachment_service.rs`, `crates/trackly-app/src/services/im_service.rs`
**Коммит:** 529f4ee4
**Что сделано:** `PHOTO_MIMES` и `has_thumbnail_mime` перенесены в
`trackly_core::domain::attachments` и используются в обоих местах. Добавлен unit-тест.

### IN-03: лишний `{#key conversationId}` в Composer

**Файлы:** `packages/chat/src/components/Composer.svelte`, `ui/scripts/check-chat-send.mjs`
**Коммит:** 1565da88
**Что сделано:** внутренний `{#key}` убран. Инвариант «ChatShell пересоздаёт Composer по
`{#key conversation.id}`, своего ключа у Composer нет» держит S17 с мутантом.

### IN-04: replyToId не сохранялся в локальной записи неотправленного

**Файлы:** `packages/chat/src/stores/pending.svelte.ts`, `ui/scripts/check-chat-pending.mjs`, `ui/scripts/check-chat-send.mjs`
**Коммит:** 55d5ff30
**Что сделано:** `StoredRecord.reply` (снимок `ReplyTarget`) пишется при `send`, читается с
проверкой формы. Сверка «не найдено» возвращает выбор ответа (последний из ответов).
**Гейт:** P10, 3 мутанта.

### IN-05: счётчик длины считал по неочищенному JSON

**Файлы:** `packages/chat/src/policies/draftDoc.ts`, `packages/chat/src/components/Composer.svelte`, `ui/scripts/check-chat-send.mjs`
**Коммит:** 2d3d047b
**Что сделано:** функция `liveLength(json)` считает по `toWireDoc(json).plainText`. При отказе
зеркала она считает по сырому JSON. Composer использует её.
**Гейт:** S15 и S17, 2 мутанта.

### IN-06: загрузка в черновик там, где отправка запрещена

**Файлы:** `crates/trackly-app/src/services/attachment_service.rs`, `crates/trackly-app/tests/im_draft_attachments.rs`
**Коммит:** bb5e4486
**Что сделано:** `Intent::Attach` для `ImDraft` проверяет `can_post_in`, включая диалог с
отключённым собеседником.
**Гейт:** Rust-тест `im_draft_upload_forbidden_when_dialog_peer_disabled`; на прежнем коде он
падает.
**Не сделано (ложная посылка):** «в архивной беседе файлы черновика остаются навсегда».
Архивация (`archive_if_empty_on`) происходит только когда не осталось действующих участников, а
при выходе каждого его файлы черновика уже стираются (`discard_user_drafts_files_on`). Других
путей архивации в коде нет, поэтому `DeleteOwn` в архиве не менялся.

### WR-08: системная замена эмодзи превращала текстовые символы (↗ ✔ ‼ ▶ ☺ ✉) в картинки

**Файлы:** `packages/chat/src/policies/emojiConvert.ts`, `ui/scripts/check-chat-emoji.mjs`, `.planning/phases/49-rich-editor/49-CONTEXT.md`
**Коммит:** 44c3b1a9 (итерация 2)
**Решение пользователя (2026-12-12):** вариант (б), «только явные эмодзи».
**Что сделано:**
- `convertSystemEmoji` превращает кластер в узел `emoji` только для явного эмодзи. Явный
  означает, что у первого знака есть свойство `\p{Emoji_Presentation}` или в кластере стоит
  U+FE0F (`isExplicitEmoji`). Символы, которые по умолчанию отображаются как текст (↗ ✔ ‼ ▶ ☺ ✉
  и ❤ без FE0F), остаются текстом, даже если есть в наборе. Принятое следствие: ❤ без FE0F
  остаётся текстом.
- Правило действует на все пути через `emojiSystem` (ввод с клавиатуры, Win+., вставка). Окно
  эмодзи и автозамена `:)`/`<3` вставляют узел напрямую, их правило не затрагивает.
- В D-16(в) в 49-CONTEXT.md добавлено датированное уточнение.
- Зеркала на Rust нет: `im_doc.rs` проверяет только символ узла `emoji` (длину и отсутствие
  подмены) и не решает, что конвертировать. Общая фикстура не нужна.
**Гейт:** check-chat-emoji [C1].
- Кейс «❤ без FE0F» инвертирован.
- ❤ ↗ ✔ ▶ ‼ ☺ ✉ без FE0F остаются text, с FE0F становятся emoji. Есть ли символ в наборе,
  проверяется отдельно, иначе кейсы были бы вакуумны.
- ❤️ и 😀 становятся emoji. Список «✔ готово ↗ далее» не меняется, в «❤😀» текстом остаётся
  только сердце.
- 3 мутанта: возврат прежнего поведения (без `isExplicitEmoji`), без учёта U+FE0F, без учёта
  Emoji_Presentation. Все краснеют.

## Требует проверки человеком (живая UAT)

1. CR-01: клик по UNC-ссылке, по `file://` и по ссылке с подменённым текстом в ленте открывает
   окно подтверждения (браузер и десктоп). Enter на ссылке без href тоже открывает окно.
2. CR-02: Ctrl+C/Ctrl+V картинки внутри поля и вставка текста с `\v` из Word: отправка уходит с
   тем, что на экране, а поле не очищается при отказе.
3. WR-01: «смотри https://…⏎» при закрытой панели «Aa» уходит со ссылкой.
4. WR-07: копирование картинки внутри редактора на Windows (G-9) по-прежнему не заводит
   `thumb.jpg` как новое вложение.
5. IN-01: подтвердить новый порядок вытеснения «часто используемых».
6. WR-08: вставка списка с «✔» и стрелками остаётся текстом, а эмодзи из Win+. и с клавиатуры
   macOS по-прежнему становятся Twemoji.

## Гейты после последней правки

Перед возвратом гейты запускались по отдельности в foreground:
- `pnpm --dir ui lint`, `pnpm --dir ui svelte-check`, `pnpm --dir ui build`, `pnpm --dir link-ui lint`;
- `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256`;
- новые и изменённые гейты под Node 20.11.0;
- `cargo clippy -p trackly-core -p trackly-infra -p trackly-app --all-targets -D warnings`,
  `cargo fmt --check`;
- точечные `cargo test`: `app_server im_emoji_recent`, `app_attachments`, `trackly-core --lib attachments`.

Итерация 2 (WR-08), после коммита 44c3b1a9, в основном репозитории, по отдельности в foreground:
`pnpm --dir ui lint`, `pnpm --dir ui svelte-check` (0 ошибок), `pnpm --dir ui build`,
`check-chat-emoji.mjs` и `--selftest` под Node 20.11.0 (17 мутантов красные),
`node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256`. Всё зелёное. Rust не
менялся, cargo не запускался.

---

_Исправлено: 2026-12-12T08:40:00Z_
_Исправитель: Claude (gsd-code-fixer)_
_Итерация: 2_
