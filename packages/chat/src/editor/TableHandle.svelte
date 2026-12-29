<script lang="ts">
  import type { Editor } from '@tiptap/core';
  import { isInTable, selectionCell } from '@tiptap/pm/tables';
  import Icon from '@trackly/link-design/Icon.svelte';
  import { mountInIsland } from '@trackly/link-design/portal';

  // Кнопка «⋯» у таблицы с курсором (UI-SPEC §2.2, D-02): в правом жёлобе, по верху таблицы.
  // Живёт в острове Link вне contenteditable и не зависит от панели «Aa» (D-05). Горизонтальная
  // прокрутка таблицы и прокрутка поля не порождают транзакций, поэтому у кнопки свои слушатели.
  let {
    editor,
    rev,
    open,
    onopen,
    onclose,
  }: {
    editor: Editor | null;
    rev: number;
    /** Меню таблицы открыто: кнопка остаётся, хотя фокус ушёл в меню. */
    open: boolean;
    onopen: (button: HTMLElement) => void;
    onclose: () => void;
  } = $props();

  let focused = $state(false);
  /** Растёт при прокрутке и изменении размеров. */
  let moved = $state(0);
  /** Было ли меню открыто в начале нажатия: сам `LkMenu` закрывается раньше щелчка. */
  let wasOpen = false;

  $effect(() => {
    const ed = editor;
    if (!ed) return;
    focused = ed.isFocused;
    const onFocus = (): void => {
      focused = true;
    };
    // Не сразу: фокус теряет и поле, убираемое посреди перерисовки, состояние там менять нельзя.
    const onBlur = (): void => {
      queueMicrotask(() => (focused = ed.isFocused));
    };
    const bump = (): void => {
      moved += 1;
    };
    ed.on('focus', onFocus);
    ed.on('blur', onBlur);
    // `scroll` не всплывает: фаза захвата ловит и обёртку таблицы, и само поле.
    document.addEventListener('scroll', bump, true);
    window.addEventListener('resize', bump);
    const ro = new ResizeObserver(bump);
    ro.observe(ed.view.dom);
    if (ed.view.dom.parentElement) ro.observe(ed.view.dom.parentElement);
    return () => {
      ed.off('focus', onFocus);
      ed.off('blur', onBlur);
      document.removeEventListener('scroll', bump, true);
      window.removeEventListener('resize', bump);
      ro.disconnect();
    };
  });

  const pos = $derived.by(() => {
    void rev;
    void moved;
    const ed = editor;
    if (!ed || ed.isDestroyed || !ed.isEditable || !(focused || open)) return null;
    if (!isInTable(ed.state)) return null;
    const dom = ed.view.nodeDOM(selectionCell(ed.state).start(-1) - 1);
    const field = ed.view.dom.parentElement;
    if (!(dom instanceof HTMLElement) || !field) return null;
    const table = dom.querySelector('table') ?? dom;
    const r = table.getBoundingClientRect();
    const visible = (table.closest('.tableWrapper') ?? table).getBoundingClientRect();
    const f = field.getBoundingClientRect();
    // Таблица прокручена за край поля — кнопки нет.
    if (r.bottom <= f.top || r.top >= f.bottom) return null;
    return { top: Math.max(r.top, f.top), left: Math.min(r.right, visible.right) + 4 };
  });
</script>

{#if pos}
  <button
    type="button"
    class="handle"
    class:open
    tabindex="-1"
    title="Действия с таблицей"
    aria-label="Действия с таблицей"
    aria-haspopup="menu"
    aria-expanded={open}
    use:mountInIsland
    style:top="{pos.top}px"
    style:left="{pos.left}px"
    onpointerdown={() => (wasOpen = open)}
    onmousedown={(e) => e.preventDefault()}
    onclick={(e) => (wasOpen ? onclose() : onopen(e.currentTarget))}
  >
    <Icon name="more" size={16} />
  </button>
{/if}

<style>
  .handle {
    position: fixed;
    z-index: 55;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    box-sizing: border-box;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 1px solid var(--lk-border-strong);
    border-radius: var(--lk-radius-sm);
    background: var(--lk-surface);
    color: var(--lk-text-2);
    cursor: pointer;
  }

  .handle:hover,
  .handle.open {
    background: var(--lk-sunken);
  }
</style>
