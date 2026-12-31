<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkConfirm from '@trackly/link-design/LkConfirm.svelte';
  import LkMenu, { type LkMenuItem } from '@trackly/link-design/LkMenu.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import AttachmentViewer from '@trackly/attachments/AttachmentViewer.svelte';
  import {
    BLOCK_TEXT,
    CARD_ACCEPT,
    createIntakeQueue,
    deletedText,
    deleteText,
    headingText,
    purgeText,
    rejectedText,
    type AttachmentGroup,
  } from '@trackly/attachments/intakeQueue.svelte';
  import type { AttachmentDto } from '@trackly/attachments/types';
  import { showChatToast } from '@trackly/chat/toast.svelte';
  import { linkStore } from '../../lib/linkState';
  import { currentTab } from '../../lib/requestsNav.svelte';
  import LkAttachmentTile from './LkAttachmentTile.svelte';

  // «Вложения» заявки в облике Link (Фаза 57, D-01, D-23, UI-SPEC §3.5). Приём, права и тексты - в
  // intakeQueue пакета вложений, те же, что у Trackly.
  let { requestId }: { requestId: number } = $props();

  // Обновление на месте подменяет объект заявки, номер остаётся: без $derived оно стёрло бы очередь.
  const id = $derived(requestId);
  const q = createIntakeQueue({
    kind: () => 'request',
    id: () => id,
    intakeAllowed,
    toast: (kind, text) => showChatToast(kind === 'error' ? 'error' : 'info', text),
  });

  const offline = $derived($linkStore.state.kind === 'offline');
  const disabledWhy = $derived(offline ? 'Нет связи с сервером' : undefined);
  const accepting = $derived(q.canAttach && !offline);
  const headingId = $props.id();

  let heading = $state<HTMLElement>();
  let fileInput = $state<HTMLInputElement>();
  let menu = $state<{ item: AttachmentDto; group: AttachmentGroup; anchor: HTMLElement } | null>(
    null,
  );

  $effect(() => {
    void id;
    untrack(q.reset);
  });
  onMount(q.start);

  // Секция живёт и на скрытой вкладке, а окна Link (LkModal) и просмотрщик глубину не сообщают
  // одинаково: общий у них только aria-modal. Сама секция в окне не бывает.
  function intakeAllowed(): boolean {
    return (
      !offline &&
      currentTab() === 'requests' &&
      document.querySelector('[aria-modal="true"]') === null
    );
  }

  const menuItems = $derived.by((): LkMenuItem[] => {
    if (menu === null) return [];
    const { item, group } = menu;
    const off = { disabled: offline, title: disabledWhy };
    const out: LkMenuItem[] = [];
    if (item.viewable || item.missing) out.push({ id: 'open', label: 'Открыть', ...off });
    out.push({ id: 'download', label: 'Скачать', ...off, disabled: offline || item.missing });
    const own: LkMenuItem[] = [];
    if (group === 'active') {
      if (q.canDeleteItem(item))
        own.push({ id: 'delete', label: BLOCK_TEXT.deleteLabel, danger: true, ...off });
    } else if (q.canManageDeleted) {
      if (!item.removedByEdit) own.push({ id: 'restore', label: 'Восстановить', ...off });
      own.push({ id: 'purge', label: BLOCK_TEXT.purgeLabel, danger: true, ...off });
    }
    if (own.length > 0) own[0].separatorBefore = true;
    return [...out, ...own];
  });

  function onMenuSelect(action: string): void {
    if (menu === null) return;
    const { item, group } = menu;
    menu = null;
    if (action === 'open') q.openViewer(item, group);
    else if (action === 'download') void q.download(item);
    else if (action === 'delete') q.confirmDelete = item;
    else if (action === 'purge') q.confirmPurge = item;
    else void keepFocus(q.doRestore(item));
  }

  function activate(item: AttachmentDto, group: AttachmentGroup): void {
    if (item.viewable || item.missing) q.openViewer(item, group);
    else void q.download(item);
  }

  /** Плитка или кнопка, с которой начали, исчезла: фокус остаётся в разделе. */
  async function keepFocus(done: Promise<void>): Promise<void> {
    await done;
    await tick();
    if (document.activeElement === document.body) heading?.focus();
  }

  // Потерянного файла в наборе просмотра нет: показываем его одного, просмотрщик объяснит.
  const viewerItems = $derived.by(() => {
    const start = [...q.items, ...q.deletedItems].find((i) => i.id === q.viewerStartId);
    return start?.missing ? [start] : q.viewerItems;
  });

  /** Открыть файл из «Истории»: как щелчок по его плитке, в том числе потерянный. */
  export function open(attachmentId: number): void {
    const byId = (i: AttachmentDto) => i.id === attachmentId;
    const active = q.items.find(byId);
    const item = active ?? q.deletedItems.find(byId);
    if (item) activate(item, active ? 'active' : 'deleted');
  }

  /** Перейти к разделу: «есть (2)» у захода в сервис. */
  export function reveal(): void {
    heading?.scrollIntoView({ block: 'start' });
    heading?.focus({ preventScroll: true });
  }
