<script lang="ts">
  // Промежуточный экран перед чужой беседой (фаза 52, план 14; ADM-04, D-05, UI-SPEC §5.3).
  // Чужая беседа не открывается лентой сразу: один просмотр = одно нажатие «Открыть беседу» =
  // ровно одна запись журнала. Фокус при появлении — на заголовке (tabindex=-1), поэтому
  // случайный Enter беседу не открывает. Esc = «Назад». id беседы в адрес не кладётся.
  import { onMount } from 'svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import {
    modApi,
    type ModConversationOpenResponse,
    type ModConversationRowDto,
  } from '@trackly/chatmod/modApi';
  import { participantsLabel } from '@trackly/chatmod/investigationView';
  import { modeStore } from '@trackly/chatmod/modeStore.svelte';
  import {
    BACK_BUTTON,
    OPEN_TITLE,
    OPEN_TITLE_OWN,
    OPEN_BUTTON,
    TOAST_OPEN_LOGGED,
    TOAST_OPEN_FAILED,
    openConversationLine,
    openParticipantsLine,
  } from '@trackly/chatmod/texts';

  interface Props {
    row: ModConversationRowDto;
    /** «Назад» и Esc: вернуться к списку (фокус на ссылку беседы возвращает родитель). */
    onBack: () => void;
    /** Беседа открыта (запись в журнале сделана): результат уходит в чужую ленту. */
    onOpened: (res: ModConversationOpenResponse) => void;
  }
  const { row, onBack, onOpened }: Props = $props();

  let opening = $state(false);
  let headingEl = $state<HTMLElement | null>(null);

  onMount(() => {
    headingEl?.focus();
  });

  async function open() {
    if (opening) return;
    opening = true;
    try {
      const res = await modApi.conversationOpen(row.id);
      pushToast('success', TOAST_OPEN_LOGGED);
      onOpened(res);
    } catch {
      // Режим выключился (409): хук транспорта уже сообщил и вернул карточку режима.
      if (modeStore.state === 'on') pushToast('error', TOAST_OPEN_FAILED);
      opening = false;
    }
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented || opening) return;
    e.preventDefault();
    onBack();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<section class="card" aria-labelledby="mod-open-title">
  <h2 id="mod-open-title" class="title" tabindex="-1" bind:this={headingEl}>
    {#if row.foreign}{OPEN_TITLE}{:else}{OPEN_TITLE_OWN}{/if}
  </h2>
  <p class="line">{openConversationLine(row.title)}</p>
  <p class="line secondary">
    {openParticipantsLine(participantsLabel(row.participants, row.restCount))}
  </p>
  <div class="actions">
    <Button variant="primary" loading={opening} onclick={() => void open()}>{OPEN_BUTTON}</Button>
    <Button variant="secondary" disabled={opening} onclick={onBack}>{BACK_BUTTON}</Button>
  </div>
</section>

<style lang="scss">
  .card {
    align-self: flex-start;
    max-width: 560px;
    padding: 16px;
    border: 1px solid var(--tr-border);
    border-radius: 8px;
    background: var(--tr-surface);
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--tr-space-sm);
  }

  .title {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
    color: var(--tr-text-primary);

    &:focus-visible {
      outline: none;
      box-shadow: var(--tr-focus-ring, 0 0 0 2px var(--tr-accent));
      border-radius: 4px;
    }
  }

  .line {
    margin: 0;
    font-size: 14px;
    color: var(--tr-text-primary);
    overflow-wrap: anywhere;
  }

  .secondary {
    color: var(--tr-text-secondary);
    line-height: 1.5;
  }

  .actions {
    display: flex;
    gap: 8px;
  }
</style>
