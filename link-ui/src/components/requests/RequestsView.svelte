<script lang="ts">
  // Вкладка «Заявки» (Фаза 57, UI-SPEC §2, §3): панель списка и место карточки. Смонтирована, пока
  // пользователь вошёл; прячет её App атрибутом hidden, поэтому состояние переживает уход с вкладки.
</script>

<div class="requests">
  <aside class="side" aria-label="Заявки"></aside>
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

  .side {
    flex: none;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    width: 320px;
    min-height: 0;
    background: var(--lk-side);
    color: var(--lk-side-text);
    border-right: 1px solid var(--lk-border);
  }

  .card {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
</style>
