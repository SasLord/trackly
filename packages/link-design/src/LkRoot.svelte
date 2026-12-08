<script lang="ts">
  import type { Snippet } from 'svelte';
  import { islandAttrs, DEFAULT_DIR, type Theme } from './islandAttrs';

  // Корневой остров ДС Link. Тема приходит пропсом (тема Trackly), сам остров
  // никакие темы не читает: тема окна Link на него не влияет (ДС §12 п.3).
  let {
    theme,
    dir = DEFAULT_DIR,
    children,
  }: { theme: Theme; dir?: string; children?: Snippet } = $props();

  const attrs = $derived(islandAttrs({ trackly: theme, dir }));
</script>

<div class="lk-root" data-theme={attrs['data-theme']} data-dir={attrs['data-dir']}>
  {@render children?.()}
</div>

<style>
  .lk-root {
    height: 100%;
    min-height: 0;
  }
</style>
