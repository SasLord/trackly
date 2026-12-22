<script lang="ts">
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { fullDateTitle } from '../policies/dates';
  import { splitSnippet } from '../policies/search';
  import { jumpToMessage } from '../stores/messages.svelte';
  import {
    chatMessageSearch,
    loadMoreMessages,
    searchMessages,
  } from '../stores/messageSearch.svelte';
  import { showChatToast } from '../toast.svelte';
  import type { ImSearchItem } from '../types';

  // Секция «Сообщения» сайдбара (UI-SPEC §6.2.3, MOP-08). Сниппет с подсветкой совпадения —
  // три текстовых узла, без {@html} (T-50-53). Щелчок открывает беседу и ведёт к сообщению.
  let {
    onjump,
  }: {
    /** Открывает беседу (если не открыта) и ждёт готовности ленты. */
    onjump: (conversationId: number) => Promise<void>;
  } = $props();

  let jumping = $state(false);

  const empty = $derived(
    chatMessageSearch.answered &&
      !chatMessageSearch.loading &&
      !chatMessageSearch.error &&
      !chatMessageSearch.hasMore &&
      chatMessageSearch.items.length === 0,
  );
  // Сервер упёрся в потолок просмотра (короткий запрос): на странице пусто, но «ещё» есть. Курсора
  // у пустой страницы нет, поэтому честно говорим, что просмотрена только часть (S-IN-04).
  const partial = $derived(
    chatMessageSearch.answered &&
      !chatMessageSearch.loading &&
      !chatMessageSearch.error &&
      chatMessageSearch.hasMore &&
      chatMessageSearch.items.length === 0,
  );

  async function go(it: ImSearchItem): Promise<void> {
    if (jumping) return;
    jumping = true;
    try {
      await onjump(it.conversationId);
      const ok = await jumpToMessage(it.conversationId, it.seq);
      if (!ok) showChatToast('error', 'Сообщение недоступно');
    } finally {
      jumping = false;
    }
  }
</script>

{#if chatMessageSearch.items.length > 0}
  <div class="sec">Сообщения</div>
  {#each chatMessageSearch.items as it (it.messageId)}
    {@const parts = splitSnippet(it.snippet, it.matchStart, it.matchLen)}
    <button type="button" class="hit" data-message={it.messageId} onclick={() => go(it)}>
      <span class="head">
        <span class="conv">{it.conversationTitle ?? 'Беседа'}</span>
        <span class="when">{fullDateTitle(it.createdAtUtc)}</span>
      </span>
      {#if it.authorFullName}
        <span class="author">{it.authorFullName}</span>
      {/if}
      <span class="snip"
        >{parts.before}{#if parts.match !== ''}<mark>{parts.match}</mark>{/if}{parts.after}</span
      >
    </button>
  {/each}
  {#if chatMessageSearch.hasMore}
    <div class="more">
      <button
        type="button"
        class="more-btn"
        disabled={chatMessageSearch.loadingMore}
        onclick={loadMoreMessages}
      >
        {#if chatMessageSearch.loadingMore}
          <LkSpinner size={16} label="Загрузка" />
        {:else}
          Показать ещё
        {/if}
      </button>
    </div>
  {/if}
{/if}

{#if chatMessageSearch.error}
  <div class="hint">
    <b>Не удалось выполнить поиск.</b>
    <button type="button" class="more-btn" onclick={() => searchMessages(chatMessageSearch.query)}>
      Повторить
    </button>
  </div>
{/if}

{#if partial}
  <div class="hint">
    <b>Совпадений в недавней переписке нет</b>
    <span>Просмотрена только часть истории. Введите три знака и больше — поиск будет полным.</span>
  </div>
{/if}

{#if empty}
  <div class="hint">
    <b>Ничего не найдено</b>
    <span>Проверьте написание или поищите другое слово.</span>
  </div>
{/if}

<style>
  .sec {
    padding: 8px 12px 4px;
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    color: var(--lk-text-3);
  }

  .hit {
    /* Ширина за вычетом полей: button не растягивается сам. */
    width: calc(100% - 4px);
    margin: 1px 2px;
    display: grid;
    gap: 2px;
    padding: 8px 12px;
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-side-text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .hit:hover {
    background: var(--lk-side-hover);
  }

  .hit:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus-side);
  }

  .head {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    min-width: 0;
  }

  .conv {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
  }

  .when {
    flex: none;
    font-size: var(--lk-fs-caption);
    color: var(--lk-side-text-2);
  }

  .author {
    font-size: var(--lk-fs-caption);
    color: var(--lk-side-text-2);
  }

  .snip {
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow-wrap: anywhere;
    color: var(--lk-side-text-2);
  }

  mark {
    background: var(--lk-accent-soft);
    color: var(--lk-side-text);
    border-radius: 2px;
  }

  .more {
    display: flex;
    justify-content: center;
    padding: 8px 12px;
  }

  .more-btn {
    min-height: 32px;
    padding: 0 12px;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-side-text);
    font: inherit;
    cursor: pointer;
  }

  .more-btn:hover:not(:disabled) {
    background: var(--lk-side-hover);
  }

  .more-btn:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus-side);
  }

  .hint {
    padding: 24px 16px 0;
    display: grid;
    gap: 4px;
    justify-items: center;
    text-align: center;
    color: var(--lk-side-text-2);
  }

  .hint b {
    color: var(--lk-side-text);
    font-weight: 600;
  }
</style>
