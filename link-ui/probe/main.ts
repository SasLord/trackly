// Проба показа фото (W1-W6) и окна кадрирования (W7-W13) в настоящем webview Link (фаза 55.3).
// Страницу открывает crates/link-app/examples/avatar_webview_probe.rs под CSP из tauri.conf.json.
import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import '@trackly/link-design/global.scss';
import type { Frame } from '@trackly/link-design/cropGeometry';
import { decodeUpright, sniffImage } from '@trackly/link-design/imageDecode';
import { flushSync, mount, tick } from 'svelte';
import CropperProbe from './CropperProbe.svelte';

interface Sample {
  id: number;
  label: string;
  mime: string;
  orientation: number;
}
interface Setup {
  mutate: boolean;
  /** JPEG 240x160 с EXIF 1-8. */
  jpeg: Sample[];
  /** PNG, левый верхний угол прозрачный, ориентации нет. */
  transparent: Sample;
  /** WebP 240x160 с EXIF 1-8 (нечётные MM, чётные II). */
  webp: Sample[];
  /** WebP с необычным EXIF; orientation — то, что прочитал серверный крейт image. */
  webpOdd: Sample[];
  /** PNG с ориентацией 6. */
  png: Sample;
}
interface Check {
  id: string;
  ok: boolean;
  detail: string;
}

type Color = 'red' | 'green' | 'blue' | 'yellow' | 'white';
const RGB: Record<Color, readonly [number, number, number]> = {
  red: [220, 30, 30],
  green: [30, 170, 30],
  blue: [30, 30, 220],
  yellow: [230, 220, 30],
  white: [255, 255, 255],
};
const TOLERANCE = 40;
const STORED_W = 240;
const STORED_H = 160;

// Углы вертикального фото: левый верхний, правый верхний, левый нижний, правый нижний.
// В файле всегда red, green, blue, yellow. Таблица выписана по определению EXIF Orientation.
type Corners = readonly [Color, Color, Color, Color];
const UPRIGHT: Record<number, Corners> = {
  1: ['red', 'green', 'blue', 'yellow'],
  2: ['green', 'red', 'yellow', 'blue'],
  3: ['yellow', 'blue', 'green', 'red'],
  4: ['blue', 'yellow', 'red', 'green'],
  5: ['red', 'blue', 'green', 'yellow'],
  6: ['blue', 'red', 'yellow', 'green'],
  7: ['yellow', 'green', 'blue', 'red'],
  8: ['green', 'yellow', 'red', 'blue'],
};

const srcOf = (id: number) => `${convertFileSrc(String(id), 'trackly-att')}/file`;
const message = (e: unknown) => (e instanceof Error ? `${e.name}: ${e.message}` : String(e));

/** Пусто, если совпало; иначе описание расхождения. */
async function mismatch(
  blob: Blob,
  corners: Corners,
  size: readonly [number, number],
): Promise<string> {
  const img = await decodeUpright(blob);
  const got = [img.width, img.height, img.viewW, img.viewH].join(',');
  const want = [...size, ...size].join(',');
  if (got !== want) return `размеры ${got}, ожидались ${want}`;
  const ctx = img.canvas.getContext('2d');
  if (!ctx) return 'нет контекста 2d';
  const inset = 12;
  const right = img.width - inset;
  const bottom = img.height - inset;
  const points = [
    [inset, inset],
    [right, inset],
    [inset, bottom],
    [right, bottom],
  ] as const;
  for (const [i, [x, y]] of points.entries()) {
    const px = ctx.getImageData(x, y, 1, 1).data;
    const color = corners[i] as Color;
    if (px[3] !== 255 || RGB[color].some((v, c) => Math.abs(v - (px[c] ?? 0)) > TOLERANCE)) {
      return `угол ${i}: rgba(${Array.from(px).join(',')}), ожидался ${color}`;
    }
  }
  return '';
}

const uprightSize = (o: number): [number, number] =>
  o >= 5 ? [STORED_H, STORED_W] : [STORED_W, STORED_H];

