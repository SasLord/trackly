---
phase: 50-message-operations
scope: client
reviewed: 2026-12-16T12:00:00Z
depth: standard
diff_base: 12910e89
files_reviewed: 54
files_reviewed_list:
  - packages/chat/src/components/ChatShell.svelte
  - packages/chat/src/components/ChatToastHost.svelte
  - packages/chat/src/components/Composer.svelte
  - packages/chat/src/components/DeleteMessageModal.svelte
  - packages/chat/src/components/EditBar.svelte
  - packages/chat/src/components/ForwardModal.svelte
  - packages/chat/src/components/MessageContextMenu.svelte
  - packages/chat/src/components/MessageGroup.svelte
  - packages/chat/src/components/MessageInfoModal.svelte
  - packages/chat/src/components/MessageSearchResults.svelte
  - packages/chat/src/components/PinnedBar.svelte
  - packages/chat/src/components/ReactionChips.svelte
  - packages/chat/src/components/ReactionPopover.svelte
  - packages/chat/src/components/ReplyQuote.svelte
  - packages/chat/src/components/SidebarPanel.svelte
  - packages/chat/src/editor/AttachmentChips.svelte
  - packages/chat/src/editor/DropOverlay.svelte
  - packages/chat/src/editor/Editor.svelte
  - packages/chat/src/editor/EmojiPicker.svelte
  - packages/chat/src/policies/composerKeys.ts
  - packages/chat/src/policies/editPolicy.ts
  - packages/chat/src/policies/forwardPolicy.ts
  - packages/chat/src/policies/infoPolicy.ts
  - packages/chat/src/policies/messageMenu.ts
  - packages/chat/src/policies/pinPolicy.ts
  - packages/chat/src/policies/preview.ts
  - packages/chat/src/policies/reactionPolicy.ts
  - packages/chat/src/policies/replyPolicy.ts
  - packages/chat/src/policies/search.ts
  - packages/chat/src/stores/draftFiles.svelte.ts
  - packages/chat/src/stores/edit.svelte.ts
  - packages/chat/src/stores/editReserve.ts
  - packages/chat/src/stores/forward.svelte.ts
  - packages/chat/src/stores/messageActions.svelte.ts
  - packages/chat/src/stores/messageInfo.svelte.ts
  - packages/chat/src/stores/messageSearch.svelte.ts
  - packages/chat/src/stores/messages.svelte.ts
  - packages/chat/src/stores/pins.svelte.ts
  - packages/chat/src/stores/reactions.svelte.ts
  - packages/chat/src/toast.svelte.ts
  - packages/chat/src/types.ts
  - packages/link-design/src/LkModal.svelte
  - packages/link-design/src/icons.ts
  - ui/scripts/check-chat-edit.mjs
  - ui/scripts/check-chat-forward.mjs
  - ui/scripts/check-chat-info.mjs
  - ui/scripts/check-chat-menu.mjs
  - ui/scripts/check-chat-messages.mjs
  - ui/scripts/check-chat-pin.mjs
  - ui/scripts/check-chat-preview.mjs
  - ui/scripts/check-chat-reactions.mjs
  - ui/scripts/check-chat-render-safety.mjs
  - ui/scripts/check-chat-reply.mjs
  - ui/scripts/check-chat-search.mjs
findings:
  critical: 3
  warning: 6
  info: 7
  total: 16
status: issues_found
---

# Фаза 50 (клиентская половина): отчёт ревью кода

**Проверено:** 2026-12-16
**Глубина:** standard
**Файлов:** 54
**Статус:** issues_found

## Сводка

Проверена клиентская часть операций над сообщениями: режим правки в Composer/TipTap, модалка удаления, облачко и чипы реакций, контекстное меню, плашка закрепа, пересылка, «Информация о сообщении», поиск по сообщениям и их сторы. Также просмотрены гейты `ui/scripts/check-chat-*.mjs` на вакуумность и уникальность якорей мутаций.

XSS-синков нет: `{@html}`, `innerHTML` и похожих конструкций в `packages/chat/src` не найдено. Сниппет поиска, плашка закрепа, «Информация» и подпись пересылки выводятся текстовыми узлами. Якоря мутаций в харнессе проверяются на уникальность (`_rune-harness.mjs:77-80`, `check-chat-edit.mjs:314-315`, `check-chat-reactions.mjs:177-180`). `destroy` у `mountInIsland` держит `check-chat-shell.mjs:228`.

