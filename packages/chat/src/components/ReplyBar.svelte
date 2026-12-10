<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import { chatReply, clearReply } from '../stores/reply.svelte';

  // Строка ответа над полем ввода (UI-SPEC §9.8): черта слева, «Ответ: ФИО» и начало оригинала,
  // крестик «Отменить ответ». Тексты выводятся узлами Svelte, не разметкой (T-49-16-3).
  let { conversationId, onclear }: { conversationId: number; onclear?: () => void } = $props();

  const target = $derived(chatReply.byConversation[conversationId] ?? null);

  function cancel(): void {
    clearReply(conversationId);
    onclear?.();
  }
</script>

{#if target}
  <div class="bar" data-reply-bar>
    <span class="line" aria-hidden="true"></span>
    <span class="text">
      <span class="who">Ответ: {target.author}</span>
      {#if target.snippet !== ''}<span class="snip">{target.snippet}</span>{/if}
    </span>
    <button
      type="button"
      class="x"
      title="Отменить ответ"
      aria-label="Отменить ответ"
      onclick={cancel}><Icon name="close" size={16} /></button
    >
  </div>
{/if}

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 40px;
    flex: none;
    box-sizing: border-box;
  }

  .line {
    flex: none;
    align-self: stretch;
    width: 2px;
    margin: 4px 0;
    background: var(--lk-border-strong);
    border-radius: 1px;
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    font-size: 12px;
    line-height: 16px;
  }

  .who {
    color: var(--lk-text);
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .snip {
    color: var(--lk-text-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .x {
    flex: none;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-text-2);
    cursor: pointer;
  }

  .x:hover {
    background: var(--lk-sunken);
    color: var(--lk-text);
  }

  .x:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }
</style>