/** Файл из байтов, как его отдаёт выбор файла: байты приходят командой, а не схемой. */
async function asFile(s: Sample): Promise<File> {
  const bytes = new Uint8Array(await invoke<ArrayBuffer>('probe_bytes', { id: s.id }));
  const kind = sniffImage(bytes);
  if (`image/${kind}` !== s.mime) throw new Error(`sniffImage: ${kind} вместо ${s.mime}`);
  return new File([bytes], s.label, { type: s.mime });
}

async function asFetched(s: Sample): Promise<Blob> {
  const r = await fetch(srcOf(s.id));
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.blob();
}

async function orientations(
  samples: Sample[],
  load: (s: Sample) => Promise<Blob>,
  mutate: boolean,
): Promise<string> {
  const bad: string[] = [];
  for (const s of samples) {
    let corners = UPRIGHT[s.orientation] as Corners;
    // Мутация: чужой ожидаемый угол обязан покраснить пробу.
    if (mutate && s.orientation === 6) corners = ['white', corners[1], corners[2], corners[3]];
    const why = await mismatch(await load(s), corners, uprightSize(s.orientation)).catch(message);
    if (why) bad.push(`EXIF ${s.orientation}: ${why}`);
  }
  if (samples.length !== 8) bad.push(`образцов ${samples.length}, а не 8`);
  return bad.join('; ');
}

function loadImg(src: string): Promise<{ loaded: boolean; w: number; h: number }> {
  return new Promise((resolve) => {
    const img = document.createElement('img');
    img.onload = () => resolve({ loaded: true, w: img.naturalWidth, h: img.naturalHeight });
    img.onerror = () => resolve({ loaded: false, w: 0, h: 0 });
    img.src = src;
    document.body.append(img);
  });
}

const checks: Check[] = [];

async function check(id: string, okText: string, run: () => Promise<string>): Promise<void> {
  const why = await run().catch(message);
  checks.push({ id, ok: why === '', detail: why || okText });
}

// --- Окно кадрирования ---

type Rgb = readonly [number, number, number];

const errors: string[] = [];
window.addEventListener('error', (e) => errors.push(e.message));
window.addEventListener('unhandledrejection', (e) => errors.push(message(e.reason)));

/** Доля исходного цвета под затемнением rgba(0, 0, 0, 0.55). */
const DIMMED = 0.45;
const PAD = 8;

const settle = async () => {
  await tick();
  // Размер поля приходит из ResizeObserver, он срабатывает между кадрами. Таймер, а не
  // requestAnimationFrame: в перекрытом окне кадры могут не идти.
  await new Promise((done) => setTimeout(done, 60));
};

function find<T extends HTMLElement>(selector: string): T {
  const el = document.querySelector<T>(selector);
  if (!el) throw new Error(`нет ${selector}`);
  return el;
}

const buttonByText = (text: string): HTMLButtonElement => {
  const all = Array.from(document.querySelectorAll('button'));
  const el = all.find((b) => b.textContent?.trim() === text);
  if (!el) throw new Error(`нет кнопки «${text}»`);
  return el;
};

/** Цвет canvas в точке, заданной в CSS px от его угла. */
function pixel(el: HTMLCanvasElement, x: number, y: number): Rgb {
  const k = el.width / el.clientWidth;
  const ctx = el.getContext('2d');
  if (!ctx) throw new Error('нет контекста 2d');
  const [r, g, b] = ctx.getImageData(Math.round(x * k), Math.round(y * k), 1, 1).data;
  return [r ?? 0, g ?? 0, b ?? 0];
}

const isColor = (got: Rgb, want: Rgb) => got.every((v, i) => Math.abs(v - want[i]!) <= TOLERANCE);

/** Цвета четырёх четвертей круга 40 px. */
function previewCorners(): string {
  const el = find<HTMLCanvasElement>('.preview canvas');
  const at = [
    [12, 12],
    [28, 12],
    [12, 28],
    [28, 28],
  ] as const;
  return at.map(([x, y]) => nameOf(pixel(el, x, y))).join(' ');
}

