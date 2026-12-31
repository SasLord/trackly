<script lang="ts">
  import { tick, untrack } from 'svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkSegment from '@trackly/link-design/LkSegment.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import ComposeButton from '@trackly/chat/components/ComposeButton.svelte';
  import SearchBar from '@trackly/chat/components/SearchBar.svelte';
  import { tabStore } from '@trackly/requests/chat/tabStore.svelte';
  import {
    loadMoreFeed,
    requestsFeed,
    retryFeed,
    setFeedGroup,
    type FeedGroup,
  } from '@trackly/requests/feed.svelte';
  import {
    clearRequestSearch,
    REQUEST_SEARCH_MAX,
    requestSearch,
    searchRequests,
  } from '@trackly/requests/search.svelte';
  import { linkStore } from '../../lib/linkState';
  import { linkUserId } from '../../lib/linkUser.svelte';
  import { currentTab, openRequest, requestsNav } from '../../lib/requestsNav.svelte';
  import RequestRow from './RequestRow.svelte';
  import RequestSearch from './RequestSearch.svelte';

  // Панель заявок (Фаза 57, D-06..D-10, UI-SPEC §2, §7): поиск, фильтр, список по активности и его
  // состояния. На время поиска фильтр и список спрятаны, а не убраны: выбор и место остаются.
  let {
    oncreate,
  }: {
    /** Открыть «Новую заявку». */
    oncreate: () => void;
  } = $props();

  /** За сколько до конца списка просить следующую порцию. */
  const NEAR_END_PX = 300;
  const NO_LINK = 'Нет связи с сервером';
  const GROUPS: { value: FeedGroup; label: string }[] = [
    { value: 'active', label: 'Активные' },
    { value: 'closed', label: 'Закрытые' },
    { value: 'all', label: 'Все' },
  ];

  const offline = $derived($linkStore.state.kind === 'offline');
  const items = $derived(requestsFeed.items);
  const meId = $derived(linkUserId());

  const empty = $derived.by(() => {
    if (requestsFeed.group === 'closed')
      return {
        title: 'Закрытых заявок нет',
        text: 'Здесь будут выполненные, отклонённые и отменённые заявки.',
        create: false,
      };
    const active = requestsFeed.group === 'active';
    return requestsFeed.role === 'employee'
      ? {
          title: active ? 'Активных заявок нет' : 'У вас пока нет заявок',
          text: 'Создайте заявку — выберите тип и опишите проблему.',
          create: true,
        }
      : {
          title: active ? 'Активных заявок нет' : 'Заявок пока нет',
          text: 'Новые заявки от сотрудников появятся здесь.',
          create: false,
        };
  });

  let query = $state('');
  let side = $state<HTMLElement>();
  let results = $state<RequestSearch>();

  // Поиск снимает не только поле: его очищают поданная заявка и смена пользователя.
  $effect(() => {
    if (!requestSearch.active) query = '';
  });

  /** Крестика после очистки нет: фокус остаётся в поле. */
  function clearSearch(): void {
    clearRequestSearch();
    side?.querySelector('input')?.focus();
  }

  let scroller = $state<HTMLDivElement>();
  let list = $state<HTMLDivElement>();
  /** Строка с фокусом: пока он в списке, она и есть остановка Tab. */
  let focusedId = $state<number | null>(null);
  const tabStopId = $derived(
    [focusedId, requestsNav.requestId].find(
      (id) => id !== null && items.some((row) => row.request.id === id),
    ) ?? items[0]?.request.id,
  );

  const rowEls = (): HTMLElement[] =>
    Array.from(list?.querySelectorAll<HTMLElement>('[role="option"]') ?? []);
  const idOf = (el: HTMLElement): number => Number(el.dataset.request);

  /** Что было на экране: по этим строкам список возвращается на место. */
  let view: {
    scrollTop: number;
    rows: { id: number; activity: number; top: number }[];
  } = { scrollTop: 0, rows: [] };
  let heldFocus: { id: number; index: number } | null = null;

  /** Скрытая вкладка размеров не имеет: остаётся то, что было видно до ухода. */
  function capture(): void {
    if (!scroller || !(scroller.clientHeight > 0)) return;
    const { scrollTop, clientHeight } = scroller;
    const activity = new Map(shownRows.map((r) => [r.request.id, r.activityAtUtc]));
    view = {
      scrollTop,
      rows: rowEls()
        .map((el) => ({ el, top: el.offsetTop - scrollTop }))
        .filter(({ el, top }) => top + el.offsetHeight > 0 && top < clientHeight)
        .map(({ el, top }) => ({ id: idOf(el), activity: activity.get(idOf(el)) ?? 0, top })),
    };
  }

  /** Видимые строки остаются на месте; поднявшаяся наверх за собой список не тянет (D-07). */
  function restore(): void {
    if (!scroller || !(scroller.clientHeight > 0)) return;
    if (view.scrollTop > 0) {
      const activity = new Map(items.map((r) => [r.request.id, r.activityAtUtc]));
      const anchor = view.rows.find((r) => activity.get(r.id) === r.activity);
      const el = anchor && rowEls().find((x) => idOf(x) === anchor.id);
      scroller.scrollTop = el ? el.offsetTop - anchor.top : view.scrollTop;
    }
    capture();
    loadIfNearEnd();
  }

  function loadIfNearEnd(): void {
    if (!scroller || !(scroller.clientHeight > 0)) return;
    if (scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < NEAR_END_PX)
      loadMoreFeed();
  }

  function onscroll(): void {
    capture();
    loadIfNearEnd();
  }

  /** Строки, которые сейчас в DOM: `items` к началу обновления уже новые. */
  let shownRows = untrack(() => items);

  $effect.pre(() => {
    void items;
    untrack(() => {
      capture();
      const els = rowEls();
      const index = els.indexOf(document.activeElement as HTMLElement);
      heldFocus = index < 0 ? null : { id: idOf(els[index]), index };
    });
  });

  // После обновления строк, при возвращении на вкладку и после поиска.
  $effect(() => {
    shownRows = items;
    void requestsFeed.hasMore;
    const held = heldFocus;
    heldFocus = null;
    // Другой фильтр или другой пользователь: новый список начинается сверху.
    if (items.length === 0) view = { scrollTop: 0, rows: [] };
    if (currentTab() !== 'requests' || requestSearch.active) return;
    untrack(() => {
      restore();
      // Переставленная или убранная строка теряет фокус: он не должен уйти в начало окна.
      if (held === null || document.activeElement !== document.body) return;
      const { id, index } = held;
      const els = rowEls();
      (els.find((el) => idOf(el) === id) ?? els[Math.min(index, els.length - 1)])?.focus({
        preventScroll: true,
      });
    });
  });

  function onkeydown(e: KeyboardEvent): void {
    const els = rowEls();
    const at = els.indexOf(document.activeElement as HTMLElement);
    let next: number;
    if (e.key === 'ArrowDown') next = Math.min(at + 1, els.length - 1);
    else if (e.key === 'ArrowUp') next = Math.max(at - 1, 0);
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = els.length - 1;
    else return;
    e.preventDefault();
    els[next]?.focus();
  }

  function onretry(): void {
    retryFeed();
    // Кнопка исчезает: фокус остаётся в панели, а не уходит в начало окна.
    void tick().then(() => scroller?.focus({ preventScroll: true }));
  }

  function onfocusout(e: FocusEvent): void {
    if (!list?.contains(e.relatedTarget as Node | null)) focusedId = null;
  }
