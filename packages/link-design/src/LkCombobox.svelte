<script lang="ts" generics="T extends string | number">
  import { tick } from 'svelte';
  import Icon from './Icon.svelte';
  import { mountInIsland } from './portal';
  import { getSurface } from './surface';

  // Поле выбора с поиском ДС Link (Фаза 57, UI-SPEC §4.3): LkSelect плюс строка поиска, группы и
  // метка справа. Пока список открыт, фокус в строке поиска, выбор ведёт aria-activedescendant.
  // Список переносится в .lk-root: его не обрезает прокрутка модалки, а Esc до неё не доходит.
  interface Option {
    value: T;
    label: string;
    /** Вторая строка; участвует в поиске. */
    hint?: string;
    /** Метка справа; в поиске не участвует. */
    badge?: string;
  }

  let {
    id,
    value,
    groups,
    pinned,
    placeholder,
    searchPlaceholder,
    emptyText,
    loading = false,
    loadingText = 'Загрузка…',
    error,
    disabled = false,
    labelledby,
    onchange,
  }: {
    id: string;
    value: T | null;
    /** Пустой `label` - группа без подписи. */
    groups: { label: string; options: Option[] }[];
    /** Всегда последним, поиск его не скрывает. */
    pinned?: Option;
    placeholder: string;
    searchPlaceholder: string;
    /** Когда выбирать не из чего; если не нашёл поиск - «Ничего не найдено». */
    emptyText: string;
    loading?: boolean;
    loadingText?: string;
    /** Текст ошибки под полем. */
    error?: string;
    disabled?: boolean;
    /** id видимой подписи: с ним скринридер читает и подпись, и выбранное значение. */
    labelledby?: string;
    onchange: (value: T) => void;
  } = $props();

  const onScreen = getSurface();
  let btn = $state<HTMLButtonElement | null>(null);
  let list = $state<HTMLElement | null>(null);
  let search = $state<HTMLInputElement | null>(null);
  let scroller = $state<HTMLElement | null>(null);
  let open = $state(false);
  let query = $state('');
  let cursor = $state(0);
  let place = $state('');

  const norm = (s: string) => s.toLowerCase().replaceAll('ё', 'е');

  const current = $derived(
    [...groups.flatMap((g) => g.options), ...(pinned ? [pinned] : [])].find(
      (o) => o.value === value,
    ),
  );

  // Видимые группы; `start` - сквозной номер первой строки, стрелки идут через границы групп.
  const shown = $derived.by(() => {
    const q = norm(query.trim());
    let start = 0;
    const out: { label: string; start: number; options: Option[] }[] = [];
    for (const g of loading ? [] : groups) {
      const whole = q === '' || norm(g.label).includes(q);
      const options = whole
        ? g.options
        : g.options.filter((o) => norm(o.label).includes(q) || norm(o.hint ?? '').includes(q));
      if (options.length === 0) continue;
      out.push({ label: g.label, start, options });
      start += options.length;
    }
    return out;
  });
  const found = $derived(shown.flatMap((g) => g.options));
  const flat = $derived(pinned ? [...found, pinned] : found);
  const active = $derived(Math.min(cursor, flat.length - 1));
  const note = $derived.by(() => {
    if (loading) return loadingText;
    if (found.length > 0) return '';
    return query.trim() === '' ? emptyText : 'Ничего не найдено';
  });

  function show(): void {
    if (disabled || !btn) return;
    const r = btn.getBoundingClientRect();
    const below = window.innerHeight - r.bottom - 12;
    const above = r.top - 12;
    // Под полем; над ним - только если снизу тесно, а сверху места больше.
    const up = below < 280 && above > below;
    const height = Math.max(100, Math.min(280, up ? above : below));
    const side = up ? `bottom:${window.innerHeight - r.top + 4}px` : `top:${r.bottom + 4}px`;
    place = `left:${r.left}px;width:${r.width}px;max-height:${height}px;${side}`;
    query = '';
    cursor = Math.max(
      0,
      flat.findIndex((o) => o.value === value),
    );
    open = true;
    void reveal();
  }

  function hide(refocus: boolean): void {
    if (!open) return;
    open = false;
    if (refocus) btn?.focus({ preventScroll: true });
  }

  function pick(i: number): void {
    const o = flat[i];
    if (!o) return;
    hide(true);
    if (o.value !== value) onchange(o.value);
  }

  async function reveal(): Promise<void> {
    await tick();
    // У первой строки видна и подпись её группы.
    if (active <= 0) scroller?.scrollTo?.({ top: 0 });
    else document.getElementById(`${id}-opt-${active}`)?.scrollIntoView({ block: 'nearest' });
  }

  function move(step: number): void {
    const n = flat.length;
    if (n === 0) return;
    cursor = (active + step + n) % n;
    void reveal();
  }

  // Фокус после переноса списка в остров: перенос узла его сбрасывает.
  $effect(() => {
    if (open) search?.focus({ preventScroll: true });
  });

  $effect(() => {
    if (disabled || !onScreen()) open = false;
  });

  $effect(() => {
    if (!open) return;
    const outside = (e: Event) => !list?.contains(e.target as Node);
    const onDown = (e: Event) => {
      if (outside(e) && !btn?.contains(e.target as Node)) hide(false);
    };
    // Прокрутка вокруг поля и смена размера уводят поле из-под списка. Чужая прокрутка (сам список,
    // лента, тосты) его не двигает.
    const onScroll = (e: Event) => {
      if (btn && (e.target as Node).contains(btn)) hide(true);
    };
    const onResize = () => hide(true);
    document.addEventListener('mousedown', onDown, true);
    document.addEventListener('scroll', onScroll, true);
    window.addEventListener('resize', onResize);
    return () => {
      document.removeEventListener('mousedown', onDown, true);
      document.removeEventListener('scroll', onScroll, true);
      window.removeEventListener('resize', onResize);
    };
  });

  function onKey(e: KeyboardEvent): void {
    if (e.isComposing) return;
    if (!open) {
      if (e.ctrlKey || e.metaKey || !['Enter', 'ArrowDown', 'ArrowUp'].includes(e.key)) return;
      e.preventDefault();
      e.stopPropagation();
      if (!e.repeat) show();
      return;
    }
    if (e.key === 'Tab') {
      // Без preventDefault: с поля браузер сам перейдёт к следующему элементу формы.
      hide(true);
      return;
    }
    if (e.key === 'Escape') hide(true);
    else if (e.key === 'Enter') {
      if (!e.repeat) pick(active);
    } else if (e.key === 'ArrowDown') move(1);
    else if (e.key === 'ArrowUp') move(-1);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

{#snippet row(o: Option, i: number)}
  <!-- Клавиатуру ведёт строка поиска. -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class="opt"
    class:active={i === active}
    class:selected={o.value === value}
    id="{id}-opt-{i}"
    role="option"
    aria-selected={o.value === value}
    tabindex="-1"
    onmousemove={() => (cursor = i)}
    onclick={() => pick(i)}
  >
    <span class="txt">
      <span class="lbl">{o.label}</span>
      {#if o.hint}<span class="hint">{o.hint}</span>{/if}
    </span>
    {#if o.badge}<span class="badge">{o.badge}</span>{/if}
  </div>
{/snippet}

<div class="lk-field">
  <button
    type="button"
    class="field"
    class:open
    class:invalid={!!error}
    {id}
    role="combobox"
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-controls={open ? `${id}-list` : undefined}
    aria-labelledby={labelledby ? `${labelledby} ${id}-value` : undefined}
    aria-invalid={error ? 'true' : undefined}
    aria-describedby={error ? `${id}-error` : undefined}
    {disabled}
    bind:this={btn}
    onmousedown={(e) => {
      // Иначе уход фокуса закрыл бы список, а щелчок открыл бы его снова.
      if (open) e.preventDefault();
    }}
    onclick={() => (open ? hide(true) : show())}
    onkeydown={onKey}
  >
    <span class="value" class:ph={!current} id="{id}-value"
      >{current?.label ?? (loading ? loadingText : placeholder)}</span
    >
    <span class="chev"><Icon name="chevron-down" size={16} /></span>
  </button>
  {#if error}<p class="err" id="{id}-error" role="alert">{error}</p>{/if}
</div>

{#if open}
  <!-- Щелчок по строке, подписи или полосе прокрутки не уводит фокус из поиска. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="list"
    bind:this={list}
    use:mountInIsland
    style={place}
    onmousedown={(e) => {
      if (e.target !== search) e.preventDefault();
    }}
  >
    <div class="find">
      <span class="lead"><Icon name="search" size={16} /></span>
      <input
        type="text"
        role="combobox"
        autocomplete="off"
        placeholder={searchPlaceholder}
        aria-label={searchPlaceholder}
        aria-autocomplete="list"
        aria-expanded="true"
        aria-controls="{id}-list"
        aria-activedescendant={active >= 0 ? `${id}-opt-${active}` : undefined}
        value={query}
        bind:this={search}
        oninput={(e) => {
          query = e.currentTarget.value;
          cursor = 0;
          void reveal();
        }}
        onkeydown={onKey}
        onblur={() => hide(document.activeElement === search)}
      />
    </div>
    <div class="scroll" bind:this={scroller}>
      {#if note}<p class="note" role="status">{note}</p>{/if}
      <div
        id="{id}-list"
        role="listbox"
        aria-label={labelledby ? undefined : searchPlaceholder}
        aria-labelledby={labelledby}
      >
        {#each shown as g (g.start)}
          <div role="group" aria-label={g.label || undefined}>
            {#if g.label}<div class="gl" aria-hidden="true">{g.label}</div>{/if}
            {#each g.options as o, i (i)}
              {@render row(o, g.start + i)}
            {/each}
          </div>
        {/each}
        {#if pinned}{@render row(pinned, found.length)}{/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .lk-field {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-1);
    min-width: 0;
  }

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

  .field.invalid,
  .field.invalid:hover:not(:disabled) {
    border-color: var(--lk-danger-text);
  }

  .field:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .field:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .value {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .value.ph {
    color: var(--lk-text-3);
  }

  .chev {
    flex: none;
    display: inline-flex;
    color: var(--lk-text-2);
    transition: transform 0.12s ease;
  }

  .open .chev {
    transform: rotate(180deg);
  }

  .err {
    margin: 0;
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-danger-text);
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-1);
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

  .find {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    box-sizing: border-box;
    height: 32px;
    padding: 0 10px;
    border: 1px solid var(--lk-border-strong);
    border-radius: var(--lk-radius-md);
    background: var(--lk-bg);
  }

  /* Кольцо рисует обёртка, как в LkInput. */
  .find:focus-within {
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .lead {
    flex: none;
    display: inline-flex;
    color: var(--lk-text-2);
  }

  input {
    flex: 1;
    min-width: 0;
    height: 30px;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: var(--lk-fs-body);
    outline: none;
    box-shadow: none;
  }

  .find input:focus-visible {
    outline: none;
    box-shadow: none;
  }

  input::placeholder {
    color: var(--lk-text-3);
    opacity: 1;
  }

  .scroll {
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
  }

  .note {
    margin: 0;
    padding: var(--lk-space-2);
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-text-2);
  }

  .gl {
    padding: var(--lk-space-2) var(--lk-space-2) var(--lk-space-1);
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    line-height: 16px;
    color: var(--lk-text-2);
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

  .txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    overflow-wrap: anywhere;
  }

  .lbl {
    font-size: var(--lk-fs-body);
    line-height: 18px;
  }

  .hint {
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-text-2);
  }

  .badge {
    flex: none;
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    line-height: 16px;
    color: var(--lk-warning-text);
  }

  @media (prefers-reduced-motion: reduce) {
    .chev {
      transition: none;
    }
  }
</style>
