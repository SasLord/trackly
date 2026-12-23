<script lang="ts">
  // Открытая чужая лента (фаза 52, план 16; ADM-03, ADM-04, D-01, D-04, D-12, D-14, UI-SPEC §5.4).
  // Сверху полоса Trackly (назад, путь, «Обновить»), ниже остров ДС Link: шапка беседы, лента,
  // полоса «Только просмотр». Остров собран из готовых компонентов чата в режиме foreign, но НЕ из
  // общей оболочки чата и не из её ленты: у чужой ленты свой стор (foreignFeedStore), она не
  // читает общие сторы, не двигает прочтение и не трогает черновики и счётчики.
  // «История правок» и скачивание вложений с записью в журнал (план 52-39, D-06). Живого
  // обновления нет по решению: вместо него «Обновить», записи в журнал не создаёт.
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { themeStore } from '@trackly/kit/stores/theme.svelte';
  import { isInvestigationOff } from '@trackly/transport/errors';
  import { apiCall } from '@trackly/transport/client';
  import { setDownloadGuard } from '@trackly/attachments/host';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkConfirm from '@trackly/link-design/LkConfirm.svelte';
  import LkRoot from '@trackly/link-design/LkRoot.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import { DEFAULT_PREFS, normalizePrefs, type LinkPrefs } from '@trackly/link-design/prefs';
  import ConversationHeader from '@trackly/chat/components/ConversationHeader.svelte';
  import DayDivider from '@trackly/chat/components/DayDivider.svelte';
  import JumpButtons from '@trackly/chat/components/JumpButtons.svelte';
  import MembersPanel from '@trackly/chat/components/MembersPanel.svelte';
  import MessageGroup from '@trackly/chat/components/MessageGroup.svelte';
  import MessageInfoModal from '@trackly/chat/components/MessageInfoModal.svelte';
  import PinnedBar from '@trackly/chat/components/PinnedBar.svelte';
  import ReadOnlyBar from '@trackly/chat/components/ReadOnlyBar.svelte';
  import SystemRow from '@trackly/chat/components/SystemRow.svelte';
  import { buildFeed } from '@trackly/chat/policies/feed';
  import { isNearBottom } from '@trackly/chat/policies/scroll';
  import type { ImMessage } from '@trackly/chat/types';
  import { createForeignFeed, foreignFeedUi } from '@trackly/chatmod/foreignFeedStore.svelte';
  import {
    DELETE_LABEL,
    DELETE_TEXT,
    PATH_TEXT,
    TEXT_EMPTY,
    TEXT_LOAD_FAILED,
    TEXT_OLDER_FAILED,
    TEXT_RETRY,
    TOAST_DELETE_FAILED,
    TOAST_DELETED,
    TOAST_DOWNLOAD_LOG_FAILED,
    keepPosition,
  } from '@trackly/chatmod/foreignFeedView';
  import { modApi, type ModConversationOpenResponse } from '@trackly/chatmod/modApi';
  import { registerClear } from '@trackly/chatmod/modeStore.svelte';
  import RevisionsModal from '@trackly/chatmod/RevisionsModal.svelte';

  interface Props {
    /** Результат открытия беседы (запись в журнале уже сделана карточкой «Открыть беседу»). */
    opened: ModConversationOpenResponse;
    /** «К списку бесед». Esc ленту не закрывает. */
    onBack: () => void;
  }
  const { opened, onBack }: Props = $props();

  const NEAR_TOP_PX = 120;
  const HIGHLIGHT_MS = 2000;

  const feed = createForeignFeed();
  untrack(() => feed.open(opened));
  const st = feed.state;

  // Направление острова — серверная настройка link_prefs_get; нет команды или ошибка — «А».
  let prefs = $state<LinkPrefs>(DEFAULT_PREFS);
  let alive = true;

  let listEl = $state<HTMLElement | null>(null);
  let nearBottom = $state(true);
  let membersOpen = $state(false);
  let confirming = $state<ImMessage | null>(null);
  let positioned = false;
  let paging = false;
  let hlTimer: ReturnType<typeof setTimeout> | null = null;
  let hlEl: HTMLElement | null = null;

  const conv = $derived(st.conversation);
  const nowSec = $derived(Math.floor(Date.now() / 1000));
  const items = $derived(buildFeed(st.items, { meId: 0, nowSec, kind: conv?.kind ?? 'dialog' }));
  const canShowMembers = $derived(conv !== null && conv.kind === 'room');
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
      if (!isInvestigationOff(e)) pushToast('error', TOAST_DOWNLOAD_LOG_FAILED);
      return false;
    }
  }

  async function loadPrefs(): Promise<void> {
    try {
      const res = await apiCall<unknown>('link_prefs_get', {});
      if (alive) prefs = normalizePrefs(res);
    } catch {
      // ошибка чтения: остаётся направление по умолчанию, без сообщения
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
  async function pageOlder(): Promise<void> {
    if (!listEl || paging || !st.hasOlder || st.loadingOlder) return;
    paging = true;
    const anchor = visibleAnchor();
    try {
      await feed.loadOlder();
      await tick();
      restoreAnchor(anchor);
    } finally {
      paging = false;
    }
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

  async function refresh(): Promise<void> {
    if (st.refreshing) return;
    const atBottom = nearBottom;
    const anchor = visibleAnchor();
    const ok = await feed.refresh();
    await tick();
    if (!listEl) return;
    if (atBottom) scrollToBottom();
    else restoreAnchor(anchor);
    measure();
    if (!ok && st.conversation !== null && st.items.length > 0)
      pushToast('error', TEXT_LOAD_FAILED);
  }

  function clearHighlight(): void {
    if (hlTimer !== null) clearTimeout(hlTimer);
    hlTimer = null;
    hlEl?.removeAttribute('data-hl');
    hlEl = null;
  }

  /** Переход к сообщению внутри этой же ленты (цитата, плашка закреплённого). */
  async function jump(seq: number): Promise<void> {
    for (let i = 0; i < 20; i += 1) {
      const el = listEl?.querySelector<HTMLElement>(`[data-seq="${seq}"]`) ?? null;
      if (el && listEl) {
        const top = el.getBoundingClientRect().top - listEl.getBoundingClientRect().top;
        listEl.scrollTop = Math.max(
          0,
          listEl.scrollTop + top - (listEl.clientHeight - el.offsetHeight) / 2,
        );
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

  async function confirmDelete(): Promise<void> {
    const m = confirming;
    if (!m) return;
    const r = await feed.deleteMessage(m);
    if (r === 'ok') {
      confirming = null;
      pushToast('success', TOAST_DELETED);
    } else if (r === 'already') {
      // Уже удалено: без ошибки, лента перечитывается.
      confirming = null;
      void refresh();
    } else if (r === 'error') {
      // Модалка остаётся открытой.
      pushToast('error', TOAST_DELETE_FAILED);
    } else {
      confirming = null;
    }
  }

  // Режим выключился (или 409): окна и меню закрываются, загруженные тексты стираются (D-01).
  const offModeClear = registerClear(() => {
    confirming = null;
    membersOpen = false;
    feed.closeRevisions();
  });
  const offGuard = setDownloadGuard(logDownload);

  onMount(() => {
    foreignFeedUi.open = true;
    void loadPrefs();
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
      if (positioned && nearBottom && !paging) scrollToBottom();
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
    alive = false;
    offGuard();
    offModeClear();
    clearHighlight();
    foreignFeedUi.open = false;
    feed.destroy();
  });
</script>

{#snippet headerActions()}
  <span class="badge-inv">Чужая беседа</span>
  {#if canShowMembers}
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
{/snippet}

<div class="foreign-feed">
  <div class="strip">
    <Button variant="ghost" size="sm" onclick={onBack}>
      <svg
        class="back-chevron"
        width="14"
        height="14"
        viewBox="0 0 16 16"
        fill="none"
        aria-hidden="true"
      >
        <path
          d="M10 4L6 8l4 4"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
      К списку бесед
    </Button>
    <span class="path" title={PATH_TEXT}>{PATH_TEXT}</span>
    <Button variant="ghost" size="sm" loading={st.refreshing} onclick={() => void refresh()}>
      Обновить
    </Button>
  </div>

  <div class="island">
    <LkRoot dir={prefs.direction} theme={themeStore.resolved}>
      {#if conv}
        <section class="area" data-foreign-feed aria-label="Чужая беседа">
          <ConversationHeader
            conversation={conv}
            actions={headerActions}
            onsubtitle={canShowMembers ? () => (membersOpen = true) : undefined}
          />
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
                aria-label="Сообщения беседы"
              >
                {#if showFirstSpinner}
                  <div class="state"><LkSpinner size={24} /></div>
                {:else if showFirstError}
                  <div class="state">
                    <p class="state-title">{TEXT_LOAD_FAILED}</p>
                    <LkButton variant="secondary" onclick={() => void refresh()}
                      >{TEXT_RETRY}</LkButton
                    >
                  </div>
                {:else}
                  {#if st.olderError}
                    <div class="older-fail" role="status">
                      <span>{TEXT_OLDER_FAILED}</span>
                      <button type="button" class="link" onclick={() => void pageOlder()}
                        >{TEXT_RETRY}</button
                      >
                    </div>
                  {/if}
                  {#if showEmpty}
                    <p class="empty">{TEXT_EMPTY}</p>
                  {/if}
                  {#each items as item (item.key)}
                    {#if item.type === 'day'}
                      <DayDivider tsSec={item.tsSec} {nowSec} />
                    {:else if item.type === 'system'}
                      <SystemRow message={item.message} />
                    {:else if item.type === 'group'}
                      <MessageGroup
                        group={item}
                        {conv}
                        writable={false}
                        foreign
                        {foreignHandlers}
                      />
                    {/if}
                  {/each}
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
          title="Удалить сообщение?"
          text={DELETE_TEXT}
          confirmLabel={DELETE_LABEL}
          danger
          onconfirm={confirmDelete}
          oncancel={() => (confirming = null)}
        />
      {/if}
    </LkRoot>
  </div>
</div>

<style lang="scss">
  .foreign-feed {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
  }

  .strip {
    flex: none;
    height: 40px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: var(--tr-space-sm);
    padding: 0 12px;
    background: var(--tr-surface);
    border-bottom: 1px solid var(--tr-border);
  }

  .back-chevron {
    margin-right: 4px;
    vertical-align: -2px;
  }

  .path {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 14px;
    color: var(--tr-text-secondary);
  }

  // Остров на всю оставшуюся высоту, без полей и рамки (UI-SPEC §5.4).
  .island {
    flex: 1 1 auto;
    min-height: 0;
  }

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
