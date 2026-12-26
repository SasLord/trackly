<script lang="ts">
  import { tick } from 'svelte';
  import { mountInIsland } from '@trackly/link-design/portal';
  import { limitText } from '../policies/composerKeys';
  import { plural } from '../policies/plural';
  import { MAX_TABLE_CELLS } from './extensions/limits';

  // Сетка выбора размера новой таблицы (UI-SPEC §1.2, D-01, D-07): 8 на 8, подпись
  // «столбцы × строки». Клетки, с которыми сообщение превысит предел ячеек, неактивны
  // (`aria-disabled`, а не `disabled`: наведение и фокус должны объяснить причину).
  // Узел переносится в .lk-root, как LkMenu; фокус в поле возвращает вызывающий в onclose.
  let {
    anchor,
    usedCells,
    onpick,
    onclose,
  }: {
    /** Кнопка «Таблица» или «Ещё»: окно открывается над ней по левому краю. */
    anchor: HTMLElement;
    /** Ячеек во всех таблицах сообщения. */
    usedCells: number;
    onpick: (size: { cols: number; rows: number }) => void;
    onclose: () => void;
  } = $props();

  const SIDE = 8;
  const NUMBERS = Array.from({ length: SIDE }, (_, i) => i + 1);

  let el = $state<HTMLDivElement | null>(null);
  let sel = $state({ cols: 1, rows: 1 });
  /** Указатель стоит на недоступной клетке: вместо размера показана причина. */
  let blocked = $state(false);
  let pos = $state<{ left: number; top: number | null; bottom: number | null }>({
    left: 0,
    top: 0,
    bottom: null,
  });
  let closed = false;

  function allowed(cols: number, rows: number): boolean {
    return usedCells + cols * rows <= MAX_TABLE_CELLS;
  }

  function cellLabel(cols: number, rows: number): string {
    const c = plural(cols, ['столбец', 'столбца', 'столбцов']);
    const r = plural(rows, ['строка', 'строки', 'строк']);
    return `${cols} ${c} × ${rows} ${r}`;
  }

  function close(): void {
    if (closed) return;
    closed = true;
    onclose();
  }

  function focusCell(cols: number, rows: number): void {
    el?.querySelector<HTMLButtonElement>(`[data-cell="${cols}-${rows}"]`)?.focus();
  }

  function hover(cols: number, rows: number): void {
    blocked = !allowed(cols, rows);
    if (blocked) return;
    sel = { cols, rows };
    focusCell(cols, rows);
  }

  function pick(cols: number, rows: number): void {
    if (closed || !allowed(cols, rows)) return;
    closed = true;
    onpick({ cols, rows });
  }

  // Над кнопкой; у верхнего края — под ней. Над кнопкой крепится нижним краем, чтобы
  // двухстрочная причина растила окно вверх, а не на кнопку.
  $effect(() => {
    if (!el) return;
    const w = el.offsetWidth;
    const h = el.offsetHeight;
    const r = anchor.getBoundingClientRect();
    const left = Math.max(8, Math.min(r.left, window.innerWidth - w - 8));
    pos =
      r.top - 4 - h >= 8
        ? { left, top: null, bottom: window.innerHeight - r.top + 4 }
        : { left, top: r.bottom + 4, bottom: null };
    void tick().then(() => focusCell(1, 1));
  });

  function onKey(e: KeyboardEvent): void {
    if (e.key === 'Escape' || e.key === 'Tab') {
      e.preventDefault();
      e.stopPropagation();
      close();
      return;
    }
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      e.stopPropagation();
      pick(sel.cols, sel.rows);
      return;
    }
    const step: Record<string, [number, number]> = {
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
      ArrowUp: [0, -1],
      ArrowDown: [0, 1],
    };
    const d = step[e.key];
    if (!d) return;
    e.preventDefault();
    e.stopPropagation();
    const cols = Math.min(SIDE, Math.max(1, sel.cols + d[0]));
    const rows = Math.min(SIDE, Math.max(1, sel.rows + d[1]));
    if (!allowed(cols, rows)) return;
    blocked = false;
    sel = { cols, rows };
    focusCell(cols, rows);
  }

  $effect(() => {
    // Нажатие по самой кнопке-якорю закрывает окно её обработчиком, а не здесь.
    function onDocDown(e: MouseEvent): void {
      const t = e.target as Node;
      if (el && !el.contains(t) && !anchor.contains(t)) close();
    }
    document.addEventListener('mousedown', onDocDown, true);
    window.addEventListener('blur', close);
    return () => {
      document.removeEventListener('mousedown', onDocDown, true);
      window.removeEventListener('blur', close);
    };
  });
</script>

<div
  class="picker"
  role="dialog"
  aria-label="Вставить таблицу"
  tabindex="-1"
  bind:this={el}
  use:mountInIsland
  style:left="{pos.left}px"
  style:top={pos.top === null ? undefined : `${pos.top}px`}
  style:bottom={pos.bottom === null ? undefined : `${pos.bottom}px`}
  onkeydown={onKey}
  onmousedown={(e) => e.preventDefault()}
>
  <div class="grid" role="grid" aria-label="Размер таблицы">
    {#each NUMBERS as rows (rows)}
      <div class="row" role="row">
        {#each NUMBERS as cols (cols)}
          <button
            type="button"
            class="cell"
            class:on={cols <= sel.cols && rows <= sel.rows}
            role="gridcell"
            data-cell="{cols}-{rows}"
            tabindex={cols === sel.cols && rows === sel.rows ? 0 : -1}
            aria-label={cellLabel(cols, rows)}
            aria-selected={cols <= sel.cols && rows <= sel.rows}
            aria-disabled={allowed(cols, rows) ? undefined : true}
            onmouseenter={() => hover(cols, rows)}
            onfocus={() => (blocked = !allowed(cols, rows))}
            onclick={() => pick(cols, rows)}
          ></button>
        {/each}
      </div>
    {/each}
  </div>
  <div class="caption" class:why={blocked} aria-live="polite">
    {blocked ? limitText('tableCells') : `${sel.cols} × ${sel.rows}`}
  </div>
</div>

<style>
  .picker {
    position: fixed;
    z-index: 60;
    box-sizing: border-box;
    width: 212px;
    /* 12px до края окна вместе с рамкой. */
    padding: calc(var(--lk-space-3) - 1px);
    background: var(--lk-surface);
    color: var(--lk-text);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    box-shadow: var(--lk-shadow-2);
  }

  .picker:focus {
    outline: none;
    box-shadow: var(--lk-shadow-2);
  }

  .grid {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-1);
  }

  .row {
    display: flex;
    gap: var(--lk-space-1);
  }

  .cell {
    box-sizing: border-box;
    flex: none;
    width: 20px;
    height: 20px;
    padding: 0;
    border: 1px solid var(--lk-border);
    border-radius: 2px;
    background: var(--lk-bg);
    cursor: pointer;
  }

  .cell.on {
    background: var(--lk-sunken);
    border-color: var(--lk-border-strong);
  }

  .cell:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .cell[aria-disabled='true'] {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .caption {
    margin-top: var(--lk-space-2);
    font-size: 14px;
    font-weight: 600;
    line-height: 20px;
    font-variant-numeric: tabular-nums;
  }

  .caption.why {
    color: var(--lk-text-3);
    font-size: var(--lk-fs-caption);
    font-weight: 400;
    line-height: 16px;
  }
</style>
