<script lang="ts">
  // Подвкладка «Расследование» (фаза 52, план 06; ADM-04, UI-SPEC §5.1, §7). В этом плане
  // карточка режима (unknown / error / off / offAuto) и, при включённом режиме, список бесед с
  // промежуточным экраном перед чужой беседой (план 14, D-05). Подтверждение включения — Modal (D-03: поле ввода не
  // спрашивается, только флаг). Состояние берётся из стора, который сверяется с сервером (D-01).
  import { onDestroy, tick } from 'svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Modal from '@trackly/kit/components/Modal.svelte';
  import Spinner from '@trackly/kit/components/Spinner.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import ConversationsList from './ConversationsList.svelte';
  import OpenConversationCard from './OpenConversationCard.svelte';
  import type { ModConversationOpenResponse, ModConversationRowDto } from './modApi';
  import { modeStore, refresh, registerClear, setEnabled } from './modeStore.svelte';

  let confirmOpen = $state(false);
  let enabling = $state(false);
  // «Режим выключился: час без просмотров…» держится до ухода с вкладки.
  let autoNote = $state(modeStore.state === 'offAuto');
  let cardEl = $state<HTMLElement | null>(null);

  // Экран внутри вкладки (в адрес не попадает): список -> промежуточный экран -> открытая беседа.
  // Список остаётся смонтированным под экраном, поэтому поиск и прокрутка сохраняются.
  let view = $state<'list' | 'card' | 'opened'>('list');
  let selected = $state<ModConversationRowDto | null>(null);
  let opened = $state<ModConversationOpenResponse | null>(null);
  let listRef = $state<{ focusRow: (id: number) => void } | null>(null);

  function selectForeign(row: ModConversationRowDto) {
    selected = row;
    view = 'card';
  }

  async function backToList() {
    const id = selected?.id;
    view = 'list';
    opened = null;
    await tick();
    if (id !== undefined) listRef?.focusRow(id);
  }

  function onOpened(res: ModConversationOpenResponse) {
    // Передача результата в чужую ленту (план 52-16): до неё беседа только держится в памяти.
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
      pushToast('error', 'Не удалось включить режим. Повторите.');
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
      <p class="error-text">Не удалось проверить режим расследования.</p>
      <Button variant="secondary" size="sm" onclick={() => void refresh()}>Повторить</Button>
    </div>
  {:else if isOff}
    <div class="mode-card" bind:this={cardEl}>
      {#if autoNote}
        <p class="auto-note">Режим выключился: час без просмотров чужих бесед.</p>
      {/if}
      <h2 class="mode-title">Режим расследования выключен</h2>
      <p class="mode-text">
        В режиме расследования можно открыть чужие диалоги и комнаты. Каждый просмотр записывается в
        журнал аудита.
      </p>
      <Button variant="secondary" onclick={() => (confirmOpen = true)}>Включить режим</Button>
    </div>
  {:else if modeStore.state === 'on'}
    <div class="conversations-region" data-mod-sub="investigation-list">
      <div class="list-layer" class:covered={view !== 'list'} inert={view !== 'list'}>
        <ConversationsList bind:this={listRef} onSelectForeign={selectForeign} />
      </div>
      {#if view === 'card' && selected}
        <div class="overlay">
          <OpenConversationCard row={selected} onBack={() => void backToList()} {onOpened} />
        </div>
      {:else if view === 'opened' && opened}
        <!-- Заглушка до плана 52-16: сюда встанет ForeignFeed с результатом открытия. -->
        <div class="overlay">
          <div class="mode-card">
            <h2 class="mode-title">{opened.conversation.title}</h2>
            <Button variant="secondary" onclick={() => void backToList()}>К списку бесед</Button>
          </div>
        </div>
      {/if}
    </div>
  {/if}
</div>

<Modal
  open={confirmOpen}
  title="Включить режим расследования?"
  size="md"
  initialFocus=".enable-cancel button"
  onClose={() => {
    if (!enabling) confirmOpen = false;
  }}
>
  <p class="confirm-body">
    Вы сможете открывать чужие диалоги и комнаты. Каждый просмотр запишется в журнал аудита.
    Участники не увидят ваших просмотров в «Информации о сообщении».
  </p>
  {#snippet footer()}
    <span class="enable-cancel">
      <Button variant="secondary" disabled={enabling} onclick={() => (confirmOpen = false)}>
        Отмена
      </Button>
    </span>
    <Button variant="primary" loading={enabling} onclick={() => void confirmEnable()}
      >Включить режим</Button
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

    // Под промежуточным экраном список остаётся в разметке (прокрутка и поиск сохраняются).
    &.covered {
      visibility: hidden;
    }
  }

  .overlay {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    background: var(--tr-bg, var(--tr-surface));
  }
</style>
