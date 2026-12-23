<script lang="ts">
  // Окно выбора Автора в Link (фаза 52, план 48; D-25, ADM-06, UI-SPEC §4.1, §4.2, §13.7):
  // режим assign — «Назначить Автора», режим unarchive — возврат из архива без действующего
  // Автора. Поле поиска и список-выбор внутри LkModal. Выбором считается только выбранная
  // строка (T-52-48-01): любая правка текста снимает выбор. Ответ сервера повторно не
  // отсеивается, иначе теряется правило «ё = е». Права проверяет сервер (ModerateChat).
  import { onDestroy, onMount, tick } from 'svelte';
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkInput from '@trackly/link-design/LkInput.svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { showChatToast } from '@trackly/chat/toast.svelte';
  import { modApi, type ModPersonDto, type ModRoomRowDto } from '@trackly/chatmod/modApi';
  import {
    ASSIGN_LABEL,
    isStateConflict,
    NOT_MEMBER_HINT,
    orderPeople,
    pickerIntro,
    sectionOf,
    showNotMemberHint,
    UNARCHIVE_LABEL,
    type PickerMode,
  } from '@trackly/chatmod/roomsView';
  import {
    ASSIGN_BUTTON,
    AUTHOR_PLACEHOLDER,
    CANCEL_BUTTON,
    LOADING_MORE,
    NEW_AUTHOR_FIELD,
    NOTHING_FOUND,
    PEOPLE_LOAD_FAILED,
    TOAST_ASSIGN_FAILED,
    TOAST_AUTHOR_ASSIGNED,
    TOAST_ROOM_CHANGED,
    TOAST_UNARCHIVE_FAILED,
    TOAST_UNARCHIVED,
  } from '@trackly/chatmod/texts';
  import { moderation } from '../../lib/moderation.svelte';

  interface Props {
    mode: PickerMode;
    room: ModRoomRowDto;
    /** Закрыто без изменений (Отмена, Esc, крестик): комната остаётся как была. */
    onClose: () => void;
    /** Операция выполнена или состояние изменил другой администратор. */
    onDone: () => void;
  }

  const { mode, room, onClose, onDone }: Props = $props();

  const SEARCH_ID = 'mod-rooms-author-field';
  const SEARCH_DELAY_MS = 250;

  let query = $state('');
  let people = $state<ModPersonDto[]>([]);
  let picked = $state<ModPersonDto | null>(null);
  let searching = $state(true);
  let searchError = $state(false);
  let submitting = $state(false);
  let listbox = $state<HTMLDivElement | null>(null);

  let seq = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const title = $derived(mode === 'unarchive' ? UNARCHIVE_LABEL : ASSIGN_LABEL);
  const primaryLabel = $derived(mode === 'unarchive' ? UNARCHIVE_LABEL : ASSIGN_BUTTON);
  const ordered = $derived(orderPeople(people, mode));
  // Секции идут подряд; пустой секции нет по построению.
  const sections = $derived.by(() => {
    const out: { name: string; people: ModPersonDto[] }[] = [];
    for (const p of ordered) {
      const name = sectionOf(p, mode);
      const last = out[out.length - 1];
      if (last?.name === name) last.people.push(p);
      else out.push({ name, people: [p] });
    }
    return out;
  });
  /** Строка, на которую ведёт Tab и ↓ из поля: выбранная, иначе первая. */
  const tabStop = $derived(picked?.userId ?? ordered[0]?.userId);
  const hint = $derived(showNotMemberHint(picked, mode));

  async function runSearch(my: number): Promise<void> {
    try {
      const res = await modApi.peopleSearch(room.conversationId, query.trim());
      if (my !== seq) return;
      people = res.people;
    } catch {
      if (my !== seq) return;
      people = [];
      searchError = true;
    }
    searching = false;
  }

  /** Новый запрос: прежние строки сразу убираются, прежний ответ отбрасывается. */
  function search(delay: number): void {
    if (timer !== undefined) clearTimeout(timer);
    const my = ++seq;
    searching = true;
    searchError = false;
    timer = setTimeout(() => void runSearch(my), delay);
  }

  function setQuery(value: string): void {
    if (value === query) return;
    query = value;
    picked = null;
    search(SEARCH_DELAY_MS);
  }

  function options(): HTMLElement[] {
    return listbox ? Array.from(listbox.querySelectorAll<HTMLElement>('[role="option"]')) : [];
  }

  function field(): HTMLElement | null {
    return document.getElementById(SEARCH_ID);
  }

  function onFieldKey(e: KeyboardEvent): void {
    if (e.key !== 'ArrowDown') return;
    e.preventDefault();
    const all = options();
    (all.find((o) => o.tabIndex === 0) ?? all[0])?.focus();
  }

  function onOptionKey(e: KeyboardEvent): void {
    const all = options();
    const at = all.indexOf(e.currentTarget as HTMLElement);
    if (e.key === 'ArrowDown') all[Math.min(all.length - 1, at + 1)]?.focus();
    else if (e.key === 'ArrowUp') (at <= 0 ? field() : all[at - 1])?.focus();
    else if (e.key === 'Home') all[0]?.focus();
    else if (e.key === 'End') all[all.length - 1]?.focus();
    // Enter и пробел — обычное нажатие кнопки; Esc обрабатывает LkModal.
    else return;
    e.preventDefault();
  }

  function close(): void {
    if (!submitting) onClose();
  }

  async function submit(): Promise<void> {
    const who = picked;
    if (who === null || submitting || moderation.offline) return;
    submitting = true;
    try {
      if (mode === 'unarchive') {
        await modApi.roomUnarchive(room.conversationId, who.userId);
        showChatToast('info', TOAST_UNARCHIVED);
      } else {
        await modApi.authorAssign(room.conversationId, who.userId);
        showChatToast('info', TOAST_AUTHOR_ASSIGNED);
      }
      onDone();
    } catch (e) {
      // Права отозваны: тост уже показал chatHost, экран закрывается.
      if (!moderation.canModerate) return;
      if (isStateConflict(e)) {
        showChatToast('info', TOAST_ROOM_CHANGED);
        onDone();
      } else {
        showChatToast('error', mode === 'unarchive' ? TOAST_UNARCHIVE_FAILED : TOAST_ASSIGN_FAILED);
      }
    } finally {
      submitting = false;
    }
  }

  onMount(() => {
    search(0);
    // Два такта: LkModal сам ставит фокус на первый элемент (крестик), поле должно быть позже.
    void tick()
      .then(() => tick())
      .then(() => field()?.focus());
  });
  onDestroy(() => {
    if (timer !== undefined) clearTimeout(timer);
    seq++;
  });
