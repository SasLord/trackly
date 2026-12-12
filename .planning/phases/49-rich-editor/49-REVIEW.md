---
phase: 49-rich-editor
reviewed: 2026-12-12T07:39:59Z
depth: standard
files_reviewed: 95
files_reviewed_list:
  - .gitignore
  - crates/trackly-app/src/dto/im.rs
  - crates/trackly-app/src/http/im.rs
  - crates/trackly-app/src/services/attachment_service.rs
  - crates/trackly-app/src/services/im_service.rs
  - crates/trackly-core/src/domain/attachments.rs
  - crates/trackly-core/src/domain/im.rs
  - crates/trackly-core/src/domain/im_doc.rs
  - crates/trackly-infra/src/repos/im_ops.rs
  - link-ui/scripts/check-link-layout.mjs
  - link-ui/src/components/AboutModal.svelte
  - migrations/V066__im_emoji_recent.sql
  - packages/attachments/src/AttachmentViewer.svelte
  - packages/attachments/src/api.ts
  - packages/attachments/src/rejectText.ts
  - packages/attachments/src/zoomMode.ts
  - packages/chat/package.json
  - packages/chat/src/components/Composer.svelte
  - packages/chat/src/components/Feed.svelte
  - packages/chat/src/components/MessageContextMenu.svelte
  - packages/chat/src/components/MessageGroup.svelte
  - packages/chat/src/components/PendingMessage.svelte
  - packages/chat/src/components/ReplyBar.svelte
  - packages/chat/src/components/ReplyQuote.svelte
  - packages/chat/src/doc/docSchema.ts
  - packages/chat/src/doc/plainProjection.ts
  - packages/chat/src/doc/textToDoc.ts
  - packages/chat/src/doc/wireDoc.ts
  - packages/chat/src/editor/AttachmentChips.svelte
  - packages/chat/src/editor/DropOverlay.svelte
  - packages/chat/src/editor/Editor.svelte
  - packages/chat/src/editor/EmojiPicker.svelte
  - packages/chat/src/editor/EmojiSuggestList.svelte
  - packages/chat/src/editor/FloatingMenu.svelte
  - packages/chat/src/editor/LinkPopover.svelte
  - packages/chat/src/editor/MentionList.svelte
  - packages/chat/src/editor/Toolbar.svelte
  - packages/chat/src/editor/extensions/attachment.ts
  - packages/chat/src/editor/extensions/emoji.ts
  - packages/chat/src/editor/extensions/emojiAutoReplace.ts
  - packages/chat/src/editor/extensions/emojiSuggest.ts
  - packages/chat/src/editor/extensions/emojiSystem.ts
  - packages/chat/src/editor/extensions/image.ts
  - packages/chat/src/editor/extensions/indent.ts
  - packages/chat/src/editor/extensions/limits.ts
  - packages/chat/src/editor/extensions/linkify.ts
  - packages/chat/src/editor/extensions/mention.ts
  - packages/chat/src/editor/extensions/mentionSuggest.ts
  - packages/chat/src/editor/extensions/paste.ts
  - packages/chat/src/editor/extensions/physicalKeys.ts
  - packages/chat/src/editor/extensions/safeLink.ts
  - packages/chat/src/editor/extensions/schema.ts
  - packages/chat/src/editor/toolbarCommands.ts
  - packages/chat/src/emoji/LICENSE-TWEMOJI-GRAPHICS.txt
  - packages/chat/src/emoji/data/emoji-ru.json
  - packages/chat/src/emoji/data/emoji-synonyms-ru.json
  - packages/chat/src/emoji/emojiData.ts
  - packages/chat/src/emoji/emojiSet.ts
  - packages/chat/src/emoji/search.ts
  - packages/chat/src/host.ts
  - packages/chat/src/policies/attachmentLimits.ts
  - packages/chat/src/policies/composerKeys.ts
  - packages/chat/src/policies/draftDoc.ts
  - packages/chat/src/policies/emojiConvert.ts
  - packages/chat/src/policies/emojiRecent.ts
  - packages/chat/src/policies/fileTransfer.ts
  - packages/chat/src/policies/linkPolicy.ts
  - packages/chat/src/policies/mentionList.ts
  - packages/chat/src/policies/pasteClean.ts
  - packages/chat/src/policies/plural.ts
  - packages/chat/src/policies/preview.ts
  - packages/chat/src/policies/replyPolicy.ts
  - packages/chat/src/policies/scroll.ts
  - packages/chat/src/policies/toolbarModel.ts
  - packages/chat/src/render/CodeBlockView.svelte
  - packages/chat/src/render/DocView.svelte
  - packages/chat/src/render/LinkConfirm.svelte
  - packages/chat/src/render/MessageMedia.svelte
  - packages/chat/src/render/copyText.ts
  - packages/chat/src/stores/draftFiles.svelte.ts
  - packages/chat/src/stores/draftFilesApi.ts
  - packages/chat/src/stores/drafts.svelte.ts
  - packages/chat/src/stores/emojiRecent.svelte.ts
  - packages/chat/src/stores/messages.svelte.ts
  - packages/chat/src/stores/pending.svelte.ts
  - packages/chat/src/stores/reply.svelte.ts
  - packages/chat/src/types.ts
  - packages/kit/src/components/icons/IconZoomMode.svelte
  - packages/link-design/src/LkMenu.svelte
  - packages/link-design/src/icons.ts
  - packages/link-design/src/styles/tokens.scss
  - pnpm-lock.yaml
  - scripts/fixtures/chat-doc/cases.json
  - scripts/fixtures/chat-preview/cases.json
  - ui/package.json
