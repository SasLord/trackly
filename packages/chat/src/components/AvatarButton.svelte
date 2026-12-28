<script lang="ts">
  import type { ComponentProps } from 'svelte';
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import { getAvatarSource } from '@trackly/link-design/avatarSource';
  import { getPresenceSource } from '@trackly/link-design/presence';
  import AvatarViewer from './AvatarViewer.svelte';

  // Аватарка-кнопка (UI-SPEC §5, D-15): есть фото - щелчок открывает его крупно, нет - обычный
  // Avatar. Ставится только в шапку личной беседы, ленту и «Участники»: в списках щелчок выбирает
  // строку (check-chat-presence, P19). Условия фото и кружка те же, что внутри Avatar.
  const props: ComponentProps<typeof Avatar> = $props();

  const STATE = { online: ', в сети', away: ', отошёл', offline: ', не в сети' } as const;

  const photoOf = getAvatarSource();
  const presenceOf = getPresenceSource();
  const personId = $derived(
    (props.kind ?? 'person') === 'person' && typeof props.id === 'number' ? props.id : null,
  );
  const urls = $derived(
    personId !== null && props.photo !== false ? (photoOf?.(personId) ?? null) : null,
  );
  const presenceState = $derived(
    personId !== null && props.presence !== false && (props.size ?? 32) <= 40
      ? (presenceOf?.(personId) ?? null)
      : null,
  );
  const label = $derived(`Открыть фото: ${props.name}${presenceState ? STATE[presenceState] : ''}`);

  /** Чьё фото открыто: при смене человека в том же месте просмотр закрывается. */
  let openId = $state<number | null>(null);

  // Фото удалили при открытом просмотре: поставленное потом само не откроется.
  $effect(() => {
    if (openId !== null && (!urls || openId !== personId)) openId = null;
  });

  function show(e: MouseEvent & { currentTarget: HTMLButtonElement }) {
    e.stopPropagation();
    // WebKit не ставит фокус на кнопку по щелчку, а LkModal возвращает его туда, где он был.
    e.currentTarget.focus();
    openId = personId;
  }
</script>

{#if urls}
  <button type="button" class="avatar-btn" aria-label={label} onclick={show}>
    <Avatar {...props} announce={false} />
  </button>
  {#if openId !== null && openId === personId}
    <AvatarViewer name={props.name} {urls} onclose={() => (openId = null)} />
  {/if}
{:else}
  <Avatar {...props} />
{/if}

<style>
  .avatar-btn {
    display: inline-flex;
    flex: none;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: none;
    cursor: pointer;
  }

  .avatar-btn:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }
</style>
