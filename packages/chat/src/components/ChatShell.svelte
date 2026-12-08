<script lang="ts">
  import { onMount, untrack, type Snippet } from 'svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { getChatHost } from '../host';
  import {
    chatConversations,
    setOpenConversation,
    startChatConversations,
  } from '../stores/conversations.svelte';
  import { closeDraft, loadDrafts, openDraft, startChatDrafts } from '../stores/drafts.svelte';
  import { chatMessages, closeConversation, openConversation } from '../stores/messages.svelte';
  import { RECONCILE_WAIT_MS, awaitReconcile, reconcileAll } from '../stores/pending.svelte';
  import { startTracking, stopTracking } from '../stores/readTracker.svelte';
  import { startChatRealtime, stopChatRealtime } from '../stores/realtime.svelte';
  import type { ImConversation } from '../types';
  import ChatToastHost from './ChatToastHost.svelte';
  import Composer from './Composer.svelte';
  import ConversationHeader from './ConversationHeader.svelte';
  import Feed from './Feed.svelte';
  import NewChatModal from './NewChatModal.svelte';
  import ReadOnlyBar from './ReadOnlyBar.svelte';
  import SidebarPanel from './SidebarPanel.svelte';

  // Корневой компонент чата (UI-SPEC §6, §14.1): сайдбар + шапка + лента + поле ввода.
  // Единая точка монтирования для Trackly (План 24) и Link (Фаза 51). Хост до монтирования
  // вызывает setChatHost и задаёт onUnauthorized. Выбор беседы идёт под токеном `sel`: быстрое
  // переключение отбрасывает поздние ответы прежнего выбора. Записи в сторы — не из $effect
  // (а где без этого нельзя — через untrack).
  let {
    initialConversationId = null,
    headerActions,
    oncontextmenu,
  }: {
    initialConversationId?: number | null;
    /** Кнопки справа в шапке («Участники», «Ещё»): Планы 31 и 32. */
    headerActions?: Snippet<[ImConversation]>;
    /** Правый клик по строке беседы в сайдбаре (меню беседы, План 31). */
    oncontextmenu?: (c: ImConversation, e: MouseEvent) => void;
  } = $props();

  let selectedId = $state<number | null>(null);
  /** Лента готова к показу: беседа открыта, отслеживание прочтения запущено (или открытие не удалось). */
  let feedReady = $state(false);
  /** Черновик беседы открыт: поле ввода можно показывать. */
  let draftReady = $state(false);
  let composeOpen = $state(false);
  /** Растёт при закрытии диалога «Написать»: сайдбар перезапрашивает людей (общий стор chatPeople). */
  let requery = $state(0);

  let sel = 0;
  let alive = true;

  const meId = $derived(getChatHost().userId());
  const conversation = $derived(
    selectedId === null ? null : (chatConversations.list.find((c) => c.id === selectedId) ?? null),
  );

  /** Окно видимо и в фокусе: только тогда открытая беседа не входит в счётчик бейджа. */
  function foreground(): boolean {
    return document.visibilityState === 'visible' && document.hasFocus();
  }

  function syncOpenId(): void {
    setOpenConversation(selectedId !== null && foreground() ? selectedId : null);
  }

  function closeSelected(): void {
    sel += 1;
    selectedId = null;
    feedReady = false;
    draftReady = false;
    stopTracking();
    closeDraft();
    closeConversation();
    syncOpenId();
  }

  async function select(id: number): Promise<void> {
    const mine = ++sel;
    selectedId = id;
    feedReady = false;
    draftReady = false;
    stopTracking();
    syncOpenId();
    const ok = await openConversation(id);
    if (mine !== sel || !alive) return;
    if (ok) startTracking(id, chatMessages.readSeqAtOpen);
    feedReady = true;
    if (!ok) return;
    // Сверка прошлого сеанса может вернуть текст в черновик: открытие ждёт её, но не дольше таймаута.
    await awaitReconcile(RECONCILE_WAIT_MS);
    if (mine !== sel || !alive) return;
    await openDraft(id);
    if (mine !== sel || !alive) return;
    draftReady = true;
  }

  function closeCompose(): void {
    if (!composeOpen) return;
    composeOpen = false;
    requery += 1;
  }

  function onopen(c: ImConversation): void {
    closeCompose();
    if (c.id === selectedId && feedReady) return;
    void select(c.id);
  }

  function retryOpen(): void {
    if (selectedId !== null) void select(selectedId);
  }

  // Открытая беседа исчезла из списка (убрана пунктом «Убрать из списка» или недоступна): закрыть.
  $effect(() => {
    if (!chatConversations.loaded || selectedId === null) return;
    if (chatConversations.list.some((c) => c.id === selectedId)) return;
    untrack(closeSelected);
  });

  onMount(() => {
    // Порядок: realtime и список не ждут сверку; затем черновики; затем сверка неотправленного.
    startChatRealtime();
    const stopConvs = startChatConversations();
    const stopDrafts = startChatDrafts();
    void (async () => {
      await loadDrafts();
      if (!alive) return;
      void reconcileAll();
    })();
    if (initialConversationId !== null) void select(initialConversationId);

    const onFg = (): void => syncOpenId();
    document.addEventListener('visibilitychange', onFg);
    window.addEventListener('focus', onFg);
    window.addEventListener('blur', onFg);
    return () => {
      alive = false;
      sel += 1;
      document.removeEventListener('visibilitychange', onFg);
      window.removeEventListener('focus', onFg);
      window.removeEventListener('blur', onFg);
      stopTracking();
      closeDraft();
      closeConversation();
      setOpenConversation(null);
      stopDrafts();
      stopConvs();
      stopChatRealtime();
    };
  });
</script>

<div class="shell">
  <div class="side">
    <SidebarPanel
      conversations={chatConversations.list}
      {selectedId}
      {meId}
      loaded={chatConversations.loaded}
      {onopen}
      oncompose={() => (composeOpen = true)}
      {oncontextmenu}
      {requery}
    />
  </div>

  <section class="area" data-chat-area aria-label="Беседа">
    {#if conversation}
      <ConversationHeader {conversation} actions={headerActions} />
      <div class="feed">
        {#if feedReady}
          {#key conversation.id}
            <Feed {conversation} onretry={retryOpen} oncompose={() => (composeOpen = true)} />
          {/key}
        {:else}
          <div class="wait"><LkSpinner size={24} /></div>
        {/if}
      </div>
      {#if conversation.readOnly}
        <ReadOnlyBar reason={conversation.readOnlyReason} />
      {:else if draftReady}
        {#key conversation.id}
          <Composer
            conversationId={conversation.id}
            roomTitle={conversation.kind === 'room' ? (conversation.title ?? '') : null}
          />
        {/key}
      {/if}
    {:else}
      <Feed conversation={null} oncompose={() => (composeOpen = true)} />
    {/if}
  </section>
</div>

<NewChatModal
  open={composeOpen}
  {meId}
  conversations={chatConversations.list}
  onClose={closeCompose}
  {onopen}
/>
<ChatToastHost />

<style>
  .shell {
    display: flex;
    height: 100%;
    min-height: 0;
    min-width: 0;
    background: var(--lk-bg);
    color: var(--lk-text);
  }

  .side {
    flex: none;
    width: 320px;
    min-height: 0;
  }

  .area {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .feed {
    flex: 1;
    min-height: 0;
    min-width: 0;
  }

  .wait {
    height: 100%;
    display: grid;
    place-items: center;
  }
</style>