findings:
  critical: 2
  warning: 9
  info: 6
  total: 17
status: issues_found
---

# Phase 49: отчёт ревью кода

**Проверено:** 2026-12-12T07:39:59Z
**Глубина:** standard
**Файлов:** 95
**Статус:** issues_found

## Краткий итог

Проверены серверная часть (валидатор документа, привязка вложений к сообщению, права на файлы чата,
цитаты ответа, «часто используемые» эмодзи, миграция V066) и клиентская (редактор TipTap, вставка,
перетаскивание, файлы черновика, отправка, рендер документа, подтверждение ссылок, просмотрщик).

Серверная граница доверия выглядит надёжной. `validate_doc` отклоняет документ целиком. Ссылки
проходят грамматику D-19. Вложение привязывается одним `UPDATE` с полным набором условий: вид
родителя, беседа, автор, не удалён. Права на `im_draft` и `im_message` решаются членством и окном
видимости, без опоры на роль. Цитата не раскрывает оригинал за пределами окна читателя. В рендере
нет `{@html}`/innerHTML, `textAlign` уходит только через `style:`-директиву, адреса картинок
собираются из id, а не из документа. XSS-вектора в отрисовке документа не найдено.

Главные дефекты лежат в клиентской логике, и компиляционные гейты их не видят:

1. Модальное окно подтверждения ссылки никогда не показывается: состояние живёт не в том экземпляре
   рекурсивного `DocView`. UNC/file:// ссылки и ссылки с подменённым текстом «мертвы».
2. Если зеркало схемы отвергло живой документ (например, после копирования и вставки картинки
   внутри поля), отправка уходит с **устаревшим** телом из стора, а поле очищается. Набранное
   пропадает, а собеседник получает не то, что было на экране.

## Критические проблемы

### CR-01: Подтверждение ссылки (LinkConfirm) никогда не открывается: UNC/file:// и подменённые ссылки не работают

**Файл:** `packages/chat/src/render/DocView.svelte:93-113, 139-146, 226-228`
**Проблема:** `confirmHref` объявлен как `$state` в КАЖДОМ экземпляре `DocView`, а `<LinkConfirm>`
рисуется только в корневом (`{#if root}`). Ссылки рендерятся в сниппете `marked`, а он вызывается из
экземпляра для узла `text`. Такой экземпляр всегда некорневой (`doc → paragraph → text`), поэтому
`openLink()`/`keyOpen()`/`onclick` пишут `confirmHref` в локальное состояние, которое нигде не
отображается. Последствия:
- для UNC и `file://` (`needsLinkConfirm` всегда true) срабатывает `e.preventDefault()`, и
  ничего не происходит: «Скопировать путь» и «Открыть в Проводнике» (D-12) недостижимы;
