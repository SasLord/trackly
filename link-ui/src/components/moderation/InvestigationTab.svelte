<script lang="ts">
  // Вкладка «Расследование» в Link (фаза 52, план 49; D-25, ADM-04, UI-SPEC §5.1–§5.3, §13.6).
  // Тот же объём и тексты, что в Trackly: карточка режима, список бесед, промежуточный экран перед
  // чужой беседой и чужая лента. Режим решает сервер; стор только отображает его ответ.
  import { onDestroy, tick } from 'svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkConfirm from '@trackly/link-design/LkConfirm.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { showChatToast } from '@trackly/chat/toast.svelte';
  import { TEXT_RETRY } from '@trackly/chatmod/foreignFeedView';
  import type { ModConversationOpenResponse, ModConversationRowDto } from '@trackly/chatmod/modApi';
  import { modeStore, refresh, registerClear, setEnabled } from '@trackly/chatmod/modeStore.svelte';
  import {
    ENABLE_BUTTON,
    ENABLE_CONFIRM_TEXT,
    ENABLE_CONFIRM_TITLE,
    MODE_AUTO_OFF_NOTE,
    MODE_CHECK_FAILED,
    MODE_OFF_TEXT,
    MODE_OFF_TITLE,
    TOAST_ENABLE_FAILED,
  } from '@trackly/chatmod/texts';
  import { moderation } from '../../lib/moderation.svelte';
  import ConversationsList from './ConversationsList.svelte';
  import ForeignFeedScreen from './ForeignFeedScreen.svelte';
  import OpenConversationCard from './OpenConversationCard.svelte';

  let confirmOpen = $state(false);
  // «Режим выключился: час без просмотров…» держится до ухода с вкладки.
  let autoNote = $state(modeStore.state === 'offAuto');
  let cardEl = $state<HTMLElement | null>(null);

  // Экран внутри вкладки: список -> промежуточный экран -> открытая беседа. Список остаётся
  // смонтированным под экраном, поэтому поиск и прокрутка сохраняются.
  let view = $state<'list' | 'card' | 'opened'>('list');
  let selected = $state<ModConversationRowDto | null>(null);
  let opened = $state<ModConversationOpenResponse | null>(null);
  let listRef = $state<{ focusRow: (id: number) => void } | null>(null);

  const offline = $derived(moderation.offline);
  const isOff = $derived(modeStore.state === 'off' || modeStore.state === 'offAuto');
  const isPending = $derived(modeStore.state === 'unknown' || modeStore.state === 'loading');

  function selectForeign(row: ModConversationRowDto): void {
    selected = row;
    view = 'card';
  }

  async function backToList(): Promise<void> {
    const id = selected?.id;
    view = 'list';
    selected = null;
    opened = null;
    await tick();
    if (id !== undefined) listRef?.focusRow(id);
  }

  function onOpened(res: ModConversationOpenResponse): void {
    opened = res;
    view = 'opened';
  }

  // Режим выключился (или ещё не включён): чужое забывается, экран возвращается к списку.
  $effect(() => {
    if (modeStore.state !== 'on') {
      view = 'list';
      selected = null;
      opened = null;
    }
  });
  const offClear = registerClear(() => {
    view = 'list';
    selected = null;
    opened = null;
  });
  onDestroy(offClear);

  $effect(() => {
    if (modeStore.state === 'offAuto') autoNote = true;
    else if (modeStore.state === 'on') autoNote = false;
  });

  // Без связи включить нечего: открытое подтверждение закрывается.
  $effect(() => {
    if (offline) confirmOpen = false;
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

  async function confirmEnable(): Promise<void> {
    if (offline) return;
    try {
      await setEnabled(true);
      confirmOpen = false;
      // Фокус — в поиск списка бесед.
      await tick();
      document.getElementById('mod-conversations-search')?.focus();
    } catch {
      // Права отозваны: тост уже показал chatHost, экран закрывается.
      if (!moderation.canModerate) return;
      showChatToast('error', TOAST_ENABLE_FAILED);
    }
  }
</script>

<div class="mod-tab" data-tab="investigation">
  {#if isPending}
    <div class="centered">
      <LkSpinner size={24} />
    </div>
  {:else if modeStore.state === 'error'}
    <div class="error-block" role="alert">
      <p class="error-text">{MODE_CHECK_FAILED}</p>
      <LkButton variant="secondary" disabled={offline} onclick={() => void refresh()}
        >{TEXT_RETRY}</LkButton
      >
    </div>
  {:else if isOff}
    <div class="mode-card" bind:this={cardEl}>
      {#if autoNote}
        <p class="auto-note">{MODE_AUTO_OFF_NOTE}</p>
      {/if}
      <h2 class="mode-title">{MODE_OFF_TITLE}</h2>
      <p class="mode-text">{MODE_OFF_TEXT}</p>
      <LkButton variant="secondary" disabled={offline} onclick={() => (confirmOpen = true)}
        >{ENABLE_BUTTON}</LkButton
      >
    </div>
  {:else if modeStore.state === 'on'}
    <div class="region">
      <div class="list-layer" class:covered={view !== 'list'} inert={view !== 'list'}>
        <ConversationsList bind:this={listRef} onSelectForeign={selectForeign} />
      </div>
      {#if view === 'card' && selected}
        <div class="overlay">
          <OpenConversationCard row={selected} onBack={() => void backToList()} {onOpened} />
        </div>
      {:else if view === 'opened' && opened}
        <div class="overlay">
          <ForeignFeedScreen {opened} onBack={() => void backToList()} />
        </div>
      {/if}
    </div>
  {/if}
</div>

<LkConfirm
  open={confirmOpen}
  title={ENABLE_CONFIRM_TITLE}
  text={ENABLE_CONFIRM_TEXT}
  confirmLabel={ENABLE_BUTTON}
  onconfirm={confirmEnable}
  oncancel={() => (confirmOpen = false)}
/>

<style>
  .mod-tab {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
  }

  .centered {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .error-block {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }

  .error-text {
    margin: 0;
    color: var(--lk-text);
    font-size: 14px;
  }

  .mode-card {
    align-self: flex-start;
    max-width: 560px;
    padding: 16px;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-lg);
    background: var(--lk-surface);
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }

  .auto-note,
  .mode-title,
  .mode-text {
    margin: 0;
    color: var(--lk-text);
    font-size: 14px;
  }

  .mode-title {
    font-size: 16px;
    font-weight: 600;
  }

  .mode-text {
    color: var(--lk-text-2);
    line-height: 1.5;
  }

  .region {
    position: relative;
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
  }

  .list-layer {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
  }

  /* Под промежуточным экраном список остаётся в разметке (прокрутка и поиск сохраняются). */
  .list-layer.covered {
    visibility: hidden;
  }

  /* R-2: подложка поверх области содержимого — фоном самой области. */
  .overlay {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--lk-bg);
  }
</style>
