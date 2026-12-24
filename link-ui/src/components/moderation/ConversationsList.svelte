<script lang="ts">
  // Список бесед «Расследования» в Link (фаза 52, план 49; D-25, ADM-04, D-05, D-17, UI-SPEC §5.2,
  // §13.4). Только заголовки, участники и дата последнего сообщения: текстов сообщений здесь нет.
  // Монтируется только при включённом режиме (это держит InvestigationTab). Чужая беседа отсюда не
  // открывается: щелчок только сообщает наверх, какая беседа выбрана.
  import { untrack } from 'svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkInput from '@trackly/link-design/LkInput.svelte';
  import LkSelect from '@trackly/link-design/LkSelect.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import {
    footerText,
    KIND_OPTIONS,
    lastMessageLabel,
    matchesKind,
    participantsLabel,
    rowKind,
    type KindFilter,
  } from '@trackly/chatmod/investigationView';
  import {
    modApi,
    type ModConversationRowDto,
    type ModConversationsListResponse,
  } from '@trackly/chatmod/modApi';
  import {
    BADGE_ARCHIVED,
    COL_CONVERSATION,
    COL_LAST_MESSAGE,
    COL_PARTICIPANTS,
    CONV_EMPTY,
    CONV_KIND_FILTER,
    CONV_LOAD_FAILED,
    CONV_SEARCH,
    FOREIGN_BADGE,
    NOTHING_FOUND,
    NOTHING_FOUND_BODY,
  } from '@trackly/chatmod/texts';
  import { moderation } from '../../lib/moderation.svelte';
  import { createPagedList, type PagedList } from '../../lib/pagedList.svelte';
  import ModBadge from './ModBadge.svelte';
  import ModTable from './ModTable.svelte';

  interface Props {
    /** Щелчок по чужой беседе: открыть промежуточный экран (сама беседа не читается). */
    onSelectForeign: (row: ModConversationRowDto) => void;
  }
  const { onSelectForeign }: Props = $props();

  const SEARCH_ID = 'mod-conversations-search';

  // Поиск и фильтр переживают смену вкладки и уход с экрана.
  const filters = moderation.filters.investigation;
  const query = $derived(filters.query ?? '');
  const kind = $derived((filters.kind ?? 'all') as KindFilter);
  const filtered = $derived(query.trim() !== '' || kind !== 'all');

  // total принадлежит конкретному ответу: устаревший ответ список не принимает.
  const totals = new WeakMap<ModConversationRowDto[], number>();
  let total = $state(0);

  const list = createPagedList<ModConversationRowDto>({
    request: async (cursor, limit) => {
      const offset = cursor ?? 0;
      const res: ModConversationsListResponse = await modApi.conversationsList({
        query: query.trim() === '' ? undefined : query.trim(),
        offset,
        limit,
      });
      totals.set(res.rows, res.total);
      const end = offset + res.rows.length;
      return { rows: res.rows, next: res.rows.length > 0 && end < res.total ? end : null };
    },
    keyOf: (r) => r.id,
    onRows: (rows) => {
      total = totals.get(rows) ?? total;
    },
    foreignRows: true,
  });

  const visible = $derived(list.rows.filter((r) => matchesKind(r, kind)));

  // Фильтр «Тип» работает по загруженным строкам: пока он включён, дочитываем всё.
  $effect(() => {
    if (kind === 'all' || moderation.offline) return;
    if (list.loading || list.loadingMore || list.moreError || !list.hasMore) return;
    untrack(() => void list.loadMore());
  });

  // Таблица видит отобранные строки: пока совпадения могут найтись дальше, это загрузка.
  const shown: PagedList<ModConversationRowDto> = {
    ...list,
    get rows() {
      return visible;
    },
    get loading() {
      return list.loading || (visible.length === 0 && list.hasMore && !list.moreError);
    },
    get firstError() {
      return list.firstError || (visible.length === 0 && list.moreError);
    },
    get loadingMore() {
      return list.loadingMore;
    },
    get moreError() {
      return list.moreError;
    },
    get hasMore() {
      return list.hasMore;
    },
  };

  const kindOptions = KIND_OPTIONS.map((o) => ({ v: o.id, label: o.label }));

  function setQuery(value: string): void {
    filters.query = value;
    list.search();
  }

  function choose(row: ModConversationRowDto): void {
    // Своя беседа тоже открывается в ленте расследования: там виден текст удалённых сообщений,
    // а в обычном чате только заглушка (решение пользователя 2026-12-24, живая проверка ф.52).
    onSelectForeign(row);
  }

  let root = $state<HTMLElement | null>(null);

  /** Вернуть фокус на ссылку беседы (после «Назад»). */
  export function focusRow(id: number): void {
    const link = root?.querySelector<HTMLElement>(`[data-conv="${id}"] button`);
    (link ?? document.getElementById(SEARCH_ID))?.focus();
  }
</script>

<div class="conversations" bind:this={root}>
  <div class="panel">
    <div class="search">
      <LkInput
        id={SEARCH_ID}
        label={CONV_SEARCH}
        placeholder={CONV_SEARCH}
        icon="search"
        clearable
        bind:value={() => query, setQuery}
      />
    </div>
    <div class="filter">
      <span class="filter-name" id="mod-conversations-kind">{CONV_KIND_FILTER}</span>
      <div class="select">
        <LkSelect
          value={kind}
          options={kindOptions}
          labelledby="mod-conversations-kind"
          onchange={(value: KindFilter) => (filters.kind = value)}
        />
      </div>
    </div>
  </div>

  <ModTable
    list={shown}
    columns={3}
    minWidth="760px"
    errorText={CONV_LOAD_FAILED}
    emptyTitle={filtered ? NOTHING_FOUND : CONV_EMPTY}
    emptyBody={filtered ? NOTHING_FOUND_BODY : ''}
    footer={footerText(visible.length, kind === 'all' ? total : visible.length)}
  >
    {#snippet head()}
      <th>{COL_CONVERSATION}</th>
      <th>{COL_PARTICIPANTS}</th>
      <th>{COL_LAST_MESSAGE}</th>
    {/snippet}
    {#each visible as row (row.id)}
      {@const k = rowKind(row)}
      <tr>
        <td class="wrap">
          <span class="title-line">
            <span class="title" data-conv={row.id}>
              <LkButton variant="link" onclick={() => choose(row)}>{row.title}</LkButton>
            </span>
            {#if k.foreign}
              <ModBadge inv><Icon name="eye" size={14} />{FOREIGN_BADGE}</ModBadge>
            {/if}
            {#if k.archived}
              <ModBadge>{BADGE_ARCHIVED}</ModBadge>
            {/if}
          </span>
        </td>
        <td class="wrap">{participantsLabel(row.participants, row.restCount)}</td>
        <td class="nowrap">{lastMessageLabel(row.lastMessageAtUtc, formatDateTimeShort)}</td>
      </tr>
    {/each}
  </ModTable>
</div>

<style>
  .conversations {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-2);
    min-height: 0;
    min-width: 0;
  }

  .panel {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px 16px;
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
    color: var(--lk-text-2);
    font-size: 12px;
    font-weight: 600;
  }

  .select {
    min-width: 200px;
  }

  .wrap {
    overflow-wrap: anywhere;
  }

  .nowrap {
    white-space: nowrap;
  }

  .title-line {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
  }

  /* Длинное название переносится, а не растягивает таблицу. */
  .title :global(button) {
    height: auto;
    min-height: 32px;
    white-space: normal;
    text-align: left;
    overflow-wrap: anywhere;
  }
</style>
