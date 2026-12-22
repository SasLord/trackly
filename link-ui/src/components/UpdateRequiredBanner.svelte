<script lang="ts">
  // W-2: версия протокола сервера не совпала с версией Link. Link запрашивает
  // проверку обновления сам; плашка объясняет, почему часть функций недоступна.
  import LkCallout from '@trackly/link-design/LkCallout.svelte';
</script>

<div class="banner">
  <LkCallout tone="warning" align="center">
    <span class="text">Версия Link не подходит к серверу. Обновите Link.</span>
  </LkCallout>
</div>

<style>
  .banner {
    grid-column: 1 / -1;
  }

  .text {
    flex: 1;
    min-width: 0;
  }
</style>
