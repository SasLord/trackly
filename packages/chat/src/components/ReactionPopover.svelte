<script lang="ts">
  import { tick } from 'svelte';
  import { mountInIsland } from '@trackly/link-design/portal';
  import { getSurface } from '@trackly/link-design/surface';
  import EmojiPicker from '../editor/EmojiPicker.svelte';
  import { byChar, normalizeEmojiChar, svgUrl } from '../emoji/emojiSet';
  import { isMine, popoverEmojis } from '../policies/reactionPolicy';
  import { chatEmojiRecent, loadEmojiRecent } from '../stores/emojiRecent.svelte';
  import type { ImReaction } from '../types';

  // Облачко реакций (UI-SPEC §7.9, MOP-03, D-12): шесть эмодзи из «Часто используемых» (добор
  // стартовым набором) и «+» — полное окно эмодзи Фазы 49. Мои реакции подсвечены.
  // Два режима: над контекстным меню (shield: нажатие на облачко не закрывает меню под ним) и
  // само по себе у кнопки «☺+» (фокус на первом эмодзи, Esc и клик вне закрывают).
  let {
    anchor,
    reactions,
    shield = false,
    onPick,
    onClose,
    onFull,
  }: {
    /** Прямоугольник, над которым встаёт облачко (меню или кнопка); null — нет якоря. */
    anchor: () => { left: number; top: number; bottom: number } | null;
    reactions: ImReaction[] | undefined;
    shield?: boolean;
    onPick: (emoji: string) => void;
    onClose: () => void;
    /** Открылось полное окно эмодзи (меню под облачком больше не нужно). */
    onFull?: () => void;
  } = $props();

  const GAP = 6;
  const onScreen = getSurface();
  let el = $state<HTMLElement | null>(null);
  let pos = $state({ left: 0, top: 0 });
  let full = $state(false);

  const emojis = $derived(popoverEmojis(chatEmojiRecent.items));

  $effect(() => {
    if (!onScreen()) onClose();
  });

  function src(char: string): string {
    const item = byChar.get(normalizeEmojiChar(char));
    return item ? svgUrl(item.hex) : '';
  }

  function place(): void {
    if (!el) return;
    const w = el.offsetWidth;
    const h = el.offsetHeight;
    const r = anchor();
    let left = r ? r.left : 8;
    let top = r ? r.top - h - GAP : 8;
    if (r && top < 8) top = r.bottom + GAP;
    left = Math.max(8, Math.min(left, window.innerWidth - w - 8));
    top = Math.max(8, Math.min(top, window.innerHeight - h - 8));
    pos = { left, top };
  }

  $effect(() => {
    if (!el) return;
    void full;
    // Меню ставит свой прямоугольник в собственном эффекте: размеряем после отрисовки.
    void tick().then(() => requestAnimationFrame(place));
  });

  $effect(() => {
    if (!chatEmojiRecent.loaded) void loadEmojiRecent();
  });

  // Облачко в режиме меню: нажатие на него не доходит до обработчика «клик вне» меню и не
  // уводит фокус с меню (preventDefault на кнопках), иначе меню закрылось бы до самого щелчка.
  $effect(() => {
    if (!shield || full) return;
    const onDown = (e: MouseEvent) => {
      if (!el || !el.contains(e.target as Node)) return;
      e.stopPropagation();
      if ((e.target as HTMLElement).closest('button')) e.preventDefault();
    };
    window.addEventListener('mousedown', onDown, true);
    return () => window.removeEventListener('mousedown', onDown, true);
  });

  // Само по себе (или с полным окном): клик вне закрывает; фокус на первом эмодзи.
  $effect(() => {
    if (shield && !full) return;
    const onDown = (e: MouseEvent) => {
      if (el && !el.contains(e.target as Node)) onClose();
    };
    document.addEventListener('mousedown', onDown, true);
    return () => document.removeEventListener('mousedown', onDown, true);
  });

  $effect(() => {
    if (shield || full || !el) return;
    void tick().then(() => el?.querySelector<HTMLElement>('button.emo')?.focus());
  });

  function onKey(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onClose();
      return;
    }
    if (full || (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft')) return;
    const list = el ? Array.from(el.querySelectorAll<HTMLElement>('button')) : [];
    const i = list.indexOf(document.activeElement as HTMLElement);
    if (list.length === 0 || i < 0) return;
    e.preventDefault();
    list[(i + (e.key === 'ArrowRight' ? 1 : list.length - 1)) % list.length]?.focus();
  }

  function openFull(): void {
    full = true;
    onFull?.();
  }
</script>

<div
  class="pop"
  class:full
  role="toolbar"
  aria-label="Реакции"
  tabindex="-1"
  data-reaction-popover
  bind:this={el}
  use:mountInIsland
  style:left="{pos.left}px"
  style:top="{pos.top}px"
  onkeydown={onKey}
>
  {#if full}
    <EmojiPicker countUse={false} onPick={(c) => onPick(c)} {onClose} />
  {:else}
    {#each emojis as c (c)}
      {@const url = src(c)}
      <button
        type="button"
        class="emo"
        class:mine={isMine(reactions, c)}
        title={c}
        aria-label="Поставить реакцию {c}"
        aria-pressed={isMine(reactions, c)}
        onclick={() => onPick(c)}
      >
        {#if url}<img src={url} alt="" width="24" height="24" draggable="false" />{:else}{c}{/if}
      </button>
    {/each}
    <button
      type="button"
      class="emo more"
      title="Все эмодзи"
      aria-label="Все эмодзи"
      onclick={openFull}>+</button
    >
  {/if}
</div>

<style>
  .pop {
    position: fixed;
    z-index: 61;
    display: flex;
    gap: 2px;
    padding: 4px;
    background: var(--lk-surface);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-lg);
    box-shadow: var(--lk-shadow-1);
  }

  .pop.full {
    display: block;
    padding: 0;
    border: 0;
    background: transparent;
  }

  .pop:focus {
    outline: none;
    box-shadow: var(--lk-shadow-1);
  }

  .emo {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-text-2);
    font: inherit;
    font-size: 18px;
    line-height: 1;
    cursor: pointer;
  }

  .emo:hover {
    background: var(--lk-sunken);
  }

  .emo.mine {
    background: var(--lk-accent-soft);
  }

  .emo:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .emo img {
    display: block;
  }
</style>
