<script lang="ts">
  // Каркас вкладки (D-25): содержимое добавляет план 52-48.
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
</script>

<div class="mod-tab" data-tab="rooms">
  <LkSpinner size={24} />
</div>

<style>
  .mod-tab {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    min-height: 0;
  }
</style>
