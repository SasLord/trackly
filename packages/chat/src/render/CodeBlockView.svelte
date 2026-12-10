<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import { copyText } from './copyText';

  // Блок кода (D-10): моноширинный, без подсветки синтаксиса, с кнопкой «Скопировать код».
  let { text }: { text: string } = $props();

  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | null = null;

  async function copy(e: MouseEvent) {
    const ok = await copyText(text, e.currentTarget as HTMLElement);
    if (!ok) return;
    copied = true;
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => {
      copied = false;
    }, 2000);
  }
</script>

<div class="code">
  <button
    type="button"
    class="copy"
    aria-label={copied ? 'Скопировано' : 'Скопировать код'}
    title={copied ? 'Скопировано' : 'Скопировать код'}
    onclick={copy}
  >
    {#if copied}<span class="done">Скопировано</span>{:else}<Icon name="compose" size={16} />{/if}
  </button>
  <pre><code>{text}</code></pre>
</div>

<style>
  .code {
    position: relative;
    margin: 4px 0;
  }

  pre {
    margin: 0;
    padding: 12px;
    background: var(--lk-sunken);
    border-radius: var(--lk-radius-md);
    overflow-x: auto;
    white-space: pre;
  }

  code {
    font-family: ui-monospace, 'SF Mono', Menlo, Consolas, monospace;
    font-size: 14px;
    line-height: 20px;
    color: var(--lk-text);
  }

  .copy {
    position: absolute;
    top: 6px;
    right: 6px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 28px;
    height: 28px;
    padding: 0 6px;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text-3);
    font-size: 12px;
    cursor: pointer;
  }

  .copy:hover {
    background: var(--lk-surface);
    color: var(--lk-text);
  }

  .done {
    color: var(--lk-accent-text);
  }
</style>