Главные проблемы:
1. Новые операции (реакция, правка, удаление) идут через `ingestLocal`, а он рассчитан на отправку своего сообщения. Если хвоста беседы в окне нет, он перебрасывает ленту в конец.
2. Отмена правки во время сохранения удаляет на сервере файлы, которые сервер только что привязал к сообщению.
3. Клиент позволяет переписать текст пересланной копии, а подпись «Переслано · автор: …» при этом остаётся прежней.

## Критичные

### CR-01: реакция, правка или удаление при неполном окне перебрасывают ленту в конец и могут пометить непрочитанное прочитанным

**Файл:** `packages/chat/src/stores/messages.svelte.ts:398-413` (вызовы: `stores/reactions.svelte.ts:32`, `stores/edit.svelte.ts:295`, `stores/messageActions.svelte.ts:20`)
**Проблема:** `ingestLocal` писали для ответа `im_send`. При `chatMessages.hasNewer === true` он не вливает сообщение, а вызывает `jumpToLatest()`, то есть заменяет окно последней страницей. В Фазе 50 через него пошли результаты `im_react`, `im_edit` и `im_delete`, а у них сообщение старое и лежит внутри текущего окна.

Окно без хвоста бывает в обычных сценариях:
- беседа открыта на первом непрочитанном (`aroundSeq`);
- переход из поиска (D-29);
- переход по плашке закрепа или по цитате (`jumpToMessage` → `replaceWindow(..., hasNewer)`).

**Сценарий:** в комнате 300 непрочитанных. Пользователь открывает её, ставит 👍 на первое непрочитанное сообщение и сразу оказывается в конце ленты. Реакция в просмотренном месте не видна, позиция чтения потеряна. Хвост попадает на экран, и `readObserver` двигает курсор прочтения. Если курсор равен максимуму увиденного `seq` (D-05 Фазы 48), то весь промежуток засчитывается прочитанным, хотя его не открывали. То же происходит после поиска: нашёл старое сообщение, отреагировал или поправил — и вернулся в конец.
**Исправление:** для операций над уже существующим сообщением нужна отдельная точка входа без перехода в конец:
```ts
/** Результат im_edit/im_delete/im_react: обновляет сообщение в окне, если оно там есть. */
export function ingestUpdate(message: ImMessage): void {
  if (chatMessages.conversationId !== message.conversationId || chatMessages.error) return;
  if (chatMessages.loading) { syncAfterLoad = true; return; }
  dropDeletedReply([message]);
  if (!chatMessages.items.some((m) => m.id === message.id)) return;
  chatMessages.items = mergeAccepted([message]); // без applyTrim/jumpToLatest и без gap-sync
}
```
Затем перевести `reactions`, `edit` и `messageActions` на неё и добавить кейс в `check-chat-messages`: `hasNewer=true`, `ingestUpdate` → `im_history` не вызывается, сообщение в окне обновлено.

### CR-02: отмена правки во время сохранения удаляет файлы, уже привязанные сервером к сообщению

**Файл:** `packages/chat/src/stores/edit.svelte.ts:106-128, 276-306`; вызывающие места: `components/Composer.svelte:255-258` (Esc), `:322` (размонтирование), `components/EditBar.svelte:13-16` (крестик), `stores/edit.svelte.ts:90` (`startEdit` другого сообщения)
**Проблема:** `cancelEdit()` не смотрит на `chatEdit.saving`. Он сразу вызывает `discardUploaded()`, а та для каждого id из `uploaded` делает `attachments.remove(id)`. Если `im_edit` уже ушёл на сервер, эти файлы к этому моменту привязаны к сообщению (`im_edit` забирает итоговый набор из документа). Сервер разрешает загрузившему мягко удалить свой файл и после смены родителя: `attachment_service.rs` `delete()` → `Intent::DeleteOwn`. Ответ `saveEdit` потом отбрасывается по `mine !== token`.
**Сценарий:** в правке добавлен скан, пользователь нажимает Enter и, пока запрос идёт по медленной LAN, жмёт Esc, переключает беседу или нажимает «Изменить» на другом сообщении. Правка на сервере сохраняется, а только что прикреплённый файл мягко удаляется. У всех участников в сообщении остаётся битое вложение, вернуть файл может только администратор.
**Исправление:** пока идёт сохранение, не удалять загруженные файлы. Отмену либо запретить, либо отложить разбор до ответа:
```ts
export function cancelEdit(): void {
  if (chatEdit.messageId === null) return;
  if (chatEdit.saving) {
    // Исход неизвестен: файлы могли уйти к сообщению. Решает ответ saveEdit.
    abandonAfterSave = true;
    reset();
    return;
  }
  discardUploaded();
  reset();
}
// в saveEdit: успех -> uploaded.clear() без remove; ошибка при abandonAfterSave -> discardUploaded()
```
В `check-chat-edit` нужен кейс E10: `saveEdit()` в полёте → `cancelEdit()` → `removed` пуст.

