<script lang="ts">
  // Вкладка «Комнаты» в Link (фаза 52, план 48; D-25, ADM-06, UI-SPEC §4, §13.4, §13.7, §13.8).
  // Тот же объём и тексты, что в Trackly: таблица, меню строки, «Назначить Автора»,
  // «Архивировать», «Вернуть из архива». Режима расследования операции не требуют. Арбитр —
  // сервер: AUTHOR_REQUIRED открывает окно выбора, ролевой 403 закрывает экран (chatHost).
  // 55.1 (ROOM-04): бейдж «Для всех» и пункт «Открыть для всех» с подтверждением, как в Trackly.
  import { tick } from 'svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkConfirm from '@trackly/link-design/LkConfirm.svelte';
  import LkInput from '@trackly/link-design/LkInput.svelte';
  import LkMenu from '@trackly/link-design/LkMenu.svelte';
  import LkSelect from '@trackly/link-design/LkSelect.svelte';
  import { showChatToast } from '@trackly/chat/toast.svelte';
  import { isEveryone } from '@trackly/chat/policies/kinds';
  import { modApi, type ModRoomRowDto, type ModRoomsListResponse } from '@trackly/chatmod/modApi';
  import {
    ARCHIVE_LABEL,
    footerText,
    isAuthorRequired,
    isStateConflict,
    menuItemsFor,
    needsAuthorOnUnarchive,
    OPEN_TO_ALL_LABEL,
    sortRooms,
    stateLabel,
    stateParam,
    STATE_FILTERS,
    type RoomStateFilter,
  } from '@trackly/chatmod/roomsView';
  import {
    ARCHIVE_CONFIRM_TITLE,
    archiveConfirmText,
    COL_ACTIONS,
    COL_AUTHOR,
    COL_MEMBER_COUNT,
    COL_ROOM,
    COL_STATE,
    NO_AUTHOR_BADGE,
    NOTHING_FOUND,
    NOTHING_FOUND_BODY,
    roomActionsLabel,
    ROOMS_EMPTY,
    ROOMS_EMPTY_BODY,
    ROOMS_LOAD_FAILED,
    ROOMS_SEARCH,
    ROOMS_STATE_FILTER,
    TOAST_ARCHIVE_FAILED,
    TOAST_ARCHIVED,
    TOAST_ROOM_CHANGED,
    TOAST_UNARCHIVE_FAILED,
    TOAST_UNARCHIVED,
    BADGE_EVERYONE,
    OPEN_TO_ALL_CONFIRM_TITLE,
    openToAllConfirmText,
    TOAST_OPENED_TO_ALL,
    TOAST_OPEN_TO_ALL_FAILED,
  } from '@trackly/chatmod/texts';
  import { moderation } from '../../lib/moderation.svelte';
  import { createPagedList } from '../../lib/pagedList.svelte';
  import AssignAuthorModal from './AssignAuthorModal.svelte';
  import ModBadge from './ModBadge.svelte';
  import ModTable from './ModTable.svelte';

  const SEARCH_ID = 'mod-rooms-search';

  // Поиск и фильтр переживают смену вкладки и уход с экрана.
  const filters = moderation.filters.rooms;
  const query = $derived(filters.query ?? '');
  const filter = $derived((filters.state ?? 'all') as RoomStateFilter);
  const filtered = $derived(query.trim() !== '' || filter !== 'all');
  const offline = $derived(moderation.offline);

  // total принадлежит конкретному ответу: устаревший ответ список не принимает.
  const totals = new WeakMap<ModRoomRowDto[], number>();
  let total = $state(0);

  const list = createPagedList<ModRoomRowDto>({
    request: async (cursor, limit) => {
      const offset = cursor ?? 0;
      const res: ModRoomsListResponse = await modApi.roomsList({
        query: query.trim() === '' ? undefined : query.trim(),
        state: stateParam(filter),
        offset,
        limit,
      });
      totals.set(res.rows, res.total);
      const end = offset + res.rows.length;
      return { rows: res.rows, next: res.rows.length > 0 && end < res.total ? end : null };
    },
    keyOf: (r) => r.conversationId,
    onRows: (rows) => {
      total = totals.get(rows) ?? total;
    },
  });

  const visible = $derived(sortRooms(list.rows));
  const filterOptions = STATE_FILTERS.map((f) => ({ v: f.value, label: f.label }));

  function setQuery(value: string): void {
    filters.query = value;
    list.search();
  }

  function pickFilter(value: RoomStateFilter): void {
    filters.state = value;
    list.reset();
  }

  // ---- меню строки ----

  let root = $state<HTMLElement | null>(null);
  let menu = $state<{ room: ModRoomRowDto; anchor: HTMLElement | { x: number; y: number } } | null>(
    null,
  );
  let picker = $state<{ mode: 'assign' | 'unarchive'; room: ModRoomRowDto } | null>(null);
  let archiveTarget = $state<ModRoomRowDto | null>(null);
  let unarchivingId = $state<number | null>(null);
  let openAllTarget = $state<ModRoomRowDto | null>(null);

  function triggerOf(id: number): HTMLElement | null {
    return root?.querySelector<HTMLElement>(`[data-menu="${id}"] button`) ?? null;
  }

  function openMenu(room: ModRoomRowDto, anchor: HTMLElement | { x: number; y: number }): void {
    if (offline) return;
    menu = { room, anchor };
  }

  function onRowContextMenu(e: MouseEvent, room: ModRoomRowDto): void {
    e.preventDefault();
    openMenu(room, { x: e.clientX, y: e.clientY });
  }

  function run(id: string): void {
    const room = menu?.room;
    menu = null;
    if (!room || offline) return;
    // Окно вернёт фокус тому, кто был в фокусе при открытии, — кнопке меню этой строки.
    triggerOf(room.conversationId)?.focus();
    if (id === 'assign') picker = { mode: 'assign', room };
    else if (id === 'archive') archiveTarget = room;
    else if (id === 'openToAll') openAllTarget = room;
    else void unarchive(room);
  }

  // ---- действия ----

  /** Перечитать список; фокус — кнопке строки, а если строка ушла из выборки, полю поиска. */
  async function reread(id: number): Promise<void> {
    await list.refresh();
    await tick();
    const active = document.activeElement;
    if (active && active !== document.body && root?.contains(active)) return;
    (triggerOf(id) ?? document.getElementById(SEARCH_ID))?.focus();
  }

  function refreshAfterConflict(id: number): void {
    showChatToast('info', TOAST_ROOM_CHANGED);
    void reread(id);
  }

  async function unarchive(room: ModRoomRowDto): Promise<void> {
    if (unarchivingId !== null || offline) return;
    // Без действующего Автора выбор обязателен: окно открывается сразу (D-16, Q5).
    if (needsAuthorOnUnarchive(room)) {
      picker = { mode: 'unarchive', room };
      return;
    }
    unarchivingId = room.conversationId;
    try {
      await modApi.roomUnarchive(room.conversationId);
      showChatToast('info', TOAST_UNARCHIVED);
      void reread(room.conversationId);
    } catch (e) {
      // Права отозваны: тост уже показал chatHost, экран закрывается.
      if (!moderation.canModerate) return;
      if (isAuthorRequired(e)) picker = { mode: 'unarchive', room };
      else if (isStateConflict(e)) refreshAfterConflict(room.conversationId);
      else showChatToast('error', TOAST_UNARCHIVE_FAILED);
    } finally {
      unarchivingId = null;
    }
  }

  async function confirmArchive(): Promise<void> {
    const room = archiveTarget;
    if (!room || offline) return;
    try {
      await modApi.roomArchive(room.conversationId);
      archiveTarget = null;
      showChatToast('info', TOAST_ARCHIVED);
      void reread(room.conversationId);
    } catch (e) {
      if (!moderation.canModerate) return;
      if (isStateConflict(e)) {
        archiveTarget = null;
        refreshAfterConflict(room.conversationId);
      } else {
        showChatToast('error', TOAST_ARCHIVE_FAILED);
      }
    }
  }

  async function confirmOpenToAll(): Promise<void> {
    const room = openAllTarget;
    if (!room || offline) return;
    try {
      await modApi.roomOpenToAll(room.conversationId);
      openAllTarget = null;
      showChatToast('info', TOAST_OPENED_TO_ALL);
      void reread(room.conversationId);
    } catch (e) {
      openAllTarget = null;
      if (!moderation.canModerate) return;
      if (isStateConflict(e)) refreshAfterConflict(room.conversationId);
      else showChatToast('error', TOAST_OPEN_TO_ALL_FAILED);
    }
  }

  function pickerDone(): void {
    const id = picker?.room.conversationId;
    picker = null;
    if (id !== undefined) void reread(id);
  }

  $effect(() => {
    // Связь пропала: действия неактивны, открытые меню и окна закрываются.
    if (offline) {
      menu = null;
      picker = null;
      archiveTarget = null;
      openAllTarget = null;
    }
  });
