<script lang="ts">
  // Список бесед вкладки «Расследование» (фаза 52, план 14; ADM-04, D-05, D-17, UI-SPEC §5.2).
  // Только заголовки, участники и дата последнего сообщения (O-11): текстов сообщений здесь нет.
  // Монтируется только при включённом режиме (его охраняет InvestigationTab); сервер тоже отвечает
  // 409 INVESTIGATION_OFF на список без режима. Чужая беседа не открывается отсюда: щелчок только
  // сообщает наверх, какая беседа выбрана (промежуточный экран — OpenConversationCard).
  import { onDestroy, onMount } from 'svelte';
  import Badge from '@trackly/kit/components/Badge.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Dropdown from '@trackly/kit/components/Dropdown.svelte';
  import IconEye from '@trackly/kit/components/icons/IconEye.svelte';
  import Input from '@trackly/kit/components/Input.svelte';
  import TableRow from '@trackly/kit/components/TableRow.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import { isInvestigationOff } from '@trackly/transport/errors';
  import { onWsResync } from '@trackly/transport/ws';
  import Table from '$lib/components/Table.svelte';
  import { requestOpenConversation } from '../../chat/chatNotify.svelte';
  import { modApi, type ModConversationRowDto } from '@trackly/chatmod/modApi';
  import {
    KIND_OPTIONS,
    PAGE_SIZE,
    footerText,
    lastMessageLabel,
    matchesKind,
    mergePage,
    participantsLabel,
    rowKind,
    type KindFilter,
  } from '@trackly/chatmod/investigationView';
  import { modeStore } from '@trackly/chatmod/modeStore.svelte';
  import {
    LOADING_MORE,
    LOAD_MORE_FAILED,
    NOTHING_FOUND,
    NOTHING_FOUND_BODY,
    FILTER_ALL,
    COL_CONVERSATION,
    BADGE_ARCHIVED,
    CONV_SEARCH,
    CONV_KIND_FILTER,
    COL_PARTICIPANTS,
    COL_LAST_MESSAGE,
    CONV_LOAD_FAILED,
    CONV_EMPTY,
    FOREIGN_BADGE,
  } from '@trackly/chatmod/texts';
  import { TEXT_RETRY } from '@trackly/chatmod/foreignFeedView';

  interface Props {
    /** Щелчок по чужой беседе: открыть промежуточный экран (сама беседа не читается). */
    onSelectForeign: (row: ModConversationRowDto) => void;
  }
  const { onSelectForeign }: Props = $props();

  const SEARCH_DELAY_MS = 250;

  let rows = $state<ModConversationRowDto[]>([]);
  let total = $state(0);
  let loading = $state(true);
  let firstError = $state(false);
  let loadingMore = $state(false);
  let moreError = $state(false);
  let query = $state('');
  let kind = $state<KindFilter>('all');
  let rootEl = $state<HTMLElement | null>(null);

  let loadSeq = 0;
  let searchTimer: ReturnType<typeof setTimeout> | undefined;

  const visible = $derived(rows.filter((r) => matchesKind(r, kind)));
  const kindLabel = $derived(KIND_OPTIONS.find((o) => o.id === kind)?.label ?? FILTER_ALL);
  const filtered = $derived(kind !== 'all' || query.trim() !== '');
  const hasMore = $derived(rows.length < total);

  /** Режим выключился (хук транспорта уже перевёл стор в off): это не ошибка списка. */
  function modeGone(e: unknown): boolean {
    return isInvestigationOff(e as never) || modeStore.state !== 'on';
  }

  async function load(opts: { skeleton: boolean; keepDepth?: boolean }) {
    const my = ++loadSeq;
    if (opts.skeleton) {
      loading = true;
      rows = [];
      total = 0;
    }
    firstError = false;
    moreError = false;
    loadingMore = false;
    const limit = opts.keepDepth ? Math.max(PAGE_SIZE, rows.length) : PAGE_SIZE;
    try {
      const res = await modApi.conversationsList({
        query: query.trim() === '' ? undefined : query.trim(),
        offset: 0,
        limit,
      });
      if (my !== loadSeq) return;
      rows = res.rows;
      total = res.total;
    } catch (e) {
      if (my !== loadSeq) return;
      if (modeGone(e)) return;
      if (opts.skeleton || rows.length === 0) firstError = true;
    } finally {
      if (my === loadSeq) loading = false;
    }
    // Фильтр «Тип» работает по загруженным строкам: пока он включён, дочитываем всё.
    if (my === loadSeq && kind !== 'all') void loadMore();
  }

  async function loadMore() {
    if (loading || loadingMore || moreError || firstError || !hasMore) return;
    const my = ++loadSeq;
    loadingMore = true;
    try {
      const res = await modApi.conversationsList({
        query: query.trim() === '' ? undefined : query.trim(),
        offset: rows.length,
        limit: PAGE_SIZE,
      });
      if (my !== loadSeq) return;
      rows = mergePage(rows, res.rows);
      total = res.total;
      // Пустая страница при непустом остатке: не крутимся вхолостую.
      if (res.rows.length === 0) total = rows.length;
    } catch (e) {
      if (my !== loadSeq) return;
      if (modeGone(e)) return;
      moreError = true;
    } finally {
      if (my === loadSeq) loadingMore = false;
    }
    if (my === loadSeq && kind !== 'all' && hasMore) void loadMore();
  }

  function onQueryInput() {
    if (searchTimer !== undefined) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      searchTimer = undefined;
      void load({ skeleton: true });
    }, SEARCH_DELAY_MS);
  }

  function pickKind(id: KindFilter) {
    if (id === kind) return;
    kind = id;
    if (id !== 'all') void loadMore();
  }

  function choose(row: ModConversationRowDto) {
    if (rowKind(row).own) {
      // Своя беседа: обычный раздел «Чат», никакой метки и промежуточного экрана.
      requestOpenConversation(row.id);
      window.location.hash = '#/chat';
      return;
    }
    onSelectForeign(row);
  }

  /** Вернуть фокус на ссылку беседы (после «Назад» с промежуточного экрана). */
  export function focusRow(id: number) {
    rootEl?.querySelector<HTMLElement>(`[data-conv="${id}"] button`)?.focus();
  }

  const noExpand = (): (typeof KIND_OPTIONS)[number][] => [];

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
  <th>{COL_CONVERSATION}</th>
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
    {footerText(visible.length, kind === 'all' ? total : visible.length)}
  {/if}
{/snippet}

