<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { coveredByDialog, focusFromKeyboard, refocusDialog } from '@trackly/kit/utils/focusGuard';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { setTab, tabStore, type RequestTab } from '@trackly/requests/chat/tabStore.svelte';
  import { isMuted, unreadFor } from '@trackly/requests/chat/unreadStore.svelte';
  import { feedRow } from '@trackly/requests/feed.svelte';
  import { requestSubject, requestTypeLabel } from '@trackly/requests/labels';
  import { linkStore } from '../../lib/linkState';
  import { linkUserId } from '../../lib/linkUser.svelte';
  import {
    requestCard,
    retryRequest,
    showRequest,
    startRequestCard,
  } from '../../lib/requestCard.svelte';
  import { requestsNav } from '../../lib/requestsNav.svelte';
  import { requestTypeIcon } from '../../lib/requestTypeIcon';
  import RequestInfo from './RequestInfo.svelte';
  import RequestMuteButton from './RequestMuteButton.svelte';
  import RequestThread from './RequestThread.svelte';

  // Карточка заявки (Фаза 57, D-04, UI-SPEC §3): шапка, вкладки и состояния.
  let {
    oncreate,
  }: {
    /** Открыть «Новую заявку», когда ничего не выбрано. */
    oncreate: () => void;
  } = $props();

  const TABS: RequestTab[] = ['info', 'chat'];

  const offline = $derived($linkStore.state.kind === 'offline');
  const id = $derived(requestCard.id);
  const request = $derived(requestCard.request);
  /** До ответа сервера шапку даёт строка списка. */
  const shown = $derived(request ?? (id === null ? null : feedRow(id)?.request) ?? null);
  const title = $derived.by(() => {
    if (shown === null) return `Заявка №${id}`;
    const subject = requestSubject(shown);
    const type = requestTypeLabel(shown.requestType);
    return subject === '' ? type : `${type} · ${subject}`;
  });
  const subtitle = $derived.by(() => {
    if (shown === null) return '';
    const own = shown.requestedByUserId === linkUserId();
    const who = own ? 'ваша заявка' : shown.requesterName?.trim();
    return who ? `№${id} · ${who}` : `№${id}`;
  });

  const tab = $derived(tabStore.active);
  const unread = $derived(id === null ? 0 : unreadFor(id));
  let tablist = $state<HTMLDivElement>();

  $effect(() => {
    const next = requestsNav.requestId;
    untrack(() => showRequest(next));
  });
  $effect(() => startRequestCard());

  const selectedTab = () => tablist?.querySelector<HTMLButtonElement>('[aria-selected="true"]');
  function focusTab(): void {
    selectedTab()?.focus();
  }

  /** Открыли не из списка: на «Чате» пишут сразу. Новую ленту поле ввода займёт само. */
  function focusCard(): void {
    // Открытое окно («Настройки») остаётся с фокусом.
    if (coveredByDialog(tablist)) return refocusDialog();
    const field =
      tab === 'chat'
        ? document.querySelector<HTMLElement>('#request-panel [contenteditable="true"]')
        : null;
    if (field) field.focus();
    else focusTab();
  }

  let focusDone = untrack(() => requestsNav.focusAsked);
  $effect(() => {
    if (requestsNav.focusAsked === focusDone) return;
    focusDone = requestsNav.focusAsked;
    void tick().then(focusCard);
  });

  function onkeydown(e: KeyboardEvent): void {
    const at = TABS.indexOf(tab);
    let next: number;
    if (e.key === 'ArrowRight') next = (at + 1) % TABS.length;
    else if (e.key === 'ArrowLeft') next = (at - 1 + TABS.length) % TABS.length;
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = TABS.length - 1;
    else return;
    e.preventDefault();
    setTab(TABS[next]);
    void tick().then(() => focusFromKeyboard(selectedTab()));
  }

  function retry(): void {
    retryRequest();
    // Кнопка исчезает: фокус не должен уйти в начало окна.
    focusTab();
  }
</script>

