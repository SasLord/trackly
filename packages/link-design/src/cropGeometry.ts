// Геометрия кружка кадрирования аватарки (ф.55.3, UI-SPEC §3.4, §3.5).
// Чистые функции, без DOM: проверяются гейтом check-crop-geometry.
//
// Кадр хранится в долях ПОВЁРНУТОГО фото, поэтому не зависит от размера окна.
// Экранные координаты отсчитываются от левого верхнего угла показанного фото,
// `scale` - сколько экранных px приходится на одну точку фото.

export type Rotation = 0 | 90 | 180 | 270;

export interface Frame {
  /** Центр кружка / ширина повёрнутого фото. */
  cx: number;
  /** Центр кружка / высота повёрнутого фото. */
  cy: number;
  /** Диаметр / короткая сторона. */
  size: number;
  /** Поворот по часовой от вертикального исходника. */
  rotation: Rotation;
}

/** Размеры повёрнутого фото, точки. */
export interface PhotoSize {
  w: number;
  h: number;
}

export interface Point {
  x: number;
  y: number;
}

export type Zone = 'move' | 'resize' | 'outside';

/** Наименьший кружок на экране, px. */
const MIN_SCREEN = 48;
/** Наименьший кружок в точках фото (AVATAR_MIN_SIDE на сервере). */
const MIN_POINTS = 96;
/** Стартовый кружок: доля короткой стороны (DSN-02). */
const START_SIZE = 0.8;
/** Допуск сервера на округление, точки фото (CROP_SLACK). */
const CROP_SLACK = 1;
/** Доли кадра, отличающиеся меньше, считаются равными. */
const SAME_EPS = 1e-6;
/** Половина зоны захвата, px: ручка 24 (касание 44), полоса края 16 (касание 32). */
const HANDLE = { mouse: 12, touch: 22 };
const BAND = { mouse: 8, touch: 16 };

const finite = (v: number, fallback: number): number => (Number.isFinite(v) ? v : fallback);
const positive = (v: number): number => (Number.isFinite(v) && v > 0 ? v : 1);
const clamp = (v: number, lo: number, hi: number): number => Math.min(Math.max(v, lo), hi);
const shortSide = (p: PhotoSize): number => Math.min(p.w, p.h);
const safePhoto = (p: PhotoSize): PhotoSize => ({ w: positive(p.w), h: positive(p.h) });
/** Округление половины вверх: для неотрицательных чисел совпадает с f64::round. */
const roundPx = (v: number): number => Math.round(v);

/** Кадр в точках фото; негодные числа заменяются кадром по центру. */
function toPoints(f: Frame, p: PhotoSize): { x: number; y: number; d: number } {
  return {
    x: finite(f.cx, 0.5) * p.w,
    y: finite(f.cy, 0.5) * p.h,
    d: finite(f.size, START_SIZE) * shortSide(p),
  };
}

/** Собирает кадр из точек фото: диаметр в пределах, кружок целиком внутри (D-06). */
function place(
  p: PhotoSize,
  rotation: Rotation,
  x: number,
  y: number,
  d: number,
  scale: number,
): Frame {
  const short = shortSide(p);
  const diameter = clamp(finite(d, short), minDiameter(p, scale), short);
  const r = diameter / 2;
  return {
    cx: clamp(finite(x, p.w / 2), r, p.w - r) / p.w,
    cy: clamp(finite(y, p.h / 2), r, p.h - r) / p.h,
    size: diameter / short,
    rotation,
  };
}

/** Размеры фото после поворота. */
export function rotatedSize(src: PhotoSize, rotation: Rotation): PhotoSize {
  return rotation === 90 || rotation === 270 ? { w: src.h, h: src.w } : { w: src.w, h: src.h };
}

/** Наименьший диаметр, точки фото. */
export function minDiameter(photo: PhotoSize, scale: number): number {
  return Math.min(Math.max(MIN_SCREEN / positive(scale), MIN_POINTS), shortSide(safePhoto(photo)));
}

/** Кадр нового фото: центр, 80% короткой стороны. */
export function startFrame(photo: PhotoSize, rotation: Rotation, scale: number): Frame {
  const p = safePhoto(photo);
  return place(p, rotation, p.w / 2, p.h / 2, START_SIZE * shortSide(p), scale);
}

/** Возвращает кадр в пределы фото и размеров. */
export function clampFrame(f: Frame, photo: PhotoSize, scale: number): Frame {
  return moveBy(f, photo, 0, 0, scale);
}

/** Сдвиг на экранные px. Оси независимы: у края кружок скользит вдоль него. */
export function moveBy(f: Frame, photo: PhotoSize, dx: number, dy: number, scale: number): Frame {
  const p = safePhoto(photo);
  const c = toPoints(f, p);
  const s = positive(scale);
  return place(p, f.rotation, c.x + finite(dx, 0) / s, c.y + finite(dy, 0) / s, c.d, scale);
}

/** Центр кружка встаёт в экранную точку, с упором в край. */
export function moveTo(f: Frame, photo: PhotoSize, x: number, y: number, scale: number): Frame {
  const p = safePhoto(photo);
  const c = toPoints(f, p);
  const s = positive(scale);
  return place(p, f.rotation, finite(x / s, c.x), finite(y / s, c.y), c.d, scale);
}

/**
 * Растягивание за край. `anchor` - точка окружности напротив захваченной, `pointer` -
 * указатель (экранные px). Якорь неподвижен, рост останавливается у ближайшего предела.
 */