- для `http(s)`/`mailto` с текстом, похожим на другой адрес, клик тоже молча гасится;
- `span role="link"` для недопустимых адресов по клику и Enter тоже ничего не делает.

Гейт `check-chat-linkify-editor` проверяет только чистую `needsLinkConfirm`, до компонента он не
доходит. Это рантайм-дефект рун, который svelte-check не видит.
**Исправление:** держать состояние подтверждения в одном месте и передавать вниз через `ctx`
(или через контекст):
```svelte
<!-- DocView.svelte -->
interface Ctx { …; openConfirm: (href: string) => void }
let confirmHref = $state<string | null>(null);           // используется только в root
const childCtx = $derived({
  ...ctx,
  bigEmoji: big,
  openConfirm: root ? (h: string) => (confirmHref = h) : ctx.openConfirm,
});
function openLink(e: Event, href: string, visible: string) {
  if (needsLinkConfirm(href, visible)) { e.preventDefault(); childCtx.openConfirm(href); return; }
  …
}
```
Нужна также рантайм-проверка (харнесс или стенд): клик по UNC-ссылке открывает модальное окно.

### CR-02: Отправка уходит со старым телом черновика, если зеркало схемы отвергло живой документ; набранное теряется

**Файл:** `packages/chat/src/components/Composer.svelte:102-122`, `packages/chat/src/stores/pending.svelte.ts:305-318`
**Проблема:** `onDoc()` при `!r.ok` молча выходит и не обновляет стор: `chatDrafts.editorValue`
остаётся последней валидной версией. Кнопка «Отправить» при этом активна: `canSendDoc` смотрит на
`liveLen` (длину живого документа), а не на его валидность. `submit()` вызывает
`send()` → `peekText()`, и уходит **устаревшее** тело. Затем `api.clear()` стирает то, что
пользователь видел. Итог: собеседник получает предыдущую версию, весь текст после первого
отказа зеркала пропадает, ошибка не показывается (`sendError` выставляется только при отказе
`buildSendWire`, а старое тело валидно).

Состояние достижимо обычными действиями:
- копирование и вставка картинки внутри того же поля (Ctrl+C/Ctrl+V). Внутренняя вставка
  (`data-pm-slice`) разбирает `img[data-attachment-id]`, в документе два узла `image` с одним
  `attachmentId`, `validateDoc` отвечает `dup_attachment`;
- вставка обычного текста с управляющими символами (`\v`, `\f`: так бывает в тексте из Word).
  `textToSlice`/`cleanText` их не удаляют, итог `control_char`;
- вставка HTML от любого другого ProseMirror-редактора (см. WR-07): `codeBlock.language` с
  заглавными буквами, `orderedList.start = 0`, `mention kind=all` → `bad_language`/`bad_start`/и т. п.
**Исправление:** отправлять то, что на экране, и не очищать поле при отказе:
```ts
// Composer.svelte
let docInvalid = $state(false);
function onDoc(json: unknown): void {
  liveLen = …;
  const r = editorJsonToBody(json);
  docInvalid = !r.ok && r.reason !== 'too_long';
  if (!r.ok) return;
  …
}
const sendable = $derived(!disabled && !uploading && !docInvalid && canSendDoc(…));
// и/или в submit(): собирать wire из api.getJSON(), а не из стора
```
Кроме того, `wireDoc.cleanNode` должен снимать дубли `image` с одинаковым `attachmentId` (оставлять
первый) и вычищать управляющие символы, как это сделано для spoofing. Тогда типичная вставка вообще
не будет ломать документ.

## Предупреждения

### WR-01: Автоссылка не срабатывает на последнем слове перед Enter-отправкой

