<script lang="ts">
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import { MENTION_EMPTY_TEXT, type MentionItem } from '../policies/mentionList';

  // Список выбора @ над полем (UI-SPEC §9.5): до 6 строк, 280 px, аватар и ФИО; первая строка
  // «@все — уведомить всех участников» только если пользователю можно (решает фильтр).
  // Клавиши обрабатывает Editor (suggestion). Имена выводятся текстом Svelte.
  let {
    items,
    index,
    rect,
    allLabel,
    onPick,
  }: {
    items: MentionItem[];
    index: number;
    rect: globalThis.DOMRect | null;
    allLabel: string;
    onPick: (item: MentionItem) => void;
  } = $props();

  const style = $derived(
    rect
      ? `left:${Math.max(8, Math.round(rect.left))}px;bottom:${Math.round(window.innerHeight - rect.top + 6)}px`
      : 'left:16px;bottom:80px',
  );
</script>

<div class="list" role="listbox" aria-label="Упомянуть" {style}>
  {#if items.length === 0}
    <div class="empty">{MENTION_EMPTY_TEXT}</div>
  {/if}
  {#each items as item, i (item.kind === 'all' ? 'all' : item.userId)}
    <!-- mousedown, а не click: поле не должно терять фокус и курсор -->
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
      {#if item.kind === 'all'}
        <span class="all">@</span>
        <span class="name">@{allLabel} — уведомить всех участников</span>
      {:else}
        <Avatar name={item.label} id={item.userId} size={32} />
        <span class="name">{item.label}</span>
      {/if}
    </div>
  {/each}
</div>

<style>
  .list {
    position: fixed;
    z-index: 50;
    width: 280px;
    max-height: 264px;
    overflow-y: auto;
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
    min-height: 40px;
    padding: 4px 8px;
    border-radius: var(--lk-radius-md);
    color: var(--lk-text);
    cursor: pointer;
  }

  .row.on,
  .row:hover {
    background: var(--lk-hover, var(--lk-sunken));
  }

  .all {
    flex: none;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--lk-sunken);
    color: var(--lk-accent);
    font-weight: 600;
  }

  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .empty {
    padding: 8px;
    color: var(--lk-text-3);
  }
</style>
