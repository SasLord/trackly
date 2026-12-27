#!/usr/bin/env node
// [check-lk-avatar] Гейт аватаров ДС Link (Phase 48, план 12, CHT-07, LNK-13).
//
// Поведение (стенд _rune-harness, настоящий packages/link-design/src/avatar.ts):
//   [A1] initials: «Иванов Иван Иванович» -> ИИ, «Петров П.П.» -> ПП, «Склад» -> С, «» -> ?;
//   [A2] roomLetter('  бухгалтерия') = Б, пустое -> ?;
//   [A3] avatarColorIndex детерминирован, в 1..AVATAR_COUNT, покрывает весь диапазон;
//   [A4] AVATAR_COUNT равен числу токенов --lk-avatar-N в tokens.scss и номера идут 1..N.
//   [A5] D-19: каждый --tr-avatar-N (packages/design) равен --lk-avatar-N во всех темах Link;
// Структура: [S1] три варианта значка в LinkMark.svelte, умолчание 3; [S2] нет {@html};
//   [S3] LkModal: initialFocus читается до запасного первого элемента FOCUSABLE;
//   [S4] Avatar: внутри .face инициалы, затем img.photo (alt="", object-fit: cover), кольцо
//        ::after только при .has-photo, кружок присутствия вне .face; .face обрезает и позиционирует;
//   [S5] D-12: человек круглый, комнаты и «для всех» по --lk-avatar-radius, Б и В без изменений;
//   [S6] фото читается только при photo, kind === 'person' и числовом id; photo по умолчанию true;
//        опоздавшая загрузка отбрасывается, прежнее фото привязано к id, сбой возвращает инициалы;
//   [S7] при 64 и 96 кружка присутствия нет; мелкая копия до 40, крупная выше.
// Ограничение: чистые функции и скан исходников, не рендер (проверка глазами в приложении).
//
// Usage: node scripts/check-lk-avatar.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, PKGS, SRC } from './_rune-harness.mjs';
import { stripComments } from './_strip.mjs';
import { pathToFileURL } from 'node:url';

const TAG = '[check-lk-avatar]';
const LD = path.join(PKGS, 'link-design/src');
const REL = '../../packages/link-design/src/avatar.ts';
const TR_TOKENS = '../../packages/design/src/styles/_tokens.scss';
const LK_TOKENS = '../../packages/link-design/src/styles/tokens.scss';
const AVATAR = '../../packages/link-design/src/Avatar.svelte';
const MODAL = '../../packages/link-design/src/LkModal.svelte';

