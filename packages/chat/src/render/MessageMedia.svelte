<script lang="ts">
  import AttachmentViewer from '@trackly/attachments/AttachmentViewer.svelte';
  import AttachmentTypeIcon, {
    iconKindForMime,
  } from '@trackly/attachments/AttachmentTypeIcon.svelte';
  import { attachmentUrl, probeAttachment } from '@trackly/attachments/api';
  import { CODEC_TEXT, mediaKind, pauseOthers } from '@trackly/attachments/media';
  import type { AttachmentDto } from '@trackly/attachments/types';
  import { formatFileSize } from '@trackly/kit/utils/formatFileSize';
  import { getSurface } from '@trackly/link-design/surface';
  import type { ImMessageAttachment } from '../types';

  // Вложения сообщения (D-05). Метаданные берутся ТОЛЬКО из attachments[] сообщения: id из
  // документа без записи — плашка «Файл недоступен», запрос по такому id не выполняется (T-49-13-3).
  // `inline` — картинка внутри текста (<= 360x240); `blocks` — блоки в конце: картинки сеткой
  // превью, аудио проигрывателем на месте (55.4 D-05), прочие файлы плитками 280x56. До нажатия
  // ничего не скачивается: видео открывается просмотрщиком, у аудио preload="none".
  // Файл, удалённый из «Вложений» заявки (`deleted`), - плитка «Файл удалён»: у стёртого имя и тип
  // пустые, поэтому признак проверяется раньше вида файла.
  let {
    attachments,
    messageId,
    conversationId,
    ids,
    mode,
  }: {
    attachments: ImMessageAttachment[];
    messageId: number;
    conversationId: number;
    ids: number[];
    mode: 'inline' | 'blocks';
  } = $props();

  const onScreen = getSurface();
  const entries = $derived(
    ids.map((id) => ({ id, item: attachments.find((a) => a.id === id) ?? null })),
  );
  const isRemoved = (a: ImMessageAttachment) => a.deleted === true;
  const isImg = (a: ImMessageAttachment) => a.mime.toLowerCase().startsWith('image/');

  // Просмотрщик листает все вложения сообщения.
  const items = $derived<AttachmentDto[]>(
    attachments
      .filter((a) => a.deleted !== true)
      .map((a) => ({
        id: a.id,
        originalName: a.name,
        mime: a.mime,
        sizeBytes: a.size,
        hasThumbnail: a.hasThumb,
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
      })),
  );

  let viewerId = $state<number | null>(null);
  let failed = $state<Record<number, boolean>>({});
  const imgs = $derived(
    entries.filter((e) => e.item !== null && !isRemoved(e.item) && isImg(e.item)),
  );
  const audios = $derived(
    entries.filter(
      (e) => e.item !== null && !isRemoved(e.item) && mediaKind(e.item.mime) === 'audio',
    ),
  );
  const files = $derived(
    entries.filter(
      (e) =>
        e.item !== null &&
        (isRemoved(e.item) || (!isImg(e.item) && mediaKind(e.item.mime) !== 'audio')),
    ),
  );
  // Почему запись не играет; «Повторить» есть везде, кроме незнакомого кодека.
  let mute = $state<Record<number, { text: string; retry: boolean }>>({});

  /**
   * До нажатия запись не качается, поэтому обрыв связи, 404 и незнакомый кодек приходят одним
   * кодом «источник не поддерживается». Различает их проба, как в просмотрщике.
   */
  async function onAudioError(e: Event, id: number) {
    const code = (e.currentTarget as globalThis.HTMLMediaElement).error?.code;
    const found = await probeAttachment(id);
    if (found === 'missing') mute[id] = { text: 'Файл не найден.', retry: true };
    else if (found === 'error' || code === globalThis.MediaError.MEDIA_ERR_NETWORK)
      mute[id] = { text: 'Не удалось загрузить запись.', retry: true };
    else mute[id] = { text: CODEC_TEXT, retry: false };
  }
  const lost = $derived(entries.filter((e) => e.item === null));

  function ext(name: string): string {
    return name.includes('.') ? (name.split('.').pop() ?? '').toUpperCase() : '';
  }
</script>

