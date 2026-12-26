<script lang="ts">
  import { tick } from 'svelte';
  import type { Editor } from '@tiptap/core';
  import Icon from '@trackly/link-design/Icon.svelte';
  import type { IconName } from '@trackly/link-design/icons';
  import LkMenu from '@trackly/link-design/LkMenu.svelte';
  import type { LkMenuItem } from '@trackly/link-design/LkMenu.svelte';
  import {
    alignOptions,
    headingOptions,
    overflowGroups,
    toolbarGroups,
    OVERFLOW_WIDTH,
    type ToolbarButtonDef,
  } from '../policies/toolbarModel';
  import TableGridPicker from './TableGridPicker.svelte';
  import { PRESSABLE, readToolbarState, runToolbarCommand } from './toolbarCommands';

  // Панель «Aa» (UI-SPEC §9.2, RTE-01..03): четыре группы кнопок над полем. Выпадающие списки
  // («Обычный текст», «Выравнивание», «Ещё») открывает LkMenu: это собственное меню ДС Link
  // (кастомный список, не нативный select); Dropdown из kit завязан на токены --tr-* и в острове
  // Link не стилизуется. Лента уже OVERFLOW_WIDTH (560px): группы 3 и 4 уходят в «Ещё».
  // «Таблица» открывает не меню, а сетку выбора размера (TableGridPicker).
  // `rev` растёт с каждой транзакцией редактора: по нему пересчитывается нажатость кнопок.
  let {
    editor,
    rev,
    isMac,
    onLink,
  }: {
    editor: Editor | null;
    rev: number;
    isMac: boolean;
    onLink: () => void;
  } = $props();

  const groups = $derived(toolbarGroups(isMac));
  let bar: HTMLDivElement | undefined = $state();
  let width = $state(OVERFLOW_WIDTH);
  interface MenuState {
    kind: 'style' | 'align' | 'more';
    anchor: HTMLElement;
  }
  let menu = $state<MenuState | null>(null);
  /** Кнопка, у которой открыта сетка таблицы («Таблица» или «Ещё»). */
  let gridAnchor = $state<HTMLElement | null>(null);

  const layout = $derived(overflowGroups(width));
  const st = $derived.by(() => {
    void rev;
    return readToolbarState(editor);
  });

  $effect(() => {
    const el = bar;
    if (!el) return;
    width = el.clientWidth;
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width;
      if (typeof w === 'number') width = w;
    });
    ro.observe(el);
    return () => ro.disconnect();
  });

  const inline = $derived(groups.filter((g) => layout.inline.includes(g.id)));
  const overflow = $derived(groups.filter((g) => layout.overflow.includes(g.id)));

  const styleLabel = $derived(
    headingOptions.find((o) => o.level === st.heading)?.label ?? 'Обычный текст',
  );
  const alignIcon = $derived<IconName>(
    st.align === 'center' ? 'align-center' : st.align === 'right' ? 'align-right' : 'align-left',
  );

  function styleItems(): LkMenuItem[] {
    return headingOptions.map((o) =>
      o.level >= 1 && o.level <= 6
        ? {
            id: o.id,
            label: o.label,
            disabled: st.disabled[o.id] === true,
            title: st.reason[o.id],
            fontSize: `var(--lk-h${o.level}-fs)`,
            fontWeight: '600',
            lineHeight: `var(--lk-h${o.level}-lh)`,
          }
        : { id: o.id, label: o.label },
    );
  }

  function alignItems(): LkMenuItem[] {
    return alignOptions.map((o) => ({ id: `align:${o.id}`, label: o.label }));
  }

  function moreItems(): LkMenuItem[] {
    const items: LkMenuItem[] = [];
    for (const g of overflow) {
      if (g.id === 'style') continue;
      let first = true;
      for (const b of g.buttons) {
        if (b.id === 'align') {
          for (const a of alignItems()) {
            items.push({ ...a, separatorBefore: first && items.length > 0 });
            first = false;
          }
          continue;
        }
        items.push({
          id: b.id,
          label: b.id === 'table' ? `${b.label}…` : b.label,
          disabled: st.disabled[b.id] === true,
          title: st.reason[b.id],
          separatorBefore: first && items.length > 0,
        });
        first = false;
      }
    }
    return items;
  }

  const items = $derived(
    menu === null
      ? []
      : menu.kind === 'style'
        ? styleItems()
        : menu.kind === 'align'
          ? alignItems()
          : moreItems(),
  );
  const menuLabel = $derived(
    menu?.kind === 'style' ? 'Стиль текста' : menu?.kind === 'align' ? 'Выравнивание' : 'Ещё',
  );

  function click(b: ToolbarButtonDef, e: MouseEvent): void {
    // Кнопка с причиной неактивна через aria-disabled: щелчок до неё доходит.
    if (st.disabled[b.id] === true) return;
    if (b.id === 'table') {
      if (gridAnchor) closeGrid();
      else gridAnchor = e.currentTarget as HTMLElement;
      return;
    }
    if (b.menu) {
      menu = { kind: b.id === 'style' ? 'style' : 'align', anchor: e.currentTarget as HTMLElement };
      return;
    }
    runToolbarCommand(editor, b.id, onLink);
  }

  function pick(id: string): void {
    const anchor = menu?.anchor;
    menu = null;
    if (st.disabled[id] === true) return;
    if (id === 'table') {
      // Сначала закрывается меню и возвращает фокус, потом сетка забирает его себе.
      void tick().then(() => (gridAnchor = anchor ?? null));
      return;
    }
    // Меню возвращает фокус на кнопку при закрытии: команда с фокусом в поле идёт после этого.
    void tick().then(() => runToolbarCommand(editor, id, onLink));
  }

  function closeGrid(): void {
    gridAnchor = null;
    editor?.commands.focus();
  }

  function insertTable(size: { cols: number; rows: number }): void {
    gridAnchor = null;
    void tick().then(() => editor?.chain().focus().insertChatTable(size).run());
  }

  function keep(e: MouseEvent): void {
    // Нажатие по кнопке не уводит фокус и выделение из поля.
    e.preventDefault();
  }

  function onKey(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      e.preventDefault();
      editor?.commands.focus();
      return;
    }
    const keys = ['ArrowLeft', 'ArrowRight', 'Home', 'End'];
    if (!keys.includes(e.key) || !bar) return;
    const list = Array.from(bar.querySelectorAll<HTMLButtonElement>('button.tb:not(:disabled)'));
    if (list.length === 0) return;
    const i = list.indexOf(document.activeElement as HTMLButtonElement);
    let next: number;
    if (e.key === 'ArrowRight') next = (i + 1) % list.length;
    else if (e.key === 'ArrowLeft') next = (i - 1 + list.length) % list.length;
    else if (e.key === 'Home') next = 0;
    else next = list.length - 1;
    e.preventDefault();
    list[next]?.focus();
  }

  function glyphClass(id: string): string {
    return id === 'bold' || id === 'italic' || id === 'underline' || id === 'strike'
      ? `g-${id}`
      : '';
  }

  function isOn(b: ToolbarButtonDef): boolean {
    return PRESSABLE.has(b.id) && st.active[b.id] === true;
  }
