<script lang="ts">
  // Вкладка «Заявки» (Фаза 57, UI-SPEC §2, §3): панель списка и место карточки. Смонтирована, пока
  // пользователь вошёл; прячет её App атрибутом hidden, поэтому состояние переживает уход с вкладки.
  import RequestsSidebar from './RequestsSidebar.svelte';
</script>

<div class="requests">
  <RequestsSidebar />
  <section class="card" aria-label="Заявка"></section>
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

  .card {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
</style>
