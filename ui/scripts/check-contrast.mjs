#!/usr/bin/env node
// [check-contrast] Постоянный CI-гейт WCAG AA-контраста (Phase 30, план 01, D-01; Phase 41.11, план 03).
//
// Читает ЕДИНСТВЕННЫЙ файл — packages/design/src/styles/_tokens.scss — и делает две независимые вещи.
//
// (1) Каноническая таблица: 51 пара (foreground token / background token / порог) × 2 темы =
//     102 проверки за прогон на «голых» фонах. Формула контраста WCAG 2.x реализована с нуля:
//     в проекте нет npm-зависимости для WCAG-математики. Порог 4.5:1 — обычный текст
//     (45 пар, включая приглушённые --tr-warning-muted-text и --tr-danger-muted-text на четырёх
//     фонах). Порог 3.0:1 — документированное исключение для --tr-text-tertiary (роль
//     «плейсхолдеры/мета/счётчики», не основной текст — 6 пар).
//
// (2) R1 — композит. Чип рисуется не на голом фоне, а на полупрозрачной подложке *-soft, поэтому
//     контраст текста чипа меряется на КОМПОЗИТЕ: source-over round(fg*alpha + bg*(1-alpha)) по
//     каналам в закодированном sRGB (так рисует браузер), затем те же relativeLuminance и
//     contrastRatio. Набор фонов — шесть: --tr-bg, --tr-surface, --tr-surface-raised,
//     --tr-surface-sunken, --tr-row-hover, --tr-group. Набор тонов — все пять мягких
//     (accent, success, warning, danger, info) в варианте active (*-text на *-soft) плюс
//     warning и danger в варианте muted (*-muted-text на *-muted-soft):
//     (5 + 2) x 6 фонов x 2 темы = 60 + 24 = 84 композитные проверки за прогон
//     (60 active + 24 muted). Порог — COMPOSITE_MIN = 4.6: запас D-29 над 4.5 (R1/D-15), чтобы
//     округление канала не уводило значение под границу. Требование порядка «muted тише
//     active» снято (D-15): различие внутри пары несёт нецветовая обводка (план 09, D-16),
//     цвет его не гарантирует.
//
// (3) R2: альфа *-muted-soft не больше MAX_ALPHA_RATIO (0.65) от альфы активного *-soft.
//
// (4) R3 (план 41.11-09, D-16, WCAG 1.4.11): рамка приглушённого чипа --tr-warning-muted-border /
//     --tr-danger-muted-border видна на подложке — её контраст к КОМПОЗИТУ *-muted-soft поверх
//     каждого из шести фонов не ниже BORDER_MIN = 3.0: 2 тона x 6 фонов x 2 темы = 24 ячейки.
//     Рамка рисуется внутри чипа поверх его же подложки, поэтому фоном рамки служит композит, а
//     не голый фон строки. Отсутствие токена рамки — нарушение, не пропуск.
//     Различие внутри пары «ожидающий / действующий» несут три независимых механизма: F3 в
//     check-device-status-labels (флаги muted), F6 там же (рамка и её forced-colors-ветка) и R2
//     здесь (потолок альфы); R3 охраняет видимость самой рамки.
//
// ГРАНИЦА ОХВАТА (D-33): --tr-row-selected (rgba) в набор фонов НЕ входит и остаётся ВНЕ
// ПЕРИМЕТРА этого гейта — чип поверх выбранной строки здесь не измеряется; остаточный риск
// закрывается ручной проверкой (план 41.11-11), а не молчанием. Остальные rgba/hsl-токены
// (--tr-focus-ring, --tr-danger-ring, --tr-overlay) в таблицу и в композит тоже не входят.
// --tr-text-disabled не входит — WCAG 1.4.3 исключает неактивные UI-элементы.
//
// (5) R5 (Фаза 56, DSN-04): ДС Link, packages/link-design/src/styles/tokens.scss. Текст пяти тонов
//     событий и статусов и мелкий серый текст события на четырёх фонах (лента, полоса, наведение,
//     подсветка перехода) во всех направлениях и темах: 6 x 4 x 6 = 144 проверки, порог 4.5.
//
// Zero-dependency: только node:fs/node:path/node:url.
//
// Usage: node scripts/check-contrast.mjs [--tokens=<путь к копии _tokens.scss>] | --selftest [--dump-mutants=<каталог>]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const UI_ROOT = path.resolve(__dirname, '..');