</script>

<div
  class="bar"
  role="toolbar"
  aria-label="Форматирование"
  tabindex="-1"
  bind:this={bar}
  onkeydown={onKey}
>
  {#each inline as g (g.id)}
    <div class="group" role="group">
      {#each g.buttons as b (b.id)}
        <button
          type="button"
          class="tb"
          class:on={isOn(b) || (b.id === 'table' && gridAnchor !== null)}
          class:wide={b.id === 'style'}
          aria-pressed={PRESSABLE.has(b.id) ? isOn(b) : undefined}
          aria-haspopup={b.id === 'table' ? 'dialog' : b.menu ? 'menu' : undefined}
          aria-expanded={b.id === 'table' ? gridAnchor !== null : undefined}
          aria-disabled={st.reason[b.id] ? true : undefined}
          title={st.reason[b.id] ?? b.title}
          aria-label={b.label}
          disabled={st.disabled[b.id] === true && !st.reason[b.id]}
          onmousedown={keep}
          onclick={(e) => click(b, e)}
        >
          {#if b.id === 'style'}
            <span class="lab">{styleLabel}</span>
            <Icon name="chevron-down" size={14} />
          {:else if b.id === 'align'}
            <Icon name={alignIcon} size={18} />
            <Icon name="chevron-down" size={14} />
          {:else if b.icon}
            <Icon name={b.icon as IconName} size={18} />
          {:else}
            <span class={glyphClass(b.id)}>{b.glyph}</span>
          {/if}
        </button>
      {/each}
    </div>
  {/each}
  {#if overflow.length > 0}
    <div class="group" role="group">
      <button
        type="button"
        class="tb"
        title="Ещё"
        aria-label="Ещё"
        aria-haspopup="menu"
        onmousedown={keep}
        onclick={(e) => {
          // «Ещё» — якорь сетки из узкой ленты: щелчок по нему сетку закрывает.
          gridAnchor = null;
          menu = { kind: 'more', anchor: e.currentTarget as HTMLElement };
        }}
      >
        <Icon name="more" size={18} />
      </button>
    </div>
  {/if}
</div>
{#if menu}
  <LkMenu
    {items}
    anchor={menu.anchor}
    label={menuLabel}
    onselect={pick}
    onclose={() => (menu = null)}
  />
{/if}
{#if gridAnchor}
  <TableGridPicker
    anchor={gridAnchor}
    usedCells={st.tableCells}
    onpick={insertTable}
    onclose={closeGrid}
  />
{/if}

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: var(--lk-space-1);
    flex: none;
    flex-wrap: wrap;
    min-width: 0;
    row-gap: var(--lk-space-1);
    min-height: 32px;
    padding-bottom: var(--lk-space-2);
    border-bottom: 1px solid var(--lk-border);
  }

  .bar:focus {
    outline: none;
    box-shadow: none;
  }

  .group {
    display: flex;
    align-items: center;
    gap: var(--lk-space-1);
  }

  .group + .group {
    padding-left: var(--lk-space-1);
    border-left: 1px solid var(--lk-border);
  }

  .tb {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 2px;
    min-width: 32px;
    height: 32px;
    padding: 0 6px;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text-2);
    font: inherit;
    cursor: pointer;
  }

  .tb.wide {
    padding: 0 var(--lk-space-2);
  }

  .tb:hover:not(:disabled, [aria-disabled='true']) {
    background: var(--lk-sunken);
    color: var(--lk-text);
  }

  .tb.on {
    background: var(--lk-sunken);
    color: var(--lk-text);
  }

  .tb:focus-visible {
    outline: none;
    box-shadow: inset 0 0 0 2px var(--lk-focus);
  }

  .tb:disabled,
  .tb[aria-disabled='true'] {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .lab {
    white-space: nowrap;
  }

  .g-bold {
    font-weight: 700;
  }

  .g-italic {
    font-style: italic;
  }

  .g-underline {
    text-decoration: underline;
  }

  .g-strike {
    text-decoration: line-through;
  }
</style>