<div class="conversations" bind:this={rootEl}>
  <div class="panel">
    <label class="sr-only" for="mod-conversations-search">{CONV_SEARCH}</label>
    <div class="search">
      <Input
        id="mod-conversations-search"
        type="search"
        placeholder={CONV_SEARCH}
        bind:value={query}
        oninput={onQueryInput}
      />
    </div>
    <div class="filter">
      <span class="filter-name">{CONV_KIND_FILTER}</span>
      <div class="filter-dropdown">
        <Dropdown
          variant="select"
          flat={true}
          searchable={false}
          value={kindLabel}
          placeholder={FILTER_ALL}
          loading={false}
          groups={[...KIND_OPTIONS]}
          getGroupId={(o) => o.id}
          getGroupName={(o) => o.label}
          getGroupCount={() => 0}
          isGroupExpandable={() => false}
          isGroupSelected={(o) => o.id === kind}
          onExpandGroup={noExpand}
          getMemberId={(o) => o.id}
          getMemberName={(o) => o.label}
          onSearch={() => {}}
          onPickGroup={(o) => pickKind(o.id)}
          onPickMember={() => {}}
        />
      </div>
    </div>
  </div>

  {#if firstError}
    <div class="error-block" role="alert">
      <p class="error-text">{CONV_LOAD_FAILED}</p>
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
        empty={!loading && visible.length === 0 && !loadingMore}
        emptyTitle={filtered ? NOTHING_FOUND : CONV_EMPTY}
        emptyBody={filtered ? NOTHING_FOUND_BODY : undefined}
        minWidth="760px"
        fillHeight
        onNearEnd={() => void loadMore()}
        footer={loading || visible.length === 0 ? undefined : footer}
      >
        {#each visible as row (row.id)}
          {@const k = rowKind(row)}
          <TableRow>
            <td class="wrap">
              <span class="title-line">
                <span data-conv={row.id}>
                  <Button variant="link" onclick={() => choose(row)}>{row.title}</Button>
                </span>
                {#if k.foreign}
                  <Badge variant="warning" size="sm">
                    <span class="badge-inner"><IconEye size={14} />{FOREIGN_BADGE}</span>
                  </Badge>
                {/if}
                {#if k.archived}
                  <Badge variant="default" size="sm">{BADGE_ARCHIVED}</Badge>
                {/if}
              </span>
            </td>
            <td class="wrap">{participantsLabel(row.participants, row.restCount)}</td>
            <td class="nowrap">{lastMessageLabel(row.lastMessageAtUtc, formatDateTimeShort)}</td>
          </TableRow>
        {/each}
      </Table>
    </div>
  {/if}
</div>

<style lang="scss">
  .conversations {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
    height: 100%;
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

  .badge-inner {
    display: inline-flex;
    align-items: center;
    gap: 4px;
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