// Порог R1 на композите подложки: 4.6 = запас D-29 над 4.5 (R1/D-15), чтобы округление
// канала (≈0.02) не уводило значение под границу. До quick 261121-heg (INT-19) здесь
// стояло 4.5, и заявленный запас гейтом не держался.
const COMPOSITE_MIN = 4.6;
// Потолок альфы приглушённой подложки относительно активной (R2, D-17).
const MAX_ALPHA_RATIO = 0.65;
// Порог R3: нетекстовый контраст рамки к композиту подложки (WCAG 1.4.11).
const BORDER_MIN = 3.0;
const EPS = 1e-9;

function readFileSafe(filePath) {
  try {
    return fs.readFileSync(filePath, 'utf8');
  } catch {
    return null;
  }
}

function relPath(filePath) {
  return path.relative(UI_ROOT, filePath);
}

// ── Theme-block extraction (brace-depth counting — defensive against future nesting) ───
function extractThemeBlock(content, themeMarker) {
  const markerIdx = content.indexOf(themeMarker);
  if (markerIdx === -1) return null;
  const openIdx = content.indexOf('{', markerIdx);
  if (openIdx === -1) return null;
  let depth = 0;
  let i = openIdx;
  for (; i < content.length; i++) {
    if (content[i] === '{') depth++;
    else if (content[i] === '}') {
      depth--;
      if (depth === 0) break;
    }
  }
  return content.slice(openIdx + 1, i);
}

const TOKEN_DEF_RE = /(--tr-[a-z0-9-]+)\s*:\s*([^;]+);/g;

function parseTokenBlock(blockText) {
  const map = new Map();
  if (blockText == null) return map;
  for (const m of blockText.matchAll(TOKEN_DEF_RE)) {
    map.set(m[1], m[2].trim());
  }
  return map;
}

// ── WCAG 2.x relative luminance + contrast ratio, from scratch ─────────────────────────
const HEX6_RE = /^#[0-9a-fA-F]{6}$/;

function hexToRgb(hex) {
  const n = Number.parseInt(hex.slice(1), 16);
  return { r: (n >> 16) & 255, g: (n >> 8) & 255, b: n & 255 };
}

function srgbChannelToLinear(c) {
  const cs = c / 255;
  return cs <= 0.03928 ? cs / 12.92 : ((cs + 0.055) / 1.055) ** 2.4;
}

function relativeLuminance({ r, g, b }) {
  const R = srgbChannelToLinear(r);
  const G = srgbChannelToLinear(g);
  const B = srgbChannelToLinear(b);
  return 0.2126 * R + 0.7152 * G + 0.0722 * B;
}

function contrastRatio(hexA, hexB) {
  const lA = relativeLuminance(hexToRgb(hexA));
  const lB = relativeLuminance(hexToRgb(hexB));
  const lighter = Math.max(lA, lB);
  const darker = Math.min(lA, lB);
  return (lighter + 0.05) / (darker + 0.05);
}

function rgbToHex({ r, g, b }) {
  return `#${[r, g, b].map((c) => c.toString(16).padStart(2, '0')).join('')}`;
}

// Source-over композит fg(alpha) поверх непрозрачного bgHex: round(fg*alpha + bg*(1-alpha))
// на канал в закодированном sRGB. Округление до целого канала — осознанно (так рисует
// браузер); оно сдвигает контраст до ≈0.02, что значимо у границы 4.5 (D-14).
function alphaComposite({ r, g, b }, alpha, bgHex) {
  const bg = hexToRgb(bgHex);
  const mix = (f, k) => Math.round(f * alpha + k * (1 - alpha));
  return { r: mix(r, bg.r), g: mix(g, bg.g), b: mix(b, bg.b) };
}

