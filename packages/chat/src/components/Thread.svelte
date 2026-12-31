<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import type { PeopleSource } from '../policies/mentionList';
  import { pinnedBarVisible } from '../policies/pinPolicy';
  import type { FeedPlace } from '../policies/scroll';
  import type { StateBarModel, ThreadEvent, ThreadTexts } from '../policies/threadModels';
  import { typingWithNames } from '../policies/typingLine';
  import { chatConversations } from '../stores/conversations.svelte';
  import { chatDraftFiles, dropDraftFiles } from '../stores/draftFiles.svelte';
  import { draftPreviewFor, dropDraft } from '../stores/drafts.svelte';
  import { cancelEdit, isEditing } from '../stores/edit.svelte';
  import { closeForward } from '../stores/forward.svelte';
  import { closeInfo } from '../stores/messageInfo.svelte';
  import { jumpToMessage } from '../stores/messages.svelte';
  import { clearOpenContext, openContext, setOpenContext } from '../stores/openContext.svelte';
  import { clearReply } from '../stores/reply.svelte';
  import { clearThreadEvents, jumpToEvent, setThreadEvents } from '../stores/threadEvents.svelte';
  import { THREAD_CLOSED, createThreadSession, startThreadRuntime } from '../threadSession';
  import { showChatToast } from '../toast.svelte';
  import type { ImConversation, ImDraft } from '../types';
  import ChatToastHost from './ChatToastHost.svelte';
  import Composer from './Composer.svelte';
  import Feed from './Feed.svelte';
  import ForwardModal from './ForwardModal.svelte';
  import MessageInfoModal from './MessageInfoModal.svelte';
  import PinnedBar from './PinnedBar.svelte';
  import ReadOnlyBar from './ReadOnlyBar.svelte';
  import StateBar from './StateBar.svelte';

  /** Ниже этой высоты полоса состояния и закреп занимают одну строку (UI-SPEC §3.5). */
  const COMPACT_PX = 440;
  const EVENT_JUMP_ERROR = 'Не удалось перейти к событию. Повторите.';
  const MESSAGE_GONE = 'Сообщение недоступно';
  const NO_EVENTS: ThreadEvent[] = [];

  // Ветка: беседа вне списка бесед (Фаза 56, UI-SPEC §3.5, §4, §7.2). Полосы, лента с событиями,
  // поле ввода. Данные приносит владелец; порядок открытия и закрытия - в threadSession. Сторы пакета
  // держат одну открытую беседу: если рядом живёт ChatShell, ветку монтируют после
  // takeThread('request') и отдают ленту releaseThread'ом после её размонтирования.
  let {
    conversation,
    summary,
    draft,
    events = NO_EVENTS,
    readAuditId = 0,
    onreadevents,
    stateBar,
    onrelated,
    onfile,
    onrequest,
    peopleSource,
    canForward = true,
    onopenconv,
    jumpSeq = null,
    jumpEvent = null,
    restoreAt,
    onanchor,
    externalToasts = false,
    texts,
  }: {
    /** Живая сводка; новая с тем же id обновляет ветку, с другим - открывает другую беседу. */
    conversation: ImConversation;
    /** Сводка на момент открытия: из неё курсор прочтения. */
    summary: ImConversation;
    /** Черновик с сервера; новое значение встаёт в поле, если его не трогали. */
    draft: ImDraft | null;
    events?: ThreadEvent[];
    readAuditId?: number;
    /** Обязан помнить свою ветку: последний вызов приходит уже при уходе из неё. */
    onreadevents?: (upToAuditId: number) => void | Promise<void>;
    /** Не передана - полосы нет; null - данные ещё не пришли, место занято. */
    stateBar?: StateBarModel | null;
    onrelated?: (id: number) => void;
    onfile?: (id: number) => void;
    onrequest?: (id: number) => void;
    /** Люди для «@»; не передан - упоминать нельзя. */
    peopleSource?: PeopleSource;
    canForward?: boolean;
    /** Открыть беседу чата из тоста «Сообщение переслано». */
    onopenconv?: (conversationId: number) => void;
    /** Открыть на этом сообщении (поиск). Чтобы перейти к тому же снова, сначала передать null. */
    jumpSeq?: number | null;
    /** То же для события: его ключ. */
    jumpEvent?: string | null;
    /** Открыть на прежнем месте, без подсветки; переход к сообщению и событию важнее. */
    restoreAt?: FeedPlace | null;
    /** Место в ленте сменилось: последнее значение передать в restoreAt при следующем открытии. */
    onanchor?: (place: FeedPlace) => void;
    /** Стопку тостов монтирует приложение. */
    externalToasts?: boolean;
    texts: ThreadTexts;
  } = $props();

  let root = $state<HTMLElement>();
  let height = $state(0);
  let phase = $state.raw(THREAD_CLOSED);
  /** Лента догружается к событию из полосы состояния. */
  let jumping = $state(false);
  /** Место, на котором ветку открыли. */
  let place = $state.raw<FeedPlace | null>(null);

  let alive = true;
  /** Беседа, открытая в сторах этой веткой. */
  let opened: number | null = null;
  let lastConversation: ImConversation | null = null;
  let lastDraft: ImDraft | null = null;
  let lastDraftFrom: ImConversation | null = null;
  let jumpToken = 0;

  const id = $derived(conversation.id);
  // Ответы сервера (прочтение, закреп, дельта) обновляют сводку в openContext.
  const live = $derived(
    openContext.conversation?.id === id ? openContext.conversation : conversation,
  );
  const feedReady = $derived(phase.id === id && phase.feedReady);
  const failed = $derived(phase.failed);
  const draftReady = $derived(phase.id === id && phase.draftReady);
  const compact = $derived(height > 0 && height < COMPACT_PX);
  // Закреп уходит в полосу состояния, только если она есть.
  const pinInBar = $derived(compact && stateBar !== undefined);
  const pinned = $derived(live.pinnedMessage ?? null);

  const session = createThreadSession({
    owner: 'request',
    isAlive: () => alive,
    onphase: (p) => (phase = p),
  });

  function open(): void {
    opened = conversation.id;
    lastConversation = conversation;
    lastDraft = draft;
    lastDraftFrom = conversation;
    setOpenContext(conversation);
    setThreadEvents(opened, events, readAuditId);
    place = jumpSeq === null && jumpEvent === null ? (restoreAt ?? null) : null;
    void session.select(opened, { summary, draft, onreadevents, place });
  }

  function close(): void {
    if (opened === null) return;
    opened = null;
    jumpToken += 1;
    jumping = false;
    session.close();
    clearThreadEvents();
    clearOpenContext();
    closeForward();
    closeInfo();
  }

  // Шла ли правка до закрытия. Composer, уходя, отменяет её раньше, чем сработает эффект ниже, поэтому
  // ответ запоминается заранее; этот эффект выполняется последним.
  const editingNow = $derived(isEditing(id));
  let wasEditing = false;
  $effect(() => {
    wasEditing = editingNow;
  });

  // Писать стало нельзя при открытой ветке (§7.2).
  let wasId: number | null = null;
  let wasReadOnly = false;
  $effect.pre(() => {
    const own = id;
    const readOnly = live.readOnly;
    untrack(() => {
      if (own === wasId && readOnly && !wasReadOnly) onclosed(own);
      wasId = own;
      wasReadOnly = readOnly;
    });
  });

  function onclosed(own: number): void {
    const hadDraft =
      draftPreviewFor(own) !== null || (chatDraftFiles.byConversation[own]?.length ?? 0) > 0;
    const hadEdit = wasEditing;
    if (isEditing(own)) cancelEdit();
    dropDraft(own);
    dropDraftFiles(own);
    clearReply(own);
    if (hadDraft) showChatToast('info', texts.closedDraft);
    if (hadEdit) showChatToast('info', texts.closedEdit);
    // Фокус был в поле, меню или окне, которых больше нет.
    const had = document.activeElement !== document.body;
    void tick().then(() => {
      if (!alive || !had || document.activeElement !== document.body) return;
      root?.querySelector<HTMLElement>('[role="log"]')?.focus({ preventScroll: true });
    });
  }

  // Другая беседа в том же компоненте: прежняя закрывается целиком до открытия новой.
  $effect(() => {
    void id;
    untrack(open);
    return () => untrack(close);
  });

  $effect(() => {
    const next = conversation;
    untrack(() => {
      if (opened !== next.id || next === lastConversation) return;
      lastConversation = next;
      setOpenContext(next);
    });
  });

  $effect(() => {
    const list = events;
    const upTo = readAuditId;
    untrack(() => {
      if (opened !== null) setThreadEvents(opened, list, upTo);
    });
  });

  // Каждая новая сводка несёт и черновик, даже прежний (null после null): копия, ждавшая ответа
  // сервера, уходит по нему.
  $effect(() => {
    const next = draft;
    const from = conversation;
    untrack(() => {
      if (opened !== from.id || (next === lastDraft && from === lastDraftFrom)) return;
      if (next === lastDraft && from.readOnly) return;
      lastDraft = next;
      lastDraftFrom = from;
      session.setDraft(next);
    });
  });

  $effect(() => {
    const seq = jumpSeq;
    if (seq === null || !feedReady || failed) return;
    untrack(() => void jumpToSeq(seq));
  });

  $effect(() => {
    const key = jumpEvent;
    if (key === null || !feedReady || failed) return;
    untrack(() => void jumpToState(key));
  });

  async function jumpToSeq(seq: number): Promise<void> {
    const mine = ++jumpToken;
    jumping = false;
    const ok = await jumpToMessage(id, seq);
    if (!ok && mine === jumpToken && alive) showChatToast('error', MESSAGE_GONE);
  }

  async function jumpToState(key: string): Promise<void> {
    if (!feedReady) return;
    const mine = ++jumpToken;
    jumping = true;
    const ok = await jumpToEvent(key);
    if (mine !== jumpToken || !alive) return;
    jumping = false;
    if (!ok) showChatToast('error', EVENT_JUMP_ERROR);
  }

  function jumpToPinned(): void {
    if (pinned) void jumpToMessage(id, pinned.seq);
  }

  onMount(() => {
    const stopRuntime = startThreadRuntime({
      withConversations: false,
      onresync: () => session.retryFailed(),
    });
    return () => {
      close();
      alive = false;
      stopRuntime();
    };
  });
