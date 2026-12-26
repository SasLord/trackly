<script lang="ts">
  import { onDestroy, onMount, type Snippet } from 'svelte';
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { normalizeQuery } from '../policies/search';
  import { chatPeople, clearPeopleSearch, searchPeople } from '../stores/peopleSearch.svelte';
  import type { ImPerson } from '../types';

  // Выбор людей: поле с чипами и список с галочками (UI-SPEC §6.3). Переиспользуется диалогом
  // «Новая беседа» и панелью «Участники» (D-14). Выбор хранит родитель; сюда он приходит
  // через `selected`, обратно уходит через `onchange`.
  // Со слотом `above` (окно «Новая беседа», UI-SPEC 55.1 §2) над людьми стоят строки родителя,
  // а весь список - одна остановка Tab со стрелками; без него поведение прежнее.
  let {
    selected,
    onchange,
    meId = null,
    excludeUserIds = [],
    label = 'Кому',
    placeholder = 'Начните вводить фамилию',
    inputId = 'chat-people-input',
    between,
    query = $bindable(''),
    above,
    aboveShown = false,
    allOn = false,
    onAllOff,
  }: {
    selected: ImPerson[];
    onchange: (next: ImPerson[]) => void;
    meId?: number | null;
    excludeUserIds?: number[];
    label?: string;
    placeholder?: string;
    inputId?: string;
    /** Разметка между полем «Кому» и списком (название комнаты). */
    between?: Snippet;
    /** Текст поля «Кому»: родитель фильтрует по нему свои строки. */
    query?: string;
    /** Строки над людьми. */
    above?: Snippet;
    /** Есть ли сейчас что показать в `above` (разделитель и подпись секции). */
    aboveShown?: boolean;
    /** Отмечены все: люди погашены, в поле один чип «Все сотрудники». */
    allOn?: boolean;
    onAllOff?: () => void;
  } = $props();

  let inputEl = $state<HTMLInputElement | null>(null);

  const hidden = $derived(new Set<number>([...excludeUserIds, ...(meId === null ? [] : [meId])]));
  const q = $derived(normalizeQuery(query));
  const candidates = $derived(
    chatPeople.results.filter(
      (p) =>
        !hidden.has(p.userId) &&
        (q === '' || p.fullName.toLowerCase().replaceAll('ё', 'е').includes(q)),
    ),
  );
  const isOn = (id: number): boolean => selected.some((p) => p.userId === id);
  const extended = $derived(above !== undefined);
  let listEl = $state<HTMLDivElement | null>(null);

  const enabledRows = (node: HTMLElement): HTMLButtonElement[] =>
    Array.from(node.querySelectorAll<HTMLButtonElement>('button:not([disabled])'));

  function toggle(p: ImPerson): void {
    if (allOn || hidden.has(p.userId)) return;
    onchange(isOn(p.userId) ? selected.filter((x) => x.userId !== p.userId) : [...selected, p]);
  }

  function onInput(): void {
    searchPeople(query, true);
  }

  function onKey(e: KeyboardEvent): void {
    if (e.key === 'Backspace' && query === '' && allOn) {
      e.preventDefault();
      onAllOff?.();
    } else if (e.key === 'Backspace' && query === '' && selected.length > 0) {
      onchange(selected.slice(0, -1));
    } else if (e.key === 'ArrowDown' && extended && listEl) {
      e.preventDefault();
      enabledRows(listEl)[0]?.focus();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (allOn) return;
      const first = candidates[0];
      if (q !== '' && first) {
        toggle(first);
        query = '';
        searchPeople('', true);
      }
    }
  }

  /** Roving tabindex: в списке одна остановка Tab, внутри ↑/↓/Home/End. */
  function roving(node: HTMLElement, on: boolean) {
    if (!on) return;
    let active: HTMLElement | null = null;

    function sync(): void {
      const rows = enabledRows(node);
      const current = rows.find((b) => b === active) ?? rows[0];
      for (const b of node.querySelectorAll('button')) b.tabIndex = b === current ? 0 : -1;
    }

    function focusin(e: FocusEvent): void {
      active = e.target as HTMLElement;
      sync();
    }

    function keydown(e: KeyboardEvent): void {
      const rows = enabledRows(node);
      const at = rows.indexOf(e.target as HTMLButtonElement);
      if (at < 0) return;
      let next: HTMLElement | null | undefined;
      if (e.key === 'ArrowDown') next = rows[at + 1] ?? rows[at];
      else if (e.key === 'ArrowUp') next = at === 0 ? inputEl : rows[at - 1];
      else if (e.key === 'Home') next = rows[0];
      else if (e.key === 'End') next = rows[rows.length - 1];
      else return;
      e.preventDefault();
      next?.focus();
    }

    const observer = new MutationObserver(sync);
    observer.observe(node, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['disabled'],
    });
    node.addEventListener('focusin', focusin);
    node.addEventListener('keydown', keydown);
    sync();
    return {
      destroy(): void {
        observer.disconnect();
        node.removeEventListener('focusin', focusin);
        node.removeEventListener('keydown', keydown);
      },
    };
  }

  onMount(() => {
    searchPeople('', true);
    // Окно само ставит фокус на первую кнопку (крестик): возвращаем его в поле.
    const t = setTimeout(() => inputEl?.focus(), 0);
    return () => clearTimeout(t);
  });
  onDestroy(() => clearPeopleSearch());
