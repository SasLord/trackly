<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { getChatHost } from '../host';
  import {
    messageSearchEnabled,
    normalizeQuery,
    peopleForSearch,
    searchConversations,
  } from '../policies/search';
  import { upsertConversation } from '../stores/conversations.svelte';
  import {
    chatEveryone,
    leftRowNote,
    loadEveryoneOverview,
    returnToRoom,
  } from '../stores/everyone.svelte';
  import {
    chatMessageSearch,
    clearMessageSearch,
    searchMessages,
  } from '../stores/messageSearch.svelte';
  import { chatPeople, clearPeopleSearch, searchPeople } from '../stores/peopleSearch.svelte';
  import {
    chatRequestSearch,
    clearRequestSearch,
    searchRequests,
  } from '../stores/requestSearch.svelte';
  import type { ImConversation, ImPerson } from '../types';
  import ConversationList from './ConversationList.svelte';
  import MessageSearchResults from './MessageSearchResults.svelte';
  import RequestSearchResults from './RequestSearchResults.svelte';
  import SearchBar from './SearchBar.svelte';

  // Сайдбар чата (UI-SPEC §6.2): поиск, «Написать», список бесед или результаты поиска.
  let {
    conversations,
    selectedId = null,
    meId,
    loaded = true,
    onopen,
    oncompose,
    oncontextmenu,
    onjump,
    requery = 0,
  }: {
    conversations: ImConversation[];
    selectedId?: number | null;
    meId: number | null;
    /** Список бесед уже загружен (до этого «Бесед пока нет» не показываем). */
    loaded?: boolean;
    onopen: (c: ImConversation) => void;
    oncompose: () => void;
    oncontextmenu?: (c: ImConversation, e: MouseEvent) => void;
    /** Открывает беседу результата поиска сообщений и ждёт готовности ленты. */
    onjump: (conversationId: number) => Promise<void>;
    /**
     * Счётчик перезапроса: диалоги выбора людей чистят общий стор chatPeople при закрытии,
     * оболочка увеличивает число, и активный поиск восстанавливает секцию «Люди».
     */
    requery?: number;
  } = $props();

  let query = $state('');
  let notice = $state('');
  let opening = $state(false);

  const active = $derived(normalizeQuery(query) !== '');
  const foundConvs = $derived(searchConversations(query, conversations));
  const foundPeople = $derived(peopleForSearch(query, chatPeople.results, conversations, meId));
  const inMessages = $derived(messageSearchEnabled(query));
  // Вышедшие комнаты «для всех» (UI-SPEC §8): в списке бесед их нет.
  const foundLeft = $derived.by(() => {
    const q = normalizeQuery(query);
    if (q === '') return [];
    return chatEveryone.left.filter(
      (r) =>
        normalizeQuery(r.title).includes(q) &&
        !conversations.some((c) => c.id === r.conversationId),
    );
  });
  // Секция «Заявки» есть, только если хост умеет открыть чат заявки (в Link её нет).
  const inRequests = $derived(inMessages && getChatHost().requestSearch !== undefined);
  // Общее «Ничего не найдено»: пусты все секции, и ни одна не ждёт ответа и не сломалась.
  const nothing = $derived(
    active &&
      foundConvs.length === 0 &&
      foundPeople.length === 0 &&
      foundLeft.length === 0 &&
      !chatPeople.loading &&
      (!inMessages ||
        (chatMessageSearch.answered &&
          !chatMessageSearch.loading &&
          !chatMessageSearch.partial &&
          chatMessageSearch.items.length === 0)) &&
      (!inRequests ||
        (chatRequestSearch.answered &&
          !chatRequestSearch.loading &&
          !chatRequestSearch.partial &&
          chatRequestSearch.items.length === 0)),
  );

  $effect(() => {
    void requery;
    untrack(() => {
      if (normalizeQuery(query) !== '') searchPeople(query);
    });
  });

  // Обзор общий с окном «Написать», поэтому берётся целиком и фильтруется здесь. Перечитывается
  // при начале поиска, смене состава списка (выход, возврат) и закрытии окна.
  $effect(() => {
    void requery;
    void conversations.length;
    if (active) untrack(() => void loadEveryoneOverview());
  });

  /** Обе секции, которые ищут по тексту сообщений. */
  function clearTextSearch(): void {
    clearMessageSearch();
    clearRequestSearch();
  }

  // Щелчок по заявке уводит из раздела. Поле поиска при возврате пустое, и находки не должны
  // мелькнуть под новым запросом: сообщение за это время могли удалить.
  onDestroy(clearRequestSearch);

  async function comeBack(conversationId: number): Promise<void> {
    notice = '';
    const dto = await returnToRoom(conversationId);
    if (!dto) return;
    query = '';
    clearPeopleSearch();
    clearTextSearch();
    onopen(dto);
  }

  function onQuery(v: string): void {
    notice = '';
    searchPeople(v);
    if (messageSearchEnabled(v)) {
      searchMessages(v);
      searchRequests(v);
    } else clearTextSearch();
  }

  function onClear(): void {
    notice = '';
    clearPeopleSearch();
    clearTextSearch();
  }

  async function openPerson(p: ImPerson): Promise<void> {
    if (opening) return;
    opening = true;
    notice = '';
    try {
      const dto = await getChatHost().call('im_open_dialog', { peerUserId: p.userId });
      upsertConversation(dto);
      const conv = (dto && typeof dto === 'object' ? (dto as ImConversation) : null) ?? null;
      if (conv && typeof conv.id === 'number') {
        query = '';
        clearPeopleSearch();
        clearTextSearch();
        onopen(conv);
      }
    } catch (e) {
      const code = (e as { code?: string } | null)?.code;
      notice =
        code === 'HTTP_404' || code === 'NOT_FOUND'
          ? 'Сотрудник не найден'
          : 'Не удалось открыть диалог';
    } finally {
      opening = false;
    }
  }