**Файл:** `packages/chat/src/editor/Editor.svelte:343-373`, `packages/chat/src/editor/extensions/linkify.ts:74-79`
**Проблема:** ProseMirror сначала вызывает `handleKeyDown` из `editorProps` (прямые props вида) и
только потом плагины. При закрытой панели «Aa» Enter (и Ctrl/Cmd+Enter всегда) возвращает
`true` после `onSubmit()`, и `Linkify.handleKeyDown` не вызывается. Сообщение «смотри
https://example.ru⏎» уходит без ссылки, хотя D-09 обещает автоссылку по Enter. Гейт проверяет
только `linkCandidate`.
**Исправление:** перед `onSubmit()` применить автоссылку к слову перед курсором (вынести
`linkWordBefore` в экспорт и вызвать в ветке `send`) или делать linkify в `toWireDoc` по последнему
текстовому узлу.

### WR-02: Проверка «текст ссылки не совпадает с адресом» обходится разбиением текста метками

**Файл:** `packages/chat/src/render/DocView.svelte:126-137`
**Проблема:** `needsLinkConfirm(href, t)` получает `t`, то есть текст одного text-узла. Ссылка, текст
которой разбит метками (например, `bank.r` жирным + `u` обычным, оба с `link href=https://evil.example`),
показывает «bank.ru», но каждая часть по отдельности не похожа на адрес (`looksLikeAddress`
требует зону из двух и более букв), и подтверждение не запрашивается. Сейчас это маскирует CR-01,
но после его исправления дыра станет активной.
**Исправление:** сравнивать полный видимый текст ссылки: склеивать соседние text-узлы абзаца с
одинаковым `href` до рендера (в `DocView` для `paragraph`/`heading`) и передавать склеенный текст
в `openLink`.

### WR-03: Невидимые блоки `attachment` в поле ввода: после удаления чипа отправка падает навсегда

**Файл:** `packages/chat/src/editor/extensions/attachment.ts:29-38`, `packages/chat/src/policies/draftDoc.ts:103-115`, `packages/chat/src/stores/draftFiles.svelte.ts:197-213`
**Проблема:** `toWireDoc` дописывает чипы блоками `attachment` в тело отправки. При отказе или
отмене (`discard` → `restore` → `mergeRestore`) это тело возвращается в черновик и в редактор. Там
`attachment` рисуется пустым `div` без UI: пользователь его не видит и удалить не может. Если затем
убрать чип крестиком (вложение удаляется на сервере), в документе остаётся ссылка на удалённый файл.
Сервер отвечает «вложение недоступно» на каждую следующую отправку, повтор не помогает. Тот же
эффект даёт удаление чипа картинки, уже вставленной в текст («В тексте»): узел `image` остаётся.
**Исправление:** при `remove(chip)` удалять из документа редактора узлы `image`/`attachment` с этим
`attachmentId`. При восстановлении тела снимать блоки `attachment` (они и так восстанавливаются
чипами). Либо в `toWireDoc` отбрасывать `attachment`-узлы, которых нет среди готовых чипов.

### WR-04: Рассинхрон чипов файлов: осиротевшие загрузки, «пропадающие» чипы, устаревшие id после доставки

**Файл:** `packages/chat/src/stores/draftFiles.svelte.ts:119-148, 197-213, 231-234`; `packages/chat/src/stores/pending.svelte.ts:265-270`
**Проблема:**
- крестик у чипа в состоянии `uploading`: чип уходит, но загрузка продолжается. После неё
  `patchChip` по отсутствующему ключу ничего не делает, файл остаётся `im_draft` на сервере,
  всплывает при следующем `loadForConversation` и занимает один из 10 слотов;
- `clearAfterSend` (`onSent`) снимает ВСЕ чипы беседы, в том числе добавленные после нажатия
  «Отправить» (они не вошли в сообщение). Они исчезают из UI, но остаются на сервере и
  «воскресают» позже;
- при исходе `CLAIMED` (сообщение доставила другая вкладка) или при сверке после перезагрузки
  `sentHooks` не вызываются, чипы с уже перенесёнными в сообщение id остаются, и следующая
  отправка отклоняется сервером целиком («вложение недоступно») до ближайшего ресинка;
- в `checkAddFiles` чипы с ошибкой тоже считаются в `existing` и занимают слоты лимита.
**Исправление:** у загрузки держать флаг отмены; если чип удалили, после успешной загрузки
вызывать `attachments.remove(id)`. В `onSent` снимать только чипы из `attachmentIds` отправки. При
`CLAIMED` и сверке вызывать `loadForConversation`. В `existing` считать только чипы
`uploading`/`ready`.

