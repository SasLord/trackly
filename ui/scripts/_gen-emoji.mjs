// Одноразовый генератор набора эмодзи чата (не гейт, в lint не входит).
// Запуск: node ui/scripts/_gen-emoji.mjs <каталог twemoji-src (jdecked/twemoji v17.0.3)>
// Источник графики: jdecked/twemoji, тег v17.0.3 (CC-BY 4.0).
// Источник названий и тегов: emojibase-data 18.0.0 (devDependency ui, в рантайм не входит).
import {
  readFileSync,
  writeFileSync,
  mkdirSync,
  copyFileSync,
  existsSync,
  readdirSync,
  rmSync,
} from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, '..', '..');
const twSrc = process.argv[2];
if (!twSrc) {
  console.error('usage: node _gen-emoji.mjs <twemoji-src>');
  process.exit(2);
}
const svgSrc = join(twSrc, 'assets', 'svg');
const dataDir = join(repo, 'ui', 'node_modules', 'emojibase-data');
const ru = JSON.parse(readFileSync(join(dataDir, 'ru', 'data.json'), 'utf8'));
const en = JSON.parse(readFileSync(join(dataDir, 'en', 'data.json'), 'utf8'));
const enByHex = new Map(en.map((e) => [e.hexcode, e]));

const outDir = join(repo, 'packages', 'chat', 'src', 'emoji');
const svgOut = join(outDir, 'svg');

// Категории окна эмодзи (46-UI-SPEC §9.6; «Часто используемые» приходит с сервера).
const CATEGORIES = {
  smileys: 'Смайлики и люди',
  gestures: 'Жесты',
  nature: 'Природа',
  food: 'Еда',
  objects: 'Предметы',
  symbols: 'Символы',
};

// subgroup (emojibase) -> [категория, максимум эмодзи из подгруппы].
const PICK = {
  0: ['smileys', 13],
  1: ['smileys', 8],
  2: ['smileys', 5],
  3: ['smileys', 6],
  4: ['smileys', 10],
  5: ['smileys', 5],
  6: ['smileys', 9],
  7: ['smileys', 3],
  8: ['smileys', 3],
  9: ['smileys', 23],
  10: ['smileys', 7],
  11: ['smileys', 7],
  12: ['smileys', 8],
  14: ['smileys', 15],
  15: ['smileys', 7],
  23: ['smileys', 7],
  16: ['gestures', 11],
  17: ['gestures', 9],
  18: ['gestures', 7],
  19: ['gestures', 8],
  20: ['gestures', 7],
  21: ['gestures', 3],
  34: ['nature', 27],
  35: ['nature', 9],
  38: ['nature', 5],
  39: ['nature', 5],
  40: ['nature', 9],
  41: ['nature', 7],
  59: ['nature', 16],
  42: ['food', 13],
  43: ['food', 9],
  44: ['food', 16],
  46: ['food', 5],
  47: ['food', 9],
  48: ['food', 4],
  54: ['objects', 7],
  60: ['objects', 7],
  61: ['objects', 3],
  62: ['objects', 5],
  58: ['objects', 4],
  65: ['objects', 7],
  69: ['objects', 4],
  70: ['objects', 6],
  71: ['objects', 5],
  72: ['objects', 7],
  73: ['objects', 5],
  74: ['objects', 6],
  75: ['objects', 5],
  76: ['objects', 9],
  77: ['objects', 4],
  78: ['objects', 11],
  79: ['objects', 2],
  80: ['objects', 3],
  81: ['objects', 7],
  82: ['objects', 4],
  66: ['objects', 4],
  67: ['objects', 4],
  84: ['symbols', 11],
  85: ['symbols', 9],
  88: ['symbols', 7],
  91: ['symbols', 6],
  90: ['symbols', 4],
  93: ['symbols', 11],
  96: ['symbols', 16],
  83: ['symbols', 4],
};

