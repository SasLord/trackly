<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import { requestThread } from '@trackly/requests/chat/requestThreadStore.svelte';
  import { isMuted, toggleMute, unreadStore } from '@trackly/requests/chat/unreadStore.svelte';

  // Заглушение заявки (Фаза 57, D-16, UI-SPEC §6). Состояние общее с Trackly, откат и тост об
  // ошибке - в самом сторе. Подписи те же, что в ChatMuteToggle.svelte.
  let { requestId, offline = false }: { requestId: number; offline?: boolean } = $props();

  // До переноса переписки заглушать нечего: сервер ответил бы 404.
  const visible = $derived(
    unreadStore.migrated &&
      !(requestThread.requestId === requestId && requestThread.phase === 'not_migrated'),
  );
  const muted = $derived(isMuted(requestId));
  const label = $derived(
    muted ? 'Включить оповещения по этой заявке' : 'Отключить оповещения по этой заявке',
  );
  const hint = $derived(muted ? `${label}. Упоминания и ответы вам приходят всегда` : label);
</script>

{#if visible}
  <button
    type="button"
    aria-pressed={muted}
    aria-label={label}
    title={offline ? 'Нет связи с сервером' : hint}
    disabled={offline}
    onclick={() => void toggleMute(requestId, !muted)}
  >
    <Icon name={muted ? 'bell-off' : 'bell'} size={18} />
  </button>
{/if}

<style lang="scss">
  button {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text-2);
    cursor: pointer;

    &:hover:not(:disabled) {
      background: var(--lk-sunken);
    }

    &:focus-visible {
      outline: 2px solid var(--lk-focus);
      outline-offset: -2px;
    }

    &:disabled {
      opacity: 0.45;
      cursor: default;
    }
  }
</style>