### WR-05: Ответ остаётся выбранным до подтверждения сервера, и следующие сообщения тоже становятся ответами

**Файл:** `packages/chat/src/stores/pending.svelte.ts:281-286, 325-327`
**Проблема:** `replyToId` берётся при `send()`, но строка ответа снимается только в `deliver()`
после ответа сервера. Пока сообщение в пути (медленная сеть, офлайн, ретраи), пользователь видит
ReplyBar и отправляет следующее сообщение, и оно тоже уходит с тем же `replyToId`. Получается серия
ответов на один оригинал, которой пользователь не задумывал.
**Исправление:** снимать ответ синхронно в `send()` после успешного `beginSend`, а при отказе
доставки (`failed` → `discard`) возвращать его (`setReply` по сохранённому `replyToId`).

### WR-06: Отказ транзакции по лимитам документа молчаливый

**Файл:** `packages/chat/src/editor/extensions/limits.ts:48-54`, `packages/chat/src/components/Composer.svelte:215-227`
**Проблема:** `Limits.filterTransaction` отклоняет вставку или ввод, а сообщить об этом должен
`onLimit`. Composer `onLimit` не передаёт (в Editor по умолчанию `null`), поэтому большая вставка
просто «не происходит» без объяснения.
**Исправление:** передать `onLimit` из Composer и показывать нейтральный текст в `.foot`
(«Слишком много вложенности / элементов»).

### WR-07: Признак «внутренняя вставка» подделывается любым источником, и очистка HTML пропускается

**Файл:** `packages/chat/src/policies/pasteClean.ts:9-11`, `packages/chat/src/editor/extensions/paste.ts:24-26`, `packages/chat/src/policies/fileTransfer.ts:34-37`
**Проблема:** `isInternalPaste` проверяет только подстроку `data-pm-slice`. Её содержит HTML из любого
ProseMirror/TipTap-редактора (вики, трекеры, почтовые веб-клиенты), а также любая страница, которой
это нужно. Для такого HTML `cleanPastedHtml` не выполняется: атрибуты (`class="language-…"`,
`start`, `data-*` у упоминаний и эмодзи) доходят до разбора схемы и дают документы, которые зеркало
отвергает (запускает CR-02). Вставка `span[data-mention data-kind=all]` подсовывает «@все» в обход
списка участников. Это не XSS (сервер проверит при отправке), но очистка D-07 обходится. Кроме
того, `shouldAcceptPastedFiles` по тому же признаку отбрасывает реальные файлы, скопированные вместе
с таким HTML.
**Исправление:** помечать собственный буфер редактора надёжнее, например через
`clipboardSerializer`/`transformCopied` добавлять маркер с id сессии редактора. Для чужого HTML
всегда выполнять `cleanPastedHtml`. В `wireDoc.pickAttrs` дополнительно отбрасывать `language`
(в UI он не используется) и `start < 1`.

### WR-08: Системная замена эмодзи превращает текстовые символы (↗ ✔ ‼ ▶ ☺ ✉) в картинки и меняет текст

**Файл:** `packages/chat/src/policies/emojiConvert.ts:13-36`, `packages/chat/src/editor/extensions/emojiSystem.ts:157-190`
**Проблема:** `CLUSTER` ловит любой `\p{Extended_Pictographic}` без требования U+FE0F, а
`normalizeEmojiChar` убирает FE0F перед поиском в наборе. В наборе есть символы, которые по
умолчанию отображаются как текст: стрелки ↗↘↙↖↕, ▶, ‼, ⁉, ✔, ✖, ☑, ☺, ✉, ✏ и др. Набранные или
вставленные из документа (списки с «✔», стрелки) они молча становятся Twemoji-картинками, а в
проекцию текста попадает `item.char` с добавленным FE0F. Это расходится с D-17 («редкие символы
остаются текстом») и меняет содержимое вставки.
**Исправление:** для символов из BMP, которые по умолчанию отображаются как текст, конвертировать
только при явном U+FE0F в исходном тексте (или вести белый список символов, которые по умолчанию
отображаются как эмодзи).

