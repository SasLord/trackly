<script lang="ts">
  // Фаза 41.3, план 13 (D-05, D-06, D-11, D-13, D-15, D-16, D-17, D-25):
  // секция «Вложения» всех карточек Trackly. Очередь, права, действия и тексты -
  // в intakeQueue.svelte.ts, здесь разметка и правило верхнего окна.
  // Имена файлов и людей выводятся ТОЛЬКО интерполяцией текста.
  import { onMount, untrack } from 'svelte';
  import Modal from '@trackly/kit/components/Modal.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Spinner from '@trackly/kit/components/Spinner.svelte';
  import RowChevron from '@trackly/kit/components/icons/RowChevron.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import AttachmentTile from './AttachmentTile.svelte';
  import AttachmentViewer from './AttachmentViewer.svelte';
  import {
    BLOCK_TEXT,
    CARD_ACCEPT,
    createIntakeQueue,
    deletedText,
    deleteText,
    headingText,
    purgeText,
    rejectedText,
    type AttachmentParentKind,
  } from './intakeQueue.svelte';

  interface Props {
    parentKind: AttachmentParentKind;
    parentId: number;
    readonly?: boolean;
  }

  const { parentKind, parentId, readonly = false }: Props = $props();

  let sectionEl = $state<HTMLElement | null>(null);
  let fileInput = $state<HTMLInputElement | null>(null);

  const q = createIntakeQueue({
    kind: () => parentKind,
    id: () => parentId,
    readonly: () => readonly,
    intakeAllowed,
    toast: pushToast,
  });
  const canAttach = $derived(q.canAttach);
  const canManageDeleted = $derived(q.canManageDeleted);

  // Смена родителя: сбросить состояние и очередь, загрузить заново.
  $effect(() => {
    void parentKind;
    void parentId;
    untrack(q.reset);
  });

  // D-15 / D-25: живое обновление по WebSocket.
  onMount(q.start);

  // Правило «выше хоста нет Modal»: блок в странице (хоста нет, глубина -1) или
  // в Modal. Каждый Modal несёт глубину своей позиции в openStack в атрибуте
  // data-modal-depth; приём файлов разрешён, только если самый верхний открытый
  // Modal и есть хост блока (просмотрщик или подтверждение поверх него — нет).
  function intakeAllowed(): boolean {
    if (!sectionEl) return false;
    const host = sectionEl.closest('[data-modal-depth]');
    const hostDepth = host ? Number(host.getAttribute('data-modal-depth')) : -1;
    let topDepth = -1;
    document.querySelectorAll('[data-modal-depth]').forEach((el) => {
      topDepth = Math.max(topDepth, Number(el.getAttribute('data-modal-depth')));
    });
    return hostDepth === topDepth;
  }

  /** Открыть вложение по id из истории карточки: просмотр или скачивание. */
  export function open(attachmentId: number): void {
    q.open(attachmentId);
  }

  const headingId = `attachments-heading-${Math.random().toString(36).slice(2)}`;
</script>

<svelte:window onpaste={canAttach ? q.handlePaste : undefined} />

<section
  class="attachments"
  class:dragging={q.dragging}
  aria-labelledby={headingId}
  bind:this={sectionEl}
  ondragenter={canAttach ? q.handleDragOver : undefined}
  ondragover={canAttach ? q.handleDragOver : undefined}
  ondragleave={canAttach ? q.handleDragLeave : undefined}
  ondrop={canAttach ? q.handleDrop : undefined}