</script>

<aside class="side" aria-label="Беседы">
  <div class="top">
    <SearchBar bind:value={query} oninput={onQuery} onclear={onClear} />
    <button
      type="button"
      class="compose"
      title="Написать"
      aria-label="Написать"
      onclick={oncompose}
    >
      <Icon name="compose" size={16} />
    </button>
  </div>

  {#if notice}
    <p class="notice" role="alert">{notice}</p>
  {/if}

  <div class="body">
    {#if active}
      {#if foundConvs.length > 0}
        <div class="sec">Беседы</div>
        <ConversationList
          conversations={foundConvs}
          {selectedId}
          {meId}
          grouped={false}
          {onopen}
          {oncontextmenu}
        />
      {/if}
      {#if foundLeft.length > 0}
        <div role="group" aria-label="Комнаты для всех, из которых вы вышли">
          <div class="sec">Комнаты для всех</div>
          {#each foundLeft as r (r.conversationId)}
            <button
              type="button"
              class="person back"
              data-return={r.conversationId}
              aria-label={`Вернуться в комнату «${r.title}»`}
              aria-busy={chatEveryone.returning === r.conversationId ? 'true' : undefined}
              onclick={() => void comeBack(r.conversationId)}
            >
              <Avatar kind="everyone" name={r.title} id={r.conversationId} size={32} />
              <span class="two">
                <span class="pn" title={r.title}>{r.title}</span>
                <span class="sub">{leftRowNote(chatEveryone.memberCount)}</span>
              </span>
              {#if chatEveryone.returning === r.conversationId}
                <LkSpinner size={16} label="Возвращаем" />
              {:else}
                <span class="pill">Вернуться</span>
              {/if}
            </button>
          {/each}
        </div>
      {/if}
      {#if foundPeople.length > 0}
        <div class="sec">Люди</div>
        {#each foundPeople as p (p.userId)}
          <button type="button" class="person" data-person={p.userId} onclick={() => openPerson(p)}>
            <Avatar name={p.fullName} id={p.userId} size={32} />
            <span class="pn">{p.fullName}</span>
          </button>
        {/each}
      {/if}
      {#if inMessages}
        <MessageSearchResults {onjump} />
      {/if}
      {#if inRequests}
        <RequestSearchResults />
      {/if}
      {#if chatPeople.loading || (inMessages && chatMessageSearch.loading) || (inRequests && chatRequestSearch.loading)}
        <div class="busy"><LkSpinner size={16} label="Поиск" /></div>
      {/if}
      {#if nothing}
        <div class="hint">
          <b>Ничего не найдено</b>
          <span>Проверьте написание или поищите другое слово.</span>
        </div>
      {/if}
    {:else if conversations.length > 0}
      <ConversationList {conversations} {selectedId} {meId} {onopen} {oncontextmenu} />
    {:else if loaded}
      <div class="hint">
        <b>Бесед пока нет</b>
        <span
          >Нажмите «Написать», чтобы начать диалог с коллегой, создать комнату или комнату для всех.</span
        >
      </div>
    {/if}
  </div>
</aside>

<style>
  .side {
    display: flex;
    flex-direction: column;
    min-height: 0;
    height: 100%;
    background: var(--lk-side);
    color: var(--lk-side-text);
    border-right: 1px solid var(--lk-border);
  }

  .top {
    flex: none;
    /* Как шапка беседы: 56px вместе с нижней границей (здесь прозрачной), центры совпадают. */
    height: 56px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    border-bottom: 1px solid transparent;
  }

  .compose {
    flex: none;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--lk-radius-md);
    background: var(--lk-accent);
    color: var(--lk-on-accent);
    cursor: pointer;
  }

  .compose:hover {
    background: var(--lk-accent-hover);
  }

  .compose:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus-side);
  }

  .notice {
    margin: 0;
    padding: 0 12px 8px;
    font-size: var(--lk-fs-caption);
    color: var(--lk-danger-text);
  }

  .body {
    flex: 1;
    min-height: 0;
    overflow: auto;
    scrollbar-width: thin;
    padding-bottom: 8px;
  }

  .sec {
    padding: 8px 12px 4px;
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    color: var(--lk-text-3);
  }

  .person {
    /* Ширина за вычетом полей: button не растягивается сам. */
    width: calc(100% - 4px);
    margin: 1px 2px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-side-text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .person:hover {
    background: var(--lk-side-hover);
  }

  .person:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus-side);
  }

  .pn {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
  }

  .person.back {
    height: 52px;
    box-sizing: border-box;
    padding: var(--lk-space-2);
  }

  .two {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .two .pn {
    line-height: 20px;
  }

  .sub {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--lk-side-text-2);
    font-size: var(--lk-fs-caption);
    font-variant-numeric: tabular-nums;
    line-height: 16px;
  }

  .pill {
    flex: none;
    display: inline-flex;
    align-items: center;
    box-sizing: border-box;
    height: 32px;
    padding: 0 var(--lk-space-3);
    border: 1px solid var(--lk-border-strong);
    border-radius: var(--lk-radius-md);
    font-weight: 600;
  }

  /* Индикатор появляется с задержкой: быстрый ответ не мигает. */
  .busy {
    display: flex;
    justify-content: center;
    padding: 12px;
    opacity: 0;
    animation: lk-busy-in 0.15s linear 0.3s forwards;
  }

  @keyframes lk-busy-in {
    to {
      opacity: 1;
    }
  }

  .hint {
    padding: 32px 16px 0;
    display: grid;
    gap: 4px;
    text-align: center;
    color: var(--lk-side-text-2);
  }

  .hint b {
    color: var(--lk-side-text);
    font-weight: 600;
  }
</style>
