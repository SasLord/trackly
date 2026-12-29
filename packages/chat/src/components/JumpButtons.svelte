<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';

  // Переходы по ленте (UI-SPEC §7.4): пилюля «К непрочитанным» сверху и круглая «↓» со счётчиком.
  let {
    showUnread,
    showDown,
    newCount = 0,
    countLabel = 'Новых сообщений',
    showReaction = false,
    reactionCount = 0,
    onunread,
    ondown,
    onreaction,
  }: {
    showUnread: boolean;
    showDown: boolean;
    newCount?: number;
    /** Подпись счётчика для чтения с экрана; в ветке с событиями - «Новых» (Фаза 56). */
    countLabel?: string;
    /** Есть непрочитанная реакция вне видимой области (UI-SPEC §3.4). */
    showReaction?: boolean;
    reactionCount?: number;
    onunread: () => void;
    ondown: () => void;
    onreaction?: () => void;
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
      <span class="cnt" aria-label="{countLabel}: {newCount}"
        >{newCount > 99 ? '99+' : newCount}</span
      >
    {/if}
  </button>
{/if}
{#if showReaction}
  <button
    type="button"
    class="react"
    class:react--up={showDown}
    aria-label="К непрочитанной реакции"
    title="К непрочитанной реакции"
    onclick={() => onreaction?.()}
  >
    <Icon name="heart" size={16} />
    {#if reactionCount > 0}
      <span class="rcnt">{reactionCount > 99 ? '99+' : reactionCount}</span>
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

  .react {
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
    color: var(--lk-text-2);
    box-shadow: var(--lk-shadow-1);
    cursor: pointer;
  }

  /* Над «↓» с зазором 8px. */
  .react--up {
    bottom: 52px;
  }

  .rcnt {
    position: absolute;
    top: -8px;
    right: -6px;
    min-width: 20px;
    height: 20px;
    padding: 0 5px;
    border-radius: 999px;
    background: var(--lk-accent);
    color: var(--lk-on-accent);
    font-size: 11px;
    font-weight: 600;
    line-height: 20px;
    text-align: center;
    font-variant-numeric: tabular-nums;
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
  .down:focus-visible,
  .react:focus-visible {
    outline: none;
    box-shadow:
      var(--lk-shadow-1),
      0 0 0 2px var(--lk-focus);
  }
</style>