</script>

<div class="mod-tab" data-tab="rooms" bind:this={root}>
  <div class="panel">
    <div class="search">
      <LkInput
        id={SEARCH_ID}
        label={ROOMS_SEARCH}
        placeholder={ROOMS_SEARCH}
        icon="search"
        clearable
        bind:value={() => query, setQuery}
      />
    </div>
    <div class="filter">
      <span class="filter-name" id="mod-rooms-state">{ROOMS_STATE_FILTER}</span>
      <div class="select">
        <LkSelect
          value={filter}
          options={filterOptions}
          labelledby="mod-rooms-state"
          onchange={pickFilter}
        />
      </div>
    </div>
  </div>

  <ModTable
    {list}
    columns={5}
    minWidth="680px"
    errorText={ROOMS_LOAD_FAILED}
    emptyTitle={filtered ? NOTHING_FOUND : ROOMS_EMPTY}
    emptyBody={filtered ? NOTHING_FOUND_BODY : ROOMS_EMPTY_BODY}
    footer={footerText(list.rows.length, total)}
  >
    {#snippet head()}
      <th>{COL_ROOM}</th>
      <th>{COL_AUTHOR}</th>
      <th>{COL_MEMBER_COUNT}</th>
      <th>{COL_STATE}</th>
      <th><span class="sr-only">{COL_ACTIONS}</span></th>
    {/snippet}
    {#each visible as room (room.conversationId)}
      <tr oncontextmenu={(e) => onRowContextMenu(e, room)}>
        <td class="wrap">
          <span class="title-line">
            <span>{room.title}</span>
            {#if isEveryone(room.kind)}
              <ModBadge>{BADGE_EVERYONE}</ModBadge>
            {/if}
          </span>
        </td>
        <td class="wrap">
          {#if room.noAuthor}
            <ModBadge inv>{NO_AUTHOR_BADGE}</ModBadge>
          {:else}
            {room.authorName ?? ''}
          {/if}
        </td>
        <td>{room.activeMembers}</td>
        <td class="nowrap">
          {#if room.archived}
            <ModBadge>{stateLabel(room)}</ModBadge>
          {:else}
            {stateLabel(room)}
          {/if}
        </td>
        <td class="actions">
          <span data-menu={room.conversationId}>
            <LkButton
              variant="ghost"
              aria-label={roomActionsLabel(room.title)}
              aria-haspopup="menu"
              aria-expanded={menu?.room.conversationId === room.conversationId}
              disabled={offline || unarchivingId === room.conversationId}
              onclick={(e) => openMenu(room, e.currentTarget as HTMLElement)}
            >
              <Icon name="more" size={16} />
            </LkButton>
          </span>
        </td>
      </tr>
    {/each}
  </ModTable>
</div>

{#if menu}
  <LkMenu
    items={menuItemsFor(menu.room).map((i) => ({ id: i.key, label: i.label, danger: i.danger }))}
    anchor={menu.anchor}
    label={roomActionsLabel(menu.room.title)}
    onselect={run}
    onclose={() => (menu = null)}
  />
{/if}

<LkConfirm
  open={archiveTarget !== null}
  title={ARCHIVE_CONFIRM_TITLE}
  text={archiveConfirmText(archiveTarget?.title ?? '')}
  confirmLabel={ARCHIVE_LABEL}
  danger
  onconfirm={confirmArchive}
  oncancel={() => (archiveTarget = null)}
/>

<LkConfirm
  open={openAllTarget !== null}
  title={OPEN_TO_ALL_CONFIRM_TITLE}
  text={openToAllConfirmText(openAllTarget?.title ?? '')}
  confirmLabel={OPEN_TO_ALL_LABEL}
  danger
  onconfirm={confirmOpenToAll}
  oncancel={() => (openAllTarget = null)}
/>

{#if picker}
  <AssignAuthorModal
    mode={picker.mode}
    room={picker.room}
    onClose={() => (picker = null)}
    onDone={pickerDone}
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

  .nowrap {
    white-space: nowrap;
  }

  .title-line {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
  }

  td.actions {
    text-align: right;
  }
</style>
