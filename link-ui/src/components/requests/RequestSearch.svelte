<script lang="ts">
  import { untrack } from 'svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { getChatHost } from '@trackly/chat/host';
  import { fullDateTitle, listTime, timeHHmm } from '@trackly/chat/policies/dates';
  import { splitSnippet } from '@trackly/chat/policies/search';
  import { tabStore } from '@trackly/requests/chat/tabStore.svelte';
  import { feedRow } from '@trackly/requests/feed.svelte';
  import { requestTypeLabel } from '@trackly/requests/labels';
  import {
    loadMoreHits,
    nothingFound,
    requestSearch,
    retrySearch,
    type RequestSearchSection,
  } from '@trackly/requests/search.svelte';
  import { linkStore } from '../../lib/linkState';
  import { linkUserId } from '../../lib/linkUser.svelte';
  import { openRequest, requestsNav } from '../../lib/requestsNav.svelte';
  import RequestRow from './RequestRow.svelte';

  // Находки раздела «Заявки» (Фаза 57, D-10, D-13, UI-SPEC §7): заявки по данным и сообщения их
  // чатов. Щелчок поиска не снимает. Фрагменты чужих текстов - только текстовые узлы (T-57-25-01).
  let { onescape }: { onescape: () => void } = $props();

  const { requests, messages } = requestSearch;
  const offline = $derived($linkStore.state.kind === 'offline');
  const meId = $derived(linkUserId());

  let box = $state<HTMLDivElement>();
  let focusedId = $state<number | null>(null);
  const tabStopId = $derived(
    [focusedId, requestsNav.requestId].find(
      (id) => id !== null && requests.items.some((hit) => hit.row.request.id === id),
    ) ?? requests.items[0]?.row.request.id,
  );

  // Новый запрос читают сверху.
  $effect(() => {
    void requestSearch.query;
    if (box) box.scrollTop = 0;
  });

  // Запрос, сорвавшийся без связи, уходит снова сам: ошибки человек не видел.
  let wasOffline = false;
  $effect(() => {
    if (wasOffline && !offline)
      untrack(() => {
        retrySearch('requests');
        retrySearch('messages');
      });
    wasOffline = offline;
  });

  const REQUEST = '[role="option"]';
  const MESSAGE = '[data-message]';
  const all = (selector: string): HTMLElement[] =>
    Array.from(box?.querySelectorAll<HTMLElement>(selector) ?? []);
  const hits = (): HTMLElement[] => [...all(REQUEST), ...all(MESSAGE)];

  export function focusFirst(): void {
    hits()[0]?.focus();
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      e.preventDefault();
      onescape();
      return;
    }
    const els = hits();
    const at = els.indexOf(document.activeElement as HTMLElement);
    if (at < 0) return;
    let next: number;
    if (e.key === 'ArrowDown') next = Math.min(at + 1, els.length - 1);
    else if (e.key === 'ArrowUp') next = Math.max(at - 1, 0);
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = els.length - 1;
    else return;
    e.preventDefault();
    els[next].focus();
  }

  /** Нажатая кнопка исчезает: фокус переходит на последнюю находку секции, дальше - новые. */
  function run(section: RequestSearchSection, act: (s: RequestSearchSection) => void): void {
    act(section);
    (all(section === 'requests' ? REQUEST : MESSAGE).at(-1) ?? box)?.focus({ preventScroll: true });
  }

  /** «10:42», «вчера, 15:44». */
  function when(atUtc: number): string {
    const day = listTime(getChatHost().now(), atUtc);
    const time = timeHHmm(atUtc);
    return day === time ? time : `${day}, ${time}`;
  }
</script>

