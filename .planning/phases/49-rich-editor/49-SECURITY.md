---
phase: 49
slug: rich-editor
status: verified
threats_total: 129
threats_closed: 129
threats_open: 0
asvs_level: 1
block_on: high
created: 2026-12-14
---

# Фаза 49 — Безопасность

> Контракт безопасности фазы: реестр угроз, принятые риски, журнал аудита.
> Реестр составлен при планировании: 34 плана, 129 угроз. Из них 108 `mitigate` и 21 `accept`, `transfer` нет.
> **Итог: закрыто 129 из 129, открытых нет.**
> Каждая `mitigate`-угроза проверена по коду HEAD (`d1ff1bb7`, main), а не по SUMMARY. Если в плане указан тест или гейт, он найден и прогнан (см. «Журнал аудита»).
> Правки ревью раунда 4 (`49-REVIEW-FIX.md`, WR-01…WR-06 и IN-01) поменяли защиту в планах 49-29…49-34. Решения 49-30 и 49-33 (повтор картинки разрешён) поменяли защиту в 49-01 и 49-05. Вердикт вынесен по текущему коду. Если исходная формулировка защиты устарела, это отмечено в столбце «Защита».

Правило вердикта. `closed`: объявленная защита есть в HEAD в нужном месте и на всех точках входа. `open`: защиты нет, или объявленное поведение нарушается. Если объявленное выполнено, а у остатка объявления не было, ставится `closed` с замечанием.

---

## Границы доверия

| Граница | Описание | Что пересекает |
|---------|----------|----------------|
| редактор (webview / LAN-браузер) -> `im_send` | документ сообщения от недоверенного клиента | JSON `{v:1,doc}`, `text`, `attachmentId`, `replyToId`, `clientMsgId` |
| клиент -> `attachments` (`im_draft`) | загрузка файлов в черновик беседы | файл, имя, MIME, `parent_id` = беседа |
| клиент -> `im_emoji_use` / `im_emoji_recent_list` | строка эмодзи от клиента | `emoji` |
| сервер -> рендер Svelte (`DocView`) | чужой документ, ссылки, имена файлов, цитаты | узлы, `href`, метаданные вложений |
| буфер обмена / вставка -> редактор | HTML из Word/Outlook/браузера, файлы | HTML, `<img src>`, файлы |
| ссылка чужого сообщения -> `reveal_share_path` / `link_reveal_path` -> `explorer.exe` / `open` | недоверенный UNC/`file://` попадает в запуск процесса ОС | строка пути |
| LAN-браузер -> HTTP-сервер | команда показа пути только для десктопа | маршрута нет |
| localStorage общего ПК | режим масштаба просмотрщика | строка режима |
| артефакты -> публичный репозиторий | утечка остаётся в истории git | реальные данные |

---

## Реестр угроз

### 49-01: схема документа (Rust + JS-зеркало)

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-01-1 | Spoofing | текст/эмодзи документа | mitigate | `contains_spoofing` вызывается в `check_text` (`crates/trackly-core/src/domain/im_doc.rs:227-234`) для text и label, в узле emoji (`im_doc.rs:551`). Зеркало `isSpoofingCp`/`stripSpoofing` в `packages/chat/src/doc/docSchema.ts:408`. Паритет держит `check-chat-doc-parity` (фикстура `scripts/fixtures/chat-doc/cases.json`). Тесты `im_doc.rs:823-837` | closed |
| T-49-01-2 | DoS | лавина image/attachment | mitigate | `MAX_MEDIA = 10` (`im_doc.rs:31`, проверка `:574-575`), зеркало `docSchema.ts:22,653`, кейсы фикстуры | closed |
| T-49-01-3 | Tampering | повтор attachmentId | mitigate | `dup_attachment` (`im_doc.rs:561-565`). Формулировка уточнена планами 49-30/49-33: повтор image того же id допустим, смесь image+attachment и повтор attachment отклоняются. Двойного учёта нет: id в `attachment_ids` один раз (`:572-578`), claim по уникальному списку | closed |
| T-49-01-4 | Tampering | рассинхрон Rust/JS | mitigate | `ui/scripts/check-chat-doc-parity.mjs` + golden-фикстура, мутанты по реальному исходнику; `--selftest` и прогон зелёные (2026-12-14) | closed |

### 49-02: файлы черновика беседы

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-02-1 | Info Disclosure | чужие файлы `im_draft` (IDOR) | mitigate | `authorize_im` (`crates/trackly-app/src/services/attachment_service.rs:184-240`): у `DeleteAny`/`ManageDeleted` для черновика `Forbidden`, у админа обхода нет. Список фильтруется по `uploaded_by_user_id` (`:405`), чтение чужого даёт `NotFound` (`:501`). Тесты `im_draft_files_private_to_author_even_for_admin`, `im_draft_list_returns_only_own_files` | closed |
| T-49-02-2 | Info Disclosure | чтение `im_message` вне окна | mitigate | `authorize_im`, ветка `ImMessage` (`attachment_service.rs:242-271`): `member_window` + `message_in_window_on`; вышедший без `left_seq` получает `Forbidden`. Тесты `im_message_read_follows_visibility_window`, `reader_outside_window_gets_neither_message_nor_attachments` | closed |
| T-49-02-3 | DoS | лавина загрузок в черновик | mitigate | `IM_DRAFT_MAX_FILES = 10` (`crates/trackly-core/src/domain/attachments.rs:31`), подсчёт внутри транзакции писателя (`attachment_service.rs:638-651`), лимит размера прежний. Тест `im_draft_eleventh_file_rejected_too_many` | closed |
| T-49-02-4 | Tampering | вредоносное имя/MIME | accept | см. «Принятые риски» | closed |

