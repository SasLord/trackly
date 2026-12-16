<script lang="ts">
  import type { NotifyItem } from '../policies/notifyCards';
  import { createCountdown, lifeMs } from '../policies/notifyLife';
  import NotifyCard from './NotifyCard.svelte';

  // Стопка карточек уведомлений (Phase 51, D-17, UI-SPEC §4.2): до 3 карточек + плашка «Ещё N».
  // Таймер карточки — на паузе при наведении и фокусе внутри (через JS).
  let {
    view,
    showHeader = false,
    icon = 3,
    onOpen,
    onRead,
    onClose,
    onMore,
  }: {
    view: {
      visible: NotifyItem[];
      moreCount: number;
      moreLabel: string;
      mode: 'timed' | 'sticky';
    };
    showHeader?: boolean;
    icon?: 1 | 2 | 3;
    onOpen: (item: NotifyItem) => void;
    onRead?: (item: NotifyItem) => void;
    onClose: (item: NotifyItem) => void;
    onMore?: () => void;
  } = $props();

  interface LifeParams {
    ms: number | null;
    expire: () => void;
  }

  // Таймер жизни. update() вызывается при каждой правке текста: сброса отсчёта нет (D-13),
  // отсчёт пересоздаётся, только если изменился срок.
  function life(node: HTMLElement, params: LifeParams) {
    let p = params;
    let cd = createCountdown({ ms: p.ms, now: Date.now });
    let timer: ReturnType<typeof setTimeout> | null = null;

    const clear = () => {
      if (timer !== null) clearTimeout(timer);
      timer = null;
    };
    const arm = () => {
      clear();
      const left = cd.remaining();
      if (left === null) return;
      timer = setTimeout(() => p.expire(), left);
    };
    const pause = () => {
      cd.pause();
      clear();
    };
    const resume = () => {
      cd.resume();
      arm();
    };
    const onOut = (e: FocusEvent) => {
      if (e.relatedTarget instanceof Node && node.contains(e.relatedTarget)) return;
      resume();
    };

    cd.start();
    arm();
    node.addEventListener('pointerenter', pause);
    node.addEventListener('pointerleave', resume);
    node.addEventListener('focusin', pause);
    node.addEventListener('focusout', onOut);

    return {
      update(next: LifeParams) {
        const changed = next.ms !== p.ms;
        p = next;
        if (changed) {
          cd = createCountdown({ ms: p.ms, now: Date.now });
          cd.start();
          arm();
        }
      },
      destroy() {
        clear();
        node.removeEventListener('pointerenter', pause);
        node.removeEventListener('pointerleave', resume);
        node.removeEventListener('focusin', pause);
        node.removeEventListener('focusout', onOut);
      },
    };
  }
</script>

<div class="stack">
  {#if view.moreCount > 0}
    <!-- U-WR-12: без обработчика полоса — подпись, а не кнопка, которая ничего не делает. -->
    {#if onMore}
      <button type="button" class="more" onclick={onMore}>{view.moreLabel}</button>
    {:else}
      <div class="more static" role="status">{view.moreLabel}</div>
    {/if}
  {/if}
  {#each view.visible as it (it.key)}
    <div class="slot" use:life={{ ms: lifeMs(it, view.mode), expire: () => onClose(it) }}>
      <NotifyCard item={it} {showHeader} {icon} {onOpen} {onRead} {onClose} />
    </div>
  {/each}
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-2);
    width: 360px;
    max-width: 100%;
  }

  .slot {
    animation: nt-in 160ms ease-out;
  }

  .more {
    display: block;
    width: 100%;
    height: 32px;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    background: var(--lk-surface);
    color: var(--lk-text);
    font: inherit;
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    box-shadow: var(--lk-shadow-1);
    cursor: pointer;
    animation: nt-in 160ms ease-out;
  }

  .more.static {
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: default;
  }

  .more:not(.static):hover {
    background: var(--lk-sunken);
  }

  .more:focus-visible {
    outline: 2px solid var(--lk-focus);
    outline-offset: 2px;
  }

  @keyframes nt-in {
    from {
      opacity: 0;
      transform: translateX(16px);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }

  @keyframes nt-fade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .slot,
    .more {
      animation: nt-fade 160ms linear;
    }
  }
</style>
