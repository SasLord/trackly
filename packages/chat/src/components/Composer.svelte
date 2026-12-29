<script lang="ts">
  import { MEDIA_ACCEPT } from '@trackly/attachments/media';
  import { onMount, tick, untrack } from 'svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import { plainProjection } from '../doc/plainProjection';
  import { getChatHost } from '../host';
  import { getStorage } from '../storage';
  import AttachmentChips from '../editor/AttachmentChips.svelte';
  import { shouldAcceptPastedFiles } from '../policies/fileTransfer';
  import DropOverlay, { filesFromClipboard } from '../editor/DropOverlay.svelte';
  import Editor, { type EditorApi, type EditorState } from '../editor/Editor.svelte';
  import EmojiPicker from '../editor/EmojiPicker.svelte';
  import {
    canSendDoc,
    composerHint,
    hintAccent,
    counterText,
    COMPOSER_MAX_CHARS,
    limitText,
  } from '../policies/composerKeys';
  import { bodyToDoc, editorJsonToBody, liveLength, plainLength } from '../policies/draftDoc';
  import { chatDrafts, setDoc } from '../stores/drafts.svelte';
  import {
    addFiles,
    chatDraftFiles,
    clearAfterSend as clearFiles,
    loadForConversation,
    readyIds,
    refreshDraftFiles,
    startChatDraftFiles,
  } from '../stores/draftFiles.svelte';
  import { chatPending, clearSendError, send, SEND_PREPARE_ERROR } from '../stores/pending.svelte';
  import { chatReply } from '../stores/reply.svelte';
  import { typingEntries } from '../stores/typing.svelte';
  import { stickerOpen, typingInput, typingStop } from '../stores/typingSender';
  import { typingLine } from '../policies/typingLine';
  import type { PeopleSource } from '../policies/mentionList';
  import { EDIT_EMPTY_HINT, lastEditable, saveBlockReason, canSave } from '../policies/editPolicy';
  import {
    addEditFiles,
    cancelEdit,
    canRetryEdit,
    chatEdit,
    hasRemovedSourceFile,
    isEditing,
    removeEditFile,
    retryEditFile,
    saveEdit,
    setEditBody,
    startEdit,
  } from '../stores/edit.svelte';
  import { chatMessages } from '../stores/messages.svelte';
  import EditBar from './EditBar.svelte';
  import ReplyBar from './ReplyBar.svelte';
  import TypingLine from './TypingLine.svelte';

  // Поле ввода беседы: редактор TipTap (UI-SPEC §9.1, §15; CHT-09, CHT-10, RTE-01, RTE-04, RTE-05,
  // RTE-07, RTE-08). Тело черновика — документ (drafts.setDoc), отправка — send(id): очистка поля
  // СИНХРОННО внутри beginSend, при отказе зеркала схемы поле не очищается. Записей в сторы из
  // $effect нет: правка уходит из обработчиков редактора.
  let {
    conversationId,
    disabled = false,
    roomTitle = null,
    typingNames = false,
    mentions = false,
    peopleSource = null,
    placeholder: placeholderText = null,
    removedFileHint = null,
  }: {
    conversationId: number;
    disabled?: boolean;
    /** Название комнаты для плейсхолдера; null — диалог. */
    roomTitle?: string | null;
    /** Строка набора с именами: typingWithNames(kind) (D-22); false - личная беседа. */
    typingNames?: boolean;
    /** Упоминания вне комнаты: кнопка и список «@». */
    mentions?: boolean;
    /** Люди для «@» вместо участников комнаты; читается один раз при монтировании. */
    peopleSource?: PeopleSource | null;
    /** Подсказка пустого поля; null - обычная для диалога или комнаты. */
    placeholder?: string | null;
    /** Подсказка под файлами правки, когда убран файл самого сообщения (DSN-11); null - её нет. */
    removedFileHint?: string | null;
  } = $props();

  const MAX_HEIGHT_RATIO = 0.4;
  const ACCEPT = `.jpg,.jpeg,.png,.webp,.gif,.heic,.heif,${MEDIA_ACCEPT},.pdf,.doc,.docx,.xls,.xlsx,.odt,.ods,.txt,.csv,.log,.zip,.7z`;
  const isMac = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform);

  const value = $derived(
    chatDrafts.conversationId === conversationId ? chatDrafts.editorValue : '',
  );
  const chips = $derived(chatDraftFiles.byConversation[conversationId] ?? []);
  const readyCount = $derived(chips.filter((c) => c.state === 'ready').length);
  const uploading = $derived(chips.some((c) => c.state === 'uploading'));
  // Фаза 50 (MOP-01): режим правки сообщения в том же редакторе; чипы правки отдельно от черновика.
  const editing = $derived(isEditing(conversationId));
  const editChips = $derived(editing ? chatEdit.files : []);
  const editReady = $derived(editChips.filter((c) => c.state === 'ready').length);
  const editUploading = $derived(editChips.some((c) => c.state === 'uploading'));
  const editSource = $derived(
    editing
      ? {
          chips: chatEdit.files,
          onRemove: removeEditFile,
          onRetry: retryEditFile,
          canRetry: canRetryEdit,
        }
      : null,
  );
  const removedHint = $derived(editing && hasRemovedSourceFile() ? removedFileHint : null);
  /** Подсказка пустой правки (UI-SPEC §9.8): показывается при попытке сохранить. */
  let emptyHint = $state(false);
  const placeholder = $derived(
    placeholderText ??
      (roomTitle !== null && roomTitle !== ''
        ? `Написать в «${roomTitle}»…`
        : 'Написать сообщение…'),
  );

  let api: EditorApi | null = $state.raw(null);
  let edState: EditorState = $state({
    empty: true,
    inList: false,
    inCodeBlock: false,
    inTable: false,
    suggestOpen: false,
    insertedIds: [],
  });
  /** Длина проекции по живому документу: тело в сторе отстаёт, когда зеркало схемы отказало. */
  let liveLen: number | null = $state(null);
  /**
   * Зеркало схемы отвергло живой документ (CR-02): тело в сторе — прежняя версия, отправлять
   * нельзя, иначе уйдёт не то, что на экране, а поле очистится.
   */
  let liveInvalid = $state(false);
  /** Редактор отклонил ввод/вставку по лимиту документа (WR-06); снимается следующей правкой. */
  let limitNote: string | null = $state(null);
  let emojiOpen = $state(false);
  // Для cleanup: при закрытии беседы проп уже может указывать не на неё.
  const ownConversation = untrack(() => conversationId);
  let maxH = $state(240);
  let composerEl: HTMLDivElement | undefined = $state();
  let fileInput: HTMLInputElement | undefined = $state();
  let dropTarget: HTMLElement | null = $state(null);

  // Что редактор в последний раз отдал в стор: отличие значит, что стор поменяли снаружи
  // (возврат неотправленного, очистка отправкой) и редактор надо подтянуть.
  let lastEmitted = untrack(() =>
    chatDrafts.conversationId === conversationId ? chatDrafts.editorValue : '',
  );
  const initialDoc = bodyToDoc(lastEmitted);

  const AA_KEY = 'trackly:chat:aa-panel';
  let aaOpen = $state(getStorage().get(AA_KEY) === '1');

  // В правке до первого нажатия liveLen = null: длина берётся из тела правки (документ или простой
  // текст старого сообщения), а не из черновика беседы, иначе «Слишком длинное» и счётчик
  // относятся к другому тексту (C-WR-02).
  const length = $derived(
    liveLen ?? (editing ? plainLength(chatEdit.body) : [...plainProjection(value)].length),
  );
  const sendable = $derived(
    editing
      ? !disabled &&
          !editUploading &&
          !chatEdit.saving &&
          canSave(chatEdit.body, editReady, liveLen ?? undefined, liveInvalid)
      : !disabled && !uploading && canSendDoc(value, readyCount, liveLen ?? undefined, liveInvalid),
  );
  // Кнопка правки нажимаема и при пустом тексте: клик показывает подсказку, а не молчит.
  const saveClickable = $derived(editing && !disabled && !editUploading && !chatEdit.saving);
  const over = $derived(length > COMPOSER_MAX_CHARS);
  const counter = $derived(counterText(length));
  // G-2: режим Enter определяет панель «Aa» и при правке; подсказка акцентная только в этом режиме.
  const hint = $derived(
    composerHint(
      { suggestOpen: edState.suggestOpen, toolbarOpen: aaOpen, inTable: edState.inTable, editing },
      isMac,
    ),
  );
  const accent = $derived(hintAccent({ suggestOpen: edState.suggestOpen, toolbarOpen: aaOpen }));
  const showAt = $derived(roomTitle !== null || mentions);
  const typing = $derived(typingLine(typingEntries(conversationId), typingNames));

  async function doSave(): Promise<void> {
    if (!saveClickable) return;
    const reason = saveBlockReason(chatEdit.body, editReady, liveLen ?? undefined, liveInvalid);
    if (reason === 'empty') {
      emptyHint = true;
      return;
    }
    if (reason !== null) return;
    if (!(await saveEdit())) return;
    typingStop(ownConversation);
    api?.focus();
  }

  function submit(): void {
    if (editing) {
      void doSave();
      return;
    }
    if (!sendable) return;
    const ids = readyIds(conversationId);
    const id = send(conversationId, {
      attachmentIds: ids,
      // Снимаются только ушедшие файлы; добавленные после нажатия остаются (WR-04).
      onSent: () => clearFiles(conversationId, ids),
      // Сообщение забрала другая вкладка: чипы сверяются с сервером (WR-04).
      onUnknown: () => void refreshDraftFiles(conversationId),
    });
    if (id === null) return;
    typingStop(conversationId);
    lastEmitted = '';
    liveLen = null;
    liveInvalid = false;
    api?.clear();
    api?.focus();
  }

  function onDoc(json: unknown): void {
    liveLen = liveLength(json);
    limitNote = null;
    emptyHint = false;
    const r = editorJsonToBody(json);
    // Слишком длинное показывает свой текст (over); прочие отказы — нейтральный.
    liveInvalid = !r.ok;
    if (!r.ok) return;
    // G-1 (UAT 50): на переходе в правку и из неё редактор ещё держит документ прежнего режима,
    // а TipTap успевает прислать onUpdate. Такое обновление затирало тело правки пустым полем
    // (вход) и записывало текст правки в черновик беседы (выход). Пока эффект ниже не загрузил
    // документ нового режима, обновления игнорируются.
    if (editing !== wasEditing) return;
    typingInput(conversationId, liveLen > 0);
    if (editing) {
      // Правка не трогает черновик нового сообщения (T-50-29).
      setEditBody(r.body);
      return;
    }
    lastEmitted = r.body;
    clearSendError();
    setDoc(conversationId, r.body);
  }

  // Стор поменяли снаружи: подтянуть редактор (только DOM редактора, в сторы не пишет).
  $effect(() => {
    const v = value;
    const a = api;
    if (editing || !a || v === lastEmitted) return;
    lastEmitted = v;
    liveLen = null;
    liveInvalid = false;
    a.setContent(bodyToDoc(v));
  });

  // Выбран новый ответ: фокус уходит в редактор (RTE-06). Только DOM, в сторы не пишет.
  let lastReplyId: number | null = null;
  $effect(() => {
    const id = chatReply.byConversation[conversationId]?.id ?? null;
    const a = api;
    untrack(() => {
      // После tick: меню ответа к этому моменту уже закрыто и вернуло фокус на сообщение.
      if (id !== null && id !== lastReplyId) void tick().then(() => a?.focus());
      lastReplyId = id;
    });
  });

  // Вход в правку и выход из неё: редактор получает тело сообщения, на выходе — черновик беседы.
  // История отмены начинается заново: Ctrl+Z не переносит документ другого режима (C-WR-03).
  // Только DOM редактора, в сторы не пишет.
  let wasEditing = false;
  $effect(() => {
    const e = editing;
    const a = api;
    if (!a) return;
    untrack(() => {
      if (e === wasEditing) return;
      wasEditing = e;
      liveLen = null;
      liveInvalid = false;
      limitNote = null;
      emptyHint = false;
      if (e) {
        a.resetContent(bodyToDoc(chatEdit.body));
      } else {
        lastEmitted = value;
        a.resetContent(bodyToDoc(value));
      }
      void tick().then(() => a.focus());
    });
  });

  function onEditAction(a: 'editLast' | 'cancelEdit'): boolean {
    if (a === 'cancelEdit') {
      cancelEdit();
      typingStop(conversationId);
      return true;
    }
    if (disabled || chatMessages.conversationId !== conversationId) return false;
    const m = lastEditable(chatMessages.items);
    return m !== null && startEdit(m);
  }

  function takeFiles(files: globalThis.File[]): void {
    if (editing) void addEditFiles(files);
    else void addFiles(conversationId, files);
  }

  function toggleAa(): void {
    aaOpen = !aaOpen;
    getStorage().set(AA_KEY, aaOpen ? '1' : '0');
  }

  function pickFiles(e: Event): void {
    const input = e.currentTarget as HTMLInputElement;
    const files = Array.from(input.files ?? []);
    input.value = '';
    if (files.length > 0) takeFiles(files);
  }

  function onPaste(e: globalThis.ClipboardEvent): void {
    const files = filesFromClipboard(e);
    if (
      !shouldAcceptPastedFiles({
        fileCount: files.length,
        html: e.clipboardData?.getData('text/html') ?? '',
      })
    )
      return;
    e.preventDefault();
    takeFiles(files);
  }

  // Открытая панель эмодзи поля ввода - сигнал «выбирает стикер» (D-15).
  function setEmojiOpen(v: boolean): void {
    emojiOpen = v;
    stickerOpen(ownConversation, 'composer', v);
  }

  function pickEmoji(char: string): void {
    setEmojiOpen(false);
    api?.insertEmoji(char);
  }

  function outside(e: MouseEvent): void {
    if (!emojiOpen) return;
    const t = e.target as globalThis.Element | null;
    if (t?.closest('[data-emoji-pop], [data-emoji-btn]')) return;
    setEmojiOpen(false);
  }

  onMount(() => {
    void getChatHost();
    void loadForConversation(conversationId);
    const stop = startChatDraftFiles();
    const area = composerEl?.closest('[data-chat-area]');
    dropTarget = area instanceof HTMLElement ? area : (composerEl ?? null);
    const measure = (): void => {
      const h = area instanceof HTMLElement ? area.clientHeight : window.innerHeight;
      maxH = Math.max(Math.round(h * MAX_HEIGHT_RATIO), 44);
    };
    measure();
    window.addEventListener('resize', measure);
    return () => {
      window.removeEventListener('resize', measure);
      // Беседа закрывается: незавершённая правка отменяется, загруженные для неё файлы удаляются.
      if (isEditing(ownConversation)) cancelEdit();
      // Уход из беседы гасит набор и открытую панель (D-16).
      typingStop(ownConversation);
      stop();
    };
  });
