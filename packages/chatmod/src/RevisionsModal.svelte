<script lang="ts">
  // «История правок» чужого сообщения (фаза 52, план 39; ADM-05, UI-SPEC §5.6). Окно острова ДС
  // Link: версии от новой к исходной, тело версии рисует DocView (форматирование, без {@html}),
  // вложения версии плитками. Данные приходят снаружи (foreignFeedStore), общих сторов чата нет.
  import AttachmentViewer from '@trackly/attachments/AttachmentViewer.svelte';
  import AttachmentTypeIcon, {
    iconKindForMime,
  } from '@trackly/attachments/AttachmentTypeIcon.svelte';
  import type { AttachmentDto } from '@trackly/attachments/types';
  import { formatFileSize } from '@trackly/kit/utils/formatFileSize';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import DocView from '@trackly/chat/render/DocView.svelte';
  import type { ImMessage, ImMessageAttachment } from '@trackly/chat/types';
  import type { ModAttachmentDto, ModRevisionDto } from './modApi';
  import {
    REV_ERROR,
    REV_FILE_DELETED,
    REV_REMOVED,
    REV_TITLE,
    TEXT_RETRY,
    revisionLabel,
    unavailableLabel,
  } from './foreignFeedView';

  interface Props {
    open: boolean;
    message: ImMessage | null;
    revisions: ModRevisionDto[];
    loading: boolean;
    error: boolean;
    onClose: () => void;
    onRetry: () => void;
  }
  const { open, message, revisions, loading, error, onClose, onRetry }: Props = $props();

  let viewer = $state<{ items: AttachmentDto[]; startId: number } | null>(null);

  // Просмотр закрыт вместе с окном: после clear()/закрытия чужих файлов в состоянии не остаётся.
  $effect(() => {
    if (!open) viewer = null;
  });

  /** Документ версии; не разобрался — null, тогда показывается обычный текст. */
  function parsedDoc(json: string): Record<string, unknown> | null {
    try {
      const v: unknown = JSON.parse(json);
      if (typeof v !== 'object' || v === null) return null;
      const d = (v as Record<string, unknown>)['doc'];
      return typeof d === 'object' && d !== null && (d as Record<string, unknown>)['type'] === 'doc'
        ? (d as Record<string, unknown>)
        : null;
    } catch {
      return null;
    }
  }

  function toAtt(a: ModAttachmentDto): ImMessageAttachment {
    return {
      id: a.id,
      name: a.name,
      mime: a.mime,
      size: a.size,
      hasThumb: a.mime.startsWith('image/') && a.unavailable !== true,
    };
  }

  function toDto(a: ModAttachmentDto): AttachmentDto {
    return {
      id: a.id,
      originalName: a.name,
      mime: a.mime,
      sizeBytes: a.size,
      hasThumbnail: a.mime.startsWith('image/'),
      viewable: true,
      missing: false,
      uploadedByName: null,
      uploadedById: null,
      createdAtUtc: 0,
      deletedByName: null,
      deletedById: null,
      deletedAtUtc: null,
      fromMessage: true,
      removedByEdit: false,
    };
  }

  function openFile(r: ModRevisionDto, a: ModAttachmentDto): void {
    viewer = {
      items: r.attachments.filter((x) => x.unavailable !== true).map(toDto),
      startId: a.id,
    };
  }
</script>

<LkModal {open} title={REV_TITLE} width={480} {onClose}>
  <div class="body">
    {#if loading}
      <div class="state"><LkSpinner size={24} /></div>
    {:else if error}
      <div class="state">
        <p class="err">{REV_ERROR}</p>
        <LkButton variant="secondary" onclick={onRetry}>{TEXT_RETRY}</LkButton>
      </div>
    {:else}
      <ol class="list">
        {#each revisions as r, i (i)}
          {@const doc = parsedDoc(r.bodyJson)}
          <li class="ver">
            <div class="cap">{revisionLabel(r)}</div>
            <div class="text">
              {#if doc && message}
                <DocView
                  node={doc}
                  ctx={{
                    attachments: r.attachments.map(toAtt),
                    messageId: message.id,
                    conversationId: message.conversationId,
                  }}
                />
              {:else}
                <span class="plain">{r.bodyText}</span>
              {/if}
            </div>
            {#if r.attachments.length > 0}
              <div class="files">
                {#each r.attachments as a (a.id)}
                  <div class="file">
                    {#if a.unavailable}
                      <span class="gone">{unavailableLabel(a.name)}</span>
                    {:else}
                      <button
                        type="button"
                        class="tile"
                        title={a.name}
                        onclick={() => openFile(r, a)}
                      >
                        <span class="ico"
                          ><AttachmentTypeIcon kind={iconKindForMime(a.mime, a.name)} /></span
                        >
                        <span class="nm">{a.name}</span>
                        <span class="sz">{formatFileSize(a.size)}</span>
                      </button>
                    {/if}
                    {#if a.removedByEdit}<span class="removed">{REV_REMOVED}</span
                      >{:else if a.fileDeleted}<span class="removed">{REV_FILE_DELETED}</span>{/if}
                  </div>
                {/each}
              </div>
            {/if}
          </li>
        {/each}
      </ol>
    {/if}
  </div>
  {#snippet footer()}
    <LkButton variant="secondary" onclick={onClose}>Закрыть</LkButton>
  {/snippet}
</LkModal>

{#if viewer}
  <AttachmentViewer
    items={viewer.items}
    startId={viewer.startId}
    open={true}
    onClose={() => (viewer = null)}
  />
{/if}

<style>
  .body {
    max-height: 60vh;
    overflow-y: auto;
  }

  .state {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 16px 0;
  }

  .err {
    margin: 0;
    color: var(--lk-text);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ver {
    padding: 8px 12px;
    background: var(--lk-sunken);
    border-radius: var(--lk-radius-md);
  }

  .cap {
    font-size: 12px;
    font-weight: 600;
    color: var(--lk-text-2);
  }

  .text {
    margin-top: 4px;
    color: var(--lk-text);
    overflow-wrap: anywhere;
  }

  .plain {
    white-space: pre-wrap;
  }

  .files {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 8px;
  }

  .file {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .tile {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    max-width: 100%;
    padding: 6px 8px;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    background: var(--lk-surface);
    color: var(--lk-text);
    cursor: pointer;
  }

  .tile:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .ico {
    display: inline-flex;
    flex: none;
  }

  .nm {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sz {
    flex: none;
    font-size: 12px;
    color: var(--lk-text-3);
  }

  .gone {
    color: var(--lk-text-3);
  }

  .removed {
    font-size: 12px;
    color: var(--lk-text-3);
  }
</style>
