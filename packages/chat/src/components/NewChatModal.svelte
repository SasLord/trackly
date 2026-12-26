<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { pluralizeRu } from '@trackly/kit/utils/pluralize';
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkInput from '@trackly/link-design/LkInput.svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import { getChatHost } from '../host';
  import { matchesEveryone, newChatState, toggleEveryone } from '../policies/newChat';
  import { normalizeQuery } from '../policies/search';
  import { upsertConversation } from '../stores/conversations.svelte';
  import { chatEveryone, loadEveryoneOverview, returnToRoom } from '../stores/everyone.svelte';
  import { showChatToast } from '../toast.svelte';
  import type { ImConversation, ImPerson } from '../types';
  import PeoplePicker from './PeoplePicker.svelte';

  // Диалог «Написать» (UI-SPEC §6.3): один человек — диалог (идемпотентно), несколько — комната.
  // Phase 55.1 (UI-SPEC §2): строка «Все сотрудники» и возврат в покинутые комнаты «для всех».
  let {
    open,
    meId,
    conversations,
    onClose,
    onopen,
  }: {
    open: boolean;
    meId: number | null;
    conversations: ImConversation[];
    onClose: () => void;
    onopen: (c: ImConversation) => void;
  } = $props();

  /** Сколько вышедших комнат видно до «Показать ещё». */
  const LEFT_PREVIEW = 2;

  let selected = $state<ImPerson[]>([]);
  let title = $state('');
  let busy = $state(false);
  let everyoneOn = $state(false);
  let remembered = $state<ImPerson[]>([]);
  let query = $state('');
  let leftOpen = $state(false);
  let showAll = $state(false);
  let bodyEl = $state<HTMLDivElement | null>(null);
  let nameEl = $state<HTMLDivElement | null>(null);
  /** Растёт при сбросе окна: поздний ответ возврата не трогает уже закрытое. */
  let session = 0;

  const ids = $derived(selected.map((p) => p.userId).filter((id) => id !== meId));
  const st = $derived(
    newChatState({ selected: ids, title, conversations, meId, everyone: everyoneOn }),
  );

  const q = $derived(normalizeQuery(query));
  const count = $derived(chatEveryone.memberCount);
  const showAllRow = $derived(everyoneOn || matchesEveryone(query));
  const leftRows = $derived(
    everyoneOn ? [] : chatEveryone.left.filter((r) => normalizeQuery(r.title).includes(q)),
  );
  // Непустой запрос сам раскрывает блок и показывает все совпадения.
  const expanded = $derived(q !== '' || leftOpen);
  const visibleLeft = $derived(q !== '' || showAll ? leftRows : leftRows.slice(0, LEFT_PREVIEW));
  const moreLeft = $derived(leftRows.length - visibleLeft.length);
  const leftNote = $derived(
    count === null
      ? 'Вы вышли'
      : `Вы вышли · ${count} ${pluralizeRu(count, ['сотрудник', 'сотрудника', 'сотрудников'])}`,
  );

  function reset(): void {
    session += 1;
    selected = [];
    title = '';
    everyoneOn = false;
    remembered = [];
    query = '';
    leftOpen = false;
    showAll = false;
  }

  // Окно может закрыть и родитель (щелчок по уведомлению): сброс по самому признаку `open`.
  $effect(() => {
    const isOpen = open;
    untrack(() => {
      if (isOpen) void loadEveryoneOverview();
      else reset();
    });
  });

  function close(): void {
    reset();
    onClose();
  }

  function flipEveryone(): void {
    const next = toggleEveryone({ on: everyoneOn, selected, remembered });
    everyoneOn = next.on;
    selected = next.selected;
    remembered = next.remembered;
    if (next.on) void tick().then(() => nameEl?.querySelector('input')?.focus());
  }

  function onDisclosureKey(e: KeyboardEvent): void {
    if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return;
    e.preventDefault();
    leftOpen = e.key === 'ArrowRight';
  }

  async function revealAll(): Promise<void> {
    showAll = true;
    await tick();
    bodyEl?.querySelectorAll<HTMLElement>('[data-return]')[LEFT_PREVIEW]?.focus();
  }

  async function comeBack(conversationId: number): Promise<void> {
    const mine = session;
    const dto = await returnToRoom(conversationId);
    if (mine !== session) return;
    if (!dto) {
      // Строка могла уйти вместе с фокусом: без него Escape не дойдёт до окна.
      await tick();
      if (document.activeElement === document.body) {
        bodyEl?.querySelector<HTMLInputElement>('#chat-people-input')?.focus();
      }
      return;
    }
    reset();
    onClose();
    onopen(dto);
  }

  function isConv(v: unknown): v is ImConversation {
    return !!v && typeof v === 'object' && typeof (v as ImConversation).id === 'number';
  }

  async function submit(): Promise<void> {
    if (busy || st.disabled) return;
    busy = true;
    try {
      const host = getChatHost();
      let dto: unknown;
      if (st.mode === 'dialog') {
        dto = await host.call('im_open_dialog', { peerUserId: ids[0] });
      } else if (st.mode === 'everyone') {
        dto = await host.call('im_room_create', {
          title: title.trim(),
          memberUserIds: [],
          everyone: true,
        });
      } else {
        dto = await host.call('im_room_create', { title: title.trim(), memberUserIds: ids });
      }
      if (!isConv(dto)) throw new Error('bad im response');
      upsertConversation(dto);
      reset();
      onClose();
      onopen(dto);
    } catch {
      // Введённое сохраняется: человек может повторить.
      showChatToast('error', 'Не удалось создать беседу');
    } finally {
      busy = false;
    }
  }