// ── Canonical pair table (51 pairs) — hardcoded, no CLI parameters ─────────────────────
const BG_6 = [
  '--tr-bg',
  '--tr-surface',
  '--tr-surface-raised',
  '--tr-surface-sunken',
  '--tr-row-hover',
  '--tr-group',
];
const BG_4 = ['--tr-bg', '--tr-surface', '--tr-surface-raised', '--tr-surface-sunken'];
const ON_ACCENT_BGS = ['--tr-accent', '--tr-danger', '--tr-success', '--tr-warning', '--tr-info'];

const PAIRS = [
  ...BG_6.map((bg) => ({ fg: '--tr-text-primary', bg, threshold: 4.5 })),
  ...BG_6.map((bg) => ({ fg: '--tr-text-secondary', bg, threshold: 4.5 })),
  ...BG_4.map((bg) => ({ fg: '--tr-accent-text', bg, threshold: 4.5 })),
  ...BG_4.map((bg) => ({ fg: '--tr-success-text', bg, threshold: 4.5 })),
  ...BG_4.map((bg) => ({ fg: '--tr-warning-text', bg, threshold: 4.5 })),
  ...BG_4.map((bg) => ({ fg: '--tr-danger-text', bg, threshold: 4.5 })),
  ...BG_4.map((bg) => ({ fg: '--tr-warning-muted-text', bg, threshold: 4.5 })),
  ...BG_4.map((bg) => ({ fg: '--tr-danger-muted-text', bg, threshold: 4.5 })),
  ...BG_4.map((bg) => ({ fg: '--tr-info-text', bg, threshold: 4.5 })),
  ...ON_ACCENT_BGS.map((bg) => ({ fg: '--tr-on-accent', bg, threshold: 4.5 })),
  ...BG_6.map((bg) => ({ fg: '--tr-text-tertiary', bg, threshold: 3.0 })),
];

const RGBA_RE = /^rgba\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*([0-9.]+)\s*\)$/;

// Композитные тона (D-33): все пять мягких. variants — active всегда, muted у warning/danger.
const COMPOSITE_TONES = [
  { name: 'accent', active: ['--tr-accent-text', '--tr-accent-soft'] },
  { name: 'success', active: ['--tr-success-text', '--tr-success-soft'] },
  {
    name: 'warning',
    active: ['--tr-warning-text', '--tr-warning-soft'],
    muted: ['--tr-warning-muted-text', '--tr-warning-muted-soft'],
  },
  {
    name: 'danger',
    active: ['--tr-danger-text', '--tr-danger-soft'],
    muted: ['--tr-danger-muted-text', '--tr-danger-muted-soft'],
  },
  { name: 'info', active: ['--tr-info-text', '--tr-info-soft'] },
];

// Пары альф для R2 (muted не плотнее 0.65 от active).
const MUTED_TONES = [
  {
    name: 'warning',
    mutedSoft: '--tr-warning-muted-soft',
    activeSoft: '--tr-warning-soft',
    border: '--tr-warning-muted-border',
  },
  {
    name: 'danger',
    mutedSoft: '--tr-danger-muted-soft',
    activeSoft: '--tr-danger-soft',
    border: '--tr-danger-muted-border',
  },
];

