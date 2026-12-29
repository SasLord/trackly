<script lang="ts">
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import { deleteMessage } from '../stores/messageActions.svelte';

  // Подтверждение удаления своего сообщения (UI-SPEC §13, S-12, D-05). Фокус по умолчанию на
  // «Отмена» (первая кнопка подвала: LkModal фокусирует первый фокусируемый элемент), Esc = «Отмена».
  // Отмены после подтверждения нет. При ошибке модалка остаётся (тост показывает стор).
  let {
    open,
    conversationId,
    messageId,
    filesNote = null,
    onClose,
  }: {
    open: boolean;
    conversationId: number;
    messageId: number;
    /** Что станет с файлами сообщения; null - строки нет. */
    filesNote?: string | null;
    onClose: () => void;
  } = $props();

  let busy = $state(false);

  async function submit(): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      if (await deleteMessage(conversationId, messageId)) onClose();
    } finally {
      busy = false;
    }
  }
</script>

<LkModal {open} title="Удалить сообщение?" width={480} {onClose}>
  <p class="text">
    Сообщение исчезнет у всех участников. Вместо него останется пометка «Сообщение удалено».
  </p>
  {#if filesNote}<p class="text note">{filesNote}</p>{/if}
  {#snippet footer()}
    <LkButton variant="secondary" onclick={onClose}>Отмена</LkButton>
    <LkButton variant="danger" loading={busy} onclick={submit}>Удалить</LkButton>
  {/snippet}
</LkModal>

<style>
  .text {
    margin: 0;
    color: var(--lk-text);
  }

  .note {
    margin-top: var(--lk-space-2);
  }
</style>
