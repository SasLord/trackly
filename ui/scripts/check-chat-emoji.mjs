#!/usr/bin/env node
// [check-chat-emoji] Гейт набора эмодзи чата (Phase 49, план 08, RTE-07, D-14/D-15/D-17).
//
// Проверяется (настоящие packages/chat/src/emoji/{emojiData,search}.ts и policies/emojiConvert.ts,
// данные — настоящие emoji-ru.json / emoji-synonyms-ru.json, подставленные вместо JSON-импортов):
//   [A1] набор <-> SVG: каждому hex есть файл svg и наоборот; 400..600 эмодзи; повторов нет;
//   [A2] нет флагов, оттенков кожи (U+1F3FB..1F3FF) и ZWJ-последовательностей (D-14, D-15);
//   [A3] svg без <script и on*=-атрибутов (T-49-08-1);
//   [A4] лицензия: LICENSE-TWEMOJI-GRAPHICS.txt содержит «CC-BY 4.0», синонимов >= 20 и все
//        указывают на эмодзи набора;
//   [S1] searchEmoji: «сердце», «огонь», «ок», «спасибо», «смех», «fire»; регистр и ё=е;
//        «ок» не находит «широко» (подстрока внутри слова не совпадение);
//   [C1] convertSystemEmoji: набор -> emoji, флаг/оттенок/ZWJ-семья остаются text (D-17),
//        FE0F-вариант нормализуется; узлом становится только явный эмодзи — Emoji_Presentation
//        или U+FE0F (WR-08): ❤ ↗ ✔ ▶ ‼ ☺ ✉ без FE0F остаются text, ❤️ и 😀 — emoji;
//   [C2] emoticonAt: `:)` после начала/пробела; `8)`, `1)`, `http:/`, `a:)` не заменяются;
//   [C3] shouldOpenColonSuggest: «:ог» да; «12:30», «http:», «:о», «a:ог» нет;
//   [R1] bumpRecent: поднятие, без дубля, обрезка до 24 (D-18).
// Ограничение: чистые функции и файлы; окно эмодзи и вставка в редактор проверяются в приложении.
// Selftest: мутанты настоящих исходников + мутанты копии набора (удалён svg, нет лицензии).
//
// Usage: node scripts/check-chat-emoji.mjs [--selftest]

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS } from './_rune-harness.mjs';

const TAG = '[check-chat-emoji]';
const EMOJI_DIR = path.join(PKGS, 'chat/src/emoji');
const REL = '../../packages/chat/src';
const REL_DATA = `${REL}/emoji/emojiData.ts`;
const REL_SEARCH = `${REL}/emoji/search.ts`;
const REL_CONV = `${REL}/policies/emojiConvert.ts`;
const REL_RECENT = `${REL}/policies/emojiRecent.ts`;

const MIN_SET = 400;
const MAX_SET = 600;
const MIN_SYNONYMS = 20;
const SKIN_OR_FLAG = /1f3f[b-f]|1f1e[6-9a-f]|1f1f[0-9a-f]/;

