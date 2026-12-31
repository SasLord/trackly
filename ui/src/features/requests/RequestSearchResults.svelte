<script lang="ts">
  // Находки раздела «Заявки» (Фаза 57, D-12, D-13, UI-SPEC §8): заявки по данным и сообщения их
  // чатов вместо таблицы. Щелчок поиска не снимает. Чужие тексты - только текстовые узлы
  // (T-57-26-02).
  import { untrack } from 'svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Spinner from '@trackly/kit/components/Spinner.svelte';
  import { fullDateTitle, happenedAt } from '@trackly/chat/policies/dates';
  import { splitSnippet } from '@trackly/chat/policies/search';
  import { requestTypeLabel } from '@trackly/requests/labels';
  import {
    loadMoreHits,
    nothingFound,
    requestSearch,
    retrySearch,
    type RequestSearchSection,
  } from '@trackly/requests/search.svelte';
  import type { RequestDto } from '../../bindings-phase6';
  import { serverLink } from '../profile/profileState.svelte';
  import RequestListRow from './RequestListRow.svelte';
  import { openRequestTarget } from './requestTarget';

  interface Props {
    selectedId: number | null;
    /** Заявка свежее снимка в находке, если страница её знает. */
    fresh: (id: number) => RequestDto | undefined;
  }
  const { selectedId, fresh }: Props = $props();

  const { requests, messages } = requestSearch;

  let box = $state<HTMLDivElement>();

  // Новый запрос читают сверху.
  $effect(() => {
    void requestSearch.query;
    if (box) box.scrollTop = 0;
  });

  // Запрос, сорвавшийся без связи, уходит снова сам: ошибки человек не видел.
  let wasLost = false;
  $effect(() => {
    if (wasLost && !serverLink.lost)
      untrack(() => {
        retrySearch('requests');
        retrySearch('messages');
      });
    wasLost = serverLink.lost;
  });

  /** Нажатая кнопка исчезает: фокус переходит на последнюю находку секции, дальше - новые. */
  function run(section: RequestSearchSection, act: (_s: RequestSearchSection) => void) {
    act(section);
    const hits = section === 'requests' ? 'td[role="button"]' : '[data-message]';
    const last = Array.from(box?.querySelectorAll<HTMLElement>(hits) ?? []).at(-1);
    (last ?? box)?.focus({ preventScroll: true });
  }

  const now = () => Math.floor(Date.now() / 1000);
</script>

