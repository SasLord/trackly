<script lang="ts">
  import { svgUrl, type EmojiItem } from '../emoji/emojiSet';

  // Список подсказок эмодзи по «:» (UI-SPEC §9.6): до 8 вариантов, картинка 28 px и русское
  // название. Клавиши обрабатывает Editor (suggestion).
  let {
    items,
    index,
    rect,
    onPick,
  }: {
    items: EmojiItem[];
    index: number;
    rect: globalThis.DOMRect | null;
    onPick: (item: EmojiItem) => void;
  } = $props();

  const style = $derived(
    rect
      ? `left:${Math.max(8, Math.round(rect.left))}px;bottom:${Math.round(window.innerHeight - rect.top + 6)}px`
      : 'left:16px;bottom:80px',
  );
</script>

{#if items.length > 0}
  <div class="list" role="listbox" aria-label="Эмодзи" {style}>
    {#each items as item, i (item.hex)}
      <div
        class="row"
        class:on={i === index}
        role="option"
        tabindex="-1"
        aria-selected={i === index}
        onmousedown={(e) => {
          e.preventDefault();
          onPick(item);
        }}
      >
        <img class="img" src={svgUrl(item.hex)} alt={item.char} draggable="false" />
        <span class="name">{item.name}</span>
      </div>
    {/each}
  </div>
{/if}

<style>
  .list {
    position: fixed;
    z-index: 50;
    width: 280px;
    padding: 4px;
    box-sizing: border-box;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-lg);
    background: var(--lk-surface);
  }

  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
    padding: 4px 8px;
    border-radius: var(--lk-radius-md);
    color: var(--lk-text);
    cursor: pointer;
  }

  .row.on,
  .row:hover {
    background: var(--lk-hover, var(--lk-sunken));
  }

  .img {
    flex: none;
    width: 28px;
    height: 28px;
  }

  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