{#snippet tail(section: RequestSearchSection, failed: string)}
  {@const { hasMore, loadingMore, error } = requestSearch[section]}
  {#if error}
    <div class="hint">
      <b>{failed}</b>
      <span class="act"
        ><LkButton onclick={() => run(section, retrySearch)}>Повторить</LkButton></span
      >
    </div>
  {:else if loadingMore}
    <div class="more"><LkSpinner size={16} label="Загрузка" /></div>
  {:else if hasMore}
    <div class="more">
      <LkButton onclick={() => run(section, loadMoreHits)}>Показать ещё</LkButton>
    </div>
  {/if}
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="found" tabindex="-1" bind:this={box} {onkeydown}>
  {#if offline}
    <div class="hint"><b>Поиск недоступен без связи с сервером.</b></div>
  {:else}
    {#if requests.items.length > 0}
      <div class="sec">Заявки</div>
      <div role="listbox" aria-label="Найденные заявки" tabindex="-1">
        {#each requests.items as hit (hit.row.request.id)}
          {@const id = hit.row.request.id}
          {@const selected = id === requestsNav.requestId}
          <RequestRow
            row={feedRow(id) ?? hit.row}
            match={hit}
            {selected}
            chatOpen={selected && tabStore.active === 'chat'}
            {meId}
            tabindex={id === tabStopId ? 0 : -1}
            onopen={() => openRequest(id, { tab: 'info' })}
            onfocus={() => (focusedId = id)}
          />
        {/each}
      </div>
    {/if}
    {@render tail('requests', 'Не удалось выполнить поиск по заявкам.')}

    {#if messages.items.length > 0}
      <div class="sec">Сообщения</div>
      {#each messages.items as it (it.messageId)}
        {@const parts = splitSnippet(it.snippet, it.matchStart, it.matchLen)}
        <button
          type="button"
          class="hit"
          data-message={it.messageId}
          onclick={() => openRequest(it.requestId, { tab: 'chat', seq: it.seq })}
        >
          <span class="hit-head">
            <span class="name">Заявка №{it.requestId} · {requestTypeLabel(it.requestType)}</span>
            <span class="when" title={fullDateTitle(it.createdAtUtc)}>{when(it.createdAtUtc)}</span>
          </span>
          {#if it.authorName}<span class="author">{it.authorName}</span>{/if}
          <span class="snip"
            >{parts.before}{#if parts.match !== ''}<mark>{parts.match}</mark
              >{/if}{parts.after}</span
          >
        </button>
      {/each}
    {/if}
    {@render tail('messages', 'Не удалось выполнить поиск по сообщениям.')}
    {#if messages.partial}
      <div class="hint">
        <b
          >{messages.items.length > 0
            ? 'Более старые сообщения заявок не просмотрены'
            : 'В недавних сообщениях заявок совпадений нет'}</b
        >
        <span
          >Просмотрена только часть истории. Введите три знака и больше — поиск будет полным.</span
        >
      </div>
    {/if}

    {#if requests.loading || messages.loading}
      <div class="busy"><LkSpinner size={16} label="Поиск" /></div>
    {:else if nothingFound()}
      <div class="hint">
        <b>Ничего не найдено</b>
        <span>Проверьте написание или поищите другое слово.</span>
      </div>
    {/if}
  {/if}
</div>

<style>
  .found {
    flex: 1;
    min-height: 0;
    overflow: auto;
    scrollbar-width: thin;
    padding-bottom: 8px;
  }

  .found:focus-visible {
    outline: 2px solid var(--lk-focus-side);
    outline-offset: -2px;
  }

  .sec {
    padding: 8px 12px 4px;
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    line-height: 16px;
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
    line-height: 20px;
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

  .hit-head {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    min-width: 0;
  }

  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .when,
  .author {
    font-size: var(--lk-fs-caption);
    color: var(--lk-side-text-2);
  }

  .when {
    flex: none;
    font-variant-numeric: tabular-nums;
  }

  .author {
    line-height: 16px;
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
    font-weight: 600;
    border-radius: 2px;
  }

  .more {
    display: flex;
    justify-content: center;
    padding: 12px;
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

  .act {
    margin-top: 12px;
  }

  /* Индикатор появляется с задержкой: быстрый ответ не мигает. */
  .busy {
    display: flex;
    justify-content: center;
    padding: 12px;
    opacity: 0;
    animation: lk-search-busy 0.15s linear 0.3s forwards;
  }

  @keyframes lk-search-busy {
    to {
      opacity: 1;
    }
  }
</style>
