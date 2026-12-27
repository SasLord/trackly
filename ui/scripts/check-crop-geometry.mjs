#!/usr/bin/env node
// [check-crop-geometry] Гейт геометрии кружка аватарки (ф.55.3, план 05, AVA-01, D-06, D-08, DSN-02).
//
// Исполняет настоящий packages/link-design/src/cropGeometry.ts (стенд _rune-harness):
//   [C1] cropRectPx даёт те же квадраты и отказы, что Rust crop_rect: общая фикстура
//        fixtures/avatar-crop-golden.json (её же читает crates/trackly-app/tests/avatar_media.rs);
//   [C2] после любых сдвигов, растяжений, размеров и поворотов кружок целиком внутри фото,
//        диаметр в пределах, сервер такой кадр примет; у края движение вдоль него продолжается;
//   [C3] поворот переносит точку фото в ту же точку, четыре поворота возвращают кадр;
//   [C4] старт: центр, 0.8 короткой стороны, но не меньше 96 точек и 48 px;
//   [C5] зоны захвата не съедают середину кружка, снаружи работают на полную глубину; курсоры;
//   [C6] при растягивании за край противоположная точка неподвижна;
//   [C7] resizeAround держит центр, у края отодвигает его и растёт до короткой стороны.
// Ограничение: чистые функции, не окно. Указатель и вид проверяются в приложении.
//
// Usage: node scripts/check-crop-geometry.mjs [--selftest]

import fs from 'node:fs';
import { gateMain, installHarness, pkgUrl } from './_rune-harness.mjs';

const TAG = '[check-crop-geometry]';
const REL = '../../packages/link-design/src/cropGeometry.ts';
const GOLDEN = new URL('./fixtures/avatar-crop-golden.json', import.meta.url);
const MIN_CASES = 14;
const STEPS = 2000;
const EPS = 1e-6;

