<script lang="ts">
  // Фаза 49, план 11 (UI-SPEC §9.6, RTE-07, D-15, D-18): окно эмодзи 352x384 — поиск по-русски,
  // вкладки-категории, сетка 8 колонок, «Часто используемые» с сервера. Оттенков кожи нет.
  // Монтируется в Composer планом 14; здесь только окно: onPick получает выбранный символ.
  import { tick } from 'svelte';
  import {
    byChar,
    byHex,
    CATEGORIES,
    EMOJI,
    normalizeEmojiChar,
    svgUrl,
    type EmojiItem,
  } from '../emoji/emojiSet';
  import { searchEmoji } from '../emoji/search';
  import { chatEmojiRecent, loadEmojiRecent, useEmoji } from '../stores/emojiRecent.svelte';

  interface Props {
    onPick: (char: string) => void;
    onClose: () => void;
    /** false: выбор не считается «использованием» (реакцию учитывает сервер, Фаза 50, D-12). */
    countUse?: boolean;
  }
  const { onPick, onClose, countUse = true }: Props = $props();

  const COLS = 8;
  const RECENT = 'recent';
  type TabKey = typeof RECENT | (typeof CATEGORIES)[number]['key'];

  /** Эмодзи-представители вкладок (иконка вкладки — картинка из набора). */
  const TAB_HEX: Record<TabKey, string> = {
    recent: '23f0',
    smileys: '1f600',
    gestures: '1f44d',
    nature: '1f33f',
    food: '1f34e',
    objects: '1f4a1',
    symbols: '2764',
  };
  const TABS: readonly { key: TabKey; title: string }[] = [
    { key: RECENT, title: 'Часто используемые' },
    ...CATEGORIES,
  ];

  function tabIcon(key: TabKey): string {
    const hex = TAB_HEX[key];
    if (byHex.has(hex)) return svgUrl(hex);
    const first = EMOJI.find((e) => e.category === key);
    return first ? svgUrl(first.hex) : '';
  }

  let query = $state('');
  let tab = $state<TabKey>(RECENT);
  let tabChosen = $state(false);
  let active = $state(0);
  let hovered = $state<EmojiItem | null>(null);
  let searchEl: HTMLInputElement | undefined = $state();
  let gridEl: HTMLDivElement | undefined = $state();

  const recentItems = $derived(
    chatEmojiRecent.items
      .map((c) => byChar.get(normalizeEmojiChar(c)))
      .filter((e): e is EmojiItem => e !== undefined),
  );

  // Пока пользователь сам не выбрал вкладку: «Часто используемые», а если их нет — «Смайлики».
  const shownTab = $derived<TabKey>(tabChosen ? tab : recentItems.length > 0 ? RECENT : 'smileys');

  const searching = $derived(query.trim() !== '');
  const items = $derived.by((): readonly EmojiItem[] => {
    if (searching) return searchEmoji(query, 120);
    if (shownTab === RECENT) return recentItems;
    return EMOJI.filter((e) => e.category === shownTab);
  });

  $effect(() => {
    // Новый список — активная ячейка в начало.
    void items;
    active = 0;
  });

  const label = $derived(hovered ?? items[active] ?? null);

  $effect(() => {
    const prev = document.activeElement as HTMLElement | null;
    void loadEmojiRecent();
    searchEl?.focus();
    return () => {
      if (prev && prev.isConnected) prev.focus();
    };
  });

  function pick(e: EmojiItem) {
    if (countUse) void useEmoji(e.char);
    onPick(e.char);
  }

  function choose(key: TabKey) {
    tab = key;
    tabChosen = true;
    query = '';
  }

  async function focusCell(i: number) {
    active = Math.max(0, Math.min(items.length - 1, i));
    await tick();
    gridEl?.querySelector<HTMLElement>(`[data-i="${active}"]`)?.focus();
  }

  function onKeydown(ev: globalThis.KeyboardEvent) {
    if (ev.key === 'Escape') {
      ev.preventDefault();
      ev.stopPropagation();
      onClose();
      return;
    }
    const inSearch = ev.target === searchEl;
    const step: Record<string, number> = {
      ArrowRight: 1,
      ArrowLeft: -1,
      ArrowDown: COLS,
      ArrowUp: -COLS,
    };
    if (ev.key in step) {
      if (items.length === 0) return;
      if (inSearch) {
        if (ev.key === 'ArrowDown') {
          ev.preventDefault();
          void focusCell(0);
        }
        return;
      }
      ev.preventDefault();
      const next = active + step[ev.key]!;
      if (next < 0) {
        searchEl?.focus();
        return;
      }
      void focusCell(next);
      return;
    }
    if (ev.key === 'Enter') {
      const e = items[active];
      if (e) {
        ev.preventDefault();
        pick(e);
      }
    }
  }
