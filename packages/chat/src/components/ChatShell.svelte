<script lang="ts">
  import { onMount, untrack, type Snippet } from 'svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { getChatHost } from '../host';
  import { isRoomLike } from '../policies/kinds';
  import { pinnedBarVisible } from '../policies/pinPolicy';
  import type { FeedPlace } from '../policies/scroll';
  import { chatConversations, setOpenConversation } from '../stores/conversations.svelte';
  import { closeForward } from '../stores/forward.svelte';
  import { closeInfo } from '../stores/messageInfo.svelte';
  import { jumpToMessage } from '../stores/messages.svelte';
  import { earliestReactionSeq } from '../stores/reactionSeen.svelte';
  import { setReadHidden } from '../stores/readTracker.svelte';
  import { releaseThread, takeThread, threadOwner } from '../stores/threadOwner.svelte';
  import { typingEntries } from '../stores/typing.svelte';
  import { typingLine, typingWithNames } from '../policies/typingLine';
  import { createThreadSession, startThreadRuntime } from '../threadSession';
  import type { ImConversation } from '../types';
  import ChatToastHost from './ChatToastHost.svelte';
  import Composer from './Composer.svelte';
  import ConversationMenu from './ConversationMenu.svelte';
  import ConversationHeader from './ConversationHeader.svelte';
  import Feed from './Feed.svelte';
  import ForwardModal from './ForwardModal.svelte';
  import MessageInfoModal from './MessageInfoModal.svelte';
  import MembersPanel from './MembersPanel.svelte';
  import NewChatModal from './NewChatModal.svelte';
  import PinnedBar from './PinnedBar.svelte';
  import ReadOnlyBar from './ReadOnlyBar.svelte';
  import SidebarPanel from './SidebarPanel.svelte';
  import TypingLine from './TypingLine.svelte';

  // Корневой компонент чата (UI-SPEC §6, §14.1): сайдбар + шапка + лента + поле ввода.
  // Единая точка монтирования для Trackly (План 24) и Link (Фаза 51). Хост до монтирования
  // вызывает setChatHost и задаёт onUnauthorized. Порядок открытия и закрытия беседы и отсев
  // поздних ответов прежнего выбора — в threadSession. Записи в сторы — не из $effect
  // (а где без этого нельзя — через untrack).
  let {
    initialConversationId = null,
    headerActions,
    onmembers,
    externalToasts = false,
    chatHidden = false,
    suspended = false,
    onreveal,
  }: {
    initialConversationId?: number | null;
    /** Дополнительные кнопки в шапке слева от «Ещё» (кнопка «Участники», План 32). */
    headerActions?: Snippet<[ImConversation]>;
    /** Пункт меню «Участники»: открыть панель участников (План 32). */
    onmembers?: (c: ImConversation) => void;
    /** Стопку тостов (ChatToastHost) монтирует приложение — вне узла, который оно скрывает. */
    externalToasts?: boolean;
    /** Чат скрыт другим экраном приложения: открытой беседы на экране нет. */
    chatHidden?: boolean;
    /**
     * Лента нужна другому экрану (чат заявки в Link): беседа закрывается, но остаётся выбранной и
     * после снятия признака открывается на прежнем месте.
     */
    suspended?: boolean;
    /** Действие в тосте открывает беседу скрытого чата: приложению пора его показать. */
    onreveal?: () => void;
  } = $props();

  let selectedId = $state<number | null>(null);
  /** Лента готова к показу: беседа открыта, отслеживание прочтения запущено (или открытие не удалось). */
  let feedReady = $state(false);
  /** Черновик беседы открыт: поле ввода можно показывать. */
  let draftReady = $state(false);
  let composeOpen = $state(false);
  /** Растёт при закрытии диалога «Написать»: сайдбар перезапрашивает людей (общий стор chatPeople). */
  let requery = $state(0);
  /** Меню беседы «⋯»: кнопка в шапке или правый клик по строке сайдбара. */
  let menuTarget = $state<{
    conversation: ImConversation;
    anchor: HTMLElement | { x: number; y: number };
  } | null>(null);

  /** Открыта панель «Участники» (беседа — всегда выбранная). */
  let membersOpen = $state(false);
  let menuRef = $state<ConversationMenu | null>(null);

  /** Первая загрузка выбранной беседы не удалась: повтор по ресинку и по щелчку. */
  let openFailed = false;
  let alive = true;

  /** Лента отдана: сессия закрыта, сторы открытой беседы сейчас не наши, трогать их нельзя. */
  let parked = $state(false);
  /** Последнее место в ленте выбранной беседы. */
  let place: FeedPlace | null = null;
  /** Место, на котором беседу открывают после приостановки. */
  let restoreAt = $state.raw<FeedPlace | null>(null);
  /** Беседу выбрали, пока лента занята: новое в ней важнее прежнего места. */
  let asked: { toReaction: boolean } | null = null;
  /** Поколение приостановки: ожидавшее ленту возвращение не срабатывает после новой приостановки. */
  let turn = 0;

  const session = createThreadSession({
    isAlive: () => alive,
    onphase: (p) => {
      // Приостановка закрывает сессию, но не снимает выбор.
      if (!parked) selectedId = p.id;
      feedReady = p.feedReady;
      draftReady = p.draftReady;
      openFailed = p.failed;
      syncOpenId();
    },
  });

  const meId = $derived(getChatHost().userId());
  const conversation = $derived(
    selectedId === null ? null : (chatConversations.list.find((c) => c.id === selectedId) ?? null),
  );

  // Строка набора под полосой «только чтение» (UI-SPEC §3.6): null - строки нет совсем,
  // { line: null } - место занято, но никто не печатает.
  const readOnlyTyping = $derived.by(() => {
    const c = conversation;
    if (!c?.readOnly) return null;
    const reason = c.readOnlyReason;
    if (reason === 'archived' || reason === 'left' || reason === 'peer_disabled') return null;
    return { line: typingLine(typingEntries(c.id), typingWithNames(c.kind)) };
  });

  /** Окно видимо и в фокусе: только тогда открытая беседа не входит в счётчик бейджа. */
  function foreground(): boolean {
    return document.visibilityState === 'visible' && document.hasFocus();
  }

  function syncOpenId(): void {
    if (parked) {
      setOpenConversation(null);
      return;
    }
    setOpenConversation(selectedId !== null && !chatHidden && foreground() ? selectedId : null);
  }

  function closeSelected(): void {
    membersOpen = false;
    place = null;
    asked = null;
    if (parked) selectedId = null;
    else session.close();
  }

  async function select(id: number, toReaction = false): Promise<void> {
    membersOpen = false;
    // Свободная лента достаётся сразу; занята чатом заявки - ждём, как после приостановки.
    if (!parked) {
      void takeThread('shell');
      parked = threadOwner.current !== 'shell';
    }
    if (parked) {
      if (id !== selectedId) place = null;
      asked = { toReaction };
      selectedId = id;
      if (!suspended) await resume();
      return;
    }
    place = null;
    restoreAt = null;
    await session.select(id, { toReaction });
  }

  function suspend(): void {
    turn += 1;
    if (!parked) {
      parked = true;
      // Без выбора сессия не открывалась, а в сторах уже может быть чужая беседа.
      if (selectedId !== null) session.close();
      closeForward();
      closeInfo();
      syncOpenId();
    }
    releaseThread('shell');
  }

  async function resume(): Promise<void> {
    const mine = ++turn;
    if (selectedId === null) {
      parked = false;
      return;
    }
    if (!(await takeThread('shell')) || mine !== turn || !alive) return;
    parked = false;
    if (selectedId === null) return;
    const toReaction = asked?.toReaction ?? false;
    if (asked && (toReaction || (conversation?.unreadCount ?? 0) > 0)) place = null;
    asked = null;
    restoreAt = place;
    await session.select(selectedId, { place, toReaction });
  }

  function onanchor(id: number, at: FeedPlace): void {
    if (!parked && feedReady && id === selectedId) place = at;
  }

  function closeCompose(): void {
    if (!composeOpen) return;
    composeOpen = false;
    requery += 1;
  }

  /** Повторный щелчок по уже открытой беседе с непрочитанной реакцией: к самой ранней из них. */
  function jumpToOpenedReaction(id: number): boolean {
    if (id !== selectedId || !feedReady || openFailed) return false;
    const seq = earliestReactionSeq();
    if (seq === null) return false;
    void jumpToMessage(id, seq);
    return true;
  }

  function onopen(c: ImConversation): void {
    closeCompose();
    const toReaction = (c.unreadReactionCount ?? 0) > 0;
    if (toReaction && jumpToOpenedReaction(c.id)) return;
    if (c.id === selectedId && feedReady && !openFailed) return;
    void select(c.id, toReaction);
  }

  /** Результат поиска сообщений: открывает беседу и ждёт ленты; уже открытая — без перезагрузки. */
  async function onjump(id: number): Promise<void> {
    closeCompose();
    const ready = feedReady && !openFailed;
    if (id === selectedId && ready) return;
    await select(id);
  }

  function openRowMenu(c: ImConversation, e: MouseEvent): void {
    menuTarget = { conversation: c, anchor: { x: e.clientX, y: e.clientY } };
  }

  function openHeaderMenu(c: ImConversation, e: MouseEvent): void {
    menuTarget = { conversation: c, anchor: e.currentTarget as HTMLElement };
  }

  /** Панель есть только в комнате, из которой не вышли (в диалоге и у вышедшего её нет). */
  function canShowMembers(c: ImConversation | null): c is ImConversation {
    return !!c && isRoomLike(c.kind) && c.readOnlyReason !== 'left';
  }

  function openMembers(c: ImConversation): void {
    if (c.id !== selectedId) onopen(c);
    if (canShowMembers(c)) membersOpen = true;
  }

  function onLeft(id: number): void {
    if (id === selectedId) closeSelected();
  }

  /** Открыть беседу по id снаружи (щелчок по карточке уведомления Link); уже открытая — без перезагрузки. */
  export function openById(id: number): void {
    closeCompose();
    const ready = feedReady && !openFailed;
    if (id === selectedId && ready) return;
    void select(id);
  }

  function retryOpen(): void {
    membersOpen = false;
    session.retry();
  }

  // Чат скрыли или показали: окно при этом фокуса не меняет, пересинхронизация — по признаку.
  $effect(() => {
    const hidden = chatHidden;
    untrack(() => {
      setReadHidden('shell', hidden);
      syncOpenId();
    });
  });

  $effect(() => {
    const off = suspended;
    untrack(() => {
      if (off) suspend();
      else if (parked) void resume();
    });
  });

  // Открытая беседа исчезла из списка (убрана пунктом «Убрать из списка» или недоступна): закрыть.
  $effect(() => {
    if (!chatConversations.loaded || selectedId === null) return;
    if (chatConversations.list.some((c) => c.id === selectedId)) return;
    untrack(closeSelected);
  });

  onMount(() => {
    const stopRuntime = startThreadRuntime({
      withConversations: true,
      onresync: () => session.retryFailed(),
      onforeground: syncOpenId,
    });
    if (initialConversationId !== null) void select(initialConversationId);
    return () => {
      alive = false;
      turn += 1;
      if (!parked) session.close();
      releaseThread('shell');
      setReadHidden('shell', false);
      setOpenConversation(null);
      stopRuntime();
    };
  });