/** Исходник без комментариев с наложенной мутацией; якорь обязан встречаться ровно раз. */
function read(rel, overrides) {
  const abs = path.join(SRC, rel);
  let src = fs.readFileSync(abs, 'utf8');
  for (const [from, to] of overrides[abs] ?? []) {
    const n = src.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${rel}: ${from}`);
    src = src.replace(from, () => to);
  }
  return stripComments(src);
}

/** Значения токенов «prefix-N» по номерам: Map(N -> [значения во всех блоках]). */
function avatarTokens(src, prefix) {
  const out = new Map();
  for (const m of src.matchAll(new RegExp(`${prefix}-(\\d+):\\s*([^;]+);`, 'g')))
    out.set(Number(m[1]), [...(out.get(Number(m[1])) ?? []), m[2].trim().toLowerCase()]);
  return out;
}

/** Структура Avatar.svelte: разметка, форма и условия фото. */
function avatarCases(src, bad) {
  const av = src.replace(/\s+/g, ' ');
  const need = (code, text) => {
    if (!av.includes(text)) bad.push(`[${code}] в Avatar нет «${text}»`);
  };
  /** Тело правила с точным селектором; правило обязано быть одно. */
  const rule = (code, sel) => {
    const css = av.slice(av.indexOf('<style>') + '<style>'.length);
    const found = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter((m) => m[1].trim() === sel);
    if (found.length !== 1) bad.push(`[${code}] правил «${sel}»: ${found.length}, нужно 1`);
    return found[0]?.[2] ?? '';
  };
  const has = (code, sel, decl) => {
    if (!rule(code, sel).includes(decl)) bad.push(`[${code}] у «${sel}» нет «${decl}»`);
  };

  const face = /<span class="face"([\s\S]*?)<\/span> \{#if kind === 'room'\}/.exec(av)?.[1] ?? '';
  const glyph = face.indexOf('<span class="glyph">');
  const img = face.indexOf('<img class="photo"');
  if (!(glyph > 0 && img > glyph)) bad.push('[S4] в .face нет .glyph, а за ним img.photo');
  if (face.includes('class="dot')) bad.push('[S4] кружок присутствия попал под маску .face');
  const tag = /<img [\s\S]*?\/>/.exec(face)?.[0] ?? '';
  for (const a of [
    '{src}',
    'alt=""',
    'draggable="false"',
    'decoding="async"',
    'onload=',
    'onerror=',
  ])
    if (!tag.includes(a)) bad.push(`[S4] у img.photo нет ${a}`);
  need('S4', 'class:has-photo={shown}');
  need('S4', "style:background={shown ? 'transparent' : `var(--lk-avatar-${idx})`}");
  need('S4', 'class:pending={src === pending}');
  has('S4', '.face', 'position: relative;');
  has('S4', '.face', 'overflow: hidden;');
  has('S4', '.photo', 'object-fit: cover;');
  has('S4', '.photo.pending', 'opacity: 0;');
  has('S4', '.has-photo .glyph', 'visibility: hidden;');
  has('S4', '.face.has-photo::after', 'box-shadow: inset 0 0 0 1px var(--lk-avatar-ring);');
  if (/\b(transition|animation)\b/.test(av)) bad.push('[S4] у аватара появилась анимация');

  has('S5', '.face', 'border-radius: 50%;');
  has(
    'S5',
    '.lk-avatar.room .face, .lk-avatar.everyone .face',
    'border-radius: var(--lk-avatar-radius);',
  );
  has(
    'S5',
    ['room', 'everyone']
      .flatMap((k) =>
        ['B', 'V'].map((d) => `:global(.lk-root[data-dir='${d}']) .lk-avatar.${k} .face`),
      )
      .join(', '),
    'border-radius: var(--lk-radius-md);',
  );

  const cond =
    /const urls = \$derived\( ?([^?]*?) \? photoOf\(id\) : null,? ?\);/.exec(av)?.[1] ?? '';
  const conds = cond.split('&&').map((c) => c.trim());
  for (const c of ['photo', "kind === 'person'", "typeof id === 'number'", 'photoOf'])
    if (!conds.includes(c)) bad.push(`[S6] до photoOf(id) нет условия ${c}: «${cond}»`);
  if (av.split('photoOf(').length !== 2) bad.push('[S6] photoOf вызывается не ровно один раз');
  need('S6', ' photo = true,');
  need('S6', 'urls && loaded && loaded.id === id ? loaded.src : null');
  need('S6', 'if (src === pending) loaded = { id, src };');
  need('S6', 'failed = { urls, src }; loaded = null;');
  need('S6', 'failed.urls === urls && failed.src === want');
  need('S6', 'if (loaded && !shown) loaded = null;');

  need('S7', '64: 0, 96: 0 } as const; const dot = $derived(DOT[size]);');
  need('S7', '$derived( dot && presence &&');
  need('S7', 'size <= 40 ? urls.small : urls.large');
}

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const mod = await import(pathToFileURL(path.join(LD, 'avatar.ts')).href);
  const bad = [];
  const eq = (code, name, got, want) => {
    if (got !== want)
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  eq('A1', 'три слова', mod.initials('Иванов Иван Иванович'), 'ИИ');
  eq('A1', 'с точками', mod.initials('Петров П.П.'), 'ПП');
  eq('A1', 'одно слово', mod.initials('Склад'), 'С');
  eq('A1', 'пусто', mod.initials(''), '?');
  eq('A1', 'пробелы', mod.initials('   '), '?');
  eq('A2', 'комната', mod.roomLetter('  бухгалтерия'), 'Б');
  eq('A2', 'комната пусто', mod.roomLetter(''), '?');
  const seen = new Set();
  for (let i = 0; i < 200; i++) {
    const a = mod.avatarColorIndex(i);
    const b = mod.avatarColorIndex(i);
    if (a !== b) bad.push(`[A3] недетерминирован для ${i}`);
    if (!(a >= 1 && a <= mod.AVATAR_COUNT)) bad.push(`[A3] вне диапазона: ${a}`);
    seen.add(a);
  }
  eq('A3', 'покрытие числовых id', seen.size, mod.AVATAR_COUNT);
  const sseen = new Set();
  for (const s of [
    'a',
    'b',
    'room-1',
    'room-2',
    'u-17',
    'u-18',
    'x',
    'yy',
    'zzz',
    'q1',
    'q2',
    'q3',
    'q4',
    'q5',
    'q6',
    'q7',
    'q8',
    'q9',
  ])
    sseen.add(mod.avatarColorIndex(s));
  if (sseen.size < 3) bad.push('[A3] строковые id почти не различаются');
  const tok = fs.readFileSync(path.join(LD, 'styles/tokens.scss'), 'utf8');
  const nums = new Set([...tok.matchAll(/--lk-avatar-(\d+):/g)].map((m) => Number(m[1])));
  eq('A4', 'число токенов', nums.size, mod.AVATAR_COUNT);
  for (let i = 1; i <= mod.AVATAR_COUNT; i++)
    if (!nums.has(i)) bad.push(`[A4] нет токена --lk-avatar-${i}`);
  const lk = avatarTokens(read(LK_TOKENS, overrides), '--lk-avatar');
  const tr = avatarTokens(read(TR_TOKENS, overrides), '--tr-avatar');
  eq('A5', 'число --tr-avatar-N', tr.size, 8);
  for (let i = 1; i <= 8; i++) {
    const all = [...(lk.get(i) ?? ['нет в Link']), ...(tr.get(i) ?? ['нет в Trackly'])];
    if (new Set(all).size !== 1) bad.push(`[A5] цвет ${i} расходится: ${all.join(', ')}`);
  }
  const modal = read(MODAL, overrides).replace(/\s+/g, ' ');
  if (
    !modal.includes(
      'const preferred = initialFocus ? dialogEl?.querySelector<HTMLElement>(initialFocus) : null; ' +
        'const first = preferred ?? dialogEl?.querySelector<HTMLElement>(FOCUSABLE);',
    )
  )
    bad.push('[S3] LkModal: initialFocus не читается до запасного FOCUSABLE');
  avatarCases(read(AVATAR, overrides), bad);
  const mark = fs.readFileSync(path.join(LD, 'LinkMark.svelte'), 'utf8');
  if (!/variant\s*=\s*3/.test(mark)) bad.push('[S1] значок по умолчанию не 3');
  for (const n of [1, 2])
    if (!new RegExp(`v === ${n}`).test(mark)) bad.push(`[S1] нет варианта ${n}`);
  if (!/mask=/.test(mark)) bad.push('[S1] нет маски значка 3');
  for (const f of fs.readdirSync(LD))
    if (/\.(svelte|ts)$/.test(f) && /\{@html/.test(fs.readFileSync(path.join(LD, f), 'utf8')))
      bad.push(`[S2] {@html} в ${f}`);
  return bad;
}

const MUTANTS = [
  {
    name: 'инициалы только первое слово',
    file: REL,
    from: 'if (glyphs.length === 2) break;',
    to: 'if (glyphs.length === 1) break;',
    expect: 'A1',
  },
  {
    name: 'пустое имя не «?»',
    file: REL,
    from: "return glyphs.length ? glyphs.join('') : '?';",
    to: "return glyphs.join('');",
    expect: 'A1',
  },
  {
    name: 'буква комнаты без заглавной',
    file: REL,
    from: "return firstGlyph((title ?? '').trim()) || '?';",
    to: "return (title ?? '').trim().slice(0, 1) || '?';",
    expect: 'A2',
  },
  {
    name: 'индекс цвета с нуля',
    file: REL,
    from: 'return (h % AVATAR_COUNT) + 1;',
    to: 'return h % AVATAR_COUNT;',
    expect: 'A3',
  },
  {
    name: 'число цветов расходится с токенами',
    file: REL,
    from: 'export const AVATAR_COUNT = 8;',
    to: 'export const AVATAR_COUNT = 6;',
    expect: 'A4',
  },
  {
    name: 'D-19: один цвет Trackly чужой',
    file: TR_TOKENS,
    from: '--tr-avatar-5: #5e6b1e;',
    to: '--tr-avatar-5: #5e6b1f;',
    expect: 'A5',
  },
  {
    name: 'LkModal не читает initialFocus',
    file: MODAL,
    from: 'preferred ?? dialogEl',
    to: 'dialogEl',
    expect: 'S3',
  },
  {
    name: 'D-12: круг у людей снят',
    file: AVATAR,
    from: 'height: 100%;\n    border-radius: 50%;',
    to: 'height: 100%;\n    border-radius: var(--lk-avatar-radius);',
    expect: 'S5',
  },
  {
    name: 'комнаты стали круглыми',
    file: AVATAR,
    from: 'border-radius: var(--lk-avatar-radius);',
    to: 'border-radius: 50%;',
    expect: 'S5',
  },
  {
    name: 'photo не проверяется',
    file: AVATAR,
    from: "photo && kind === 'person'",
    to: "kind === 'person'",
    expect: 'S6',
  },
  {
    name: 'фото по нечисловому id',
    file: AVATAR,
    from: "typeof id === 'number' && photoOf ?",
    to: 'photoOf ?',
    expect: 'S6',
  },
  {
    name: 'прежнее лицо остаётся при смене id',
    file: AVATAR,
    from: 'loaded && loaded.id === id ?',
    to: 'loaded ?',
    expect: 'S6',
  },
  {
    name: 'опоздавшая загрузка применяется',
    file: AVATAR,
    from: 'if (src === pending) loaded',
    to: 'loaded',
    expect: 'S6',
  },
  {
    name: 'кружок присутствия при 96',
    file: AVATAR,
    from: '96: 0 }',
    to: '96: 20 }',
    expect: 'S7',
  },
  {
    name: 'DSN-05: нет кольца у фото',
    file: AVATAR,
    from: 'inset 0 0 0 1px var(--lk-avatar-ring)',
    to: 'none',
    expect: 'S4',
  },
  {
    name: 'фото обходит обрезку',
    file: AVATAR,
    from: 'overflow: hidden;',
    to: '',
    expect: 'S4',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