### 49-03: «часто используемые» эмодзи (сервер)

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-03-1 | Tampering | emoji с HTML/bidi | mitigate | `ImService::emoji_use` (`crates/trackly-app/src/services/im_service.rs:1046-1068`): длина `MAX_EMOJI_CHARS`, `<>&"'`, управляющие, `contains_spoofing` | closed |
| T-49-03-2 | DoS | раздувание таблицы | mitigate | `EMOJI_RECENT_LIMIT = 24`; `emoji_use_on` обрезает список в той же транзакции (`crates/trackly-infra/src/repos/im_ops.rs:761-785`) | closed |
| T-49-03-3 | Info Disclosure | чужой список | mitigate | `emoji_recent_list_on` выбирает `WHERE user_id = ?1` (`im_ops.rs:788-800`), `user_id` берётся из `caller`. Тест изоляции в `crates/trackly-app/tests/im_emoji_recent.rs` (suite `app_server`) | closed |

### 49-04: отправка документа с вложениями

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-04-1 | Info Disclosure | чужой attachmentId (WR-03) | mitigate | `claim_draft_attachment_on` (`im_ops.rs:604-620`): один UPDATE с условиями `parent_kind='im_draft' AND parent_id=conv AND uploaded_by=user AND deleted IS NULL`. Вызов внутри транзакции писателя (`im_service.rs:660-667`), если строк 0, возвращается `Err` и транзакция откатывается. Тесты `foreign_draft_file_is_rejected_and_untouched`, `file_from_other_conversation_is_rejected`, `missing_and_deleted_ids_are_rejected` | closed |
| T-49-04-2 | Tampering | повтор clientMsgId | mitigate | replay-ветка до переноса и до `can_post` (`im_service.rs:527-533`). Тест `replay_keeps_message_and_moved_id_cannot_be_reused` | closed |
| T-49-04-3 | DoS | больше 10 медиа | mitigate | `MAX_MEDIA` валидатора + `IM_DRAFT_MAX_FILES`. Тест `ten_media_pass_eleven_fail` | closed |
| T-49-04-4 | Spoofing | невидимые символы | mitigate | для ветки text вызывается `strip_spoofing` (`im_service.rs:487`), документ отклоняется через `validate_doc` (`:500`) | closed |
| T-49-04-5 | Info Disclosure | файлы после выхода | mitigate | `discard_user_drafts_files_on` (`im_ops.rs:623-638`) вызывается из `depart_on` (`im_ops.rs:330`), через него идут `leave_on` и `remove_member_on`. Тест `leaving_room_discards_only_own_draft_files` | closed |

### 49-05: wire-документ на клиенте, зависимости TipTap

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-05-1 | Tampering | лишние attrs/узлы getJSON | mitigate | `toWireDoc` (`packages/chat/src/doc/wireDoc.ts:218-238`): `cleanNode` по белому списку, затем `validateDoc` зеркала. Гейты `check-chat-editor-schema`, `check-chat-doc-parity` с мутантами зелёные | closed |
| T-49-05-2 | Spoofing | невидимые символы из вставки | mitigate | `stripSpoofing` в нормализации текста `wireDoc.ts:103` до проверки | closed |
| T-49-05-3 | Tampering | подмена пакета | mitigate | `@tiptap/*` закреплены точно на `3.35.0` (`packages/chat/package.json:17-25`), lockfile `pnpm-lock.yaml:1033`. У установленного `@tiptap/starter-kit` есть только скрипт `build`, `postinstall` нет. Аудит легитимности в `49-RESEARCH.md:161-174` | closed |
| T-49-05-4 | Info Disclosure | дубли attachmentId | mitigate | `toWireDoc` пропускает уже встреченные id (`wireDoc.ts:225-226`), сервер всё равно отклоняет недопустимые повторы (T-49-01-3) | closed |

### 49-06: DTO сообщения (цитата, вложения)

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-06-1 | Info Disclosure | replyTo.preview до окна | mitigate | оригинал фильтруется `in_window` (`im_service.rs:170-174`), вне окна ставится `available:false` и автор/превью `None` (`:213-219`). Тест `reply_to_message_before_reader_window_leaks_nothing` (`crates/trackly-app/tests/im_reply.rs:133`) | closed |
| T-49-06-2 | Info Disclosure | attachments[] чужих | mitigate | вложения выбираются только по id строк страницы и видимых оригиналов (`im_service.rs:178-183`) | closed |
| T-49-06-3 | DoS | N+1 | mitigate | `attachments_map_on` выполняет один `IN (...)` (`im_ops.rs:650-663`) | closed |
| T-49-06-4 | Tampering | имя файла в превью | accept | см. «Принятые риски» | closed |