</script>

<div class="field">
  <label class="lbl" for={inputId}>{label}</label>
  <div class="chips">
    {#if allOn}
      <span class="chip">
        <Avatar kind="everyone" name="Все сотрудники" id="everyone" size={20} />
        <span class="cn">Все сотрудники</span>
        <button
          type="button"
          class="rm"
          aria-label="Убрать: Все сотрудники"
          onclick={() => {
            onAllOff?.();
            inputEl?.focus();
          }}
        >
          <Icon name="close" size={14} />
        </button>
      </span>
    {:else}
      {#each selected as p (p.userId)}
        <span class="chip">
          <Avatar name={p.fullName} id={p.userId} size={20} />
          <span class="cn">{p.fullName}</span>
          <button
            type="button"
            class="rm"
            aria-label={`Убрать: ${p.fullName}`}
            onclick={() => {
              toggle(p);
              inputEl?.focus();
            }}
          >
            <Icon name="close" size={14} />
          </button>
        </span>
      {/each}
    {/if}
    <input
      id={inputId}
      bind:this={inputEl}
      bind:value={query}
      type="text"
      autocomplete="off"
      {placeholder}
      oninput={onInput}
      onkeydown={onKey}
    />
  </div>
</div>

{@render between?.()}

<div class="list" class:extended class:all-on={allOn} bind:this={listEl} use:roving={extended}>
  {@render above?.()}
  {#if extended && aboveShown}
    <div class="sep"></div>
    <div class="sect" aria-live="polite">
      {allOn ? 'Отмечены все сотрудники' : 'Или выберите сотрудников'}
    </div>
  {/if}
  <div class="people" role="group" aria-label="Сотрудники">
    {#each candidates as p (p.userId)}
      <button
        type="button"
        class="row"
        data-person={p.userId}
        aria-pressed={allOn || isOn(p.userId)}
        disabled={allOn}
        onclick={() => toggle(p)}
      >
        <Avatar name={p.fullName} id={p.userId} size={32} />
        <span class="nm" title={p.fullName}>{p.fullName}</span>
        <span class="ck"
          >{#if allOn || isOn(p.userId)}<Icon name="check" size={20} />{/if}</span
        >
      </button>
    {/each}
  </div>
  {#if candidates.length === 0}
    {#if chatPeople.loading}
      {#if extended}
        <div class="busy"><LkSpinner size={16} label="Загрузка" /></div>
      {/if}
    {:else}
      <div class="empty" role="status">
        {#if chatPeople.error}
          Не удалось загрузить список
        {:else if extended && q === ''}
          Пока никого, кроме вас. Комната для всех сама примет новых сотрудников.
        {:else}
          Сотрудник не найден
        {/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  .field {
    display: grid;
    gap: 4px;
  }

  .lbl {
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    color: var(--lk-text-2);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    min-height: 36px;
    padding: 4px 6px;
    border: 1px solid var(--lk-border-strong);
    border-radius: var(--lk-radius-md);
    background: var(--lk-bg);
  }

  .chips:focus-within {
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .chips input {
    flex: 1;
    min-width: 140px;
    height: 26px;
    border: 0;
    background: transparent;
    color: var(--lk-text);
    font: inherit;
    outline: none;
    box-shadow: none; /* кольцо фокуса рисует обёртка .chips:focus-within */
  }

  .chips input::placeholder {
    color: var(--lk-text-3);
    opacity: 1;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 4px;
    border-radius: 14px;
    background: var(--lk-sunken);
    color: var(--lk-text);
    font-weight: 600;
  }

  .rm {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: var(--lk-text-2);
    cursor: pointer;
  }

  .rm:hover {
    background: var(--lk-border);
  }

  .rm:focus-visible,
  .row:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .list {
    display: flex;
    flex-direction: column;
    min-height: 96px;
    max-height: 280px;
    overflow-y: auto;
  }

  .list.extended {
    max-height: min(400px, 50vh);
  }

  .people {
    display: flex;
    flex-direction: column;
  }

  .sep {
    flex: none;
    margin: var(--lk-space-1) 0;
    border-top: 1px solid var(--lk-border);
  }

  .sect {
    flex: none;
    padding: var(--lk-space-2) var(--lk-space-2) var(--lk-space-1);
    color: var(--lk-text-3);
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    line-height: 16px;
  }

  .busy {
    display: flex;
    justify-content: center;
    padding: 12px;
    opacity: 0;
    animation: lk-picker-busy 0.15s linear 0.3s forwards;
  }

  @keyframes lk-picker-busy {
    to {
      opacity: 1;
    }
  }

  .row {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) 20px;
    align-items: center;
    column-gap: 12px;
    width: 100%;
    padding: 6px 8px;
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .row:hover {
    background: var(--lk-sunken);
  }

  .nm {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ck {
    color: var(--lk-accent-text);
    display: inline-flex;
  }

  .list.all-on .row {
    cursor: default;
  }

  .list.all-on .row:hover {
    background: transparent;
  }

  .list.all-on .nm,
  .list.all-on .ck {
    color: var(--lk-text-3);
  }

  .list.all-on .row :global(.lk-avatar) {
    opacity: 0.5;
  }

  .empty {
    padding: 24px 8px;
    text-align: center;
    color: var(--lk-text-2);
  }
</style>
