<script lang="ts">
  import LkToast from '@trackly/link-design/LkToast.svelte';
  import { chatToasts, dismissChatToast, holdChatToast, releaseChatToast } from '../toast.svelte';

  // Стопка тостов острова чата (внутри .lk-root, не системные уведомления).
</script>

{#if chatToasts.items.length > 0}
  <div class="host">
    {#each chatToasts.items as t (t.id)}
      <div
        class="item"
        class:error={t.kind === 'error'}
        role="group"
        onmouseenter={() => holdChatToast(t.id, 'hover')}
        onmouseleave={() => releaseChatToast(t.id, 'hover')}
        onfocusin={() => holdChatToast(t.id, 'focus')}
        onfocusout={() => releaseChatToast(t.id, 'focus')}
      >
        <LkToast
          label={t.fullText}
          onClose={() => dismissChatToast(t.id)}
          actionLabel={t.action?.label}
          onAction={t.action
            ? () => {
                t.action?.run();
                dismissChatToast(t.id);
              }
            : undefined}>{t.text}</LkToast
        >
      </div>
    {/each}
  </div>
{/if}

<style>
  .host {
    position: fixed;
    right: var(--lk-space-4);
    /* Над общей стопкой Trackly, если она на экране; в Link её нет. */
    bottom: calc(var(--lk-space-4) + var(--toast-stack-h, 0px));
    z-index: 60;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-2);
    align-items: flex-end;
  }

  .item.error {
    border-left: 3px solid var(--lk-danger-text);
    border-radius: var(--lk-radius-lg);
  }
</style>
