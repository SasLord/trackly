<script lang="ts">
  import { tick, type Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  // G-3 (UAT 50): общий перенос в .lk-root снимает узел при уничтожении. Своя копия без destroy
  // оставляла подложку висеть, когда владельца уничтожал родительский блок (группа сообщений
  // перестраивалась после удаления) — спиннер «Удалить» крутился вечно.
  import { mountInIsland } from './portal';
  import { getSurface } from './surface';

  // Модалка ДС Link (§10.6). Монтируется внутрь ближайшего .lk-root (не в body):
  // тема и токены острова действуют, изоляция от ДС Trackly сохраняется.
  // Esc и клик по подложке закрывают, Tab зациклен, фокус возвращается на открывший элемент.
  let {
    open,
    title,
    width = 480,
    initialFocus,
    pinFooter = false,
    onClose,
    children,
    footer,
  }: {
    open: boolean;
    title: string;
    width?: 480 | 560;
    /** CSS-селектор внутри окна: куда поставить фокус при открытии. Не найден - первый по порядку. */
    initialFocus?: string;
    /** Прокручивается только содержимое: шапка и подвал видны и в низком окне. */
    pinFooter?: boolean;
    onClose: () => void;
    children?: Snippet;
    footer?: Snippet;
  } = $props();

  const onScreen = getSurface();
  /** Открыто, но экран окна скрыт: на виду его нет, введённое ждёт. */
  const shown = $derived(open && onScreen());
  const titleId = `lk-modal-title-${Math.random().toString(36).slice(2)}`;
  const FOCUSABLE =
    'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

  let dialogEl = $state<HTMLElement | null>(null);
  let prevFocus: HTMLElement | null = null;
  let downOnBackdrop = false;

  $effect(() => {
    if (!shown) return;
    prevFocus = document.activeElement as HTMLElement | null;
    void tick().then(() => {
      const preferred = initialFocus ? dialogEl?.querySelector<HTMLElement>(initialFocus) : null;
      const first = preferred ?? dialogEl?.querySelector<HTMLElement>(FOCUSABLE);
      (first ?? dialogEl)?.focus();
    });
    return () => {
      prevFocus?.focus?.();
      prevFocus = null;
    };
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
      return;
    }
    if (e.key !== 'Tab' || !dialogEl) return;
    const items = Array.from(dialogEl.querySelectorAll<HTMLElement>(FOCUSABLE));
    if (items.length === 0) {
      e.preventDefault();
      return;
    }
    const first = items[0];
    const last = items[items.length - 1];
    const active = document.activeElement;
    if (e.shiftKey && (active === first || active === dialogEl)) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && active === last) {
      e.preventDefault();
      first.focus();
    }
  }
</script>

{#if shown}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="lk-backdrop"
    use:mountInIsland
    onmousedown={(e) => (downOnBackdrop = e.target === e.currentTarget)}
    onmouseup={(e) => {
      if (downOnBackdrop && e.target === e.currentTarget) onClose();
      downOnBackdrop = false;
    }}
    onkeydown={onKey}
  >
    <div
      class="dialog"
      class:pinned={pinFooter}
      style:width="{width}px"
      role="dialog"
      aria-modal="true"
      aria-labelledby={titleId}
      tabindex="-1"
      bind:this={dialogEl}
    >
      <header>
        <h2 id={titleId}>{title}</h2>
        <button type="button" class="x" title="Закрыть" aria-label="Закрыть" onclick={onClose}>
          <Icon name="close" size={16} />
        </button>
      </header>
      <div class="content">{@render children?.()}</div>
      {#if footer}<footer>{@render footer()}</footer>{/if}
    </div>
  </div>
{/if}

<style>
  .lk-backdrop {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--lk-space-4);
    background: var(--lk-overlay);
  }

  .dialog {
    max-width: 100%;
    max-height: 100%;
    display: flex;
    flex-direction: column;
    padding: var(--lk-space-5);
    gap: var(--lk-space-4);
    background: var(--lk-surface);
    color: var(--lk-text);
    border-radius: var(--lk-radius-lg);
    box-shadow: var(--lk-shadow-2);
    overflow: auto;
  }

  .pinned {
    overflow: hidden;
  }

  .pinned .content {
    min-height: 0;
    overflow-y: auto;
    /* Место кольцу фокуса полей: край прокрутки его срезал бы. */
    margin: -4px;
    padding: 4px;
    scrollbar-width: thin;
  }

  .dialog:focus-visible {
    outline: none;
    box-shadow: var(--lk-shadow-2);
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--lk-space-2);
  }

  h2 {
    margin: 0;
    font-size: var(--lk-fs-display);
    font-weight: 600;
  }

  .x {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text-2);
    cursor: pointer;
  }

  .x:hover {
    background: var(--lk-sunken);
  }

  .x:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: var(--lk-space-2);
  }
</style>
