<script lang="ts">
  // Общее тело чужой ленты Trackly и Link (фаза 52, планы 16 и 45; ADM-03, ADM-04, D-01, D-04,
  // D-12, D-14, D-25, UI-SPEC §5.4): шапка беседы, лента, полоса «Только просмотр», окна и меню.
  // Монтируется внутри острова ДС Link клиента; полоса сверху (назад, путь, «Обновить») — тоже
  // клиента. Лента собрана из готовых компонентов чата в режиме foreign, но НЕ из общей оболочки
  // чата и не из её ленты: у чужой ленты свой стор (foreignFeedStore), она не читает общие сторы,
  // не двигает прочтение и не трогает черновики и счётчики.
  // «История правок» и скачивание вложений с записью в журнал (план 52-39, D-06). Живого
  // обновления нет по решению: вместо него refresh(), записи в журнал не создаёт.
  // Заявка (Фаза 56, D-24; UI-SPEC §10.3): шапка, полоса состояния и события приходят готовыми
  // моделями; без них вид беседы прежний. События - снимок на момент открытия: refresh() их не
  // перечитывает, такого маршрута нет.
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import { isInvestigationOff } from '@trackly/transport/errors';
  import { setDownloadGuard } from '@trackly/attachments/host';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkConfirm from '@trackly/link-design/LkConfirm.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import ConversationHeader from '@trackly/chat/components/ConversationHeader.svelte';
  import DayDivider from '@trackly/chat/components/DayDivider.svelte';
  import EventRow from '@trackly/chat/components/EventRow.svelte';
  import JumpButtons from '@trackly/chat/components/JumpButtons.svelte';
  import MembersPanel from '@trackly/chat/components/MembersPanel.svelte';
  import MessageGroup from '@trackly/chat/components/MessageGroup.svelte';
  import MessageInfoModal from '@trackly/chat/components/MessageInfoModal.svelte';
  import PinnedBar from '@trackly/chat/components/PinnedBar.svelte';
  import ReadOnlyBar from '@trackly/chat/components/ReadOnlyBar.svelte';
  import StateBar from '@trackly/chat/components/StateBar.svelte';
  import SystemRow from '@trackly/chat/components/SystemRow.svelte';
  import { buildFeed } from '@trackly/chat/policies/feed';
  import { isRoomLike } from '@trackly/chat/policies/kinds';
  import { isNearBottom } from '@trackly/chat/policies/scroll';
  import { mergeEvents } from '@trackly/chat/policies/threadEvents';
  import type { StateBarModel, ThreadEvent } from '@trackly/chat/policies/threadModels';
  import type { ImMessage } from '@trackly/chat/types';
  import { createForeignFeed, foreignFeedUi } from './foreignFeedStore.svelte';
  import {
    DELETE_LABEL,
    DELETE_TEXT,
    TEXT_EMPTY,
    TEXT_LOAD_FAILED,
    TEXT_OLDER_FAILED,
    TEXT_RETRY,
    TOAST_DELETE_FAILED,
    TOAST_DELETED,
    TOAST_DOWNLOAD_LOG_FAILED,
    TOAST_EVENT_JUMP_FAILED,
    keepPosition,
  } from './foreignFeedView';
  import { modApi, type ModConversationOpenResponse } from './modApi';
  import { registerClear } from './modeStore.svelte';
  import RevisionsModal from './RevisionsModal.svelte';
  import {
    FOREIGN_BADGE,
    OWN_INVESTIGATION_BADGE,
    MEMBERS_BUTTON,
    FEED_LABEL,
    DELETE_CONFIRM_TITLE,
    REQUEST_DELETED_BADGE,
    REQUEST_FEED_LABEL,
    TAB_INVESTIGATION,
    requestAuthorLine,
  } from './texts';

  interface Props {
    /** Результат открытия беседы (запись в журнале уже сделана). */
    opened: ModConversationOpenResponse;
    /** Тосты у каждого клиента свои. */
    onToast: (kind: 'success' | 'error', text: string) => void;
    /** «Идёт обновление» для кнопки в полосе клиента (только чтение снаружи). */
    refreshing?: boolean;
    /**
     * Нет связи с сервером (Link, UI-SPEC §13.8): пункты меню сообщения, кроме «Копировать текст»,
     * и повторы загрузки неактивны, открытое подтверждение закрывается. Trackly не передаёт.
     */
    disabled?: boolean;
    /** Шапка заявки вместо шапки беседы. */
    requestHeader?: { title: string; author: string; deleted: boolean } | null;
    /** События ленты в порядке сервера. */
    events?: ThreadEvent[];
    stateBar?: StateBarModel | null;
    /** Дополнение к подтверждению удаления, если у сообщения есть файлы. */
    deleteNote?: string | null;
    /** Слова ленты без сообщений. */
    emptyText?: string;
  }
  // refreshing читает только клиент (bind:refreshing): линтер не видит чтения снаружи.
  let {
    opened,
    onToast,
    // eslint-disable-next-line no-useless-assignment
    refreshing = $bindable(false),
    disabled = false,
    requestHeader = null,
    events = [],
    stateBar = null,
    deleteNote = null,
    emptyText = TEXT_EMPTY,
  }: Props = $props();

  const NEAR_TOP_PX = 120;
  const HIGHLIGHT_MS = 2000;
  /** Ниже этой высоты полоса состояния - одна строка, как в самой заявке (§3.5). */
  const COMPACT_PX = 440;

  const feed = createForeignFeed();
  untrack(() => feed.open(opened));
  const st = feed.state;

  let listEl = $state<HTMLElement | null>(null);
  let nearBottom = $state(true);
  let membersOpen = $state(false);
  let confirming = $state<ImMessage | null>(null);
  let positioned = false;
  /** Идущая подгрузка вверх: вторая не начинается, переход к событию ждёт эту. */
  let older: Promise<boolean> | null = null;
  let areaHeight = $state(0);
  /** Лента догружается к событию из полосы состояния. */
  let jumping = $state(false);
  let jumpToken = 0;
  let hlEvent = $state<string | null>(null);
  let hlTimer: ReturnType<typeof setTimeout> | null = null;
  let hlEl: HTMLElement | null = null;

  const conv = $derived(st.conversation);
  const nowSec = $derived(Math.floor(Date.now() / 1000));
  const items = $derived(
    mergeEvents(
      buildFeed(st.items, { meId: 0, nowSec, kind: conv?.kind ?? 'dialog' }),
      events,
      // Хвост ленты загружен всегда: страницы идут от него вверх.
      { hasOlder: st.hasOlder, hasNewer: false },
    ),
  );
  const feedLabel = $derived(
    requestHeader
      ? REQUEST_FEED_LABEL
      : opened.conversation.foreign
        ? FOREIGN_BADGE
        : OWN_INVESTIGATION_BADGE,
  );
  const deleteText = $derived(
    deleteNote && (confirming?.attachments ?? []).length > 0
      ? `${DELETE_TEXT} ${deleteNote}`
      : DELETE_TEXT,
  );
  const canShowMembers = $derived(conv !== null && isRoomLike(conv.kind));
  const showFirstSpinner = $derived(st.refreshing && st.items.length === 0);
  const showFirstError = $derived(st.loadError && st.items.length === 0 && !st.refreshing);
  const showEmpty = $derived(!st.refreshing && !st.loadError && st.items.length === 0);

  // Действия меню приходят только отсюда; нет обработчика — пункта в меню нет (запасной заслон).
  const foreignHandlers = {
    history: (m: ImMessage) => feed.openRevisions(m),
    jump: (seq: number) => void jump(seq),
    info: (m: ImMessage) => feed.openInfo(m),
    delete: (m: ImMessage) => {
      confirming = m;
    },
  };

  const infoSource = $derived({
    open: st.info.open,
    message: st.info.message,
    info: st.info.data,
    loading: st.info.loading,
    error: st.info.error,
    onClose: feed.closeInfo,
    onRetry: feed.retryInfo,
  });

  /**
   * Страж скачивания (D-06): «Скачать» в просмотре вложения сначала пишет в журнал и только потом
   * сохраняет файл. Без записи (ошибка, режим выключен) файл не сохраняется. Просмотр самой
   * записи не создаёт: он входит в открытие беседы.
   */
  async function logDownload(attachmentId: number): Promise<boolean> {
    const inRevisions = st.revisions.open ? st.revisions.message : null;
    const msg =
      inRevisions ?? st.items.find((m) => (m.attachments ?? []).some((a) => a.id === attachmentId));
    const convId = st.conversationId;
    if (!msg || convId === null) return false;
    try {
      await modApi.fileDownloadLog({
        conversationId: convId,
        messageId: msg.id,
        attachmentId,
      });
      return true;
    } catch (e) {
      // 409 (режим выключен) разбирает транспорт: лента закроется сама, тост по режиму уже показан.
      if (!isInvestigationOff(e)) onToast('error', TOAST_DOWNLOAD_LOG_FAILED);
      return false;
    }
  }

  function measure(): void {
    if (!listEl) return;
    nearBottom = isNearBottom({
      scrollHeight: listEl.scrollHeight,
      scrollTop: listEl.scrollTop,
      clientHeight: listEl.clientHeight,
    });
  }

  function scrollToBottom(): void {
    if (!listEl) return;
    listEl.scrollTop = listEl.scrollHeight;
    nearBottom = true;
  }

  /** Положение сообщения в содержимом ленты (от её начала); null — сообщения нет. */
  function offsetOf(el: HTMLElement | null): number | null {
    if (!el || !listEl) return null;
    return el.getBoundingClientRect().top - listEl.getBoundingClientRect().top + listEl.scrollTop;
  }

  /** Первое видимое сообщение: за него держится позиция при вставке сверху и при «Обновить». */
  function visibleAnchor(): { seq: string; offset: number } | null {
    if (!listEl) return null;
    const top = listEl.getBoundingClientRect().top;
    for (const el of listEl.querySelectorAll<HTMLElement>('[data-seq]')) {
      if (el.getBoundingClientRect().bottom <= top) continue;
      const offset = offsetOf(el);
      return offset === null ? null : { seq: el.dataset.seq ?? '', offset };
    }
    return null;
  }

  function restoreAnchor(anchor: { seq: string; offset: number } | null): void {
    if (!listEl || !anchor) return;
    const newOffset = offsetOf(listEl.querySelector<HTMLElement>(`[data-seq="${anchor.seq}"]`));
    if (newOffset !== null && newOffset !== anchor.offset) {
      listEl.scrollTop = keepPosition({
        prevOffset: anchor.offset,
        newOffset,
        scrollTop: listEl.scrollTop,
      });
    }
  }

  /** Подгрузка вверх с удержанием позиции (Safari якорение не умеет: overflow-anchor: none). */
  function loadOlderInPlace(): Promise<boolean> {
    older ??= (async () => {
      const anchor = visibleAnchor();
      const ok = await feed.loadOlder();
      await tick();
      restoreAnchor(anchor);
      return ok;
    })().finally(() => (older = null));
    return older;
  }

  async function pageOlder(): Promise<void> {
    if (!listEl || disabled || older !== null || !st.hasOlder || st.loadingOlder) return;
    await loadOlderInPlace();
    measure();
    fillIfShort();
  }

  /** Лента короче области: прокрутки нет, значит историю подгружаем сами. */
  function fillIfShort(): void {
    if (!listEl || st.olderError) return;
    if (listEl.scrollHeight <= listEl.clientHeight + NEAR_TOP_PX) void pageOlder();
  }

  function onscroll(): void {
    if (!listEl) return;
    measure();
    if (listEl.scrollTop < NEAR_TOP_PX) void pageOlder();
  }

  $effect(() => {
    refreshing = st.refreshing;
  });

  /** «Обновить» из полосы клиента. */
  export async function refresh(): Promise<void> {
    if (st.refreshing || disabled) return;
    const atBottom = nearBottom;
    const anchor = visibleAnchor();
    const ok = await feed.refresh();
    await tick();
    if (!listEl) return;
    if (atBottom) scrollToBottom();
    else restoreAnchor(anchor);
    measure();
    if (!ok && st.conversation !== null && st.items.length > 0) onToast('error', TEXT_LOAD_FAILED);
  }

  function clearHighlight(): void {
    if (hlTimer !== null) clearTimeout(hlTimer);
    hlTimer = null;
    hlEl?.removeAttribute('data-hl');
    hlEl = null;
    hlEvent = null;
  }

  function scrollToMiddle(el: HTMLElement): void {
    if (!listEl) return;
    const top = el.getBoundingClientRect().top - listEl.getBoundingClientRect().top;
    listEl.scrollTop = Math.max(
      0,
      listEl.scrollTop + top - (listEl.clientHeight - el.offsetHeight) / 2,
    );
  }

  /** Переход к сообщению внутри этой же ленты (цитата, плашка закреплённого). */
  async function jump(seq: number): Promise<void> {
    jumpToken += 1;
    jumping = false;
    for (let i = 0; i < 20; i += 1) {
      const el = listEl?.querySelector<HTMLElement>(`[data-seq="${seq}"]`) ?? null;
      if (el && listEl) {
        scrollToMiddle(el);
        clearHighlight();
        el.setAttribute('data-hl', '');
        hlEl = el;
        hlTimer = setTimeout(clearHighlight, HIGHLIGHT_MS);
        measure();
        return;
      }
      if (!st.hasOlder || !(await feed.loadOlder())) return;
      await tick();
    }
  }

  /** Щелчок полосы состояния (§3.3): событие в середине, подсветка 2 с, фокус на строке. */
  async function jumpToEvent(key: string): Promise<void> {
    const auditId = events.find((e) => e.key === key)?.auditId ?? null;
    const mine = ++jumpToken;
    jumping = true;
    for (;;) {
      const el =
        auditId === null
          ? null
          : (listEl?.querySelector<HTMLElement>(`[data-audit-id="${auditId}"]`) ?? null);
      if (el) {
        jumping = false;
        scrollToMiddle(el);
        clearHighlight();
        hlEvent = key;
        hlTimer = setTimeout(clearHighlight, HIGHLIGHT_MS);
        el.focus({ preventScroll: true });
        measure();
        return;
      }
      const more = auditId !== null && st.hasOlder && !disabled && (await loadOlderInPlace());
      if (mine !== jumpToken) return;
      if (!more) break;
    }
    jumping = false;
    // Режим выключился по дороге: ленты уже нет, о нём сообщает свой тост.
    if (st.conversation !== null) onToast('error', TOAST_EVENT_JUMP_FAILED);
  }

  async function confirmDelete(): Promise<void> {
    const m = confirming;
    if (!m || disabled) return;
    const r = await feed.deleteMessage(m);
    if (r === 'ok') {
      confirming = null;
      onToast('success', TOAST_DELETED);
    } else if (r === 'already') {
      // Уже удалено: без ошибки, лента перечитывается.
      confirming = null;
      void refresh();
    } else if (r === 'error') {
      // Модалка остаётся открытой.
      onToast('error', TOAST_DELETE_FAILED);
    } else {
      confirming = null;
    }
  }

  // Без связи удалить нечего: открытое подтверждение закрывается.
  $effect(() => {
    if (disabled) confirming = null;
  });

  // Режим выключился (или 409): окна и меню закрываются, загруженные тексты стираются (D-01).
  const offModeClear = registerClear(() => {
    confirming = null;
    membersOpen = false;
    feed.closeRevisions();
  });
  const offGuard = setDownloadGuard(logDownload);

  onMount(() => {
    foreignFeedUi.open = true;
    void tick().then(() => {
      scrollToBottom();
      positioned = true;
      measure();
      fillIfShort();
    });
    if (!listEl) return undefined;
    const el = listEl;
    // Высота области сменилась: у низа остаёмся у низа.
    const ro = new ResizeObserver(() => {
      if (positioned && nearBottom) scrollToBottom();
    });
    ro.observe(el);
    // Картинка догрузилась уже после автопрокрутки: у низа остаёмся у низа.
    const onMediaSettled = (e: Event): void => {
      if ((e.target as HTMLElement | null)?.tagName !== 'IMG') return;
      if (positioned && nearBottom && older === null) scrollToBottom();
    };
    el.addEventListener('load', onMediaSettled, true);
    el.addEventListener('error', onMediaSettled, true);
    return () => {
      el.removeEventListener('load', onMediaSettled, true);
      el.removeEventListener('error', onMediaSettled, true);
      ro.disconnect();
    };
  });

  onDestroy(() => {
    offGuard();
    offModeClear();
    jumpToken += 1;
    clearHighlight();
    foreignFeedUi.open = false;
    feed.destroy();
  });