const nameOf = (px: Rgb): string =>
  Object.entries(RGB).find(([, want]) => isColor(px, want))?.[0] ?? `rgb(${px.join(',')})`;

/** Где на экране показано фото: считается здесь, а не функциями компонента. */
function shownPhoto(w: number, h: number) {
  const canvas = find<HTMLCanvasElement>('canvas.photo');
  const box = canvas.getBoundingClientRect();
  const scale = Math.min((box.width - 2 * PAD) / w, (box.height - 2 * PAD) / h);
  const x = (box.width - w * scale) / 2;
  const y = (box.height - h * scale) / 2;
  return { canvas, scale, x, y, screenX: box.left + x, screenY: box.top + y };
}

const same = (a: number, b: number, eps = 0.002) => Math.abs(a - b) <= eps;
const text = (f: Frame | null) => JSON.stringify(f);

async function cropper(first: Sample): Promise<void> {
  // Синтетический указатель захватить нельзя (браузер его не знает), запоминаем сам вызов.
  const captured: number[] = [];
  globalThis.Element.prototype.setPointerCapture = (id: number) => void captured.push(id);

  const host = document.createElement('div');
  document.body.replaceChildren(host);
  const probe = mount(CropperProbe, { target: host });
  await settle();
  const photo = await decodeUpright(await asFile(first));
  const centered = (size: number): Frame => ({ cx: 0.5, cy: 0.5, size, rotation: 0 });
  const ready = async (f: Frame) => {
    probe.show('ready', photo, f);
    await settle();
  };

  await check('W8', 'вне кружка фото затемнено, внутри цвет исходный', async () => {
    await ready(centered(0.8));
    const s = shownPhoto(STORED_W, STORED_H);
    const colors = UPRIGHT[1] as Corners;
    const bad: string[] = [];
    for (const [i, [kx, ky]] of (
      [
        [-1, -1],
        [1, -1],
        [-1, 1],
        [1, 1],
      ] as const
    ).entries()) {
      const src = RGB[colors[i] as Color];
      const at = (dx: number, dy: number) =>
        pixel(
          s.canvas,
          s.x + (STORED_W / 2 + kx * dx) * s.scale,
          s.y + (STORED_H / 2 + ky * dy) * s.scale,
        );
      const inside = at(25, 25);
      const outside = at(108, 68);
      const dim = src.map((v) => v * DIMMED) as unknown as Rgb;
      if (!isColor(inside, src)) bad.push(`внутри ${colors[i]}: ${inside}`);
      if (!isColor(outside, dim)) bad.push(`снаружи ${colors[i]}: ${outside}, нужно ${dim}`);
    }
    return bad.join('; ');
  });

  await check('W9', 'указатель сдвигает и растягивает кружок, предпросмотр следует', async () => {
    const bad: string[] = [];
    const field = find('.field');
    const pointer = (type: string, x: number, y: number, pointerId = 7) => {
      const s = shownPhoto(STORED_W, STORED_H);
      field.dispatchEvent(
        new PointerEvent(type, {
          bubbles: true,
          cancelable: true,
          pointerId,
          pointerType: 'mouse',
          button: type === 'pointermove' ? -1 : 0,
          clientX: s.screenX + x * s.scale,
          clientY: s.screenY + y * s.scale,
        }),
      );
      flushSync();
    };
    const expect = (what: string, ok: boolean) => {
      if (!ok) bad.push(`${what}: ${text(probe.current())}, предпросмотр ${previewCorners()}`);
    };

    await ready(centered(0.6));
    pointer('pointerdown', 120, 80);
    if (captured.join() !== '7') bad.push(`setPointerCapture: [${captured}]`);
    pointer('pointermove', -900, -900);
    expect('левый верхний угол', previewCorners() === 'red red red red');
    pointer('pointermove', 900, 900, 8);
    expect('чужой указатель', previewCorners() === 'red red red red');
    pointer('pointermove', 900, 900);
    expect('правый нижний угол', previewCorners() === 'yellow yellow yellow yellow');
    pointer('pointermove', 120, 80);
    const back = probe.current();
    expect('возврат после упора', same(back?.cx ?? 0, 0.5) && same(back?.cy ?? 0, 0.5));
    pointer('pointerup', 120, 80);
    if (probe.frames.at(-1)?.live !== false) bad.push('нет последнего кадра с live = false');
    pointer('pointermove', -900, -900);
    expect('движение после отпускания', probe.current() === back);

    // Правый край (центр 120, радиус 48) наружу: левый край стоит на месте.
    await ready(centered(0.6));
    pointer('pointerdown', 168, 80);
    pointer('pointermove', 188, 80);
    pointer('pointercancel', 188, 80);
    const wide = probe.current();
    const d = (wide?.size ?? 0) * STORED_H;
    expect('растягивание', same(d, 116, 0.5) && same((wide?.cx ?? 0) * STORED_W - d / 2, 72, 0.5));

    await ready(centered(0.6));
    pointer('pointerdown', 60, 60);
    pointer('pointerup', 60, 60);
    const put = probe.current();
    expect('щелчок по затемнению', same(put?.cx ?? 0, 0.25) && same(put?.cy ?? 0, 0.375));
    return bad.join('; ');
  });

  await check('W10', '«Повернуть» поворачивает фото по часовой вместе с кружком', async () => {
    const bad: string[] = [];
    await ready(centered(0.8));
    const before = previewCorners();
    if (before !== UPRIGHT[1]!.join(' ')) bad.push(`до поворота: ${before}`);
    buttonByText('Повернуть').click();
    await settle();
    // По часовой: левый нижний угол становится левым верхним, как у EXIF 6.
    const after = previewCorners();
    if (after !== UPRIGHT[6]!.join(' ')) bad.push(`после поворота: ${after}`);
    if (probe.current()?.rotation !== 90) bad.push(`кадр ${text(probe.current())}`);

    await ready({ cx: 0.2, cy: 0.3, size: 0.6, rotation: 0 });
    buttonByText('Повернуть').click();
    await settle();
    const kept = previewCorners();
    if (kept !== 'red red red red') bad.push(`в кружке другое место: ${kept}`);
    return bad.join('; ');
  });

  await check(
    'W11',
    'вставка и перетаскивание файла вызывают onfile и дальше не идут',
    async () => {
      const bad: string[] = [];
      const leaked: string[] = [];
      const leak = (e: Event) => leaked.push(e.type);
      window.addEventListener('paste', leak);
      window.addEventListener('drop', leak);
      const file = await asFile(first);
      const data = new globalThis.DataTransfer();
      data.items.add(file);
      const words = new globalThis.DataTransfer();
      words.setData('text/plain', 'текст');
      const init = { bubbles: true, cancelable: true };
      const target = find('.field');

      target.dispatchEvent(
        new globalThis.ClipboardEvent('paste', { ...init, clipboardData: words }),
      );
      if (leaked.join() !== 'paste' || probe.files.length) bad.push('текст в буфере перехвачен');
      leaked.length = 0;
      target.dispatchEvent(
        new globalThis.ClipboardEvent('paste', { ...init, clipboardData: data }),
      );
      if (probe.files.length !== 1) bad.push(`после вставки файлов ${probe.files.length}`);
      target.dispatchEvent(new globalThis.DragEvent('dragenter', { ...init, dataTransfer: data }));
      flushSync();
      if (!document.querySelector('.drop')) bad.push('нет «Отпустите, чтобы выбрать фото»');
      target.dispatchEvent(new globalThis.DragEvent('drop', { ...init, dataTransfer: data }));
      flushSync();
      if (document.querySelector('.drop')) bad.push('подсказка осталась после drop');
      if (probe.files.length !== 2) bad.push(`после drop файлов ${probe.files.length}`);
      for (const got of probe.files)
        if (got.file.size !== file.size || got.extra !== 0)
          bad.push(`файл ${got.file.size} байт, лишних ${got.extra}`);
      if (leaked.length) bad.push(`дошло до страницы: ${leaked}`);
      window.removeEventListener('paste', leak);
      window.removeEventListener('drop', leak);
      return bad.join('; ');
    },
  );

  await check('W12', 'стрелки, + и −, колесо меняют кадр', async () => {
    const bad: string[] = [];
    await ready(centered(0.6));
    const { scale } = shownPhoto(STORED_W, STORED_H);
    const circle = find('[data-avatar-circle]');
    const points = () => {
      const f = probe.current() as Frame;
      return [f.cx * STORED_W, f.cy * STORED_H, f.size * STORED_H].map((v) => v * scale);
    };
    const step = (what: string, e: Event, want: readonly number[]) => {
      const was = points();
      circle.dispatchEvent(e);
      flushSync();
      const moved = points().map((v, i) => v - (was[i] ?? 0));
      if (!moved.every((v, i) => same(v, want[i] ?? 0, 0.05)))
        bad.push(`${what}: сдвиг ${moved.map((v) => v.toFixed(2))}, нужно ${want}`);
      if (!e.defaultPrevented) bad.push(`${what}: страница прокрутится`);
    };
    const key = (k: string, shiftKey = false) =>
      new KeyboardEvent('keydown', { key: k, shiftKey, bubbles: true, cancelable: true });
    step('вправо', key('ArrowRight'), [4, 0, 0]);
    step('Shift вверх', key('ArrowUp', true), [0, -16, 0]);
    step('+', key('+'), [0, 0, 8]);
    step('-', key('-'), [0, 0, -8]);
    const wheel = new globalThis.WheelEvent('wheel', {
      deltaY: -100,
      bubbles: true,
      cancelable: true,
    });
    step('колесо', wheel, [0, 0, (points()[2] ?? 0) * 0.04]);
    if (probe.frames.length !== 5) bad.push(`onframe вызван ${probe.frames.length} раз`);
    return bad.join('; ');
  });

  const view = `${window.innerWidth}x${window.innerHeight}`;
  await check('W13', `окно ${view}: поле, панель и подсказка видны без прокрутки`, async () => {
    const bad: string[] = [];
    // Окно просит 720x500. На macOS страница бывает ниже на заголовок окна (468): это строже.
    if (window.innerWidth !== 720 || window.innerHeight > 500 || window.innerHeight < 464)
      bad.push(`окно ${view}`);
    const dialog = find('[role="dialog"]');
    for (const phase of ['empty', 'ready'] as const) {
      probe.show(phase, phase === 'ready' ? photo : null, phase === 'ready' ? centered(0.8) : null);
      await settle();
      if (dialog.scrollHeight > dialog.clientHeight)
        bad.push(`${phase}: прокрутка ${dialog.scrollHeight} > ${dialog.clientHeight}`);
      for (const selector of ['.field', '.panel', '.note', 'footer']) {
        const box = find(selector).getBoundingClientRect();
        if (
          box.height < 32 ||
          box.top < 0 ||
          box.bottom > window.innerHeight ||
          box.right > window.innerWidth
        )
          bad.push(`${phase}, ${selector}: ${JSON.stringify(box)}`);
      }
    }
    const tops = Array.from(document.querySelectorAll('.panel > *'), (el) => {
      const box = el.getBoundingClientRect();
      return box.top + box.height / 2;
    });
    if (tops.length !== 3 || Math.max(...tops) - Math.min(...tops) > 1)
      bad.push(`панель не в одну строку: ${tops}`);
    return bad.join('; ');
  });

  await check('W7', 'окно прошло все состояния без ошибок рантайма', async () => {
    const bad: string[] = [];
    const states = [
      ['empty', 'Перетащите фото сюда'],
      ['reading', 'Читаем фото…'],
      ['heic', 'Преобразуем HEIC…'],
      ['loading', 'Загружаем фото…'],
      ['ready', ''],
      ['saving', ''],
    ] as const;
    for (const [phase, shown] of states) {
      const staged = phase === 'ready' || phase === 'saving';
      probe.show(phase, staged ? photo : null, staged ? centered(0.8) : null);
      await settle();
      if (phase === 'reading') await new Promise((done) => setTimeout(done, 300));
      if (!find('.field').textContent?.includes(shown)) bad.push(`${phase}: нет «${shown}»`);
      if (staged !== Boolean(document.querySelector('canvas.photo'))) bad.push(`${phase}: поле`);
      if (!find('[role="dialog"]').contains(document.activeElement))
        bad.push(`${phase}: фокус ушёл из окна`);
    }
    if (!buttonByText('Повернуть').disabled) bad.push('при сохранении поворот доступен');
    return [...bad, ...errors].join('; ');
  });
}

