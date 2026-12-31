<script lang="ts">
  import { tick } from 'svelte';
  import Icon from './Icon.svelte';
  import type { IconName } from './icons';
  import { mountInIsland } from './portal';
  import { getSurface } from './surface';

  // Меню ДС Link: список действий у кнопки или в точке правого клика. Узел переносится в
  // ближайший .lk-root (не в body): токены и тема острова действуют, изоляция от ДС Trackly
  // сохраняется. Esc, клик вне, потеря фокуса закрывают; стрелки/Home/End двигают выбор.
  export interface LkMenuItem {
    id: string;
    label: string;
    danger?: boolean;
    separatorBefore?: boolean;
    disabled?: boolean;
    /** Подсказка пункта, например причина, по которой он неактивен. */
    title?: string;
    /** Размер шрифта пункта (токен), например список заголовков показывает их своим размером. */
    fontSize?: string;
    /** Жирность и высота строки пункта (заголовки показываются как в поле и ленте). */
    fontWeight?: string;
    lineHeight?: string;
    /** Иконка 16 слева от подписи (необязательна). */
    icon?: IconName;
    /**
     * Причина неактивности под подписью. Неактивный пункт с причиной остаётся в обходе стрелками
     * (`aria-disabled`): `title` на `disabled`-кнопке в WebKit и WebView2 ненадёжен.
     */
    hint?: string;
    /** Пункт-переключатель (`menuitemcheckbox`): отмеченный получает галочку справа. */
    checked?: boolean;
  }

  let {
    items,
    anchor,
    onselect,
    onclose,
    label = 'Меню',
    minWidth,
  }: {
    items: LkMenuItem[];
    /** Кнопка-якорь (меню под ней, по правому краю) или точка правого клика. */
    anchor: HTMLElement | { x: number; y: number };
    onselect: (id: string) => void;
    onclose: () => void;
    label?: string;
    /** Минимальная ширина, px (по умолчанию 200). */
    minWidth?: number;
  } = $props();

  const uid = $props.id();
  const onScreen = getSurface();
  let el = $state<HTMLElement | null>(null);
  let pos = $state({ left: 0, top: 0 });
  let closed = false;

  function close(): void {
    if (closed) return;
    closed = true;
    onclose();
  }

  $effect(() => {
    if (!onScreen()) close();
  });

  function enabled(): HTMLElement[] {
    const sel = '[role="menuitem"]:not([disabled]), [role="menuitemcheckbox"]:not([disabled])';
    return el ? Array.from(el.querySelectorAll<HTMLElement>(sel)) : [];
  }

  $effect(() => {
    if (!el) return;
    const w = el.offsetWidth;
    const h = el.offsetHeight;
    let x: number;
    let y: number;
    if (anchor instanceof HTMLElement) {
      const r = anchor.getBoundingClientRect();
      x = r.right - w;
      y = r.bottom + 4;
    } else {
      x = anchor.x;
      y = anchor.y;
    }
    const maxX = window.innerWidth - w - 8;
    const maxY = window.innerHeight - h - 8;
    pos = { left: Math.max(8, Math.min(x, maxX)), top: Math.max(8, Math.min(y, maxY)) };
    const prev = document.activeElement as HTMLElement | null;
    // Все пункты неактивны — фокус на самом меню, чтобы работал Esc.
    void tick().then(() => (enabled()[0] ?? el)?.focus());
    return () => {
      if (prev && document.contains(prev)) prev.focus?.();
    };
  });

  function onKey(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      close();
      return;
    }
    if (e.key === 'Tab') {
      e.preventDefault();
      close();
      return;
    }
    const list = enabled();
    if (list.length === 0) return;
    const i = list.indexOf(document.activeElement as HTMLElement);
    let next = -1;
    if (e.key === 'ArrowDown') next = (i + 1) % list.length;
    else if (e.key === 'ArrowUp') next = (i - 1 + list.length) % list.length;
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = list.length - 1;
    if (next >= 0) {
      e.preventDefault();
      list[next].focus();
    }
  }

  function onDocDown(e: MouseEvent): void {
    if (el && !el.contains(e.target as Node)) close();
  }

  function onFocusOut(e: FocusEvent): void {
    const to = e.relatedTarget as Node | null;
    if (to && el && !el.contains(to)) close();
  }

  $effect(() => {
    document.addEventListener('mousedown', onDocDown, true);
    window.addEventListener('blur', close);
    return () => {
      document.removeEventListener('mousedown', onDocDown, true);
      window.removeEventListener('blur', close);
    };
  });
