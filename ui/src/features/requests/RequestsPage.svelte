<script lang="ts">
  // Plan 06-05: корневой компонент раздела «Заявки».
  // Роль-зависимая логика: сотрудник видит только свои заявки; специалист/admin — все.
  // WS push: specialist/admin получают toast о новой заявке через onWsEvent(new_request).
  // По паттерну PrintersPage.svelte.
  import { onMount, tick, untrack } from 'svelte';
  import { router } from 'svelte-spa-router';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { authStore } from '$lib/stores/auth.svelte';
  import { connectWs, onWsEvent, onWsResync } from '@trackly/transport/ws';
  import { apiCall } from '@trackly/transport/client';
  import { parseAppError } from '@trackly/transport/errors';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import PageBody from '$lib/components/PageBody.svelte';
  import RequestsMasterDetail from './RequestsMasterDetail.svelte';
  import RequestsSearchAndTabs from './RequestsSearchAndTabs.svelte';
  import RequestsList from './RequestsList.svelte';
  import RequestSearchResults from './RequestSearchResults.svelte';
  import RequestDetail from './RequestDetail.svelte';
  import RequestFormModal from './RequestFormModal.svelte';
  import StatWidget from '../dashboard/StatWidget.svelte';
  import { requests } from '@trackly/requests/api';
  import { setTab, tabStore } from '@trackly/requests/chat/tabStore.svelte';
  import { requestTypeLabel } from '@trackly/requests/labels';
  import { clearRequestSearch, requestSearch } from '@trackly/requests/search.svelte';
  import { parseRequestTarget } from '@trackly/requests/requestTarget';
  import {
    handleAccessEvent,
    selectedErrorAction,
    type SelectedLoadMode,
  } from '@trackly/requests/requestsAccess';
  import { refreshSessionAccess } from '$lib/stores/sessionAccess';
  import { requestToastAllowed } from './requestToastPrefs.svelte';
  import type { RequestCountsDto, RequestDto, RequestFilter, WsEvent } from '../../bindings-phase6';
  import type { DashboardWidgetDto } from '../../bindings';

  let items = $state<RequestDto[]>([]);
  let listLoading = $state(false);
  let selectedId = $state<number | null>(null);
  let selectedRequest = $state<RequestDto | null>(null);
  let detailLoading = $state(false);
  let formModalOpen = $state(false);
  // D-26: счётчики вкладок; null до первой загрузки (счётчик не показываем, не 0).
  let statusCounts = $state<RequestCountsDto | null>(null);

  // D-GATE-03: «Мои заявки» summary card data (employee-scoped dashboard_get_all_widgets
  // branch built in 10-03) — fetched only for the employee role, see isEmployee effect below.
  let dashboardWidget: DashboardWidgetDto | null = $state(null);
  let dashboardLoading = $state(true);
  let dashboardError: string | null = $state(null);

  const identity = $derived(authStore.user);

  // Поколения запросов: поздний ответ не должен вернуть закрытую карточку или строку.
  let listGeneration = 0;
  let detailGeneration = 0;
  let disposed = false;

  // Role-based filter: employees see only their own requests (D-RBAC-02).
  // Backend enforces this — UI passes requestedByUserId for employee role.
  const baseFilter = $derived<RequestFilter>({
    status: null,
    requestType: null,
    assignedToUserId: null,
    requestedByUserId: identity?.role === 'employee' ? (identity?.id ?? null) : null,
  });

  let filter = $state<RequestFilter>({
    status: null,
    requestType: null,
    assignedToUserId: null,
    requestedByUserId: null,
  });

  // Sync filter with role-based baseFilter when identity changes.
  $effect(() => {
    filter = { ...baseFilter };
  });

  // Reload list when filter changes.
  $effect(() => {
    void filter;
    void refresh();
  });

  // Ссылка `#/requests?id=N` (отчёт «Ремонты», «Открыть заявку №…») открывает
  // карточку заявки. Эффект читает только querystring и пишет selectedId.
  $effect(() => {
    // n в ссылке игнорируется: он нужен только, чтобы hashchange срабатывал каждый раз.
    const { requestId, tab, seq } = parseRequestTarget(router.querystring);
    untrack(() => {
      if (tab !== null) setTab(tab);
      if (requestId !== null) selectedId = requestId;
      void setChatJump(requestId, seq);
    });
  });

  // Сообщение из ссылки: карточка получает его один раз на переход.
  let chatJump = $state.raw<{ requestId: number; seq: number } | null>(null);
  let chatJumpToken = 0;

  async function setChatJump(requestId: number | null, seq: number | null) {
    const mine = ++chatJumpToken;
    chatJump = null;
    if (requestId === null || seq === null) return;
    // Тот же номер второй раз чат заметит, только если между ними увидел null.
    await tick();
    if (mine === chatJumpToken) chatJump = { requestId, seq };
  }

  // Ушли с вкладки или к другой заявке: при возвращении прежний переход не повторяется.
  $effect(() => {
    const away =
      tabStore.active !== 'chat' || (chatJump !== null && chatJump.requestId !== selectedId);
    if (away) untrack(() => void setChatJump(null, null));
  });

  // Load detail when selectedId changes.
  $effect(() => {
    const id = selectedId;
    if (id === null) {
      untrack(clearDetail);
      return;
    }
    untrack(() => loadSelected(id, 'load'));
  });

  function clearDetail() {
    detailGeneration++;
    selectedRequest = null;
    detailLoading = false;
  }

  function closeSelected() {
    selectedId = null;
    clearDetail();
  }

  // Единственное чтение выбранной заявки. silent — фоновое перечитывание по доступу
  // и ресинку: без спиннера, чтобы не пересоздавать чат и не терять ввод.
  function loadSelected(id: number, mode: SelectedLoadMode, silent = false) {
    if (disposed) return;
    const generation = ++detailGeneration;
    const current = () => generation === detailGeneration && selectedId === id;
    // Открытый чат не пересоздаётся: иначе закрытие заявки унесло бы набранный текст без
    // предупреждения, а лента теряла бы место (UI-SPEC §7.2).
    const keepChat = tabStore.active === 'chat' && selectedRequest?.id === id;
    if (!silent && !keepChat) detailLoading = true;
    requests
      .get(id)
      .then((dto) => {
        if (current()) selectedRequest = dto;
      })
      .catch((e: unknown) => handleSelectedLoadError(e, mode, current()))
      .finally(() => {
        if (generation === detailGeneration) detailLoading = false;
      });
  }

  // D-40, D-05: заявка выбранной карточки исчезла или стала недоступна. Вместо сырого
  // отказа снимаем выбор, обновляем список и счётчики (решения — requestsAccess.ts).
  // 'load' — загрузка выбранной заявки (тост и для прочих ошибок), 'transition' — повторное
  // чтение после действия, 'ws' — по событию (без тостов).
  function handleSelectedLoadError(e: unknown, mode: SelectedLoadMode, current: boolean) {
    if (!current) return;
    const action = selectedErrorAction(parseAppError(e).code, mode);
    if (action.close) {
      closeSelected();
      if (action.refresh) void refresh();
      if (action.toast) pushToast('info', action.toast);
      return;
    }
    if (mode === 'ws') return;
    selectedRequest = null;
    if (mode === 'load') {
      const msg =
        e && typeof e === 'object' && 'message' in e
          ? String((e as { message: unknown }).message)
          : 'Не удалось загрузить данные заявки';
      pushToast('error', msg);
    }
  }

  async function refresh() {
    if (disposed) return;
    const generation = ++listGeneration;
    listLoading = true;
    try {
      const resp = await requests.list(filter, { offset: 0, limit: 100 });
      if (generation !== listGeneration) return;
      items = resp.items;
      void loadCounts();
    } catch (e: unknown) {
      if (generation !== listGeneration) return;
      const msg =
        e && typeof e === 'object' && 'message' in e
          ? String((e as { message: unknown }).message)
          : 'Не удалось загрузить заявки';
      pushToast('error', msg);
    } finally {
      if (generation === listGeneration) listLoading = false;
    }
  }

  async function loadCounts() {
    try {
      statusCounts = await requests.statusCounts();
    } catch {
      // Non-fatal: счётчик остаётся прежним.
    }
  }

  /** Свою заявку подавший и так видит; прежний сервер подавшего не называет. */
  async function announceNew(event: Extract<WsEvent, { type: 'new_request' }>) {
    if (event.requestedByUserId != null && event.requestedByUserId === identity?.id) return;
    if (!(await requestToastAllowed('created', event.requestId))) return;
    pushToast(
      'info',
      `Новая заявка: ${requestTypeLabel(event.requestType)} от ${event.requesterName}`,
    );
  }

  function handleWsEvent(event: WsEvent) {
    const role = identity?.role;
    if (event.type === 'new_request' && (role === 'admin' || role === 'manager')) {
      void announceNew(event);
      void refresh();
      void loadCounts();
    } else if (event.type === 'request_status_changed') {
      // Refresh list for anyone.
      void refresh();
      void loadCounts();
      // Also refresh selected request detail if it's the one changed.
      if (selectedId === event.requestId) loadSelected(event.requestId, 'ws');
    }
    void handleAccessEvent(event, {
      selectedId: () => selectedId,
      role: () => authStore.user?.role ?? null,
      refreshSession: refreshSessionAccess,
      refreshAll,
      reloadSelected: (id) => loadSelected(id, 'ws', true),
      close: closeSelected,
    });
  }

  // Всё, что на странице зависит от доступа: список, счётчики, сводка сотрудника.
  function refreshAll() {
    if (disposed) return;
    void refresh();
    void loadCounts();
    if (authStore.user?.role === 'employee') loadDashboard();
  }

  onMount(() => {
    void refresh();
    // Connect WS for real-time notifications.
    let unlisten: (() => void) | undefined;
    connectWs()
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {
        // WS connection is non-fatal.
      });
    const unsubscribe = onWsEvent(handleWsEvent);
    // D-08: после обрыва перечитываем список и счётчики (фильтры/страница сохраняются).
    const unsubscribeResync = onWsResync(() => {
      refreshAll();
      // Событие о доступе могло потеряться: перечитываем и выбранную заявку.
      if (selectedId !== null) loadSelected(selectedId, 'ws', true);
    });
    return () => {
      disposed = true;
      clearRequestSearch();
      listGeneration++;
      detailGeneration++;
      unsubscribe();
      unsubscribeResync();
      unlisten?.();
    };
  });

  function handleStatusFilterChange(f: RequestFilter) {
    filter = { ...f, requestedByUserId: baseFilter.requestedByUserId };
    selectedId = null;
  }

  /** Находка - снимок на момент ответа; здесь статус свежее. */
  function freshRequest(id: number): RequestDto | undefined {
    return selectedRequest?.id === id ? selectedRequest : items.find((r) => r.id === id);
  }

  function handleTransition() {
    void refresh();
    // Re-fetch the detail if a request is selected.
    if (selectedId !== null) loadSelected(selectedId, 'transition');
  }

  const isEmployee = $derived(identity?.role === 'employee');

  // D-GATE-03: fetch the employee-scoped dashboard summary once, only for employees.
  // period: null per UI-SPEC — the card shows an all-time total, not a month-scoped period.
  $effect(() => {
    if (!isEmployee) return;
    dashboardLoading = true;
    untrack(loadDashboard);
  });

  function loadDashboard() {
    apiCall<DashboardWidgetDto>('dashboard_get_all_widgets', { period: null })
      .then((dto) => {
        dashboardWidget = dto;
        dashboardError = null;
      })
      .catch(() => {
        dashboardError = 'Не удалось загрузить сводку';
      })
      .finally(() => {
        dashboardLoading = false;
      });
  }

  const emptyConfig = $derived(
    filter.status === 'in_repair'
      ? {
          heading: 'Нет заявок в ремонте',
          body: 'Здесь появятся заявки, по которым устройство передано в сервис.',
          actionLabel: null as string | null,
          onAction: undefined as (() => void) | undefined,
        }
      : filter.status !== null
        ? {
            heading: 'Ничего не найдено',
            body: 'Попробуйте изменить фильтр статуса.',
            actionLabel: null as string | null,
            onAction: undefined as (() => void) | undefined,
          }
        : isEmployee
          ? {
              heading: 'У вас пока нет заявок',
              body: 'Создайте заявку — выберите тип и опишите проблему.',
              actionLabel: 'Создать заявку',
              onAction: () => (formModalOpen = true),
            }
          : {
              heading: 'Заявок пока нет',
              body: 'Новые заявки от сотрудников появятся здесь.',
              actionLabel: null as string | null,
              onAction: undefined as (() => void) | undefined,
            },
  );
