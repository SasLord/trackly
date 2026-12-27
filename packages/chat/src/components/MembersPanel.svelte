<script lang="ts">
  import { onMount } from 'svelte';
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkCallout from '@trackly/link-design/LkCallout.svelte';
  import LkConfirm from '@trackly/link-design/LkConfirm.svelte';
  import LkInput from '@trackly/link-design/LkInput.svelte';
  import LkMenu from '@trackly/link-design/LkMenu.svelte';
  import { parseAppError } from '@trackly/transport/errors';
  import { getChatHost, type ForeignMember } from '../host';
  import {
    ACTION_LABELS,
    memberActions,
    removeConfirm,
    transferConfirm,
    type MemberAction,
    type MemberRow,
    type MemberView,
  } from '../policies/memberActions';
  import { isEveryone } from '../policies/kinds';
  import { normalizeQuery } from '../policies/search';
  import { isUnauthorized } from '../policies/sendPolicy';
  import { REFRESH_DEBOUNCE_MS, loadConversations } from '../stores/conversations.svelte';
  import { chatMembers, clearMembers, loadMembers } from '../stores/membership.svelte';
  import { subscribeFrames, subscribeResync } from '../stores/realtime.svelte';
  import { showChatToast } from '../toast.svelte';
  import type { ImConversation } from '../types';
  import AddMembersModal from './AddMembersModal.svelte';

  // Панель «Участники» (UI-SPEC §6.4.2, D-14): состав комнаты; Автору — добавление, исключение,
  // передача роли. Все видят «Покинуть комнату». Права на сервере проверяются независимо.
  // Комната «для всех» (Phase 55.1, UI-SPEC §6): состав только для просмотра и передачи роли,
  // с поиском по ФИО; вышедшие идут после присутствующих, погашены и в число не входят.
  let {
    conversation,
    onclose,
    onleave,
    onpickerclose,
    foreign = false,
    foreignMembers = [],
  }: {
    conversation: ImConversation;
    onclose: () => void;
    /** «Покинуть комнату»: то же подтверждение, что в меню беседы (его показывает ChatShell). */
    onleave?: (c: ImConversation) => void;
    /**
     * Чужая лента (Фаза 52): панель только для чтения. Список приходит снаружи, общий стор
     * участников, getChatHost() и мутации не трогаются; «Добавить», меню строк и «Покинуть
     * комнату» отсутствуют.
     */
    foreign?: boolean;
    foreignMembers?: ForeignMember[];
    /** Выбор людей закрыт: он очистил общий поиск людей, сайдбар перезапрашивает свой. */
    onpickerclose?: () => void;
  } = $props();

  let panelEl = $state<HTMLElement | null>(null);
  let adding = $state(false);
  let menu = $state<{ row: MemberRow; anchor: HTMLElement } | null>(null);
  let confirming = $state<{ kind: MemberAction; row: MemberRow } | null>(null);

  const meId = $derived(foreign ? null : getChatHost().userId());
  // Действия идут в conversation.id: чужой состав показывать нельзя.
  const own = $derived(!foreign && chatMembers.conversationId === conversation.id);
  const members = $derived(foreign ? foreignMembers : own ? chatMembers.list : []);
  const loaded = $derived(foreign || (own && chatMembers.loaded));
  const view: MemberView = $derived(
    foreign
      ? {
          canAdd: false,
          rows: foreignMembers.map((m) => ({
            userId: m.userId,
            fullName: m.fullName,
            isAuthor: m.role === 'creator',
            isMe: false,
            actions: [] as MemberAction[],
            ...(m.left ? { left: true } : {}),
          })),
        }
      : memberActions(conversation, members, meId),
  );
  const count = $derived(view.rows.filter((r) => !r.left).length);
  const everyone = $derived(isEveryone(conversation.kind));
  let filter = $state('');
  const shownRows = $derived.by(() => {
    const q = everyone ? normalizeQuery(filter) : '';
    const found =
      q === '' ? view.rows : view.rows.filter((r) => normalizeQuery(r.fullName).includes(q));
    return [...found].sort((a, b) => Number(!!a.left) - Number(!!b.left));
  });
  const canLeave = $derived(!foreign && conversation.readOnlyReason !== 'archived');
  const confirmTexts = $derived(
    confirming
      ? confirming.kind === 'remove'
        ? removeConfirm(confirming.row.fullName)
        : transferConfirm(confirming.row.fullName)
      : null,
  );

  function fail(e: unknown): void {
    if (foreign) return;
    if (isUnauthorized(e)) getChatHost().onUnauthorized?.();
    showChatToast('error', parseAppError(e).message || 'Не удалось выполнить действие');
  }

  function closeAdd(): void {
    adding = false;
    onpickerclose?.();
  }

  async function refresh(): Promise<void> {
    if (foreign) return;
    await Promise.all([loadMembers(conversation.id), loadConversations()]);
  }

  async function doConfirm(): Promise<void> {
    const c = confirming;
    if (foreign || !c) return;
    try {
      if (c.kind === 'remove') {
        await getChatHost().call('im_member_remove', {
          conversationId: conversation.id,
          userId: c.row.userId,
        });
      } else {
        await getChatHost().call('im_transfer_author', {
          conversationId: conversation.id,
          userId: c.row.userId,
        });
      }
      confirming = null;
      await refresh();
    } catch (e) {
      confirming = null;
      // Отказ передать роль вышедшему приходит как «не участник»: объясняем по-человечески.
      const code = parseAppError(e).code;
      if (everyone && c.kind === 'makeAuthor' && (code === 'NOT_FOUND' || code === 'HTTP_404')) {
        showChatToast('error', 'Роль не передана: сотрудник вышел из комнаты или недоступен');
      } else fail(e);
    }
  }

  function onselect(id: string): void {
    const m = menu;
    menu = null;
    if (m && (id === 'remove' || id === 'makeAuthor')) confirming = { kind: id, row: m.row };
  }

  function onKey(e: KeyboardEvent): void {
    if (e.key === 'Escape' && !e.defaultPrevented) {
      e.preventDefault();
      onclose();
    }
  }

  onMount(() => {
    if (foreign) {
      panelEl?.focus();
      return;
    }
    const id = conversation.id;
    void loadMembers(id);
    panelEl?.focus();
    // Состав мог поменять кто-то другой: сигналы этой беседы перечитывают список.
    let timer: ReturnType<typeof setTimeout> | undefined;
    const reload = (): void => {
      clearTimeout(timer);
      timer = setTimeout(() => void loadMembers(id), REFRESH_DEBOUNCE_MS);
    };
    const off = subscribeFrames((f) => {
      if (f.type === 'im_changed' && f.conversationId === id) reload();
    });
    // Пока WS был разорван, сигналы терялись.
    const offResync = subscribeResync(reload);
    return () => {
      off();
      offResync();
      clearTimeout(timer);
      clearMembers(id);
    };
  });