### 49-07: расширения редактора

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-07-1 | Info Disclosure | внешняя картинка | mitigate | `AttachmentImage.parseHTML` разбирает только `img[data-attachment-id]` (`packages/chat/src/editor/extensions/image.ts`), правила для `<img src>` нет | closed |
| T-49-07-2 | Tampering | javascript:/data:/ftp/tel | mitigate | `SafeLink.isAllowedUri = isAllowedHref` (`editor/extensions/safeLink.ts:17`), `autolink:false`, `linkOnPaste:false` | closed |
| T-49-07-3 | Tampering | схема шире серверной | mitigate | `check-chat-editor-schema` часть B (мутанты) зелёная | closed |
| T-49-07-4 | EoP | подмена типа узла | mitigate | `link: false` в StarterKit (`editor/extensions/schema.ts:31`), мутант в гейте `check-chat-editor-schema` | closed |

### 49-08: набор эмодзи Twemoji

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-08-SC | Tampering | установка emojibase-data | mitigate | `emojibase-data` закреплён точно на `18.0.0` и стоит только в `devDependencies` ui (`ui/package.json`, `pnpm-lock.yaml:1233`). `@twemoji/svg` не установлен, 509 svg лежат в репозитории (`packages/chat/src/emoji/svg/`) | closed |
| T-49-08-1 | Tampering | скрипты в SVG | mitigate | рендер только `<img src>` (`render/DocView.svelte` ветка emoji). Гейт `check-chat-emoji` [A3] проверяет, что в svg нет `<script`/`on*=`, мутант `<script>` прилагается | closed |
| T-49-08-2 | Repudiation | лицензия CC-BY | mitigate | `packages/chat/src/emoji/LICENSE-TWEMOJI-GRAPHICS.txt`, гейт [A4] проверяет файл. Строка в «О программе»: `link-ui/src/components/AboutModal.svelte:73`. Замечание З-2 | closed |
| T-49-08-3 | DoS | раздувание бандла | mitigate | `?url&no-inline` (`packages/chat/src/emoji/emojiSet.ts:7`), замер до/после в `49-08-SUMMARY.md:58-68` | closed |

### 49-09: вставка, автоссылки, лимиты

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-09-1 | Tampering | XSS через HTML вставки | mitigate | `cleanPastedHtml` (`editor/extensions/paste.ts:5`, `policies/pasteClean.ts`) + схема PM + `toWireDoc` + серверный `validate_doc`. Кейсы `javascript:`/`<script>` в `check-chat-linkify-editor` | closed |
| T-49-09-2 | Tampering | автоссылка с запрещённой схемой | mitigate | `linkCandidate` пропускает только через `isAllowedHref` (`policies/linkPolicy.ts:27-34`), используется в `extensions/linkify.ts:27,48` | closed |
| T-49-09-3 | Info Disclosure | NTLM по UNC/file | mitigate | `needsLinkConfirm` для `unc`/`file` всегда true (`linkPolicy.ts:58-61`), у UNC/file нет href (`render/DocView.svelte:135-151`). Остаток относится к IN-01 (D-19 Ф.47) | closed |
| T-49-09-4 | Spoofing | текст ≠ адрес | mitigate | `needsLinkConfirm` сравнивает видимый текст и адрес (`linkPolicy.ts:62-64`), LinkConfirm показывает полный адрес | closed |
| T-49-09-5 | DoS | глубина/узлы | mitigate | `filterTransaction` + `docLimitViolation` (`editor/extensions/limits.ts:48-55`), `MAX_DEPTH=12`/`MAX_NODES` зеркалят Rust | closed |

### 49-10: упоминания и эмодзи в редакторе

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-10-1 | EoP | @все не-Автором | mitigate | клиент: `canMentionAllFor` (`editor/Editor.svelte:309`, `extensions/mentionSuggest.ts:47`). Сервер: `MentionKind::All` для не-`creator` и не-админа даёт `Forbidden` (`im_service.rs:574-577`) | closed |
| T-49-10-2 | Spoofing | подмена ФИО в упоминании | mitigate | `relabel_mentions` по серверным именам (`im_service.rs:622`), `sanitize_label` через `strip_spoofing` (`im_doc.rs`) | closed |
| T-49-10-3 | Tampering | emoji.char с HTML | mitigate | сервер валидирует `char` (`im_doc.rs:545-555`) | closed |
| T-49-10-4 | Info Disclosure | ушедшие в списке @ | mitigate | `filterMentionItems` пропускает `left`/`disabled` (`policies/mentionList.ts:51`) | closed |

### 49-11: «часто используемые» (клиент)

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-11-1 | Info Disclosure | список на общем ПК | mitigate | стор `packages/chat/src/stores/emojiRecent.svelte.ts` ходит в `im_emoji_recent_list`/`im_emoji_use` (`:37,50`), сбрасывается через `registerUserScopedReset` (`:28`), localStorage в нём нет | closed |
| T-49-11-2 | Tampering | недоверенный char | mitigate | серверная валидация (T-49-03-1) | closed |
| T-49-11-3 | DoS | шквал `im_emoji_use` | accept | см. «Принятые риски» | closed |

### 49-12: чипы вложений

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-12-1 | Tampering | имя файла в чипе | mitigate | `{@html}`/`innerHTML` в `packages/chat/src` нет. Гейт `check-chat-render-safety` [R1] зелёный | closed |
| T-49-12-2 | DoS | лавина загрузок | mitigate | клиент: `checkAddFiles` (`stores/draftFiles.svelte.ts:168`), `MAX_PARALLEL = 3` (`:16,57`). Сервер: T-49-02-3 | closed |
| T-49-12-3 | Info Disclosure | чужие файлы в чипах | mitigate | серверный список по владельцу (`attachment_service.rs:405`) | closed |
| T-49-12-4 | Info Disclosure | внешняя картинка из буфера | mitigate | `insertAttachmentImage` только по id. `<img src>` схема не принимает (T-49-07-1) | closed |

