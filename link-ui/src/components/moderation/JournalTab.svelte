<script lang="ts">
  // Вкладка «Журнал» в Link (фаза 52, план 47; D-25, ADM-04, UI-SPEC §6, §13.9). Только чтение:
  // кнопок над записями, удаления, очистки и экспорта нет. Доступна без режима расследования.
  // Подпись «Кто» (в том числе «… (Link)») приходит с сервера в actorLabel; фильтр «Кто»
  // собирается по actorUserId, поэтому человек перечислен один раз при любых каналах.
  import LkInput from '@trackly/link-design/LkInput.svelte';
  import LkSelect from '@trackly/link-design/LkSelect.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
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
    COL_ACTION,
    COL_CONVERSATION,
    COL_WHEN,
    COL_WHO,
    FILTER_ALL,
    JOURNAL_EMPTY,
    JOURNAL_EMPTY_BODY,
    JOURNAL_LOAD_FAILED,
    NOTHING_FOUND,
    NOTHING_FOUND_BODY,
    REQUEST_DELETED_BADGE,
  } from '@trackly/chatmod/texts';
  import { moderation } from '../../lib/moderation.svelte';
  import { createPagedList } from '../../lib/pagedList.svelte';
  import ModBadge from './ModBadge.svelte';
  import ModTable from './ModTable.svelte';

  // Поиск и фильтры переживают смену вкладки и уход с экрана.
  const filters = moderation.filters.journal;
  const query = $derived(filters.query ?? '');
  const group = $derived((filters.group ?? 'all') as ActionGroup);
  const actor = $derived(filters.actor ?? 'all');
  const filtered = $derived(group !== 'all' || actor !== 'all' || query.trim() !== '');

  const known: ActorOption[] = [{ id: 'all', label: FILTER_ALL }];
  if (filters.actor && filters.actor !== 'all') {
    known.push({ id: filters.actor, label: filters.actorName });
  }
  let actors = $state<ActorOption[]>(known);

  const list = createPagedList<ModLogRowDto>({
    request: async (cursor, limit) => {
      const res = await modApi.logList({
        actionGroup: group === 'all' ? undefined : group,
        actorUserId: actor === 'all' ? undefined : Number(actor),
        conversationQuery: query.trim() === '' ? undefined : query.trim(),
        beforeId: cursor ?? undefined,
        limit,
      });
      return { rows: res.rows, next: res.nextBeforeId ?? null };
    },
    keyOf: (r) => r.id,
    onRows: (rows) => {
      actors = mergeActors(actors, rows);
    },
  });

  const groupOptions = ACTION_FILTER_OPTIONS.map((o) => ({ v: o.id, label: o.label }));
  const actorOptions = $derived(actors.map((a) => ({ v: a.id, label: a.label })));

  function setQuery(value: string): void {
    filters.query = value;
    list.search();
  }

  function pickGroup(value: ActionGroup): void {
    filters.group = value;
    list.reset();
  }

  function pickActor(value: string): void {
    filters.actor = value;
    filters.actorName = actors.find((a) => a.id === value)?.label ?? FILTER_ALL;
    list.reset();
  }
</script>

<div class="mod-tab" data-tab="journal">
  <div class="panel">
    <div class="search">
      <LkInput
        label={COL_CONVERSATION}
        placeholder={COL_CONVERSATION}
        icon="search"
        clearable
        bind:value={() => query, setQuery}
      />
    </div>
    <div class="filter">
      <span class="filter-name" id="mod-journal-action">{COL_ACTION}</span>
      <div class="select">
        <LkSelect
          value={group}
          options={groupOptions}
          labelledby="mod-journal-action"
          onchange={pickGroup}
        />
      </div>
    </div>
    <div class="filter">
      <span class="filter-name" id="mod-journal-actor">{COL_WHO}</span>
      <div class="select">
        <LkSelect
          value={actor}
          options={actorOptions}
          labelledby="mod-journal-actor"
          onchange={pickActor}
        />
      </div>
    </div>
  </div>

  <ModTable
    {list}
    columns={4}
    minWidth="760px"
    errorText={JOURNAL_LOAD_FAILED}
    emptyTitle={filtered ? NOTHING_FOUND : JOURNAL_EMPTY}
    emptyBody={filtered ? NOTHING_FOUND_BODY : JOURNAL_EMPTY_BODY}
    footer={footerText(list.rows.length, list.hasMore)}
  >
    {#snippet head()}
      <th>{COL_WHEN}</th>
      <th>{COL_WHO}</th>
      <th>{COL_ACTION}</th>
      <th>{COL_CONVERSATION}</th>
    {/snippet}
    {#each list.rows as row (row.id)}
      {@const v = formatJournalRow(row)}
      <tr>
        <td class="nowrap">{formatDateTimeShort(v.atUtc)}</td>
        <td class="wrap">{v.who}</td>
        <td class="wrap">
          <div>{v.action}</div>
          {#if v.secondLine}<div class="caption">{v.secondLine}</div>{/if}
        </td>
        <td class="wrap">
          <span class="title-line">
            <span>{v.conversation}</span>
            {#if v.requestDeleted}<ModBadge danger>{REQUEST_DELETED_BADGE}</ModBadge>{/if}
          </span>
        </td>
      </tr>
    {/each}
  </ModTable>
</div>

<style>
  .mod-tab {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-2);
    min-height: 0;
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

  .nowrap {
    white-space: nowrap;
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

  .caption {
    color: var(--lk-text-2);
    font-size: 12px;
  }
</style>
