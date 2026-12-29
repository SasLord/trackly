<script lang="ts">
  // Промежуточный экран перед чужой беседой (фаза 52, план 14; ADM-04, D-05, UI-SPEC §5.3).
  // Чужая беседа не открывается лентой сразу: один просмотр = одно нажатие «Открыть беседу» =
  // ровно одна запись журнала. Фокус при появлении — на заголовке (tabindex=-1), поэтому
  // случайный Enter беседу не открывает. Esc = «Назад». id беседы в адрес не кладётся.
  // Заявка (Фаза 56, UI-SPEC §10.2) открывается этим же экраном, со своими словами.
  import { onMount } from 'svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import {
    modApi,
    type ModConversationOpenResponse,
    type ModConversationRowDto,
    type ModRequestRowDto,
  } from '@trackly/chatmod/modApi';
  import {
    requestParticipantsLabel,
    requestTitle,
    rowParticipantsLabel,
  } from '@trackly/chatmod/investigationView';
  import { modeStore } from '@trackly/chatmod/modeStore.svelte';
  import {
    BACK_BUTTON,
    OPEN_TITLE,
    OPEN_TITLE_OWN,
    OPEN_BUTTON,
    OPEN_REQUEST_BUTTON,
    OPEN_TITLE_REQUEST,
    OPEN_TITLE_REQUEST_DELETED,
    TOAST_OPEN_REQUEST_FAILED,
    TOAST_OPEN_LOGGED,
    TOAST_OPEN_FAILED,
    openConversationLine,
    openParticipantsLine,
  } from '@trackly/chatmod/texts';

  interface Props {
    row: ModConversationRowDto | ModRequestRowDto;
    /** «Назад» и Esc: вернуться к списку (фокус на ссылку беседы возвращает родитель). */
    onBack: () => void;
    /** Беседа открыта (запись в журнале сделана): результат уходит в чужую ленту. */
    onOpened: (res: ModConversationOpenResponse) => void;
  }
  const { row, onBack, onOpened }: Props = $props();

  const request = $derived('requestId' in row ? row : null);
  const conversation = $derived('requestId' in row ? null : row);

  // Точку после инициалов ставит сама фраза.
  const requestParticipants = $derived(
    request ? requestParticipantsLabel(request).replace(/\.$/, '') : '',
  );

  let opening = $state(false);
  let headingEl = $state<HTMLElement | null>(null);

  onMount(() => {
    headingEl?.focus();
  });

  async function open() {
    if (opening) return;
    opening = true;
    try {
      const res = await modApi.conversationOpen('requestId' in row ? row.conversationId : row.id);
      pushToast('success', TOAST_OPEN_LOGGED);
      onOpened(res);
    } catch {
      // Режим выключился (409): хук транспорта уже сообщил и вернул карточку режима.
      if (modeStore.state === 'on')
        pushToast('error', request ? TOAST_OPEN_REQUEST_FAILED : TOAST_OPEN_FAILED);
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
    {#if request?.requestDeleted}{OPEN_TITLE_REQUEST_DELETED}{:else if request}{OPEN_TITLE_REQUEST}{:else if conversation?.foreign}{OPEN_TITLE}{:else}{OPEN_TITLE_OWN}{/if}
  </h2>
  {#if request}
    <p class="line">{requestTitle(request.requestId, request.requestType)}</p>
    <p class="line secondary">{openParticipantsLine(requestParticipants)}</p>
  {:else if conversation}
    <p class="line">{openConversationLine(conversation.title)}</p>
    <p class="line secondary">{openParticipantsLine(rowParticipantsLabel(conversation))}</p>
  {/if}
  <div class="actions">
    <Button variant="primary" loading={opening} onclick={() => void open()}
      >{#if request}{OPEN_REQUEST_BUTTON}{:else}{OPEN_BUTTON}{/if}</Button
    >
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