### 49-13: рендер документа

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-13-1 | Tampering | XSS в рендере | mitigate | `DocView.svelte` строит DOM узлами Svelte. `check-chat-render-safety` [R1] с мутантами зелёный | closed |
| T-49-13-2 | Info Disclosure | NTLM по UNC/file | mitigate | у UNC/file `<span role="link">` без href (`DocView.svelte:144-151`); `LinkConfirm.svelte` показывает полный адрес и «Скопировать путь» | closed |
| T-49-13-3 | Info Disclosure | IDOR по id из документа | mitigate | `render/MessageMedia.svelte:11-12,30`: метаданные только из `attachments[]`. Если записи нет, рисуется плашка, запроса нет | closed |
| T-49-13-4 | Spoofing | текст скрывает адрес | mitigate | `needsLinkConfirm` (`render/linkOpen.ts:41`) + `title={href}` (`DocView.svelte:141,149`) | closed |
| T-49-13-5 | Info Disclosure | window.opener | mitigate | `rel="noopener noreferrer"` (`DocView.svelte:140`), `window.open(..., 'noopener,noreferrer')` (`LinkConfirm.svelte:27`) | closed |

### 49-14: черновик и отправка

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-14-1 | Tampering | недоверенный JSON черновика | mitigate | `parseWire` (`policies/draftDoc.ts:33-44`): при ошибке разбора получается текст, HTML не используется; `setContent` фильтрует схемой | closed |
| T-49-14-2 | Tampering | отправка непроверенного | mitigate | отправка идёт только через `toWireDoc` + `validateDoc` (`draftDoc.ts:74,121`), при `{ok:false}` отправки нет; сервер проверяет повторно | closed |
| T-49-14-3 | Info Disclosure | чужие чипы после смены пользователя | mitigate | `registerUserScopedReset` в `drafts`, `draftFiles`, `reply`, `pending`, `membership`, `readTracker`, `emojiRecent`; `{#key conversation.id}` (`components/ChatShell.svelte:250`). Гейт `check-user-scoped-reset` зелёный | closed |
| T-49-14-4 | DoS | гигантский текст | mitigate | `filterTransaction` (T-49-09-5) + `MAX_TEXT_CHARS = 20000` (`docSchema.ts:33,764`) | closed |

### 49-15: поповер ссылки

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-15-1 | Tampering | запрещённая схема через поповер | mitigate | `linkError` (`policies/toolbarModel.ts:133`, вызов `editor/LinkPopover.svelte:56`), дальше `isAllowedUri`, `toWireDoc` и сервер | closed |
| T-49-15-2 | Spoofing | текст скрывает адрес | mitigate | подтверждение у читателя (T-49-13-4) | closed |
| T-49-15-3 | Tampering | HTML в полях поповера | accept | см. «Принятые риски» | closed |

### 49-16: цитата ответа

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-16-1 | Info Disclosure | цитата до окна | mitigate | `components/ReplyQuote.svelte:16` рисует только при `reply.available`. Серверная часть описана в T-49-06-1 | closed |
| T-49-16-2 | Tampering | reply_to_id чужой беседы | mitigate | `message_in_window_on(&tx, conversation_id, rid, &w)` (`im_service.rs:566-571`). Тест `reply_to_other_conversation_is_rejected` | closed |
| T-49-16-3 | Tampering | текст цитаты как HTML | mitigate | вывод текстом, `check-chat-render-safety` охватывает `packages/chat/src` | closed |

