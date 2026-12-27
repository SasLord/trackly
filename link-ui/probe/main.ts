// Проба показа фото в настоящем webview Link (фаза 55.3, план 01).
// Страницу открывает crates/link-app/examples/avatar_webview_probe.rs под CSP из tauri.conf.json.
import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { decodeUpright, sniffImage } from '@trackly/link-design/imageDecode';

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
}

main()
  .catch((e: unknown) => checks.push({ id: 'W0', ok: false, detail: message(e) }))
  .finally(() => void invoke('probe_report', { checks, userAgent: navigator.userAgent }));
