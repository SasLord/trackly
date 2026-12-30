<script lang="ts">
  // Фаза 41.3, план 12 (D-12, D-13): попап просмотра фото и PDF.
  // Рендерится блоком вложений как СОСЕДНИЙ Modal верхнего уровня (не внутри
  // чужого Modal-контента). Тосты не выводит: все состояния — внутри тела.
  import { untrack } from 'svelte';
  import { allowDownload } from './host';
  import Modal from '@trackly/kit/components/Modal.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Spinner from '@trackly/kit/components/Spinner.svelte';
  import IconZoomMode from '@trackly/kit/components/icons/IconZoomMode.svelte';
  import { formatFileSize } from '@trackly/kit/utils/formatFileSize';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import { attachmentUrl, downloadAttachment, probeAttachment } from './api';
  import { actorLabel, removerUnknown } from './labels';
  import { CODEC_TEXT, mediaKind, pauseOthers } from './media';
  import type { AttachmentDto } from './types';
  import { fitSize, loadZoomMode, saveZoomMode, ZOOM_MODES, type ZoomMode } from './zoomMode';

  interface Props {
    /** Навигационный набор: просматриваемые непотерянные вложения родителя. */
    items: AttachmentDto[];
    startId: number | null;
    open: boolean;
    onClose: () => void;
  }

  const { items, startId, open, onClose }: Props = $props();

  type Status = 'loading' | 'ready' | 'missing' | 'error' | 'codec';

  let currentId = $state<number | null>(null);
  // Снимок последнего известного вложения: нужен, чтобы после исчезновения
  // записи из набора (D-15) показать «Вложение удалено.» с прежним именем.
  let snapshot = $state<AttachmentDto | null>(null);
  let lastIndex = $state(0);
  let status = $state<Status>('loading');
  let imgLoaded = $state(false);
  let zoomMode = $state<ZoomMode>(loadZoomMode());
  let naturalW = $state(0);
  let naturalH = $state(0);
  let stageW = $state(0);
  let stageH = $state(0);
  let retryTick = $state(0);
  let downloading = $state(false);
  let probeToken = 0;

  const index = $derived(items.findIndex((i) => i.id === currentId));
  const live = $derived(index >= 0 ? items[index] : null);
  // Реакция или правка сообщения пересоздаёт объекты набора: загрузка следит только за значениями.
  const liveId = $derived(live?.id ?? null);
  const liveMissing = $derived(live?.missing ?? false);
  const removed = $derived(open && currentId !== null && live === null);
  const current = $derived(live ?? snapshot);
  const isImage = $derived(current?.mime.toLowerCase().startsWith('image/') ?? false);
  const isPdf = $derived(current?.mime.toLowerCase() === 'application/pdf');
  const media = $derived(current ? mediaKind(current.mime) : null);
  const showNav = $derived(items.length > 1 || removed);
  const counter = $derived(items.length > 1 && index >= 0 ? `${index + 1} из ${items.length}` : '');
  // Соседи: при удалённом текущем «следующий» занимает его место в наборе.
  const prevItem = $derived(removed ? (items[lastIndex - 1] ?? null) : (items[index - 1] ?? null));
  const nextItem = $derived(removed ? (items[lastIndex] ?? null) : (items[index + 1] ?? null));
  const spinnerVisible = $derived(
    !removed && (status === 'loading' || (status === 'ready' && isImage && !imgLoaded)),
  );
  const canDownload = $derived(!removed && status !== 'missing' && status !== 'loading');
  const fileUrl = $derived(current ? attachmentUrl(current.id, 'file') : '');
  const metaLine = $derived(
    current
      ? [
          formatFileSize(current.sizeBytes),
          // У вложений сообщений автора и времени нет: они видны в самом сообщении.
          ...(current.createdAtUtc > 0
            ? [
                actorLabel(current.uploadedByName, current.uploadedById),
                formatDateTimeShort(current.createdAtUtc),
              ]
            : []),
        ].join(' · ')
      : '',
  );
  const imgSize = $derived(
    fitSize(zoomMode, { w: naturalW, h: naturalH }, { w: stageW, h: stageH }),
  );
  const showZoom = $derived(status === 'ready' && isImage && !removed);
  const ZOOM_LABELS: Record<ZoomMode, string> = {
    fit: 'Уместить целиком',
    width: 'По ширине',
    height: 'По высоте',
    actual: '100%',
  };
  const deletedLine = $derived(
    live && live.deletedAtUtc !== null
      ? `Удалено · ${removerUnknown(live) ? 'убран правкой сообщения' : actorLabel(live.deletedByName, live.deletedById)} · ${formatDateTimeShort(live.deletedAtUtc)}`
      : '',
  );

  // Открытие: встать на стартовое вложение.
  /** Файл, который не удалось сохранить: сообщение видно, пока открыт он сам. */
  let failedId = $state<number | null>(null);

  $effect(() => {
    if (!open) return;
    const sid = startId;
    untrack(() => {
      currentId = sid;
      failedId = null;
      // Режим мог смениться в другом окне просмотра: читаем при каждом открытии.
      zoomMode = loadZoomMode();
    });
  });

  // Снимок и индекс обновляются, пока вложение присутствует в наборе.
  $effect(() => {
    if (live) {
      const found = live;
      const at = index;
      untrack(() => {
        snapshot = found;
        lastIndex = at;
      });
    }
  });

  // Загрузка: проба статуса (404 = потерян), затем прямой URL в img/iframe.
  $effect(() => {
    if (!open || liveId === null) return;
    const id = liveId;
    const flaggedMissing = liveMissing;
    void retryTick;
    untrack(() => {
      imgLoaded = false;
      naturalW = 0;
      naturalH = 0;
      if (flaggedMissing) {
        status = 'missing';
        return;
      }
      status = 'loading';
      const token = ++probeToken;
      void probe(id, token);
    });
  });

  async function probe(id: number, token: number) {
    const found = await probeAttachment(id);
    if (token === probeToken) status = found === 'ok' ? 'ready' : found;
  }

  function go(target: AttachmentDto | null) {
    if (!target) return;
    currentId = target.id;
  }

  function handleKeydown(e: KeyboardEvent) {
    if (!open || e.defaultPrevented) return;
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    const active = document.activeElement;
    if (active instanceof HTMLIFrameElement) return;
    // У проигрывателя стрелки перематывают запись.
    if (active instanceof globalThis.HTMLMediaElement) return;
    e.preventDefault();
    go(e.key === 'ArrowLeft' ? prevItem : nextItem);
  }

  function onImgLoad(e: Event) {
    const img = e.currentTarget as globalThis.HTMLImageElement;
    naturalW = img.naturalWidth;
    naturalH = img.naturalHeight;
    imgLoaded = true;
  }

  /** Сбой сети даёт «Повторить», незнакомый кодек - объяснение и «Скачать» (55.4 D-07). */
  function onMediaError(e: Event) {
    const code = (e.currentTarget as globalThis.HTMLMediaElement).error?.code;
    status = code === globalThis.MediaError.MEDIA_ERR_NETWORK ? 'error' : 'codec';
  }

  /** Звук читается, а картинка нет (например, HEVC без кодека): размер кадра нулевой. */
  function onVideoMeta(e: Event) {
    if ((e.currentTarget as globalThis.HTMLVideoElement).videoWidth === 0) status = 'codec';
  }

  function chooseZoom(mode: ZoomMode) {
    zoomMode = mode;
    saveZoomMode(mode);
  }

  async function download() {
    if (!current || !canDownload || downloading) return;
    const item = current;
    downloading = true;
    failedId = null;
    try {
      // Страж (чужая беседа): запись в журнал ДО сохранения; отказ стража — файл не сохраняется.
      if (!(await allowDownload(item.id))) return;
      await downloadAttachment(item);
    } catch {
      // Без тоста (D-13): строка в теле просмотрщика.
      failedId = item.id;
    } finally {
      downloading = false;
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<Modal
  {open}
  title={current?.originalName ?? 'Вложение'}
  size="pdf-preview"
  {onClose}
  initialFocus="[data-att-download] button"
>
  {#snippet titleExtra()}
    {#if counter}
      <span class="att-counter">{counter}</span>
    {/if}
  {/snippet}

  <div class="viewer">
    {#if showNav}
      <div class="nav nav-prev">
        <Button
          variant="ghost"
          iconOnly
          ariaLabel="Предыдущее вложение"
          disabled={prevItem === null}
          onclick={() => go(prevItem)}
        >
          ‹
        </Button>
      </div>
      <div class="nav nav-next">
        <Button
          variant="ghost"
          iconOnly
          ariaLabel="Следующее вложение"
          disabled={nextItem === null}
          onclick={() => go(nextItem)}
        >
          ›
        </Button>
      </div>
    {/if}

    {#if deletedLine}
      <p class="deleted-strip">{deletedLine}</p>
    {/if}

    {#if current && failedId === current.id}
      <p class="deleted-strip" role="alert">Не удалось скачать файл. Попробуйте ещё раз.</p>
    {/if}

    <div class="stage" bind:clientWidth={stageW} bind:clientHeight={stageH}>
      {#if removed}
        <p class="state-text">Вложение удалено.</p>
      {:else if status === 'missing'}
        <div class="state-block">
          <p class="state-title">Файл не найден</p>
          <p class="state-text">
            Файла «{current?.originalName ?? ''}» нет в каталоге вложений. Возможно, каталог
            перенесли без него или файл удалили вручную. Сообщите администратору — файл можно
            вернуть из резервной копии.
          </p>
        </div>
      {:else if status === 'error'}
        <div class="state-block">
          <p class="state-text">Не удалось открыть файл.</p>
          <Button variant="secondary" size="sm" onclick={() => retryTick++}>Повторить</Button>
        </div>
      {:else if status === 'codec'}
        <div class="state-block">
          <p class="state-text">{CODEC_TEXT}</p>
        </div>
      {/if}

      {#if spinnerVisible}
        <div class="state-block loading">
          <Spinner size="md" />
          <span class="state-text">Загружаем файл…</span>
        </div>
      {/if}

      {#if !removed && status === 'ready' && current}
        {#if isImage}
          <img
            class="photo"
            class:hidden={!imgLoaded || imgSize.width === 0}
            style:width="{imgSize.width}px"
            style:height="{imgSize.height}px"
            src={fileUrl}
            alt={current.originalName}
            onload={onImgLoad}
            onerror={() => (status = 'error')}
          />
        {:else if isPdf}
          <!-- PDF-IFRAME-NO-SANDBOX: принятый риск 41.3-SECURITY.md (набл. 7). sandbox не
               ставится: замер 2026-11-21 — Chrome и Edge (движок WebView2) не рендерят
               PDF в iframe ни с одним вариантом sandbox. Защита — тип строго
               application/pdf + nosniff на сервере. Гейт check-attachments-block G15. -->
          <iframe class="pdf" src={fileUrl} title={current.originalName}></iframe>
        {:else if media !== null}
          <!-- Своё «Скачать» и «Сохранить как» у проигрывателя закрыты: они сохраняют файл мимо
               стража allowDownload, то есть мимо журнала расследования (ревью 55.4, WR-05). -->
          {#key current.id}
            {#if media === 'video'}
              <!-- svelte-ignore a11y_media_has_caption -->
              <video
                class="video"
                src={fileUrl}
                controls
                controlslist="nodownload"
                autoplay
                playsinline
                preload="metadata"
                aria-label={current.originalName}
                onplay={(e) => pauseOthers(e.currentTarget)}
                oncontextmenu={(e) => e.preventDefault()}
                onloadedmetadata={onVideoMeta}
                onerror={onMediaError}
              ></video>
            {:else}
              <audio
                class="audio"
                src={fileUrl}
                controls
                controlslist="nodownload"
                preload="metadata"
                aria-label={current.originalName}
                onplay={(e) => pauseOthers(e.currentTarget)}
                oncontextmenu={(e) => e.preventDefault()}
                onerror={onMediaError}
              ></audio>
            {/if}
          {/key}
        {/if}
      {/if}
    </div>
  </div>

  {#snippet footer()}
    {#if showZoom}
      <div class="zoom-group" role="group" aria-label="Масштаб">
        {#each ZOOM_MODES as m (m)}
          <Button
            variant="ghost"
            iconOnly
            ariaLabel={ZOOM_LABELS[m]}
            title={ZOOM_LABELS[m]}
            ariaPressed={zoomMode === m}
            onclick={() => chooseZoom(m)}
          >
            <IconZoomMode mode={m} />
          </Button>
        {/each}
      </div>
    {/if}
    <span class="meta">{metaLine}</span>
    <Button variant="secondary" onclick={onClose}>Закрыть</Button>
    <span data-att-download>
      <Button variant="primary" disabled={!canDownload} loading={downloading} onclick={download}>
        Скачать
      </Button>
    </span>
  {/snippet}
</Modal>

<style lang="scss">
  .att-counter {
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
    white-space: nowrap;
  }

  .viewer {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }

  .nav {
    position: absolute;
    top: 50%;
    transform: translateY(-50%);
    z-index: 1;
    width: var(--touch-target-min);
    height: var(--touch-target-min);

    &.nav-prev {
      left: 0;
    }
    &.nav-next {
      right: 0;
    }
  }

  .deleted-strip {
    margin: 0 0 var(--tr-space-xs);
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
    text-align: center;
  }

  .stage {
    flex: 1;
    min-height: 0;
    display: flex;
    overflow: auto;
    scrollbar-gutter: stable;
    border-radius: var(--tr-radius-sm);
    text-align: center;
  }

  .state-block {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--tr-space-xs);
    padding: var(--tr-space-xl);
    max-width: 560px;
    margin: auto;
    background: var(--tr-surface-sunken);
    border-radius: var(--tr-radius-sm);

    &.loading {
      flex-direction: row;
    }
  }

  .state-title {
    margin: 0;
    font-size: var(--tr-font-size-body-strong);
    font-weight: var(--tr-font-weight-semibold);
    color: var(--tr-text-primary);
  }

  .stage > .state-text {
    margin: auto;
  }

  .state-text {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-secondary);
    white-space: normal;
  }

  .photo {
    display: block;
    flex: none;
    margin: auto;
    max-width: none;

    &.hidden {
      display: none;
    }
  }

  .pdf {
    flex: 1;
    min-width: 0;
    height: 100%;
    min-height: 0;
    border: none;
    background: var(--tr-surface);
  }

  .video {
    display: block;
    margin: auto;
    max-width: 100%;
    max-height: 100%;
    min-width: 0;
    background: var(--tr-surface-sunken);
  }

  .audio {
    width: min(560px, 100%);
    margin: auto;
  }

  .zoom-group {
    display: flex;
    gap: var(--tr-space-xs);
    align-items: center;

    :global([aria-pressed='true']) {
      background: var(--tr-surface-sunken);
      color: var(--tr-accent);
    }
  }

  .meta {
    margin-right: auto;
    align-self: center;
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
</style>
