<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';

  // Переходы по ленте (UI-SPEC §7.4): пилюля «К непрочитанным» сверху и круглая «↓» со счётчиком.
  let {
    showUnread,
    showDown,
    newCount = 0,
    onunread,
    ondown,
  }: {
    showUnread: boolean;
    showDown: boolean;
    newCount?: number;
    onunread: () => void;
    ondown: () => void;
  } = $props();
</script>

{#if showUnread}
  <button type="button" class="pill" onclick={onunread}>
    <Icon name="arrow-up" size={14} />
    <span>К непрочитанным</span>
  </button>
{/if}
{#if showDown}
  <button type="button" class="down" aria-label="К последним сообщениям" onclick={ondown}>
    <Icon name="arrow-down" size={18} />
    {#if newCount > 0}
      <span class="cnt" aria-label="Новых сообщений: {newCount}"
        >{newCount > 99 ? '99+' : newCount}</span
      >
    {/if}
  </button>
{/if}

<style>
  .pill {
    position: absolute;
    top: 8px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 3;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 4px 12px;
    border: 1px solid var(--lk-border);
    border-radius: 999px;
    background: var(--lk-surface);
    color: var(--lk-text);
    box-shadow: var(--lk-shadow-1);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .down {
    position: absolute;
    right: 16px;
    bottom: 12px;
    z-index: 3;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 1px solid var(--lk-border);
    border-radius: 50%;
    background: var(--lk-surface);
    color: var(--lk-text);
    box-shadow: var(--lk-shadow-1);
    cursor: pointer;
  }

  .cnt {
    position: absolute;
    top: -8px;
    right: -6px;
    min-width: 18px;
    padding: 0 5px;
    border-radius: 999px;
    background: var(--lk-accent);
    color: var(--lk-on-accent);
    font-size: 11px;
    font-weight: 600;
    line-height: 18px;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }

  .pill:focus-visible,
  .down:focus-visible {
    outline: none;
    box-shadow:
      var(--lk-shadow-1),
      0 0 0 2px var(--lk-focus);
  }
</style>
