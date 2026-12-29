<script lang="ts">
  // Подвкладка «Расследование» (фаза 52, план 06; ADM-04, UI-SPEC §5.1, §7). В этом плане
  // карточка режима (unknown / error / off / offAuto) и, при включённом режиме, список бесед с
  // промежуточным экраном перед чужой беседой (план 14, D-05). Подтверждение включения — Modal (D-03: поле ввода не
  // спрашивается, только флаг). Состояние берётся из стора, который сверяется с сервером (D-01).
  import { onDestroy, tick } from 'svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Modal from '@trackly/kit/components/Modal.svelte';
  import Spinner from '@trackly/kit/components/Spinner.svelte';
  import Tabs from '@trackly/kit/components/Tabs.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import ConversationsList from './ConversationsList.svelte';
  import ForeignFeed from './ForeignFeed.svelte';
  import OpenConversationCard from './OpenConversationCard.svelte';
  import RequestsModList from './RequestsModList.svelte';
  import type {
    ModConversationOpenResponse,
    ModConversationRowDto,
    ModRequestRowDto,
  } from '@trackly/chatmod/modApi';
  import { modeStore, refresh, registerClear, setEnabled } from '@trackly/chatmod/modeStore.svelte';
  import {
    CANCEL_BUTTON,
    ENABLE_BUTTON,
    ENABLE_CONFIRM_TITLE,
    ENABLE_CONFIRM_TEXT,
    LIST_CONVERSATIONS,
    LIST_REQUESTS,
    LIST_SWITCH_LABEL,
    TOAST_ENABLE_FAILED,
    MODE_CHECK_FAILED,
    MODE_AUTO_OFF_NOTE,
    MODE_OFF_TITLE,
    MODE_OFF_TEXT,
  } from '@trackly/chatmod/texts';
  import { TEXT_RETRY } from '@trackly/chatmod/foreignFeedView';

  let confirmOpen = $state(false);
  let enabling = $state(false);
  // «Режим выключился: час без просмотров…» держится до ухода с вкладки.
  let autoNote = $state(modeStore.state === 'offAuto');
  let cardEl = $state<HTMLElement | null>(null);

  // Экран внутри вкладки (в адрес не попадает): список -> промежуточный экран -> открытая беседа.
  // Список остаётся смонтированным под экраном, поэтому поиск и прокрутка сохраняются.
  let view = $state<'list' | 'card' | 'opened'>('list');
  let selected = $state<ModConversationRowDto | ModRequestRowDto | null>(null);
  let opened = $state<ModConversationOpenResponse | null>(null);
  let listRef = $state<{ focusRow: (id: number) => void } | null>(null);
  let requestsRef = $state<{ focusRow: (id: number) => void } | null>(null);

  // «Беседы / Заявки» (Фаза 56, UI-SPEC §10.1). Оба списка смонтированы: поиск и прокрутка
  // скрытого сохраняются. В адрес выбор не пишется.
  const LISTS = [
    { key: 'conversations', label: LIST_CONVERSATIONS },
    { key: 'requests', label: LIST_REQUESTS },
  ];
  let list = $state('conversations');

  function selectForeign(row: ModConversationRowDto | ModRequestRowDto) {
    selected = row;
    view = 'card';
  }

  async function backToList() {
    const row = selected;
    view = 'list';
    opened = null;
    await tick();
    if (row === null) return;
    if ('requestId' in row) requestsRef?.focusRow(row.conversationId);
    else listRef?.focusRow(row.id);
  }

  function onOpened(res: ModConversationOpenResponse) {
    // Результат открытия уходит в чужую ленту (ForeignFeed); id беседы в адрес не попадает.
    opened = res;
    view = 'opened';
  }

  // Режим выключился (или ещё не включён): чужое забывается, экран возвращается к списку.
  $effect(() => {
    if (modeStore.state !== 'on') {
      view = 'list';
      list = 'conversations';
      selected = null;
      opened = null;
    }
  });
  const offClear = registerClear(() => {
    opened = null;
  });
  onDestroy(offClear);

  const isOff = $derived(modeStore.state === 'off' || modeStore.state === 'offAuto');
  const isPending = $derived(modeStore.state === 'unknown' || modeStore.state === 'loading');

  $effect(() => {
    if (modeStore.state === 'offAuto') autoNote = true;
    else if (modeStore.state === 'on') autoNote = false;
  });

  // Фокус на «Включить режим», когда режим выключился при открытой вкладке.
  let prevState = modeStore.state;
  $effect(() => {
    const now = modeStore.state;
    const was = prevState;
    prevState = now;
    if (was === 'on' && (now === 'off' || now === 'offAuto')) {
      void tick().then(() => cardEl?.querySelector<HTMLElement>('button')?.focus());
    }
  });

  async function confirmEnable() {
    if (enabling) return;
    enabling = true;
    try {
      await setEnabled(true);
      confirmOpen = false;
      // Фокус — в поиск списка бесед (поле появляется в плане 14).
      await tick();
      document.getElementById('mod-conversations-search')?.focus();
    } catch {
      pushToast('error', TOAST_ENABLE_FAILED);
    } finally {
      enabling = false;
    }
  }