</script>

{#snippet emptyState()}
  <p class="empty">
    <span class="empty-title">{texts.emptyTitle}</span>
    {#if texts.emptyBody && !live.readOnly}<span>{texts.emptyBody}</span>{/if}
  </p>
{/snippet}

<section class="thread" data-chat-area bind:this={root} bind:clientHeight={height}>
  {#if stateBar !== undefined}
    <StateBar
      model={stateBar}
      {compact}
      busy={jumping}
      pinned={pinned ? { text: pinned.preview } : null}
      onjump={(key) => void jumpToState(key)}
      onpinned={jumpToPinned}
      {onrelated}
    />
  {/if}
  {#if pinnedBarVisible(live) && !pinInBar}
    <PinnedBar conversation={live} />
  {/if}
  <div class="feed">
    {#if feedReady}
      {#key conversation.id}
        <Feed
          conversation={live}
          {events}
          dividerLabel={texts.divider}
          ariaLabel={texts.feedLabel}
          errorText={texts.loadError}
          loadingLabel={texts.loading}
          closedPending={texts.closedPending}
          deleteFilesNote={texts.deleteFilesNote}
          {emptyState}
          {canForward}
          restoreAt={place}
          {onanchor}
          {onfile}
          {onrequest}
          onretry={() => session.retry()}
        />
      {/key}
    {:else}
      <div class="wait"><LkSpinner size={24} label={texts.loading} /></div>
    {/if}
  </div>
  {#if live.readOnly}
    <ReadOnlyBar reason={live.readOnlyReason} />
  {:else if draftReady}
    {#key conversation.id}
      <Composer
        conversationId={conversation.id}
        typingNames={typingWithNames(live.kind)}
        mentions={peopleSource !== undefined}
        {peopleSource}
        placeholder={texts.placeholder}
        removedFileHint={texts.removedFileHint}
      />
    {/key}
  {/if}
</section>

{#if canForward}
  <ForwardModal conversations={chatConversations.list} note={texts.forwardNote} {onopenconv} />
{/if}
<MessageInfoModal conversations={[live]} />
{#if !externalToasts}
  <ChatToastHost />
{/if}

<style>
  .thread {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
    min-height: 0;
    background: var(--lk-bg);
    color: var(--lk-text);
  }

  .feed {
    flex: 1;
    min-width: 0;
    min-height: 0;
  }

  .wait {
    height: 100%;
    display: grid;
    place-items: center;
  }

  .empty {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-1);
    margin: 24px 16px;
    color: var(--lk-text-2);
    font-size: 14px;
    text-align: center;
  }

  .empty-title {
    color: var(--lk-text);
    font-weight: 600;
  }
</style>
