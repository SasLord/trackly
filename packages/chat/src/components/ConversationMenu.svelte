<script lang="ts">
  import LkConfirm from '@trackly/link-design/LkConfirm.svelte';
  import LkMenu from '@trackly/link-design/LkMenu.svelte';
  import { parseAppError } from '@trackly/transport/errors';
  import { getChatHost } from '../host';
  import {
    EVERYONE_LEAVE_TITLE,
    LEAVE_TITLE,
    OPEN_TO_ALL_TITLE,
    conversationMenuItems,
    everyoneLeaveConfirmText,
    everyoneSuccessor,
    leaveConfirmText,
    leftToast,
    openToAllConfirmText,
    successorOnLeave,
  } from '../policies/conversationMenu';
  import { isEveryone } from '../policies/kinds';
  import { isUnauthorized } from '../policies/sendPolicy';
  import {
    loadConversations,
    removeConversation,
    setConversationMuted,
    upsertConversation,
  } from '../stores/conversations.svelte';
  import { chatEveryone, returnToRoom } from '../stores/everyone.svelte';
  import { fetchMembers } from '../stores/membership.svelte';
  import { showChatToast } from '../toast.svelte';
  import type { ImConversation } from '../types';

  // Меню беседы «⋯» (UI-SPEC §6.4.1, D-14): закрепить/открепить, отключить/включить уведомления (D-01), «Участники», «Покинуть комнату»
  // с подтверждением (§13), «Убрать из списка» для вышедшего. Права на сервере проверяются
  // независимо: меню лишь не предлагает недоступное.
  // Комната «для всех» (Phase 55.1, UI-SPEC §5): «Выйти из комнаты» без подтверждения (Автору - с
  // именем преемника, D-18), вернуться можно из тоста; обычную комнату открывают для всех (D-04).
  let {
    target,
    onclose,
    onmembers,
    onleft,
    onreturned,
  }: {
    /** Открыть меню у кнопки (anchor — элемент) или в точке правого клика. */
    target: {
      conversation: ImConversation;
      anchor: HTMLElement | { x: number; y: number };
    } | null;
    onclose: () => void;
    /** Открыть панель «Участники» (План 32). */
    onmembers?: (c: ImConversation) => void;
    /** Пользователь покинул комнату: родитель закрывает открытую беседу. */
    onleft?: (id: number) => void;
    /** Пользователь вернулся в комнату из тоста: родитель открывает беседу. */
    onreturned?: (c: ImConversation) => void;
  } = $props();

  interface Confirm {
    kind: 'leave' | 'exit' | 'openToAll';
    conv: ImConversation;
    title: string;
    text: string;
    confirmLabel: string;
    danger: boolean;
  }

  let confirming = $state<Confirm | null>(null);
  /** Комнаты «для всех», выход из которых выполняется: повторный щелчок игнорируется. */
  const exiting = new Set<number>();

  const items = $derived(
    target
      ? conversationMenuItems(
          target.conversation,
          getChatHost().isAdmin?.() === true,
          chatEveryone.eligible !== false,
        )
      : [],
  );

  function fail(e: unknown): void {
    if (isUnauthorized(e)) getChatHost().onUnauthorized?.();
    showChatToast('error', parseAppError(e).message || 'Не удалось выполнить действие');
  }

  async function pin(conv: ImConversation, pinned: boolean): Promise<void> {
    try {
      await getChatHost().call('im_pin', { conversationId: conv.id, pinned });
      await loadConversations();
    } catch (e) {
      fail(e);
    }
  }

  async function hide(conv: ImConversation): Promise<void> {
    try {
      await getChatHost().call('im_hide', { conversationId: conv.id });
      await loadConversations();
    } catch (e) {
      fail(e);
    }
  }

  /** Выход из комнаты (вызывается и из панели «Участники»). */
  export async function askLeave(conv: ImConversation): Promise<void> {
    const everyone = isEveryone(conv.kind);
    if (everyone && conv.myRole !== 'creator') {
      await exitEveryone(conv);
      return;
    }
    const members = (await fetchMembers(conv.id)) ?? [];
    confirming = everyone
      ? {
          kind: 'exit',
          conv,
          title: EVERYONE_LEAVE_TITLE,
          text: everyoneLeaveConfirmText(everyoneSuccessor(members)),
          confirmLabel: 'Выйти',
          danger: false,
        }
      : {
          kind: 'leave',
          conv,
          title: LEAVE_TITLE,
          text: leaveConfirmText(
            conv.title ?? '',
            successorOnLeave(members, getChatHost().userId()),
          ),
          confirmLabel: 'Покинуть',
          danger: true,
        };
  }

  async function exitEveryone(conv: ImConversation): Promise<void> {
    if (exiting.has(conv.id)) return;
    exiting.add(conv.id);
    try {
      await getChatHost().call('im_leave', { conversationId: conv.id });
      removeConversation(conv.id);
      onleft?.(conv.id);
      const { text, fullText } = leftToast(conv.title ?? '');
      showChatToast(
        'info',
        text,
        { label: 'Вернуться', run: () => void comeBack(conv.id) },
        fullText,
      );
    } catch (e) {
      fail(e);
    } finally {
      exiting.delete(conv.id);
    }
  }

  async function comeBack(conversationId: number): Promise<void> {
    const dto = await returnToRoom(conversationId);
    if (dto) onreturned?.(dto);
  }

  function askOpenToAll(conv: ImConversation): void {
    confirming = {
      kind: 'openToAll',
      conv,
      title: OPEN_TO_ALL_TITLE,
      text: openToAllConfirmText(conv.title ?? ''),
      confirmLabel: 'Открыть для всех',
      danger: true,
    };
  }

  async function doOpenToAll(conv: ImConversation): Promise<void> {
    try {
      upsertConversation(
        await getChatHost().call('im_room_open_to_all', { conversationId: conv.id }),
      );
      confirming = null;
      await loadConversations();
    } catch (e) {
      confirming = null;
      if (isUnauthorized(e)) getChatHost().onUnauthorized?.();
      showChatToast('error', 'Не удалось открыть комнату для всех');
    }
  }

  async function doConfirm(): Promise<void> {
    const c = confirming;
    if (!c) return;
    if (c.kind === 'openToAll') {
      await doOpenToAll(c.conv);
      return;
    }
    if (c.kind === 'exit') {
      await exitEveryone(c.conv);
      confirming = null;
      return;
    }
    try {
      await getChatHost().call('im_leave', { conversationId: c.conv.id });
      confirming = null;
      onleft?.(c.conv.id);
      await loadConversations();
    } catch (e) {
      confirming = null;
      fail(e);
    }
  }

  function onselect(id: string): void {
    const conv = target?.conversation;
    onclose();
    if (!conv) return;
    if (id === 'pin') void pin(conv, true);
    else if (id === 'unpin') void pin(conv, false);
    else if (id === 'mute') void setConversationMuted(conv.id, true);
    else if (id === 'unmute') void setConversationMuted(conv.id, false);
    else if (id === 'members') onmembers?.(conv);
    else if (id === 'openToAll') askOpenToAll(conv);
    else if (id === 'leave') void askLeave(conv);
    else if (id === 'hide') void hide(conv);
  }
</script>

{#if target}
  {#key target.conversation.id}
    <LkMenu {items} anchor={target.anchor} {onselect} {onclose} label="Меню беседы" />
  {/key}
{/if}

<LkConfirm
  open={confirming !== null}
  title={confirming?.title ?? ''}
  text={confirming?.text ?? ''}
  confirmLabel={confirming?.confirmLabel ?? ''}
  danger={confirming?.danger ?? false}
  onconfirm={doConfirm}
  oncancel={() => (confirming = null)}
/>