<section class="card" aria-label="Заявка">
  {#if id === null}
    <div class="none">
      <span class="none-ic"><Icon name="request" size={48} /></span>
      <p>Выберите заявку слева или создайте новую</p>
      <LkButton
        disabled={offline}
        title={offline ? 'Нет связи с сервером' : undefined}
        onclick={oncreate}>Создать заявку</LkButton
      >
    </div>
  {:else}
    <header class="head">
      <span class="type" aria-hidden="true">
        <Icon name={requestTypeIcon(shown?.requestType ?? '')} size={18} />
      </span>
      <div class="txt">
        <h2 {title}>{title}</h2>
        <div class="sub">{subtitle}</div>
      </div>
      <RequestMuteButton requestId={id} {offline} />
    </header>
    <div class="tabs" role="tablist" aria-label="Разделы заявки" bind:this={tablist}>
      {#each TABS as t (t)}
        <button
          type="button"
          role="tab"
          id="request-tab-{t}"
          class="tab"
          aria-selected={t === tab}
          aria-controls="request-panel"
          aria-label={t === 'chat' && unread > 0 ? `Чат, непрочитанных: ${unread}` : undefined}
          tabindex={t === tab ? 0 : -1}
          onclick={() => setTab(t)}
          {onkeydown}
        >
          {t === 'chat' ? 'Чат' : 'Информация'}
          {#if t === 'chat' && unread > 0}
            <span class="pill" class:mute={isMuted(id)}>{unread > 99 ? '99+' : unread}</span>
          {/if}
        </button>
      {/each}
    </div>
    <div class="panel" id="request-panel" role="tabpanel" aria-labelledby="request-tab-{tab}">
      {#if request !== null}
        {#if tab === 'chat'}
          <RequestThread {request} />
        {:else}
          {#key request.id}<RequestInfo {request} />{/key}
        {/if}
      {:else if requestCard.error}
        <div class="state">
          <p>Не удалось загрузить заявку.</p>
          <LkButton onclick={retry}>Повторить</LkButton>
        </div>
      {:else}
        <div class="state loading"><LkSpinner size={24} label="Загрузка заявки…" /></div>
      {/if}
    </div>
  {/if}
</section>

<style lang="scss">
  .card {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  p {
    margin: 0;
  }

  .none {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--lk-space-3);
    padding: var(--lk-space-5);
    text-align: center;
    color: var(--lk-text-2);
  }

  .none-ic {
    display: inline-flex;
    color: var(--lk-text-3);
  }

  .head {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--lk-space-3);
    box-sizing: border-box;
    height: 56px;
    padding: 0 var(--lk-space-4);
    border-bottom: 1px solid var(--lk-border);
  }

  .type {
    flex: none;
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: var(--lk-radius-md);
    background: var(--lk-sunken);
    color: var(--lk-text-2);
  }

  .txt {
    flex: 1;
    min-width: 0;
  }

  h2,
  .sub {
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  h2 {
    font-size: var(--lk-fs-heading);
    font-weight: 600;
    line-height: 20px;
  }

  .sub {
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-text-2);
    font-variant-numeric: tabular-nums;
  }

  .tabs {
    flex: none;
    display: flex;
    gap: var(--lk-space-4);
    box-sizing: border-box;
    height: 40px;
    padding: 0 var(--lk-space-4);
    border-bottom: 1px solid var(--lk-border);
  }

  .tab {
    display: inline-flex;
    align-items: center;
    gap: var(--lk-space-1);
    /* Место кольцу фокуса; текст остаётся по краю шапки. */
    margin: 0 -4px;
    padding: 0 4px;
    border: 0;
    border-top: 2px solid transparent;
    border-bottom: 2px solid transparent;
    background: transparent;
    color: var(--lk-text-2);
    font: inherit;
    white-space: nowrap;
    cursor: pointer;

    &:hover {
      color: var(--lk-text);
    }

    &[aria-selected='true'] {
      border-bottom-color: var(--lk-accent);
      color: var(--lk-text);
      font-weight: 600;
    }

    &:focus-visible {
      outline: 2px solid var(--lk-focus);
      outline-offset: -2px;
    }
  }

  .pill {
    min-width: 20px;
    box-sizing: border-box;
    padding: 0 6px;
    border-radius: 10px;
    background: var(--lk-accent);
    color: var(--lk-on-accent);
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    line-height: 20px;
    text-align: center;
  }

  .mute {
    border: 1px solid var(--lk-border);
    background: var(--lk-sunken);
    color: var(--lk-text-2);
    line-height: 18px;
  }

  .panel {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .state {
    display: grid;
    justify-items: center;
    gap: var(--lk-space-3);
    padding: var(--lk-space-6) var(--lk-space-4);
    color: var(--lk-text-2);
  }

  /* Индикатор появляется с задержкой: быстрый ответ не мигает. */
  .loading {
    opacity: 0;
    animation: request-loading 0.15s linear 0.3s forwards;
  }

  @keyframes request-loading {
    to {
      opacity: 1;
    }
  }
</style>