async function main(): Promise<void> {
  const setup = await invoke<Setup>('probe_setup');
  const first = setup.jpeg[0] as Sample;

  await check('W1', 'File -> canvas: углы и размеры верны для EXIF 1-8', () =>
    orientations(setup.jpeg, asFile, setup.mutate),
  );
  await check('W2', 'fetch trackly-att -> canvas: пиксели читаются, EXIF 1-8 верны', () =>
    orientations(setup.jpeg, asFetched, false),
  );
  await check('W3', 'img trackly-att загружен', async () => {
    const r = await loadImg(srcOf(first.id));
    return r.loaded && r.w === STORED_W && r.h === STORED_H ? '' : JSON.stringify(r);
  });
  await check('W4', 'img blob: заблокирован, нарушение img-src зафиксировано', async () => {
    const blocked: string[] = [];
    const onViolation = (e: SecurityPolicyViolationEvent) =>
      blocked.push(`${e.effectiveDirective} ${e.blockedURI}`);
    document.addEventListener('securitypolicyviolation', onViolation);
    const url = URL.createObjectURL(await asFile(first));
    const r = await loadImg(url);
    // Событие нарушения приходит отдельной задачей.
    await new Promise((done) => setTimeout(done, 300));
    URL.revokeObjectURL(url);
    document.removeEventListener('securitypolicyviolation', onViolation);
    if (r.loaded) return 'img blob: загрузился, CSP не действует';
    return blocked.some((b) => /^img-src blob/.test(b))
      ? ''
      : `не загрузился, но не из-за CSP: [${blocked.join(', ')}]`;
  });
  await check('W5', 'прозрачный угол белый', async () =>
    mismatch(
      await asFile(setup.transparent),
      ['white', 'green', 'blue', 'yellow'],
      [STORED_W, STORED_H],
    ),
  );
  await check('W6a', 'WebP, File -> canvas: углы и размеры верны для EXIF 1-8', () =>
    orientations(setup.webp, asFile, false),
  );
  await check('W6b', 'WebP, fetch trackly-att -> canvas: EXIF 1-8 верны', () =>
    orientations(setup.webp, asFetched, false),
  );
  await check('W6c', 'WebP с необычным EXIF: как у серверного крейта image', async () => {
    const bad: string[] = [];
    for (const s of setup.webpOdd) {
      const corners = UPRIGHT[s.orientation] as Corners;
      const why = await mismatch(await asFile(s), corners, uprightSize(s.orientation)).catch(
        message,
      );
      if (why) bad.push(`${s.label}: ${why}`);
    }
    if (!setup.webpOdd.length) bad.push('нет образцов');
    return bad.join('; ');
  });
  await check('W6d', 'PNG с EXIF 6: углы и размеры верны', async () =>
    mismatch(await asFile(setup.png), UPRIGHT[6] as Corners, uprightSize(6)),
  );
  await cropper(first);
}

main()
  .catch((e: unknown) => checks.push({ id: 'W0', ok: false, detail: message(e) }))
  .finally(() => void invoke('probe_report', { checks, userAgent: navigator.userAgent }));