// Возвращает список строк-нарушений для содержимого _tokens.scss (без побочных эффектов).
// stats (необязательный) получает: compositeCells, minComposite (+ где).
function checkTokens(content, stats = {}) {
  const violations = [];
  stats.compositeCells = 0;
  stats.minComposite = Infinity;
  stats.minWhere = '';
  stats.borderCells = 0;
  stats.minBorder = Infinity;
  stats.minBorderWhere = '';
  stats.inactiveCells = 0;
  stats.minInactive = Infinity;
  stats.minInactiveWhere = '';
  const themeBlocks = {
    light: extractThemeBlock(content, "[data-theme='light']"),
    dark: extractThemeBlock(content, "[data-theme='dark']"),
  };

  for (const theme of ['light', 'dark']) {
    const map = parseTokenBlock(themeBlocks[theme]);
    for (const pair of PAIRS) {
      const fgValue = map.get(pair.fg);
      const bgValue = map.get(pair.bg);

      if (fgValue == null || bgValue == null) {
        const missing = fgValue == null ? pair.fg : pair.bg;
        violations.push(
          `${theme} ${pair.fg} on ${pair.bg}: token ${missing} not found in _tokens.scss`,
        );
        continue;
      }

      if (!HEX6_RE.test(fgValue) || !HEX6_RE.test(bgValue)) {
        violations.push(
          `${theme} ${pair.fg} on ${pair.bg}: non-hex value not supported by contrast checker`,
        );
        continue;
      }

      const ratio = contrastRatio(fgValue, bgValue);
      if (ratio < pair.threshold) {
        violations.push(
          `${theme} ${pair.fg} on ${pair.bg}: ratio ${ratio.toFixed(2)} < threshold ${pair.threshold}`,
        );
      }
    }

    // R1: контраст текста чипа на КОМПОЗИТЕ подложки поверх каждого из шести фонов.
    for (const t of COMPOSITE_TONES) {
      for (const variant of ['active', 'muted']) {
        const pair = t[variant];
        if (!pair) continue;
        const [textTok, softTok] = pair;
        const textHex = map.get(textTok);
        const softM = RGBA_RE.exec(map.get(softTok) ?? '');
        if (textHex == null || !HEX6_RE.test(textHex) || !softM) {
          violations.push(
            `${theme} R1 composite ${t.name} ${variant}: token ${textTok} not found or not hex, or ${softTok} not found or not rgba()`,
          );
          continue;
        }
        const fg = { r: Number(softM[1]), g: Number(softM[2]), b: Number(softM[3]) };
        const alpha = Number.parseFloat(softM[4]);
        for (const bgTok of BG_6) {
          const bgHex = map.get(bgTok);
          if (bgHex == null || !HEX6_RE.test(bgHex)) {
            violations.push(
              `${theme} R1 composite ${t.name} ${variant} over ${bgTok}: background token not found or not hex`,
            );
            continue;
          }
          const comp = rgbToHex(alphaComposite(fg, alpha, bgHex));
          const ratio = contrastRatio(textHex, comp);
          stats.compositeCells++;
          if (ratio < stats.minComposite) {
            stats.minComposite = ratio;
            stats.minWhere = `${theme} ${t.name} ${variant} over ${bgTok}`;
          }
          if (ratio < COMPOSITE_MIN) {
            violations.push(
              `${theme} R1 composite ${t.name} ${variant} over ${bgTok} (${textTok} on ${softTok}): ratio ${ratio.toFixed(2)} < ${COMPOSITE_MIN}`,
            );
          }
        }
      }
    }

    // R4 (D-23): неактивная строка — композит --tr-text-primary с альфой --tr-row-inactive-opacity
    // поверх каждого из шести фонов. Токен лежит в :root вне тем, поэтому читается из всего файла;
    // отсутствие токена — нарушение, не пропуск.
    {
      const opM = /--tr-row-inactive-opacity:\s*([0-9.]+)\s*;/.exec(content);
      const textHex = map.get('--tr-text-primary');
      if (!opM) {
        violations.push(
          `${theme} R4 inactive row: токен --tr-row-inactive-opacity отсутствует в _tokens.scss`,
        );
      } else if (textHex == null || !HEX6_RE.test(textHex)) {
        violations.push(`${theme} R4 inactive row: token --tr-text-primary not found or not hex`);
      } else {
        const alpha = Number.parseFloat(opM[1]);
        const fg = hexToRgb(textHex);
        for (const bgTok of BG_6) {
          const bgHex = map.get(bgTok);
          if (bgHex == null || !HEX6_RE.test(bgHex)) {
            violations.push(
              `${theme} R4 inactive row over ${bgTok}: background token not found or not hex`,
            );
            continue;
          }
          const comp = rgbToHex(alphaComposite(fg, alpha, bgHex));
          // Текст на фоне: композит текста — это «передний план», фон остаётся тем же.
          const ratio = contrastRatio(comp, bgHex);
          stats.inactiveCells++;
          if (ratio < stats.minInactive) {
            stats.minInactive = ratio;
            stats.minInactiveWhere = `${theme} over ${bgTok}`;
          }
          if (ratio < COMPOSITE_MIN) {
            violations.push(
              `${theme} R4 inactive row over ${bgTok} (--tr-text-primary at opacity ${alpha}): ratio ${ratio.toFixed(2)} < ${COMPOSITE_MIN}`,
            );
          }
        }
      }
    }

    // R2: альфа приглушённой подложки не больше MAX_ALPHA_RATIO от активной.
    for (const t of MUTED_TONES) {
      const mutedSoft = RGBA_RE.exec(map.get(t.mutedSoft) ?? '');
      const activeSoft = RGBA_RE.exec(map.get(t.activeSoft) ?? '');
      if (!mutedSoft || !activeSoft) {
        violations.push(
          `${theme} R2 ${t.mutedSoft}: token ${t.mutedSoft} or ${t.activeSoft} not found or not rgba()`,
        );
      } else {
        const mutedA = Number.parseFloat(mutedSoft[4]);
        const activeA = Number.parseFloat(activeSoft[4]);
        if (!(activeA > 0) || mutedA > MAX_ALPHA_RATIO * activeA + EPS) {
          violations.push(
            `${theme} R2 ${t.mutedSoft} alpha ${mutedA} vs ${t.activeSoft} alpha ${activeA}: ratio must be <= ${MAX_ALPHA_RATIO}`,
          );
        }
      }

      // R3: рамка приглушённого чипа к композиту его подложки поверх каждого из шести фонов.
      const borderHex = map.get(t.border);
      if (borderHex == null || !HEX6_RE.test(borderHex) || !mutedSoft) {
        violations.push(
          `${theme} R3 border ${t.name}: token ${t.border} not found or not hex, or ${t.mutedSoft} not rgba()`,
        );
        continue;
      }
      const fg = { r: Number(mutedSoft[1]), g: Number(mutedSoft[2]), b: Number(mutedSoft[3]) };
      const alpha = Number.parseFloat(mutedSoft[4]);
      for (const bgTok of BG_6) {
        const bgHex = map.get(bgTok);
        if (bgHex == null || !HEX6_RE.test(bgHex)) {
          violations.push(
            `${theme} R3 border ${t.name} over ${bgTok}: background token not found or not hex`,
          );
          continue;
        }
        const comp = rgbToHex(alphaComposite(fg, alpha, bgHex));
        const ratio = contrastRatio(borderHex, comp);
        stats.borderCells++;
        if (ratio < stats.minBorder) {
          stats.minBorder = ratio;
          stats.minBorderWhere = `${theme} ${t.name} over ${bgTok}`;
        }
        if (ratio < BORDER_MIN) {
          violations.push(
            `${theme} R3 border ${t.name} over ${bgTok} (${t.border} on composite of ${t.mutedSoft}): ratio ${ratio.toFixed(2)} < ${BORDER_MIN}`,
          );
        }
      }
    }
  }
  return violations;
}

