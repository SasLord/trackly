<script lang="ts">
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import { MENTION_EMPTY_TEXT, mentionSections, type MentionItem } from '../policies/mentionList';

  // Список выбора @ над полем (UI-SPEC §9.5): до 6 строк, 280 px, аватар и ФИО; первая строка
  // «@все — уведомить всех участников» только если пользователю можно (решает фильтр).
  // Внешний источник людей (Фаза 56, D-12) делит список на группы с подписями: они не выбираются.
  // Клавиши обрабатывает Editor (suggestion). Имена выводятся текстом Svelte.
  let {
    items,
    index,
    rect,
    allLabel,
    emptyText = MENTION_EMPTY_TEXT,
    onPick,
  }: {
    items: MentionItem[];
    index: number;
    rect: globalThis.DOMRect | null;
    allLabel: string;
    emptyText?: string;
    onPick: (item: MentionItem) => void;
  } = $props();

  const sections = $derived(mentionSections(items));
  const grouped = $derived(sections.some((s) => s.label !== null));

  const style = $derived(
    rect
      ? `left:${Math.max(8, Math.round(rect.left))}px;bottom:${Math.round(window.innerHeight - rect.top + 6)}px`
      : 'left:16px;bottom:80px',
  );
</script>

{#snippet row(item: MentionItem, i: number)}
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
    {#if item.kind === 'user'}
      <Avatar name={item.label} id={item.userId} size={32} />
      <span class="name">{item.label}</span>
    {:else}
      <span class="all">@</span>
      <span class="name">@{allLabel} — уведомить всех участников</span>
    {/if}
  </div>
{/snippet}

<div class="list" class:grouped role="listbox" aria-label="Упомянуть" {style}>
  {#if items.length === 0}
    <div class="empty">{emptyText}</div>
  {/if}
  {#each sections as section (section.label ?? '')}
    {#if section.label === null}
      {#each section.rows as r (r.item.kind === 'all' ? 'all' : r.item.userId)}
        {@render row(r.item, r.index)}
      {/each}
    {:else}
      <div role="group" aria-label={section.label}>
        <!-- Щелчок по подписи не уводит фокус из поля. -->
        <div
          class="group"
          aria-hidden="true"
          onmousedown={(e) => {
            e.preventDefault();
          }}
        >
          {section.label}
        </div>
        {#each section.rows as r (r.item.kind === 'all' ? 'all' : r.item.userId)}
          {@render row(r.item, r.index)}
        {/each}
      </div>
    {/if}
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

  /* Шесть человек и две подписи помещаются без прокрутки: выбор стрелками всегда на виду. */
  .list.grouped {
    max-height: 306px;
  }

  .group {
    padding: 4px 8px;
    color: var(--lk-text-3);
    font-size: 12px;
    line-height: 16px;
    font-weight: 600;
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