/** Проверки набора на диске (каталог emoji): [A1]..[A4]. */
function checkSet(dir) {
  const bad = [];
  const data = JSON.parse(fs.readFileSync(path.join(dir, 'data/emoji-ru.json'), 'utf8'));
  const syn = JSON.parse(fs.readFileSync(path.join(dir, 'data/emoji-synonyms-ru.json'), 'utf8'));
  const svgDir = path.join(dir, 'svg');
  const files = new Set(
    fs
      .readdirSync(svgDir)
      .filter((f) => f.endsWith('.svg'))
      .map((f) => f.slice(0, -4)),
  );
  const hexes = data.map((e) => e.hex);
  if (data.length < MIN_SET || data.length > MAX_SET)
    bad.push(`[A1] размер набора ${data.length} вне ${MIN_SET}..${MAX_SET}`);
  if (new Set(hexes).size !== hexes.length) bad.push('[A1] повторяющиеся hex в наборе');
  for (const h of hexes) if (!files.has(h)) bad.push(`[A1] для ${h} нет svg-файла`);
  for (const f of files) if (!hexes.includes(f)) bad.push(`[A1] svg ${f} не описан в наборе`);
  for (const e of data) {
    if (SKIN_OR_FLAG.test(e.hex) || e.hex.includes('200d'))
      bad.push(`[A2] ${e.hex}: флаг, оттенок кожи или ZWJ-последовательность (D-14, D-15)`);
    if (/[\u{1F3FB}-\u{1F3FF}\u{1F1E6}-\u{1F1FF}‍]/u.test(e.char))
      bad.push(`[A2] ${e.hex}: символ содержит оттенок, флаг или ZWJ`);
    if (!e.name || !Array.isArray(e.tags) || !e.category)
      bad.push(`[A1] ${e.hex}: неполная запись`);
  }
  for (const f of files) {
    const t = fs.readFileSync(path.join(svgDir, `${f}.svg`), 'utf8');
    if (/<script/i.test(t) || /\son[a-z]+\s*=/i.test(t))
      bad.push(`[A3] ${f}.svg содержит скрипт или on*-атрибут`);
  }
  const lic = path.join(dir, 'LICENSE-TWEMOJI-GRAPHICS.txt');
  if (!fs.existsSync(lic) || !fs.readFileSync(lic, 'utf8').includes('CC-BY 4.0'))
    bad.push('[A4] нет LICENSE-TWEMOJI-GRAPHICS.txt с «CC-BY 4.0»');
  const chars = new Set(data.map((e) => e.char.replaceAll('️', '')));
  const synWords = Object.keys(syn);
  if (synWords.length < MIN_SYNONYMS)
    bad.push(`[A4] синонимов ${synWords.length} < ${MIN_SYNONYMS}`);
  for (const [w, list] of Object.entries(syn))
    for (const c of list)
      if (!chars.has(c.replaceAll('️', '')))
        bad.push(`[A4] синоним «${w}» указывает на ${c} вне набора`);
  return bad;
}

/** Файловые мутанты: копия набора с повреждением обязана краснить checkSet. */
function fileMutants() {
  const out = [];
  const copy = (mutate) => {
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'chat-emoji-'));
    fs.cpSync(EMOJI_DIR, tmp, { recursive: true });
    mutate(tmp);
    const bad = checkSet(tmp);
    fs.rmSync(tmp, { recursive: true, force: true });
    return bad;
  };
  const svgFirst = (d) => path.join(d, 'svg', fs.readdirSync(path.join(d, 'svg'))[0]);
  const muts = [
    ['удалён один svg', 'A1', (d) => fs.rmSync(svgFirst(d))],
    [
      'лишний svg вне набора',
      'A1',
      (d) => fs.writeFileSync(path.join(d, 'svg/zzzz.svg'), '<svg/>'),
    ],
    [
      'в наборе флаг',
      'A2',
      (d) => {
        const p = path.join(d, 'data/emoji-ru.json');
        const j = JSON.parse(fs.readFileSync(p, 'utf8'));
        j[0].hex = '1f1f7';
        fs.writeFileSync(p, JSON.stringify(j));
      },
    ],
    ['скрипт в svg', 'A3', (d) => fs.appendFileSync(svgFirst(d), '<script>alert(1)</script>')],
    ['нет лицензии', 'A4', (d) => fs.rmSync(path.join(d, 'LICENSE-TWEMOJI-GRAPHICS.txt'))],
  ];
  for (const [name, code, mutate] of muts) {
    const bad = copy(mutate);
    out.push({ name, code, ok: bad.some((b) => b.startsWith(`[${code}]`)), bad });
  }
  return out;
}

const words = (s) =>
  s
    .toLowerCase()
    .replaceAll('ё', 'е')
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);

