<script lang="ts">
  import { previewText } from '../policies/preview';
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import { getChatHost, type ForeignInfoSource } from '../host';
  import { fullDateTitle } from '../policies/dates';
  import {
    DIALOG_LEGEND,
    dialogReadLine,
    moreNote,
    reactionTabs,
    readerLabel,
    sectionTitle,
    tabPeople,
    unreadEmptyText,
  } from '../policies/infoPolicy';
  import { INFO_ERROR_TEXT, closeInfo, infoState, retryInfo } from '../stores/messageInfo.svelte';
  import type { ImConversation } from '../types';

  // «Информация о сообщении» (UI-SPEC §7.10, MOP-05). Комната: «Прочитали · N», «Ещё не прочитали · M»,
  // «Реакции» с вкладками-чипами; диалог 1:1: одна строка о прочтении и пояснение значков. Время
  // прочтения форматируется из readAtUtc сервера (D-24); нет времени — «время неизвестно» (D-31).
  // Имена и эмодзи выводятся текстовыми узлами.
  // Чужая лента (Фаза 52): `foreign` + `foreignSource` — данные снаружи, общий infoState и
  // getChatHost() не читаются; вид прежний.
  let {
    conversations,
    foreign = false,
    foreignSource = undefined,
  }: {
    conversations: ImConversation[];
    foreign?: boolean;
    foreignSource?: ForeignInfoSource;
  } = $props();

  const isOpen = $derived(foreign ? (foreignSource?.open ?? false) : infoState.open);
  const isLoading = $derived(foreign ? (foreignSource?.loading ?? false) : infoState.loading);
  const hasError = $derived(foreign ? (foreignSource?.error ?? false) : infoState.error);
  const m = $derived(foreign ? (foreignSource?.message ?? null) : infoState.message);
  const info = $derived(foreign ? (foreignSource?.info ?? null) : infoState.info);

  function close(): void {
    if (foreign) foreignSource?.onClose();
    else closeInfo();
  }

  function retry(): void {
    if (foreign) foreignSource?.onRetry();
    else void retryInfo();
  }
  const conv = $derived(m ? conversations.find((c) => c.id === m.conversationId) : undefined);
  const isDialog = $derived(conv?.kind === 'dialog');
  const now = $derived(foreign ? Math.floor(Date.now() / 1000) : getChatHost().now());
  const readers = $derived(info?.readers ?? []);
  const unread = $derived(info?.unread ?? []);
  const reactions = $derived(info?.reactions ?? []);
  const tabs = $derived(reactionTabs(reactions));

  let tab = $state<string | null>(null);
  const people = $derived(tabPeople(reactions, tab));

  $effect(() => {
    // Новая «Информация» — снова вкладка «Все».
    if (isOpen && m) tab = null;
  });
</script>

<LkModal open={isOpen} title="Информация о сообщении" width={560} onClose={close}>
  {#if m}
    <div class="msg">
      <div class="meta">
        <span class="who">{m.authorFullName ?? ''}</span>
        <span class="when">{fullDateTitle(m.createdAtUtc)}</span>
      </div>
      <div class="text">{previewText(m.bodyJson, m.bodyText)}</div>
    </div>
  {/if}

  {#if isLoading && info === null}
    <div class="state" role="status">Загрузка…</div>
  {:else if hasError}
    <div class="state" role="alert">
      <span>{INFO_ERROR_TEXT}</span>
      <LkButton variant="secondary" onclick={retry}>Повторить</LkButton>
    </div>
  {:else if info !== null}
    {#if isDialog}
      <div class="dialog" role="status">{dialogReadLine(info, now)}</div>
      <div class="legend">{DIALOG_LEGEND}</div>
    {:else}
      <section class="sec" aria-label="Прочитали">
        <h3>{sectionTitle('Прочитали', readers.length)}</h3>
        {#each readers as r (r.userId)}
          <div class="row">
            <Avatar name={r.fullName} id={r.userId} size={32} />
            <span class="nm">{r.fullName}</span>
            <span class="t">{readerLabel(r, now)}</span>
          </div>
        {/each}
        {#if readers.length === 0}<div class="none">Пока никто</div>{/if}
        {#if info.readersMore}<div class="more">{moreNote(readers.length)}</div>{/if}
      </section>
      <section class="sec" aria-label="Ещё не прочитали">
        <h3>{sectionTitle('Ещё не прочитали', unread.length)}</h3>
        {#each unread as u (u.userId)}
          <div class="row">
            <Avatar name={u.fullName} id={u.userId} size={32} />
            <span class="nm">{u.fullName}</span>
          </div>
        {/each}
        {#if unread.length === 0}
          <div class={info.frozen === true ? 'frozen' : 'none'}>{unreadEmptyText(info)}</div>
        {/if}
        {#if info.unreadMore}<div class="more">{moreNote(unread.length)}</div>{/if}
      </section>
    {/if}
    {#if tabs.length > 0}
      <section class="sec" aria-label="Реакции">
        <h3>Реакции</h3>
        <div class="tabs" role="tablist">
          {#each tabs as t (t.emoji ?? '*')}
            <button
              type="button"
              role="tab"
              class="chip"
              class:on={tab === t.emoji}
              aria-selected={tab === t.emoji}
              onclick={() => (tab = t.emoji)}>{t.label}</button
            >
          {/each}
        </div>
        {#each people as p (p.userId + p.emoji)}
          <div class="row">
            <Avatar name={p.fullName} id={p.userId} size={32} />
            <span class="nm">{p.fullName}</span>
            <span class="t">{p.emoji}</span>
          </div>
        {/each}
      </section>
    {/if}
  {/if}
  {#snippet footer()}
    <LkButton variant="primary" onclick={close}>Закрыть</LkButton>
  {/snippet}
</LkModal>

<style>
  .msg {
    padding: 10px 12px;
    border-radius: var(--lk-radius-md);
    background: var(--lk-sunken);
    margin-bottom: var(--lk-space-3);
  }

  .meta {
    display: flex;
    gap: 8px;
    align-items: baseline;
    font-size: var(--lk-fs-caption);
  }

  .who {
    font-weight: 600;
    color: var(--lk-text);
  }

  .when {
    color: var(--lk-text-3);
  }

  .text {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    color: var(--lk-text);
  }

  .state {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 24px 8px;
    color: var(--lk-text-2);
  }

  .dialog {
    font-weight: 600;
    color: var(--lk-text);
  }

  .legend {
    margin-top: 4px;
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }

  .sec {
    max-height: 220px;
    overflow-y: auto;
    margin-top: var(--lk-space-3);
  }

  h3 {
    margin: 0 0 6px;
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    color: var(--lk-text-2);
  }

  .row {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) auto;
    align-items: center;
    column-gap: 10px;
    padding: 4px 0;
  }

  .nm {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--lk-text);
  }

  .t {
    font-size: 12px;
    color: var(--lk-text-3);
  }

  .frozen {
    font-size: 14px;
    color: var(--lk-text-2);
  }

  .none,
  .more {
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-3);
  }

  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 6px;
  }

  .chip {
    padding: 2px 10px;
    border: 1px solid var(--lk-border);
    border-radius: 999px;
    background: transparent;
    color: var(--lk-text);
    cursor: pointer;
    font: inherit;
    font-size: var(--lk-fs-caption);
  }

  .chip.on {
    background: var(--lk-sunken);
    border-color: var(--lk-accent);
  }

  .chip:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }
</style>