// Ручные исключения (hex в верхнем регистре) и добавления.
const EXCLUDE = new Set([]);
// Принудительно включаемые (сверх лимитов подгрупп): hex -> категория.
const ADD = {
  '1F525': 'symbols', // огонь
  '1F499': 'smileys',
  '1F49A': 'smileys', // синее, зелёное сердце
  '1F389': 'objects', // праздник
  '1F4CE': 'objects', // скрепка
  '1F44F': 'gestures',
  '1F4AA': 'gestures',
  '2B50': 'symbols',
  '1F4A1': 'objects',
  '1F680': 'objects',
};
// Автозамена: только безопасные смайлики (без `8)`, `1)`, `:/`, буквенных `:x`, `:l` и т.п.).
const SAFE_EMOTICONS = new Set([
  ':)',
  ':-)',
  ':(',
  ':D',
  ';)',
  ':P',
  ':p',
  ':*',
  ':|',
  ':O',
  ':o',
  'xD',
  'XD',
  '<3',
  '</3',
]);

const SKIN = /1F3F[B-F]/;
const keep = (e) => {
  const h = e.hexcode;
  if (EXCLUDE.has(h)) return false;
  if (SKIN.test(h) || h.includes('200D')) return false; // D-15, D-14
  if (/1F1E[6-9A-F]|1F1F[0-9A-F]/.test(h)) return false; // флаги
  if (h.replace(/-FE0F/g, '').includes('-')) return false; // последовательности
  return true;
};

const picked = [];
const perSub = new Map();
for (const e of [...ru].sort((a, b) => a.order - b.order)) {
  const forced = e.hexcode.replace(/-FE0F/g, '') in ADD;
  if (!keep(e)) continue;
  const base = PICK[e.subgroup];
  const rule = forced ? [ADD[e.hexcode.replace(/-FE0F/g, '')], Infinity] : base;
  if (!rule) continue;
  const n = perSub.get(e.subgroup) ?? 0;
  if (!forced && n >= rule[1]) continue;
  const hex = e.hexcode.replace(/-FE0F/g, '').toLowerCase();
  if (!existsSync(join(svgSrc, `${hex}.svg`))) {
    console.warn('нет svg для', hex);
    continue;
  }
  if (!forced) perSub.set(e.subgroup, n + 1);
  const eng = enByHex.get(e.hexcode);
  const emoticons = [].concat(eng?.emoticon ?? []).filter((x) => SAFE_EMOTICONS.has(x));
  // Размер набора попадает в JS-бандл: теги ограничены (ru <= 5, en: название + <= 2 тега).
  const nameWords = new Set(e.label.toLowerCase().split(/[^\p{L}\p{N}]+/u));
  const ruTags = (e.tags ?? []).filter((t) => !nameWords.has(t.toLowerCase())).slice(0, 5);
  const enTags = eng ? [eng.label, ...(eng.tags ?? []).slice(0, 2)] : [];
  const tags = [...new Set([...ruTags, ...enTags])];
  picked.push({
    char: e.emoji,
    hex,
    name: e.label,
    tags,
    category: rule[0],
    emoticons,
  });
}

// Гарантированный минимум эмотиконов (навешивается на базовые смайлики).
const MIN_EMOTICONS = {
  '1f642': [':)', ':-)'],
  '1f641': [':('],
  '1f603': [':D'],
  '1f609': [';)'],
  '1f61b': [':P'],
  2764: ['<3'],
};
for (const [hex, list] of Object.entries(MIN_EMOTICONS)) {
  const it = picked.find((p) => p.hex === hex);
  if (!it) throw new Error(`нет ${hex} для эмотиконов`);
  it.emoticons = [...new Set([...it.emoticons, ...list])];
}
// Один эмотикон = один эмодзи: убрать дубли у остальных.
const seen = new Map();
for (const p of picked) {
  p.emoticons = p.emoticons.filter((x) => {
    if (seen.has(x) && seen.get(x) !== p.hex) return false;
    seen.set(x, p.hex);
    return true;
  });
}

// Файлы svg: только отобранные.
if (existsSync(svgOut)) {
  for (const f of readdirSync(svgOut)) rmSync(join(svgOut, f));
}
mkdirSync(join(outDir, 'data'), { recursive: true });
mkdirSync(svgOut, { recursive: true });
for (const p of picked) copyFileSync(join(svgSrc, `${p.hex}.svg`), join(svgOut, `${p.hex}.svg`));

writeFileSync(join(outDir, 'data', 'emoji-ru.json'), JSON.stringify(picked, null, 2) + '\n');
console.log(
  'эмодзи:',
  picked.length,
  Object.fromEntries(
    Object.keys(CATEGORIES).map((c) => [c, picked.filter((p) => p.category === c).length]),
  ),
);
