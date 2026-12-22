<script lang="ts">
  // Подвкладка «Расследование» (фаза 52, план 06; ADM-04, UI-SPEC §5.1, §7). В этом плане
  // только карточка режима: состояния unknown / error / off / offAuto / on. Список бесед
  // (состояние on) наполняет план 14. Подтверждение включения — Modal (D-03: поле ввода не
  // спрашивается, только флаг). Состояние берётся из стора, который сверяется с сервером (D-01).
  import { tick } from 'svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Modal from '@trackly/kit/components/Modal.svelte';
  import Spinner from '@trackly/kit/components/Spinner.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { modeStore, refresh, setEnabled } from './modeStore.svelte';

  let confirmOpen = $state(false);
  let enabling = $state(false);
  // «Режим выключился: час без просмотров…» держится до ухода с вкладки.
  let autoNote = $state(modeStore.state === 'offAuto');
  let cardEl = $state<HTMLElement | null>(null);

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
  {:else}
    <div class="conversations-region" data-mod-sub="investigation-list"></div>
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
    flex: 1 1 auto;
    min-height: 0;
  }
</style>
