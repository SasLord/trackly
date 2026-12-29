<script lang="ts">
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkInput from '@trackly/link-design/LkInput.svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import {
    FORWARD_MAX,
    canSubmit,
    forwardFailReason,
    forwardTargets,
    targetDisabled,
  } from '../policies/forwardPolicy';
  import { isEveryone, isRoomLike } from '../policies/kinds';
  import {
    closeForward,
    forwardState,
    submitForward,
    toggleForwardTarget,
  } from '../stores/forward.svelte';
  import type { ImConversation } from '../types';

  // «Переслать сообщение» (UI-SPEC §7.11 с отклонением D-18: чекбоксы вместо радио, до 10 бесед).
  // В списке только беседы, куда можно писать; поля комментария нет (D-19). После ответа
  // показывается результат по целям (успех / ошибка). Названия и ошибки — текстовые узлы.
  let {
    conversations,
    onopenconv,
    note = null,
  }: {
    conversations: ImConversation[];
    /** Открыть беседу (кнопка-ссылка тоста после пересылки в одну беседу). */
    onopenconv?: (conversationId: number) => void;
    /** Предупреждение под поиском (DSN-10); null - строки нет. */
    note?: string | null;
  } = $props();

  // Выбор и поиск — в сторе: сбрасываются при каждом открытии и смене пользователя (C-WR-01).
  const selected = $derived(forwardState.selected);
  const list = $derived(forwardTargets(conversations, forwardState.query));
  const results = $derived(forwardState.results);

  function titleOf(c: ImConversation): string {
    return (isRoomLike(c.kind) ? c.title : (c.peerFullName ?? c.title)) ?? '';
  }

  function titleById(id: number): string {
    const c = conversations.find((x) => x.id === id);
    return c ? titleOf(c) : 'Беседа';
  }

  function close(): void {
    closeForward();
  }
</script>

<LkModal open={forwardState.open} title="Переслать сообщение" width={480} onClose={close}>
  {#if results === null}
    <LkInput
      bind:value={forwardState.query}
      label="Найти беседу"
      placeholder="Найти беседу"
      icon="search"
    />
    {#if note}<p class="note">{note}</p>{/if}
    <div class="list" role="group" aria-label="Беседы">
      {#each list as c (c.id)}
        <label class="row" class:off={targetDisabled(selected, c.id)}>
          <input
            type="checkbox"
            checked={selected.includes(c.id)}
            disabled={targetDisabled(selected, c.id)}
            onchange={() => toggleForwardTarget(c.id)}
          />
          <Avatar
            kind={isEveryone(c.kind) ? 'everyone' : isRoomLike(c.kind) ? 'room' : 'person'}
            name={titleOf(c)}
            id={isRoomLike(c.kind) ? c.id : (c.peerUserId ?? c.id)}
            size={32}
            presence={false}
            photo={isRoomLike(c.kind) || c.peerUserId != null}
          />
          <span class="nm">{titleOf(c)}</span>
        </label>
      {/each}
      {#if list.length === 0}
        <div class="empty" role="status">Беседа не найдена</div>
      {/if}
    </div>
    <div class="count" aria-live="polite">Выбрано: {selected.length} из {FORWARD_MAX}</div>
  {:else}
    <ul class="res" aria-label="Результат пересылки">
      {#each results as r (r.conversationId)}
        <li class:fail={!r.ok}>
          <span class="nm">{titleById(r.conversationId)}</span>
          <span class="st">{r.ok ? 'Переслано' : forwardFailReason(r.error)}</span>
        </li>
      {/each}
    </ul>
  {/if}
  {#snippet footer()}
    {#if results === null}
      <LkButton variant="secondary" onclick={close}>Отмена</LkButton>
      <LkButton
        variant="primary"
        disabled={!canSubmit(selected)}
        loading={forwardState.busy}
        onclick={() => void submitForward(selected, onopenconv)}
      >
        Переслать
      </LkButton>
    {:else}
      <LkButton variant="primary" onclick={close}>Закрыть</LkButton>
    {/if}
  {/snippet}
</LkModal>

<style>
  .note {
    margin: var(--lk-space-2) 0 0;
    color: var(--lk-text-2);
    font-size: 12px;
    font-weight: 400;
    line-height: 16px;
  }

  .list {
    display: flex;
    flex-direction: column;
    min-height: 96px;
    max-height: 280px;
    margin-top: var(--lk-space-2);
    overflow-y: auto;
  }

  .row {
    display: grid;
    grid-template-columns: 20px 32px minmax(0, 1fr);
    align-items: center;
    column-gap: 12px;
    padding: 6px 8px;
    border-radius: var(--lk-radius-md);
    color: var(--lk-text);
    cursor: pointer;
  }

  .row:hover {
    background: var(--lk-sunken);
  }

  .row.off {
    opacity: 0.5;
    cursor: default;
  }

  .row input {
    width: 16px;
    height: 16px;
    margin: 0;
    accent-color: var(--lk-accent);
  }

  .row input:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .nm {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .empty {
    padding: 24px 8px;
    text-align: center;
    color: var(--lk-text-2);
  }

  .count {
    margin-top: var(--lk-space-2);
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }

  .res {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-2);
  }

  .res li {
    display: grid;
    gap: 2px;
  }

  .st {
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }

  .fail .st {
    color: var(--lk-danger-text);
  }
</style>