### CR-03: пересланную копию можно отредактировать, и подпись «Переслано · автор: X» остаётся над чужим текстом

**Файл:** `packages/chat/src/policies/editPolicy.ts:20-23`, `policies/messageMenu.ts:50-52`, `components/MessageGroup.svelte:212-214`
**Проблема:** `isEditable` проверяет только `isOwn && kind === 'text' && !deleted && !pending`. Пересланная копия по D-20 принадлежит переславшему, имеет `kind = 'text'` и `forwardedFrom`. Поэтому для неё доступны пункт «Изменить» и ↑ в пустом поле (`lastEditable`). Сервер тоже не запрещает: `im_ops.rs:edit_message_on` сверяет только `kind` и `author_user_id`. После правки над текстом по-прежнему стоит «Переслано · автор: <исходный автор>». Пометка «изменено» не говорит, кто менял текст, и выглядит так, будто правил исходный автор.
**Сценарий:** сотрудник пересылает в общую комнату распоряжение руководителя, затем через «Изменить» меняет сумму или срок. Участники видят «Переслано · автор: руководитель» с новым текстом. Это подделка авторства. D-20 разрешает переславшему удалять копию, но не править её.
**Исправление:** в клиенте запретить правку пересланного. На сервере в `edit_message_on` отвечать отказом при непустом `forwarded_from_*`; это нужно отразить в серверном ревью.
```ts
export interface EditableSource { id: number; kind: string; isOwn: boolean; deleted?: boolean; pending?: boolean; forwardedFrom?: unknown | null; }
export function isEditable(m: EditableSource): boolean {
  return m.isOwn && m.kind === 'text' && m.deleted !== true && m.pending !== true && m.forwardedFrom == null;
}
```
`messageMenuItems` должен показывать «Изменить» только при `isEditable`, а не при `isOwn`. В `check-chat-edit` E1 добавить случай пересланного.

## Предупреждения

### WR-01: после пересылки в одну беседу модалка при следующем открытии сохраняет прежний выбор

**Файл:** `packages/chat/src/components/ForwardModal.svelte:28-29, 43-47`; `stores/forward.svelte.ts:95-105`
**Проблема:** `selected` и `query` — локальное `$state` компонента. Сбрасывает их только локальный `close()`, а его вызывают лишь «Отмена», «Закрыть», Esc и подложка. При единственной цели и успехе `submitForward` вызывает стор `closeForward()`. Модалка закрывается через `open=false`, но `ForwardModal` всегда смонтирован в `ChatShell` и не уничтожается, поэтому `selected` остаётся. Сброс по `registerUserScopedReset` (смена пользователя) этот локальный массив тоже не трогает.
**Сценарий:** сообщение A переслано в беседу X, окно закрылось само. Пользователь открывает «Переслать» для сообщения B, и X уже отмечен, а счётчик показывает «Выбрано: 1 из 10». Одно нажатие «Переслать» отправит B не туда. После смены пользователя в `selected` остаются id бесед прежнего пользователя.
**Исправление:** держать выбор в `forwardState` (тогда его сбросит `reset()`) или сбрасывать локальное состояние при каждом открытии:
```svelte
$effect(() => { if (forwardState.open) untrack(() => { selected = []; query = ''; }); });
```

### WR-02: счётчик и признак «Слишком длинное» в режиме правки считаются по черновику беседы

**Файл:** `packages/chat/src/components/Composer.svelte:130, 141-142, 241, 424`
**Проблема:** `length = liveLen ?? plainProjection(value)`, а `value` — это черновик беседы. На входе в правку эффект ставит `liveLen = null` и вызывает `setContent(..., { emitUpdate: false })` (`Editor.svelte:430`). `onDoc` не срабатывает, и до первого нажатия клавиши `length` равен длине черновика. От него зависят `over` (кнопка «Сохранить» становится `disabled`), строка «Слишком длинное сообщение» и счётчик «N / 20 000».
**Сценарий:** в черновике вставлен лог на 21 000 знаков. Пользователь выбирает «Изменить» на своём коротком сообщении: кнопка-галочка неактивна, внизу «Слишком длинное сообщение», хотя правка в пределах лимита. Обратный случай: правится сообщение на 19 000 знаков при пустом черновике, и счётчика нет, пока пользователь что-нибудь не наберёт.
**Исправление:** в режиме правки брать длину тела правки:
```ts
const length = $derived(liveLen ?? [...plainProjection(editing ? chatEdit.body : value)].length);
```