</script>

{#snippet headerButtons(c: ImConversation)}
  {@render headerActions?.(c)}
  {#if canShowMembers(c)}
    <button
      type="button"
      class="more"
      title="Участники"
      aria-label="Участники"
      aria-pressed={membersOpen}
      onclick={() => (membersOpen = !membersOpen)}
    >
      <Icon name="group" size={18} />
    </button>
  {/if}
  <button
    type="button"
    class="more"
    title="Ещё"
    aria-label="Ещё"
    aria-haspopup="menu"
    onclick={(e) => openHeaderMenu(c, e)}
  >
    <Icon name="more" size={18} />
  </button>
{/snippet}

<div class="shell">
  <div class="side">
    <SidebarPanel
      conversations={chatConversations.list}
      {selectedId}
      {meId}
      loaded={chatConversations.loaded}
      {onopen}
      oncompose={() => (composeOpen = true)}
      oncontextmenu={openRowMenu}
      {onjump}
      {requery}
    />
  </div>

  <section class="area" data-chat-area aria-label="Беседа">
    {#if conversation}
      <ConversationHeader
        {conversation}
        actions={headerButtons}
        onsubtitle={canShowMembers(conversation) ? () => (membersOpen = true) : undefined}
      />
      {#if pinnedBarVisible(conversation)}
        <PinnedBar {conversation} />
      {/if}
      <div class="feed">
        {#if feedReady}
          {#key conversation.id}
            <Feed
              {conversation}
              {restoreAt}
              onanchor={(at) => onanchor(conversation.id, at)}
              onretry={retryOpen}
              oncompose={() => (composeOpen = true)}
            />
          {/key}
        {:else}
          <div class="wait"><LkSpinner size={24} /></div>
        {/if}
      </div>
      {#if conversation.readOnly}
        <ReadOnlyBar reason={conversation.readOnlyReason} />
        {#if readOnlyTyping}
          <div class="foot">
            {#if readOnlyTyping.line}<TypingLine line={readOnlyTyping.line} />{/if}
          </div>
        {/if}
      {:else if draftReady}
        {#key conversation.id}
          <Composer
            conversationId={conversation.id}
            roomTitle={isRoomLike(conversation.kind) ? (conversation.title ?? '') : null}
            typingNames={typingWithNames(conversation.kind)}
          />
        {/key}
      {/if}
      {#if membersOpen && canShowMembers(conversation)}
        {#key conversation.id}
          <MembersPanel
            {conversation}
            onclose={() => (membersOpen = false)}
            onleave={(c) => void menuRef?.askLeave(c)}
            onpickerclose={() => (requery += 1)}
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
<ConversationMenu
  bind:this={menuRef}
  target={menuTarget}
  onclose={() => (menuTarget = null)}
  onmembers={(c) => {
    openMembers(c);
    onmembers?.(c);
  }}
  onleft={onLeft}
  onreturned={(c) => {
    if (!alive) return;
    if (chatHidden) onreveal?.();
    onopen(c);
  }}
/>
<!-- Состояние этих окон общее с чатом заявки: пока лента у него, окна показывает он. -->
{#if !parked}
  <ForwardModal
    conversations={chatConversations.list}
    onopenconv={(id) => {
      const c = chatConversations.list.find((x) => x.id === id);
      if (!c) return;
      if (chatHidden) onreveal?.();
      onopen(c);
    }}
  />
  <MessageInfoModal conversations={chatConversations.list} />
{/if}
{#if !externalToasts}
  <ChatToastHost />
{/if}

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
    position: relative;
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

  .foot {
    flex: none;
    min-height: 16px;
    margin-top: var(--lk-space-1);
    padding: 0 var(--lk-space-4);
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-text-3);
  }

  .more {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text-2);
    cursor: pointer;
  }

  .more:hover {
    background: var(--lk-sunken);
  }

  .more:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .wait {
    height: 100%;
    display: grid;
    place-items: center;
  }
</style>
