<script lang="ts">
  // Промежуточный экран перед чужой беседой в Link (фаза 52, план 49; D-25, ADM-04, D-05,
  // UI-SPEC §5.3, §13.6). Один просмотр = одно нажатие «Открыть беседу» = одна запись журнала.
  // Фокус при появлении — на заголовке, поэтому случайный Enter беседу не открывает. Esc = «Назад».
  import { onMount } from 'svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import { showChatToast } from '@trackly/chat/toast.svelte';
  import { participantsLabel } from '@trackly/chatmod/investigationView';
  import {
    modApi,
    type ModConversationOpenResponse,
    type ModConversationRowDto,
  } from '@trackly/chatmod/modApi';
  import { modeStore } from '@trackly/chatmod/modeStore.svelte';
  import {
    BACK_BUTTON,
    OPEN_BUTTON,
    OPEN_TITLE,
    OPEN_TITLE_OWN,
    openConversationLine,
    openParticipantsLine,
    TOAST_OPEN_FAILED,
    TOAST_OPEN_LOGGED,
  } from '@trackly/chatmod/texts';
  import { moderation } from '../../lib/moderation.svelte';

  interface Props {
    row: ModConversationRowDto;
    /** «Назад» и Esc: вернуться к списку. */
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

  async function open(): Promise<void> {
    if (opening || moderation.offline) return;
    opening = true;
    try {
      const res = await modApi.conversationOpen(row.id);
      showChatToast('info', TOAST_OPEN_LOGGED);
      onOpened(res);
    } catch {
      // 409 (режим выключен) и ролевой 403 разбирает транспорт: своей ошибки тут нет.
      if (modeStore.state === 'on' && moderation.canModerate)
        showChatToast('error', TOAST_OPEN_FAILED);
      opening = false;
    }
  }

  function onKeydown(e: KeyboardEvent): void {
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
    <LkButton
      variant="primary"
      loading={opening}
      disabled={moderation.offline}
      onclick={() => void open()}>{OPEN_BUTTON}</LkButton
    >
    <LkButton variant="secondary" disabled={opening} onclick={onBack}>{BACK_BUTTON}</LkButton>
  </div>
</section>

<style>
  .card {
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

  .title {
    margin: 0;
    color: var(--lk-text);
    font-size: 16px;
    font-weight: 600;
  }

  .title:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
    border-radius: var(--lk-radius-sm);
  }

  .line {
    margin: 0;
    color: var(--lk-text);
    font-size: 14px;
    overflow-wrap: anywhere;
  }

  .secondary {
    color: var(--lk-text-2);
    line-height: 1.5;
  }

  .actions {
    display: flex;
    gap: 8px;
  }
</style>
