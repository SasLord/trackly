<script lang="ts">
  // Подвкладка «Комнаты» (фаза 52, план 19; ADM-06, D-15, D-16, UI-SPEC §4, §7): таблица
  // комнат, «Назначить Автора», «Архивировать», «Вернуть из архива». Операции с комнатами от
  // режима расследования не зависят. Сервер остаётся арбитром: AUTHOR_REQUIRED при возврате
  // открывает окно выбора Автора, а не показывает ошибку. Модалки живут на уровне вкладки,
  // не внутри <td> (Modal наследует white-space и text-align ячейки).
  // 55.1 (ROOM-04): у комнаты «для всех» бейдж «Для всех»; у обычной активной - пункт
  // «Открыть для всех» с подтверждением (действие необратимо).
  import { onDestroy, onMount } from 'svelte';
  import ActionMenu from '@trackly/kit/components/ActionMenu.svelte';
  import Badge from '@trackly/kit/components/Badge.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Dropdown from '@trackly/kit/components/Dropdown.svelte';
  import Input from '@trackly/kit/components/Input.svelte';
  import Modal from '@trackly/kit/components/Modal.svelte';
  import TableRow from '@trackly/kit/components/TableRow.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { onWsResync } from '@trackly/transport/ws';
  import { isEveryone } from '@trackly/chat/policies/kinds';
  import Table from '$lib/components/Table.svelte';
  import AssignAuthorModal from './AssignAuthorModal.svelte';
  import { modApi, type ModRoomRowDto } from '@trackly/chatmod/modApi';
  import {
    ARCHIVE_LABEL,
    footerText,
    isAuthorRequired,
    isStateConflict,
    menuItemsFor,
    needsAuthorOnUnarchive,
    OPEN_TO_ALL_LABEL,
    PAGE_SIZE,
    sortRooms,
    stateLabel,
    stateParam,
    STATE_FILTERS,
    type RoomAction,
    type RoomStateFilter,
  } from '@trackly/chatmod/roomsView';
  import {
    CANCEL_BUTTON,
    LOADING_MORE,
    LOAD_MORE_FAILED,
    NOTHING_FOUND,
    NOTHING_FOUND_BODY,
    FILTER_ALL,
    COL_ACTIONS,
    COL_AUTHOR,
    ROOMS_SEARCH,
    ROOMS_STATE_FILTER,
    COL_ROOM,
    COL_MEMBER_COUNT,
    COL_STATE,
    ROOMS_LOAD_FAILED,
    ROOMS_EMPTY,
    ROOMS_EMPTY_BODY,
    NO_AUTHOR_BADGE,
    roomActionsLabel,
    ARCHIVE_CONFIRM_TITLE,
    archiveConfirmText,
    TOAST_ARCHIVED,
    TOAST_ARCHIVE_FAILED,
    TOAST_UNARCHIVED,
    TOAST_UNARCHIVE_FAILED,
    TOAST_ROOM_CHANGED,
    BADGE_EVERYONE,
    OPEN_TO_ALL_CONFIRM_TITLE,
    openToAllConfirmText,
    TOAST_OPENED_TO_ALL,
    TOAST_OPEN_TO_ALL_FAILED,
  } from '@trackly/chatmod/texts';
  import { TEXT_RETRY } from '@trackly/chatmod/foreignFeedView';

  const SEARCH_DELAY_MS = 250;

  let rows = $state<ModRoomRowDto[]>([]);
  let total = $state(0);
  let query = $state('');
  let filter = $state<RoomStateFilter>('all');
  let loading = $state(true);
  let firstError = $state(false);
  let loadingMore = $state(false);
  let moreError = $state(false);

  let loadSeq = 0;
  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  const menus: Record<number, ReturnType<typeof ActionMenu> | undefined> = {};

  const filtered = $derived(query.trim() !== '' || filter !== 'all');
  const filterLabel = $derived(STATE_FILTERS.find((f) => f.value === filter)?.label ?? FILTER_ALL);
  const visible = $derived(sortRooms(rows));

  function request(offset: number, limit: number) {
    return {
      query: query.trim() === '' ? undefined : query.trim(),
      state: stateParam(filter),
      offset,
      limit,
    };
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
    const limit = opts.keepDepth ? Math.min(200, Math.max(PAGE_SIZE, rows.length)) : PAGE_SIZE;
    try {
      const res = await modApi.roomsList(request(0, limit));
      if (my !== loadSeq) return;
      rows = res.rows;
      total = res.total;
    } catch {
      if (my !== loadSeq) return;
      if (opts.skeleton || rows.length === 0) firstError = true;
    } finally {
      if (my === loadSeq) loading = false;
    }
  }

  async function loadMore() {
    if (loading || loadingMore || moreError || firstError || rows.length >= total) return;
    const my = ++loadSeq;
    loadingMore = true;
    try {
      const res = await modApi.roomsList(request(rows.length, PAGE_SIZE));
      if (my !== loadSeq) return;
      const have = new Set(rows.map((r) => r.conversationId));
      rows = [...rows, ...res.rows.filter((r) => !have.has(r.conversationId))];
      total = res.total;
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

  function pickFilter(v: RoomStateFilter) {
    if (v === filter) return;
    filter = v;
    void load({ skeleton: true });
  }

  function onRowContextMenu(e: MouseEvent, id: number) {
    e.preventDefault();
    menus[id]?.openAt(e.clientX, e.clientY);
  }

  // ---- действия ----

  let picker = $state<{ mode: 'assign' | 'unarchive'; room: ModRoomRowDto } | null>(null);
  let archiveTarget = $state<ModRoomRowDto | null>(null);
  let archiving = $state(false);
  let unarchivingId = $state<number | null>(null);
  let openAllTarget = $state<ModRoomRowDto | null>(null);
  let openingAll = $state(false);

  function refreshAfterConflict() {
    pushToast('info', TOAST_ROOM_CHANGED);
    void load({ skeleton: false, keepDepth: true });
  }

  async function unarchive(room: ModRoomRowDto) {
    if (unarchivingId !== null) return;
    // Без действующего Автора выбор обязателен: окно открывается сразу (D-16, Q5).
    if (needsAuthorOnUnarchive(room)) {
      picker = { mode: 'unarchive', room };
      return;
    }
    unarchivingId = room.conversationId;
    try {
      await modApi.roomUnarchive(room.conversationId);
      pushToast('success', TOAST_UNARCHIVED);
      void load({ skeleton: false, keepDepth: true });
    } catch (e) {
      if (isAuthorRequired(e)) picker = { mode: 'unarchive', room };
      else if (isStateConflict(e)) refreshAfterConflict();
      else pushToast('error', TOAST_UNARCHIVE_FAILED);
    } finally {
      unarchivingId = null;
    }
  }

  async function confirmArchive() {
    const room = archiveTarget;
    if (!room || archiving) return;
    archiving = true;
    try {
      await modApi.roomArchive(room.conversationId);
      archiveTarget = null;
      pushToast('success', TOAST_ARCHIVED);
      void load({ skeleton: false, keepDepth: true });
    } catch (e) {
      if (isStateConflict(e)) {
        archiveTarget = null;
        refreshAfterConflict();
      } else {
        pushToast('error', TOAST_ARCHIVE_FAILED);
      }
    } finally {
      archiving = false;
    }
  }

  async function confirmOpenToAll() {
    const room = openAllTarget;
    if (!room || openingAll) return;
    openingAll = true;
    try {
      await modApi.roomOpenToAll(room.conversationId);
      openAllTarget = null;
      pushToast('success', TOAST_OPENED_TO_ALL);
      void load({ skeleton: false, keepDepth: true });
    } catch (e) {
      openAllTarget = null;
      if (isStateConflict(e)) refreshAfterConflict();
      else pushToast('error', TOAST_OPEN_TO_ALL_FAILED);
    } finally {
      openingAll = false;
    }
  }

  function run(room: ModRoomRowDto, action: RoomAction) {
    if (action === 'assign') picker = { mode: 'assign', room };
    else if (action === 'archive') archiveTarget = room;
    else if (action === 'openToAll') openAllTarget = room;
    else void unarchive(room);
  }

  function pickerDone() {
    picker = null;
    void load({ skeleton: false, keepDepth: true });
  }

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

  const noExpand = (): never[] => [];
</script>

{#snippet head()}
  <th>{COL_ROOM}</th>
  <th>{COL_AUTHOR}</th>
  <th>{COL_MEMBER_COUNT}</th>
  <th>{COL_STATE}</th>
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
    {footerText(rows.length, total)}
  {/if}
{/snippet}

<div class="rooms-tab" data-mod-sub="rooms">
  <div class="panel">
    <label class="sr-only" for="mod-rooms-search">{ROOMS_SEARCH}</label>
    <div class="search">
      <Input
        id="mod-rooms-search"
        type="search"
        placeholder={ROOMS_SEARCH}
        bind:value={query}
        oninput={onQueryInput}
      />
    </div>
    <div class="filter">
      <span class="filter-name">{ROOMS_STATE_FILTER}</span>
      <div class="filter-dropdown">
        <Dropdown
          variant="select"
          flat={true}
          searchable={false}
          value={filterLabel}
          placeholder={FILTER_ALL}
          loading={false}
          groups={[...STATE_FILTERS]}
          getGroupId={(o) => o.value}
          getGroupName={(o) => o.label}
          getGroupCount={() => 0}
          isGroupExpandable={() => false}
          isGroupSelected={(o) => o.value === filter}
          onExpandGroup={noExpand}
          getMemberId={(o: never) => o}
          getMemberName={(o: never) => o}
          onSearch={() => {}}
          onPickGroup={(o) => pickFilter(o.value)}
          onPickMember={() => {}}
        />
      </div>
    </div>
  </div>

  {#if firstError}
    <div class="error-block" role="alert">
      <p class="error-text">{ROOMS_LOAD_FAILED}</p>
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
        emptyTitle={filtered ? NOTHING_FOUND : ROOMS_EMPTY}
        emptyBody={filtered ? NOTHING_FOUND_BODY : ROOMS_EMPTY_BODY}
        minWidth="680px"
        fillHeight
        onNearEnd={() => void loadMore()}
        footer={loading || rows.length === 0 ? undefined : footer}
      >
        {#each visible as room (room.conversationId)}
          <TableRow oncontextmenu={(e: MouseEvent) => onRowContextMenu(e, room.conversationId)}>
            <td class="wrap">
              <span class="title-line">
                <span>{room.title}</span>
                {#if isEveryone(room.kind)}
                  <Badge variant="default" size="sm">{BADGE_EVERYONE}</Badge>
                {/if}
              </span>
            </td>
            <td class="wrap">
              {#if room.noAuthor}
                <Badge variant="warning">{NO_AUTHOR_BADGE}</Badge>
              {:else}
                {room.authorName ?? ''}
              {/if}
            </td>
            <td>{room.activeMembers}</td>
            <td>
              <Badge variant={room.archived ? 'default' : 'success'}>{stateLabel(room)}</Badge>
            </td>
            <td class="actions">
              <ActionMenu
                variant="ghost-sm"
                label={roomActionsLabel(room.title)}
                bind:this={menus[room.conversationId]}
              >
                {#each menuItemsFor(room) as item (item.key)}
                  <button
                    type="button"
                    role="menuitem"
                    class:menu-danger={item.danger}
                    onclick={() => run(room, item.key)}
                  >
                    {item.label}
                  </button>
                {/each}
              </ActionMenu>
            </td>
          </TableRow>
        {/each}
      </Table>
    </div>
  {/if}
</div>

<Modal
  open={archiveTarget !== null}
  title={ARCHIVE_CONFIRM_TITLE}
  size="md"
  initialFocus=".archive-cancel button"
  onClose={() => {
    if (!archiving) archiveTarget = null;
  }}
>
  <p class="confirm-body">
    {archiveConfirmText(archiveTarget?.title ?? '')}
  </p>
  {#snippet footer()}
    <span class="archive-cancel">
      <Button variant="secondary" disabled={archiving} onclick={() => (archiveTarget = null)}>
        {CANCEL_BUTTON}
      </Button>
    </span>
    <Button variant="destructive" loading={archiving} onclick={() => void confirmArchive()}>
      {ARCHIVE_LABEL}
    </Button>
  {/snippet}
</Modal>

<Modal
  open={openAllTarget !== null}
  title={OPEN_TO_ALL_CONFIRM_TITLE}
  size="md"
  initialFocus=".open-all-cancel button"
  onClose={() => {
    if (!openingAll) openAllTarget = null;
  }}
>
  <p class="confirm-body">
    {openToAllConfirmText(openAllTarget?.title ?? '')}
  </p>
  {#snippet footer()}
    <span class="open-all-cancel">
      <Button variant="secondary" disabled={openingAll} onclick={() => (openAllTarget = null)}>
        {CANCEL_BUTTON}
      </Button>
    </span>
    <Button variant="destructive" loading={openingAll} onclick={() => void confirmOpenToAll()}>
      {OPEN_TO_ALL_LABEL}
    </Button>
  {/snippet}
</Modal>

{#if picker}
  <AssignAuthorModal
    mode={picker.mode}
    room={picker.room}
    onClose={() => (picker = null)}
    onDone={pickerDone}
  />
{/if}

<style lang="scss">
  .rooms-tab {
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

  .wrap {
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .actions {
    text-align: right;
  }

  .title-line {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
  }

  .menu-danger {
    color: var(--tr-danger-text);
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
