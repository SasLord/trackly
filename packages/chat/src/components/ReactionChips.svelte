<script lang="ts">
  import { byChar, normalizeEmojiChar, svgUrl } from '../emoji/emojiSet';
  import { chipAction } from '../policies/reactionPolicy';
  import type { ImReaction } from '../types';

  // Чипы реакций под сообщением (UI-SPEC §7.7, MOP-03): эмодзи и счётчик, мой чип подсвечен.
  // Щелчок по чужому чипу ставит ту же реакцию, по своему снимает. В беседе только для чтения
  // (D-11) чипы показываются, но не реагируют. Эмодзи рисуется картинкой из набора или текстом.
  let {
    reactions,
    interactive,
    onToggle,
  }: {
    reactions: ImReaction[];
    interactive: boolean;
    onToggle: (emoji: string, present: boolean) => void;
  } = $props();

  function src(char: string): string {
    const item = byChar.get(normalizeEmojiChar(char));
    return item ? svgUrl(item.hex) : '';
  }
</script>

{#if reactions.length > 0}
  <div class="chips" role="group" aria-label="Реакции">
    {#each reactions as r (r.emoji)}
      {@const url = src(r.emoji)}
      <button
        type="button"
        class="chip"
        class:mine={r.mine}
        disabled={!interactive}
        aria-pressed={r.mine}
        aria-label="Реакция {r.emoji}, {r.count}"
        onclick={() => onToggle(r.emoji, chipAction(r).present)}
      >
        {#if url}<img src={url} alt="" width="16" height="16" draggable="false" />{:else}<span
            class="ch">{r.emoji}</span
          >{/if}<span class="n">{r.count}</span>
      </button>
    {/each}
  </div>
{/if}

<style>
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 4px;
    clear: both;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 24px;
    padding: 0 8px;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-lg);
    background: var(--lk-surface);
    color: var(--lk-text-2);
    font: inherit;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }

  .chip:hover:not(:disabled) {
    background: var(--lk-sunken);
  }

  .chip.mine {
    border-color: var(--lk-accent);
    background: var(--lk-accent-soft);
    color: var(--lk-accent-text);
  }

  .chip:disabled {
    cursor: default;
  }

  .chip:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .chip img {
    display: block;
  }
</style>