>
  <div class="section-heading-row">
    <h3 class="section-heading" id={headingId}>{headingText(q.items.length)}</h3>
    {#if canAttach}
      <Button variant="secondary" size="sm" onclick={() => fileInput?.click()}>
        {BLOCK_TEXT.attach}
      </Button>
    {/if}
  </div>

  {#if canAttach}
    <input
      bind:this={fileInput}
      class="hidden-input"
      type="file"
      multiple
      accept={CARD_ACCEPT}
      tabindex="-1"
      aria-hidden="true"
      onchange={q.handlePicked}
    />
  {/if}

  {#if q.dragging}
    <div class="drop-hint" aria-hidden="true">{BLOCK_TEXT.drop}</div>
  {/if}

  {#if q.loading && q.list === null}
    <div class="loading"><Spinner size="sm" /></div>
  {:else if q.loadError && q.list === null}
    <div class="load-error">
      <span>{BLOCK_TEXT.loadError}</span>
      <Button variant="link" size="sm" onclick={() => void q.load(false)}>{BLOCK_TEXT.retry}</Button
      >
    </div>
  {:else if q.items.length === 0 && q.pending.length === 0}
    {#if canAttach}
      <div class="empty-zone">
        <div class="empty-title">{BLOCK_TEXT.emptyTitle}</div>
        <div class="empty-hint">{BLOCK_TEXT.emptyHint}</div>
      </div>
    {:else}
      <p class="empty-plain">{BLOCK_TEXT.emptyPlain}</p>
    {/if}
  {:else}
    <ul class="attachments-grid">
      {#each q.items as item (item.id)}
        <AttachmentTile
          {item}
          {readonly}
          canDelete={q.canDeleteItem(item)}
          onOpen={(i) => q.openViewer(i, 'active')}
          onDownload={q.download}
          onDelete={(i) => (q.confirmDelete = i)}
        />
      {/each}
      {#each q.pending as item (item.id)}
        <AttachmentTile {item} state="uploading" />
      {/each}
    </ul>
  {/if}

  {#if canManageDeleted && q.deletedItems.length > 0}
    <div class="deleted-group">
      <div class="deleted-toggle">
        <RowChevron
          expanded={q.deletedOpen}
          label={deletedText(q.deletedItems.length)}
          onclick={q.toggleDeleted}
        />
        <button
          type="button"
          class="deleted-toggle-text"
          tabindex="-1"
          aria-hidden="true"
          onclick={q.toggleDeleted}
        >
          {deletedText(q.deletedItems.length)}
        </button>
      </div>
      {#if q.deletedOpen}
        <ul class="attachments-grid">
          {#each q.deletedItems as item (item.id)}
            <AttachmentTile
              {item}
              state="deleted"
              {readonly}
              {canManageDeleted}
              onOpen={(i) => q.openViewer(i, 'deleted')}
              onDownload={q.download}
              onRestore={q.doRestore}
              onPurge={(i) => (q.confirmPurge = i)}
            />
          {/each}
        </ul>
      {/if}
    </div>
  {/if}

  {#if q.errors.length > 0}
    <div class="error-list" role="alert">
      <div class="error-head">
        <span class="error-title">{rejectedText(q.errors.length)}</span>
        <Button variant="link" size="sm" onclick={q.hideErrors}>{BLOCK_TEXT.hideErrors}</Button>
      </div>
      <ul>
        {#each q.errors as line, i (i)}
          <li title={line}>{line}</li>
        {/each}
      </ul>
    </div>
  {/if}

  <div class="sr-only" aria-live="polite">{q.announce}</div>
</section>

<AttachmentViewer
  items={q.viewerItems}
  startId={q.viewerStartId}
  open={q.viewerOpen}
  onClose={q.closeViewer}
/>

{#if q.confirmDelete}
  <Modal
    open={true}
    title={BLOCK_TEXT.deleteTitle}
    size="md"
    onClose={() => (q.confirmDelete = null)}
    initialFocus=".modal-footer .btn-secondary"
  >
    <p class="confirm-text">{deleteText(q.confirmDelete.originalName, canManageDeleted)}</p>
    {#snippet footer()}
      <Button variant="secondary" onclick={() => (q.confirmDelete = null)}>
        {BLOCK_TEXT.cancel}
      </Button>
      <Button variant="destructive" loading={q.busy} onclick={() => void q.doDelete()}>
        {BLOCK_TEXT.deleteLabel}
      </Button>
    {/snippet}
  </Modal>
{/if}

{#if q.confirmPurge}
  <Modal
    open={true}
    title={BLOCK_TEXT.purgeTitle}
    size="md"
    onClose={() => (q.confirmPurge = null)}
    initialFocus=".modal-footer .btn-secondary"
  >
    <p class="confirm-text">{purgeText(q.confirmPurge.originalName)}</p>
    {#snippet footer()}
      <Button variant="secondary" onclick={() => (q.confirmPurge = null)}>
        {BLOCK_TEXT.cancel}
      </Button>
      <Button variant="destructive" loading={q.busy} onclick={() => void q.doPurge()}>
        {BLOCK_TEXT.purgeLabel}
      </Button>
    {/snippet}
  </Modal>
{/if}

<style lang="scss">
  .attachments {
    position: relative;
    margin-bottom: var(--tr-space-2xl);
    border: 2px dashed transparent;
    border-radius: var(--tr-radius-md);
  }
  .attachments.dragging {
    border-color: var(--tr-accent);
    background: var(--tr-accent-soft);
  }
  .section-heading-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--tr-space-xs);
    margin-bottom: var(--tr-space-md);
  }
  .section-heading {
    margin: 0;
    font-size: var(--tr-font-size-body);
    font-weight: var(--tr-font-weight-semibold);
    color: var(--tr-text-primary);
  }
  .hidden-input {
    display: none;
  }
  .drop-hint {
    position: absolute;
    inset: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    pointer-events: none;
    font: var(--tr-text-body-strong);
    color: var(--tr-accent-text);
  }
  .loading {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 96px;
  }
  .load-error {
    display: flex;
    align-items: center;
    gap: var(--tr-space-sm);
    font: var(--tr-text-body);
    color: var(--tr-text-secondary);
  }
  .empty-zone {
    padding: 24px var(--tr-space-lg);
    border: 2px dashed var(--tr-border-strong);
    border-radius: var(--tr-radius-md);
    text-align: center;
  }
  .empty-title {
    font: var(--tr-text-body);
    color: var(--tr-text-primary);
  }
  .empty-hint {
    margin-top: var(--tr-space-xs);
    font: var(--tr-text-label);
    color: var(--tr-text-secondary);
  }
  .empty-plain {
    margin: 0;
    font: var(--tr-text-body);
    color: var(--tr-text-tertiary);
  }
  .attachments-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(136px, 1fr));
    gap: var(--tr-space-sm);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .deleted-group {
    margin-top: var(--tr-space-lg);
  }
  .deleted-toggle {
    display: flex;
    align-items: center;
    gap: var(--tr-space-xs);
    margin-bottom: var(--tr-space-sm);
  }
  .deleted-toggle-text {
    padding: 0;
    border: 0;
    background: transparent;
    cursor: pointer;
    font: var(--tr-text-label);
    color: var(--tr-text-secondary);
  }
  .error-list {
    margin-top: var(--tr-space-md);
  }
  .error-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--tr-space-sm);
  }
  .error-title {
    font: var(--tr-text-label);
    color: var(--tr-danger-text);
  }
  .error-list ul {
    margin: var(--tr-space-xs) 0 0;
    padding: 0;
    list-style: none;
  }
  .error-list li {
    font: var(--tr-text-label);
    color: var(--tr-danger-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .confirm-text {
    margin: 0;
    font: var(--tr-text-body);
    color: var(--tr-text-primary);
    white-space: normal;
    text-align: left;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
    border: 0;
  }
</style>
