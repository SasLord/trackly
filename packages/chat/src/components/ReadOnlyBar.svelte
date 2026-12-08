<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';

  // Полоса вместо поля ввода в беседе только для чтения (UI-SPEC §7.12, CHT-12).
  let { reason = null }: { reason?: string | null } = $props();

  const text = $derived(
    reason === 'left'
      ? 'Вас исключили из комнаты. Новые сообщения не приходят.'
      : reason === 'archived'
        ? 'Комната в архиве. Писать в неё нельзя, история сохранена.'
        : reason === 'peer_disabled'
          ? 'Пользователь отключён. Диалог доступен только для чтения.'
          : 'Эта беседа доступна только для чтения.',
  );
</script>

<div class="bar" role="status" data-readonly={reason ?? 'unknown'}>
  <Icon name="lock" size={16} />
  <span>{text}</span>
</div>

<style>
  .bar {
    flex: none;
    min-height: 48px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--lk-space-2);
    padding: 0 var(--lk-space-4);
    background: var(--lk-sunken);
    color: var(--lk-text-2);
    text-align: center;
  }
</style>