### 49-17…49-28: UAT, правки UI по пробелам

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-17-1 | Info Disclosure | реальные данные в протоколе | mitigate | в `49-HUMAN-UAT.md` только «Иванов И.И.»/«Петров П.П.». `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256`: PASS, 0 нарушений (2026-12-14) | closed |
| T-49-17-2 | Repudiation | ложное «пройдено» | mitigate | правило в `49-HUMAN-UAT.md:107,163`: статус ставит оркестратор по прямому ответу пользователя, пометка «NOT observed live» | closed |
| T-49-17-3 | Tampering | враждебный буфер Word | accept | см. «Принятые риски» | closed |
| T-49-18-01 | DoS | Feed load/error | mitigate | `components/Feed.svelte:347-363`: один слушатель в фазе перехвата, фильтр `tagName !== 'IMG'`, прокрутка только при политике «у низа»; слушатель снимается в cleanup | closed |
| T-49-18-02 | Tampering | разметка Feed | accept | см. «Принятые риски» | closed |
| T-49-18-03 | Info Disclosure | журналы/фикстуры | mitigate | privacy-гейт PASS | closed |
| T-49-19-01 | Tampering | отправка по Enter при IME | mitigate | `policies/composerKeys.ts:59-62` (`isComposing`, `keyCode 229`), `mentionSuggest.ts:23` (`view.composing`). Гейт `check-chat-send` зелёный | closed |
| T-49-19-02 | Repudiation | случайная отправка из списка | accept | см. «Принятые риски» | closed |
| T-49-19-03 | Info Disclosure | журналы/фикстуры | mitigate | privacy-гейт PASS | closed |
| T-49-20-01 | Tampering | DocView.svelte | mitigate | `{@html}`/`innerHTML` нет, гейт [R1] зелёный | closed |
| T-49-20-02 | DoS | вложенные списки | accept | см. «Принятые риски» | closed |
| T-49-20-03 | Info Disclosure | фикстуры | mitigate | privacy-гейт PASS | closed |
| T-49-21-01 | DoS | ResizeObserver | accept | см. «Принятые риски» | closed |
| T-49-21-02 | EoP | меню «Ещё» | mitigate | кнопки и меню идут через один `runToolbarCommand` (`editor/Toolbar.svelte:133,139`, `FloatingMenu.svelte:102`, `toolbarCommands.ts:59`) | closed |
| T-49-21-03 | Info Disclosure | журналы/фикстуры | mitigate | privacy-гейт PASS | closed |
| T-49-22-01 | Tampering | Editor.svelte | mitigate | `{@html}`/`innerHTML` нет, гейт [R1] зелёный | closed |
| T-49-22-02 | DoS | FloatingMenu/поповеры | accept | см. «Принятые риски» | closed |
| T-49-22-03 | Info Disclosure | журналы/фикстуры | mitigate | privacy-гейт PASS | closed |
| T-49-23-01 | Info Disclosure | HUMAN-UAT, SUMMARY | mitigate | вымышленные имена, хосты-заглушки (`<имя-этого-ПК>`). Privacy-гейт PASS | closed |
| T-49-23-02 | Repudiation | авто-принятие чекпоинта | mitigate | как T-49-17-2. Раунды 1–5 закрыты прямым ответом пользователя (`49-HUMAN-UAT.md:6,207`) | closed |
| T-49-23-03 | Spoofing | LAN-проверка | accept | см. «Принятые риски» | closed |
| T-49-24-01 | Tampering | inline style | accept | см. «Принятые риски» | closed |
| T-49-24-02 | Info Disclosure | тесты/SUMMARY | mitigate | privacy-гейт PASS | closed |
| T-49-25-01 | Tampering | `.reply-btn` | accept | см. «Принятые риски» | closed |
| T-49-25-02 | Info Disclosure | SUMMARY | mitigate | privacy-гейт PASS | closed |
| T-49-26-01 | Spoofing | `shouldAcceptPastedFiles` | mitigate | `policies/fileTransfer.ts:38-46`: маркер только отключает создание файла (`return !isOwnImageCopy`), прав не добавляет; лимиты в `addFiles` и на сервере | closed |
| T-49-26-02 | Tampering | подмена `data-pm-slice` | accept | см. «Принятые риски» | closed |
| T-49-26-03 | Info Disclosure | тесты/SUMMARY | mitigate | privacy-гейт PASS | closed |
| T-49-27-01 | Tampering | `parseZoomMode` | mitigate | белый список четырёх режимов (`packages/attachments/src/zoomMode.ts:21-26`), гейт `check-attachments-viewer` [Z1] с мутантом зелёный | closed |
| T-49-27-02 | DoS | `fitSize` | mitigate | `zoomMode.ts:28-35`: неположительные входы дают 0x0, деления на ноль нет; гейт [Z2] | closed |
| T-49-27-03 | Info Disclosure | iframe PDF | accept | см. «Принятые риски»; маркер `PDF-IFRAME-NO-SANDBOX` в `AttachmentViewer.svelte`, гейт G15 `check-attachments-block` зелёный | closed |
| T-49-27-04 | Info Disclosure | тесты/SUMMARY | mitigate | privacy-гейт PASS | closed |
| T-49-28-01 | Info Disclosure | HUMAN-UAT, картинки стенда | mitigate | картинки стенда вне репозитория (`49-HUMAN-UAT.md:12-17`), privacy-гейт PASS | closed |
| T-49-28-02 | Repudiation | авто-принятие чекпоинта | mitigate | как T-49-23-02 | closed |

### 49-29: крейт `trackly-reveal` (G-11)

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-29-01 | EoP | explorer.exe при голом пути | mitigate | **Усилено WR-02.** `explorer.exe` получает только один аргумент `/select,"<unc>"` для любого входа, папки тоже: формы «открыть объект» больше нет (`crates/trackly-reveal/src/lib.rs:305-318`). Тест `windows_argument_shape_invariant` (`:607-624`) требует `args == ["/select,\"<unc>\""]` | closed |
| T-49-29-02 | Tampering | инъекция аргументов | mitigate | `parse_share_path` (`lib.rs:227-260`): вход начинается с `\\` или `file://`; `"<>|*?:` и управляющие отклоняются (`valid_host`/`valid_segment`, `:151-180`); один аргумент; `Command::new` без shell, `raw_arg` только для построенного плана (`:485-509`) | closed |
| T-49-29-03 | Spoofing | file:// и %-кодирование | mitigate | `percent_decode` в строгий UTF-8 (`lib.rs:192-211`). `%2F/%5C/%00` после декодирования отсекает `valid_segment` (`/`, `\`, `<0x20`). Также отклоняются `..` и `..␠`/`.` в хвосте (`:169-180`), одиночная буква диска (`:156-158`), loopback и пустой хост. **Расширено WR-05:** любые нестандартные числовые формы IPv4, IPv6/`:`, `localhost*`, `wsl$`, `wsl.localhost`, `tsclient` (`:98-149`). Тест `rejects_bad_inputs` | closed |
| T-49-29-04 | Info Disclosure | NTLM к чужому SMB | accept | см. «Принятые риски» | closed |
| T-49-29-05 | DoS | `metadata()` на недоступном SMB | mitigate | **Заменено WR-02.** В Windows до запуска на SMB не обращаемся вовсе: `detect_kind`/`metadata` удалены, процесс запускается без ожидания (`run_plan`, `:485-509`). В macOS `canonicalize` идёт на отдельном потоке с `recv_timeout(3 c)`, по таймауту `Failed` (`:439-461`, `MAC_STAT_TIMEOUT_SECS`). Замечание З-3 | closed |
| T-49-29-06 | Info Disclosure | журнал и тексты ошибок | mitigate | в `Display for RevealError` (`lib.rs:47-57`) только фиксированные фразы, в крейте нет `tracing`. Тест `error_texts_have_no_path` (`:753`) | closed |
| T-49-29-07 | Spoofing | macOS: хост не сверяется | accept | **Фактически устранено WR-04:** см. «Принятые риски» | closed |

