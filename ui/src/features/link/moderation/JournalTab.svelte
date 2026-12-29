<script lang="ts">
  // Подвкладка «Журнал» (фаза 52, план 12; ADM-04, D-07, D-08, UI-SPEC §6). Только чтение:
  // кнопок над записями, удаления, очистки и экспорта нет. Доступна без режима расследования.
  // Ни текстов сообщений, ни имён файлов здесь нет: сервер их не присылает (D-08).
  import { onDestroy, onMount } from 'svelte';
  import Badge from '@trackly/kit/components/Badge.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Dropdown from '@trackly/kit/components/Dropdown.svelte';
  import Input from '@trackly/kit/components/Input.svelte';
  import TableRow from '@trackly/kit/components/TableRow.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import { onWsResync } from '@trackly/transport/ws';
  import Table from '$lib/components/Table.svelte';
  import { modApi, type ModLogRowDto } from '@trackly/chatmod/modApi';
  import {
    ACTION_FILTER_OPTIONS,
    footerText,
    formatJournalRow,
    mergeActors,
    type ActionGroup,
    type ActorOption,
  } from '@trackly/chatmod/journalView';
  import {
    LOADING_MORE,
    LOAD_MORE_FAILED,
    NOTHING_FOUND,
    NOTHING_FOUND_BODY,
    FILTER_ALL,
    COL_CONVERSATION,
    COL_WHEN,
    COL_WHO,
    COL_ACTION,
    JOURNAL_LOAD_FAILED,
    JOURNAL_EMPTY,
    JOURNAL_EMPTY_BODY,
    REQUEST_DELETED_BADGE,
  } from '@trackly/chatmod/texts';
  import { TEXT_RETRY } from '@trackly/chatmod/foreignFeedView';

  const SEARCH_DELAY_MS = 250;
  const PAGE_SIZE = 50;
  const ALL_ACTORS: ActorOption = { id: 'all', label: FILTER_ALL };

  let rows = $state<ModLogRowDto[]>([]);
  let nextCursor = $state<number | null>(null);
  let loading = $state(true);
  let firstError = $state(false);
  let loadingMore = $state(false);
  let moreError = $state(false);
  let query = $state('');
  let group = $state<ActionGroup>('all');
  let actor = $state('all');
  let actors = $state<ActorOption[]>([ALL_ACTORS]);

  let loadSeq = 0;
  let searchTimer: ReturnType<typeof setTimeout> | undefined;

  const groupLabel = $derived(ACTION_FILTER_OPTIONS.find((o) => o.id === group)?.label ?? '');
  const actorLabel = $derived(actors.find((a) => a.id === actor)?.label ?? FILTER_ALL);
  const filtered = $derived(group !== 'all' || actor !== 'all' || query.trim() !== '');

  function request(extra: { beforeId?: number; limit: number }) {
    return {
      actionGroup: group === 'all' ? undefined : group,
      actorUserId: actor === 'all' ? undefined : Number(actor),
      conversationQuery: query.trim() === '' ? undefined : query.trim(),
      ...extra,
    };
  }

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
    const limit = opts.keepDepth ? Math.min(200, Math.max(PAGE_SIZE, rows.length)) : PAGE_SIZE;
    try {
      const res = await modApi.logList(request({ limit }));
      if (my !== loadSeq) return;
      rows = res.rows;
      nextCursor = res.nextBeforeId ?? null;
      actors = mergeActors(actors, res.rows);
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
      const res = await modApi.logList(request({ beforeId: nextCursor, limit: PAGE_SIZE }));
      if (my !== loadSeq) return;
      const have = new Set(rows.map((r) => r.id));
      rows = [...rows, ...res.rows.filter((r) => !have.has(r.id))];
      nextCursor = res.nextBeforeId ?? null;
      actors = mergeActors(actors, res.rows);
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

  function pickGroup(id: ActionGroup) {
    if (id === group) return;
    group = id;
    void load({ skeleton: true });
  }

  function pickActor(id: string) {
    if (id === actor) return;
    actor = id;
    void load({ skeleton: true });
  }

  const noExpand = (): ActorOption[] => [];

  onMount(() => {
    void load({ skeleton: true });
  });
  const offResync = onWsResync(() => {
    void load({ skeleton: false, keepDepth: true });
  });
  onDestroy(() => {
    offResync();
    if (searchTimer !== undefined) clearTimeout(searchTimer);
    loadSeq++;
  });
</script>

{#snippet head()}
  <th>{COL_WHEN}</th>
  <th>{COL_WHO}</th>
  <th>{COL_ACTION}</th>
  <th>{COL_CONVERSATION}</th>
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

<div class="journal-tab">
  <div class="panel">
    <label class="sr-only" for="mod-journal-search">{COL_CONVERSATION}</label>
    <div class="search">
      <Input
        id="mod-journal-search"
        type="search"
        placeholder={COL_CONVERSATION}
        bind:value={query}
        oninput={onQueryInput}
      />
    </div>
    <div class="filter">
      <span class="filter-name">{COL_ACTION}</span>
      <div class="filter-dropdown">
        <Dropdown
          variant="select"
          flat={true}
          searchable={false}
          value={groupLabel}
          placeholder={ACTION_FILTER_OPTIONS[0].label}
          loading={false}
          groups={[...ACTION_FILTER_OPTIONS]}
          getGroupId={(o) => o.id}
          getGroupName={(o) => o.label}
          getGroupCount={() => 0}
          isGroupExpandable={() => false}
          isGroupSelected={(o) => o.id === group}
          onExpandGroup={noExpand}
          getMemberId={(o) => o.id}
          getMemberName={(o) => o.label}
          onSearch={() => {}}
          onPickGroup={(o) => pickGroup(o.id)}
          onPickMember={() => {}}
        />
      </div>
    </div>
    <div class="filter">
      <span class="filter-name">{COL_WHO}</span>
      <div class="filter-dropdown">
        <Dropdown
          variant="select"
          flat={true}
          searchable={false}
          value={actorLabel}
          placeholder={FILTER_ALL}
          loading={false}
          groups={actors}
          getGroupId={(o) => o.id}
          getGroupName={(o) => o.label}
          getGroupCount={() => 0}
          isGroupExpandable={() => false}
          isGroupSelected={(o) => o.id === actor}
          onExpandGroup={noExpand}
          getMemberId={(o) => o.id}
          getMemberName={(o) => o.label}
          onSearch={() => {}}
          onPickGroup={(o) => pickActor(o.id)}
          onPickMember={() => {}}
        />
      </div>
    </div>
  </div>

  {#if firstError}
    <div class="error-block" role="alert">
      <p class="error-text">{JOURNAL_LOAD_FAILED}</p>
      <Button variant="secondary" size="sm" onclick={() => void load({ skeleton: true })}>
        {TEXT_RETRY}
      </Button>
    </div>
  {:else}
    <div class="table-region">
      <Table
        columns={4}
        {head}
        {loading}
        empty={!loading && rows.length === 0}
        emptyTitle={filtered ? NOTHING_FOUND : JOURNAL_EMPTY}
        emptyBody={filtered ? NOTHING_FOUND_BODY : JOURNAL_EMPTY_BODY}
        minWidth="760px"
        fillHeight
        onNearEnd={() => void loadMore()}
        footer={loading || rows.length === 0 ? undefined : footer}
      >
        {#each rows as row (row.id)}
          {@const v = formatJournalRow(row)}
          <TableRow>
            <td class="nowrap">{formatDateTimeShort(v.atUtc)}</td>
            <td class="wrap">{v.who}</td>
            <td class="wrap">
              <div>{v.action}</div>
              {#if v.secondLine}<div class="caption">{v.secondLine}</div>{/if}
            </td>
            <td class="wrap">
              <span class="title-line">
                <span>{v.conversation}</span>
                {#if v.requestDeleted}
                  <Badge variant="destructive" size="sm">{REQUEST_DELETED_BADGE}</Badge>
                {/if}
              </span>
            </td>
          </TableRow>
        {/each}
      </Table>
    </div>
  {/if}
</div>

<style lang="scss">
  .journal-tab {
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

  .filter {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .filter-name {
    font-size: var(--tr-font-size-caption);
    font-weight: var(--tr-font-weight-semibold);
    color: var(--tr-text-secondary);
  }

  .filter-dropdown {
    min-width: 200px;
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

  .caption {
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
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
