<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import { getChatHost } from '../host';
  import { canUnpinFromBar } from '../policies/pinPolicy';
  import { jumpToMessage } from '../stores/messages.svelte';
  import { unpinMessage } from '../stores/pins.svelte';
  import type { ImConversation } from '../types';

  // Плашка закреплённого сообщения над лентой (UI-SPEC §7.8, MOP-07, D-15..D-17, D-32).
  // Рисуется, только когда сервер прислал pinnedMessage; крестик «Открепить» — Автору комнаты,
  // администратору и участникам диалога (D-16). Щелчок прокручивает ленту к сообщению (jumpToMessage)
  // и подсвечивает его. Автор и превью выводятся текстовыми узлами, не разметкой (T-50-40).
  // Чужая лента (Фаза 52): `foreign` — без getChatHost() и общих сторов; переход через onJump
  // снаружи, «Открепить» не показывается никогда.
  let {
    conversation,
    foreign = false,
    onJump,
  }: {
    conversation: ImConversation;
    foreign?: boolean;
    onJump?: (seq: number) => void;
  } = $props();

  const pinned = $derived(conversation.pinnedMessage ?? null);
  const canUnpin = $derived(
    foreign
      ? false
      : canUnpinFromBar({
          kind: conversation.kind,
          myRole: conversation.myRole,
          isAdmin: getChatHost().isAdmin?.() === true,
          readOnly: conversation.readOnly,
          canPin: conversation.canPin,
        }),
  );

  function jump(): void {
    if (!pinned) return;
    if (foreign) onJump?.(pinned.seq);
    else void jumpToMessage(conversation.id, pinned.seq);
  }

  function unpin(): void {
    if (foreign) return;
    void unpinMessage(conversation.id);
  }
</script>

{#if pinned}
  <div class="bar" data-pinned-bar>
    <button
      type="button"
      class="body"
      aria-label="Перейти к закреплённому сообщению"
      onclick={jump}
    >
      <span class="ico" aria-hidden="true"><Icon name="pin" size={16} /></span>
      <span class="text">
        <span class="title">Закреплённое сообщение</span>
        <span class="snip">
          {#if pinned.authorFullName}<span class="who">{pinned.authorFullName}:</span>{/if}
          {pinned.preview}
        </span>
      </span>
    </button>
    {#if canUnpin}
      <button type="button" class="x" title="Открепить" aria-label="Открепить" onclick={unpin}
        ><Icon name="close" size={16} /></button
      >
    {/if}
  </div>
{/if}

<style>
  .bar {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    min-height: 48px;
    box-sizing: border-box;
    padding: 0 var(--lk-space-2) 0 var(--lk-space-4);
    background: var(--lk-surface);
    border-bottom: 1px solid var(--lk-border);
  }

  .body {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: var(--lk-space-3);
    padding: 6px 0;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .body:focus-visible,
  .x:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .ico {
    flex: none;
    display: inline-flex;
    color: var(--lk-text-2);
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    font-size: 12px;
    line-height: 16px;
  }

  .title {
    color: var(--lk-text);
    font-weight: 600;
  }

  .snip {
    color: var(--lk-text-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .who {
    margin-right: 4px;
    color: var(--lk-text);
  }

  .x {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text-2);
    cursor: pointer;
  }

  .x:hover,
  .body:hover {
    background: var(--lk-sunken);
  }
</style>