### 49-30: повтор картинки, потолок узлов

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-30-01 | DoS | тысячи узлов image | mitigate | `MAX_MEDIA_NODES = 50` (`im_doc.rs:34,567-572`), зеркало `docSchema.ts:27,651`, кейсы 50/51 и мутант в `check-chat-doc-parity`. Тест `media_nodes_over_cap_rejected` | closed |
| T-49-30-02 | EoP / IDOR | чужое вложение повтором | mitigate | `attachment_ids` уникальны (`im_doc.rs:576-578`), WHERE в claim прежний (`im_ops.rs:612-616`). Тест `repeated_foreign_file_is_still_rejected` (`crates/trackly-app/tests/im_attachments.rs:214`) | closed |
| T-49-30-03 | DoS | обход лимита 10 повтором | mitigate | лимит считается по уникальным id (`im_doc.rs:576`). Тест `unique_limit_counts_files_not_nodes` | closed |
| T-49-30-04 | Tampering | смесь image+attachment | mitigate | `im_doc.rs:561-565`, тест `im_doc.rs:869-883`, мутант в гейте | closed |
| T-49-30-05 | Repudiation | расхождение Rust/JS | mitigate | общая фикстура + selftest `check-chat-doc-parity` зелёные | closed |

### 49-31: адаптер Trackly `reveal_share_path`

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-31-01 | EoP | запуск файла | mitigate | `crates/trackly-app/src/tauri_cmds/reveal_path.rs:41-50` только вызывает `trackly_reveal::reveal_share_path`, аргументов сам не собирает | closed |
| T-49-31-02 | EoP | вызов с удалённого клиента | mitigate | HTTP-маршрута нет: `reveal` есть только в `tauri_cmds/` и `specta_export.rs`. Вердикт `CMD_WITHOUT_ROUTE` (`crates/trackly-app/tests/http_route_parity.rs:88-97`), тест зелёный. `capabilities/main.json` даёт права только окну `main` | closed |
| T-49-31-03 | Info Disclosure | путь в журнале | mitigate | `tracing::warn!(kind = ?e, ...)` пишет только вид ошибки (`reveal_path.rs:48`). Тест `mapping_table` проверяет, что в текстах нет `\` | closed |
| T-49-31-04 | DoS | зависание на шаре | mitigate | `tokio::task::spawn_blocking` (`reveal_path.rs:42`), таймаут 3 с на macOS (см. T-49-29-05) | closed |
| T-49-31-05 | Spoofing | подмена видимого адреса | accept | см. «Принятые риски» | closed |

### 49-32: команда Link `link_reveal_path`

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-32-01 | EoP | запуск файла | mitigate | `reveal_precheck` вызывает `parse_share_path` до запуска (`crates/link-app/src/commands.rs:203-207,213`), затем `trackly_reveal::reveal_share_path`. UAT R-26 (marker.cmd не исполнен) — ok | closed |
| T-49-32-02 | Info Disclosure | адрес в журнале | mitigate | в `commands.rs:211-219` нет журнала, ошибка только `CmdErrorCode::Internal` без адреса. Тест `commands_contract` 10/10 | closed |
| T-49-32-03 | Tampering | вызов из webview | accept | см. «Принятые риски» | closed |
| T-49-32-04 | Spoofing | новые CmdErrorCode | mitigate | `crates/link-app/src/state.rs` и `capabilities/main.json` в фазе 49 не менялись (последние коммиты Ф.44/48). Коммит `fbc04dd0` в `link-ui/src/lib/linkApi.ts` добавил только `revealPath`, `KNOWN` прежний | closed |
| T-49-32-05 | DoS | зависание | mitigate | `spawn_blocking` (`commands.rs:215`) + T-49-29-05 | closed |

### 49-33: сохранение копий картинки

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-33-01 | Tampering | чужой attachmentId из буфера | mitigate | сервер (T-49-04-1/T-49-30-02); клиент `pruneMedia` (`policies/draftDoc.ts:89-121`) снимает картинки без готового чипа | closed |
| T-49-33-02 | DoS | размножение image Ctrl+V | mitigate | потолок 50 в зеркале и на сервере (T-49-30-01). UAT R-25 п.7 — ok | closed |
| T-49-33-03 | Repudiation | молчаливая потеря копий | mitigate | `toWireDoc` больше не удаляет повторные узлы image, кейс и мутант в `check-chat-doc-parity`. Тест `repeated_image_of_same_file_is_accepted_and_claimed_once` | closed |
| T-49-33-04 | Info Disclosure | attachmentId в артефактах | accept | см. «Принятые риски» | closed |

### 49-34: кнопка «Открыть в Проводнике» (Trackly UI)

| Threat ID | Категория | Компонент | Disposition | Защита / доказательство | Status |
|-----------|-----------|-----------|-------------|-------------------------|--------|
| T-49-34-01 | EoP | запуск файла по ссылке | mitigate | `ui/src/features/chat/chatHost.ts:39-52` только вызывает `apiCall('reveal_share_path', { path })`. UAT R-27 (marker.cmd не исполнен) — ok | closed |
| T-49-34-02 | Tampering | openPath для не-UNC | mitigate | гард `if (href === null \|\| !isPath) return;` в `packages/chat/src/render/LinkConfirm.svelte:31-35` не зависит от условия показа кнопки. Мутант в `check-chat-reveal` | closed |
| T-49-34-03 | EoP | вызов из LAN-браузера | mitigate | `host.openPath` задаётся только внутри `if ('__TAURI_INTERNALS__' in window)` (`chatHost.ts:35-53`). **Усилено WR-06:** гейт вырезает тело if подсчётом скобок, присваивание должно быть ровно одно и внутри тела; мутанты на литерал, присваивание вне блока, повтор. Маршрута на сервере нет (T-49-31-02) | closed |
| T-49-34-04 | Info Disclosure | адрес в тосте/консоли | mitigate | **Усилено WR-01:** в тосте `details.message` при `VALIDATION`, иначе фиксированная фраза (`chatHost.ts:40-50`), без `console`. Гейт [R6] с мутантом `err.message` | closed |
| T-49-34-05 | Info Disclosure | NTLM к чужому SMB | accept | см. «Принятые риски» | closed |
| T-49-34-06 | Spoofing | текст ≠ адрес | mitigate | `LinkConfirm.svelte` выводит `{href}` (настоящий адрес), а не текст ссылки | closed |

*Status: open · closed*
*Disposition: mitigate (нужна реализация) · accept (документированный риск) · transfer (третья сторона)*

---

## Принятые риски

| Risk ID | Угроза | Обоснование (из плана) | Принял | Дата |
|---------|--------|------------------------|--------|------|
| AR-49-01 | T-49-02-4 | Имя и MIME файла проходят существующий ingest вложений без изменений: MIME по сигнатуре, хэш, `INLINE_MIMES`, `sanitize_file_name` | план 49-02 | 2026-12-14 |
| AR-49-02 | T-49-06-4 | Имя файла в превью усекается и выводится только текстом Svelte (гейт render-safety) | план 49-06 | 2026-12-14 |
| AR-49-03 | T-49-11-3 | `im_emoji_use` вызывается единичными кликами пользователя, рост таблицы ограничен 24 записями (T-49-03-2) | план 49-11 | 2026-12-14 |
| AR-49-04 | T-49-15-3 | Поля поповера ссылки — plain-текст, вывод экранирует Svelte; адрес всё равно проходит `linkError`/`isAllowedHref` | план 49-15 | 2026-12-14 |
| AR-49-05 | T-49-17-3 | Враждебный буфер Word/Outlook. U-08 проверяли на вымышленном документе, защиту дают `pasteClean` + схема + сервер (планы 05, 09) | план 49-17 | 2026-12-14 |
| AR-49-06 | T-49-18-02 | Разметка Feed не добавила источников HTML, гейт `check-chat-render-safety` остаётся в lint | план 49-18 | 2026-12-14 |
| AR-49-07 | T-49-19-02 | Решение пользователя G-2: при закрытой панели Enter отправляет и в списке, новый пункт создаёт Shift+Enter | пользователь (G-2) | 2026-12-14 |
| AR-49-08 | T-49-20-02 | Глубину и число узлов ограничивает схема (Ф.47, D-17…D-21), CSS-счётчики рекурсии не создают | план 49-20 | 2026-12-14 |
| AR-49-09 | T-49-21-01 | ResizeObserver уже был и снимается в cleanup эффекта. Меняется набор кнопок, а не ширина `.bar`, поэтому цикла resize нет | план 49-21 | 2026-12-14 |
| AR-49-10 | T-49-22-02 | FloatingMenu и поповеры позиционируются по координатам редактора, проверено в UAT 49-23 | план 49-22 | 2026-12-14 |
| AR-49-11 | T-49-23-03 | Проверка в локальной сети стенда, учётные записи тестовые, секретов нет | план 49-23 | 2026-12-14 |
| AR-49-12 | T-49-24-01 | В inline style `styleItems()` только фиксированные токены, пользовательского ввода нет | план 49-24 | 2026-12-14 |
| AR-49-13 | T-49-25-01 | Правка `.reply-btn` касается только положения; `canReply`, обработчик и меню не менялись | план 49-25 | 2026-12-14 |
| AR-49-14 | T-49-26-02 | Если внешняя страница подделает `data-pm-slice`, файл из буфера не прикрепится, его можно прикрепить скрепкой. Узел `image` по-прежнему ссылается только на вложение (D-05) | план 49-26 | 2026-12-14 |
| AR-49-15 | T-49-27-03 | PDF в iframe без sandbox. Риск принят ранее, маркер `PDF-IFRAME-NO-SANDBOX` держит гейт G15 `check-attachments-block` | план 49-27 (риск Ф.41.3) | 2026-12-14 |
| AR-49-16 | T-49-29-04 | Утечка NTLM к чужому SMB-хосту — остаток IN-01, принят в D-19 Ф.47. Перед переходом обязательно LinkConfirm с полным адресом. Проводник пошёл бы туда же при открытии любой сетевой папки | D-19 Ф.47 | 2026-12-14 |
| AR-49-17 | T-49-29-07 | macOS: сверка хоста. При планировании риск принимался, но **WR-04 его фактически устранил**. Монтирование подходит только при `fstype == smbfs` и совпадении `f_mntfromname` с `//[user@]host/share` (`trackly-reveal/src/lib.rs:354-378`); канонический путь должен остаться внутри точки монтирования (`:391-396`, `:450`). Тест `mac_mount_matches_host_and_share` (чужой сервер с той же шарой, `Macintosh HD`, FUSE, подпуть, порт дают `None`). Запись остаётся, чтобы сохранить историю решения | план 49-29 → WR-04 | 2026-12-14 |
| AR-49-18 | T-49-31-05 | LinkConfirm показывает полный адрес (D-12), команда получает тот же `href` | план 49-31 | 2026-12-14 |
| AR-49-19 | T-49-32-03 | Webview Link показывает только собственные страницы, сети нет (ADR 0002). Сообщения рисуются без innerHTML, `capabilities/main.json` не расширялся | план 49-32 | 2026-12-14 |
| AR-49-20 | T-49-33-04 | attachmentId — внутренние числа без персональных данных, в тестах и UAT вымышленные участники | план 49-33 | 2026-12-14 |
| AR-49-21 | T-49-34-05 | То же, что AR-49-16 (IN-01, D-19 Ф.47, подтверждение D-12) | D-19 Ф.47 | 2026-12-14 |

