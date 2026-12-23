<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  import type { IconName } from './icons';

  // Плашка состояния (§10.6): цвет не единственный носитель смысла — есть иконка и текст.
  // align: 'center' для однострочной плашки с кнопкой, иначе иконка у первой строки текста.
  let {
    tone = 'info',
    align = 'start',
    icon,
    children,
  }: {
    tone?: 'info' | 'warning' | 'danger';
    align?: 'start' | 'center';
    /** Своя иконка вместо стандартной для тона. */
    icon?: IconName;
    children?: Snippet;
  } = $props();
</script>

<div
  class="lk-callout {tone}"
  class:center={align === 'center'}
  role={tone === 'danger' ? 'alert' : 'status'}
>
  <Icon name={icon ?? (tone === 'info' ? 'info' : 'warning')} size={16} />
  <div class="body">{@render children?.()}</div>
</div>

<style>
  .lk-callout {
    display: flex;
    align-items: flex-start;
    gap: var(--lk-space-2);
    padding: var(--lk-space-2) var(--lk-space-4);
    border-radius: var(--lk-radius-md);
    font-size: var(--lk-fs-body);
  }
  .center {
    align-items: center;
  }
  .info {
    background: var(--lk-sunken);
    color: var(--lk-text);
  }
  .warning {
    background: var(--lk-warning-soft);
    color: var(--lk-warning-text);
  }
  .danger {
    background: var(--lk-danger-soft);
    color: var(--lk-danger-text);
  }
  .body {
    min-width: 0;
  }
</style>
