<script lang="ts">
  // Вкладка «Удалённые сообщения» в Link (фаза 52, план 47; D-25, ADM-03, UI-SPEC §3, §7, §13.4).
  // Список отдаётся всегда; текст открывается только в режиме расследования и живёт лишь в
  // `expanded`: «Скрыть», выключение режима и уход с экрана убирают его целиком (T-52-47-01).
  // Стирание навсегда — по одному сообщению; фокус подтверждения на «Отмена» (T-52-47-02).
  import { onDestroy, tick } from 'svelte';
  import AttachmentViewer from '@trackly/attachments/AttachmentViewer.svelte';
  import AttachmentTypeIcon, {
    iconKindForMime,
  } from '@trackly/attachments/AttachmentTypeIcon.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkConfirm from '@trackly/link-design/LkConfirm.svelte';
  import LkInput from '@trackly/link-design/LkInput.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import { formatFileSize } from '@trackly/kit/utils/formatFileSize';
  import { showChatToast } from '@trackly/chat/toast.svelte';
  import { modApi, type DeletedRowDto } from '@trackly/chatmod/modApi';
  import { modeStore, registerClear, setEnabled } from '@trackly/chatmod/modeStore.svelte';
  import {
    NO_TEXT,
    SHOW_HINT,
    attachmentLabel,
    bodyOrNull,
    collapseAll,
    expandedState,
    footerText,
    formatDeletedRow,
    isViewable,
    nextFocusAfterPurge,
    purgeText,
    rowKey,
    toViewerItem,
    withEntry,
    withoutEntry,
    type ExpandMap,
  } from '@trackly/chatmod/deletedView';
  import {
    COL_ACTIONS,
    COL_ATTACHMENTS,
    COL_AUTHOR,
    COL_CONVERSATION,
    COL_DELETED_AT,
    DELETED_EMPTY,
    DELETED_EMPTY_BODY,
    DELETED_LOAD_FAILED,
    DELETED_SEARCH,
    DELETED_TEXT_LABEL,
    ENABLE_BUTTON,
    ENABLE_CONFIRM_TEXT,
    ENABLE_CONFIRM_TITLE,
    HIDE_BUTTON,
    MESSAGE_LOAD_FAILED,
    NOTHING_FOUND,
    NOTHING_FOUND_BODY,
    PURGE_BUTTON,
    PURGE_CONFIRM_TITLE,
    REQUEST_DELETED_BADGE,
    SHOW_BUTTON,
    TOAST_ALREADY_PURGED,
    TOAST_ENABLE_FAILED,
    TOAST_PURGED,
    TOAST_PURGE_FAILED,
  } from '@trackly/chatmod/texts';
  import { TEXT_RETRY } from '@trackly/chatmod/foreignFeedView';
  import { moderation } from '../../lib/moderation.svelte';
  import { createPagedList } from '../../lib/pagedList.svelte';
  import ModBadge from './ModBadge.svelte';
  import ModTable from './ModTable.svelte';

  const HINT_ID = 'mod-deleted-show-hint';
  const SEARCH_ID = 'mod-deleted-search';

  const filters = moderation.filters.deleted;
  const query = $derived(filters.query ?? '');
  const filtered = $derived(query.trim() !== '');
  const modeOn = $derived(modeStore.state === 'on');
  const offline = $derived(moderation.offline);

  let expanded = $state<ExpandMap>({});
  let root = $state<HTMLElement | null>(null);
  let viewer = $state<{ items: ReturnType<typeof toViewerItem>[]; startId: number } | null>(null);
  let purgeTarget = $state<DeletedRowDto | null>(null);
  let purging = false;
  let enableOpen = $state(false);

  const list = createPagedList<DeletedRowDto>({
    request: async (cursor, limit) => {
      const res = await modApi.deletedList({
        query: query.trim() === '' ? undefined : query.trim(),
        beforeId: cursor ?? undefined,
        limit,
      });
      return { rows: res.rows, next: res.nextBeforeId ?? null };
    },
    keyOf: rowKey,
  });

  function setQuery(value: string): void {
    filters.query = value;
    list.search();
  }

  // ---- «Показать» / «Скрыть» ----

  async function show(row: DeletedRowDto) {
    const key = rowKey(row);
    if (!modeOn || offline) return;
    expanded = withEntry(expanded, key, { status: 'loading', text: '', attachments: [] });
    try {
      const res = await modApi.deletedShow({
        conversationId: row.conversationId,
        messageId: row.messageId,
      });
      // Строку успели скрыть или режим выключился (registerClear): текст не принимается.
      if (expandedState(expanded, key) !== 'loading') return;
      expanded = withEntry(expanded, key, {
        status: 'ready',
        text: res.bodyText,
        attachments: res.attachments,
      });
    } catch {
      if (expandedState(expanded, key) !== 'loading') return;
      expanded = withEntry(expanded, key, { status: 'error', text: '', attachments: [] });
    }
  }

  function hide(row: DeletedRowDto) {
    expanded = withoutEntry(expanded, rowKey(row));
  }

  const unregisterClear = registerClear(() => {
    expanded = collapseAll();
    viewer = null;
  });
  onDestroy(() => {
    unregisterClear();
    expanded = collapseAll();
  });

  $effect(() => {
    // Режим не «включён» (в том числе error/unknown): ничего чужого в состоянии не держим.
    if (!modeOn && Object.keys(expanded).length > 0) {
      expanded = collapseAll();
      viewer = null;
    }
  });

  $effect(() => {
    // Связь пропала при открытом подтверждении: действия неактивны, окно закрывается.
    if (offline) {
      purgeTarget = null;
      enableOpen = false;
    }
  });

  // ---- вложения ----

  function openViewer(row: DeletedRowDto, attId: number) {
    const entry = expanded[rowKey(row)];
    if (!entry) return;
    const items = entry.attachments
      .filter((a) => isViewable(a))
      .map((a) => toViewerItem(a, row.deletedAtUtc));
    viewer = { items, startId: attId };
  }

  // ---- «Удалить навсегда» ----

  function focusAfterPurge(target: ReturnType<typeof nextFocusAfterPurge>) {
    void tick().then(() => {
      if (target.kind === 'row') {
        const el = [...(root?.querySelectorAll<HTMLElement>('[data-purge]') ?? [])].find(
          (n) => n.dataset.purge === target.key,
        );
        const btn = el?.querySelector<HTMLElement>('button');
        if (btn) {
          btn.focus();
          return;
        }
      }
      document.getElementById(SEARCH_ID)?.focus();
    });
  }

  async function confirmPurge() {
    const row = purgeTarget;
    if (!row || purging || offline) return;
    purging = true;
    try {
      const res = await modApi.messagePurge({
        conversationId: row.conversationId,
        messageId: row.messageId,
      });
      const keys = list.rows.map(rowKey);
      const key = rowKey(row);
      const target = nextFocusAfterPurge(keys, keys.indexOf(key));
      list.remove(key);
      expanded = withoutEntry(expanded, key);
      purgeTarget = null;
      showChatToast('info', res.changed ? TOAST_PURGED : TOAST_ALREADY_PURGED);
      focusAfterPurge(target);
      void list.refresh();
    } catch {
      showChatToast('error', TOAST_PURGE_FAILED);
    } finally {
      purging = false;
    }
  }

  // ---- «Включить режим» из подсказки (подтверждение §5.1) ----

  async function confirmEnable() {
    if (offline) return;
    try {
      await setEnabled(true);
      enableOpen = false;
    } catch {
      showChatToast('error', TOAST_ENABLE_FAILED);
    }
  }
