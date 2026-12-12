<script lang="ts">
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
  import { bodyToDoc, editorJsonToBody } from '../policies/draftDoc';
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
  import ReplyBar from './ReplyBar.svelte';

  // Поле ввода беседы: редактор TipTap (UI-SPEC §9.1, §15; CHT-09, CHT-10, RTE-01, RTE-04, RTE-05,
  // RTE-07, RTE-08). Тело черновика — документ (drafts.setDoc), отправка — send(id): очистка поля
  // СИНХРОННО внутри beginSend, при отказе зеркала схемы поле не очищается. Записей в сторы из
  // $effect нет: правка уходит из обработчиков редактора.
  let {
    conversationId,
    disabled = false,
    roomTitle = null,
  }: {
    conversationId: number;
    disabled?: boolean;
    /** Название комнаты для плейсхолдера; null — диалог. */
    roomTitle?: string | null;
  } = $props();

  const MAX_HEIGHT_RATIO = 0.4;
  const ACCEPT =
    '.jpg,.jpeg,.png,.webp,.gif,.heic,.heif,.pdf,.doc,.docx,.xls,.xlsx,.odt,.ods,.txt,.csv,.log,.zip,.7z';
  const isMac = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform);

  const value = $derived(
    chatDrafts.conversationId === conversationId ? chatDrafts.editorValue : '',
  );
  const chips = $derived(chatDraftFiles.byConversation[conversationId] ?? []);
  const readyCount = $derived(chips.filter((c) => c.state === 'ready').length);
  const uploading = $derived(chips.some((c) => c.state === 'uploading'));
  const placeholder = $derived(
    roomTitle !== null && roomTitle !== '' ? `Написать в «${roomTitle}»…` : 'Написать сообщение…',
  );

  let api: EditorApi | null = $state.raw(null);
  let edState: EditorState = $state({
    empty: true,
    inList: false,
    inCodeBlock: false,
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

  const length = $derived(liveLen ?? [...plainProjection(value)].length);
  const sendable = $derived(
    !disabled && !uploading && canSendDoc(value, readyCount, liveLen ?? undefined, liveInvalid),
  );
  const over = $derived(length > COMPOSER_MAX_CHARS);
  const counter = $derived(counterText(length));
  // G-2: режим Enter определяет панель «Aa»; подсказка акцентная только в этом режиме.
  const hint = $derived(
    composerHint({ suggestOpen: edState.suggestOpen, toolbarOpen: aaOpen }, isMac),
  );
  const accent = $derived(hintAccent({ suggestOpen: edState.suggestOpen, toolbarOpen: aaOpen }));
  const showAt = $derived(roomTitle !== null);

  function submit(): void {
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
    lastEmitted = '';
    liveLen = null;
    liveInvalid = false;
    api?.clear();
    api?.focus();
  }

  function onDoc(json: unknown): void {
    liveLen = [...plainProjection(JSON.stringify({ v: 1, doc: json }))].length;
    limitNote = null;
    const r = editorJsonToBody(json);
    // Слишком длинное показывает свой текст (over); прочие отказы — нейтральный.
    liveInvalid = !r.ok;
    if (!r.ok) return;
    lastEmitted = r.body;
    clearSendError();
    setDoc(conversationId, r.body);
  }

  // Стор поменяли снаружи: подтянуть редактор (только DOM редактора, в сторы не пишет).
  $effect(() => {
    const v = value;
    const a = api;
    if (!a || v === lastEmitted) return;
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

  function toggleAa(): void {
    aaOpen = !aaOpen;
    getStorage().set(AA_KEY, aaOpen ? '1' : '0');
  }

  function pickFiles(e: Event): void {
    const input = e.currentTarget as HTMLInputElement;
    const files = Array.from(input.files ?? []);
    input.value = '';
    if (files.length > 0) void addFiles(conversationId, files);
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
    void addFiles(conversationId, files);
  }

  function pickEmoji(char: string): void {
    emojiOpen = false;
    api?.insertEmoji(char);
  }

  function outside(e: MouseEvent): void {
    if (!emojiOpen) return;
    const t = e.target as globalThis.Element | null;
    if (t?.closest('[data-emoji-pop], [data-emoji-btn]')) return;
    emojiOpen = false;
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
      stop();
    };
  });
</script>

<svelte:window onmousedown={outside} />

<div class="composer" bind:this={composerEl}>
  <DropOverlay target={dropTarget} {conversationId} />
  <div class="box" class:off={disabled}>
    <ReplyBar {conversationId} onclear={() => api?.focus()} />
    <AttachmentChips
      {conversationId}
      insertedIds={edState.insertedIds}
      onInsertImage={(id) => api?.insertImage(id)}
    />
    <div class="field" style:max-height="{maxH}px" onpastecapture={onPaste} role="presentation">
      <!-- Беседа не меняется у живого Composer: ChatShell пересоздаёт его по ключу беседы
           (IN-03), поэтому initialDoc и lastEmitted читаются один раз. -->
      <Editor
        {conversationId}
        isRoom={showAt}
        {placeholder}
        {disabled}
        {initialDoc}
        {onDoc}
        onLimit={(reason) => (limitNote = limitText(reason))}
        onState={(s) => (edState = s)}
        onReady={(a) => (api = a)}
        onSubmit={submit}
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
        onclick={() => (emojiOpen = !emojiOpen)}><Icon name="smile" size={18} /></button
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
    </div>
  </div>
  {#if emojiOpen}
    <div class="pop" data-emoji-pop>
      <EmojiPicker
        onPick={pickEmoji}
        onClose={() => {
          emojiOpen = false;
          api?.focus();
        }}
      />
    </div>
  {/if}
  <div class="foot">
    <span class="hint" class:accent>{hint}</span>
    {#if over}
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
    justify-content: space-between;
    gap: var(--lk-space-2);
    margin-top: 4px;
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-3);
  }

  .hint.accent {
    color: var(--lk-accent-text);
  }

  .count.over {
    color: var(--lk-danger-text);
    font-weight: 600;
  }
</style>
