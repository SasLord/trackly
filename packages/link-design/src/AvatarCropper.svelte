<script lang="ts" module>
  /** Что показывает окно: от выбора файла до сохранения. */
  export type CropperPhase = 'empty' | 'reading' | 'heic' | 'loading' | 'ready' | 'saving';
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import LkButton from './LkButton.svelte';
  import LkCallout from './LkCallout.svelte';
  import LkSpinner from './LkSpinner.svelte';
  import {
    clampFrame,
    hitZone,
    minDiameter,
    moveBy,
    moveTo,
    resizeAround,
    resizeCursor,
    resizeFromEdge,
    rotateCw,
    rotatedSize,
    sameFrame,
    type Frame,
    type PhotoSize,
    type Point,
    type Rotation,
  } from './cropGeometry';
  import type { DecodedImage } from './imageDecode';
  import { attachPhotoIntake } from './photoIntake';

  // Тело окна кадрирования аватарки (UI-SPEC §3), одно на Link и Trackly (DSN-06). Сети и кнопок
  // сохранения здесь нет. Компонент управляемый: кадр меняет владелец, отсюда идёт только onframe.
  // Начальный фокус для оболочки - [data-avatar-focus]: в «Пусто» кнопка выбора, при загрузке для
  // правки сам компонент, тогда в «Готово» фокус перейдёт на кружок [data-avatar-circle]. Без :has():
  // в querySelector старых браузеров локальной сети он бросает исключение.
  let {
    phase,
    photo,
    frame,
    error,
    notice = null,
    heicSupported,
    maxMb,
    chrome,
    onframe,
    onfile,
  }: {
    phase: CropperPhase;
    photo: DecodedImage | null;
    frame: Frame | null;
    /** Готовый текст отказа. */
    error: string | null;
    notice?: string | null;
    heicSupported: boolean;
    maxMb: number;
    /** Высота всего, что в окне кроме поля, px: 264 в Link, 332 в Trackly. */
    chrome: number;
    /** `live` - движение ещё идёт. */
    onframe: (f: Frame, live: boolean) => void;
    onfile: (file: File, extra: number) => void;
  } = $props();

  /** Отступ фото от края поля: ручкам и кольцу фокуса есть место. */
  const PAD = 8;
  const HANDLE_R = 6;
  const PREVIEWS = [40, 32];
  const WHEEL_STEP = 1.04;
  const SPINNER_DELAY = 200;
  const ANNOUNCE_DELAY = 500;

  const isMac = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform);
  const uid = Math.random().toString(36).slice(2);
  const hintId = `avatar-crop-hint-${uid}`;
  const sizeId = `avatar-crop-size-${uid}`;

  let rootEl = $state<HTMLElement | null>(null);
  let fieldEl = $state<HTMLElement | null>(null);
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let circleEl = $state<HTMLElement | null>(null);
  let fileInput = $state<HTMLInputElement | null>(null);
  const previewEls = $state<(HTMLCanvasElement | null)[]>([]);

  let fieldW = $state(0);
  let fieldH = $state(0);
  let dpr = $state(1);
  let over = $state(false);
  let slow = $state(false);
  let cursor = $state('default');
  let announce = $state('');

  const accept = $derived(`image/jpeg,image/png,image/webp${heicSupported ? ',.heic,.heif' : ''}`);
  const formats = $derived(
    `${heicSupported ? 'JPEG, PNG, WebP или HEIC' : 'JPEG, PNG или WebP'}, до ${maxMb} МБ`,
  );

  // --- Масштаб: фото вписано в поле целиком. Кадр от размера окна не зависит. ---

  const rotation = $derived<Rotation>(frame?.rotation ?? 0);
  const size = $derived<PhotoSize>(
    rotatedSize({ w: photo?.width ?? 1, h: photo?.height ?? 1 }, rotation),
  );
  const fit = (p: PhotoSize): number =>
    Math.max(Math.min((fieldW - 2 * PAD) / p.w, (fieldH - 2 * PAD) / p.h), 0);
  const scale = $derived(fit(size));
  const viewW = $derived(size.w * scale);
  const viewH = $derived(size.h * scale);
  const left = $derived((fieldW - viewW) / 2);
  const top = $derived((fieldH - viewH) / 2);

  const staged = $derived(
    (phase === 'ready' || phase === 'saving') && photo !== null && frame !== null,
  );
  const editable = $derived(staged && phase === 'ready' && scale > 0);

  /** Кружок в экранных px от угла показанного фото. */
  const circle = $derived({
    x: (frame?.cx ?? 0.5) * viewW,
    y: (frame?.cy ?? 0.5) * viewH,
    d: (frame?.size ?? 0) * Math.min(viewW, viewH),
  });

  // --- Рисование ---

  /** Повёрнутое фото в размере показа: перерисовывается не на каждый шаг кружка. */
  const base = $derived.by(() => {
    if (!photo || viewW <= 0) return null;
    const c = document.createElement('canvas');
    c.width = Math.max(1, Math.round(viewW * dpr));
    c.height = Math.max(1, Math.round(viewH * dpr));
    const ctx = c.getContext('2d');
    if (!ctx) return null;
    const sideways = rotation === 90 || rotation === 270;
    const w = sideways ? c.height : c.width;
    const h = sideways ? c.width : c.height;
    ctx.imageSmoothingQuality = 'high';
    ctx.translate(c.width / 2, c.height / 2);
    ctx.rotate((rotation * Math.PI) / 180);
    ctx.drawImage(photo.canvas, -w / 2, -h / 2, w, h);
    return c;
  });

  function sized(
    el: HTMLCanvasElement,
    w: number,
    h: number,
  ): globalThis.CanvasRenderingContext2D | null {
    const [pw, ph] = [Math.round(w * dpr), Math.round(h * dpr)];
    if (el.width !== pw) el.width = pw;
    if (el.height !== ph) el.height = ph;
    const ctx = el.getContext('2d');
    ctx?.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx?.clearRect(0, 0, w, h);
    return ctx;
  }

  $effect(() => {
    if (!canvasEl || !base || fieldW <= 0) return;
    const ctx = sized(canvasEl, fieldW, fieldH);
    if (!ctx) return;
    const css = window.getComputedStyle(canvasEl);
    const color = (name: string) => css.getPropertyValue(name).trim();
    const ring = color('--lk-crop-ring');
    const outer = color('--lk-crop-ring-outer');
    const { x, y, d } = circle;
    const r = d / 2;
    const disc = (cx: number, cy: number, radius: number) => {
      ctx.beginPath();
      ctx.arc(cx, cy, radius, 0, 2 * Math.PI);
    };

    ctx.translate(left, top);
    ctx.drawImage(base, 0, 0, viewW, viewH);

    ctx.beginPath();
    ctx.rect(0, 0, viewW, viewH);
    ctx.arc(x, y, r, 0, 2 * Math.PI);
    ctx.fillStyle = color('--lk-crop-dim');
    ctx.fill('evenodd');

    disc(x, y, r + 0.5);
    ctx.lineWidth = 1;
    ctx.strokeStyle = outer;
    ctx.stroke();
    disc(x, y, r - 1);
    ctx.lineWidth = 2;
    ctx.strokeStyle = ring;
    ctx.stroke();

    if (phase !== 'ready') return;
    const k = r * Math.SQRT1_2;
    for (const [sx, sy] of [
      [1, 1],
      [-1, 1],
      [-1, -1],
      [1, -1],
    ]) {
      disc(x + sx * k, y + sy * k, HANDLE_R + 1);
      ctx.fillStyle = outer;
      ctx.fill();
      disc(x + sx * k, y + sy * k, HANDLE_R);
      ctx.fillStyle = ring;
      ctx.fill();
    }
  });

  $effect(() => {
    if (!base) return;
    const k = base.width / viewW;
    const { x, y, d } = circle;
    PREVIEWS.forEach((px, i) => {
      const el = previewEls[i];
      const ctx = el ? sized(el, px, px) : null;
      if (!ctx || d <= 0) return;
      ctx.imageSmoothingQuality = 'high';
      ctx.drawImage(base, (x - d / 2) * k, (y - d / 2) * k, d * k, d * k, 0, 0, px, px);
    });
  });

  $effect(() => {
    const el = fieldEl;
    if (!el) return;
    const measure = () => {
      fieldW = el.clientWidth;
      fieldH = el.clientHeight;
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  });

  // --- Объявления для читалки ---

  let announceTimer: ReturnType<typeof setTimeout> | undefined;

  function say(text: string) {
    clearTimeout(announceTimer);
    // Повтор того же текста читалка пропускает, поэтому он чуть отличается.
    announce = text === announce ? `${text}\u00a0` : text;
  }

  function saySettled() {
    clearTimeout(announceTimer);
    announceTimer = setTimeout(() => {
      if (!frame) return;
      const pct = (v: number) => `${Math.round(v * 100)} %`;
      say(`Центр: ${pct(frame.cx)} слева, ${pct(frame.cy)} сверху. Размер: ${pct(frame.size)}.`);
    }, ANNOUNCE_DELAY);
  }

  let announcedPhoto: DecodedImage | null = null;
  $effect(() => {
    if (phase !== 'ready' || !photo || photo === announcedPhoto) return;
    announcedPhoto = photo;
    untrack(() => say('Фото загружено'));
  });
  $effect(() => () => clearTimeout(announceTimer));

  $effect(() => {
    if (phase !== 'reading') return;
    const timer = setTimeout(() => (slow = true), SPINNER_DELAY);
    return () => {
      clearTimeout(timer);
      slow = false;
    };
  });

  // Кнопка выбора исчезает вместе со своим состоянием. Без этого фокус уходил бы на body, и
  // окно переставало получать Esc и Tab.
  let focusedPhase: CropperPhase | null = null;
  $effect(() => {
    const opened = focusedPhase === null;
    if (phase === focusedPhase) return;
    focusedPhase = phase;
    // При открытии фокус ставит само окно.
    if (opened) return;
    const active = document.activeElement;
    if (active && active !== document.body && active !== rootEl) return;
    const next = rootEl?.querySelector<HTMLElement>('[data-avatar-circle], [data-avatar-pick]');
    (next ?? rootEl)?.focus({ preventScroll: true });
  });

  // --- Изменение кадра ---

  function emit(next: Frame, live: boolean) {
    if (!frame || (live && sameFrame(next, frame))) return;
    onframe(next, live);
    saySettled();
  }

  function resizeBy(points: number) {
    if (!frame) return;
    emit(resizeAround(frame, size, frame.size * Math.min(size.w, size.h) + points, scale), false);
  }

  function rotate() {
    if (!frame || !photo || !editable) return;
    drag = null;
    const next = rotateCw(frame);
    const turned = rotatedSize({ w: photo.width, h: photo.height }, next.rotation);
    onframe(clampFrame(next, turned, fit(turned)), false);
    say('Фото повёрнуто');
  }

  interface Drag {
    id: number;
    photo: DecodedImage;
    /** Указатель и кадр в начале: сдвиг считается от них, а не от прошлого шага. */
    from: Point;
    start: Frame;
    last: Frame;
    /** Растягивание: неподвижная точка и промах указателя мимо линии кружка. */
    edge: { anchor: Point; slack: Point } | null;
  }
  let drag: Drag | null = null;

  /** Точка указателя от угла показанного фото. */
  function pointOf(e: PointerEvent): Point {
    const box = fieldEl!.getBoundingClientRect();
    return {
      x: e.clientX - box.left - fieldEl!.clientLeft - left,
      y: e.clientY - box.top - fieldEl!.clientTop - top,
    };
  }

  function onPointerDown(e: PointerEvent) {
    // Второй палец во время движения игнорируется.
    if (!editable || !frame || !photo || drag || e.button !== 0) return;
    const p = pointOf(e);
    const zone = hitZone(p.x, p.y, circle, e.pointerType === 'touch');
    // Вокруг фото пусто: щелчок там ничего не значит.
    if (zone === 'outside' && (p.x < 0 || p.y < 0 || p.x > viewW || p.y > viewH)) return;
    fieldEl!.setPointerCapture(e.pointerId);
    circleEl?.focus({ preventScroll: true });

    let start = frame;
    let edge: Drag['edge'] = null;
    if (zone === 'resize') {
      const dist = Math.hypot(p.x - circle.x, p.y - circle.y);
      const u = { x: (p.x - circle.x) / dist, y: (p.y - circle.y) / dist };
      const r = circle.d / 2;
      edge = {
        anchor: { x: circle.x - u.x * r, y: circle.y - u.y * r },
        slack: { x: u.x * (dist - r), y: u.y * (dist - r) },
      };
      cursor = resizeCursor(p.x, p.y, circle);
    } else {
      if (zone === 'outside') start = moveTo(frame, size, p.x, p.y, scale);
      cursor = 'grabbing';
    }
    drag = { id: e.pointerId, photo, from: p, start, last: start, edge };
    emit(start, true);
  }

  function onPointerMove(e: PointerEvent) {
    const p = pointOf(e);
    if (!drag) {
      const zone = editable ? hitZone(p.x, p.y, circle, e.pointerType === 'touch') : 'outside';
      if (zone === 'resize') cursor = resizeCursor(p.x, p.y, circle);
      else cursor = zone === 'move' ? 'grab' : 'default';
      return;
    }
    if (e.pointerId !== drag.id) return;
    // Фото сменилось или началось сохранение, пока кнопку держали.
    if (!editable || drag.photo !== photo) {
      drag = null;
      return;
    }
    const { start, from, edge } = drag;
    drag.last = edge
      ? resizeFromEdge(
          start,
          size,
          edge.anchor,
          { x: p.x - edge.slack.x, y: p.y - edge.slack.y },
          scale,
        )
      : moveBy(start, size, p.x - from.x, p.y - from.y, scale);
    emit(drag.last, true);
  }

  function onPointerEnd(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    const { last, photo: held } = drag;
    drag = null;
    cursor = 'default';
    if (editable && held === photo) emit(last, false);
  }

  function onKeyDown(e: KeyboardEvent) {
    if (!editable || !frame || drag || e.ctrlKey || e.metaKey || e.altKey) return;
    const step = e.shiftKey ? 16 : 4;
    const shift = (dx: number, dy: number) => emit(moveBy(frame!, size, dx, dy, scale), false);
    switch (e.key) {
      case 'ArrowLeft':
        shift(-step, 0);
        break;
      case 'ArrowRight':
        shift(step, 0);
        break;
      case 'ArrowUp':
        shift(0, -step);
        break;
      case 'ArrowDown':
        shift(0, step);
        break;
      case '+':
      case '=':
      case 'PageUp':
        resizeBy(8 / scale);
        break;
      case '-':
      case 'PageDown':
        resizeBy(-8 / scale);
        break;
      default:
        return;
    }
    e.preventDefault();
  }

  function zoomBy(factor: number) {
    if (!editable || !frame || drag) return;
    resizeBy(frame.size * Math.min(size.w, size.h) * (factor - 1));
  }

  // Слушатели колеса неактивно-пассивными Svelte не ставит, а прокрутку нужно отменять.
  $effect(() => {
    const el = fieldEl;
    if (!el || !staged) return;
    const onWheel = (e: globalThis.WheelEvent) => {
      e.preventDefault();
      // Щелчок колеса - около 100 px или 3 строк; щипок тачпада приходит с ctrlKey мелкими
      // долями. За одно событие не больше шага.
      const unit = e.deltaMode === 1 ? 3 : e.ctrlKey ? 10 : 100;
      const steps = Math.min(Math.max(-e.deltaY / unit, -1), 1);
      if (steps !== 0) zoomBy(WHEEL_STEP ** steps);
    };
    // WebKit на macOS сообщает о щипке своими событиями: scale от начала жеста.
    let gesture = 1;
    const onGesture = (e: Event) => {
      e.preventDefault();
      const now = (e as Event & { scale?: number }).scale ?? 1;
      if (e.type === 'gesturechange' && now > 0) zoomBy(now / gesture);
      gesture = e.type === 'gesturestart' || now <= 0 ? 1 : now;
    };
    const active = { passive: false };
    el.addEventListener('wheel', onWheel, active);
    el.addEventListener('gesturestart', onGesture, active);
    el.addEventListener('gesturechange', onGesture, active);
    return () => {
      el.removeEventListener('wheel', onWheel);
      el.removeEventListener('gesturestart', onGesture);
      el.removeEventListener('gesturechange', onGesture);
    };
  });

  // --- Ползунок: 0..100 между наименьшим и наибольшим диаметром ---

  const smallest = $derived(minDiameter(size, scale));
  const range = $derived(Math.min(size.w, size.h) - smallest);
  const slider = $derived.by(() => {
    if (!frame || range <= 0) return 100;
    const d = frame.size * Math.min(size.w, size.h);
    return Math.round(Math.min(Math.max((d - smallest) / range, 0), 1) * 100);
  });

  function onSlide(e: Event, live: boolean) {
    if (!frame || !editable) return;
    const t = Number((e.currentTarget as HTMLInputElement).value) / 100;
    emit(resizeAround(frame, size, smallest + range * t, scale), live);
  }

  // --- Приём файла ---

  function onPicked(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    // Сброс: повторный выбор того же файла тоже должен сработать.
    input.value = '';
    if (file && phase !== 'saving') onfile(file, 0);
  }

  $effect(() =>
    attachPhotoIntake({
      target: window,
      // У Modal из kit role="dialog" стоит на подложке, само окно помечено отдельно.
      dialog: () => rootEl?.closest<HTMLElement>('[data-modal-window], [role="dialog"]') ?? rootEl,
      enabled: () => phase !== 'saving',
      onfile: (file, extra) => onfile(file, extra),
      ondrag: (now) => (over = now),
    }),
  );
</script>

<svelte:window bind:devicePixelRatio={dpr} />

{#snippet busy(title: string, more?: string)}
  <LkSpinner size={24} label={more ? `${title} ${more}` : title} />
  <span class="line" aria-hidden="true">{title}</span>
  {#if more}<span class="line small" aria-hidden="true">{more}</span>{/if}
{/snippet}

<div
  class="cropper"
  style:--crop-chrome="{chrome}px"
  tabindex="-1"
  data-avatar-focus={phase === 'empty' ? undefined : ''}
  bind:this={rootEl}
>
  <input
    bind:this={fileInput}
    class="file"
    type="file"
    {accept}
    tabindex="-1"
    aria-hidden="true"
    onchange={onPicked}
  />

  <div class="stage">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="field"
      class:empty={phase === 'empty'}
      class:staged
      style:cursor={staged ? cursor : undefined}
      bind:this={fieldEl}
      onmousedown={(e) => {
        // Иначе щелчок мимо кружка увёл бы с него фокус.
        if (staged) e.preventDefault();
      }}
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={onPointerEnd}
      onpointercancel={onPointerEnd}
    >
      {#if staged}
        <canvas class="photo" aria-hidden="true" bind:this={canvasEl}></canvas>
        <!-- Сборка Vite предупреждает о tabindex, а компилятор внутри eslint нет. -->
        <!-- eslint-disable-next-line svelte/no-unused-svelte-ignore -->
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex -->
        <div
          class="circle"
          style:left="{left + circle.x - circle.d / 2}px"
          style:top="{top + circle.y - circle.d / 2}px"
          style:width="{circle.d}px"
          style:height="{circle.d}px"
          role="application"
          tabindex="0"
          aria-roledescription="область фото"
          aria-label="Выбранная область"
          aria-describedby={hintId}
          aria-disabled={editable ? undefined : 'true'}
          data-avatar-circle
          bind:this={circleEl}
          onkeydown={onKeyDown}
        ></div>
      {:else if phase === 'empty'}
        <Icon name="photo" size={32} />
        <span class="heading">Перетащите фото сюда</span>
        <span class="line">или вставьте из буфера: {isMac ? '⌘V' : 'Ctrl+V'}</span>
        <LkButton
          variant="primary"
          data-avatar-pick
          data-avatar-focus
          onclick={() => fileInput?.click()}
        >
          Выбрать файл
        </LkButton>
        <span class="line small">{formats}</span>
      {:else if phase === 'reading'}
        {#if slow}{@render busy('Читаем фото…')}{/if}
      {:else if phase === 'heic'}
        {@render busy('Преобразуем HEIC…', 'Это может занять несколько секунд')}
      {:else if phase === 'loading'}
        {@render busy('Загружаем фото…')}
      {/if}

      {#if over}
        <div class="drop"><span class="heading">Отпустите, чтобы выбрать фото</span></div>
      {/if}
    </div>

    {#if staged}
      <div class="preview" aria-hidden="true">
        <span class="line small">Как увидят другие</span>
        <div class="faces">
          {#each PREVIEWS as px, i (px)}
            <span class="face" style:width="{px}px" style:height="{px}px">
              <canvas bind:this={previewEls[i]}></canvas>
            </span>
          {/each}
        </div>
      </div>
    {/if}
  </div>

  <div class="panel">
    {#if staged}
      <LkButton disabled={!editable} onclick={rotate}>
        <Icon name="rotate" size={16} />
        Повернуть
      </LkButton>
      <div class="size">
        <label for={sizeId}>Размер</label>
        <input
          id={sizeId}
          type="range"
          min="0"
          max="100"
          step="1"
          value={slider}
          disabled={!editable || range <= 0}
          aria-valuetext="{Math.round((frame?.size ?? 0) * 100)} %"
          oninput={(e) => onSlide(e, true)}
          onchange={(e) => onSlide(e, false)}
        />
      </div>
      <LkButton disabled={!editable} onclick={() => fileInput?.click()}>Другой файл</LkButton>
    {/if}
  </div>

  <div class="note" id={hintId}>
    {#if error}
      <LkCallout tone="danger">{error}</LkCallout>
    {:else if notice}
      <span role="status">{notice}</span>
    {:else if staged}
      Двигайте кружок по фото, размер меняйте за край. С клавиатуры: стрелки, + и −.
    {/if}
  </div>

  <div class="sr-only" aria-live="polite">{announce}</div>
</div>

<style>
  .cropper {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-3);
    container-type: inline-size;
    font-size: var(--lk-fs-body);
    line-height: 1.5;
    color: var(--lk-text);
  }

  .cropper,
  .cropper * {
    box-sizing: border-box;
  }

  /* Сюда фокус ставит только код, пока в окне нет своих кнопок. */
  .cropper:focus-visible {
    outline: none;
    box-shadow: none;
  }

  .file {
    display: none;
  }

  .stage {
    display: flex;
    gap: var(--lk-space-4);
  }

  .field {
    position: relative;
    flex: 1;
    min-width: 0;
    height: clamp(200px, calc(100vh - var(--crop-chrome)), 360px);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--lk-space-1);
    border: 1px dashed transparent;
    border-radius: var(--lk-radius-md);
    background: var(--lk-sunken);
    text-align: center;
  }

  .field.empty {
    border-color: var(--lk-border-strong);
    gap: var(--lk-space-2);
    color: var(--lk-text-2);
  }

  .field.staged {
    touch-action: none;
    user-select: none;
    -webkit-user-select: none;
  }

  .photo {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }

  .circle {
    position: absolute;
    border-radius: 50%;
    cursor: inherit;
  }

  .circle:focus-visible {
    outline: none;
    box-shadow: none;
  }

  /* Контур кружка выступает на 1px, просвет 2px, само кольцо 2px. */
  .circle:focus-visible::after {
    content: '';
    position: absolute;
    inset: -5px;
    border: 2px solid var(--lk-focus);
    border-radius: 50%;
    pointer-events: none;
  }

  .drop {
    position: absolute;
    inset: -1px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--lk-space-4);
    border: 2px dashed var(--lk-accent);
    border-radius: inherit;
    background: var(--lk-accent-soft);
    pointer-events: none;
  }

  .heading {
    font-size: var(--lk-fs-heading);
    font-weight: 600;
    line-height: 1.4;
    color: var(--lk-text);
  }

  .line {
    color: var(--lk-text-2);
  }

  .small {
    font-size: var(--lk-fs-caption);
    line-height: 16px;
  }

  .preview {
    flex: none;
    width: 120px;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-2);
  }

  .faces {
    display: flex;
    align-items: center;
    gap: var(--lk-space-3);
  }

  .face {
    position: relative;
    flex: none;
    overflow: hidden;
    border-radius: 50%;
  }

  .face canvas {
    display: block;
    width: 100%;
    height: 100%;
  }

  .face::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1px var(--lk-avatar-ring);
  }

  /* Место занято и без кнопок: окно не прыгает при выборе файла. */
  .panel {
    min-height: 32px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--lk-space-2);
  }

  .size {
    flex: 1 1 160px;
    max-width: 260px;
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
  }

  .size input {
    flex: 1;
    min-width: 0;
    max-width: 200px;
    margin: 0;
    accent-color: var(--lk-accent);
  }

  .note {
    min-height: 32px;
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-text-2);
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  @container (max-width: 439.98px) {
    .stage {
      flex-direction: column;
      gap: var(--lk-space-3);
    }

    .field {
      flex: none;
      width: 100%;
    }

    .preview {
      width: auto;
      flex-direction: row;
      align-items: center;
      gap: var(--lk-space-3);
    }

    .size {
      order: 1;
      flex: 1 0 100%;
      max-width: none;
    }

    .size input {
      max-width: none;
    }
  }
</style>
