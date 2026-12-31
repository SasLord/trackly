<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import AttachmentTypeIcon, {
    iconKindForMime,
  } from '@trackly/attachments/AttachmentTypeIcon.svelte';
  import { attachmentUrl } from '@trackly/attachments/api';
  import { actorLabel, removerUnknown } from '@trackly/attachments/labels';
  import type { AttachmentDto } from '@trackly/attachments/types';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import { formatFileSize } from '@trackly/kit/utils/formatFileSize';

  // Плитка файла заявки (Фаза 57, UI-SPEC §3.5). Имена файлов и людей - текстовые узлы.
  let {
    item,
    kind = 'active',
    disabledWhy,
    onactivate,
    onmenu,
  }: {
    item: AttachmentDto;
    kind?: 'active' | 'uploading' | 'deleted';
    /** Почему действия недоступны; undefined - доступны. */
    disabledWhy?: string;
    /** Щелчок по файлу: открыть или скачать. */
    onactivate?: () => void;
    onmenu?: (anchor: HTMLElement) => void;
  } = $props();

  let thumbFailed = $state(false);
  // Миниатюра могла не прийти из-за обрыва: связь вернулась - пробуем снова.
  $effect(() => {
    if (disabledWhy === undefined) thumbFailed = false;
  });

  const name = $derived(item.originalName);
  const ext = $derived(name.includes('.') ? name.split('.').pop()!.toUpperCase() : '');
  const showThumb = $derived(item.hasThumbnail && !item.missing && !thumbFailed);
  const line = $derived.by(() => {
    if (kind !== 'deleted' || item.deletedAtUtc === null)
      return `${actorLabel(item.uploadedByName, item.uploadedById)}, ${formatDateTimeShort(item.createdAtUtc)}`;
    const who = removerUnknown(item)
      ? 'Убран правкой сообщения'
      : `Удалил: ${actorLabel(item.deletedByName, item.deletedById)}`;
    return `${who}, ${formatDateTimeShort(item.deletedAtUtc)}`;
  });
  const label = $derived.by(() => {
    if (item.missing) return `Файл не найден: «${name}»`;
    return `${item.viewable ? 'Открыть' : 'Скачать'} «${name}»${item.fromMessage ? ', из чата' : ''}`;
  });
</script>

<li>
  {#if kind === 'uploading'}
    <div class="file" aria-busy="true">
      <span class="preview"><LkSpinner size={16} /></span>
      <span class="caption">
        <span class="name" title={name}>{name}</span>
        <span class="meta">Загрузка…</span>
      </span>
    </div>
  {:else}
    <button
      type="button"
      class="file"
      aria-label={label}
      title={disabledWhy}
      disabled={disabledWhy !== undefined}
      onclick={onactivate}
    >
      <span class="preview">
        {#if showThumb}
          <img
            src={attachmentUrl(item.id, 'thumb')}
            alt=""
            loading="lazy"
            onerror={() => (thumbFailed = true)}
          />
        {:else if item.missing}
          <span class="missing">Файл не найден</span>
        {:else}
          <AttachmentTypeIcon kind={iconKindForMime(item.mime, name)} />
          {#if ext}<span class="ext">{ext}</span>{/if}
        {/if}
        {#if item.fromMessage}<span class="from-chat" title="Из чата">Из чата</span>{/if}
      </span>
      <span class="caption">
        <span class="name" title={name}>{name}</span>
        <span class="meta">{formatFileSize(item.sizeBytes)}</span>
        <span class="meta" title={line}>{line}</span>
      </span>
    </button>
    <button
      type="button"
      class="more"
      title={disabledWhy ?? 'Действия'}
      aria-label="Действия: {name}"
      aria-haspopup="menu"
      disabled={disabledWhy !== undefined}
      onclick={(e) => onmenu?.(e.currentTarget)}
    >
      <Icon name="more" />
    </button>
  {/if}
</li>

<style lang="scss">
  li {
    position: relative;
    min-width: 0;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    list-style: none;
  }

  .file {
    display: flex;
    flex-direction: column;
    width: 100%;
    padding: 0;
    border: 0;
    border-radius: var(--lk-radius-md);
    overflow: hidden;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
  }

  button {
    cursor: pointer;

    &:disabled {
      opacity: 0.45;
      cursor: not-allowed;
    }

    &:focus-visible {
      outline: 2px solid var(--lk-focus);
      outline-offset: -2px;
    }
  }

  button.file:hover:not(:disabled) .name {
    text-decoration: underline;
  }

  /* Внутри рамку закрыла бы картинка. */
  .file:focus-visible {
    outline-offset: 0;
  }

  .preview {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--lk-space-1);
    height: 96px;
    background: var(--lk-sunken);
    color: var(--lk-text-2);
    font-size: var(--lk-fs-caption);
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .missing {
    color: var(--lk-warning-text);
  }

  .from-chat {
    position: absolute;
    left: var(--lk-space-1);
    bottom: var(--lk-space-1);
    padding: 0 6px;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-sm);
    background: var(--lk-surface);
    color: var(--lk-text-2);
    line-height: 16px;
  }

  /* Справа внизу место кнопке «Действия». */
  .caption {
    display: flex;
    flex-direction: column;
    min-width: 0;
    padding: var(--lk-space-2) var(--lk-space-6) var(--lk-space-2) var(--lk-space-2);
  }

  .name,
  .meta {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-text-2);
    font-variant-numeric: tabular-nums;
  }

  .more {
    position: absolute;
    right: 0;
    bottom: var(--lk-space-2);
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text-2);

    &:hover:not(:disabled) {
      background: var(--lk-sunken);
    }
  }
</style>