</script>

<LkModal {open} title="Новая беседа" width={560} onClose={close}>
  <div class="body" bind:this={bodyEl}>
    <PeoplePicker
      {selected}
      onchange={(next) => (selected = next)}
      {meId}
      bind:query
      allOn={everyoneOn}
      onAllOff={flipEveryone}
      aboveShown={showAllRow || leftRows.length > 0}
    >
      {#snippet between()}
        {#if st.mode === 'room' || st.mode === 'everyone'}
          <div class="name" bind:this={nameEl}>
            <span class="lbl">Название комнаты</span>
            <LkInput
              bind:value={title}
              label="Название комнаты"
              placeholder={st.mode === 'everyone'
                ? 'Например, Новости и объявления'
                : 'Название комнаты'}
              maxlength={80}
              onkeydown={(e) => {
                if (e.key === 'Enter') {
                  e.preventDefault();
                  void submit();
                }
              }}
            />
            {#if st.hint}
              <p class="hint">{st.hint}</p>
            {:else if st.mode === 'everyone'}
              <p class="hint">Историю комнаты увидят все сотрудники, в том числе новые.</p>
            {/if}
          </div>
        {/if}
      {/snippet}
      {#snippet above()}
        {#if showAllRow}
          <div class="grp" role="group" aria-label="Все сотрудники">
            <button
              type="button"
              class="row everyone"
              data-everyone
              aria-pressed={everyoneOn}
              aria-describedby="chat-everyone-sub"
              onclick={flipEveryone}
            >
              <Avatar kind="everyone" name="Все сотрудники" id="everyone" size={32} />
              <span class="two">
                <span class="l1">
                  Все сотрудники
                  {#if count !== null}<span class="num">({count})</span>{/if}
                </span>
                <span class="l2" id="chat-everyone-sub">Включая тех, кто придёт позже</span>
              </span>
              <span class="ck"
                >{#if everyoneOn}<Icon name="check" size={20} />{/if}</span
              >
            </button>
          </div>
        {/if}
        {#if leftRows.length > 0}
          <button
            type="button"
            class="disclosure"
            aria-expanded={expanded}
            aria-controls="chat-everyone-left"
            onclick={() => (leftOpen = !leftOpen)}
            onkeydown={onDisclosureKey}
          >
            <span class="chev" class:closed={!expanded}><Icon name="chevron-down" size={16} /></span
            >
            Комнаты для всех, из которых вы вышли ({leftRows.length})
          </button>
          <div
            class="grp"
            id="chat-everyone-left"
            role="group"
            aria-label="Комнаты для всех, из которых вы вышли"
          >
            {#if expanded}
              {#each visibleLeft as r (r.conversationId)}
                <button
                  type="button"
                  class="row back"
                  data-return={r.conversationId}
                  aria-label={`Вернуться в комнату «${r.title}»`}
                  aria-busy={chatEveryone.returning === r.conversationId ? 'true' : undefined}
                  onclick={() => void comeBack(r.conversationId)}
                >
                  <Avatar kind="everyone" name={r.title} id={r.conversationId} size={32} />
                  <span class="two">
                    <span class="l1" title={r.title}>{r.title}</span>
                    <span class="l2">{leftNote}</span>
                  </span>
                  {#if chatEveryone.returning === r.conversationId}
                    <LkSpinner size={16} label="Возвращаем" />
                  {:else}
                    <span class="pill">Вернуться</span>
                  {/if}
                </button>
              {/each}
              {#if moreLeft > 0}
                <div class="more">
                  <LkButton variant="link" onclick={() => void revealAll()}>
                    Показать ещё {moreLeft}
                  </LkButton>
                </div>
              {/if}
            {/if}
          </div>
        {/if}
      {/snippet}
    </PeoplePicker>
  </div>
  {#snippet footer()}
    <LkButton variant="secondary" onclick={close}>Отмена</LkButton>
    <LkButton variant="primary" disabled={st.disabled} loading={busy} onclick={submit}>
      {st.label}
    </LkButton>
  {/snippet}
</LkModal>

<style>
  .body {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-2);
  }

  .name {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .lbl {
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    color: var(--lk-text-2);
  }

  .hint {
    margin: 0;
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }

  .grp {
    display: flex;
    flex: none;
    flex-direction: column;
  }

  .row {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) 20px;
    align-items: center;
    column-gap: var(--lk-space-3);
    box-sizing: border-box;
    width: 100%;
    height: 52px;
    padding: var(--lk-space-2);
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .row.back {
    grid-template-columns: 32px minmax(0, 1fr) auto;
  }

  .row:hover,
  .disclosure:hover {
    background: var(--lk-sunken);
  }

  .row:focus-visible,
  .disclosure:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .two {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .l1,
  .l2 {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .l1 {
    font-weight: 600;
    line-height: 20px;
  }

  .l2 {
    color: var(--lk-text-2);
    font-size: var(--lk-fs-caption);
    font-variant-numeric: tabular-nums;
    line-height: 16px;
  }

  .num {
    color: var(--lk-text-2);
    font-variant-numeric: tabular-nums;
    font-weight: 400;
  }

  .ck {
    display: inline-flex;
    color: var(--lk-accent-text);
  }

  .disclosure {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--lk-space-2);
    box-sizing: border-box;
    width: 100%;
    height: 32px;
    padding: var(--lk-space-2);
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-text-3);
    font: inherit;
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    line-height: 16px;
    text-align: left;
    cursor: pointer;
  }

  .chev {
    display: inline-flex;
  }

  .chev.closed {
    transform: rotate(-90deg);
  }

  .pill {
    display: inline-flex;
    align-items: center;
    box-sizing: border-box;
    height: 32px;
    padding: 0 var(--lk-space-4);
    border: 1px solid var(--lk-border-strong);
    border-radius: var(--lk-radius-md);
    background: var(--lk-surface);
    font-weight: 600;
  }

  .more {
    display: flex;
  }
</style>
