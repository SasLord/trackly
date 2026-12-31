<script lang="ts">
  // Вкладка «Заявки» (Фаза 57, UI-SPEC §2, §3): панель списка и карточка. Смонтирована, пока
  // пользователь вошёл; прячет её App атрибутом hidden, поэтому состояние переживает уход с вкладки.
  import RequestCard from './RequestCard.svelte';
  import RequestsSidebar from './RequestsSidebar.svelte';
</script>

<div class="requests">
  <RequestsSidebar />
  <RequestCard />
</div>

<style lang="scss">
  .requests {
    flex: 1;
    display: flex;
    min-width: 0;
    min-height: 0;
    background: var(--lk-bg);
    color: var(--lk-text);
  }
</style>
