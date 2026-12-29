<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';

  // Полоса вместо поля ввода в беседе только для чтения (UI-SPEC §7.12, CHT-12).
  // Вариант `inspect` (Фаза 52, §5.4): чужая лента режима расследования, иконка eye.
  let {
    reason = null,
    variant = 'default',
  }: { reason?: string | null; variant?: 'default' | 'inspect' } = $props();

  const inspect = $derived(variant === 'inspect');

  const text = $derived(
    inspect
      ? 'Только просмотр · режим расследования'
      : reason === 'left'
        ? 'Вас исключили из комнаты. Новые сообщения не приходят.'
        : reason === 'archived'
          ? 'Комната в архиве. Писать в неё нельзя, история сохранена.'
          : reason === 'peer_disabled'
            ? 'Пользователь отключён. Диалог доступен только для чтения.'
            : reason === 'request_closed'
              ? 'Заявка закрыта — переписка доступна только для чтения'
              : 'Эта беседа доступна только для чтения.',
  );
</script>

<div class="bar" role="status" data-readonly={inspect ? 'inspect' : (reason ?? 'unknown')}>
  <Icon name={inspect ? 'eye' : 'lock'} size={16} />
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