// ── R5: тона событий и статусов ДС Link ────────────────────────────────────────────────
const LK_TOKENS_PATH = path.join(
  UI_ROOT,
  '..',
  'packages',
  'link-design',
  'src',
  'styles',
  'tokens.scss',
);
const LK_TONES = [
  '--lk-info-text',
  '--lk-warning-text',
  '--lk-success-text',
  '--lk-danger-text',
  '--lk-text-2',
  '--lk-text-3',
];
const LK_BGS = ['--lk-bg', '--lk-surface', '--lk-sunken', '--lk-accent-soft'];
const LK_MIN = 4.5;

function checkLkTones(content, stats = {}) {
  const violations = [];
  stats.lkCells = 0;
  stats.minLk = Infinity;
  stats.minLkWhere = '';
  const rules = [...content.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({
    dir: /\[data-dir='(\w)'\]/.exec(m[1])?.[1],
    theme: /\[data-theme='(\w+)'\]/.exec(m[1])?.[1],
    decls: [...m[2].matchAll(/(--lk-[a-z0-9-]+)\s*:\s*([^;]+);/g)],
  }));
  for (const dir of ['A', 'B', 'V']) {
    for (const theme of ['light', 'dark']) {
      const map = new Map();
      for (const r of rules)
        if ((!r.dir || r.dir === dir) && (!r.theme || r.theme === theme))
          for (const d of r.decls) map.set(d[1], d[2].trim());
      for (const fg of LK_TONES)
        for (const bg of LK_BGS) {
          const where = `${dir}/${theme} R5 ${fg} on ${bg}`;
          const [f, b] = [map.get(fg) ?? '', map.get(bg) ?? ''];
          if (!HEX6_RE.test(f) || !HEX6_RE.test(b)) {
            violations.push(`${where}: token not found or not hex`);
            continue;
          }
          const ratio = contrastRatio(f, b);
          stats.lkCells++;
          if (ratio < stats.minLk) {
            stats.minLk = ratio;
            stats.minLkWhere = where;
          }
          if (ratio < LK_MIN)
            violations.push(`${where}: ratio ${ratio.toFixed(2)} < threshold ${LK_MIN}`);
        }
    }
  }
  return violations;
}

