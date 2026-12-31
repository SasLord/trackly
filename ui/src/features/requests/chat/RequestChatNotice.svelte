<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import { NOT_MIGRATED_TEXT } from '@trackly/requests/chat/threadTexts';

  // Вместо ленты, пока старая переписка не перенесена (D-26, UI-SPEC §8.1). Кнопки нет: повторить
  // перенос может только запуск программы.
  let { isAdmin }: { isAdmin: boolean } = $props();
</script>

<div class="notice">
  <span class="ico"><Icon name="warning" size={48} /></span>
  <h2>{NOT_MIGRATED_TEXT.title}</h2>
  <p>{NOT_MIGRATED_TEXT.body}</p>
  {#if isAdmin}<p>{NOT_MIGRATED_TEXT.admin}</p>{/if}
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