</script>

<div class="investigation-tab">
  {#if isPending}
    <div class="centered">
      <Spinner size="lg" />
    </div>
  {:else if modeStore.state === 'error'}
    <div class="error-block" role="alert">
      <p class="error-text">{MODE_CHECK_FAILED}</p>
      <Button variant="secondary" size="sm" onclick={() => void refresh()}>{TEXT_RETRY}</Button>
    </div>
  {:else if isOff}
    <div class="mode-card" bind:this={cardEl}>
      {#if autoNote}
        <p class="auto-note">{MODE_AUTO_OFF_NOTE}</p>
      {/if}
      <h2 class="mode-title">{MODE_OFF_TITLE}</h2>
      <p class="mode-text">
        {MODE_OFF_TEXT}
      </p>
      <Button variant="secondary" onclick={() => (confirmOpen = true)}>{ENABLE_BUTTON}</Button>
    </div>
  {:else if modeStore.state === 'on'}
    <div class="conversations-region" data-mod-sub="investigation-list">
      <div class="list-layer" class:covered={view !== 'list'} inert={view !== 'list'}>
        <div class="list-switch">
          <Tabs variant="segmented" tabs={LISTS} bind:active={list} ariaLabel={LIST_SWITCH_LABEL} />
        </div>
        <div class="lists">
          <div
            class="list-pane"
            class:covered={list !== 'conversations'}
            inert={list !== 'conversations'}
          >
            <ConversationsList bind:this={listRef} onSelectForeign={selectForeign} />
          </div>
          <div class="list-pane" class:covered={list !== 'requests'} inert={list !== 'requests'}>
            <RequestsModList bind:this={requestsRef} onSelect={selectForeign} />
          </div>
        </div>
      </div>
      {#if view === 'card' && selected}
        <div class="overlay">
          <OpenConversationCard row={selected} onBack={() => void backToList()} {onOpened} />
        </div>
      {:else if view === 'opened' && opened}
        <div class="overlay">
          <ForeignFeed {opened} onBack={() => void backToList()} />
        </div>
      {/if}
    </div>
  {/if}
</div>

<Modal
  open={confirmOpen}
  title={ENABLE_CONFIRM_TITLE}
  size="md"
  initialFocus=".enable-cancel button"
  onClose={() => {
    if (!enabling) confirmOpen = false;
  }}
>
  <p class="confirm-body">
    {ENABLE_CONFIRM_TEXT}
  </p>
  {#snippet footer()}
    <span class="enable-cancel">
      <Button variant="secondary" disabled={enabling} onclick={() => (confirmOpen = false)}>
        {CANCEL_BUTTON}
      </Button>
    </span>
    <Button variant="primary" loading={enabling} onclick={() => void confirmEnable()}
      >{ENABLE_BUTTON}</Button
    >
  {/snippet}
</Modal>

<style lang="scss">
  .investigation-tab {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
  }

  .centered {
    display: flex;
    justify-content: center;
    padding: var(--tr-space-xl);
    color: var(--tr-text-secondary);
  }

  .error-block {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--tr-space-sm);
  }

  .error-text {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);
  }

  .mode-card {
    align-self: flex-start;
    max-width: 560px;
    padding: 16px;
    border: 1px solid var(--tr-border);
    border-radius: 8px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--tr-space-sm);
  }

  .auto-note {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);
  }

  .mode-title {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
    color: var(--tr-text-primary);
  }

  .mode-text {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-secondary);
    line-height: 1.5;
  }

  .confirm-body {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);
    line-height: 1.5;
  }

  .conversations-region {
    position: relative;
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
  }

  .list-layer {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
  }

  // Под промежуточным экраном и при выборе другого списка он остаётся в разметке: прокрутка и
  // поиск сохраняются.
  .covered {
    visibility: hidden;
  }

  .list-switch {
    flex: none;
    margin-bottom: 16px;
  }

  .lists {
    position: relative;
    flex: 1 1 auto;
    min-height: 0;
  }

  .list-pane {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
  }

  .overlay {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    background: var(--tr-surface);
  }
</style>