</script>

<div class="emoji-picker" role="dialog" aria-label="Эмодзи" tabindex="-1" onkeydown={onKeydown}>
  <input
    class="search"
    type="text"
    placeholder="Найти эмодзи"
    aria-label="Найти эмодзи"
    autocomplete="off"
    bind:this={searchEl}
    bind:value={query}
  />

  <div class="tabs" role="tablist" aria-label="Категории эмодзи">
    {#each TABS as t (t.key)}
      <button
        type="button"
        class="tab"
        class:on={!searching && shownTab === t.key}
        role="tab"
        aria-selected={!searching && shownTab === t.key}
        aria-label={t.title}
        title={t.title}
        tabindex="-1"
        onclick={() => choose(t.key)}
      >
        <img src={tabIcon(t.key)} alt="" width="20" height="20" draggable="false" />
      </button>
    {/each}
  </div>

  <div class="grid-wrap">
    {#if items.length === 0}
      <p class="empty">
        {#if searching}Таких эмодзи нет{:else}Пока ничего не выбрано{/if}
      </p>
    {:else}
      <div class="grid" role="grid" aria-label="Эмодзи" bind:this={gridEl}>
        {#each items as e, i (e.hex)}
          <button
            type="button"
            class="cell"
            role="gridcell"
            data-i={i}
            tabindex={i === active ? 0 : -1}
            aria-label={e.name}
            onclick={() => pick(e)}
            onmouseenter={() => (hovered = e)}
            onmouseleave={() => (hovered = null)}
            onfocus={() => {
              active = i;
              hovered = null;
            }}
          >
            <img src={svgUrl(e.hex)} alt={e.char} width="28" height="28" draggable="false" />
          </button>
        {/each}
      </div>
    {/if}
  </div>

  <div class="caption" aria-live="polite">{label ? label.name : ''}</div>
</div>

<style lang="scss">
  .emoji-picker {
    display: flex;
    flex-direction: column;
    gap: 8px;
    box-sizing: border-box;
    width: 352px;
    height: 384px;
    padding: 12px;
    background: var(--lk-surface);
    color: var(--lk-text);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-lg);
    box-shadow: var(--lk-shadow-2);
    outline: none;
  }

  .search {
    box-sizing: border-box;
    width: 100%;
    height: 36px;
    padding: 0 12px;
    font: inherit;
    color: var(--lk-text);
    background: var(--lk-surface);
    border: 1px solid var(--lk-border-strong);
    border-radius: var(--lk-radius-md);

    &:focus-visible {
      outline: 2px solid var(--lk-focus);
      outline-offset: 1px;
    }
  }

  .tabs {
    display: flex;
    gap: 2px;
  }

  .tab {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    padding: 0;
    cursor: pointer;
    background: transparent;
    border: 0;
    border-bottom: 2px solid transparent;
    border-radius: var(--lk-radius-sm);

    &:hover {
      background: var(--lk-sunken);
    }

    &.on {
      border-bottom-color: var(--lk-accent);
    }

    &:focus-visible {
      outline: 2px solid var(--lk-focus);
    }
  }

  .grid-wrap {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(8, 36px);
    grid-auto-rows: 36px;
  }

  .cell {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 36px;
    height: 36px;
    padding: 0;
    cursor: pointer;
    background: transparent;
    border: 0;
    border-radius: var(--lk-radius-sm);

    &:hover {
      background: var(--lk-sunken);
    }

    &:focus-visible {
      outline: 2px solid var(--lk-focus);
      background: var(--lk-sunken);
    }
  }

  .empty {
    margin: 24px 0 0;
    text-align: center;
    color: var(--lk-text-2);
  }

  .caption {
    min-height: 20px;
    color: var(--lk-text-2);
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