/** Mulberry32: одинаковая последовательность при каждом запуске. */
function seeded(seed) {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Кружок в точках фото; считается здесь, а не функциями модуля. */
const circleOf = (f, p) => ({ x: f.cx * p.w, y: f.cy * p.h, d: f.size * Math.min(p.w, p.h) });
const near = (a, b, eps = EPS) => Math.abs(a - b) <= eps;

function golden(g, bad) {
  const { cases } = JSON.parse(fs.readFileSync(GOLDEN, 'utf8'));
  if (!Array.isArray(cases) || cases.length < MIN_CASES) {
    bad.push(`[C1] в фикстуре случаев ${cases?.length ?? 0}, нужно не меньше ${MIN_CASES}`);
    return;
  }
  for (const valid of [true, false])
    if (!cases.some((c) => c.valid === valid))
      bad.push(`[C1] в фикстуре нет случаев valid=${valid}`);
  for (const c of cases) {
    // srcW и srcH в фикстуре - до поворота.
    const photo = g.rotatedSize({ w: c.srcW, h: c.srcH }, c.rotation);
    const got = g.cropRectPx(photo, { cx: c.cx, cy: c.cy, size: c.size, rotation: c.rotation });
    const flat = (r) => (r ? `${r.x},${r.y},${r.side}` : 'null');
    const want = c.valid ? flat(c.rect) : 'null';
    if (flat(got) !== want) bad.push(`[C1] «${c.name}»: ${flat(got)}, нужно ${want}`);
  }
}

/** Нарушения пределов кадра. */
function outOfBounds(g, f, p, scale) {
  const c = circleOf(f, p);
  const short = Math.min(p.w, p.h);
  const min = Math.min(short, Math.max(96, 48 / scale));
  const r = c.d / 2;
  if (![c.x, c.y, c.d].every(Number.isFinite)) return 'не число';
  if (c.x - r < -EPS || c.y - r < -EPS || c.x + r > p.w + EPS || c.y + r > p.h + EPS)
    return 'вышел за фото';
  if (c.d < min - EPS || c.d > short + EPS) return `диаметр ${c.d} вне ${min}..${short}`;
  if (g.cropRectPx(p, f) === null) return 'сервер отклонит';
  return null;
}

function walk(g, bad) {
  const photos = [
    { w: 1200, h: 1600 },
    { w: 1600, h: 900 },
    { w: 800, h: 800 },
    { w: 1600, h: 200 },
  ];
  photos.forEach((src, i) => {
    const rnd = seeded(553 + i);
    const span = (n) => (rnd() * 2 - 1) * n;
    let p = src;
    let scale = 0.25;
    let f = g.startFrame(p, 0, scale);
    for (let step = 0; step < STEPS; step++) {
      const op = Math.floor(rnd() * 6);
      const c = circleOf(f, p);
      if (op === 0) f = g.moveBy(f, p, span(300), span(300), scale);
      else if (op === 1) f = g.moveTo(f, p, span(900), span(900), scale);
      else if (op === 2) f = g.resizeAround(f, p, rnd() * 2000, scale);
      else if (op === 3) {
        const a = rnd() * 2 * Math.PI;
        const anchor = {
          x: (c.x - (Math.cos(a) * c.d) / 2) * scale,
          y: (c.y - (Math.sin(a) * c.d) / 2) * scale,
        };
        f = g.resizeFromEdge(f, p, anchor, { x: span(900), y: span(900) }, scale);
      } else if (op === 4) {
        f = g.rotateCw(f);
        p = { w: p.h, h: p.w };
      } else {
        // Окно изменило размер: наименьший диаметр в точках стал другим.
        scale = 0.15 + rnd() * 0.6;
        f = g.clampFrame(f, p, scale);
      }
      const why = outOfBounds(g, f, p, scale);
      if (why) {
        bad.push(`[C2] фото ${src.w}x${src.h}, шаг ${step}, действие ${op}: ${why}`);
        return;
      }
    }
  });

  const p = { w: 1200, h: 1600 };
  const f = { cx: 0.5, cy: 0.5, size: 0.5, rotation: 0 };
  const slid = circleOf(g.moveBy(f, p, -5000, 40, 0.5), p);
  if (!near(slid.x, 300) || !near(slid.y, 880))
    bad.push(`[C2] у левого края кружок не скользит: ${slid.x}, ${slid.y}`);
  const put = circleOf(g.moveTo(f, p, 250, 350, 0.5), p);
  if (!near(put.x, 500) || !near(put.y, 700)) bad.push(`[C2] moveTo: ${put.x}, ${put.y}`);
  const odd = [
    g.moveBy(f, p, NaN, NaN, NaN),
    g.moveTo(f, p, NaN, NaN, 0),
    g.resizeAround(f, p, NaN, 0.5),
    g.resizeFromEdge(f, p, { x: NaN, y: 0 }, { x: 0, y: NaN }, 0.5),
    g.resizeFromEdge(f, p, { x: 300, y: 400 }, { x: 9, y: 9 }, 0.5),
    g.clampFrame({ cx: NaN, cy: NaN, size: NaN, rotation: 0 }, p, 0.5),
    g.clampFrame(f, { w: 0, h: 0 }, 0.5),
    g.startFrame({ w: NaN, h: 0 }, 0, NaN),
    g.rotateCw({ cx: NaN, cy: NaN, size: NaN, rotation: 0 }),
  ];
  odd.forEach((o, i) => {
    if (![o.cx, o.cy, o.size].every(Number.isFinite)) bad.push(`[C2] NaN на выходе, случай ${i}`);
  });
}

function turns(g, bad) {
  const p = { w: 1200, h: 1600 };
  const f = { cx: 0.3, cy: 0.35, size: 0.4, rotation: 0 };
  const one = g.rotateCw(f);
  // Точка (x, y) фото W x H после поворота по часовой оказывается в (H - y, x).
  const c = circleOf(f, p);
  const t = circleOf(one, { w: p.h, h: p.w });
  if (!near(t.x, p.h - c.y) || !near(t.y, c.x) || !near(t.d, c.d) || one.rotation !== 90)
    bad.push(`[C3] поворот увёл кружок: ${t.x}, ${t.y}, d ${t.d}, ${one.rotation}`);
  let four = f;
  for (let i = 0; i < 4; i++) four = g.rotateCw(four);
  if (!g.sameFrame(four, f)) bad.push('[C3] четыре поворота не вернули кадр');
  if (g.sameFrame(one, f) || g.sameFrame({ ...f, cx: 0.301 }, f))
    bad.push('[C3] sameFrame не различает кадры');
}

function start(g, bad) {
  const cases = [
    [{ w: 1200, h: 1600 }, 0.25, 960],
    [{ w: 1600, h: 900 }, 0.25, 720],
    [{ w: 100, h: 140 }, 2, 96],
    // 48 px на экране при таком масштабе - 192 точки.
    [{ w: 200, h: 1600 }, 0.25, 192],
  ];
  for (const [p, scale, want] of cases) {
    const c = circleOf(g.startFrame(p, 0, scale), p);
    if (!near(c.d, want) || !near(c.x, p.w / 2) || !near(c.y, p.h / 2))
      bad.push(`[C4] старт ${p.w}x${p.h}: d ${c.d} в ${c.x}, ${c.y}, нужно ${want} по центру`);
  }
}

function zones(g, bad) {
  const at = (deg, r) => [Math.cos((deg * Math.PI) / 180) * r, Math.sin((deg * Math.PI) / 180) * r];
  const zone = (d, deg, r, touch) => g.hitZone(...at(deg, r), { x: 0, y: 0, d }, touch);
  const expect = (want, d, deg, r, touch) => {
    const got = zone(d, deg, r, touch);
    if (got !== want)
      bad.push(`[C5] кружок ${d}, ${deg}°, ${r} px, касание ${touch}: ${got}, нужно ${want}`);
  };
  for (const touch of [false, true]) {
    const handle = touch ? 22 : 12;
    const band = touch ? 16 : 8;
    for (let deg = 0; deg < 360; deg += 5)
      for (let r = 0; r < 12; r++) expect('move', 48, deg, r, touch);
    for (const deg of [45, 135, 225, 315]) {
      expect('resize', 48, deg, 24 + handle - 0.5, touch);
      expect('outside', 48, deg, 24 + handle + 0.5, touch);
      expect('resize', 200, deg, 100 - handle + 0.5, touch);
      expect('move', 200, deg, 100 - handle - 0.5, touch);
    }
    for (const deg of [0, 90, 180, 270]) {
      expect('resize', 200, deg, 100 + band - 0.5, touch);
      expect('outside', 200, deg, 100 + band + 0.5, touch);
      expect('resize', 200, deg, 100 - band + 0.5, touch);
      expect('move', 200, deg, 100 - band - 0.5, touch);
    }
  }
  const cursors = ['ew', 'nwse', 'ns', 'nesw', 'ew', 'nwse', 'ns', 'nesw'];
  cursors.forEach((c, i) => {
    const got = g.resizeCursor(...at(i * 45, 50), { x: 0, y: 0 });
    if (got !== `${c}-resize`) bad.push(`[C5] курсор на ${i * 45}°: ${got}, нужно ${c}-resize`);
  });
}

function edges(g, bad) {
  const p = { w: 1200, h: 1600 };
  const scale = 0.5;
  const f = { cx: 0.4, cy: 0.45, size: 0.4, rotation: 0 };
  const c = circleOf(f, p);
  for (let deg = 0; deg < 360; deg += 15) {
    const ux = Math.cos((deg * Math.PI) / 180);
    const uy = Math.sin((deg * Math.PI) / 180);
    const a = { x: c.x - (ux * c.d) / 2, y: c.y - (uy * c.d) / 2 };
    // Сжатие, рост и рост до упора; указатель уходит с оси вбок на 30 точек.
    for (const d of [200, 520, 5000]) {
      const pointer = {
        x: (a.x + ux * d - uy * 30) * scale,
        y: (a.y + uy * d + ux * 30) * scale,
      };
      const anchor = { x: a.x * scale, y: a.y * scale };
      const n = circleOf(g.resizeFromEdge(f, p, anchor, pointer, scale), p);
      const moved = Math.hypot(n.x - (ux * n.d) / 2 - a.x, n.y - (uy * n.d) / 2 - a.y) * scale;
      if (moved > 0.5) bad.push(`[C6] ${deg}°, d ${d}: якорь сместился на ${moved} px`);
      if (d < 5000 && !near(n.d, d)) bad.push(`[C6] ${deg}°: диаметр ${n.d}, нужно ${d}`);
      const gap = Math.min(n.x, n.y, p.w - n.x, p.h - n.y) - n.d / 2;
      if (d === 5000 && !near(gap, 0)) bad.push(`[C6] ${deg}°: до упора осталось ${gap}`);
    }
  }
}

function around(g, bad) {
  const p = { w: 1200, h: 1600 };
  const corner = { cx: 0.2, cy: 0.15, size: 0.4, rotation: 0 };
  const kept = circleOf(g.resizeAround(corner, p, 300, 0.5), p);
  if (!near(kept.x, 240) || !near(kept.y, 240) || !near(kept.d, 300))
    bad.push(`[C7] центр не удержан: ${kept.x}, ${kept.y}, d ${kept.d}`);
  const grown = circleOf(g.resizeAround(corner, p, 1200, 0.5), p);
  if (!near(grown.d, 1200) || !near(grown.x, 600) || !near(grown.y, 600))
    bad.push(`[C7] из угла вырос до ${grown.d} в ${grown.x}, ${grown.y}, нужно 1200 в 600, 600`);
}

async function runCases(overrides) {
  const bad = [];
  installHarness({ overrides });
  const g = await import(pkgUrl('link-design', 'cropGeometry.ts'));
  for (const check of [golden, walk, turns, start, zones, edges, around]) check(g, bad);
  return bad;
}

const mutant = (name, from, to, expect) => ({ name, file: REL, from, to, expect });

const MUTANTS = [
  mutant(
    'поворот против часовой',
    'cx: 1 - finite(f.cy, 0.5),\n    cy: finite(f.cx, 0.5),',
    'cx: finite(f.cy, 0.5),\n    cy: 1 - finite(f.cx, 0.5),',
    'C3',
  ),
  mutant('size от длинной стороны', 'Math.min(p.w, p.h)', 'Math.max(p.w, p.h)', 'C1'),
  mutant('без прижима к краю', 'clamp(finite(x, p.w / 2), r, p.w - r)', 'finite(x, p.w / 2)', 'C2'),
  mutant('без четверти диаметра', 'r - Math.min(reach, depth)', 'r - reach', 'C5'),
  mutant('старт 1.0', 'const START_SIZE = 0.8;', 'const START_SIZE = 1;', 'C4'),
  mutant(
    'минимум без 96 точек',
    'Math.max(MIN_SCREEN / positive(scale), MIN_POINTS)',
    'MIN_SCREEN / positive(scale)',
    'C4',
  ),
  mutant('округление вниз', '=> Math.round(v);', '=> Math.floor(v);', 'C1'),
  mutant('без допуска сервера', 'const CROP_SLACK = 1;', 'const CROP_SLACK = 0;', 'C1'),
  mutant('рост за край мимо предела', 'Math.min(wanted, limit)', 'wanted', 'C6'),
  mutant(
    'resizeAround упирается у края',
    'finite(diameter, c.d), scale)',
    'Math.min(diameter, 2 * Math.min(c.x, c.y)), scale)',
    'C7',
  ),
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
