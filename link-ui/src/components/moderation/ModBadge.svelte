<script lang="ts">
  // Метка таблиц «Модерации» в Link (D-25, UI-SPEC §13.4): .lk-badge и .lk-badge--inv прототипа.
  // В link-design этих классов нет; одна копия на все вкладки. `danger` - удалённая заявка
  // (Фаза 56), цвета как у той же метки в ленте расследования.
  import type { Snippet } from 'svelte';

  let {
    inv = false,
    danger = false,
    children,
  }: { inv?: boolean; danger?: boolean; children: Snippet } = $props();
</script>

<span class="lk-badge" class:lk-badge--inv={inv} class:lk-badge--danger={danger}
  >{@render children()}</span
>

<style>
  .lk-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 0 6px;
    border-radius: var(--lk-radius-sm);
    background: var(--lk-sunken);
    color: var(--lk-text-2);
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    line-height: 20px;
    white-space: nowrap;
  }

  .lk-badge--inv {
    background: var(--lk-warning-soft);
    color: var(--lk-warning-text);
  }

  .lk-badge--danger {
    background: var(--lk-danger-soft);
    color: var(--lk-danger-text);
  }
</style>