function report(violations, stats) {
  for (const v of violations) console.error(`[check-contrast] ${v}`);
  const minC = Number.isFinite(stats.minComposite) ? stats.minComposite.toFixed(2) : 'n/a';
  if (violations.length > 0) {
    console.error(
      `[check-contrast] FAIL — ${violations.length} нарушений (минимум композита ${minC}: ${stats.minWhere})`,
    );
    return 1;
  }
  console.error(
    `[check-contrast] PASS — 0 нарушений: 102 проверки таблицы + ${stats.compositeCells} композитных, минимум композита ${minC} (${stats.minWhere}); R3 рамка: ${stats.borderCells} ячеек, минимум ${stats.minBorder.toFixed(2)} (${stats.minBorderWhere}) >= ${BORDER_MIN}; R4 неактивная строка: ${stats.inactiveCells} ячеек, минимум ${stats.minInactive.toFixed(2)} (${stats.minInactiveWhere}) >= ${COMPOSITE_MIN}; R5 тона ДС Link: ${stats.lkCells} проверок, минимум ${stats.minLk.toFixed(2)} (${stats.minLkWhere}) >= ${LK_MIN}`,
  );
  return 0;
}

// ── Самотест: мутанты КОПИИ реального _tokens.scss; якорь обязан встречаться ровно один раз ──
// Якорь включает ЗНАЧЕНИЕ токена: правишь токен — обновляй якорь вместе с ним (D-26).
function mutate(content, anchor, replacement) {
  const count = content.split(anchor).length - 1;
  if (count !== 1) {
    console.error(
      `[check-contrast] selftest: якорь ${JSON.stringify(anchor)} встречается ${count} раз(а), ожидалось ровно 1 — обнови якорь вместе с токеном (D-26), а не ослабляй проверку`,
    );
    process.exit(1);
  }
  return content.replace(anchor, () => replacement);
}

