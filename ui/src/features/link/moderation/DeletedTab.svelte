<script lang="ts">
  // Подвкладка «Удалённые сообщения» (фаза 52, план 12; ADM-03, D-04, D-09, D-10, D-13, D-14,
  // UI-SPEC §2, §3, §7). Список отдаётся всегда; текст открывается только в режиме расследования
  // и живёт лишь в `expanded` (T-52-12-01): «Скрыть» и выключение режима убирают его целиком.
  // Стирание навсегда — по одному сообщению, без чекбоксов и массовых действий (D-14).
  import { onDestroy, onMount, tick } from 'svelte';
  import AttachmentViewer from '@trackly/attachments/AttachmentViewer.svelte';
  import AttachmentTypeIcon, {
    iconKindForMime,
  } from '@trackly/attachments/AttachmentTypeIcon.svelte';
  import Badge from '@trackly/kit/components/Badge.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Input from '@trackly/kit/components/Input.svelte';
  import Modal from '@trackly/kit/components/Modal.svelte';
  import Spinner from '@trackly/kit/components/Spinner.svelte';
  import TableRow from '@trackly/kit/components/TableRow.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import { formatFileSize } from '@trackly/kit/utils/formatFileSize';
  import { onWsResync } from '@trackly/transport/ws';
  import Table from '$lib/components/Table.svelte';
  import { modApi, type DeletedRowDto } from '@trackly/chatmod/modApi';
  import { modeStore, registerClear, setEnabled } from '@trackly/chatmod/modeStore.svelte';
  import {
    NO_TEXT,
    PAGE_SIZE,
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
    CANCEL_BUTTON,
    LOADING_MORE,
    LOAD_MORE_FAILED,
    NOTHING_FOUND,
    NOTHING_FOUND_BODY,
    COL_CONVERSATION,
    COL_ACTIONS,
    ENABLE_BUTTON,
    ENABLE_CONFIRM_TITLE,
    ENABLE_CONFIRM_TEXT,
    TOAST_ENABLE_FAILED,
    DELETED_SEARCH,
    COL_AUTHOR,
    COL_DELETED_AT,
    COL_ATTACHMENTS,
    DELETED_LOAD_FAILED,
    DELETED_EMPTY,
    DELETED_EMPTY_BODY,
    SHOW_BUTTON,
    HIDE_BUTTON,
    MESSAGE_LOAD_FAILED,
    DELETED_TEXT_LABEL,
    PURGE_BUTTON,
    PURGE_CONFIRM_TITLE,
    REQUEST_DELETED_BADGE,
    TOAST_PURGED,
    TOAST_ALREADY_PURGED,
    TOAST_PURGE_FAILED,
  } from '@trackly/chatmod/texts';
  import { TEXT_RETRY } from '@trackly/chatmod/foreignFeedView';

  const SEARCH_DELAY_MS = 250;
  const HINT_ID = 'mod-deleted-show-hint';
  const SEARCH_ID = 'mod-deleted-search';

  let rows = $state<DeletedRowDto[]>([]);
  let nextCursor = $state<number | null>(null);
  let query = $state('');
  let loading = $state(true);
  let firstError = $state(false);
  let loadingMore = $state(false);
  let moreError = $state(false);
  let expanded = $state<ExpandMap>({});
  let root = $state<HTMLElement | null>(null);
  let viewer = $state<{ items: ReturnType<typeof toViewerItem>[]; startId: number } | null>(null);

  let loadSeq = 0;
  let searchTimer: ReturnType<typeof setTimeout> | undefined;

  const modeOn = $derived(modeStore.state === 'on');
  const filtered = $derived(query.trim() !== '');

  async function load(opts: { skeleton: boolean; keepDepth?: boolean }) {
    const my = ++loadSeq;
    if (opts.skeleton) {
      loading = true;
      rows = [];
      nextCursor = null;
    }
    firstError = false;
    moreError = false;
    loadingMore = false;
    // Фоновое обновление перечитывает столько же строк, сколько уже показано (потолок сервера 200).
    const limit = opts.keepDepth ? Math.min(200, Math.max(PAGE_SIZE, rows.length)) : PAGE_SIZE;
    try {
      const res = await modApi.deletedList({
        query: query.trim() === '' ? undefined : query.trim(),
        limit,
      });
      if (my !== loadSeq) return;
      rows = res.rows;
      nextCursor = res.nextBeforeId ?? null;
    } catch {
      if (my !== loadSeq) return;
      if (opts.skeleton || rows.length === 0) firstError = true;
    } finally {
      if (my === loadSeq) loading = false;
    }
  }

  async function loadMore() {
    if (loading || loadingMore || moreError || firstError || nextCursor === null) return;
    const my = ++loadSeq;
    loadingMore = true;
    try {
      const res = await modApi.deletedList({
        query: query.trim() === '' ? undefined : query.trim(),
        beforeId: nextCursor,
        limit: PAGE_SIZE,
      });
      if (my !== loadSeq) return;
      const have = new Set(rows.map(rowKey));
      rows = [...rows, ...res.rows.filter((r) => !have.has(rowKey(r)))];
      nextCursor = res.nextBeforeId ?? null;
    } catch {
      if (my !== loadSeq) return;
      moreError = true;
    } finally {
      if (my === loadSeq) loadingMore = false;
    }
  }

  function onQueryInput() {
    if (searchTimer !== undefined) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      searchTimer = undefined;
      void load({ skeleton: true });
    }, SEARCH_DELAY_MS);
  }

  // ---- «Показать» / «Скрыть» ----

  async function show(row: DeletedRowDto) {
    const key = rowKey(row);
    if (!modeOn) return;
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

  $effect(() => {
    // Режим не «включён» (в том числе error/unknown): ничего чужого в состоянии не держим.
    if (!modeOn && Object.keys(expanded).length > 0) {
      expanded = collapseAll();
      viewer = null;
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

  let purgeTarget = $state<DeletedRowDto | null>(null);
  let purging = $state(false);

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
    if (!row || purging) return;
    purging = true;
    try {
      const res = await modApi.messagePurge({
        conversationId: row.conversationId,
        messageId: row.messageId,
      });
      const keys = rows.map(rowKey);
      const key = rowKey(row);
      const target = nextFocusAfterPurge(keys, keys.indexOf(key));
      rows = rows.filter((r) => rowKey(r) !== key);
      expanded = withoutEntry(expanded, key);
      purgeTarget = null;
      if (res.changed) pushToast('success', TOAST_PURGED);
      else pushToast('info', TOAST_ALREADY_PURGED);
      focusAfterPurge(target);
      void load({ skeleton: false, keepDepth: true });
    } catch {
      pushToast('error', TOAST_PURGE_FAILED);
    } finally {
      purging = false;
    }
  }

  // ---- «Включить режим» из подсказки (подтверждение §5.1) ----

  let enableOpen = $state(false);
  let enabling = $state(false);

  async function confirmEnable() {
    if (enabling) return;
    enabling = true;
    try {
      await setEnabled(true);
      enableOpen = false;
    } catch {
      pushToast('error', TOAST_ENABLE_FAILED);
    } finally {
      enabling = false;
    }
  }

  onMount(() => {
    void load({ skeleton: true });
  });
  const offResync = onWsResync(() => {
    void load({ skeleton: false, keepDepth: true });
  });
  onDestroy(() => {
    offResync();
    unregisterClear();
    if (searchTimer !== undefined) clearTimeout(searchTimer);
    loadSeq++;
  });
</script>

{#snippet head()}
  <th>{COL_CONVERSATION}</th>
  <th>{COL_AUTHOR}</th>
  <th>{COL_DELETED_AT}</th>
  <th>{COL_ATTACHMENTS}</th>
  <th class="th-actions"><span class="sr-only">{COL_ACTIONS}</span></th>
{/snippet}

{#snippet footer()}
  {#if loadingMore}
    {LOADING_MORE}
  {:else if moreError}
    <span class="foot-error">
      {LOAD_MORE_FAILED}
      <Button variant="link" onclick={() => ((moreError = false), void loadMore())}>
        {TEXT_RETRY}
      </Button>
    </span>
  {:else}
    {footerText(rows.length, nextCursor !== null)}
  {/if}
{/snippet}

<div class="deleted-tab" bind:this={root}>
  <div class="panel">
    <label class="sr-only" for={SEARCH_ID}>{DELETED_SEARCH}</label>
    <div class="search">
      <Input
        id={SEARCH_ID}
        type="search"
        placeholder={DELETED_SEARCH}
        bind:value={query}
        oninput={onQueryInput}
      />
    </div>
  </div>

  {#if !modeOn && rows.length > 0}
    <p class="hint" id={HINT_ID}>
      {SHOW_HINT}
      <Button variant="link" onclick={() => (enableOpen = true)}>{ENABLE_BUTTON}</Button>
    </p>
  {/if}

  {#if firstError}
    <div class="error-block" role="alert">
      <p class="error-text">{DELETED_LOAD_FAILED}</p>
      <Button variant="secondary" size="sm" onclick={() => void load({ skeleton: true })}>
        {TEXT_RETRY}
      </Button>
    </div>
  {:else}
    <div class="table-region">
      <Table
        columns={5}
        {head}
        {loading}
        empty={!loading && rows.length === 0}
        emptyTitle={filtered ? NOTHING_FOUND : DELETED_EMPTY}
        emptyBody={filtered ? NOTHING_FOUND_BODY : DELETED_EMPTY_BODY}
        minWidth="760px"
        fillHeight
        onNearEnd={() => void loadMore()}
        footer={loading || rows.length === 0 ? undefined : footer}
      >
        {#each rows as row (rowKey(row))}
          {@const v = formatDeletedRow(row)}
          {@const state = expandedState(expanded, v.key)}
          {@const open = state !== 'collapsed'}
          <TableRow>
            <td class="wrap">
              <span class="title-line">
                <span>{v.conversation}</span>
                {#if v.requestDeleted}
                  <Badge variant="destructive" size="sm">{REQUEST_DELETED_BADGE}</Badge>
                {/if}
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
                  <Button variant="ghost" size="sm" onclick={() => hide(row)}>{HIDE_BUTTON}</Button>
                {:else}
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={!modeOn}
                    ariaDescribedby={modeOn ? undefined : HINT_ID}
                    onclick={() => void show(row)}
                  >
                    {SHOW_BUTTON}
                  </Button>
                {/if}
                <span class="danger-action" data-purge={v.key}>
                  <Button variant="ghost" size="sm" onclick={() => (purgeTarget = row)}>
                    {PURGE_BUTTON}
                  </Button>
                </span>
              </div>
            </td>
          </TableRow>
          {#if open}
            {@const entry = expanded[v.key]}
            <tr class="expand-row">
              <td colspan="5">
                <div class="expand" aria-live="polite">
                  {#if entry.status === 'loading'}
                    <Spinner size="sm" />
                  {:else if entry.status === 'error'}
                    <p class="error-text">{MESSAGE_LOAD_FAILED}</p>
                    <Button variant="link" onclick={() => void show(row)}>{TEXT_RETRY}</Button>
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
                                onclick={() => openViewer(row, a.id)}
                              >
                                {attachmentLabel(a)}
                              </button>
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
      </Table>
    </div>
  {/if}
</div>

<Modal
  open={purgeTarget !== null}
  title={PURGE_CONFIRM_TITLE}
  size="md"
  initialFocus=".purge-cancel button"
  onClose={() => {
    if (!purging) purgeTarget = null;
  }}
>
  <p class="confirm-body">
    {purgeText(purgeTarget)}
  </p>
  {#snippet footer()}
    <span class="purge-cancel">
      <Button variant="secondary" disabled={purging} onclick={() => (purgeTarget = null)}>
        {CANCEL_BUTTON}
      </Button>
    </span>
    <Button variant="destructive" loading={purging} onclick={() => void confirmPurge()}>
      {PURGE_BUTTON}
    </Button>
  {/snippet}
</Modal>

<Modal
  open={enableOpen}
  title={ENABLE_CONFIRM_TITLE}
  size="md"
  initialFocus=".enable-cancel button"
  onClose={() => {
    if (!enabling) enableOpen = false;
  }}
>
  <p class="confirm-body">
    {ENABLE_CONFIRM_TEXT}
  </p>
  {#snippet footer()}
    <span class="enable-cancel">
      <Button variant="secondary" disabled={enabling} onclick={() => (enableOpen = false)}>
        {CANCEL_BUTTON}
      </Button>
    </span>
    <Button variant="primary" loading={enabling} onclick={() => void confirmEnable()}>
      {ENABLE_BUTTON}
    </Button>
  {/snippet}
</Modal>

{#if viewer}
  <AttachmentViewer
    items={viewer.items}
    startId={viewer.startId}
    open={true}
    onClose={() => (viewer = null)}
  />
{/if}

<style lang="scss">
  .deleted-tab {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
  }

  .panel {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px 16px;
    margin-bottom: var(--tr-space-md);
  }

  .search {
    flex: 0 1 320px;
    min-width: 240px;
  }

  .hint {
    margin: 0 0 var(--tr-space-md);
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-secondary);
  }

  .table-region {
    flex: 1 1 auto;
    min-height: 0;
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
    white-space: normal;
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
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
  }

  .muted {
    color: var(--tr-text-secondary);
  }

  .actions {
    text-align: right;
  }

  .action-row {
    display: inline-flex;
    gap: 8px;
    justify-content: flex-end;
    white-space: nowrap;
  }

  .danger-action :global(.btn) {
    color: var(--tr-danger-text);
  }

  .expand-row td {
    padding: 12px 16px;
    background: var(--tr-surface-sunken);
    border-bottom: 1px solid var(--tr-border);
    text-align: left;
    white-space: normal;
  }

  .expand-label {
    margin-bottom: var(--tr-space-2xs);
    font-size: var(--tr-font-size-caption);
    font-weight: var(--tr-font-weight-semibold);
    color: var(--tr-text-secondary);
  }

  .expand-body {
    font-size: var(--tr-font-size-body);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .att-list {
    margin: var(--tr-space-sm) 0 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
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
    color: var(--tr-text-secondary);

    :global(.att-icon) {
      width: 20px;
      height: 20px;
    }
  }

  .att-open {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    color: var(--tr-accent-text);
    text-align: left;
    text-decoration: underline;
    cursor: pointer;
  }

  .error-block {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--tr-space-sm);
  }

  .error-text {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-danger-text);
  }

  .foot-error {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .confirm-body {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);
  }
</style>
