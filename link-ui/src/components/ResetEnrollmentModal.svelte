<script lang="ts">
  // G-4: подтверждение сброса подключения (T-44-G4-04). Фокус по умолчанию на «Отмена».
  // Запрет при машинном конфиге держит ядро (reset_forbidden); UI лишь скрывает пункт.
  import { tick } from 'svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import { resetEnrollment } from '../lib/linkApi';

  interface Props {
    open: boolean;
    onClose: () => void;
  }

  const { open, onClose }: Props = $props();

  let busy = $state(false);
  let error = $state<string | null>(null);

  $effect(() => {
    if (open) error = null;
  });

  // Фокус по умолчанию на «Отмена»: LkModal фокусирует первый элемент, перебиваем после него.
  $effect(() => {
    if (!open) return;
    void tick().then(() => {
      document.querySelector<HTMLElement>('.reset-cancel button')?.focus();
    });
  });

  async function doReset() {
    busy = true;
    error = null;
    try {
      await resetEnrollment();
      onClose();
    } catch (e) {
      error = (e as { message: string }).message;
    } finally {
      busy = false;
    }
  }
</script>

<LkModal
  {open}
  title="Подключиться заново?"
  width={480}
  onClose={() => {
    if (!busy) onClose();
  }}
>
  <p class="body">
    Текущее подключение к серверу будет забыто: выход из учётной записи и удаление данных этого
    компьютера. Для нового подключения понадобится код приглашения от администратора.
  </p>
  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
  {#snippet footer()}
    <span class="reset-cancel">
      <LkButton variant="secondary" disabled={busy} onclick={onClose}>Отмена</LkButton>
    </span>
    <LkButton variant="danger" loading={busy} onclick={doReset}>Подключиться заново</LkButton>
  {/snippet}
</LkModal>

<style lang="scss">
  .body {
    margin: 0;
    font-size: var(--lk-fs-body);
    color: var(--lk-text);
  }

  .error {
    margin: var(--lk-space-2) 0 0;
    font-size: var(--lk-fs-body);
    color: var(--lk-danger-text);
  }
</style>
