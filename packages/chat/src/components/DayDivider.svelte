<script lang="ts">
  import { dayLabel } from '../policies/dates';

  // Разделитель дня (UI-SPEC §7.3): линия, подпись по центру; подпись прилипает к верху ленты.
  let { tsSec, nowSec }: { tsSec: number; nowSec: number } = $props();
</script>

<div class="day" role="separator">
  <span class="line"></span>
  <span class="label">{dayLabel(tsSec, nowSec)}</span>
  <span class="line"></span>
</div>

<style>
  .day {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 24px 0;
    padding: 0 16px;
    /* Прилипшая строка закрывает текст, проезжающий под ней. */
    background: var(--lk-bg);
  }

  .line {
    flex: 1;
    height: 1px;
    background: var(--lk-border);
  }

  .label {
    padding: 2px 8px;
    border-radius: var(--lk-radius-md);
    background: var(--lk-bg);
    color: var(--lk-text-3);
    font-size: 12px;
    font-weight: 600;
  }
</style>