async function runCases(overrides) {
  const bad = checkSet(EMOJI_DIR);
  const read = (f) => fs.readFileSync(path.join(EMOJI_DIR, 'data', f), 'utf8');
  installHarness({
    stubs: {
      './data/emoji-ru.json': `export default ${read('emoji-ru.json')};`,
      './data/emoji-synonyms-ru.json': `export default ${read('emoji-synonyms-ru.json')};`,
    },
    overrides,
  });
  const imp = (rel) => import(pathToFileURL(path.join(PKGS, 'chat/src', rel)).href);
  const { searchEmoji } = await imp('emoji/search.ts');
  const { EMOJI, synonymsByHex } = await imp('emoji/emojiData.ts');
  const conv = await imp('policies/emojiConvert.ts');

  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const chars = (q) => searchEmoji(q, 200).map((e) => e.char.replaceAll('️', ''));
  const has = (code, q, ...want) => {
    const got = chars(q);
    for (const w of want)
      if (!got.includes(w)) bad.push(`[${code}] поиск «${q}» не нашёл ${w} (нашёл ${got.length})`);
  };

  // [S1] поиск
  has('S1', 'сердце', '❤', '💙', '💚');
  has('S1', 'огонь', '🔥');
  has('S1', 'ок', '👌', '👍');
  has('S1', 'спасибо', '🙏');
  has('S1', 'смех', '😂', '🤣');
  has('S1', 'fire', '🔥');
  has('S1', 'смеётся', '😂'); // ё=е
  eq('S1', 'регистр', chars('Сердце'), chars('сердце'));
  eq('S1', 'пустой запрос', searchEmoji('   '), []);
  // «ок» не должен находить эмодзи, у которых нет слова, начинающегося с «ок» (подстрока внутри слова).
  const SHIROKO = EMOJI.filter((e) =>
    words([e.name, ...e.tags].join(' ')).some((w) => w.includes('ок') && !w.startsWith('ок')),
  );
  if (SHIROKO.length === 0)
    bad.push('[S1] в наборе нет слов с «ок» внутри — проверка подстроки вакуумна');
  let substrHits = 0; // вывод ограничен: большой JSON обрезается process.exit в Node 20
  for (const r of searchEmoji('ок', 500)) {
    const ws = words([r.name, ...r.tags, ...(synonymsByHex.get(r.hex) ?? [])].join(' '));
    if (!ws.some((w) => w.startsWith('ок')) && substrHits++ < 5)
      bad.push(`[S1] «ок» нашёл ${r.char} (${r.name}) только по подстроке`);
  }
  eq('S1', 'точное слово выше префикса', searchEmoji('ок', 5)[0] !== undefined, true);

  // [C1] конверсия
  const seg = (t) => conv.convertSystemEmoji(t).map((s) => [s.type, s.value]);
  eq('C1', 'эмодзи из набора', seg('😀'), [['emoji', '😀']]);
  eq('C1', 'текст вокруг', seg('a😀b'), [
    ['text', 'a'],
    ['emoji', '😀'],
    ['text', 'b'],
  ]);
  eq('C1', 'флаг остаётся текстом', seg('🇷🇺'), [['text', '🇷🇺']]);
  eq('C1', 'оттенок кожи остаётся текстом', seg('👍🏽'), [['text', '👍🏽']]);
  const fam = '\u{1F468}\u200D\u{1F469}\u200D\u{1F467}';
  eq('C1', 'ZWJ-семья остаётся текстом', seg(fam), [['text', fam]]);
  const fire = '\u2764\uFE0F\u200D\u{1F525}'; // оба символа в наборе, вместе — вне набора
  eq('C1', 'ZWJ-цепочка из символов набора остаётся текстом', seg(fire), [['text', fire]]);
  eq('C1', '© остаётся текстом', seg('©'), [['text', '©']]);
  eq('C1', 'FE0F-вариант', seg('❤️')[0]?.[0], 'emoji');
  eq('C1', 'FE0F-вариант даёт символ набора', seg('❤️'), [['emoji', '❤️']]);
  eq('C1', 'Emoji_Presentation без FE0F', seg('😀'), [['emoji', '😀']]);
  // WR-08 (решение 2026-12-12): по умолчанию текстовый символ без U+FE0F остаётся текстом,
  // даже если он есть в наборе. Наличие в наборе проверяется, иначе кейсы вакуумны.
  const { byChar } = await imp('emoji/emojiData.ts');
  for (const c of ['❤', '↗', '✔', '▶', '‼', '☺', '✉']) {
    if (!byChar.has(c)) bad.push(`[C1] ${c} нет в наборе: проверка «остаётся текстом» вакуумна`);
    eq('C1', `${c} без FE0F остаётся текстом`, seg(c), [['text', c]]);
    eq('C1', `${c} с FE0F становится эмодзи`, seg(`${c}\uFE0F`)[0]?.[0], 'emoji');
  }
  eq('C1', 'список с ✔ и стрелкой не меняется', seg('✔ готово ↗ далее'), [
    ['text', '✔ готово ↗ далее'],
  ]);
  eq('C1', 'текстовый ❤ рядом с явным 😀', seg('❤😀'), [
    ['text', '❤'],
    ['emoji', '😀'],
  ]);
  eq('C1', 'без эмодзи', seg('привет'), [['text', 'привет']]);

  // [C2] смайлики
  const emo = (t) => conv.emoticonAt(t)?.item.char ?? null;
  eq('C2', ':) в начале', emo(':)'), '🙂');
  eq('C2', ':) после пробела', emo('привет :)'), '🙂');
  eq('C2', ':-)', emo(':-)'), '🙂');
  eq('C2', '<3', conv.emoticonAt('мы <3')?.item.hex, '2764');
  eq('C2', ':) вплотную к слову', emo('a:)'), null);
  eq('C2', '8) не заменяется', emo('8)'), null);
  eq('C2', '1) не заменяется', emo('1)'), null);
  eq('C2', '1) после текста', emo('пункт 1)'), null);
  eq('C2', 'http:/ не заменяется', emo('http:/'), null);
  eq('C2', ':/ в начале не заменяется', emo(':/'), null);

  // [C3] окно «:название»
  eq('C3', ':ог', conv.shouldOpenColonSuggest(':ог'), true);
  eq('C3', 'после пробела', conv.shouldOpenColonSuggest('привет :ог'), true);
  eq('C3', '12:30', conv.shouldOpenColonSuggest('12:30'), false);
  eq('C3', 'http:', conv.shouldOpenColonSuggest('http:'), false);
  eq('C3', 'одна буква', conv.shouldOpenColonSuggest(':о'), false);
  eq('C3', 'вплотную к слову', conv.shouldOpenColonSuggest('a:ог'), false);

  // [R1] «Часто используемые»
  const { bumpRecent, RECENT_MAX } = await imp('policies/emojiRecent.ts');
  eq('R1', 'предел', RECENT_MAX, 24);
  eq('R1', 'пустой список', bumpRecent([], '😀'), ['😀']);
  eq('R1', 'встаёт первым', bumpRecent(['a', 'b'], 'c'), ['c', 'a', 'b']);
  eq('R1', 'без дубля, поднятие', bumpRecent(['a', 'b', 'c'], 'c'), ['c', 'a', 'b']);
  const many = Array.from({ length: 24 }, (_, i) => `e${i}`);
  const bumped = bumpRecent(many, 'new');
  eq('R1', 'обрезка до 24', bumped.length, 24);
  eq('R1', 'обрезка отбрасывает хвост', [bumped[0], bumped[23]], ['new', 'e22']);
  eq('R1', 'повтор в полном списке', bumpRecent(many, 'e5').length, 24);
  eq('R1', 'повтор в полном списке: хвост цел', bumpRecent(many, 'e5')[23], 'e23');
  return bad;
}

