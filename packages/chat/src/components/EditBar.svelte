<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import { cancelEdit, chatEdit } from '../stores/edit.svelte';

  // Строка правки над полем внутри рамки (UI-SPEC §9.8, MOP-01): карандаш, «Изменение сообщения»,
  // крестик «Отменить правку». Esc и крестик отменяют без вопросов. Тексты узлами Svelte.
  let { conversationId, onclear }: { conversationId: number; onclear?: () => void } = $props();

  const editing = $derived(
    chatEdit.messageId !== null && chatEdit.conversationId === conversationId,
  );

  function cancel(): void {
    cancelEdit();
    onclear?.();
  }
</script>

{#if editing}
  <div class="bar" role="group" aria-label="Редактирование сообщения" data-edit-bar>
    <span class="line" aria-hidden="true"></span>
    <span class="ico" aria-hidden="true"><Icon name="pencil" size={16} /></span>
    <span class="who">Изменение сообщения</span>
    <button
      type="button"
      class="x"
      title="Отменить правку"
      aria-label="Отменить правку"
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

  .ico {
    flex: none;
    display: grid;
    place-items: center;
    color: var(--lk-text-2);
  }

  .who {
    flex: 1;
    min-width: 0;
    color: var(--lk-text);
    font-size: 12px;
    line-height: 16px;
    font-weight: 600;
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