function selftest(content, lkContent, dumpDir) {
  const real = [...checkTokens(content), ...checkLkTones(lkContent)];
  if (real.length > 0) {
    console.error('[check-contrast] selftest: реальные токены не проходят гейт:');
    for (const v of real) console.error(`  ${v}`);
    process.exit(1);
  }
  console.error('[check-contrast] selftest ok (контроль) немутированные токены — 0 нарушений');
  // Мутанты ПОРЧАТ композит (или другое правило) при сохранённом контрасте на голом фоне.
  // onlyBg: каждое композитное нарушение мутанта обязано называть именно этот фон.
  const mutants = [
    {
      name: '(b) светлый danger-muted-text низкоконтрастный',
      make: (c) =>
        mutate(c, '--tr-danger-muted-text: #af3737;', '--tr-danger-muted-text: #c8cfdb;'),
      expect: 'threshold 4.5',
    },
    {
      name: '(c) в тёмном блоке нет warning-muted-text',
      make: (c) => mutate(c, '  --tr-warning-muted-text: #d39e4f;\n', ''),
      expect: 'not found',
    },
    {
      name: '(d) альфа тёмного danger-muted-soft равна активной',
      make: (c) =>
        mutate(
          c,
          '--tr-danger-muted-soft: rgba(242, 101, 101, 0.08);',
          '--tr-danger-muted-soft: rgba(242, 101, 101, 0.16);',
        ),
      expect: 'R2',
    },
    {
      name: '(g) альфа тёмного warning-muted-soft = 0.7 от активной',
      make: (c) =>
        mutate(
          c,
          '--tr-warning-muted-soft: rgba(229, 161, 58, 0.08);',
          '--tr-warning-muted-soft: rgba(229, 161, 58, 0.112);',
        ),
      expect: 'R2',
    },
    {
      name: '(1) светлая тема: плотнее warning-soft — композит warning active падает',
      make: (c) =>
        mutate(
          c,
          '--tr-warning-soft: rgba(185, 114, 12, 0.14);',
          '--tr-warning-soft: rgba(185, 114, 12, 0.3);',
        ),
      expect: 'light R1 composite warning active over --tr-surface-sunken',
    },
    {
      name: '(2) тёмная тема: danger-muted-text возвращён к #e07171 (композит на row-hover ≈4.10)',
      make: (c) =>
        mutate(c, '--tr-danger-muted-text: #e37f7f;', '--tr-danger-muted-text: #e07171;'),
      expect: 'dark R1 composite danger muted over --tr-row-hover',
    },
    {
      name: '(3) светлая тема: тёмный --tr-group — краснеет только шестой фон',
      make: (c) =>
        // --tr-text-tertiary темнеет вместе с фоном, чтобы голая пара (порог 3.0) осталась зелёной
        mutate(
          mutate(c, '--tr-group: #e9edf5;', '--tr-group: #dde2ec;'),
          '--tr-text-tertiary: #7a849a;',
          '--tr-text-tertiary: #6a7488;',
        ),
      expect: 'over --tr-group',
      onlyBg: '--tr-group',
    },
    {
      name: '(4) D-33: светлый success-text возвращён к #0f7343 (композит ≈4.20 на sunken)',
      make: (c) => mutate(c, '--tr-success-text: #0e6c3f;', '--tr-success-text: #0f7343;'),
      expect: 'light R1 composite success active over --tr-surface-sunken',
    },
    {
      // INT-19: композит в полосе [4.5, 4.6) — прежний порог 4.5 его пропускал.
      name: '(8) D-29: светлый success-text #0e6d40 — композит ≈4.55 на sunken (полоса 4.5–4.6)',
      make: (c) => mutate(c, '--tr-success-text: #0e6c3f;', '--tr-success-text: #0e6d40;'),
      expect: 'light R1 composite success active over --tr-surface-sunken',
    },
    {
      name: '(5a) D-33: плотнее accent-soft — accent реально измеряется',
      make: (c) =>
        mutate(
          c,
          '--tr-accent-soft: rgba(43, 95, 217, 0.1);',
          '--tr-accent-soft: rgba(43, 95, 217, 0.4);',
        ),
      expect: 'light R1 composite accent active over',
    },
    {
      name: '(6) R3: светлая рамка warning-muted слита с композитом подложки (#e8d9bd)',
      make: (c) =>
        mutate(c, '--tr-warning-muted-border: #a8680b;', '--tr-warning-muted-border: #e8d9bd;'),
      expect: 'light R3 border warning over',
    },
    {
      name: '(7) R3: в тёмном блоке нет danger-muted-border — отсутствие токена не пропуск',
      make: (c) => mutate(c, '  --tr-danger-muted-border: #f26565;\n', ''),
      expect: 'dark R3 border danger: token --tr-danger-muted-border not found',
    },
    {
      name: '(5b) D-33: плотнее info-soft — info реально измеряется',
      make: (c) =>
        mutate(
          c,
          '--tr-info-soft: rgba(43, 95, 217, 0.1);',
          '--tr-info-soft: rgba(43, 95, 217, 0.4);',
        ),
      expect: 'light R1 composite info active over',
    },
    {
      name: '(R4) прозрачность неактивной строки 0.6 — композит текста падает под 4.6',
      make: (c) => mutate(c, '--tr-row-inactive-opacity: 0.65;', '--tr-row-inactive-opacity: 0.6;'),
      expect: 'R4 inactive row over',
    },
  ];
  let failed = 0;
  for (const [i, m] of mutants.entries()) {
    const mutated = m.make(content);
    if (dumpDir) fs.writeFileSync(path.join(dumpDir, `mutant-${i}.scss`), mutated);
    const v = checkTokens(mutated);
    const hit = v.filter((line) => line.includes(m.expect));
    let ok = hit.length > 0;
    if (ok && m.onlyBg) {
      const composite = v.filter((line) => line.includes('R1 composite'));
      ok = composite.length > 0 && composite.every((line) => line.includes(`over ${m.onlyBg} `));
    }
    if (!ok) {
      console.error(
        `[check-contrast] selftest FAIL ${m.name}: гейт не покраснел на «${m.expect}»${m.onlyBg ? ` (только ${m.onlyBg})` : ''}`,
      );
      failed++;
    } else {
      console.error(`[check-contrast] selftest ok ${m.name} → «${m.expect}»`);
    }
  }
  // R5: `--lk-success` (#1e7f4f) вместо success-text - ровно та ошибка, ради которой токен заведён.
  const lkMutants = [
    {
      name: '(R5) success-text = --lk-success',
      make: (c) => c.replaceAll('--lk-success-text: #186a41;', '--lk-success-text: #1e7f4f;'),
      expect: 'B/light R5 --lk-success-text on --lk-sunken: ratio',
    },
    {
      name: '(R5) токена info-text нет',
      make: (c) => c.replaceAll('  --lk-info-text: #7db0f5;\n', ''),
      expect: 'V/dark R5 --lk-info-text on --lk-bg: token not found',
    },
  ];
  for (const m of lkMutants) {
    const mutated = m.make(lkContent);
    if (mutated !== lkContent && checkLkTones(mutated).some((l) => l.includes(m.expect)))
      console.error(`[check-contrast] selftest ok ${m.name} → «${m.expect}»`);
    else {
      console.error(`[check-contrast] selftest FAIL ${m.name}: гейт не покраснел на «${m.expect}»`);
      failed++;
    }
  }
  if (failed > 0) process.exit(1);
  console.error(
    `[check-contrast] selftest PASS — ${mutants.length + lkMutants.length} мутантов поймано`,
  );
  process.exit(0);
}

function main() {
  const args = process.argv.slice(2);
  const tokensArg = args.find((a) => a.startsWith('--tokens='));
  const tokensScssPath = tokensArg
    ? path.resolve(tokensArg.slice('--tokens='.length))
    : path.join(UI_ROOT, '..', 'packages', 'design', 'src', 'styles', '_tokens.scss');
  const content = readFileSafe(tokensScssPath);
  if (content == null) {
    console.error(`[check-contrast] cannot read ${relPath(tokensScssPath)}`);
    process.exit(1);
  }
  const lkContent = readFileSafe(LK_TOKENS_PATH);
  if (lkContent == null) {
    console.error(`[check-contrast] cannot read ${relPath(LK_TOKENS_PATH)}`);
    process.exit(1);
  }
  if (args.includes('--selftest')) {
    const dump = args.find((a) => a.startsWith('--dump-mutants='));
    selftest(content, lkContent, dump ? path.resolve(dump.slice('--dump-mutants='.length)) : null);
  }
  const stats = {};
  const violations = [...checkTokens(content, stats), ...checkLkTones(lkContent, stats)];
  process.exit(report(violations, stats));
}

main();
