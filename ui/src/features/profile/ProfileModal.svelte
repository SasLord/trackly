<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { AVATAR_TEXTS } from '@trackly/chat/avatar/texts';
  import { avatarPolicy, avatarVersionOf } from '@trackly/chat/stores/avatars.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Modal from '@trackly/kit/components/Modal.svelte';
  import { authStore, ROLE_LABELS } from '$lib/stores/auth.svelte';
  import AvatarActions from './AvatarActions.svelte';
  import { closeProfile, profileModal, takeReturnFocus } from './profileState.svelte';
  import UserAvatar from './UserAvatar.svelte';

  // Окно «Профиль» (D-03, UI-SPEC §6.1). Стоит в корне приложения: у боковой панели ниже 1024px
  // есть transform, и окно внутри неё считало бы координаты от панели.
  const T = AVATAR_TEXTS;
  const user = $derived(authStore.user);
  const open = $derived(profileModal.open && user !== null);

  $effect(() => {
    if (!open) return;
    return () => {
      const selector = untrack(takeReturnFocus);
      if (selector === null) return;
      // После Modal: он сначала возвращает фокус туда, где тот был до открытия.
      void tick().then(() => document.querySelector<HTMLElement>(selector)?.focus());
    };
  });
</script>

<Modal {open} title={T.titles.profile} size="md" onClose={closeProfile}>
  {#if user}
    <div class="profile">
      <div class="person">
        <UserAvatar userId={user.id} name={user.fullName} size={96} />
        <div class="about">
          <span class="name">{user.fullName}</span>
          <span class="small">{ROLE_LABELS[user.role]}</span>
          {#if avatarPolicy.status === 'ready' && avatarPolicy.canChange}
            <span class="small">
              {avatarVersionOf(user.id) === null ? T.profile.empty : T.profile.present}
            </span>
          {/if}
        </div>
      </div>
      <AvatarActions userId={null} name={user.fullName} own size="md" />
    </div>
  {/if}
  {#snippet footer()}
    <Button variant="secondary" onclick={closeProfile}>{T.buttons.close}</Button>
  {/snippet}
</Modal>

<style lang="scss">
  .profile {
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-md);
  }

  // Узкое окно: текст не помещается рядом и встаёт под аватарку.
  .person {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tr-space-md);
  }

  .about {
    flex: 1 1 180px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-2xs);
  }

  .name {
    font-size: var(--tr-font-size-subtitle);
    font-weight: var(--tr-font-weight-semibold);
    line-height: 1.4;
    color: var(--tr-text-primary);
  }

  .small {
    font-size: var(--tr-font-size-caption);
    line-height: 16px;
    color: var(--tr-text-secondary);
  }
</style>