### WR-09: «@все» в UI доступно только Автору, хотя сервер и комментарий разрешают и администратору

**Файл:** `packages/chat/src/editor/Editor.svelte:303`, `packages/chat/src/editor/extensions/mentionSuggest.ts:13`
**Проблема:** `canAll = list.some((m) => m.userId === me && m.role === 'creator')`. Сервер
(`im_service.rs`, `caller_is_admin`) разрешает «@все» и администратору, интерфейс опций
(`canMentionAll`) это тоже описывает, но администратор-участник пункта «@все» не увидит.
**Исправление:** учитывать роль из хоста: `canAll = isCreator || getChatHost().role?.() === 'admin'`
(или флаг `canMentionAll` в ответе `im_members`).

## Info

### IN-01: Валидация `im_emoji_use` слабее, чем у узла emoji, а вытеснение противоречит смыслу «часто используемых»

**Файл:** `crates/trackly-app/src/services/im_service.rs:1054-1086`, `crates/trackly-infra/src/repos/im_ops.rs:761-798`
**Проблема:** нет проверки `is_hidden_text_char` и ZWJ вне пары пиктограмм (`contains_spoofing`), в
отличие от `validate_doc`. Вытеснение идёт по `last_used_at_utc`, а список сортируется по `uses`:
эмодзи, использованное 100 раз, вытесняется 24 разными эмодзи, использованными по одному разу.
**Исправление:** использовать `contains_spoofing`; вытеснять по `uses ASC, last_used_at_utc ASC`.

### IN-02: Дубль списка MIME с миниатюрой

**Файл:** `crates/trackly-app/src/services/im_service.rs:102-107`
**Проблема:** `attachment_has_thumb` повторяет `PHOTO_MIMES` из `attachment_service.rs:43`. Списки
разойдутся при добавлении формата.
**Исправление:** вынести константу в `trackly_core::domain::attachments` и использовать в обоих местах.

### IN-03: Лишний `{#key conversationId}` и нереактивный `initialDoc` в Composer

**Файл:** `packages/chat/src/components/Composer.svelte:81-84, 214-228`
**Проблема:** Composer уже пересоздаётся по `{#key conversation.id}` в ChatShell. Внутренний `key`
вводит в заблуждение: если родитель перестанет пересоздавать Composer, Editor пересоздастся со
старым `initialDoc`, без `loadForConversation` для новой беседы.
**Исправление:** убрать внутренний `{#key}` или сделать `initialDoc`/`lastEmitted` производными от
`conversationId`.

### IN-04: `replyToId` не сохраняется в локальной записи неотправленного сообщения

**Файл:** `packages/chat/src/stores/pending.svelte.ts:60-65`
**Проблема:** после перезагрузки сверка возвращает текст в черновик без признака ответа.
**Исправление:** добавить `replyToId` в `StoredRecord` и восстанавливать выбор ответа.

### IN-05: Счётчик длины считает по неочищенному JSON редактора

**Файл:** `packages/chat/src/components/Composer.svelte:116`
**Проблема:** `liveLen` вычисляется по `editor.getJSON()` до `cleanText`/`stripSpoofing`, поэтому
может слегка расходиться с серверной проекцией.
**Исправление:** считать по `toWireDoc(json).plainText`, когда он `ok`.

### IN-06: Загрузка в черновик разрешена там, где отправка запрещена; в архиве свои файлы нельзя убрать

**Файл:** `crates/trackly-app/src/services/attachment_service.rs:197-225`
**Проблема:** для `ImDraft` проверяются только `left_at_utc` и `archived_at_utc`, а `can_post_in`
(неактивный собеседник диалога) не проверяется, поэтому файлы загружаются в беседу, где отправка
невозможна. В архивной беседе запрещено и `DeleteOwn`, и файлы черновика остаются навсегда.
**Исправление:** для `Attach` использовать `can_post_in`. `DeleteOwn` своего файла разрешать и в
архиве (или чистить черновики при архивации, как `discard_user_drafts_files_on` при выходе).

---

_Проверено: 2026-12-12T07:39:59Z_
_Ревьюер: Claude (gsd-code-reviewer)_
_Глубина: standard_