*Принятые риски не всплывают при следующих аудитах.*

---

## Замечания (не открывают угрозу)

- **З-1.** Ветку `cfg(windows)` в `trackly-reveal` локально не компилировали: на машине разработки нет цели `x86_64-pc-windows-msvc` (`49-REVIEW-FIX.md`, раздел «Проверка»). Форму аргументов держит платформенно-независимый `plan_reveal` и тест `windows_argument_shape_invariant`. Запуск на Windows подтверждён живой UAT R-26/R-27 (2026-12-14, marker.cmd не исполнен).
- **З-2.** Атрибуция Twemoji показана в «О программе» только у Link (`link-ui/src/components/AboutModal.svelte:73`). У Trackly (`ui/src`) страницы «О программе» нет, в репозитории есть только файл `LICENSE-TWEMOJI-GRAPHICS.txt`. Гейт [A4] проверяет файл, а не строку в UI. План это допускал («если списка нет — …»), но для дистрибутива Trackly стоит решить, где показывать атрибуцию CC-BY.
- **З-3.** macOS, `resolve_mac`: если `canonicalize` не уложился в 3 с, клик отпускается, а поток с зависшим `canonicalize` остаётся до ответа ОС. Это не входило в объявление угрозы и рантайм не блокирует.
- **З-4.** При аудите `check-chat-drafts --selftest` не уложился в локальный лимит 120 с, прогон гейта без selftest зелёный. CI на `8b5ee212` (ci-fast и ci-full) зелёный. На вердикт угроз это не влияет: T-49-14-1 подтверждена по коду.

