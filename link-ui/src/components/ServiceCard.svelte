<script lang="ts">
  import type { Snippet } from 'svelte';
  import LinkMark from '@trackly/link-design/LinkMark.svelte';
  import { DEFAULT_ICON } from '@trackly/link-design/prefs';

  // UI-SPEC §12: общая карточка служебных экранов Link: 400px по центру, знак Link 40px сверху.
  let { children }: { children?: Snippet } = $props();
</script>

<div class="wrap">
  <section class="card">
    <div class="logo"><LinkMark variant={DEFAULT_ICON} size={40} title="Link" /></div>
    {@render children?.()}
  </section>
</div>

<style lang="scss">
  .wrap {
    box-sizing: border-box;
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 100%;
    padding: var(--lk-space-4);
  }

  .card {
    box-sizing: border-box;
    width: 100%;
    max-width: 400px;
    padding: var(--lk-space-6);
    background: var(--lk-surface);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-lg);
    box-shadow: var(--lk-shadow-1);
    color: var(--lk-text);
    font-family: var(--lk-font);
    font-size: var(--lk-fs-body);
  }

  .logo {
    display: flex;
    justify-content: center;
    margin-bottom: var(--lk-space-4);
    color: var(--lk-accent);
  }
</style>
