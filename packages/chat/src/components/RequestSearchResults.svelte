<script lang="ts">
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { getChatHost } from '../host';
  import { fullDateTitle } from '../policies/dates';
  import { splitSnippet } from '../policies/search';
  import {
    chatRequestSearch,
    loadMoreRequests,
    retryRequestSearch,
    type RequestSearchItem,
  } from '../stores/requestSearch.svelte';

  // Секция «Заявки» сайдбара (Фаза 56, UI-SPEC §9.1, D-16): сообщения из чатов заявок. Щелчок
  // передаёт заявку и сообщение хосту, дальше решает он. Текст - только текстовыми узлами.
  // «Ничего не найдено» показывает SidebarPanel: оно общее для всех секций.

  /** Слова - как в списке заявок (RequestListRow). */
  const TYPE_LABELS: Record<string, string> = {
    cartridge_replace: 'Замена картриджа',
    repair: 'Ремонт',
    free_form: 'Свободная форма',
  };

  function title(it: RequestSearchItem): string {
    const type = TYPE_LABELS[it.requestType];
    return type ? `Заявка №${it.requestId} · ${type}` : `Заявка №${it.requestId}`;
  }
</script>

{#if chatRequestSearch.items.length > 0}
  <div class="sec">Заявки</div>
  {#each chatRequestSearch.items as it (it.messageId)}
    {@const parts = splitSnippet(it.snippet, it.matchStart, it.matchLen)}
    <button
      type="button"
      class="hit"
      data-request={it.requestId}
      onclick={() => getChatHost().requestSearch?.open(it.requestId, it.seq)}
    >
      <span class="head">
        <span class="conv">{title(it)}</span>
        <span class="when">{fullDateTitle(it.createdAtUtc)}</span>
      </span>
      {#if it.authorName}
        <span class="author">{it.authorName}</span>
      {/if}
      <span class="snip"
        >{parts.before}{#if parts.match !== ''}<mark>{parts.match}</mark>{/if}{parts.after}</span
      >
    </button>
  {/each}
  {#if chatRequestSearch.hasMore && !chatRequestSearch.error}
    <div class="more">
      <button
        type="button"
        class="more-btn"
        disabled={chatRequestSearch.loadingMore}
        onclick={loadMoreRequests}
      >
        {#if chatRequestSearch.loadingMore}
          <LkSpinner size={16} label="Загрузка" />
        {:else}
          Показать ещё
        {/if}
      </button>
    </div>
  {/if}
{/if}

{#if chatRequestSearch.error}
  <div class="hint">
    <b>Не удалось выполнить поиск по заявкам.</b>
    <button type="button" class="more-btn" onclick={retryRequestSearch}>Повторить</button>
  </div>
{/if}

{#if chatRequestSearch.partial}
  <div class="hint">
    <b
      >{chatRequestSearch.items.length > 0
        ? 'Более старые сообщения заявок не просмотрены'
        : 'В недавних сообщениях заявок совпадений нет'}</b
    >
    <span>Просмотрена только часть истории. Введите три знака и больше — поиск будет полным.</span>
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