</script>

<div
  class="lk-menu"
  role="menu"
  aria-label={label}
  tabindex="-1"
  bind:this={el}
  use:mountInIsland
  style:left="{pos.left}px"
  style:top="{pos.top}px"
  style:min-width={minWidth !== undefined ? `${minWidth}px` : undefined}
  onkeydown={onKey}
  onfocusout={onFocusOut}
>
  {#each items as it (it.id)}
    {#if it.separatorBefore}<div class="sep" role="separator"></div>{/if}
    {@const why = it.disabled ? it.hint : undefined}
    <button
      type="button"
      class="item"
      class:danger={it.danger}
      class:hinted={why !== undefined}
      role={it.checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
      aria-checked={it.checked}
      disabled={it.disabled && why === undefined}
      aria-disabled={why === undefined ? undefined : true}
      aria-labelledby={why === undefined ? undefined : `${uid}-${it.id}-label`}
      aria-describedby={why === undefined ? undefined : `${uid}-${it.id}-hint`}
      title={it.title}
      style:font-size={it.fontSize}
      style:font-weight={it.fontWeight}
      style:line-height={it.lineHeight}
      onclick={() => {
        if (!it.disabled) onselect(it.id);
      }}
    >
      {#if it.icon}<Icon
          name={it.icon}
          size={16}
        />{/if}{#if why === undefined}{it.label}{:else}<span class="text">
          <span class="label" id="{uid}-{it.id}-label">{it.label}</span>
          <span class="hint" id="{uid}-{it.id}-hint">{why}</span>
        </span>{/if}{#if it.checked !== undefined}<span class="mark" aria-hidden="true">
          {#if it.checked}<Icon name="check" size={16} />{/if}
        </span>{/if}
    </button>
  {/each}
</div>

<style>
  .lk-menu {
    position: fixed;
    z-index: 60;
    min-width: 200px;
    padding: var(--lk-space-1);
    background: var(--lk-surface);
    color: var(--lk-text);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    box-shadow: var(--lk-shadow-2);
  }

  .lk-menu:focus {
    outline: none;
    box-shadow: var(--lk-shadow-2);
  }

  .item {
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    width: 100%;
    min-height: 32px;
    padding: 0 var(--lk-space-3);
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .item:hover:not(:disabled, [aria-disabled='true']) {
    background: var(--lk-sunken);
  }

  .item:focus-visible {
    background: var(--lk-sunken);
    outline: none;
    box-shadow: inset 0 0 0 2px var(--lk-focus);
  }

  .item:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  /* Неактивный пункт с причиной: гасится только подпись и значок, причина читается полностью. */
  .hinted {
    padding-block: var(--lk-space-1);
    cursor: not-allowed;
  }

  .hinted > :global(svg),
  .label {
    opacity: 0.45;
  }

  .text {
    display: flex;
    flex-direction: column;
  }

  .hint {
    color: var(--lk-text-3);
    font-size: var(--lk-fs-caption);
    line-height: 16px;
  }

  .mark {
    display: inline-flex;
    flex: none;
    width: 16px;
    margin-left: auto;
    color: var(--lk-text);
  }

  .danger {
    color: var(--lk-danger);
  }

  .sep {
    height: 1px;
    margin: var(--lk-space-1) 0;
    background: var(--lk-border);
  }
</style>
