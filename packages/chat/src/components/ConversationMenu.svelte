<script lang="ts">
  import LkConfirm from '@trackly/link-design/LkConfirm.svelte';
  import LkMenu from '@trackly/link-design/LkMenu.svelte';
  import { parseAppError } from '@trackly/transport/errors';
  import { getChatHost } from '../host';
  import {
    LEAVE_TITLE,
    conversationMenuItems,
    leaveConfirmText,
    successorOnLeave,
  } from '../policies/conversationMenu';
  import { isUnauthorized } from '../policies/sendPolicy';
  import { loadConversations, setConversationMuted } from '../stores/conversations.svelte';
  import { fetchMembers } from '../stores/membership.svelte';
  import { showChatToast } from '../toast.svelte';
  import type { ImConversation } from '../types';

  // Меню беседы «⋯» (UI-SPEC §6.4.1, D-14): закрепить/открепить, отключить/включить уведомления (D-01), «Участники», «Покинуть комнату»
  // с подтверждением (§13), «Убрать из списка» для вышедшего. Права на сервере проверяются
  // независимо: меню лишь не предлагает недоступное.
  let {
    target,
    onclose,
    onmembers,
    onleft,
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
  } = $props();

  let confirming = $state<{ conv: ImConversation; text: string } | null>(null);

  const items = $derived(target ? conversationMenuItems(target.conversation) : []);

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

  /** Показать подтверждение выхода (вызывается и из панели «Участники»). */
  export async function askLeave(conv: ImConversation): Promise<void> {
    const members = (await fetchMembers(conv.id)) ?? [];
    const successor = successorOnLeave(members, getChatHost().userId());
    confirming = { conv, text: leaveConfirmText(conv.title ?? '', successor) };
  }

  async function doLeave(): Promise<void> {
    const c = confirming;
    if (!c) return;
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
  title={LEAVE_TITLE}
  text={confirming?.text ?? ''}
  confirmLabel="Покинуть"
  danger
  onconfirm={doLeave}
  oncancel={() => (confirming = null)}
/>