</script>

<svelte:window onmousedown={outside} />

<div class="composer" bind:this={composerEl}>
  <DropOverlay
    target={dropTarget}
    {conversationId}
    onFiles={editing ? (f) => void addEditFiles(f) : null}
  />
  <div class="box" class:off={disabled}>
    {#if editing}
      <EditBar
        {conversationId}
        onclear={() => {
          typingStop(conversationId);
          api?.focus();
        }}
      />
    {:else}
      <ReplyBar {conversationId} onclear={() => api?.focus()} />
    {/if}
    <AttachmentChips
      {conversationId}
      source={editSource}
      insertedIds={edState.insertedIds}
      onInsertImage={(id) => api?.insertImage(id)}
    />
    {#if removedHint}
      <p class="removed" role="status">{removedHint}</p>
    {/if}
    <div class="field" style:max-height="{maxH}px" onpastecapture={onPaste} role="presentation">
      <!-- Беседа не меняется у живого Composer: ChatShell пересоздаёт его по ключу беседы
           (IN-03), поэтому initialDoc и lastEmitted читаются один раз. -->
      <Editor
        {conversationId}
        isRoom={roomTitle !== null}
        {mentions}
        {peopleSource}
        {placeholder}
        {disabled}
        {initialDoc}
        {onDoc}
        onLimit={(reason) => (limitNote = limitText(reason))}
        onRefuse={(text) => (limitNote = text)}
        onState={(s) => (edState = s)}
        onReady={(a) => (api = a)}
        onSubmit={submit}
        {editing}
        {onEditAction}
        toolbarOpen={aaOpen}
        {isMac}
      />
    </div>
    <div class="bar">
      <button
        type="button"
        class="tool aa"
        class:on={aaOpen}
        aria-pressed={aaOpen}
        title="Форматирование"
        aria-label="Форматирование"
        {disabled}
        onclick={toggleAa}>Aa</button
      >
      <button
        type="button"
        class="tool"
        title="Прикрепить файл"
        aria-label="Прикрепить файл"
        {disabled}
        onclick={() => fileInput?.click()}><Icon name="paperclip" size={18} /></button
      >
      <input
        bind:this={fileInput}
        class="hidden"
        type="file"
        multiple
        accept={ACCEPT}
        tabindex="-1"
        onchange={pickFiles}
      />
      <button
        type="button"
        class="tool"
        data-emoji-btn
        title="Эмодзи"
        aria-label="Эмодзи"
        aria-expanded={emojiOpen}
        {disabled}
        onclick={() => setEmojiOpen(!emojiOpen)}><Icon name="smile" size={18} /></button
      >
      {#if showAt}
        <button
          type="button"
          class="tool"
          title="Упомянуть"
          aria-label="Упомянуть"
          {disabled}
          onclick={() => api?.openMention()}><Icon name="at" size={18} /></button
        >
      {/if}
      <span class="grow"></span>
      {#if editing}
        <button
          type="button"
          class="send save"
          class:ready={saveClickable && !over}
          aria-label="Сохранить изменения"
          title="Сохранить изменения"
          disabled={!saveClickable || over}
          onclick={submit}
        >
          <Icon name="check" size={16} />
        </button>
      {:else}
        <button
          type="button"
          class="send"
          class:ready={sendable}
          aria-label="Отправить"
          title="Отправить"
          disabled={!sendable}
          onclick={submit}
        >
          <Icon name="send" size={16} />
        </button>
      {/if}
    </div>
  </div>
  {#if emojiOpen}
    <div class="pop" data-emoji-pop>
      <EmojiPicker
        onPick={pickEmoji}
        onClose={() => {
          setEmojiOpen(false);
          api?.focus();
        }}
      />
    </div>
  {/if}
  <div class="foot">
    <!-- Всегда в DOM, когда никто не печатает - пустой: правая группа не прыгает (D-20). -->
    <div class="typing">
      {#if typing}<TypingLine line={typing} />{/if}
    </div>
    <div class="right">
      {#if emptyHint}
        <span class="count over" role="status">{EDIT_EMPTY_HINT}</span>
      {:else if over}
        <span class="count over" role="status">Слишком длинное сообщение</span>
      {:else if limitNote}
        <span class="count over" role="status">{limitNote}</span>
      {:else if liveInvalid}
        <span class="count over" role="alert">{SEND_PREPARE_ERROR}</span>
      {:else if chatPending.sendError}
        <span class="count over" role="alert">{chatPending.sendError}</span>
      {/if}
      {#if counter}
        <span class="count" class:over role="status">{counter}</span>
      {/if}
      <span class="hint" class:accent>{hint}</span>
    </div>
  </div>
</div>

<style>
  .composer {
    position: relative;
    flex: none;
    /* Верхний отступ — место кольцу фокуса: область ленты с overflow его срезает. */
    padding: var(--lk-space-1) var(--lk-space-4) var(--lk-space-3);
  }

  .box {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-2);
    min-height: 44px;
    padding: 8px 12px;
    box-sizing: border-box;
    border: 1px solid var(--lk-border-strong);
    border-radius: var(--lk-radius-lg);
    background: var(--lk-bg);
  }

  .box:focus-within {
    border-color: var(--lk-accent);
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .box.off {
    background: var(--lk-sunken);
  }

  .removed {
    margin: 0;
    padding: 0 var(--lk-space-3);
    color: var(--lk-text-2);
    font-size: 12px;
    line-height: 16px;
    font-weight: 400;
  }

  .field {
    display: flex;
    flex-direction: column;
    min-height: 32px;
    min-width: 0;
  }

  .bar {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .grow {
    flex: 1;
  }

  .hidden {
    display: none;
  }

  .tool {
    flex: none;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-text-2);
    font: inherit;
    cursor: pointer;
  }

  .tool.aa {
    font-weight: 600;
  }

  .tool:hover:not(:disabled),
  .tool.on {
    background: var(--lk-sunken);
    color: var(--lk-text);
  }

  .tool:disabled {
    color: var(--lk-text-3);
    cursor: default;
  }

  .tool:focus-visible,
  .send:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .send {
    flex: none;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-text-3);
    cursor: default;
  }

  .send.ready {
    background: var(--lk-accent);
    color: var(--lk-on-accent);
    cursor: pointer;
  }

  .send.ready:hover {
    background: var(--lk-accent-hover);
  }

  .pop {
    position: absolute;
    left: var(--lk-space-4);
    bottom: calc(100% - var(--lk-space-1));
    z-index: 40;
  }

  .foot {
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    min-height: 16px;
    margin-top: var(--lk-space-1);
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-text-3);
  }

  .typing {
    flex: 1 1 auto;
    min-width: 0;
  }

  .right {
    flex: none;
    display: flex;
    gap: var(--lk-space-2);
    white-space: nowrap;
  }

  .hint.accent {
    color: var(--lk-accent-text);
  }

  .count.over {
    color: var(--lk-danger-text);
    font-weight: 600;
  }
</style>