### WR-03: Ctrl+Z в правке возвращает в поле черновик беседы, и при сохранении он заменит текст сообщения

**Файл:** `packages/chat/src/components/Composer.svelte:234-253`, `editor/Editor.svelte:430`
**Проблема:** документ при смене режима подменяется через `ed.commands.setContent(doc, { emitUpdate: false })`. В TipTap такая транзакция попадает в историю отмены, `addToHistory: false` не выставлен. Внутри режима правки отмена проходит через границу смены режима. Охрана G-1 (`editing !== wasEditing`) к этому моменту уже снята, поэтому `onDoc` записывает восстановленный черновик в `chatEdit.body`. Так же на выходе из правки отмена возвращает текст правки в черновик.
**Сценарий:** в черновике «Позже допишу», пользователь правит своё сообщение и несколько раз жмёт Ctrl+Z, чтобы убрать опечатку. В поле появляется «Позже допишу», Enter сохраняет его как новый текст сообщения у всех.
**Исправление:** подмену документа при смене режима не записывать в историю и чистить историю:
```ts
setContent: (doc) => {
  ed.chain().setMeta('addToHistory', false).setContent(doc as never, { emitUpdate: false }).run();
  // либо пересоздать состояние: ed.view.updateState(EditorState.create({ doc: ..., plugins: ed.state.plugins }))
},
```

### WR-04: при окне без хвоста дельта не вливается, и удалённое сообщение остаётся в ленте с текстом и меню

**Файл:** `packages/chat/src/stores/messages.svelte.ts:341-344`
**Проблема:** ветка `hasNewer` вызывает только `dropDeletedReply(msgs)` и выходит. Удаление, правка и реакции, пришедшие дельтой, в окно не попадают, а `syncedRev` не сдвигается. До Фазы 50 это было приемлемо, потому что дельта несла только новые сообщения. Теперь из-за этого нарушается D-06: текст удалённого сообщения остаётся на экране, у него есть меню «Ответить», «Переслать», «Копировать текст» и реакции, а сервер отвечает отказом на каждое действие.
**Сценарий:** пользователь перешёл из поиска к старому сообщению (`hasNewer=true`), автор в это время удалил его. В ленте у пользователя полный текст и рабочее меню; «Переслать» даёт ошибку без объяснения причины.
**Исправление:** в ветке `hasNewer` вливать изменения тех сообщений, которые уже есть в окне, не добавляя новые:
```ts
if (chatMessages.hasNewer) {
  const inWin = new Set(chatMessages.items.map((m) => m.id));
  const touched = msgs.filter((m) => inWin.has(m.id));
  if (touched.length > 0) chatMessages.items = mergeAccepted(touched);
  else dropDeletedReply(msgs);
  return true;
}
```

### WR-05: снимки на клиенте показывают текст удалённого сообщения после удаления

**Файл:** `packages/chat/src/stores/messageSearch.svelte.ts:13-23` (результаты поиска), `stores/messageInfo.svelte.ts:54-59` с `components/MessageInfoModal.svelte:51` («Информация»), `components/MessageGroup.svelte:53, 56, 256, 269` (меню и облачко на снимке `m`)
**Проблема:** результаты поиска и `infoState.message` — снимки на момент запроса. На `im_changed` они не обновляются, поэтому удаление не убирает текст из результатов поиска и из окна «Информация» (D-06: удалённый текст не протекает в поиск). Меню и облачко реакций строятся по снимку `menu.m` и `reactPop.m`, поэтому для только что удалённого сообщения меню остаётся полным, а подсветка «моих» реакций берётся из прежнего состояния.
**Сценарий:** участник ищет «тонер» и держит результаты открытыми. Автор удаляет сообщение, а сниппет с текстом остаётся в сайдбаре до следующего ввода. По щелчку появляется только тост «Сообщение недоступно».
**Исправление:** на кадр `im_changed` (или в `mergeAccepted` при `deleted`) убирать удалённые id из `chatMessageSearch.items` и закрывать `infoState`, если `infoState.message.id` удалён. Для меню и облачка хранить `messageId` и брать актуальный объект из `chatMessages.items`, закрывая меню, если сообщения нет или оно удалено.

### WR-06: «Показать ещё» во время дебаунса нового запроса смешивает результаты двух запросов