</script>

<div class="requests-page">
  <PageHeader title="Заявки" />

  <PageBody>
    {#if isEmployee}
      <!-- Заявка открыта: сводка в одну строку, высота нужна карточке и чату. -->
      <div class="employee-summary" class:compact={selectedId !== null}>
        <StatWidget
          id="my-requests"
          compact={selectedId !== null}
          title="Мои заявки"
          mainNumber={dashboardWidget
            ? dashboardWidget.request_counts_open + dashboardWidget.request_counts_in_progress
            : null}
          mainLabel="активных заявок"
          breakdown={dashboardWidget
            ? [
                { label: 'Новые', count: dashboardWidget.request_counts_open },
                { label: 'В работе', count: dashboardWidget.request_counts_in_progress },
                { label: 'Выполнено', count: dashboardWidget.request_counts_completed },
              ]
            : []}
          loading={dashboardLoading}
          error={dashboardError}
        />
      </div>
    {/if}

    <RequestsSearchAndTabs
      {filter}
      onFilterChange={handleStatusFilterChange}
      onCreateClick={() => (formModalOpen = true)}
      {identity}
      {statusCounts}
    />

    <RequestsMasterDetail>
      {#snippet master()}
        {#if requestSearch.active}
          <RequestSearchResults {selectedId} fresh={freshRequest} />
        {:else}
          <RequestsList
            {items}
            loading={listLoading}
            {selectedId}
            {emptyConfig}
            onSelect={(id) => (selectedId = id)}
          />
        {/if}
      {/snippet}
      {#snippet detail()}
        <RequestDetail
          request={selectedRequest}
          loading={detailLoading}
          {identity}
          onTransition={handleTransition}
          onOpenRequest={(id) => (selectedId = id)}
          jumpSeq={chatJump !== null && chatJump.requestId === selectedRequest?.id
            ? chatJump.seq
            : null}
        />
      {/snippet}
    </RequestsMasterDetail>
  </PageBody>
</div>

<RequestFormModal
  open={formModalOpen}
  onClose={() => (formModalOpen = false)}
  onSuccess={(created) => {
    formModalOpen = false;
    // Среди находок её не видно.
    clearRequestSearch();
    // D-37: созданная заявка становится выбранной; если текущая вкладка статуса её
    // не содержит — «Все». Фильтр меняем присваиванием (handleStatusFilterChange
    // сбросил бы выбор).
    if (filter.status !== null && filter.status !== created.status) {
      filter = { ...filter, status: null };
    }
    if (selectedId === created.id) {
      handleTransition();
    } else {
      selectedId = created.id;
      void refresh();
    }
  }}
/>

<style lang="scss">
  .requests-page {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .employee-summary {
    margin-bottom: var(--tr-space-xl);

    &.compact {
      margin-bottom: var(--tr-space-md);
    }
  }
</style>
