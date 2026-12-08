<script lang="ts">
  import { onDestroy, onMount, type Snippet } from 'svelte';
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import { normalizeQuery } from '../policies/search';
  import { chatPeople, clearPeopleSearch, searchPeople } from '../stores/peopleSearch.svelte';
  import type { ImPerson } from '../types';

  // Выбор людей: поле с чипами и список с галочками (UI-SPEC §6.3). Переиспользуется диалогом
  // «Новая беседа» и панелью «Участники» (D-14). Выбор хранит родитель; сюда он приходит
  // через `selected`, обратно уходит через `onchange`.
  let {
    selected,
    onchange,
    meId = null,
    excludeUserIds = [],
    label = 'Кому',
    placeholder = 'Начните вводить фамилию',
    inputId = 'chat-people-input',
    between,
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
  } = $props();

  let query = $state('');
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

  function toggle(p: ImPerson): void {
    if (hidden.has(p.userId)) return;
    onchange(isOn(p.userId) ? selected.filter((x) => x.userId !== p.userId) : [...selected, p]);
  }

  function onInput(): void {
    searchPeople(query, true);
  }

  function onKey(e: KeyboardEvent): void {
    if (e.key === 'Backspace' && query === '' && selected.length > 0) {
      onchange(selected.slice(0, -1));
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const first = candidates[0];
      if (q !== '' && first) {
        toggle(first);
        query = '';
        searchPeople('', true);
      }
    }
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

<div class="list" role="group" aria-label="Сотрудники">
  {#each candidates as p (p.userId)}
    <button
      type="button"
      class="row"
      data-person={p.userId}
      aria-pressed={isOn(p.userId)}
      onclick={() => toggle(p)}
    >
      <Avatar name={p.fullName} id={p.userId} size={32} />
      <span class="nm">{p.fullName}</span>
      <span class="ck"
        >{#if isOn(p.userId)}<Icon name="check" size={20} />{/if}</span
      >
    </button>
  {/each}
  {#if candidates.length === 0 && !chatPeople.loading}
    <div class="empty" role="status">
      {chatPeople.error ? 'Не удалось загрузить список' : 'Сотрудник не найден'}
    </div>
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

  .empty {
    padding: 24px 8px;
    text-align: center;
    color: var(--lk-text-2);
  }
</style>
