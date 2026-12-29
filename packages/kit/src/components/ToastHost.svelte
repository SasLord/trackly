<script lang="ts">
  import { toastStore, removeToast } from '@trackly/kit/stores/toast.svelte';
  import Toast from './Toast.svelte';

  const GAP_PX = 12;
  let height = $state(0);

  // Стопка чата рисуется в своём острове, в том же углу: она встаёт над этой.
  $effect(() => {
    const root = document.documentElement;
    root.style.setProperty('--toast-stack-h', height > 0 ? `${height + GAP_PX}px` : '0px');
    return () => root.style.removeProperty('--toast-stack-h');
  });
</script>

<div class="toast-host" bind:offsetHeight={height} aria-live="polite" aria-atomic="false">
  {#each toastStore.items as item (item.id)}
    <Toast
      kind={item.kind}
      message={item.message}
      link={item.link}
      onClose={() => removeToast(item.id)}
    />
  {/each}
</div>

<style lang="scss">
  .toast-host {
    position: fixed;
    bottom: var(--tr-space-xl);
    right: var(--tr-space-xl);
    z-index: 1000;
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-xs);
    max-width: 400px;
    pointer-events: none;

    :global(.toast) {
      pointer-events: all;
    }
  }
</style>