const MUTANTS = [
  {
    name: 'поиск подстрокой вместо префикса',
    file: REL_SEARCH,
    from: 'if (w.startsWith(token)) best = 1;',
    to: 'if (w.indexOf(token) >= 0) best = 1;',
    expect: 'S1',
  },
  {
    name: 'ё не нормализуется',
    file: REL_SEARCH,
    from: "return s.toLowerCase().replaceAll('ё', 'е');",
    to: 'return s.toLowerCase();',
    expect: 'S1',
  },
  {
    name: 'синонимы не участвуют в поиске',
    file: REL_SEARCH,
    from: '...(synonymsByHex.get(item.hex) ?? []).flatMap(words)',
    to: '...[]',
    expect: 'S1',
  },
  {
    name: 'в данные попал смайлик 8)',
    file: REL_DATA,
    from: 'export const EMOJI: readonly EmojiItem[] = emojiRaw as EmojiItem[];',
    to: "export const EMOJI: readonly EmojiItem[] = (emojiRaw as EmojiItem[]).map((e) =>\n  e.hex === '1f642' ? { ...e, emoticons: [...e.emoticons, '8)', '1)', ':/'] } : e,\n);",
    expect: 'C2',
  },
  {
    name: 'FE0F не нормализуется',
    file: REL_DATA,
    from: "return s.replaceAll('\\uFE0F', '');",
    to: 'return s;',
    expect: 'C1',
  },
  {
    name: 'конверсия заменяет флаг',
    file: REL_CONV,
    from: '    else pushText(m[0]);',
    to: '    else out.push({ type: "emoji", value: m[0], item: EMOJI[0] });',
    expect: 'C1',
  },
  {
    name: 'WR-08 возврат: текстовый символ без FE0F становится эмодзи',
    file: REL_CONV,
    from: '    const item = isExplicitEmoji(m[0]) ? byChar.get(normalizeEmojiChar(m[0])) : undefined;',
    to: '    const item = byChar.get(normalizeEmojiChar(m[0]));',
    expect: 'C1',
  },
  {
    name: 'WR-08: явный U+FE0F не учитывается',
    file: REL_CONV,
    from: "  return EMOJI_PRESENTATION.test(cluster) || cluster.includes('\\uFE0F');",
    to: '  return EMOJI_PRESENTATION.test(cluster);',
    expect: 'C1',
  },
  {
    name: 'WR-08: Emoji_Presentation не учитывается',
    file: REL_CONV,
    from: "  return EMOJI_PRESENTATION.test(cluster) || cluster.includes('\\uFE0F');",
    to: "  return cluster.includes('\\uFE0F');",
    expect: 'C1',
  },
  {
    name: 'ZWJ-цепочка разрезается',
    file: REL_CONV,
    from: '(?:\\u200D\\p{Extended_Pictographic}(?:\\uFE0F|[\\u{1F3FB}-\\u{1F3FF}])*)*/gu;',
    to: '/gu;',
    expect: 'C1',
  },
  {
    name: 'оттенок кожи отрезается от символа',
    file: REL_CONV,
    from: '\\p{Extended_Pictographic}(?:\\uFE0F|[\\u{1F3FB}-\\u{1F3FF}])*(?:\\u200D',
    to: '\\p{Extended_Pictographic}(?:\\uFE0F)*(?:\\u200D',
    expect: 'C1',
  },
  {
    name: 'перестановка: смайлик применяется до проверки начала/пробела',
    file: REL_CONV,
    edits: [
      [
        "    if (before === '' || /\\s$/u.test(before)) return { item: e.item, length: e.text.length };",
        "    return { item: e.item, length: e.text.length };\n    if (before === '' || /\\s$/u.test(before)) return null;",
      ],
    ],
    expect: 'C2',
  },
  {
    name: 'окно «:» открывается и на одной букве',
    file: REL_CONV,
    from: '(\\p{L}{2,})$/u',
    to: '(\\p{L}{1,})$/u',
    expect: 'C3',
  },
  {
    name: 'окно «:» открывается вплотную к слову',
    file: REL_CONV,
    from: '/(^|\\s):(\\p{L}{2,})$/u',
    to: '/:(\\p{L}{2,})$/u',
    expect: 'C3',
  },
  {
    name: 'bumpRecent не убирает дубль',
    file: REL_RECENT,
    from: '...list.filter((c) => c !== char)',
    to: '...list',
    expect: 'R1',
  },
  {
    name: 'bumpRecent не обрезает',
    file: REL_RECENT,
    from: '.slice(0, max)',
    to: '',
    expect: 'R1',
  },
  {
    name: 'перестановка: обрезка до вставки',
    file: REL_RECENT,
    from: 'return [char, ...list.filter((c) => c !== char)].slice(0, max);',
    to: 'return [char, ...list.slice(0, max).filter((c) => c !== char)];',
    expect: 'R1',
  },
];

if (process.argv.includes('--selftest') && !process.env.RUNE_HARNESS_CHILD) {
  const files = fileMutants();
  let missed = 0;
  for (const f of files) {
    console.log(
      `${TAG} мутант набора «${f.name}»: ${f.ok ? 'обнаружен' : 'НЕ ОБНАРУЖЕН'} [${f.code}]`,
    );
    if (!f.ok) {
      missed++;
      console.error(`${TAG}   нарушения: ${JSON.stringify(f.bad)}`);
    }
  }
  if (missed > 0) process.exit(1);
}
await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
