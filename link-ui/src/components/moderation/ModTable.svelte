<script lang="ts" generics="T">
  // Таблица «Модерации» в ДС Link (фаза 52, план 47; D-25, UI-SPEC §13.4): липкая шапка, скелет,
  // подвал, ошибка первой загрузки и прокрутка по горизонтали внутри рамки. Строки (<tr>) отдаёт
  // вкладка; раскрытая строка помечается классом expand-row.
  import type { Snippet } from 'svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import { TEXT_RETRY } from '@trackly/chatmod/foreignFeedView';
  import { LOADING_MORE, LOAD_MORE_FAILED } from '@trackly/chatmod/texts';
  import { moderation } from '../../lib/moderation.svelte';
  import type { PagedList } from '../../lib/pagedList.svelte';

  interface Props {
    list: PagedList<T>;
    /** Число колонок: ячейки скелета и colspan пустого состояния. */
    columns: number;
    minWidth: string;
    head: Snippet;
    children: Snippet;
    errorText: string;
    emptyTitle: string;
    emptyBody: string;
    /** Подпись под таблицей, когда строки загружены. */
    footer: string;
  }
  let { list, columns, minWidth, head, children, errorText, emptyTitle, emptyBody, footer }: Props =
    $props();

  /** До конца прокрутки осталось не больше этого — подгружаем следующую страницу. */
  const NEAR_END_PX = 240;
  const SKELETON_ROWS = 5;

  let scroller = $state<HTMLDivElement | null>(null);

  $effect(() => {
    const el = scroller;
    if (!el) return;
    const check = () => {
      if (el.scrollHeight - el.scrollTop - el.clientHeight <= NEAR_END_PX) void list.loadMore();
    };
    el.addEventListener('scroll', check, { passive: true });
    const observer = new ResizeObserver(check);
    const table = el.querySelector('table');
    if (table) observer.observe(table);
    observer.observe(el);
    return () => {
      el.removeEventListener('scroll', check);
      observer.disconnect();
    };
  });
</script>

{#if list.firstError}
  <div class="error-block" role="alert">
    <p class="error-text">{errorText}</p>
    <LkButton variant="secondary" disabled={moderation.offline} onclick={() => list.reset()}
      >{TEXT_RETRY}</LkButton
    >
  </div>
{:else}
  <div class="frame">
    <div class="scroller" bind:this={scroller}>
      <table style:min-width={minWidth}>
        <thead>
          <tr>{@render head()}</tr>
        </thead>
        <tbody>
          {#if list.loading}
            {#each { length: SKELETON_ROWS } as _}
              <tr class="skeleton">
                {#each { length: columns } as _}
                  <td><div class="bar"></div></td>
                {/each}
              </tr>
            {/each}
          {:else if list.rows.length === 0}
            <tr class="empty">
              <td colspan={columns}>
                <p class="empty-title">{emptyTitle}</p>
                <p class="empty-body">{emptyBody}</p>
              </td>
            </tr>
          {:else}
            {@render children()}
          {/if}
        </tbody>
      </table>
    </div>
    {#if !list.loading && list.rows.length > 0}
      <div class="footer">
        {#if list.loadingMore}
          {LOADING_MORE}
        {:else if list.moreError}
          <span class="foot-error">
            {LOAD_MORE_FAILED}
            <LkButton variant="link" disabled={moderation.offline} onclick={() => list.retryMore()}
              >{TEXT_RETRY}</LkButton
            >
          </span>
        {:else}
          {footer}
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .frame {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
    overflow: hidden;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
  }

  .scroller {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }

  table {
    width: 100%;
    border-collapse: separate;
    border-spacing: 0;
    color: var(--lk-text);
    font-size: 14px;
  }

  /* :where — чтобы классы ячеек вкладки перебивали общий вид. */
  table :global(:where(th, td)) {
    padding: 8px 12px;
    text-align: left;
    vertical-align: middle;
  }

  table :global(:where(th)) {
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--lk-surface);
    border-bottom: 1px solid var(--lk-border-strong);
    color: var(--lk-text-2);
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
  }

  table :global(:where(td)) {
    border-bottom: 1px solid var(--lk-border);
  }

  tbody :global(tr:not(.expand-row, .skeleton, .empty):hover > td) {
    background: var(--lk-sunken);
  }

  tbody :global(tr.expand-row > td) {
    padding: 12px 16px;
    background: var(--lk-sunken);
  }

  .bar {
    height: 16px;
    border-radius: var(--lk-radius-sm);
    background: var(--lk-sunken);
  }

  .empty td {
    padding: 48px 24px;
    text-align: center;
  }

  .empty-title {
    margin: 0 0 4px;
    font-size: 16px;
    font-weight: 600;
  }

  .empty-body {
    margin: 0;
    color: var(--lk-text-2);
  }

  .footer {
    padding: 8px 12px;
    border-top: 1px solid var(--lk-border);
    color: var(--lk-text-2);
    font-size: 12px;
  }

  .foot-error {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .error-block {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }

  .error-text {
    margin: 0;
    color: var(--lk-danger-text);
    font-size: 14px;
  }
</style>
