<script lang="ts">
  import { onDestroy, tick } from 'svelte';
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkCallout from '@trackly/link-design/LkCallout.svelte';
  import LkConfirm from '@trackly/link-design/LkConfirm.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { deleteAvatar } from '@trackly/chat/avatar/api';
  import { createAvatarFlow } from '@trackly/chat/avatar/flow.svelte';
  import { AVATAR_TEXTS, rejectText } from '@trackly/chat/avatar/texts';
  import {
    applyAvatarChange,
    avatarPolicy,
    avatarVersionOf,
    reloadAvatars,
  } from '@trackly/chat/stores/avatars.svelte';
  import { showChatToast } from '@trackly/chat/toast.svelte';
  import AvatarCropDialog from './AvatarCropDialog.svelte';

  // «Настройки → Профиль» (D-01, UI-SPEC §4.1, §4.2). Запрет D-05 лишь прячет кнопки, решает
  // сервер. Окно кадрирования стоит вне условий: запрет, пришедший при открытом окне, его не закроет.
  interface Props {
    /** null - имя ещё неизвестно (старт без сети). */
    account: { id: number; name: string } | null;
    offline: boolean;
  }

  const { account, offline }: Props = $props();

  const T = AVATAR_TEXTS;
  const hasPhoto = $derived(account !== null && avatarVersionOf(account.id) !== null);
  const known = $derived(avatarPolicy.status === 'ready');
  const allowed = $derived(known && avatarPolicy.canChange);

  let rootEl = $state<HTMLElement | null>(null);
  let confirming = $state(false);
  let deleteError = $state<string | null>(null);
  let alive = true;

  /** Потерянный фокус - на первую кнопку блока, без кнопок - на само окно. */
  async function restoreFocus(): Promise<void> {
    await tick();
    const active = document.activeElement;
    const dialog = rootEl?.closest<HTMLElement>('[role="dialog"]');
    if (!alive || !rootEl || (active && active !== document.body && active !== dialog)) return;
    (rootEl.querySelector<HTMLElement>('button:not(:disabled)') ?? dialog)?.focus();
  }

  const flow = createAvatarFlow({
    onsaved: () => showChatToast('info', T.toasts.saved),
  });

  onDestroy(() => {
    alive = false;
    flow.dispose();
  });

  // WebKit не ставит фокус на кнопку по щелчку, и окну некуда было бы его вернуть.
  $effect(() => {
    const el = rootEl;
    if (!el) return;
    const onClick = (e: MouseEvent) => {
      (e.target as HTMLElement).closest<HTMLElement>('.actions button')?.focus();
    };
    el.addEventListener('click', onClick, true);
    return () => el.removeEventListener('click', onClick, true);
  });

  function start(mode: 'new' | 'edit'): void {
    deleteError = null;
    flow.start({ userId: null, mode });
  }

  async function confirmDelete(): Promise<void> {
    const target = account?.id ?? null;
    deleteError = null;
    const res = await deleteAvatar(null);
    // Окно закрыли или сменился пользователь: фото уберёт событие сервера.
    if (!alive) return;
    confirming = false;
    if (res.rejectCode !== null) {
      deleteError = rejectText(res.rejectCode, {
        heic: avatarPolicy.heicSupported,
        maxMb: Math.round(avatarPolicy.maxBytes / 1048576),
        op: 'delete',
      });
    } else {
      if (target !== null && res.rev !== null)
        applyAvatarChange({ userId: target, rev: res.rev, version: null });
      showChatToast('info', T.toasts.deleted);
    }
  }

  // Кнопка с фокусом исчезает после сохранения, удаления, запрета и обрыва связи. С фокусом на body
  // «Настройки» не получали бы Esc и Tab.
  let mounted = false;
  $effect(() => {
    void [allowed, hasPhoto, offline, avatarPolicy.status];
    if (flow.open || confirming) return;
    // При открытии фокус ставит само окно.
    if (mounted) void restoreFocus();
    mounted = true;
  });
</script>

<div class="profile" bind:this={rootEl}>
  <h3>{T.titles.profile}</h3>
  <div class="person">
    {#if account}
      <Avatar id={account.id} name={account.name} size={96} presence={false} />
    {:else}
      <span class="blank"></span>
    {/if}
    <div class="about">
      <span class="name">{account?.name ?? 'Ожидание сервера'}</span>
      {#if allowed}
        <span class="note">{hasPhoto ? T.profile.present : T.profile.empty}</span>
      {/if}
    </div>
  </div>

  {#if known && !avatarPolicy.canChange}
    <LkCallout tone="info" icon="lock">
      {hasPhoto ? T.profile.bannedPresent : T.profile.bannedEmpty}
    </LkCallout>
  {:else if offline}
    <p class="note" role="status">{T.profile.offline}</p>
  {:else if avatarPolicy.status === 'loading'}
    <LkSpinner size={24} />
  {:else if avatarPolicy.status === 'error'}
    <LkCallout tone="danger">{T.profile.policyError}</LkCallout>
    <div class="actions">
      <LkButton onclick={() => void reloadAvatars()}>{T.buttons.retry}</LkButton>
    </div>
  {/if}

  {#if allowed && account}
    {#if deleteError}
      <LkCallout tone="danger">{deleteError}</LkCallout>
    {/if}
    <div class="actions">
      {#if hasPhoto}
        <LkButton disabled={offline} onclick={() => start('edit')}>{T.buttons.editFrame}</LkButton>
        <LkButton disabled={offline} onclick={() => start('new')}>{T.buttons.uploadOther}</LkButton>
        <LkButton variant="ghost" disabled={offline} onclick={() => (confirming = true)}>
          {T.buttons.delete}
        </LkButton>
      {:else}
        <LkButton variant="primary" disabled={offline} onclick={() => start('new')}>
          {T.buttons.upload}
        </LkButton>
      {/if}
    </div>
  {/if}
</div>

<AvatarCropDialog {flow} />

<LkConfirm
  open={confirming}
  title={T.confirmDeleteOwn.title}
  text={T.confirmDeleteOwn.body}
  confirmLabel={T.confirmDeleteOwn.confirm}
  danger
  onconfirm={confirmDelete}
  oncancel={() => (confirming = false)}
/>

<style>
  .profile {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-4);
  }

  h3,
  p {
    margin: 0;
  }

  h3 {
    font-size: var(--lk-fs-heading);
    font-weight: 600;
  }

  .person {
    display: flex;
    align-items: center;
    gap: var(--lk-space-4);
  }

  .blank {
    flex: none;
    width: 96px;
    height: 96px;
    border-radius: 50%;
    background: var(--lk-sunken);
  }

  .about {
    min-width: 0;
    max-width: 100%;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-1);
  }

  .name {
    font-size: var(--lk-fs-heading);
    font-weight: 600;
    line-height: 1.4;
    overflow-wrap: anywhere;
  }

  .note {
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--lk-space-2);
  }

  @container (max-width: 299px) {
    .person {
      flex-direction: column;
      align-items: flex-start;
    }
  }
</style>