</script>

<svelte:window onresize={loadIfNearEnd} />

{#snippet hint(title: string, text?: string)}
  <b>{title}</b>
  {#if text}<span>{text}</span>{/if}
{/snippet}

{#snippet retry()}
  <span class="act"><LkButton onclick={onretry}>Повторить</LkButton></span>
{/snippet}

<aside class="side" aria-label="Заявки" bind:this={side}>
  <div class="top">
    <SearchBar
      bind:value={query}
      ariaLabel="Поиск по заявкам"
      maxlength={REQUEST_SEARCH_MAX}
      oninput={searchRequests}
      onclear={clearSearch}
      ondown={() => results?.focusFirst()}
    />
    <ComposeButton
      title={offline ? NO_LINK : 'Создать заявку'}
      disabled={offline}
      onclick={oncreate}
    />
  </div>
  <div class="filter" hidden={requestSearch.active}>
    <LkSegment
      tone="panel"
      ariaLabel="Какие заявки показать"
      options={GROUPS}
      value={requestsFeed.group}
      onchange={setFeedGroup}
    />
  </div>

  {#if requestSearch.active}<RequestSearch bind:this={results} onescape={clearSearch} />{/if}

  <div class="body" hidden={requestSearch.active} tabindex="-1" bind:this={scroller} {onscroll}>
    {#if items.length > 0}
      <div
        class="list"
        role="listbox"
        aria-label="Заявки"
        tabindex="-1"
        bind:this={list}
        {onkeydown}
        {onfocusout}
      >
        {#each items as row (row.request.id)}
          {@const selected = row.request.id === requestsNav.requestId}
          <RequestRow
            {row}
            {selected}
            chatOpen={selected && tabStore.active === 'chat'}
            {meId}
            tabindex={row.request.id === tabStopId ? 0 : -1}
            onopen={openRequest}
            onfocus={(id) => (focusedId = id)}
          />
        {/each}
      </div>
    {/if}

    {#if requestsFeed.moreError}
      <div class="hint">
        {@render hint('Не удалось загрузить ещё заявки.')}
        {@render retry()}
      </div>
    {:else if items.length > 0}
      {#if requestsFeed.hasMore}
        <div class="more"><LkSpinner size={16} label="Загрузка" /></div>
      {/if}
    {:else if requestsFeed.loaded && !requestsFeed.hasMore}
      <div class="hint">
        {@render hint(empty.title, empty.text)}
        {#if empty.create}
          <span class="act">
            <LkButton disabled={offline} title={offline ? NO_LINK : undefined} onclick={oncreate}
              >Создать заявку</LkButton
            >
          </span>
        {/if}
      </div>
    {:else if offline}
      <div class="hint">
        {@render hint(NO_LINK, 'Список появится, когда связь восстановится.')}
      </div>
    {:else if requestsFeed.error}
      <div class="hint">
        {@render hint('Не удалось загрузить заявки.')}
        {@render retry()}
      </div>
    {:else}
      <div class="first-load"><LkSpinner size={24} label="Загрузка заявок…" /></div>
    {/if}
  </div>
</aside>

<style>
  .side {
    flex: none;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    width: 320px;
    min-height: 0;
    background: var(--lk-side);
    color: var(--lk-side-text);
    border-right: 1px solid var(--lk-border);
  }

  .top {
    flex: none;
    /* Как в «Чате»: центры панели и шапки карточки совпадают. */
    height: 56px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
  }

  .filter {
    flex: none;
    padding: 0 12px 8px;
  }

  .body {
    /* Отсчёт для offsetTop строк. */
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: auto;
    /* Место держит restore(): браузер потянул бы список за поднявшейся строкой. */
    overflow-anchor: none;
    scrollbar-width: thin;
    padding-bottom: 8px;
  }

  .body:focus-visible {
    outline: 2px solid var(--lk-focus-side);
    outline-offset: -2px;
  }

  .hint {
    padding: 32px 16px 0;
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

  .more {
    display: flex;
    justify-content: center;
    padding: 12px;
  }

  /* Индикатор появляется с задержкой: быстрый ответ не мигает. */
  .first-load {
    display: flex;
    justify-content: center;
    padding-top: 32px;
    opacity: 0;
    animation: lk-first-load 0.15s linear 0.3s forwards;
  }

  @keyframes lk-first-load {
    to {
      opacity: 1;
    }
  }
</style>