{#snippet tail(section: RequestSearchSection, failed: string)}
  {@const { hasMore, loadingMore, error } = requestSearch[section]}
  {#if error}
    <div class="hint">
      <b>{failed}</b>
      <Button variant="link" size="sm" onclick={() => run(section, retrySearch)}>Повторить</Button>
    </div>
  {:else if loadingMore}
    <div class="more"><Spinner size="sm" /></div>
  {:else if hasMore}
    <div class="more">
      <Button variant="secondary" size="sm" onclick={() => run(section, loadMoreHits)}
        >Показать ещё</Button
      >
    </div>
  {/if}
{/snippet}

<div class="results" tabindex="-1" bind:this={box}>
  {#if serverLink.lost}
    <div class="hint"><b>Поиск недоступен без связи с сервером.</b></div>
  {:else}
    {#if requests.items.length > 0}
      <h2 class="section">Заявки</h2>
      <table class="requests" aria-label="Найденные заявки">
        <colgroup>
          <col style:width="22%" />
          <col style:width="150px" />
          <col />
          <col style:width="130px" />
        </colgroup>
        <tbody>
          {#each requests.items as hit (hit.row.request.id)}
            {@const id = hit.row.request.id}
            <RequestListRow
              request={fresh(id) ?? hit.row.request}
              match={hit}
              selected={id === selectedId}
              onclick={() => openRequestTarget(id, 'info')}
            />
          {/each}
        </tbody>
      </table>
    {/if}
    {@render tail('requests', 'Не удалось выполнить поиск по заявкам.')}

    {#if messages.items.length > 0}
      <h2 class="section">Сообщения</h2>
      {#each messages.items as it (it.messageId)}
        {@const parts = splitSnippet(it.snippet, it.matchStart, it.matchLen)}
        <button
          type="button"
          class="message"
          data-message={it.messageId}
          onclick={() => openRequestTarget(it.requestId, 'chat', it.seq)}
        >
          <span class="head">
            <span class="name">Заявка №{it.requestId} · {requestTypeLabel(it.requestType)}</span>
            <span class="when" title={fullDateTitle(it.createdAtUtc)}
              >{happenedAt(it.createdAtUtc, now())}</span
            >
          </span>
          {#if it.authorName}<span class="author">{it.authorName}</span>{/if}
          <span class="text"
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
      <div class="more busy"><Spinner size="sm" /></div>
    {:else if nothingFound()}
      <div class="hint">
        <b>Ничего не найдено</b>
        <span>Проверьте написание или поищите другое слово.</span>
      </div>
    {/if}
  {/if}
</div>

<style lang="scss">
  .results {
    container-type: inline-size;
    overflow: auto;
    padding-bottom: var(--tr-space-xs);

    &:focus-visible {
      outline: none;
      box-shadow: inset 0 0 0 3px var(--tr-focus-ring);
    }
  }

  .section {
    margin: 0;
    padding: var(--tr-space-xs) var(--tr-space-md);
    font: var(--tr-text-label);
    color: var(--tr-text-secondary);
  }

  .requests {
    width: 100%;
    table-layout: fixed;
    border-collapse: collapse;
    border-top: 1px solid var(--tr-border);
  }

  // В узкой панели «Описанию» остаётся несколько букв, и совпадения не видно: оно уходит на
  // вторую строку под тип и статус.
  @container (max-width: 599px) {
    .requests,
    .requests tbody {
      display: block;
    }

    .requests :global(tr.request-row) {
      display: grid;
      grid-template-columns: 96px minmax(0, 1fr) auto;
      border-bottom: 1px solid var(--tr-border);
    }

    .requests :global(tr.request-row > td) {
      display: flex;
      align-items: center;
      width: auto;
      max-width: none;
      height: auto;
      min-height: 32px;
      border-bottom: 0;
    }

    .requests :global(tr.request-row > td.cell-author) {
      display: block;
      grid-row: 1 / 3;
      padding-block: var(--tr-space-2xs);
    }

    .requests :global(tr.request-row > td.cell-desc) {
      display: block;
      grid-area: 2 / 2 / 3 / 4;
      min-height: 0;
      padding-bottom: var(--tr-space-xs);
    }
  }

  .message {
    display: grid;
    gap: var(--tr-space-3xs);
    width: 100%;
    padding: var(--tr-space-xs) var(--tr-space-md);
    border: 0;
    border-bottom: 1px solid var(--tr-border);
    background: transparent;
    color: var(--tr-text-secondary);
    font: var(--tr-text-body);
    text-align: left;
    cursor: pointer;

    &:hover {
      background: var(--tr-surface-sunken);
    }

    &:focus-visible {
      outline: none;
      box-shadow: inset 0 0 0 3px var(--tr-focus-ring);
    }
  }

  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--tr-space-xs);
    min-width: 0;
  }

  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: var(--tr-font-weight-semibold);
    color: var(--tr-text-primary);
    font-variant-numeric: tabular-nums;
  }

  .when,
  .author {
    font: var(--tr-text-label);
  }

  .when {
    flex: none;
    font-variant-numeric: tabular-nums;
  }

  .text {
    display: -webkit-box;
    overflow: hidden;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow-wrap: anywhere;
  }

  mark {
    background: var(--tr-accent-soft);
    color: var(--tr-text-primary);
  }

  .more {
    display: flex;
    justify-content: center;
    padding: var(--tr-space-sm);
    color: var(--tr-text-secondary);
  }

  // Быстрый ответ не мигает индикатором.
  .busy {
    opacity: 0;
    animation: request-search-busy 0.15s linear 0.3s forwards;
  }

  @keyframes request-search-busy {
    to {
      opacity: 1;
    }
  }

  .hint {
    display: grid;
    justify-items: center;
    gap: var(--tr-space-2xs);
    padding: var(--tr-space-xl) var(--tr-space-md) var(--tr-space-xs);
    font: var(--tr-text-body);
    text-align: center;
    color: var(--tr-text-secondary);

    b {
      font-weight: var(--tr-font-weight-semibold);
      color: var(--tr-text-primary);
    }
  }
</style>
