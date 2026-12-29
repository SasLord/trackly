<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';

  // Вместо ленты, пока старая переписка не перенесена (D-26, UI-SPEC §8.1). Кнопки нет: повторить
  // перенос может только запуск программы.
  let { isAdmin }: { isAdmin: boolean } = $props();
</script>

<div class="notice">
  <span class="ico"><Icon name="warning" size={48} /></span>
  <h2>Переписка ещё не перенесена</h2>
  <p>
    После обновления не удалось перенести сообщения в новый чат. Прежняя переписка сохранена, с
    заявкой можно работать как обычно. Trackly попробует перенести её снова при следующем запуске.
  </p>
  {#if isAdmin}<p>Причина записана в журнал работы программы.</p>{/if}
</div>

<style>
  .notice {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--lk-space-2);
    max-width: 480px;
    color: var(--lk-text-2);
    font-size: 14px;
    text-align: center;
  }

  .ico {
    display: inline-flex;
    color: var(--lk-warning-text);
  }

  h2 {
    margin: 0;
    color: var(--lk-text);
    font-size: 16px;
    font-weight: 600;
    line-height: 1.4;
  }

  p {
    margin: 0;
  }
</style>