export function resizeFromEdge(
  f: Frame,
  photo: PhotoSize,
  anchor: Point,
  pointer: Point,
  scale: number,
): Frame {
  const p = safePhoto(photo);
  const c = toPoints(f, p);
  const s = positive(scale);
  const ax = anchor.x / s;
  const ay = anchor.y / s;
  const len = Math.hypot(c.x - ax, c.y - ay);
  const ux = (c.x - ax) / len;
  const uy = (c.y - ay) / len;
  const wanted = (pointer.x / s - ax) * ux + (pointer.y / s - ay) * uy;
  // Якорь в центре кружка или негодные числа: оси нет, размер не меняется.
  if (!Number.isFinite(wanted)) return clampFrame(f, photo, scale);

  // Центр = якорь + u * d / 2; для каждой стороны фото - диаметр, при котором кружок её коснётся.
  const reach = (room: number, k: number): number => (k > 1e-9 ? (2 * room) / k : Infinity);
  const limit = Math.min(
    shortSide(p),
    reach(p.w - ax, 1 + ux),
    reach(ax, 1 - ux),
    reach(p.h - ay, 1 + uy),
    reach(ay, 1 - uy),
  );
  const d = Math.max(Math.min(wanted, limit), minDiameter(p, scale));
  return place(p, f.rotation, ax + (ux * d) / 2, ay + (uy * d) / 2, d, scale);
}

/** Новый диаметр (точки фото) относительно центра; у края центр отодвигается внутрь. */
export function resizeAround(f: Frame, photo: PhotoSize, diameter: number, scale: number): Frame {
  const p = safePhoto(photo);
  const c = toPoints(f, p);
  return place(p, f.rotation, c.x, c.y, finite(diameter, c.d), scale);
}

/** Поворот фото на 90 градусов по часовой: в кружке остаётся то же место (D-08). */
export function rotateCw(f: Frame): Frame {
  return {
    cx: 1 - finite(f.cy, 0.5),
    cy: finite(f.cx, 0.5),
    size: finite(f.size, START_SIZE),
    rotation: ((f.rotation + 90) % 360) as Rotation,
  };
}

/** Что под указателем. `circle` - центр и диаметр на экране, px. */
export function hitZone(
  px: number,
  py: number,
  circle: { x: number; y: number; d: number },
  touch: boolean,
): Zone {
  const kind = touch ? 'touch' : 'mouse';
  const dx = px - circle.x;
  const dy = py - circle.y;
  const r = circle.d / 2;
  const dist = Math.hypot(dx, dy);
  // Внутрь - не глубже четверти диаметра: середина кружка всегда сдвигает.
  const depth = circle.d / 4;
  const inner = (reach: number): number => r - Math.min(reach, depth);

  if (dist > inner(BAND[kind]) && dist <= r + BAND[kind]) return 'resize';
  // Ручки стоят на диагоналях; по симметрии хватает одной четверти.
  const diagonal = r * Math.SQRT1_2;
  const toHandle = Math.hypot(Math.abs(dx) - diagonal, Math.abs(dy) - diagonal);
  if (toHandle <= HANDLE[kind] && dist > inner(HANDLE[kind])) return 'resize';
  return dist <= r ? 'move' : 'outside';
}

/** Курсор размера по месту на окружности (ось Y направлена вниз). */
export function resizeCursor(
  px: number,
  py: number,
  circle: Point,
): 'nwse-resize' | 'nesw-resize' | 'ns-resize' | 'ew-resize' {
  const octant = Math.round(Math.atan2(py - circle.y, px - circle.x) / (Math.PI / 4));
  switch ((octant + 4) % 4) {
    case 1:
      return 'nwse-resize';
    case 2:
      return 'ns-resize';
    case 3:
      return 'nesw-resize';
    default:
      return 'ew-resize';
  }
}

/**
 * Квадрат кадра в точках повёрнутого фото или null, если сервер такой кадр отклонит.
 * Зеркало `crop_rect` в avatar_media.rs, общая фикстура avatar-crop-golden.json.
 */
export function cropRectPx(
  photo: PhotoSize,
  f: Frame,
): { x: number; y: number; side: number } | null {
  if (![0, 90, 180, 270].includes(f.rotation)) return null;
  const { w, h } = photo;
  const d = f.size * shortSide(photo);
  const x = f.cx * w - d / 2;
  const y = f.cy * h - d / 2;
  const inside =
    [x, y, d].every(Number.isFinite) &&
    d >= MIN_POINTS - CROP_SLACK &&
    x >= -CROP_SLACK &&
    y >= -CROP_SLACK &&
    x + d <= w + CROP_SLACK &&
    y + d <= h + CROP_SLACK;
  if (!inside) return null;
  const side = Math.min(roundPx(d), w, h);
  return {
    x: Math.min(roundPx(Math.max(x, 0)), w - side),
    y: Math.min(roundPx(Math.max(y, 0)), h - side),
    side,
  };
}

/** Тот же кадр с точностью до погрешности вычислений. */
export function sameFrame(a: Frame, b: Frame): boolean {
  return (
    a.rotation === b.rotation &&
    Math.abs(a.cx - b.cx) < SAME_EPS &&
    Math.abs(a.cy - b.cy) < SAME_EPS &&
    Math.abs(a.size - b.size) < SAME_EPS
  );
}
