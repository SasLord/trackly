<script lang="ts">
  // Окно выбора Автора (фаза 52, план 19; ADM-06, D-15, D-16, UI-SPEC §4.1, §4.2): режим
  // assign — «Назначить Автора» в активной комнате, режим unarchive — возврат из архива,
  // когда в комнате нет действующего Автора. Поиск людей идёт на сервере (chatmod_people_search
  // через modApi.peopleSearch); набранный, но не выбранный текст выбором не считается.
  import { onDestroy } from 'svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Dropdown from '@trackly/kit/components/Dropdown.svelte';
  import Modal from '@trackly/kit/components/Modal.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { modApi, type ModPersonDto, type ModRoomRowDto } from '@trackly/chatmod/modApi';
  import {
    ASSIGN_LABEL,
    isStateConflict,
    UNARCHIVE_LABEL,
    NOT_MEMBER_HINT,
    orderPeople,
    pickerIntro,
    sectionOf,
    showNotMemberHint,
    type PickerMode,
  } from '@trackly/chatmod/roomsView';
  import {
    CANCEL_BUTTON,
    TOAST_UNARCHIVED,
    TOAST_UNARCHIVE_FAILED,
    TOAST_ROOM_CHANGED,
    ASSIGN_BUTTON,
    AUTHOR_FIELD,
    NEW_AUTHOR_FIELD,
    AUTHOR_PLACEHOLDER,
    PEOPLE_LOAD_FAILED,
    TOAST_AUTHOR_ASSIGNED,
    TOAST_ASSIGN_FAILED,
  } from '@trackly/chatmod/texts';

  interface Props {
    mode: PickerMode;
    room: ModRoomRowDto;
    /** Закрыто без изменений (Отмена, Esc, крестик). */
    onClose: () => void;
    /** Операция выполнена или состояние изменил другой администратор: вкладка перечитывает список. */
    onDone: () => void;
  }

  const { mode, room, onClose, onDone }: Props = $props();

  const SEARCH_ID = 'mod-rooms-author-field';
  let query = $state('');
  let people = $state<ModPersonDto[]>([]);
  let picked = $state<ModPersonDto | null>(null);
  let searching = $state(false);
  let searchError = $state(false);
  let submitting = $state(false);
  let searchSeq = 0;

  const ordered = $derived(orderPeople(people, mode));
  const title = $derived(mode === 'unarchive' ? UNARCHIVE_LABEL : ASSIGN_LABEL);
  const primaryLabel = $derived(mode === 'unarchive' ? UNARCHIVE_LABEL : ASSIGN_BUTTON);
  const hint = $derived(showNotMemberHint(picked, mode));

  async function runSearch(q: string) {
    const my = ++searchSeq;
    searching = true;
    searchError = false;
    try {
      const res = await modApi.peopleSearch(room.conversationId, q.trim());
      if (my !== searchSeq) return;
      people = res.people;
    } catch {
      if (my !== searchSeq) return;
      people = [];
      searchError = true;
    } finally {
      if (my === searchSeq) searching = false;
    }
  }

  function onQueryInput(v: string) {
    query = v;
    // Правка текста после выбора снимает выбор: засчитывается только выбранная строка.
    if (picked !== null && v !== picked.name) picked = null;
  }

  function pick(p: ModPersonDto) {
    picked = p;
    query = p.name;
  }

  function close() {
    if (!submitting) onClose();
  }

  async function submit() {
    const who = picked;
    if (who === null || submitting) return;
    submitting = true;
    try {
      if (mode === 'unarchive') {
        await modApi.roomUnarchive(room.conversationId, who.userId);
        pushToast('success', TOAST_UNARCHIVED);
      } else {
        await modApi.authorAssign(room.conversationId, who.userId);
        pushToast('success', TOAST_AUTHOR_ASSIGNED);
      }
      onDone();
    } catch (e) {
      if (isStateConflict(e)) {
        pushToast('info', TOAST_ROOM_CHANGED);
        onDone();
      } else {
        pushToast('error', mode === 'unarchive' ? TOAST_UNARCHIVE_FAILED : TOAST_ASSIGN_FAILED);
      }
    } finally {
      submitting = false;
    }
  }

  onDestroy(() => {
    searchSeq++;
  });

  const noExpand = (): ModPersonDto[] => [];
</script>

<Modal open={true} {title} size="md" initialFocus=".author-field input" onClose={close}>
  <p class="intro">{pickerIntro(mode, room.title, !room.noAuthor)}</p>
  <div class="author-field">
    <label class="field-label" for={SEARCH_ID}>
      {mode === 'unarchive' ? AUTHOR_FIELD : NEW_AUTHOR_FIELD}
    </label>
    <Dropdown
      variant="combobox"
      flat={true}
      id={SEARCH_ID}
      value={query}
      placeholder={AUTHOR_PLACEHOLDER}
      invalid={searchError}
      loading={searching}
      groups={ordered}
      getGroupId={(p: ModPersonDto) => p.userId}
      getGroupName={(p: ModPersonDto) => p.name}
      getGroupSection={(p: ModPersonDto) => sectionOf(p, mode)}
      getGroupCount={() => 0}
      isGroupExpandable={() => false}
      isGroupSelected={(p: ModPersonDto) => picked?.userId === p.userId}
      onExpandGroup={noExpand}
      getMemberId={(p: ModPersonDto) => p.userId}
      getMemberName={(p: ModPersonDto) => p.name}
      onSearch={(q) => void runSearch(q)}
      {onQueryInput}
      onPickGroup={pick}
      onPickMember={() => {}}
    />
    {#if searchError}
      <p class="field-error" role="alert">{PEOPLE_LOAD_FAILED}</p>
    {:else if hint}
      <p class="field-hint">{NOT_MEMBER_HINT}</p>
    {/if}
  </div>
  {#snippet footer()}
    <Button variant="secondary" disabled={submitting} onclick={close}>{CANCEL_BUTTON}</Button>
    <Button
      variant="primary"
      disabled={picked === null}
      loading={submitting}
      onclick={() => void submit()}
    >
      {primaryLabel}
    </Button>
  {/snippet}
</Modal>

<style lang="scss">
  .intro {
    margin: 0 0 var(--tr-space-md);
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);
  }

  .field-label {
    display: block;
    margin-bottom: var(--tr-space-2xs);
    font-size: var(--tr-font-size-caption);
    font-weight: var(--tr-font-weight-semibold);
    color: var(--tr-text-secondary);
  }

  .field-hint {
    margin: var(--tr-space-2xs) 0 0;
    font-size: 12px;
    color: var(--tr-text-secondary);
  }

  .field-error {
    margin: var(--tr-space-2xs) 0 0;
    font-size: 12px;
    color: var(--tr-danger-text);
  }
</style>