</script>

{#snippet headerActions()}
  <span class="badge-inv"
    >{#if opened.conversation.foreign}{FOREIGN_BADGE}{:else}{OWN_INVESTIGATION_BADGE}{/if}</span
  >
  {#if canShowMembers}
    <button
      type="button"
      class="more"
      title={MEMBERS_BUTTON}
      aria-label={MEMBERS_BUTTON}
      aria-pressed={membersOpen}
      onclick={() => (membersOpen = !membersOpen)}
    >
      <Icon name="group" size={18} />
    </button>
  {/if}
{/snippet}

{#if conv}
  <section class="area" data-foreign-feed aria-label={feedLabel} bind:clientHeight={areaHeight}>
    {#if requestHeader}
      <header class="request-head">
        <span class="request-tile"><Icon name="request" size={18} /></span>
        <div class="request-txt">
          <h2 class="request-title" title={requestHeader.title}>{requestHeader.title}</h2>
          <div class="request-author">{requestAuthorLine(requestHeader.author)}</div>
        </div>
        <span class="badge-inv">{TAB_INVESTIGATION}</span>
        {#if requestHeader.deleted}
          <span class="badge-inv deleted">{REQUEST_DELETED_BADGE}</span>
        {/if}
      </header>
    {:else}
      <ConversationHeader
        conversation={conv}
        actions={headerActions}
        onsubtitle={canShowMembers ? () => (membersOpen = true) : undefined}
      />
    {/if}
    {#if stateBar}
      <StateBar
        model={stateBar}
        compact={areaHeight > 0 && areaHeight < COMPACT_PX}
        busy={jumping}
        onjump={(key) => void jumpToEvent(key)}
      />
    {/if}
    {#if conv.pinnedMessage}
      <PinnedBar conversation={conv} foreign onJump={(seq) => void jump(seq)} />
    {/if}
    <div class="feed">
      <div class="wrap">
        <div
          class="list"
          bind:this={listEl}
          {onscroll}
          role="log"
          tabindex="-1"
          aria-label={requestHeader ? REQUEST_FEED_LABEL : FEED_LABEL}
        >
          {#if showFirstSpinner}
            <div class="state"><LkSpinner size={24} /></div>
          {:else if showFirstError}
            <div class="state">
              <p class="state-title">{TEXT_LOAD_FAILED}</p>
              <LkButton variant="secondary" {disabled} onclick={() => void refresh()}
                >{TEXT_RETRY}</LkButton
              >
            </div>
          {:else}
            {#if st.olderError}
              <div class="older-fail" role="status">
                <span>{TEXT_OLDER_FAILED}</span>
                <button type="button" class="link" {disabled} onclick={() => void pageOlder()}
                  >{TEXT_RETRY}</button
                >
              </div>
            {/if}
            {#each items as item (item.key)}
              {#if item.type === 'day'}
                <DayDivider tsSec={item.tsSec} {nowSec} />
              {:else if item.type === 'system'}
                <SystemRow message={item.message} />
              {:else if item.type === 'event'}
                <EventRow event={item.event} highlighted={hlEvent === item.event.key} />
              {:else if item.type === 'group'}
                <MessageGroup
                  group={item}
                  {conv}
                  writable={false}
                  foreign
                  {foreignHandlers}
                  foreignDisabled={disabled}
                />
              {/if}
            {/each}
            {#if showEmpty}
              <p class="empty">{emptyText}</p>
            {/if}
          {/if}
        </div>
        <JumpButtons
          showUnread={false}
          showDown={!nearBottom}
          ondown={() => {
            scrollToBottom();
            measure();
          }}
          onunread={() => {}}
        />
      </div>
    </div>
    <ReadOnlyBar variant="inspect" />
    {#if membersOpen && canShowMembers}
      <MembersPanel
        conversation={conv}
        onclose={() => (membersOpen = false)}
        foreign
        foreignMembers={st.members}
      />
    {/if}
  </section>
  <MessageInfoModal conversations={[conv]} foreign foreignSource={infoSource} />
  <RevisionsModal
    open={st.revisions.open}
    message={st.revisions.message}
    revisions={st.revisions.list}
    loading={st.revisions.loading}
    error={st.revisions.error}
    onClose={feed.closeRevisions}
    onRetry={feed.retryRevisions}
  />
  <LkConfirm
    open={confirming !== null}
    title={DELETE_CONFIRM_TITLE}
    text={deleteText}
    confirmLabel={DELETE_LABEL}
    danger
    onconfirm={confirmDelete}
    oncancel={() => (confirming = null)}
  />
{/if}

<style lang="scss">
  .area {
    position: relative;
    height: 100%;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--lk-bg);
    color: var(--lk-text);
  }

  .feed {
    flex: 1;
    min-height: 0;
    min-width: 0;
  }

  .wrap {
    position: relative;
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .list {
    flex: 1;
    min-height: 0;
    height: 100%;
    overflow-y: auto;
    overflow-anchor: none;
    padding-bottom: 8px;
    background: var(--lk-bg);
  }

  .list:focus-visible {
    outline: none;
    box-shadow: inset 0 0 0 2px var(--lk-focus);
  }

  .badge-inv {
    margin-left: 8px;
    padding: 0 6px;
    border-radius: var(--lk-radius-sm);
    background: var(--lk-warning-soft);
    color: var(--lk-warning-text);
    font-size: 12px;
    font-weight: 600;
    line-height: 20px;
    white-space: nowrap;
  }

  .deleted {
    background: var(--lk-danger-soft);
    color: var(--lk-danger-text);
  }

  /* Размеры и шрифты - как у шапки беседы (ConversationHeader). */
  .request-head {
    flex: none;
    height: 56px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: var(--lk-space-3);
    padding: 0 var(--lk-space-4);
    border-bottom: 1px solid var(--lk-border);
  }

  .request-head .badge-inv {
    margin-left: 0;
  }

  .request-tile {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: var(--lk-radius-md);
    background: var(--lk-sunken);
    color: var(--lk-text-2);
  }

  .request-txt {
    flex: 1;
    min-width: 0;
  }

  .request-title,
  .request-author {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .request-title {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
    line-height: 20px;
    color: var(--lk-text);
  }

  .request-author {
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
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

  .state {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 24px;
    text-align: center;
  }

  .state-title {
    margin: 0;
    color: var(--lk-text);
    font-size: 14px;
    font-weight: 600;
  }

  .empty {
    margin: 24px 16px;
    color: var(--lk-text-2);
    font-size: 14px;
    text-align: center;
  }

  .older-fail {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 8px 16px;
    color: var(--lk-text-3);
    font-size: 12px;
  }

  .link {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--lk-accent-text);
    font: inherit;
    font-weight: 600;
    text-decoration: underline;
    cursor: pointer;
  }

  .link:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
    border-radius: var(--lk-radius-sm);
  }
</style>
