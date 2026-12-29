<script lang="ts">
  // Фаза 49, план 12 (UI-SPEC §9.7): чипы файлов черновика над полем ввода. Монтаж — в Composer (план 14).
  // Имя и текст ошибки выводятся только текстом Svelte; `title` — обычный атрибут без HTML (T-49-12-1).
  import AttachmentTypeIcon, {
    iconKindForMime,
  } from '@trackly/attachments/AttachmentTypeIcon.svelte';
  import { formatFileSize } from '@trackly/kit/utils/formatFileSize';
  import Icon from '@trackly/link-design/Icon.svelte';
  import { canRetry, chatDraftFiles, remove, retry } from '../stores/draftFiles.svelte';
  import type { DraftFileChip } from '../types';

  interface Props {
    conversationId: number;
    /** D-05: вставить прикреплённую картинку в текст по id вложения. */
    onInsertImage: (attachmentId: number) => void;
    /** id картинок, уже вставленных в текст: у них вместо кнопки метка «В тексте». */
    insertedIds?: number[];
    /** Фаза 50: чипы правки сообщения вместо чипов черновика (вместе с обработчиками). */
    source?: {
      chips: DraftFileChip[];
      onRemove: (key: string) => void;
      onRetry: (key: string) => void;
      canRetry: (key: string) => boolean;
    } | null;
  }
  const { conversationId, onInsertImage, insertedIds = [], source = null }: Props = $props();

  const chips = $derived(
    source ? source.chips : (chatDraftFiles.byConversation[conversationId] ?? []),
  );
  const retryable = (key: string): boolean => (source ? source.canRetry(key) : canRetry(key));
  const doRetry = (key: string): void =>
    source ? source.onRetry(key) : retry(conversationId, key);
  const doRemove = (key: string): void =>
    source ? source.onRemove(key) : void remove(conversationId, key);
</script>

{#if chips.length > 0}
  <ul class="chips" aria-label="Прикреплённые файлы">
    {#each chips as chip (chip.key)}
      {@const isImage = chip.mime.toLowerCase().startsWith('image/')}
      {@const inserted = chip.attachmentId !== null && insertedIds.includes(chip.attachmentId)}
      <li
        class="chip"
        data-state={chip.state}
        title={chip.state === 'error' ? chip.errorText : chip.deleted ? 'Файл удалён' : chip.name}
      >
        <span class="icon"><AttachmentTypeIcon kind={iconKindForMime(chip.mime, chip.name)} /></span
        >
        <span class="text">
          <span class="name">{chip.deleted ? 'Файл удалён' : chip.name}</span>
          {#if chip.deleted}
            <!-- Ни размера, ни вставки: файла больше нет, чип можно только убрать. -->
          {:else if chip.state === 'error'}
            <span class="sub err" role="alert">{chip.errorText}</span>
          {:else}
            <span class="sub">
              {formatFileSize(chip.size)}
              {#if chip.state === 'ready' && isImage && chip.attachmentId !== null}
                {#if inserted}
                  <span class="tag">В тексте</span>
                {:else}
                  <button
                    type="button"
                    class="link"
                    onclick={() => onInsertImage(chip.attachmentId as number)}
                    >Вставить в текст</button
                  >
                {/if}
              {/if}
            </span>
          {/if}
        </span>
        {#if chip.state === 'error' && retryable(chip.key)}
          <button type="button" class="link err" onclick={() => doRetry(chip.key)}>Повторить</button
          >
        {/if}
        <button
          type="button"
          class="close"
          aria-label="Убрать файл"
          title="Убрать файл"
          onclick={() => doRemove(chip.key)}
        >
          <Icon name="close" size={14} />
        </button>
        {#if chip.state === 'uploading'}
          <span
            class="track"
            role="progressbar"
            aria-label="Загрузка файла"
            aria-valuemin="0"
            aria-valuemax="100"
          >
            <span class="bar"></span>
          </span>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .chips {
    list-style: none;
    margin: 0;
    padding: var(--lk-space-2) var(--lk-space-3) 0;
    display: flex;
    flex-wrap: wrap;
    gap: var(--lk-space-2);
  }
  .chip {
    position: relative;
    box-sizing: border-box;
    height: 48px;
    min-width: 200px;
    width: 200px;
    max-width: 320px;
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    padding: 0 var(--lk-space-1) 0 var(--lk-space-2);
    background: var(--lk-surface);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    overflow: hidden;
    color: var(--lk-text);
  }
  .chip[data-state='error'] {
    width: auto;
  }
  .icon {
    flex: none;
    display: inline-flex;
    color: var(--lk-text-2);
  }
  .icon :global(svg) {
    width: 24px;
    height: 24px;
  }
  .text {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .name {
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub {
    font-size: 12px;
    color: var(--lk-text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    display: flex;
    gap: var(--lk-space-2);
  }
  .sub.err {
    color: var(--lk-danger-text);
  }
  .tag {
    color: var(--lk-text-3);
  }
  .link {
    flex: none;
    background: none;
    border: 0;
    padding: 0;
    font: inherit;
    font-size: 12px;
    color: var(--lk-accent-text);
    text-decoration: underline;
    cursor: pointer;
  }
  .link.err {
    color: var(--lk-danger-text);
  }
  .close {
    flex: none;
    width: 24px;
    height: 24px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: none;
    border: 0;
    border-radius: var(--lk-radius-sm);
    color: var(--lk-text-2);
    cursor: pointer;
  }
  .close:hover {
    background: var(--lk-sunken);
    color: var(--lk-text);
  }
  .close:focus-visible,
  .link:focus-visible {
    outline: 2px solid var(--lk-focus);
    outline-offset: 1px;
  }
  .track {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--lk-border);
    overflow: hidden;
  }
  .bar {
    display: block;
    height: 100%;
    width: 40%;
    background: var(--lk-text-2);
    animation: slide 1.2s ease-in-out infinite;
  }
  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(250%);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .bar {
      animation: none;
      width: 100%;
    }
  }
</style>
