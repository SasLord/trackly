<script lang="ts">
  // Список заявок вкладки «Расследование» (Фаза 56, D-22, D-23; UI-SPEC §10.2). Только номер, вид,
  // участвующие и дата последнего сообщения: текстов здесь нет. Щелчок сообщает наверх, какая
  // заявка выбрана; переписку открывает промежуточный экран (OpenConversationCard).
  import { onDestroy, onMount } from 'svelte';
  import Badge from '@trackly/kit/components/Badge.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Input from '@trackly/kit/components/Input.svelte';
  import TableRow from '@trackly/kit/components/TableRow.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import { isInvestigationOff } from '@trackly/transport/errors';
  import { onWsResync } from '@trackly/transport/ws';
  import Table from '$lib/components/Table.svelte';
  import { modApi, type ModRequestRowDto } from '@trackly/chatmod/modApi';
  import {
    PAGE_SIZE,
    footerText,
    lastMessageLabel,
    mergeRequestPage,
    requestParticipantsLabel,
    requestTitle,
  } from '@trackly/chatmod/investigationView';
  import { modeStore, registerClear } from '@trackly/chatmod/modeStore.svelte';
  import {
    COL_LAST_MESSAGE,
    COL_PARTICIPANTS,
    COL_REQUEST,
    LOADING_MORE,
    LOAD_MORE_FAILED,
    NOTHING_FOUND,
    NOT_MIGRATED_ADMIN,
    NOT_MIGRATED_TEXT,
    NOT_MIGRATED_TITLE,
    REQUEST_DELETED_BADGE,
    REQ_EMPTY,
    REQ_LOAD_FAILED,
    REQ_NOTHING_FOUND_BODY,
    REQ_SEARCH,
  } from '@trackly/chatmod/texts';
  import { TEXT_RETRY } from '@trackly/chatmod/foreignFeedView';

  interface Props {
    /** Щелчок по заявке: открыть промежуточный экран (сама переписка не читается). */
    onSelect: (row: ModRequestRowDto) => void;
  }
  const { onSelect }: Props = $props();

  const SEARCH_DELAY_MS = 250;

  let rows = $state<ModRequestRowDto[]>([]);
  let total = $state(0);
  let migrated = $state(true);
  let loading = $state(true);
  let firstError = $state(false);
  let loadingMore = $state(false);
  let moreError = $state(false);
  let query = $state('');
  let rootEl = $state<HTMLElement | null>(null);

  let loadSeq = 0;
  let searchTimer: ReturnType<typeof setTimeout> | undefined;

  const filtered = $derived(query.trim() !== '');
  const hasMore = $derived(rows.length < total);

  /** Режим выключился (хук транспорта уже перевёл стор в off): это не ошибка списка. */
  function modeGone(e: unknown): boolean {
    return isInvestigationOff(e as never) || modeStore.state !== 'on';
  }

  const ask = (offset: number, limit: number) =>
    modApi.requestsList({ query: query.trim() || undefined, offset, limit });

  async function load(opts: { skeleton: boolean }) {
    const my = ++loadSeq;
    // Обновление на месте берёт столько же строк, сколько уже показано.
    const limit = opts.skeleton ? PAGE_SIZE : Math.max(PAGE_SIZE, rows.length);
    if (opts.skeleton) {
      loading = true;
      rows = [];
      total = 0;
    }
    firstError = false;
    moreError = false;
    loadingMore = false;
    try {
      const res = await ask(0, limit);
      if (my !== loadSeq) return;
      migrated = res.migrated;
      rows = res.rows;
      total = res.total;
    } catch (e) {
      if (my !== loadSeq) return;
      if (modeGone(e)) return;
      if (rows.length === 0) firstError = true;
    } finally {
      if (my === loadSeq) loading = false;
    }
  }

  async function loadMore() {
    if (loading || loadingMore || moreError || firstError || !hasMore) return;
    const my = ++loadSeq;
    loadingMore = true;
    try {
      const res = await ask(rows.length, PAGE_SIZE);
      if (my !== loadSeq) return;
      rows = mergeRequestPage(rows, res.rows);
      // Пустая страница при непустом остатке: не крутимся вхолостую.
      total = res.rows.length === 0 ? rows.length : res.total;
    } catch (e) {
      if (my !== loadSeq) return;
      if (modeGone(e)) return;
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

  /** Вернуть фокус на ссылку заявки (после «Назад» с промежуточного экрана). */
  export function focusRow(conversationId: number) {
    rootEl?.querySelector<HTMLElement>(`[data-conv="${conversationId}"] button`)?.focus();
  }

  onMount(() => {
    void load({ skeleton: true });
  });
  const offResync = onWsResync(() => {
    void load({ skeleton: false });
  });
  // Режим выключился: ФИО не остаются, ответ в пути отбрасывается (T-56-33-01).
  const offClear = registerClear(() => {
    loadSeq++;
    rows = [];
    total = 0;
  });
  onDestroy(() => {
    offResync();
    offClear();
    if (searchTimer !== undefined) clearTimeout(searchTimer);
    loadSeq++;
  });
</script>

{#snippet head()}
  <th>{COL_REQUEST}</th>
  <th>{COL_PARTICIPANTS}</th>
  <th>{COL_LAST_MESSAGE}</th>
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
    {footerText(rows.length, total)}
  {/if}
{/snippet}

<div class="requests" bind:this={rootEl}>
  {#if !migrated}
    <div class="notice">
      <h2 class="notice-title">{NOT_MIGRATED_TITLE}</h2>
      <p>{NOT_MIGRATED_TEXT}</p>
      <p>{NOT_MIGRATED_ADMIN}</p>
    </div>
  {:else}
    <div class="search">
      <label class="sr-only" for="mod-requests-search">{REQ_SEARCH}</label>
      <Input
        id="mod-requests-search"
        type="search"
        placeholder={REQ_SEARCH}
        bind:value={query}
        oninput={onQueryInput}
      />
    </div>

    {#if firstError}
      <div class="error-block" role="alert">
        <p class="error-text">{REQ_LOAD_FAILED}</p>
        <Button variant="secondary" size="sm" onclick={() => void load({ skeleton: true })}>
          {TEXT_RETRY}
        </Button>
      </div>
    {:else}
      <div class="table-region">
        <Table
          columns={3}
          {head}
          {loading}
          empty={!loading && rows.length === 0}
          emptyTitle={filtered ? NOTHING_FOUND : REQ_EMPTY}
          emptyBody={filtered ? REQ_NOTHING_FOUND_BODY : undefined}
          minWidth="760px"
          fillHeight
          onNearEnd={() => void loadMore()}
          footer={loading || rows.length === 0 ? undefined : footer}
        >
          {#each rows as row (row.conversationId)}
            <TableRow>
              <td class="wrap">
                <span class="title-line">
                  <span data-conv={row.conversationId}>
                    <Button variant="link" onclick={() => onSelect(row)}>
                      {requestTitle(row.requestId, row.requestType)}
                    </Button>
                  </span>
                  {#if row.requestDeleted}
                    <Badge variant="destructive" size="sm">{REQUEST_DELETED_BADGE}</Badge>
                  {/if}
                </span>
              </td>
              <td class="wrap">{requestParticipantsLabel(row)}</td>
              <td class="nowrap">{lastMessageLabel(row.lastMessageAtUtc, formatDateTimeShort)}</td>
            </TableRow>
          {/each}
        </Table>
      </div>
    {/if}
  {/if}
</div>

<style lang="scss">
  .requests {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
    height: 100%;
  }

  .search {
    max-width: 320px;
    margin-bottom: var(--tr-space-md);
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

  .nowrap {
    white-space: nowrap;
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

  .notice {
    display: flex;
    flex-direction: column;
    align-self: center;
    gap: var(--tr-space-sm);
    max-width: 480px;
    margin: auto;
    font-size: var(--tr-font-size-body);
    line-height: 1.5;
    color: var(--tr-text-secondary);
    text-align: center;

    p {
      margin: 0;
    }
  }

  .notice-title {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
    color: var(--tr-text-primary);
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
</style>