</script>

<div class="mod-tab" data-tab="deleted" bind:this={root}>
  <div class="search">
    <LkInput
      id={SEARCH_ID}
      label={DELETED_SEARCH}
      placeholder={DELETED_SEARCH}
      icon="search"
      clearable
      bind:value={() => query, setQuery}
    />
  </div>

  {#if !modeOn && list.rows.length > 0}
    <p class="hint">
      <span id={HINT_ID}>{SHOW_HINT}</span>
      <LkButton variant="link" disabled={offline} onclick={() => (enableOpen = true)}
        >{ENABLE_BUTTON}</LkButton
      >
    </p>
  {/if}

  <ModTable
    {list}
    columns={5}
    minWidth="760px"
    errorText={DELETED_LOAD_FAILED}
    emptyTitle={filtered ? NOTHING_FOUND : DELETED_EMPTY}
    emptyBody={filtered ? NOTHING_FOUND_BODY : DELETED_EMPTY_BODY}
    footer={footerText(list.rows.length, list.hasMore)}
  >
    {#snippet head()}
      <th>{COL_CONVERSATION}</th>
      <th>{COL_AUTHOR}</th>
      <th>{COL_DELETED_AT}</th>
      <th>{COL_ATTACHMENTS}</th>
      <th><span class="sr-only">{COL_ACTIONS}</span></th>
    {/snippet}
    {#each list.rows as row (rowKey(row))}
      {@const v = formatDeletedRow(row)}
      {@const state = expandedState(expanded, v.key)}
      {@const open = state !== 'collapsed'}
      <tr>
        <td class="wrap">
          <span class="title-line">
            <span>{v.conversation}</span>
            {#if v.requestDeleted}<ModBadge danger>{REQUEST_DELETED_BADGE}</ModBadge>{/if}
          </span>
        </td>
        <td class="wrap">{v.author}</td>
        <td>
          <div class="nowrap">{formatDateTimeShort(v.deletedAtUtc)}</div>
          {#if v.byAdminLine}<div class="caption">{v.byAdminLine}</div>{/if}
        </td>
        <td>{v.attachments}</td>
        <td class="actions">
          <div class="action-row">
            {#if open}
              <LkButton variant="ghost" onclick={() => hide(row)}>{HIDE_BUTTON}</LkButton>
            {:else}
              <LkButton
                variant="ghost"
                disabled={!modeOn || offline}
                aria-describedby={modeOn ? undefined : HINT_ID}
                onclick={() => void show(row)}>{SHOW_BUTTON}</LkButton
              >
            {/if}
            <span class="danger-action" data-purge={v.key}>
              <LkButton variant="ghost" disabled={offline} onclick={() => (purgeTarget = row)}
                >{PURGE_BUTTON}</LkButton
              >
            </span>
          </div>
        </td>
      </tr>
      {#if open}
        {@const entry = expanded[v.key]}
        <tr class="expand-row">
          <td colspan="5">
            <div aria-live="polite">
              {#if entry.status === 'loading'}
                <LkSpinner size={16} />
              {:else if entry.status === 'error'}
                <p class="error-text">{MESSAGE_LOAD_FAILED}</p>
                <LkButton variant="link" disabled={offline} onclick={() => void show(row)}
                  >{TEXT_RETRY}</LkButton
                >
              {:else}
                <div class="expand-label">{DELETED_TEXT_LABEL}</div>
                {#if bodyOrNull(entry.text) !== null}
                  <div class="expand-body">{entry.text}</div>
                {:else}
                  <div class="expand-body muted">{NO_TEXT}</div>
                {/if}
                {#if entry.attachments.length > 0}
                  <ul class="att-list">
                    {#each entry.attachments as a (a.id)}
                      <li class="att">
                        <span class="att-icon-wrap">
                          <AttachmentTypeIcon kind={iconKindForMime(a.mime, a.name)} />
                        </span>
                        {#if isViewable(a)}
                          <button
                            type="button"
                            class="att-open"
                            onclick={() => openViewer(row, a.id)}>{attachmentLabel(a)}</button
                          >
                        {:else}
                          <span class:muted={a.unavailable}>{attachmentLabel(a)}</span>
                        {/if}
                        {#if !a.unavailable}
                          <span class="caption">{formatFileSize(a.size)}</span>
                        {/if}
                      </li>
                    {/each}
                  </ul>
                {/if}
              {/if}
            </div>
          </td>
        </tr>
      {/if}
    {/each}
  </ModTable>
</div>

<LkConfirm
  open={purgeTarget !== null}
  title={PURGE_CONFIRM_TITLE}
  text={purgeText(purgeTarget)}
  confirmLabel={PURGE_BUTTON}
  danger
  onconfirm={confirmPurge}
  oncancel={() => (purgeTarget = null)}
/>

<LkConfirm
  open={enableOpen}
  title={ENABLE_CONFIRM_TITLE}
  text={ENABLE_CONFIRM_TEXT}
  confirmLabel={ENABLE_BUTTON}
  onconfirm={confirmEnable}
  oncancel={() => (enableOpen = false)}
/>

{#if viewer}
  <AttachmentViewer
    items={viewer.items}
    startId={viewer.startId}
    open={true}
    onClose={() => (viewer = null)}
  />
{/if}

<style>
  .mod-tab {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-2);
    min-height: 0;
  }

  .search {
    width: 320px;
    max-width: 100%;
  }

  .hint {
    margin: 0;
    color: var(--lk-text-2);
    font-size: 14px;
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
    border: 0;
  }

  .wrap {
    overflow-wrap: anywhere;
  }

  .title-line {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
  }

  .nowrap {
    white-space: nowrap;
  }

  .caption {
    color: var(--lk-text-2);
    font-size: 12px;
  }

  .muted {
    color: var(--lk-text-2);
  }

  td.actions {
    text-align: right;
  }

  .action-row {
    display: inline-flex;
    gap: 8px;
    justify-content: flex-end;
    white-space: nowrap;
  }

  .danger-action :global(.lk-btn) {
    color: var(--lk-danger-text);
  }

  .expand-label {
    margin-bottom: 4px;
    color: var(--lk-text-2);
    font-size: 12px;
    font-weight: 600;
  }

  .expand-body {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .att-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 8px 0 0;
    padding: 0;
    list-style: none;
  }

  .att {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .att-icon-wrap {
    display: inline-flex;
    width: 20px;
    height: 20px;
    color: var(--lk-text-2);
  }

  .att-icon-wrap :global(.att-icon) {
    width: 20px;
    height: 20px;
  }

  .att-open {
    padding: 0;
    border: 0;
    background: none;
    color: var(--lk-accent-text);
    font: inherit;
    text-align: left;
    text-decoration: underline;
    cursor: pointer;
  }

  .error-text {
    margin: 0;
    color: var(--lk-danger-text);
    font-size: 14px;
  }
</style>
