<script lang="ts">
  // UI-SPEC §6.8: плашка «Нет связи с сервером». Обратного отсчёта нет.
  import LkCallout from '@trackly/link-design/LkCallout.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import { retryNow } from '../lib/linkApi';

  let loading = $state(false);

  async function retry() {
    loading = true;
    try {
      await retryNow();
    } catch {
      // неудача: плашка остаётся, отдельной ошибки нет
    } finally {
      loading = false;
    }
  }
</script>

<div class="banner">
  <LkCallout tone="warning" align="center">
    <span class="row">
      <span class="text">Нет связи с сервером · переподключение…</span>
      <LkButton variant="secondary" {loading} onclick={retry}>Повторить сейчас</LkButton>
    </span>
  </LkCallout>
</div>

<style>
  .banner {
    grid-column: 1 / -1;
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
  }

  .text {
    flex: 1;
    min-width: 0;
  }
</style>