{#snippet thumb(a: ImMessageAttachment)}
  <button
    type="button"
    class="img"
    aria-label={`Открыть «${a.name}»`}
    data-msg={messageId}
    data-conv={conversationId}
    onclick={() => (viewerId = a.id)}
  >
    {#if a.hasThumb && !failed[a.id]}
      <img
        src={attachmentUrl(a.id, 'thumb')}
        alt={a.name}
        loading="lazy"
        onerror={() => (failed[a.id] = true)}
      />
    {:else}
      <span class="noimg">{a.name}</span>
    {/if}
  </button>
{/snippet}

{#snippet gone()}
  <span class="gone">Файл недоступен</span>
{/snippet}

{#snippet removed()}
  <span class="removed">Файл удалён</span>
{/snippet}

{#if mode === 'inline'}
  {#each entries as e (e.id)}
    {#if e.item === null}{@render gone()}
    {:else if isRemoved(e.item)}{@render removed()}
    {:else if isImg(e.item)}{@render thumb(e.item)}
    {:else}<span class="gone">{e.item.name}</span>{/if}
  {/each}
{:else}
  {#if imgs.length > 0}
    <div class="grid">
      {#each imgs as e (e.id)}{@render thumb(e.item as ImMessageAttachment)}{/each}
    </div>
  {/if}
  {#each audios as e (e.id)}
    {@const a = e.item as ImMessageAttachment}
    {@const why = mute[a.id]}
    <div class="audio">
      <button type="button" class="aud-name" title={a.name} onclick={() => (viewerId = a.id)}>
        <span class="nm">{a.name}</span>
        <span class="sub">{formatFileSize(a.size)}</span>
      </button>
      {#if why}
        <p class="sub note" role="alert">{why.text}</p>
        {#if why.retry}
          <button type="button" class="retry" onclick={() => delete mute[a.id]}>Повторить</button>
        {/if}
      {:else}
        <!-- Скачивание только кнопкой просмотрщика: своё «Скачать» проигрывателя идёт мимо журнала. -->
        <audio
          src={attachmentUrl(a.id, 'file')}
          controls
          controlslist="nodownload"
          preload="none"
          aria-label={a.name}
          onplay={(ev) => pauseOthers(ev.currentTarget)}
          oncontextmenu={(ev) => ev.preventDefault()}
          onerror={(ev) => onAudioError(ev, a.id)}
        ></audio>
      {/if}
    </div>
  {/each}
  {#if files.length > 0 || lost.length > 0}
    <div class="grid">
      {#each files as e (e.id)}
        {@const a = e.item as ImMessageAttachment}
        {#if isRemoved(a)}{@render removed()}
        {:else}
          <button
            type="button"
            class="tile"
            title={a.name}
            aria-label={mediaKind(a.mime) === 'video' ? `Смотреть «${a.name}»` : undefined}
            onclick={() => (viewerId = a.id)}
          >
            <span class="ico"><AttachmentTypeIcon kind={iconKindForMime(a.mime, a.name)} /></span>
            <span class="txt">
              <span class="nm">{a.name}</span>
              <span class="sub"
                >{ext(a.name)}{ext(a.name) ? ' · ' : ''}{formatFileSize(a.size)}</span
              >
            </span>
          </button>
        {/if}
      {/each}
      {#each lost as e (e.id)}{@render gone()}{/each}
    </div>
  {/if}
{/if}

{#if viewerId !== null}
  <AttachmentViewer
    {items}
    startId={viewerId}
    open={onScreen()}
    onClose={() => (viewerId = null)}
  />
{/if}

<style>
  .grid {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 6px;
  }

  .img {
    display: inline-block;
    max-width: 360px;
    max-height: 240px;
    padding: 0;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    background: var(--lk-sunken);
    overflow: hidden;
    cursor: zoom-in;
    vertical-align: middle;
  }

  .img img {
    display: block;
    max-width: 360px;
    max-height: 240px;
    object-fit: contain;
  }

  .noimg {
    display: block;
    padding: 16px;
    color: var(--lk-text-3);
    font-size: 12px;
  }

  .tile {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 280px;
    height: 56px;
    padding: 0 12px;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    background: var(--lk-surface);
    color: var(--lk-text);
    text-align: left;
    cursor: pointer;
  }

  .audio {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 360px;
    max-width: 100%;
    margin-top: 6px;
    padding: 8px 12px;
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    background: var(--lk-surface);
  }

  .audio audio {
    width: 100%;
    height: 40px;
  }

  .aud-name {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
    padding: 0;
    border: 0;
    background: none;
    color: var(--lk-text);
    text-align: left;
    cursor: pointer;
  }

  .aud-name:hover .nm {
    text-decoration: underline;
  }

  .aud-name .sub {
    flex: none;
  }

  .note {
    margin: 0;
  }

  .retry {
    align-self: flex-start;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--lk-accent-text);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    text-decoration: underline;
    cursor: pointer;
  }

  .ico {
    flex: none;
    display: inline-flex;
    width: 32px;
    height: 32px;
  }

  .txt {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .nm {
    overflow: hidden;
    font-size: 14px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sub {
    color: var(--lk-text-3);
    font-size: 12px;
  }

  .removed {
    display: inline-flex;
    align-items: center;
    padding: 8px 12px;
    border-radius: var(--lk-radius-md);
    background: var(--lk-sunken);
    color: var(--lk-text-2);
    font-size: 12px;
    font-weight: 400;
    line-height: 16px;
  }

  .gone {
    color: var(--lk-text-3);
    font-size: 12px;
    font-style: italic;
  }
</style>
