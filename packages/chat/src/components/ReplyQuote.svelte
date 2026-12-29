<script lang="ts">
  import { DELETED_AUTHOR_TEXT } from '../policies/author';
  import { jumpToMessage } from '../stores/messages.svelte';
  import type { ImReplyTo } from '../types';

  // Цитата ответа над текстом сообщения (UI-SPEC §7.7): черта 2px, ФИО (12/600), начало оригинала
  // одной строкой. Удалённый оригинал (`deleted`) — «Сообщение удалено», без перехода (D-04). Оригинал до окна читателя (`available=false`) — «Сообщение недоступно» без
  // автора и текста, без перехода. Щелчок или Enter ведут к оригиналу (в том числе вне загруженной
  // истории). Тексты — только узлами Svelte (T-49-16-3).
  // Чужая лента (Фаза 52): `foreign` — переход только через onJump снаружи, общий стор чата не
  // трогается; без onJump цитата не кликается (запасной заслон).
  let {
    reply,
    conversationId,
    foreign = false,
    onJump,
  }: {
    reply: ImReplyTo;
    conversationId: number;
    foreign?: boolean;
    onJump?: (seq: number) => void;
  } = $props();

  // Доступная цитата без имени: автора оригинала больше нет.
  const author = $derived(reply.authorFullName ?? DELETED_AUTHOR_TEXT);

  function go(): void {
    if (foreign) onJump?.(reply.seq);
    else void jumpToMessage(conversationId, reply.seq);
  }
</script>

{#if reply.deleted}
  <div class="quote gone"><span class="snip">Сообщение удалено</span></div>
{:else if reply.available && foreign && !onJump}
  <div class="quote gone">
    <span class="who" class:nobody={reply.authorFullName === null}>{author}</span>
    {#if reply.preview}<span class="snip">{reply.preview}</span>{/if}
  </div>
{:else if reply.available}
  <button type="button" class="quote" title="Перейти к сообщению" onclick={go}>
    <span class="who" class:nobody={reply.authorFullName === null}>{author}</span>
    {#if reply.preview}<span class="snip">{reply.preview}</span>{/if}
  </button>
{:else}
  <div class="quote gone"><span class="snip">Сообщение недоступно</span></div>
{/if}

<style>
  .quote {
    display: flex;
    flex-direction: column;
    max-width: 100%;
    min-width: 0;
    margin: 2px 0 4px;
    padding: 0 0 0 8px;
    border: 0;
    border-left: 2px solid var(--lk-border-strong);
    background: transparent;
    font: inherit;
    font-size: 12px;
    line-height: 16px;
    text-align: left;
    cursor: pointer;
  }

  .quote.gone {
    cursor: default;
  }

  .quote:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
    border-radius: var(--lk-radius-sm);
  }

  .who {
    color: var(--lk-text);
    font-weight: 600;
  }

  .who.nobody {
    color: var(--lk-text-2);
  }

  .snip {
    color: var(--lk-text-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .gone .snip {
    font-style: italic;
  }
</style>
