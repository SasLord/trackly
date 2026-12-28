<script lang="ts">
  import { onDestroy, tick } from 'svelte';
  import { deleteAvatar } from '@trackly/chat/avatar/api';
  import { createAvatarFlow } from '@trackly/chat/avatar/flow.svelte';
  import { AVATAR_TEXTS, rejectText } from '@trackly/chat/avatar/texts';
  import {
    applyAvatarChange,
    avatarPolicy,
    avatarVersionOf,
    reloadAvatars,
  } from '@trackly/chat/stores/avatars.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Modal from '@trackly/kit/components/Modal.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import LkCallout from '@trackly/link-design/LkCallout.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { authStore } from '$lib/stores/auth.svelte';
  import AvatarCropModal from './AvatarCropModal.svelte';
  import { serverLink } from './profileState.svelte';

  // Действия с фото для «Профиля» и карточки пользователя (UI-SPEC §4.1, §4.2, §6.3). Запрет D-05
  // касается только своего фото и лишь прячет кнопки: решает сервер (T-55.3-43). Окно
  // кадрирования живёт вне условий, поэтому запрет, пришедший при открытом окне, его не закроет.
  const {
    userId,
    name,
    own,
    size,
  }: {
    /** null - своё фото. */
    userId: number | null;
    name: string;
    own: boolean;
    size: 'md' | 'sm';
  } = $props();

  const T = AVATAR_TEXTS;
  const ownerId = $derived(userId ?? authStore.user?.id ?? null);
  const hasPhoto = $derived(ownerId !== null && avatarVersionOf(ownerId) !== null);
  const banned = $derived(own && avatarPolicy.status === 'ready' && !avatarPolicy.canChange);
  const offline = $derived(serverLink.lost);
  const confirmText = $derived(own ? T.confirmDeleteOwn : T.confirmDeleteOther);

  let rootEl = $state<HTMLElement | null>(null);
  let confirming = $state(false);
  let deleting = $state(false);
  let deleteError = $state<string | null>(null);
  let alive = true;

  /** Нажатая кнопка могла исчезнуть вместе с прежним состоянием: фокус - на первую кнопку блока. */
  async function restoreFocus(): Promise<void> {
    await tick();
    const active = document.activeElement;
    if (!alive || !rootEl || (active && active !== document.body)) return;
    const next =
      rootEl.querySelector<HTMLElement>('button:not(:disabled)') ??
      rootEl.closest<HTMLElement>('[tabindex="-1"]');
    next?.focus();
  }

  const flow = createAvatarFlow({
    onsaved: () => {
      pushToast('success', T.toasts.saved);
      void restoreFocus();
    },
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
    flow.start({ userId, mode });
  }

  async function confirmDelete(): Promise<void> {
    if (deleting) return;
    const target = ownerId;
    deleting = true;
    deleteError = null;
    const res = await deleteAvatar(userId);
    // Окно закрыли или сменился пользователь: фото уберёт событие сервера.
    if (!alive) return;
    deleting = false;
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
      pushToast('success', T.toasts.deleted);
    }
    void restoreFocus();
  }

  async function retryPolicy(): Promise<void> {
    await reloadAvatars();
    void restoreFocus();
  }
</script>

<div class="avatar-actions" bind:this={rootEl}>
  {#if avatarPolicy.status === 'loading'}
    <div class="lk-bridge"><LkSpinner size={24} /></div>
  {:else if avatarPolicy.status === 'error'}
    <div class="lk-bridge"><LkCallout tone="danger">{T.profile.policyError}</LkCallout></div>
    <div class="actions">
      <Button variant="secondary" {size} onclick={() => void retryPolicy()}>
        {T.buttons.retry}
      </Button>
    </div>
  {:else if banned}
    <div class="lk-bridge">
      <LkCallout icon="lock">
        {hasPhoto ? T.profile.bannedPresent : T.profile.bannedEmpty}
      </LkCallout>
    </div>
  {:else}
    {#if offline}
      <div class="lk-bridge"><LkCallout>{T.profile.offline}</LkCallout></div>
    {/if}
    {#if deleteError}
      <div class="lk-bridge"><LkCallout tone="danger">{deleteError}</LkCallout></div>
    {/if}
    <div class="actions" role="group" aria-label="Фото: {name}">
      {#if hasPhoto}
        <Button variant="secondary" {size} disabled={offline} onclick={() => start('edit')}>
          {T.buttons.editFrame}
        </Button>
        <Button variant="secondary" {size} disabled={offline} onclick={() => start('new')}>
          {T.buttons.uploadOther}
        </Button>
        <Button
          variant={size === 'sm' ? 'destructive' : 'ghost'}
          {size}
          disabled={offline}
          onclick={() => (confirming = true)}
        >
          {T.buttons.delete}
        </Button>
      {:else}
        <Button {size} disabled={offline} onclick={() => start('new')}>{T.buttons.upload}</Button>
      {/if}
    </div>
  {/if}
</div>

<AvatarCropModal {flow} />

<Modal
  open={confirming}
  title={confirmText.title}
  size="md"
  initialFocus="[data-avatar-keep] button"
  onClose={() => {
    if (!deleting) confirming = false;
  }}
>
  {confirmText.body}
  {#snippet footer()}
    <span data-avatar-keep>
      <Button variant="secondary" disabled={deleting} onclick={() => (confirming = false)}>
        {T.buttons.cancel}
      </Button>
    </span>
    <Button variant="destructive" loading={deleting} onclick={() => void confirmDelete()}>
      {confirmText.confirm}
    </Button>
  {/snippet}
</Modal>

<style lang="scss">
  .avatar-actions {
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-sm);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tr-space-xs);
  }
</style>
