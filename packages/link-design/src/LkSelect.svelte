<script lang="ts" generics="T extends string">
  import Icon from './Icon.svelte';
  import type { IconName } from './icons';
  import { mountInIsland } from './portal';
  import { getSurface } from './surface';

  // Список выбора ДС Link (combobox без ввода): кнопка-поле 32px и свой список вместо системного.
  // Фокус всё время на кнопке (aria-activedescendant), поэтому цикл Tab модалки не рвётся.
  // Список переносится в .lk-root: его не обрезает прокрутка модалки. Esc закрывает только список.
  interface Option {
    v: T;
    label: string;
    /** Пояснение второй строкой в списке. */
    hint?: string;
  }

  let {
    value,
    options,
    label,
    labelledby,
    icon,
    disabled = false,
    onchange,
  }: {
    value: T;
    options: Option[];
    /** Подпись для скринридера, если нет видимой (`labelledby`). */
    label?: string;
    /** id видимой подписи. */
    labelledby?: string;
    icon?: IconName;
    disabled?: boolean;
    onchange: (v: T) => void;
  } = $props();

  const uid = `lk-select-${Math.random().toString(36).slice(2)}`;
  const onScreen = getSurface();
  let btn = $state<HTMLButtonElement | null>(null);
  let list = $state<HTMLElement | null>(null);
  let open = $state(false);
  let active = $state(0);
  let pos = $state({ left: 0, top: 0, width: 0 });

  const index = $derived(
    Math.max(
      0,
      options.findIndex((o) => o.v === value),
    ),
  );
  const current = $derived(options[index]);

  function show(): void {
    if (disabled || !btn) return;
    active = index;
    // Ширина до появления списка: с нулевой текст ломается, высота меряется завышенной, и
    // открытый вверх список при первом показе уезжал.
    pos.width = btn.getBoundingClientRect().width;
    open = true;
  }

  function hide(): void {
    open = false;
  }

  function pick(i: number): void {
    hide();
    const o = options[i];
    if (o && o.v !== value) onchange(o.v);
  }

  // Под полем, а если снизу не помещается — над ним.
  $effect(() => {
    if (!open || !btn || !list) return;
    const r = btn.getBoundingClientRect();
    const h = list.offsetHeight;
    const below = r.bottom + 4;
    const top = below + h > window.innerHeight - 8 ? Math.max(8, r.top - 4 - h) : below;
    pos = { left: r.left, top, width: r.width };
  });

  $effect(() => {
    if (disabled || !onScreen()) open = false;
  });

  $effect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      const t = e.target as Node;
      if (!btn?.contains(t) && !list?.contains(t)) hide();
    };
    // Прокрутка вокруг поля и смена размера уводят поле из-под списка. Чужая прокрутка его не двигает.
    const onScroll = (e: Event) => {
      if (btn && (e.target as Node).contains(btn)) hide();
    };
    document.addEventListener('mousedown', onDown, true);
    document.addEventListener('scroll', onScroll, true);
    window.addEventListener('resize', hide);
    window.addEventListener('blur', hide);
    return () => {
      document.removeEventListener('mousedown', onDown, true);
      document.removeEventListener('scroll', onScroll, true);
      window.removeEventListener('resize', hide);
      window.removeEventListener('blur', hide);
    };
  });

  function onKey(e: KeyboardEvent): void {
    if (!open) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        show();
      }
      return;
    }
    const n = options.length;
    if (e.key === 'Tab') {
      hide();
      return;
    }
    if (e.key === 'Escape') hide();
    else if (e.key === 'Enter' || e.key === ' ') pick(active);
    else if (e.key === 'ArrowDown') active = (active + 1) % n;
    else if (e.key === 'ArrowUp') active = (active - 1 + n) % n;
    else if (e.key === 'Home') active = 0;
    else if (e.key === 'End') active = n - 1;
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<button
  type="button"
  class="field"
  class:open
  role="combobox"
  aria-haspopup="listbox"
  aria-expanded={open}
  aria-controls={open ? `${uid}-list` : undefined}
  aria-activedescendant={open ? `${uid}-${active}` : undefined}
  aria-label={label}
  aria-labelledby={labelledby ? `${labelledby} ${uid}-value` : undefined}
  {disabled}
  bind:this={btn}
  onclick={() => (open ? hide() : show())}
  onkeydown={onKey}
  onblur={hide}
>
  {#if icon}<span class="lead"><Icon name={icon} size={16} /></span>{/if}
  <span class="value" id="{uid}-value">{current?.label ?? ''}</span>
  <span class="chev"><Icon name="chevron-down" size={16} /></span>
</button>

{#if open}
  <div
    class="list"
    id="{uid}-list"
    role="listbox"
    aria-label={label}
    aria-labelledby={labelledby}
    tabindex="-1"
    bind:this={list}
    use:mountInIsland
    style:left="{pos.left}px"
    style:top="{pos.top}px"
    style:width="{pos.width}px"
  >
    {#each options as o, i (o.v)}
      <!-- Клавиатуру ведёт кнопка; mousedown не уводит с неё фокус. -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div
        class="opt"
        class:active={i === active}
        class:selected={i === index}
        id="{uid}-{i}"
        role="option"
        aria-selected={i === index}
        tabindex="-1"
        onmousedown={(e) => e.preventDefault()}
        onmousemove={() => (active = i)}
        onclick={() => pick(i)}
      >
        <span class="mark"
          >{#if i === index}<Icon name="check" size={16} />{/if}</span
        >
        <span class="txt">
          <span class="lbl">{o.label}</span>
          {#if o.hint}<span class="hint">{o.hint}</span>{/if}
        </span>
      </div>
    {/each}
  </div>
{/if}

<style>
  .field {
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    width: 100%;
    height: 32px;
    padding: 0 8px 0 10px;
    border: 1px solid var(--lk-border-strong);
    border-radius: var(--lk-radius-md);
    background: var(--lk-bg);
    color: var(--lk-text);
    font: inherit;
    font-size: var(--lk-fs-body);
    text-align: left;
    cursor: pointer;
  }

  .field:hover:not(:disabled),
  .field.open {
    border-color: var(--lk-accent);
  }

  .field:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .field:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .lead {
    display: inline-flex;
    color: var(--lk-accent-text);
  }

  .value {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chev {
    display: inline-flex;
    color: var(--lk-text-2);
    transition: transform 0.12s ease;
  }

  .open .chev {
    transform: rotate(180deg);
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 2px;
    position: fixed;
    z-index: 60;
    box-sizing: border-box;
    padding: var(--lk-space-1);
    background: var(--lk-surface);
    color: var(--lk-text);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    box-shadow: var(--lk-shadow-2);
  }

  .opt {
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    padding: 6px var(--lk-space-2);
    border-radius: var(--lk-radius-sm);
    cursor: pointer;
  }

  .opt.active {
    background: var(--lk-sunken);
  }

  .opt.selected {
    background: var(--lk-accent-soft);
  }

  .opt.selected.active {
    box-shadow: inset 0 0 0 1px var(--lk-accent);
  }

  .mark {
    flex: none;
    display: inline-flex;
    width: 16px;
    color: var(--lk-accent-text);
  }

  .txt {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .lbl {
    font-size: var(--lk-fs-body);
    line-height: 18px;
  }

  .selected .lbl {
    font-weight: 600;
  }

  .hint {
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-text-2);
  }

  @media (prefers-reduced-motion: reduce) {
    .chev {
      transition: none;
    }
  }
</style>
