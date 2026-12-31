<script lang="ts">
  // Plan 06-05: поиск + switch-bar статусов заявок + кнопка «Создать заявку».
  // По паттерну PrintersSearchAndTabs.svelte.
  // Plan 28-01 (D-05): switch-bar migrated to shared Tabs primitive (variant="underline"),
  // per ActsSearchAndTabs.svelte precedent — bespoke <button class="tab"> removed. StatusTab includes `null` ("Все") — Tabs requires a string key, so a
  // String()-adapter + `key === 'null'` round-trip is required (same pattern as
  // DeviceFilters.svelte).
  // Фаза 57 (D-12, UI-SPEC §8): поле поиска над вкладками. Пауза, секции и доступ - в сторе пакета.
  import Button from '@trackly/kit/components/Button.svelte';
  import Input from '@trackly/kit/components/Input.svelte';
  import Tabs from '@trackly/kit/components/Tabs.svelte';
  import {
    clearRequestSearch,
    REQUEST_SEARCH_MAX,
    requestSearch,
    searchRequests,
  } from '@trackly/requests/search.svelte';
  import type { RequestCountsDto, RequestFilter } from '../../bindings-phase6';
  import type { CurrentUser } from '$lib/stores/auth.svelte';

  interface Props {
    filter: RequestFilter;
    onFilterChange: (_f: RequestFilter) => void;
    onCreateClick: () => void;
    /** «Создать заявку» видна всем ролям; заявки на регистрацию AD ищет только Администратор. */
    identity: CurrentUser | null;
    /** Счётчик вкладки «В ремонте» (D-26); null до первой загрузки — счётчик не показывается. */
    statusCounts?: RequestCountsDto | null;
  }

  const {
    filter,
    onFilterChange,
    onCreateClick,
    identity: _identity,
    statusCounts = null,
  }: Props = $props();

  let query = $state('');

  // Поиск снимает не только поле: его очищают поданная заявка и смена пользователя.
  $effect(() => {
    if (!requestSearch.active) query = '';
  });

  function handleSearchInput(value: string) {
    // Флаг - только просьба: роль сервер проверяет сам (T-57-26-01).
    searchRequests(value, { includeAdRegister: _identity?.role === 'admin' });
  }

  function handleSearchKeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || query === '') return;
    e.preventDefault();
    query = '';
    clearRequestSearch();
  }

  // «Создать заявку» visible to all roles (REQ-01). identity accepted for future role-based use.
  const canCreate = $derived(_identity !== undefined);

  type StatusTab =
    | null
    | 'open'
    | 'in_progress'
    | 'in_repair'
    | 'completed'
    | 'rejected'
    | 'cancelled';

  interface Tab {
    key: StatusTab;
    label: string;
  }

  const TABS: Tab[] = [
    { key: null, label: 'Все' },
    { key: 'open', label: 'Созданные' },
    { key: 'in_progress', label: 'В работе' },
    { key: 'in_repair', label: 'В ремонте' },
    { key: 'completed', label: 'Выполненные' },
    { key: 'rejected', label: 'Отклонённые' },
    { key: 'cancelled', label: 'Отменённые' },
  ];

  function handleTabClick(key: StatusTab) {
    onFilterChange({ ...filter, status: key });
  }

  // identity is accepted for future role-based tab enhancements (RBAC enforced in backend).

  // String-key adapter — required because Tabs' contract is `Tab.key: string`, but
  // StatusTab includes `null` (for «Все»). Счётчик — только у «В ремонте» (D-26, UI-SPEC §11).
  const tabItems = $derived(
    TABS.map((t) => ({
      key: String(t.key),
      label: t.label,
      count: t.key === 'in_repair' && statusCounts ? statusCounts.inRepair : undefined,
      // Поиск идёт по всем статусам (DSN-05).
      disabled: requestSearch.active,
    })),
  );
</script>

<label for="requests-search-input" class="visually-hidden">Поиск по заявкам</label>
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="search" onkeydown={handleSearchKeydown}>
  <Input
    id="requests-search-input"
    type="search"
    bind:value={query}
    maxlength={REQUEST_SEARCH_MAX}
    autocomplete="off"
    oninput={handleSearchInput}
    placeholder="Номер, описание, устройство, автор или текст сообщения"
  >
    {#snippet iconLeft()}
      <svg
        width="16"
        height="16"
        viewBox="0 0 16 16"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
      >
        <circle cx="6.5" cy="6.5" r="4.5" stroke="currentColor" stroke-width="1.5" />
        <path d="M10 10L14 14" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
      </svg>
    {/snippet}
  </Input>
</div>

<div class="search-and-tabs">
  <Tabs
    variant="underline"
    tabs={tabItems}
    active={requestSearch.active ? 'null' : String(filter.status)}
    ariaLabel="Статус заявок"
    onchange={(key) => handleTabClick(key === 'null' ? null : (key as StatusTab))}
  />
  {#if canCreate}
    <Button variant="primary" onclick={onCreateClick}>Создать заявку</Button>
  {/if}
</div>

<style lang="scss">
  .search {
    margin-bottom: var(--tr-space-sm);
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }

  .search-and-tabs {
    display: flex;
    flex-direction: row;
    align-items: center;
    // Tabs replaces the old .tabs{flex:1} wrapper — space-between keeps the same
    // visual result (tabs left-aligned, «Создать заявку» pushed to the far right)
    // without reintroducing a bespoke flex-growing wrapper div around Tabs.
    justify-content: space-between;
    gap: var(--tr-space-md);
    margin-bottom: var(--tr-space-md);
    flex-wrap: wrap;
  }
</style>