**Файл:** `packages/chat/src/stores/messageSearch.svelte.ts:93-119`
**Проблема:** `searchMessages` сразу меняет `query` и `token` и ставит `loading=true`, но старые `items` и `hasMore` остаются, а кнопка «Показать ещё» видна. `loadMoreMessages` не проверяет `loading` и вызывает `run(newQuery, token, lastOldId)` с тем же токеном, что и отложенный первый запрос. Если первая страница нового запроса вернётся раньше, ответ «ещё» допишет к ней страницу нового запроса, взятую курсором `beforeId` из старой выдачи. Получится разрыв или дубли `messageId`, а дубли ломают ключ `{#each ... (it.messageId)}`.
**Исправление:**
```ts
export function loadMoreMessages(): void {
  if (chatMessageSearch.loading || timer !== null) return;
  ...
}
```
В `searchMessages` при смене запроса сбрасывать `hasMore = false`.

## Информационные

### IN-01: `editActionForKey` — мёртвый дубль логики клавиш, а гейт E2 проверяет обе копии

**Файл:** `packages/chat/src/policies/editPolicy.ts:57-71`
**Проблема:** в продакшене функция не вызывается: решение принимает `composerKeyAction` (`composerKeys.ts:69-82`). Условия расходятся: в `editActionForKey` для ↑ нет проверок Shift/Ctrl/Meta/IME. Гейт держит мёртвый код, и расхождение можно принять за проверенное.
**Исправление:** удалить `editActionForKey` и `EditKeyAction`, в E2 оставить проверку `composerKeyAction`.

### IN-02: «Копировать текст» молча не работает по LAN через HTTP

**Файл:** `packages/chat/src/components/MessageGroup.svelte:117-129`
**Проблема:** `navigator.clipboard` есть только в безопасном контексте. В режиме сервера по HTTP (первый запуск до сертификата) всегда будет тост «Не удалось скопировать текст».
**Исправление:** запасной путь через выделение текста и `document.execCommand('copy')` или скрывать пункт при `!window.isSecureContext`.

### IN-03: в результатах пересылки пользователю показывается сырой код ошибки сервера

**Файл:** `packages/chat/src/components/ForwardModal.svelte:85-87`
**Проблема:** `Не удалось переслать: ${r.error}` выведет, например, `forbidden` или `read_only` по-английски (UI только на русском).
**Исправление:** таблица соответствия кодов русским формулировкам, неизвестный код показывать как «ошибка».

### IN-04: гейт безопасности рендера не проверяет пакет `link-design`

**Файл:** `ui/scripts/check-chat-render-safety.mjs:23, 107-111`
**Проблема:** R1 обходит только `packages/chat/src`. `LkModal` и `LkToast` выводят текст из чата (заголовки, тосты с действием), но `{@html}` в них гейт не поймает.
**Исправление:** добавить в обход `packages/link-design/src`.

### IN-05: R8 проверяет только отсутствие точной строки `:focus-within .react-btn`

**Файл:** `ui/scripts/check-chat-reactions.mjs:183-190`
**Проблема:** если вернуть залипание через `.msg:focus .react-btn` или `.msg:has(:focus) .react-btn`, R8 останется зелёным: проверяется только наличие строки с `:focus-visible` и отсутствие одной конкретной подстроки.
**Исправление:** разобрать селекторы правил, где `.react-btn` и `.reply-btn` получают `opacity: 1`, и требовать, чтобы каждое было `:hover` или `:focus-visible`.

### IN-06: ↑ в пустом поле при окне без хвоста правит последнее своё сообщение окна, а не беседы

**Файл:** `packages/chat/src/components/Composer.svelte:260-262`
**Проблема:** `lastEditable(chatMessages.items)` при `hasNewer=true` находит последнее своё сообщение в загруженном куске истории. D-03 требует «моё последнее сообщение в этой беседе».
**Исправление:** при `chatMessages.hasNewer` не открывать правку по ↑ (возвращать `false`).

### IN-07: облачко реакций у «☺+» не закрывается при уходе фокуса и не следует за прокруткой

**Файл:** `packages/chat/src/components/ReactionPopover.svelte:57-94`
**Проблема:** позиция считается один раз (`place` в эффекте по `el` и `full`). После прокрутки ленты облачко висит над чужим сообщением. Tab из облачка уводит фокус, а облачко остаётся открытым: обработчика `focusout` нет.
**Исправление:** закрывать облачко на `scroll` ленты и `resize`, а также на `focusout`, если `relatedTarget` вне облачка.

---

_Проверено: 2026-12-16_
_Ревьюер: Claude (gsd-code-reviewer)_
_Глубина: standard_