</script>

<LkModal open {title} width={480} onClose={close}>
  <p class="intro">{pickerIntro(mode, room.title, !room.noAuthor)}</p>
  <LkInput
    id={SEARCH_ID}
    label={NEW_AUTHOR_FIELD}
    placeholder={AUTHOR_PLACEHOLDER}
    icon="search"
    autocomplete="off"
    onkeydown={onFieldKey}
    bind:value={() => query, setQuery}
  />
  <div class="list" role="listbox" aria-label={NEW_AUTHOR_FIELD} bind:this={listbox}>
    {#if searching}
      <p class="state"><LkSpinner size={14} />{LOADING_MORE}</p>
    {:else if !searchError && sections.length === 0}
      <p class="state">{NOTHING_FOUND}</p>
    {:else}
      {#each sections as section (section.name)}
        <div role="group" aria-label={section.name}>
          <div class="section" aria-hidden="true">{section.name}</div>
          {#each section.people as p (p.userId)}
            {@const selected = picked?.userId === p.userId}
            <button
              type="button"
              class="option"
              role="option"
              aria-selected={selected}
              tabindex={p.userId === tabStop ? 0 : -1}
              onclick={() => (picked = p)}
              onkeydown={onOptionKey}
            >
              <Avatar name={p.name} id={p.userId} size={24} />
              <span class="name">{p.name}</span>
              {#if selected}<span class="mark"><Icon name="check" size={16} /></span>{/if}
            </button>
          {/each}
        </div>
      {/each}
    {/if}
  </div>
  {#if searchError}
    <p class="field-error" role="alert">{PEOPLE_LOAD_FAILED}</p>
  {:else if hint}
    <p class="field-hint">{NOT_MEMBER_HINT}</p>
  {/if}
  {#snippet footer()}
    <LkButton variant="secondary" disabled={submitting} onclick={close}>{CANCEL_BUTTON}</LkButton>
    <LkButton variant="primary" disabled={picked === null} loading={submitting} onclick={submit}>
      {primaryLabel}
    </LkButton>
  {/snippet}
</LkModal>

<style>
  .intro {
    margin: 0 0 var(--lk-space-3);
    color: var(--lk-text);
    font-size: 14px;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .list {
    max-height: 280px;
    margin-top: var(--lk-space-2);
    overflow-y: auto;
  }

  .state {
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    margin: 0;
    padding: 8px 12px;
    color: var(--lk-text-2);
    font-size: 14px;
  }

  .section {
    padding: 8px 12px 4px;
    color: var(--lk-text-2);
    font-size: 12px;
    font-weight: 600;
  }

  .option {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 40px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text);
    font: inherit;
    font-size: 14px;
    text-align: left;
    cursor: pointer;
  }

  .option:hover {
    background: var(--lk-sunken);
  }

  .option[aria-selected='true'] {
    background: var(--lk-accent-soft);
  }

  .option:focus-visible {
    outline: none;
    box-shadow: inset 0 0 0 2px var(--lk-focus);
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .mark {
    display: inline-flex;
    color: var(--lk-accent-text);
  }

  .field-hint {
    margin: var(--lk-space-2) 0 0;
    color: var(--lk-text-2);
    font-size: 12px;
  }

  .field-error {
    margin: var(--lk-space-2) 0 0;
    color: var(--lk-danger-text);
    font-size: 14px;
  }
</style>