</script>

<svelte:window onpaste={accepting ? q.handlePaste : undefined} />

<section
  class:dragging={q.dragging}
  aria-labelledby={headingId}
  ondragenter={accepting ? q.handleDragOver : undefined}
  ondragover={accepting ? q.handleDragOver : undefined}
  ondragleave={q.handleDragLeave}
  ondrop={q.handleDrop}
>
  <header>
    <h3 id={headingId} tabindex="-1" bind:this={heading}>{headingText(q.items.length)}</h3>
    {#if q.canAttach}
      <LkButton disabled={offline} title={disabledWhy} onclick={() => fileInput?.click()}>
        {BLOCK_TEXT.attach}
      </LkButton>
      <input
        bind:this={fileInput}
        type="file"
        multiple
        accept={CARD_ACCEPT}
        hidden
        onchange={q.handlePicked}
      />
    {/if}
  </header>

  {#if q.loading && q.list === null}
    <LkSpinner size={16} label="Загрузка вложений…" />
  {:else if q.loadError && q.list === null}
    <div class="failed">
      <span>{BLOCK_TEXT.loadError}</span>
      <LkButton onclick={() => void keepFocus(q.load(false))}>{BLOCK_TEXT.retry}</LkButton>
    </div>
  {:else if q.items.length === 0 && q.pending.length === 0}
    {#if q.canAttach}
      <div class="empty">
        <strong>{BLOCK_TEXT.emptyTitle}</strong>
        <span>{BLOCK_TEXT.emptyHint}</span>
      </div>
    {:else}
      <p>{BLOCK_TEXT.emptyPlain}</p>
    {/if}
  {:else}
    <ul class="tiles">
      {#each q.items as item (item.id)}
        <LkAttachmentTile
          {item}
          {disabledWhy}
          onactivate={() => activate(item, 'active')}
          onmenu={(anchor) => (menu = { item, group: 'active', anchor })}
        />
      {/each}
      {#each q.pending as item (item.id)}
        <LkAttachmentTile {item} kind="uploading" />
      {/each}
    </ul>
  {/if}

  {#if q.canManageDeleted && q.deletedItems.length > 0}
    <button type="button" class="toggle" aria-expanded={q.deletedOpen} onclick={q.toggleDeleted}>
      <span class="chevron" class:open={q.deletedOpen}><Icon name="chevron-down" size={16} /></span>
      {deletedText(q.deletedItems.length)}
    </button>
    {#if q.deletedOpen}
      <ul class="tiles">
        {#each q.deletedItems as item (item.id)}
          <LkAttachmentTile
            {item}
            kind="deleted"
            {disabledWhy}
            onactivate={() => activate(item, 'deleted')}
            onmenu={(anchor) => (menu = { item, group: 'deleted', anchor })}
          />
        {/each}
      </ul>
    {/if}
  {/if}

  {#if q.errors.length > 0}
    <div class="errors" role="alert">
      <div class="errors-head">
        <strong>{rejectedText(q.errors.length)}</strong>
        <LkButton
          variant="ghost"
          onclick={() => {
            q.hideErrors();
            void keepFocus(Promise.resolve());
          }}>{BLOCK_TEXT.hideErrors}</LkButton
        >
      </div>
      <ul>
        {#each q.errors as line, i (i)}<li>{line}</li>{/each}
      </ul>
    </div>
  {/if}

  {#if q.dragging}<div class="drop" aria-hidden="true">{BLOCK_TEXT.drop}</div>{/if}
  <div class="sr-only" aria-live="polite">{q.announce}</div>
</section>

{#if menu}
  <LkMenu
    items={menuItems}
    anchor={menu.anchor}
    label="Действия: {menu.item.originalName}"
    onselect={onMenuSelect}
    onclose={() => (menu = null)}
  />
{/if}

<AttachmentViewer
  items={viewerItems}
  startId={q.viewerStartId}
  open={q.viewerOpen && currentTab() === 'requests'}
  onClose={q.closeViewer}
/>

{#if q.confirmDelete}
  <LkConfirm
    open={true}
    title={BLOCK_TEXT.deleteTitle}
    text={deleteText(q.confirmDelete.originalName, q.canManageDeleted)}
    confirmLabel={BLOCK_TEXT.deleteLabel}
    danger
    onconfirm={() => keepFocus(q.doDelete())}
    oncancel={() => (q.confirmDelete = null)}
  />
{/if}

{#if q.confirmPurge}
  <LkConfirm
    open={true}
    title={BLOCK_TEXT.purgeTitle}
    text={purgeText(q.confirmPurge.originalName)}
    confirmLabel={BLOCK_TEXT.purgeLabel}
    danger
    onconfirm={() => keepFocus(q.doPurge())}
    oncancel={() => (q.confirmPurge = null)}
  />
{/if}

<style lang="scss">
  section {
    position: relative;
    display: grid;
    gap: var(--lk-space-2);
    border-radius: var(--lk-radius-md);
  }

  /* Рамка снаружи: содержимое при перетаскивании не сдвигается. */
  .dragging {
    outline: 2px solid var(--lk-accent);
    outline-offset: 4px;
    background: var(--lk-accent-soft);
    box-shadow: 0 0 0 4px var(--lk-accent-soft);
  }

  .drop {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: var(--lk-accent-soft);
    color: var(--lk-accent-text);
    font-weight: 600;
    pointer-events: none;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--lk-space-2);
    min-height: 32px;
  }

  h3 {
    margin: 0;
    font-size: var(--lk-fs-body);
    font-weight: 600;
  }

  h3:focus-visible,
  .toggle:focus-visible {
    outline: 2px solid var(--lk-focus);
    outline-offset: 2px;
    border-radius: var(--lk-radius-sm);
  }

  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(136px, 1fr));
    gap: var(--lk-space-2);
    margin: 0;
    padding: 0;
  }

  .failed {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--lk-space-3);
    color: var(--lk-text-2);
  }

  .empty {
    display: grid;
    gap: var(--lk-space-1);
    color: var(--lk-text-2);

    span {
      font-size: var(--lk-fs-caption);
      line-height: 16px;
    }
  }

  p {
    margin: 0;
    color: var(--lk-text-2);
  }

  .toggle {
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: var(--lk-space-1);
    min-height: 32px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--lk-text-2);
    font: inherit;
    cursor: pointer;

    &:hover {
      color: var(--lk-text);
    }
  }

  .chevron {
    display: inline-flex;
    transform: rotate(-90deg);
  }

  .open {
    transform: none;
  }

  .errors {
    color: var(--lk-danger-text);

    ul {
      margin: 0;
      padding: 0;
      list-style: none;
    }

    li {
      font-size: var(--lk-fs-caption);
      line-height: 16px;
      overflow-wrap: anywhere;
    }
  }

  .errors-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--lk-space-2);
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
