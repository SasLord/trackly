#!/usr/bin/env node
// [gen-lk-icons] Собирает packages/link-design/src/icons.ts из файлов packages/link-design/icons/*.svg
// (DSN-17). Имя файла — имя иконки. Как заменить иконку: packages/README.md.
//
// Файл попадает в код интерфейса, поэтому разбор идёт по белому списку: <svg> с viewBox
// "0 0 20 20", внутри только path, circle, rect с геометрией. Единственный атрибут вида —
// fill="currentColor" у path (залитый контур без штриха). Остальное — ошибка с именем файла.
// Usage: node scripts/gen-lk-icons.mjs
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const ICONS_DIR = path.join(REPO, 'packages/link-design/icons');
export const OUT = path.join(REPO, 'packages/link-design/src/icons.ts');

const VIEW_BOX = '0 0 20 20';
const SVG_NS = 'http://www.w3.org/2000/svg';
const NUM = /^-?(\d+(\.\d+)?|\.\d+)$/;
const PATH_D = /^\s*[Mm][MmLlHhVvCcSsQqTtAaZz\d\s.,+-]*$/;
// Обязательные и необязательные атрибуты фигур.
const SHAPES = {
  path: { need: ['d'], may: ['fill'] },
  circle: { need: ['cx', 'cy', 'r'], may: [] },
  rect: { need: ['x', 'y', 'width', 'height'], may: ['rx'] },
};
const TAG = /<(\/?)([A-Za-z][\w:.-]*)((?:\s+[^\s=<>"'/]+\s*=\s*(?:"[^"<]*"|'[^'<]*'))*)\s*(\/?)>/y;

/** Разбирает один SVG в список фигур; бросает ошибку с именем файла. */
export function parseSvg(file, text) {
  const fail = (msg) => {
    throw new Error(`${file}: ${msg}`);
  };
  const src = text.replace(/^\uFEFF/, '');
  let pos = 0;
  const skipSpace = () => {
    while (pos < src.length && /\s/.test(src[pos])) pos++;
  };
  const next = () => {
    skipSpace();
    if (pos >= src.length) fail('файл обрывается, нет </svg>');
    TAG.lastIndex = pos;
    const m = TAG.exec(src);
    if (!m) fail(`лишняя разметка: «${src.slice(pos, pos + 40).replace(/\s+/g, ' ')}»`);
    pos = TAG.lastIndex;
    const attrs = new Map();
    for (const a of m[3].matchAll(/([^\s=<>"'/]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)) {
      if (attrs.has(a[1])) fail(`<${m[2]}>: атрибут ${a[1]} повторён`);
      attrs.set(a[1], a[2] ?? a[3]);
    }
    return { close: m[1] === '/', name: m[2], attrs, self: m[4] === '/' };
  };

  const root = next();
  if (root.name !== 'svg' || root.close || root.self) fail('ожидался непустой <svg>');
  for (const [k, v] of root.attrs) {
    if (k !== 'viewBox' && k !== 'xmlns') fail(`<svg>: атрибут ${k} не разрешён`);
    if (k === 'xmlns' && v !== SVG_NS) fail(`<svg>: чужой xmlns «${v}»`);
  }
  const vb = root.attrs.get('viewBox');
  if (vb !== VIEW_BOX) fail(`viewBox «${vb ?? 'нет'}», нужен «${VIEW_BOX}»`);

  const nodes = [];
  for (;;) {
    const t = next();
    if (t.close && t.name === 'svg') break;
    const spec = Object.hasOwn(SHAPES, t.name) ? SHAPES[t.name] : null;
    if (!spec) fail(`элемент <${t.name}> не разрешён (только path, circle, rect)`);
    if (t.close) fail(`лишний </${t.name}>`);
    for (const k of t.attrs.keys())
      if (!spec.need.includes(k) && !spec.may.includes(k))
        fail(`<${t.name}>: атрибут ${k} не разрешён`);
    for (const k of spec.need) if (!t.attrs.has(k)) fail(`<${t.name}>: нет атрибута ${k}`);
    if (!t.self) {
      const end = next();
      if (!end.close || end.name !== t.name) fail(`внутри <${t.name}> не должно быть элементов`);
    }
    const num = (k) => {
      const v = t.attrs.get(k);
      if (!NUM.test(v)) fail(`<${t.name}>: ${k}="${v}" — не число`);
      return Number(v);
    };
    const size = (k) => {
      const v = num(k);
      return v > 0 ? v : fail(`<${t.name}>: ${k}="${v}", нужно больше нуля`);
    };
    if (t.name === 'path') {
      const d = t.attrs.get('d');
      if (!PATH_D.test(d)) fail('<path>: d содержит недопустимые символы или начинается не с M');
      const fill = t.attrs.get('fill');
      if (fill !== undefined && fill !== 'currentColor')
        fail(`<path>: fill="${fill}", разрешён только currentColor`);
      nodes.push({ t: 'path', d: d.trim().replace(/\s+/g, ' '), ...(fill ? { fill: true } : {}) });
    } else if (t.name === 'circle') {
      nodes.push({ t: 'circle', cx: num('cx'), cy: num('cy'), r: size('r') });
    } else {
      const rx = t.attrs.has('rx') ? { rx: num('rx') } : {};
      nodes.push({ t: 'rect', x: num('x'), y: num('y'), w: size('width'), h: size('height'), ...rx });
    }
  }
  skipSpace();
  if (pos < src.length) fail('разметка после </svg>');
  if (nodes.length === 0) fail('нет ни одной фигуры');
  return nodes;
}

/** Читает папку по алфавиту: [[имя, фигуры]]. Скрытые файлы (.DS_Store) пропускает. */
export function readIcons(dir) {
  const files = fs.readdirSync(dir).filter((f) => !f.startsWith('.'));
  const icons = [];
  const errors = [];
  for (const file of files) {
    if (!/^[a-z0-9-]+\.svg$/.test(file)) {
      errors.push(`${file}: имя файла должно быть вида имя.svg, где имя из a-z, 0-9 и «-»`);
      continue;
    }
    try {
      icons.push([file.slice(0, -4), parseSvg(file, fs.readFileSync(path.join(dir, file), 'utf8'))]);
    } catch (e) {
      errors.push(e.message);
    }
  }
  if (errors.length) throw new Error(errors.join('\n'));
  if (icons.length === 0) throw new Error(`в папке ${dir} нет иконок`);
  return icons.sort(([a], [b]) => (a < b ? -1 : 1));
}

const nodeCode = (n) => {
  if (n.t === 'path') return `${n.fill ? 'f' : 'p'}(${JSON.stringify(n.d)})`;
  if (n.t === 'circle') return `c(${n.cx}, ${n.cy}, ${n.r})`;
  return `r(${[n.x, n.y, n.w, n.h, ...(n.rx === undefined ? [] : [n.rx])].join(', ')})`;
};

// Помощники попадают в файл, только если нужны: неиспользуемый красит eslint.
const HELPERS = [
  [(n) => n.t === 'path' && !n.fill, "const p = (d: string): IconNode => ({ t: 'path', d });"],
  [
    (n) => n.t === 'path' && n.fill,
    "/** Залитый контур без штриха. */\nconst f = (d: string): IconNode => ({ t: 'path', d, fill: true });",
  ],
  [
    (n) => n.t === 'circle',
    "const c = (cx: number, cy: number, r: number): IconNode => ({ t: 'circle', cx, cy, r });",
  ],
  [
    (n) => n.t === 'rect',
    "const r = (x: number, y: number, w: number, h: number, rx?: number): IconNode => ({ t: 'rect', x, y, w, h, rx });",
  ],
];

/** Полный текст icons.ts для папки, отформатированный prettier. */
export function renderIcons(dir) {
  const icons = readIcons(dir);
  const all = icons.flatMap(([, nodes]) => nodes);
  const raw = `// СГЕНЕРИРОВАНО scripts/gen-lk-icons.mjs, не править вручную.
// Источник: packages/link-design/icons/*.svg (как заменить иконку: packages/README.md).
// Набор иконок ДС Link: сетка 20x20, штрих 1.5, скруглённые концы (ДС §8).
// Рендер узлами Svelte, без сырой HTML-разметки.

export type IconNode =
  | { t: 'path'; d: string; fill?: true }
  | { t: 'circle'; cx: number; cy: number; r: number }
  | { t: 'rect'; x: number; y: number; w: number; h: number; rx?: number };

${HELPERS.filter(([used]) => all.some(used))
  .map(([, code]) => code)
  .join('\n')}

export const ICONS = {
${icons.map(([name, nodes]) => `  '${name}': [${nodes.map(nodeCode).join(', ')}],`).join('\n')}
} as const satisfies Record<string, readonly IconNode[]>;

export type IconName = keyof typeof ICONS;

/** Имя иконки из готовой модели (строка); незнакомое рисуется как \`info\`. */
export function iconName(name: string): IconName {
  return Object.prototype.hasOwnProperty.call(ICONS, name) ? (name as IconName) : 'info';
}

/** Значок «группа» в аватаре комнаты рисуется как \`group\`. */
export const LINK_MARK_COUNT = 3;
`;
  const bin = path.join(REPO, 'ui/node_modules/prettier/bin/prettier.cjs');
  const p = spawnSync(process.execPath, [bin, '--stdin-filepath', OUT], {
    input: raw,
    encoding: 'utf8',
    cwd: path.join(REPO, 'ui'),
  });
  if (p.status !== 0) throw new Error(`prettier: ${p.stderr || p.error?.message}`);
  return { text: p.stdout, count: icons.length };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const { text, count } = renderIcons(ICONS_DIR);
    fs.writeFileSync(OUT, text);
    console.log(`[gen-lk-icons] записано иконок: ${count} -> ${path.relative(REPO, OUT)}`);
  } catch (e) {
    console.error(`[gen-lk-icons] FAIL, icons.ts не изменён:\n${e.message}`);
    process.exit(1);
  }
}
