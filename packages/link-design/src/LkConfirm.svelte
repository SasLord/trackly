<script lang="ts">
  import { tick } from 'svelte';
  import LkButton from './LkButton.svelte';
  import LkModal from './LkModal.svelte';

  // Подтверждение ДС Link (UI-SPEC §13) на LkModal 480: фокус на «Отмена», Esc = «Отмена»,
  // справа secondary «Отмена» и деструктивная кнопка. Повторное нажатие блокируется на время
  // выполнения onconfirm.
  let {
    open,
    title,
    text,
    confirmLabel,
    cancelLabel = 'Отмена',
    danger = false,
    onconfirm,
    oncancel,
  }: {
    open: boolean;
    title: string;
    text: string;
    confirmLabel: string;
    cancelLabel?: string;
    danger?: boolean;
    onconfirm: () => void | Promise<void>;
    oncancel: () => void;
  } = $props();

  let busy = $state(false);
  let cancelWrap = $state<HTMLElement | null>(null);

  $effect(() => {
    if (!open) return;
    // Два такта: LkModal сам ставит фокус на первый элемент, «Отмена» должна быть позже.
    void tick()
      .then(() => tick())
      .then(() => cancelWrap?.querySelector<HTMLElement>('button')?.focus());
  });

  async function runConfirm(): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      await onconfirm();
    } finally {
      busy = false;
    }
  }

  function cancel(): void {
    if (!busy) oncancel();
  }
</script>

<LkModal {open} {title} width={480} onClose={cancel}>
  <p class="text">{text}</p>
  {#snippet footer()}
    <span bind:this={cancelWrap}>
      <LkButton variant="secondary" disabled={busy} onclick={cancel}>{cancelLabel}</LkButton>
    </span>
    <LkButton variant={danger ? 'danger' : 'primary'} loading={busy} onclick={runConfirm}>
      {confirmLabel}
    </LkButton>
  {/snippet}
</LkModal>

<style>
  .text {
    margin: 0;
    color: var(--lk-text);
    line-height: 1.5;
    /* Имя файла без пробелов не выходит за окно. */
    overflow-wrap: anywhere;
  }
</style>