---

## Неучтённые флаги

Нет. `## Threat Flags` есть только в `49-02-SUMMARY.md` и `49-16-SUMMARY.md`, оба пишут «новой поверхности нет». Новая поверхность от раунда 4 (`getfsstat`, абсолютный путь к `explorer.exe`, расширенный фильтр хостов) относится к T-49-29-0x и T-49-34-0x и в этих строках описана.

---

## Журнал аудита

| Дата | Угроз | Закрыто | Открыто | Кто |
|------|-------|---------|---------|-----|
| 2026-12-14 | 129 | 129 | 0 | gsd-security-auditor (HEAD `d1ff1bb7`) |

Прогнанные проверки (2026-12-14, на переднем плане):

- `cargo test -p trackly-reveal`: 11/11.
- `cargo test -p trackly-core --lib domain::im_`: 12/12.
- `cargo test -p link-app --test commands_contract`: 10/10.
- `cargo test -p trackly-app --test app_attachments --test app_server --test app_gates -- im_attachments:: im_draft_attachments:: im_emoji_recent:: im_reply:: im_doc_xss:: http_route_parity::`: 23 + 20 + 7, падений нет. Отдельно `im_reply::`: 5/5.
- Node-гейты (`--selftest` и прогон): `check-chat-doc-parity`, `check-chat-editor-schema`, `check-chat-linkify-editor`, `check-chat-markup`, `check-chat-emoji`, `check-chat-render-safety`, `check-chat-reveal`, `check-chat-reply`, `check-chat-draft-files`, `check-chat-feed`, `check-chat-send`, `check-user-scoped-reset`, `check-attachments-viewer`, `check-attachments-block`, `check-chat-linkify` — все зелёные. `check-chat-drafts`: прогон зелёный, selftest см. З-4.
- `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256`: PASS, 0 нарушений.

---

## Подпись

- [x] У всех угроз есть disposition (mitigate / accept)
- [x] Принятые риски внесены в журнал (21)
- [x] `threats_open: 0` подтверждено
- [x] `status: verified` в frontmatter

**Approval:** verified 2026-12-14
