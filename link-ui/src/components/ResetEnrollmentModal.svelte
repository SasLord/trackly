<script lang="ts">
  // G-4: подтверждение сброса подключения (T-44-G4-04). Фокус по умолчанию на «Отмена».
  // Запрет при машинном конфиге держит ядро (reset_forbidden); UI лишь скрывает пункт.
  import Modal from '@trackly/kit/components/Modal.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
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

<Modal
  {open}
  title="Подключиться заново?"
  size="md"
  initialFocus=".reset-cancel button"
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
      <Button variant="secondary" disabled={busy} onclick={onClose}>Отмена</Button>
    </span>
    <Button variant="destructive" loading={busy} onclick={doReset}>Подключиться заново</Button>
  {/snippet}
</Modal>

<style lang="scss">
  .body {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);
  }

  .error {
    margin: var(--tr-space-sm) 0 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-danger-text);
  }
</style>