</script>

<div
  role="dialog"
  class="panel"
  bind:this={panelEl}
  tabindex="-1"
  aria-label="Участники"
  data-members-panel
  onkeydown={onKey}
>
  <header class="head">
    <h3 class="ttl">Участники{loaded ? ` · ${count}` : ''}</h3>
    <button type="button" class="x" aria-label="Закрыть" onclick={onclose}>
      <Icon name="close" size={18} />
    </button>
  </header>

  {#if everyone}
    <div class="note">
      <LkCallout tone="info" icon="everyone">
        Здесь все сотрудники, в том числе новые. Состав обновляется сам: добавлять и исключать
        участников нельзя.
      </LkCallout>
    </div>
    <div class="note">
      <LkInput bind:value={filter} label="Найти сотрудника" placeholder="Найти сотрудника" />
    </div>
  {/if}

  {#if view.canAdd}
    <div class="add">
      <LkButton variant="secondary" onclick={() => (adding = true)}>Добавить участников</LkButton>
    </div>
  {/if}

  <div class="list">
    {#each shownRows as row (row.userId)}
      <div class="row" class:left={row.left} data-member={row.userId}>
        <span class="av"><Avatar name={row.fullName} id={row.userId} size={32} /></span>
        <span class="nm">{row.fullName}</span>
        {#if row.isAuthor}<span class="badge">Автор</span>{/if}
        {#if row.isMe}<span class="me">Вы</span>{/if}
        {#if row.left}<span class="gone">вышел</span>{/if}
        {#if row.actions.length > 0}
          <button
            type="button"
            class="x"
            aria-label={`Действия: ${row.fullName}`}
            aria-haspopup="menu"
            onclick={(e) => (menu = { row, anchor: e.currentTarget as HTMLElement })}
          >
            <Icon name="more" size={18} />
          </button>
        {/if}
      </div>
    {/each}
    {#if !loaded}
      <div class="empty" role="status">
        {own && !foreign && chatMembers.error ? 'Не удалось загрузить участников' : 'Загрузка…'}
      </div>
    {:else if count === 0}
      <div class="empty">В комнате нет участников</div>
    {:else if shownRows.length === 0}
      <div class="empty">Сотрудник не найден</div>
    {/if}
  </div>

  {#if canLeave}
    <footer class="foot" class:calm={everyone}>
      <LkButton variant="link" onclick={() => onleave?.(conversation)}>
        {everyone ? 'Выйти из комнаты' : 'Покинуть комнату'}
      </LkButton>
    </footer>
  {/if}
</div>

{#if menu && !foreign}
  {#key menu.row.userId}
    <LkMenu
      items={menu.row.actions.map((a) => ({
        id: a,
        label: ACTION_LABELS[a],
        danger: a === 'remove',
      }))}
      anchor={menu.anchor}
      {onselect}
      onclose={() => (menu = null)}
      label={`Действия: ${menu.row.fullName}`}
    />
  {/key}
{/if}

{#if !foreign}
  <LkConfirm
    open={confirming !== null}
    title={confirmTexts?.title ?? ''}
    text={confirmTexts?.text ?? ''}
    confirmLabel={confirmTexts?.confirmLabel ?? ''}
    danger={confirming?.kind === 'remove'}
    onconfirm={doConfirm}
    oncancel={() => (confirming = null)}
  />

  <AddMembersModal
    open={adding}
    conversationId={conversation.id}
    {meId}
    excludeUserIds={members.map((m) => m.userId)}
    onClose={closeAdd}
    onadded={refresh}
  />
{/if}

<style>
  .panel {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    z-index: 5;
    width: 320px;
    max-width: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    background: var(--lk-bg);
    border-left: 1px solid var(--lk-border);
    box-shadow: var(--lk-shadow-2);
    outline: none;
  }

  @media (max-width: 720px) {
    .panel {
      width: 280px;
    }
  }

  .head {
    flex: none;
    height: 56px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    padding: 0 var(--lk-space-3) 0 var(--lk-space-4);
    border-bottom: 1px solid var(--lk-border);
  }

  .ttl {
    flex: 1;
    margin: 0;
    font-size: 16px;
    font-weight: 600;
    color: var(--lk-text);
  }

  .x {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    flex: none;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text-2);
    cursor: pointer;
  }

  .x:hover {
    background: var(--lk-sunken);
  }

  .x:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .note {
    flex: none;
    padding: var(--lk-space-3) var(--lk-space-4) 0;
  }

  .add {
    flex: none;
    padding: var(--lk-space-3) var(--lk-space-4) 0;
  }

  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--lk-space-2) 0;
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    padding: 6px var(--lk-space-4);
  }

  .nm {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 14px;
    color: var(--lk-text);
  }

  .av {
    display: inline-flex;
    flex: none;
  }

  /* Вышедший из комнаты «для всех»: виден, но не присутствует. */
  .row.left .av {
    opacity: 0.5;
  }

  .row.left .nm {
    color: var(--lk-text-2);
  }

  .gone {
    flex: none;
    font-size: 12px;
    color: var(--lk-text-2);
  }

  .badge {
    flex: none;
    padding: 0 6px;
    border-radius: var(--lk-radius-sm);
    background: var(--lk-sunken);
    color: var(--lk-text-2);
    font-size: 12px;
    font-weight: 600;
    line-height: 20px;
  }

  .me {
    flex: none;
    font-size: 12px;
    color: var(--lk-text-3);
  }

  .empty {
    padding: var(--lk-space-4);
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }

  .foot {
    flex: none;
    padding: var(--lk-space-3) var(--lk-space-4);
    border-top: 1px solid var(--lk-border);
  }

  .foot :global(button) {
    color: var(--lk-danger);
  }

  /* Выход из комнаты «для всех» обратим. */
  .foot.calm :global(button) {
    color: var(--lk-text-2);
  }
</style>
