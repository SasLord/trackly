<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';

  // Внутренний тост острова (§10.6): 360px, role=status, закрытие, необязательное действие.
  let {
    onClose,
    actionLabel,
    onAction,
    label,
    children,
  }: {
    onClose: () => void;
    actionLabel?: string;
    onAction?: () => void;
    /** Полный текст, когда видимый сокращён: подсказка и доступное имя тоста. */
    label?: string;
    children?: Snippet;
  } = $props();
</script>

<div class="lk-toast" role="status" title={label} aria-label={label}>
  <div class="text">{@render children?.()}</div>
  {#if actionLabel && onAction}
    <button type="button" class="action" onclick={onAction}>{actionLabel}</button>
  {/if}
  <button type="button" class="close" title="Закрыть" aria-label="Закрыть" onclick={onClose}>
    <Icon name="close" size={16} />
  </button>
</div>

<style>
  .lk-toast {
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    width: 360px;
    max-width: 100%;
    padding: var(--lk-space-4);
    background: var(--lk-surface);
    color: var(--lk-text);
    border-radius: var(--lk-radius-lg);
    box-shadow: var(--lk-shadow-2);
  }

  .text {
    flex: 1;
    min-width: 0;
  }

  .action {
    border: 0;
    background: transparent;
    color: var(--lk-accent-text);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
    min-height: 32px;
    padding: 0 var(--lk-space-2);
    border-radius: var(--lk-radius-sm);
  }

  .close {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border: 0;
    background: transparent;
    color: var(--lk-text-2);
    border-radius: var(--lk-radius-sm);
    cursor: pointer;
  }

  .close:hover,
  .action:hover {
    background: var(--lk-sunken);
  }

  .close:focus-visible,
  .action:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }
</style>
