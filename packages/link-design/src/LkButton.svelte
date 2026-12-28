<script lang="ts">
  import type { Snippet } from 'svelte';
  import LkSpinner from './LkSpinner.svelte';

  // Кнопка ДС Link (§10.1): primary / secondary / danger / ghost / link; h32.
  let {
    variant = 'secondary',
    type = 'button',
    disabled = false,
    loading = false,
    keepFocus = false,
    onclick,
    children,
    ...rest
  }: {
    variant?: 'primary' | 'secondary' | 'danger' | 'ghost' | 'link';
    type?: 'button' | 'submit' | 'reset';
    disabled?: boolean;
    loading?: boolean;
    /** Во время loading кнопка не отключается и держит фокус, нажатия не действуют. */
    keepFocus?: boolean;
    onclick?: (e: MouseEvent) => void;
    children?: Snippet;
    [key: string]: unknown;
  } = $props();

  const held = $derived(keepFocus && loading && !disabled);
</script>

<button
  {...rest}
  class="lk-btn {variant}"
  {type}
  disabled={(disabled || loading) && !held}
  aria-disabled={held ? 'true' : undefined}
  aria-busy={loading ? 'true' : undefined}
  onclick={held ? undefined : onclick}
>
  {#if loading}<LkSpinner size={14} />{/if}
  {@render children?.()}
</button>

<style>
  .lk-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--lk-space-2);
    min-height: 32px;
    padding: 0 var(--lk-space-4);
    border: 1px solid transparent;
    border-radius: var(--lk-radius-md);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
  }

  .lk-btn:disabled,
  .lk-btn[aria-disabled='true'] {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .primary {
    background: var(--lk-accent);
    color: var(--lk-on-accent);
  }
  .primary:hover:not(:disabled, [aria-disabled='true']) {
    background: var(--lk-accent-hover);
  }
  .primary:active:not(:disabled, [aria-disabled='true']) {
    background: var(--lk-accent-text);
  }

  .secondary {
    background: var(--lk-surface);
    color: var(--lk-text);
    border-color: var(--lk-border-strong);
  }
  .secondary:hover:not(:disabled) {
    background: var(--lk-sunken);
  }
  .secondary:active:not(:disabled) {
    background: var(--lk-border);
  }

  .danger {
    background: var(--lk-danger);
    color: var(--lk-on-danger);
  }
  .danger:hover:not(:disabled) {
    background: var(--lk-danger-text);
  }

  .ghost,
  .link {
    background: transparent;
    color: var(--lk-accent-text);
    padding: 0 var(--lk-space-2);
  }
  .link {
    text-decoration: underline;
  }
  .ghost:hover:not(:disabled),
  .link:hover:not(:disabled) {
    background: var(--lk-accent-soft);
  }

  .lk-btn:focus-visible {
    outline: none;
    box-shadow:
      0 0 0 2px var(--lk-bg),
      0 0 0 4px var(--lk-focus);
  }
</style>
