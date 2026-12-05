#!/usr/bin/env node
// [check-prototype] Гейт структуры, автономности и приватности HTML-прототипа Link (фаза 46).
//
// Что проверяет (идентификаторы правил стабильны: по ним selftest плана 46-02 проверяет,
// что мутант пойман НУЖНЫМ правилом):
//   V-01 автономность: нет внешних хостов, fetch/XHR/WebSocket/EventSource/Worker, import(),
//        @import, src/srcset/poster, <link href>, <use href> не на #id, module, iframe,
//        data:-картинок (иконки и эмодзи - только inline SVG/symbol)
//   V-02 валидность: дубли id, баланс тегов, `node --check` на склеенном inline-скрипте
//   V-03 достижимость: S-01..S-23 (index.html), R1-1..R1-4 (rubezh-1.html) в разметке И в SCREEN_MAP
//   V-04 обе темы: для каждого data-dir есть токены light и dark, есть переключатель темы;
//        index и rubezh-1 несут все три направления А/Б/В (поправка Рубежа 1)
//   V-05 ключевые строки поверхностей (только --final)
//   V-07 приватность, БЕЛЫЙ список: любое ФИО-подобное вне четырёх вымышленных (в т.ч. &nbsp;,
//        один инициал, капс), e-mail, IPv4, UNC, телефоны, ИНН/КПП/ОГРН-подобные числа, чужие
//        хосты (и в комментариях), PC-имена, профили C:\Users, /Users, /home - красные
//   V-08 слова UPD-05 в «О программе» и на S-19
//   V-09 контраст токенов обеих тем по порогам UI-SPEC §5.4
//   V-10 эмодзи как symbol + атрибуция (CC-BY 4.0 / MIT)
//   V-11 нет бинарей в prototype/, размер html <= 16 MiB
//   V-14 структура 46-APPROVAL.md (режим --approval)
//   V-15 покрытие токенов в дизайн-системе (режим --ds-coverage)
//
// КОНТРАКТ РАЗМЕТКИ (интерфейс для планов 03-14; исполнители читают его, а не угадывают):
//   1. Секции: `<!-- @section: NAME -->` ... `<!-- @endsection: NAME -->`. Имена: tokens,
//      tokens-trackly (только index.html), icons, emoji-twemoji, emoji-fluent, emoji-meta,
//      mocks, pult, screens, about, script.
//   2. Экраны: атрибут `data-screen="S-NN"` (index.html) или `data-screen="R1-N"` (rubezh-1.html)
//      на поверхности ИЛИ в строке шаблона внутри script; массив `SCREEN_MAP` с элементами
//      вида `{id:'S-NN', ...}`.
//   3. Темы: блоки токенов с селекторами `.lk-root[data-dir="X"][data-theme="light"]{...}` и
//      `[data-theme="dark"]`; общие токены (семантика, аватары, overlay) - в блоках
//      `.lk-root[data-theme="light"]` / `.lk-root[data-theme="dark"]` без data-dir.
//      Переключатель темы - любой элемент с `data-action="set-theme"`.
//   4. Эмодзи: `<symbol id="tw-<hex>">` и/или `<symbol id="fl-<hex>">`; атрибуция в комментарии:
//      «CC-BY 4.0» и «jdecked/twemoji» для tw, «MIT» и «fluentui-emoji» для fl.
//   5. Якоря экранов в хэше - только `#s-NN`, `#r1-N`.
//
// Режимы:
//   node scripts/check-prototype.mjs [файлы...]        полный прогон V-01..V-11 по файлам
//   node scripts/check-prototype.mjs [--all]           все *.html из каталога прототипа
//   node scripts/check-prototype.mjs --final           то же + V-03/V-04/V-05/V-10 как hard
//   node scripts/check-prototype.mjs --privacy [файлы] только V-07, принимает .md; без файлов -
//        prototype/ (html, md) + 46-APPROVAL.md и 46-LINK-DESIGN-SYSTEM.md рядом с ним
//   node scripts/check-prototype.mjs --contrast        только V-09 + таблица запасов
//   node scripts/check-prototype.mjs --ds-coverage F.md   V-15
//   node scripts/check-prototype.mjs --approval F.md      V-14 (sha256 против F.md/../prototype/)
//   node scripts/check-prototype.mjs --selftest        чистая база + мутанты (плана 46-02)
//   --dir=ПУТЬ переопределяет каталог прототипа (фаза архивирована - указать новый путь).
//   --allow-missing: отсутствие каталога/файлов прототипа - PASS; без флага - FAIL (WR-02).
//   Режимы (--privacy/--contrast/--ds-coverage/--approval) взаимоисключающие; значение флага -
//   всё после первого «=».
// Exit: 0 - чисто, 1 - нарушения (в т.ч. нет прототипа), 2 - ошибка использования.
//
// Формулы яркости/контраста скопированы из ui/scripts/check-contrast.mjs (WCAG 2.x); сам скрипт
// ничего оттуда не загружает. Каркас (stripComments, walk, report, exit) - как в
// scripts/check-link-no-channel-words.mjs.
//
// Zero-dependency: node:fs, node:os, node:path, node:url, node:child_process, node:crypto. Node 20.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const REPO_ROOT = path.resolve(__dirname, '..');
const TAG = '[check-prototype]';
const PHASE_DIR = path.join(REPO_ROOT, '.planning', 'phases', '46-link-design-gate');
const PROTO_DIR = path.join(PHASE_DIR, 'prototype');

const MAX_HTML_BYTES = 16 * 1024 * 1024;
const WARN_HTML_BYTES = 2 * 1024 * 1024;
const BINARY_EXT = new Set([
  '.png', '.jpg', '.jpeg', '.gif', '.webp', '.woff', '.woff2', '.ttf', '.ico', '.mp3', '.wav',
]);

// ---------- константы белых списков и ключевых строк ----------

/** Разрешённые вымышленные ФИО (V-07). */
export const ALLOWED_PEOPLE = ['Иванов И.И.', 'Петров П.П.', 'Сидорова А.В.', 'Кузнецов Д.О.'];
/** Разрешённые названия комнат (V-07, секция mocks). */
export const ALLOWED_ROOMS = ['Отдел снабжения', 'Склад — смена'];
/** Прочие допустимые фразы в «…» внутри секции mocks; расширять только осознанной правкой. */
export const MOCK_QUOTED_ALLOW = [];
/** Хосты, допустимые в V-07 (в html V-01 строже: только w3.org и trackly.example.local). */
const ALLOWED_HOSTS_PRIVACY = [
  'www.w3.org', 'w3.org', 'trackly.example.local', 'github.com', 'claude.ai', 'claude.com',
];
const ALLOWED_HOSTS_V01 = ['www.w3.org', 'trackly.example.local'];
const ALLOWED_PC = 'PC-EXAMPLE-01';
const ALLOWED_WEBVIEW = '131.0.2903.70';
const ALLOWED_USER_DIR = 'ivanov';

/** Дословные строки UI-SPEC §15 для index.html (V-05, только --final). */
export const KEY_STRINGS_INDEX = [
  'Информация о сообщении', 'Новые сообщения', 'Пока не было связи', 'Режим расследования включён',
  'История правок', 'Подключиться заново?', 'Скопировать диагностику',
  'Выберите беседу слева или начните новую', 'Бесед пока нет', 'Не отправлено',
  'Сообщение удалено', 'Закреплено', 'Прочитано', 'Показывать уведомления', 'Уведомления Link',
  'Скрывать через 6 секунд', 'Оставлять до закрытия', 'Сертификат сервера изменился',
  'Нет связи с сервером · переподключение…', 'Вход отозван администратором',
  'Пользователь отключён. Диалог доступен только для чтения.',
  'Комната в архиве. Писать в неё нельзя, история сохранена.',
  'Вас исключили из комнаты. Новые сообщения не приходят.',
  'Только просмотр · режим расследования', 'Удалить навсегда', 'Назначить Создателя',
  'Это чужая беседа.', 'Таких эмодзи нет', 'Ничего не найдено',
  'Отпустите, чтобы прикрепить файлы', 'Без названия комнату не создать',
  'К последним сообщениям', 'Trackly Link',
];
/** Ключевые строки для rubezh-1.html. */
export const KEY_STRINGS_RUBEZH = ['Направление', 'Логотип', 'Эмодзи'];

/** Токены текста ленты: на сайдбаре с инвертированной полярностью проверяются через --lk-side-text*. */
const SIDE_TEXT_FG = new Set(['--lk-text', '--lk-text-2', '--lk-text-3']);

/** Пороги контраста UI-SPEC §5.4. fg: токен или литерал-hex; opt - только если токен объявлен цветом. */
export const CONTRAST_PAIRS = [
  { fg: '--lk-text', bgs: ['--lk-bg', '--lk-side'], opt: ['--lk-own'], min: 7 },
  { fg: '--lk-text-2', bgs: ['--lk-bg', '--lk-side', '--lk-sunken'], opt: [], min: 4.5 },
  {
    fg: '--lk-text-3',
    bgs: ['--lk-bg', '--lk-side', '--lk-sunken', '--lk-surface', '--lk-mention-soft', '--lk-accent-soft'],
    opt: ['--lk-own'],
    min: 4.5,
  },
  { fg: '--lk-side-text', bgs: ['--lk-side', '--lk-side-hover', '--lk-side-selected'], opt: [], min: 7 },
  { fg: '--lk-side-text-2', bgs: ['--lk-side', '--lk-side-hover', '--lk-side-selected'], opt: [], min: 4.5 },
  { fg: '--lk-on-accent', bgs: ['--lk-accent', '--lk-accent-hover'], opt: [], min: 4.5 },
  { fg: '--lk-accent-text', bgs: ['--lk-bg', '--lk-accent-soft'], opt: ['--lk-own'], min: 4.5 },
  { fg: '--lk-focus', bgs: ['--lk-bg'], opt: [], min: 3 },
  { fg: '--lk-accent', bgs: ['--lk-bg'], opt: [], min: 3 },
  { fg: '--lk-border-strong', bgs: ['--lk-bg', '--lk-sunken'], opt: [], min: 3 },
  { fg: '--lk-danger-text', bgs: ['--lk-bg', '--lk-danger-soft'], opt: [], min: 4.5 },
  { fg: '--lk-warning-text', bgs: ['--lk-warning-soft'], opt: [], min: 4.5 },
  { fg: '--lk-warning', bgs: ['--lk-bg', '--lk-side'], opt: [], min: 3 },
  { fg: '--lk-on-danger', bgs: ['--lk-danger'], opt: [], min: 4.5, optionalFg: true },
  {
    fgHex: '#ffffff',
    fgLabel: 'белые инициалы',
    bgs: [1, 2, 3, 4, 5, 6, 7, 8].map((n) => `--lk-avatar-${n}`),
    opt: [],
    min: 4.5,
  },
];

// ---------- общие помощники ----------

const blankText = (s) => s.replace(/[^\n]/g, ' ');

// ---------- разбор HTML на области (CR-01) ----------
// Комментарий - понятие языка области: `<!-- -->` только в разметке, `/* */` в <style> и
// <script>, `//` только в <script>. Строки (и шаблонные строки с `${}`), регулярные выражения
// JS и значения атрибутов - не комментарии. Регэксп по всему файлу этого не различал:
// `url(//host)` и `accept="*/*"` прятали код от V-01. Незакрытый комментарий НЕ снимается
// (строже: всё, что за ним, остаётся видимым гейту).

const JS_REGEX_PREV = new Set(['', '(', ',', '=', ':', '[', '!', '&', '|', '?', '{', '}', ';', '+', '-', '*', '%', '<', '>', '~', '^']);
const JS_REGEX_KEYWORDS = new Set([
  'return', 'typeof', 'instanceof', 'in', 'of', 'new', 'delete', 'void', 'throw', 'case', 'do', 'else',
  'yield', 'await',
]);
const isIdent = (c) => /[A-Za-z0-9_$]/.test(c);

function skipQuoted(src, i, e, q) {
  for (let j = i + 1; j < e; j++) {
    const c = src[j];
    if (c === '\\') j++;
    else if (c === q) return j + 1;
    else if (c === '\n' && q !== '`') return j; // незакрытая строка обрывается на переводе строки
  }
  return e;
}

/** Литерал RegExp с позиции `/`; -1, если это не литерал (перевод строки до закрывающего `/`). */
function skipJsRegex(src, i, e) {
  let cls = false;
  for (let j = i + 1; j < e; j++) {
    const c = src[j];
    if (c === '\n') return -1;
    if (c === '\\') j++;
    else if (cls) {
      if (c === ']') cls = false;
    } else if (c === '[') cls = true;
    else if (c === '/') {
      let k = j + 1;
      while (k < e && /[a-z]/i.test(src[k])) k++;
      return k;
    }
  }
  return -1;
}

function scanJs(src, s, e, blanks, data) {
  const tpl = []; // глубина `{` в момент входа в `${` шаблонной строки
  let depth = 0;
  let inTpl = false;
  let seg = 0; // начало текущего куска текста шаблонной строки
  let prev = '';
  let prevWord = '';
  let i = s;
  while (i < e) {
    const c = src[i];
    if (inTpl) {
      if (c === '\\') i += 2;
      else if (c === '`') {
        data.push([seg, i + 1]);
        inTpl = false;
        prev = 'a';
        prevWord = '';
        i++;
      } else if (c === '$' && src[i + 1] === '{') {
        data.push([seg, i]);
        tpl.push(depth++);
        inTpl = false;
        prev = '{';
        prevWord = '';
        i += 2;
      } else i++;
      continue;
    }
    if (c === ' ' || c === '\t' || c === '\n' || c === '\r') {
      i++;
      continue;
    }
    if (c === '/' && src[i + 1] === '/') {
      const nl = src.indexOf('\n', i);
      const end = nl === -1 || nl > e ? e : nl;
      blanks.push([i, end]);
      i = end;
      continue;
    }
    if (c === '/' && src[i + 1] === '*') {
      const close = src.indexOf('*/', i + 2);
      if (close !== -1 && close + 2 <= e) {
        blanks.push([i, close + 2]);
        i = close + 2;
      } else i += 2;
      continue;
    }
    if (c === '/') {
      const k = JS_REGEX_PREV.has(prev) || JS_REGEX_KEYWORDS.has(prevWord) ? skipJsRegex(src, i, e) : -1;
      if (k !== -1) {
        data.push([i, k]);
        i = k;
        prev = 'a';
      } else {
        i++;
        prev = '/';
      }
      prevWord = '';
      continue;
    }
    if (c === '"' || c === "'") {
      const k = skipQuoted(src, i, e, c);
      data.push([i, k]);
      i = k;
      prev = 'a';
      prevWord = '';
      continue;
    }
    if (c === '`') {
      inTpl = true;
      seg = i;
      i++;
      continue;
    }
    if (isIdent(c)) {
      let k = i + 1;
      while (k < e && isIdent(src[k])) k++;
      prevWord = src.slice(i, k);
      prev = 'a';
      i = k;
      continue;
    }
    if (c === '{') depth++;
    else if (c === '}') {
      depth--;
      if (tpl.length && tpl[tpl.length - 1] === depth) {
        tpl.pop();
        inTpl = true;
        seg = i;
        i++;
        continue;
      }
    }
    prev = c;
    prevWord = '';
    i++;
  }
}

function scanCss(src, s, e, blanks) {
  let i = s;
  while (i < e) {
    const c = src[i];
    if (c === '"' || c === "'") i = skipQuoted(src, i, e, c);
    else if (c === '/' && src[i + 1] === '*') {
      const close = src.indexOf('*/', i + 2);
      if (close !== -1 && close + 2 <= e) {
        blanks.push([i, close + 2]);
        i = close + 2;
      } else i += 2;
    } else i++;
  }
}

/**
 * Области HTML: { blanks: [[от, до)] комментариев, data: [[от, до)] строк/шаблонов/регэкспов JS,
 * scripts/styles: [{ start, end, attrs }] тел }.
 * Тело <script>/<style> кончается на первом `</script`/`</style` - как у HTML-парсера,
 * даже внутри строки JS.
 */
export function scanHtml(src) {
  const blanks = [];
  const data = [];
  const scripts = [];
  const styles = [];
  const tagRe = /<([a-zA-Z][^\s/>]*)((?:"[^"]*"|'[^']*'|[^'">])*)>/y;
  const n = src.length;
  let i = 0;
  while (i < n) {
    const lt = src.indexOf('<', i);
    if (lt === -1) break;
    if (src.startsWith('<!--', lt)) {
      const end = src.indexOf('-->', lt + 4);
      if (end === -1) break; // незакрытый комментарий не снимаем
      blanks.push([lt, end + 3]);
      i = end + 3;
      continue;
    }
    tagRe.lastIndex = lt;
    const m = tagRe.exec(src);
    if (!m) {
      i = lt + 1;
      continue;
    }
    i = lt + m[0].length;
    const tag = m[1].toLowerCase();
    if (tag !== 'script' && tag !== 'style') continue;
    const closeRe = new RegExp(`</${tag}(?=[\\s/>])`, 'gi');
    closeRe.lastIndex = i;
    const c = closeRe.exec(src);
    const end = c ? c.index : n;
    if (tag === 'script') {
      scripts.push({ start: i, end, attrs: m[2] });
      scanJs(src, i, end, blanks, data);
    } else {
      styles.push({ start: i, end, attrs: m[2] });
      scanCss(src, i, end, blanks);
    }
    i = end;
  }
  return { blanks, data, scripts, styles };
}

/**
 * Код JS гасится, строки, шаблоны и комментарии остаются: для правил, которые путают
 * обращение к свойству `obj.ru` с хостом.
 */
function blankJsCode(src) {
  const { blanks, data, scripts } = scanHtml(src);
  const keep = [...blanks, ...data].sort((a, b) => a[0] - b[0]);
  const chars = src.split('');
  for (const sc of scripts) {
    let at = sc.start;
    for (const [a, b] of keep) {
      if (b <= at || a >= sc.end) continue;
      for (let k = at; k < Math.min(a, sc.end); k++) if (chars[k] !== '\n') chars[k] = ' ';
      at = Math.max(at, b);
    }
    for (let k = at; k < sc.end; k++) if (chars[k] !== '\n') chars[k] = ' ';
  }
  return chars.join('');
}

/** Снимает комментарии по правилам их области (см. scanHtml) с сохранением длины и строк. */
export function stripComments(src) {
  const { blanks } = scanHtml(src);
  if (!blanks.length) return src;
  blanks.sort((a, b) => a[0] - b[0]);
  const parts = [];
  let at = 0;
  for (const [s, e] of blanks) {
    if (s < at) continue;
    parts.push(src.slice(at, s), blankText(src.slice(s, e)));
    at = e;
  }
  parts.push(src.slice(at));
  return parts.join('');
}

/** Границы секции по маркерам в сыром тексте: { start, end, closed } либо null. */
export function sectionRange(src, name) {
  const esc = name.replace(/[-/\\^$*+?.()|[\]{}]/g, '\\$&');
  const open = new RegExp(`<!--\\s*@section:\\s*${esc}\\s*-->`).exec(src);
  if (!open) return null;
  const start = open.index + open[0].length;
  const rest = src.slice(start);
  const close = new RegExp(`<!--\\s*@endsection:\\s*${esc}\\s*-->`).exec(rest);
  if (!close) return { start, end: src.length, closed: false };
  return { start, end: start + close.index, closed: true };
}

function lineOf(text, idx) {
  let n = 1;
  for (let i = 0; i < idx && i < text.length; i++) if (text.charCodeAt(i) === 10) n++;
  return n;
}

const mkHit = (file, text, idx, rule, msg, level = 'error') => ({
  file,
  line: lineOf(text, idx),
  rule,
  msg,
  level,
});

function kindOf(file) {
  const b = path.basename(file).toLowerCase();
  if (b.startsWith('index')) return 'index';
  if (b.startsWith('rubezh')) return 'rubezh';
  return 'other';
}

function matchBracket(text, openIdx) {
  const open = text[openIdx];
  const close = open === '[' ? ']' : open === '{' ? '}' : ')';
  let depth = 0;
  let q = null;
  for (let i = openIdx; i < text.length; i++) {
    const c = text[i];
    if (q) {
      if (c === '\\') i++;
      else if (c === q) q = null;
      continue;
    }
    if (c === '"' || c === "'" || c === '`') q = c;
    else if (c === open) depth++;
    else if (c === close && --depth === 0) return i;
  }
  return -1;
}

// ---------- V-01 ----------

const V01_PATTERNS = [
  { re: /@import\b/g, msg: '@import запрещён' },
  { re: /\bfetch\s*\(/g, msg: 'fetch() запрещён' },
  { re: /\bXMLHttpRequest\b/g, msg: 'XMLHttpRequest запрещён' },
  { re: /\bWebSocket\s*\(/g, msg: 'WebSocket() запрещён' },
  { re: /\bsendBeacon\b/g, msg: 'sendBeacon запрещён' },
  { re: /<link\b[^>]*\brel\s*=\s*["']?stylesheet/gi, msg: 'внешний stylesheet запрещён' },
  { re: /<script\b[^>]*\bsrc\s*=/gi, msg: '<script src> запрещён' },
  { re: /\btype\s*=\s*["']module["']/gi, msg: 'type="module" запрещён' },
  { re: /<(?:iframe|object|embed|base)\b/gi, msg: 'iframe/object/embed/base запрещены' },
  { re: /<img\b[^>]*\bsrc\s*=\s*["']https?:/gi, msg: 'внешняя картинка запрещена' },
  { re: /url\(\s*["']?https?:/gi, msg: 'url(http…) запрещён' },
  { re: /url\(\s*["']?data:/gi, msg: 'url(data:…) запрещён: иконки и эмодзи только inline SVG/symbol' },
  { re: /\b(?:src|href|xlink:href)\s*=\s*["']data:/gi, msg: 'data:-URI запрещён: только inline SVG/symbol' },
  { re: /\b(?:src|href|action)\s*=\s*["']\/\//gi, msg: 'протокол-относительная ссылка запрещена' },
  { re: /url\(\s*["']?\/\//gi, msg: 'url(//…) запрещён' },
  // WR-05: любой src/srcset/poster тянет ресурс (в т.ч. относительный путь рядом с html)
  { re: /(?<![\w-])(?:src|srcset|poster)\s*=/gi, msg: 'src/srcset/poster запрещены: ресурсы только inline' },
  { re: /<(?:use|image|feimage)\b[^>]*?\s(?:xlink:)?href\s*=\s*(?:\\?["'])?(?![#\\"'])/gi, msg: '<use>/<image> href не на #id запрещён' },
  { re: /<link\b[^>]*\bhref\s*=/gi, msg: '<link href> запрещён' },
  { re: /\bimport\s*\(/g, msg: 'import() запрещён' },
  { re: /\bEventSource\b/g, msg: 'EventSource запрещён' },
  { re: /\b(?:Shared)?Worker\s*\(|\bserviceWorker\b/g, msg: 'Worker/serviceWorker запрещены' },
];

function checkV01(stripped, file) {
  const hits = [];
  for (const p of V01_PATTERNS) {
    for (const m of stripped.matchAll(p.re)) hits.push(mkHit(file, stripped, m.index, 'V-01', p.msg));
  }
  for (const m of stripped.matchAll(/https?:\/\/([a-z0-9][a-z0-9.-]*)/gi)) {
    const host = m[1].toLowerCase().replace(/\.+$/, '');
    if (!ALLOWED_HOSTS_V01.includes(host)) {
      hits.push(mkHit(file, stripped, m.index, 'V-01', `внешний хост «${host}» запрещён`));
    }
  }
  return hits;
}

// ---------- V-02 ----------

const VOID_TAGS = new Set([
  'meta', 'link', 'br', 'hr', 'img', 'input', 'source', 'area', 'base', 'col', 'embed', 'param',
  'track', 'wbr',
]);
const OPTIONAL_CLOSE = new Set([
  'p', 'li', 'dt', 'dd', 'tr', 'td', 'th', 'thead', 'tbody', 'tfoot', 'option', 'colgroup',
]);

function blankBlocks(src) {
  return src.replace(/(<(script|style)\b[^>]*>)([\s\S]*?)(<\/\2\s*>)/gi, (m, o, _t, body, c) =>
    o + blankText(body) + c,
  );
}

/** Тела настоящих <script> (по scanHtml): `<script>` в комментарии или строке JS - не скрипт (IN-03). */
function inlineScripts(src) {
  const out = [];
  for (const sc of scanHtml(src).scripts) {
    const attrs = sc.attrs;
    if (/\bsrc\s*=/i.test(attrs)) continue;
    const t = /\btype\s*=\s*["']([^"']+)["']/i.exec(attrs);
    if (t && !/^(?:text|application)\/(?:javascript|ecmascript)$/i.test(t[1])) continue;
    out.push(src.slice(sc.start, sc.end));
  }
  return out;
}

function checkV02(src, stripped, file) {
  const hits = [];
  const blanked = blankBlocks(stripped);

  // дубли id (tw-/fl- ведёт V-10)
  const seen = new Map();
  for (const m of blanked.matchAll(/\sid\s*=\s*(?:"([^"]+)"|'([^']+)')/g)) {
    const id = m[1] ?? m[2];
    if (/^(?:tw|fl)-/.test(id)) continue;
    if (seen.has(id)) hits.push(mkHit(file, blanked, m.index, 'V-02', `дубль id="${id}"`));
    else seen.set(id, m.index);
  }

  // баланс тегов
  const stack = [];
  const tagRe = /<(\/?)([a-zA-Z][a-zA-Z0-9:-]*)((?:"[^"]*"|'[^']*'|[^'">])*)>/g;
  for (const m of blanked.matchAll(tagRe)) {
    const name = m[2].toLowerCase();
    if (VOID_TAGS.has(name) || OPTIONAL_CLOSE.has(name)) continue;
    if (m[1] === '') {
      if (/\/\s*$/.test(m[3])) continue;
      stack.push({ name, idx: m.index });
      continue;
    }
    const at = stack.map((s) => s.name).lastIndexOf(name);
    if (at === -1) {
      hits.push(mkHit(file, blanked, m.index, 'V-02', `лишний закрывающий тег </${name}>`));
      continue;
    }
    while (stack.length - 1 > at) {
      const s = stack.pop();
      hits.push(mkHit(file, blanked, s.idx, 'V-02', `тег <${s.name}> не закрыт`));
    }
    stack.pop();
  }
  for (const s of stack) hits.push(mkHit(file, blanked, s.idx, 'V-02', `тег <${s.name}> не закрыт`));

  // парность маркеров секций
  for (const m of src.matchAll(/<!--\s*@section:\s*([A-Za-z0-9-]+)\s*-->/g)) {
    const r = sectionRange(src, m[1]);
    if (r && !r.closed) hits.push(mkHit(file, src, m.index, 'V-02', `секция «${m[1]}» без @endsection`));
  }

  // синтаксис inline-скрипта
  const js = inlineScripts(src).join('\n;\n');
  if (js.trim()) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'check-proto-'));
    try {
      const f = path.join(dir, 'inline.js');
      fs.writeFileSync(f, js);
      const r = spawnSync(process.execPath, ['--check', f], { encoding: 'utf8' });
      if (r.status !== 0) {
        const first = (r.stderr || '').split('\n').filter(Boolean).slice(0, 4).join(' | ');
        hits.push({ file, line: 1, rule: 'V-02', msg: `синтаксис inline-скрипта: ${first}`, level: 'error' });
      }
    } finally {
      fs.rmSync(dir, { recursive: true, force: true });
    }
  }
  return hits;
}

// ---------- V-03 ----------

export function expectedScreens(kind) {
  if (kind === 'index') return Array.from({ length: 23 }, (_, i) => `S-${String(i + 1).padStart(2, '0')}`);
  if (kind === 'rubezh') return ['R1-1', 'R1-2', 'R1-3', 'R1-4'];
  return [];
}

/**
 * id из ОБЪЯВЛЕНИЯ `SCREEN_MAP = [...]` (не из первого упоминания имени: строка или чужой
 * массив перед ним подменяли карту, WR-05). { ids, decls } либо null, если объявления нет.
 */
function screenMapIds(stripped) {
  const decls = [...stripped.matchAll(/(?<![.\w$])SCREEN_MAP\s*=(?!=)\s*\[/g)];
  if (!decls.length) return null;
  const open = decls[0].index + decls[0][0].length - 1;
  const close = matchBracket(stripped, open);
  const body = stripped.slice(open, close === -1 ? stripped.length : close);
  return { ids: [...body.matchAll(/["']?\bid["']?\s*:\s*(['"])([^'"]+)\1/g)].map((m) => m[2]), decls: decls.length };
}

function blankStyles(text) {
  let out = text;
  for (const st of scanHtml(text).styles) out = out.slice(0, st.start) + blankText(out.slice(st.start, st.end)) + out.slice(st.end);
  return out;
}

function checkV03(stripped, file, kind, final) {
  const hits = [];
  const expected = expectedScreens(kind);
  if (!expected.length) return hits;
  const level = final ? 'error' : 'warn';
  const map = screenMapIds(stripped);
  const mapIds = map ? map.ids : null;
  if (map && map.decls > 1) {
    hits.push({ file, line: 1, rule: 'V-03', msg: `SCREEN_MAP объявлен ${map.decls} раз(а), нужен один`, level: 'error' });
  }
  // data-screen в CSS (`[data-screen=…]` или тело <style>) - селектор, а не поверхность (WR-05)
  const noCss = blankStyles(stripped);
  if (mapIds) {
    const seen = new Set();
    for (const id of mapIds) {
      if (seen.has(id)) hits.push({ file, line: 1, rule: 'V-03', msg: `дубль id «${id}» в SCREEN_MAP`, level: 'error' });
      seen.add(id);
    }
  }
  let missing = 0;
  for (const id of expected) {
    const inMarkup = new RegExp(`(?<!\\[)data-screen=\\\\?["']${id}\\\\?["']`).test(noCss);
    const inMap = mapIds ? mapIds.includes(id) : false;
    if (!inMarkup) {
      missing++;
      hits.push({ file, line: 1, rule: 'V-03', msg: `нет data-screen="${id}"`, level });
    }
    if (!inMap) {
      missing++;
      hits.push({ file, line: 1, rule: 'V-03', msg: `нет {id:'${id}'} в SCREEN_MAP`, level });
    }
  }
  if (missing && !final) {
    // оставляем по одному предупреждению на файл, чтобы не шуметь
    return [
      ...hits.filter((h) => h.level === 'error'),
      { file, line: 1, rule: 'V-03', msg: `экранов не хватает: ${missing} признаков (не --final)`, level: 'warn' },
    ];
  }
  return hits;
}

// ---------- токены, V-04, V-09 ----------

const DIR_NORM = { A: 'A', 'А': 'A', B: 'B', 'Б': 'B', V: 'V', 'В': 'V' };

export function parseTokenBlocks(stripped) {
  const dirs = new Map(); // dir -> { light: Map, dark: Map }
  const common = { light: new Map(), dark: new Map() };
  const firstIdx = { v: -1 };
  // Линейный разбор блоков `селектор{тело}` (регэксп `[^{}]*\{` квадратичен на больших спрайтах эмодзи).
  const blocks = [];
  for (let pos = 0; ; ) {
    const o = stripped.indexOf('{', pos);
    if (o === -1) break;
    const c = stripped.indexOf('}', o + 1);
    if (c === -1) break;
    const nextOpen = stripped.indexOf('{', o + 1);
    if (nextOpen !== -1 && nextOpen < c) {
      pos = o + 1;
      continue;
    }
    blocks.push({ index: pos, 1: stripped.slice(pos, o), 2: stripped.slice(o + 1, c) });
    pos = c + 1;
  }
  for (const m of blocks) {
    for (const part of m[1].split(',')) {
      const d = /\.lk-root\[data-dir=["']([^"']+)["']\]\[data-theme=["'](light|dark)["']\]\s*$/.exec(part);
      const c = d ? null : /\.lk-root\[data-theme=["'](light|dark)["']\]\s*$/.exec(part);
      if (!d && !c) continue;
      let target;
      if (d) {
        if (!dirs.has(d[1])) dirs.set(d[1], { light: new Map(), dark: new Map() });
        target = dirs.get(d[1])[d[2]];
      } else target = common[c[1]];
      if (firstIdx.v === -1) firstIdx.v = m.index;
      for (const t of m[2].matchAll(/(--lk-[a-z0-9-]+)\s*:\s*([^;]+?)\s*(?:;|$)/g)) target.set(t[1], t[2]);
    }
  }
  return { dirs, common, firstIdx: firstIdx.v };
}

function checkV04(stripped, file, kind, final) {
  const hits = [];
  const { dirs, firstIdx } = parseTokenBlocks(stripped);
  const softLevel = final ? 'error' : 'warn';
  const at = firstIdx === -1 ? 0 : firstIdx;
  if (dirs.size === 0) {
    if (kind === 'index' || kind === 'rubezh') {
      hits.push({ file, line: 1, rule: 'V-04', msg: 'нет блоков токенов .lk-root[data-dir][data-theme]', level: softLevel });
    }
    return hits;
  }
  for (const [dir, th] of dirs) {
    if (!th.light.size) hits.push(mkHit(file, stripped, at, 'V-04', `у направления «${dir}» нет токенов светлой темы`));
    if (!th.dark.size) hits.push(mkHit(file, stripped, at, 'V-04', `у направления «${dir}» нет токенов тёмной темы`));
  }
  // Поправка Рубежа 1 (46-APPROVAL.md): все три направления переключаются в «Настройках»,
  // поэтому и index.html, и rubezh-1.html обязаны нести токены А/Б/В в обеих темах.
  if (kind === 'index' || kind === 'rubezh') {
    const have = new Set([...dirs.keys()].map((d) => DIR_NORM[d] ?? d));
    for (const need of ['A', 'B', 'V']) {
      if (!have.has(need)) {
        hits.push(mkHit(file, stripped, at, 'V-04', `нет направления «${need}» (А/Б/В)`, softLevel));
      }
    }
  }
  if (!/\bdata-action\s*=\s*\\?["']set-theme\\?["']/.test(stripped)) {
    hits.push(mkHit(file, stripped, at, 'V-04', 'нет переключателя темы data-action="set-theme"', softLevel));
  }
  return hits;
}

// WCAG 2.x: формулы из ui/scripts/check-contrast.mjs.
function parseColor(v, map, depth = 0) {
  if (v == null) return null;
  const s = String(v).trim();
  const ref = /^var\(\s*(--lk-[a-z0-9-]+)\s*(?:,[^)]*)?\)$/i.exec(s);
  if (ref) return depth < 4 ? parseColor(map.get(ref[1]), map, depth + 1) : null;
  let m = /^#([0-9a-f]{3})$/i.exec(s);
  if (m) {
    const [r, g, b] = m[1].split('').map((c) => Number.parseInt(c + c, 16));
    return { r, g, b };
  }
  m = /^#([0-9a-f]{6})$/i.exec(s);
  if (m) {
    const n = Number.parseInt(m[1], 16);
    return { r: (n >> 16) & 255, g: (n >> 8) & 255, b: n & 255 };
  }
  return null;
}
const toLinear = (c) => {
  const cs = c / 255;
  return cs <= 0.03928 ? cs / 12.92 : ((cs + 0.055) / 1.055) ** 2.4;
};
const luminance = ({ r, g, b }) => 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
export function contrastRatio(a, b) {
  const la = luminance(a);
  const lb = luminance(b);
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}

export function checkContrast(stripped, file, final) {
  const hits = [];
  const margins = new Map();
  const { dirs, common, firstIdx } = parseTokenBlocks(stripped);
  const at = firstIdx === -1 ? 0 : firstIdx;
  const seenMissing = new Set();
  const missing = (key, msg) => {
    if (seenMissing.has(key)) return;
    seenMissing.add(key);
    hits.push(mkHit(file, stripped, at, 'V-09', msg, final ? 'error' : 'warn'));
  };
  for (const [dir, th] of dirs) {
    for (const theme of ['light', 'dark']) {
      const map = new Map([...common[theme], ...th[theme]]);
      for (const pair of CONTRAST_PAIRS) {
        const label = pair.fg ?? pair.fgLabel;
        let fg;
        if (pair.fgHex) fg = parseColor(pair.fgHex, map);
        else {
          if (pair.optionalFg && !map.has(pair.fg)) continue;
          if (!map.has(pair.fg)) {
            missing(`${dir}/${theme}/${pair.fg}`, `${dir} ${theme}: токен ${pair.fg} не объявлен`);
            continue;
          }
          fg = parseColor(map.get(pair.fg), map);
          if (!fg) {
            hits.push(mkHit(file, stripped, at, 'V-09', `${dir} ${theme}: ${pair.fg} не цвет (${map.get(pair.fg)})`));
            continue;
          }
        }
        const eval1 = (bgTok, optional) => {
          if (!map.has(bgTok)) {
            if (!optional) missing(`${dir}/${theme}/${bgTok}`, `${dir} ${theme}: токен ${bgTok} не объявлен`);
            return;
          }
          const bg = parseColor(map.get(bgTok), map);
          if (!bg) {
            if (!optional) hits.push(mkHit(file, stripped, at, 'V-09', `${dir} ${theme}: ${bgTok} не цвет (${map.get(bgTok)})`));
            return;
          }
          // Сайдбар с инвертированной полярностью (направление В, светлая тема: тёмный сайдбар
          // при светлой ленте): текст на нём - это --lk-side-text*, их покрывают отдельные пары.
          if (bgTok === '--lk-side' && SIDE_TEXT_FG.has(pair.fg)) {
            const page = parseColor(map.get('--lk-bg'), map);
            if (page && luminance(bg) < 0.18 && luminance(page) > 0.18) return;
          }
          const ratio = contrastRatio(fg, bg);
          const key = `${label} на ${bgTok}`;
          const cur = margins.get(key);
          if (!cur || ratio - pair.min < cur.margin) {
            margins.set(key, { ratio, min: pair.min, margin: ratio - pair.min, where: `${dir} ${theme}` });
          }
          if (ratio < pair.min) {
            hits.push(
              mkHit(file, stripped, at, 'V-09', `${dir} ${theme}: ${label} на ${bgTok}: ${ratio.toFixed(2)} < ${pair.min}`),
            );
          }
        };
        for (const b of pair.bgs) eval1(b, false);
        for (const b of pair.opt) eval1(b, true);
      }
    }
  }
  return { hits, margins };
}

// ---------- V-05, V-08, V-10 ----------

function checkV05(stripped, file, kind, final) {
  if (!final) return [];
  const list = kind === 'index' ? KEY_STRINGS_INDEX : kind === 'rubezh' ? KEY_STRINGS_RUBEZH : [];
  return list
    .filter((s) => !stripped.includes(s))
    .map((s) => ({ file, line: 1, rule: 'V-05', msg: `нет ключевой строки «${s}»`, level: 'error' }));
}

const V08_RE = /канал|стабильн|тестов|beta|\btest\b/gi;

function checkV08(src, stripped, file) {
  const hits = [];
  const scan = (text, offset, what) => {
    for (const m of text.matchAll(V08_RE)) {
      hits.push(mkHit(file, stripped, offset + m.index, 'V-08', `слово «${m[0]}» запрещено в ${what} (UPD-05)`));
    }
  };
  const about = sectionRange(src, 'about');
  if (about) scan(stripped.slice(about.start, about.end), about.start, '«О программе»');
  const re = /data-screen=\\?["']S-19\\?["']/g;
  for (const m of stripped.matchAll(re)) {
    const from = m.index + m[0].length;
    const next = stripped.indexOf('data-screen=', from);
    const to = Math.min(next === -1 ? stripped.length : next, from + 8000);
    scan(stripped.slice(from, to), from, 'экране S-19');
  }
  return hits;
}

function checkV10(src, stripped, file, kind, final) {
  const hits = [];
  const ids = [];
  for (const m of stripped.matchAll(/<symbol\b[^>]*\sid\s*=\s*["']([^"']+)["']/g)) ids.push({ id: m[1], idx: m.index });
  const seen = new Set();
  for (const s of ids) {
    if (seen.has(s.id)) hits.push(mkHit(file, stripped, s.idx, 'V-10', `дубль id символа «${s.id}»`));
    seen.add(s.id);
  }
  const tw = ids.some((s) => s.id.startsWith('tw-'));
  const fl = ids.some((s) => s.id.startsWith('fl-'));
  const need = (ok, what, idx) => {
    if (!ok) hits.push(mkHit(file, src, idx, 'V-10', `нет атрибуции: ${what}`));
  };
  if (tw) {
    need(src.includes('CC-BY 4.0'), '«CC-BY 4.0» для Twemoji', 0);
    need(src.includes('jdecked/twemoji'), '«jdecked/twemoji» для Twemoji', 0);
  }
  if (fl) {
    need(/\bMIT\b/.test(src), '«MIT» для Fluent Emoji', 0);
    need(src.includes('fluentui-emoji'), '«fluentui-emoji» для Fluent Emoji', 0);
  }
  if (final && kind === 'index') {
    if (!tw && !fl) hits.push(mkHit(file, src, 0, 'V-10', 'нет эмодзи-символов tw-/fl- в итоговом прототипе'));
    const about = sectionRange(src, 'about');
    const text = about ? stripped.slice(about.start, about.end) : '';
    if (!/Эмодзи: Twemoji, лицензия CC-BY 4\.0|Эмодзи: Fluent Emoji, лицензия MIT/.test(text)) {
      hits.push(mkHit(file, src, 0, 'V-10', 'в секции about нет видимой строки атрибуции эмодзи'));
    }
  }
  return hits;
}

// ---------- V-07 ----------

const normName = (s) => s.replace(/\s+/g, '');
/** Белый список ФИО в обоих порядках: «Иванов И.И.» и «И.И. Иванов». */
const ALLOWED_PEOPLE_NORM = new Set(
  ALLOWED_PEOPLE.flatMap((p) => {
    const m = /^(\S+)\s+(\S+)$/.exec(p);
    return m ? [normName(p), normName(`${m[2]} ${m[1]}`)] : [normName(p)];
  }),
);
/** Хост из белого списка или его поддомен. */
const hostAllowed = (host) => ALLOWED_HOSTS_PRIVACY.some((a) => host === a || host.endsWith(`.${a}`));
/** Зоны, по которым голое имя вида x.y.zone считается хостом (в JS-коде `obj.prop` - не хост). */
// Короткие зоны, совпадающие с именами свойств JS (info, by, int, io...), сюда не входят: такие
// хосты ловит правило адреса со схемой (`схема://хост`).
const HOST_TLDS = 'local|lan|corp|intra|internal|ru|su|xn--p1ai|рф|com|org|net|kz|ua|moscow|msk|spb';

/**
 * Неразрывные пробелы-сущности (&nbsp; и др.) заменяются пробелами той же длины: «Иванов&nbsp;И.И.»
 * не должен прятать ФИО. Геометрия SVG (d, points, viewBox, transform...) гасится ВЕЗДЕ, а не
 * целыми секциями: прежнее гашение секций icons/emoji-* пропускало любой текст внутри них.
 */
function privacyText(src) {
  let out = src.replace(/&(?:nbsp|#160|#x0*a0|ensp|emsp|thinsp|#8239|#x0*202f);/gi, (m) => ' '.repeat(m.length));
  out = out.replace(
    /(\s(?:d|points|viewBox|transform|gradientTransform|stroke-dasharray)\s*=\s*\\?["'])([0-9A-Za-z.,\s+\-()#%]*)(?=\\?["'])/g,
    (m, a, v) => a + ' '.repeat(v.length),
  );
  return out;
}

export function checkPrivacy(src, { file = '<src>' } = {}) {
  const hits = [];
  const raw = privacyText(src);
  const stripped = stripComments(raw);
  const add = (text, idx, msg) => hits.push(mkHit(file, text, idx, 'V-07', msg));

  // незакрытая секция - ошибка: иначе её «тело» молча тянется до конца файла
  for (const m of src.matchAll(/<!--\s*@section:\s*([A-Za-z0-9-]+)\s*-->/g)) {
    const r = sectionRange(src, m[1]);
    if (r && !r.closed) add(src, m.index, `секция «${m[1]}» без @endsection`);
  }

  // ФИО: фамилия (в т.ч. капсом, двойная) + один или два инициала, в обоих порядках, любые пробелы
  const SUR = '[А-ЯЁ][а-яёА-ЯЁ]+(?:-[А-ЯЁ][а-яёА-ЯЁ]+)?';
  const nameRes = [
    new RegExp(`(?<![А-Яа-яЁё])${SUR}\\s+[А-ЯЁ]\\.(?:\\s*[А-ЯЁ]\\.)?`, 'g'),
    new RegExp(`(?<![А-Яа-яЁё])[А-ЯЁ]\\.(?:\\s*[А-ЯЁ]\\.)?\\s*${SUR}(?![а-яёА-ЯЁ])`, 'g'),
  ];
  for (const re of nameRes) {
    for (const m of raw.matchAll(re)) {
      if (!ALLOWED_PEOPLE_NORM.has(normName(m[0]))) add(raw, m.index, `ФИО вне белого списка: «${m[0].replace(/\s+/g, ' ')}»`);
    }
  }
  const PATRO = 'ович|евич|ьич|овна|евна|ична|инична';
  const fullRes = [
    new RegExp(`(?<![А-Яа-яЁё])[А-ЯЁ][а-яё]{2,}\\s+[А-ЯЁ][а-яё]{2,}(?:${PATRO})(?![а-яё])`, 'g'),
    new RegExp(`(?<![А-Яа-яЁё])[А-ЯЁ]{3,}\\s+[А-ЯЁ]{3,}(?:${PATRO.toUpperCase()})(?![А-ЯЁа-яё])`, 'g'),
  ];
  for (const re of fullRes) for (const m of raw.matchAll(re)) add(raw, m.index, 'полное ФИО (имя-отчество) недопустимо');

  for (const m of raw.matchAll(/[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}/g)) {
    add(raw, m.index, 'e-mail недопустим');
  }
  for (const m of raw.matchAll(/(?<![\d.])(?:\d{1,3}\.){3}\d{1,3}(?!\d|\.\d)/g)) {
    if (m[0] === ALLOWED_WEBVIEW) continue;
    if (m[0].split('.').every((o) => Number(o) <= 255)) add(raw, m.index, `IPv4 недопустим: ${m[0]}`);
  }
  for (const m of raw.matchAll(/\\{2}[A-Za-zА-Яа-я0-9_.-]{2,}(?=\\|[\s'"`]|$)/gm)) {
    add(raw, m.index, 'UNC-путь недопустим');
  }
  // телефоны: +7/8 с кодом (любые разделители) и городской 123-45-67
  for (const m of raw.matchAll(/(?<![\w+])(?:\+7|8)[\s(\-]*\d{3}[\s)\-]*\d{3}[\s-]*\d{2}[\s-]*\d{2}(?![\w-])/g)) {
    add(raw, m.index, `телефон недопустим: ${m[0]}`);
  }
  for (const m of raw.matchAll(/(?<![\w.:\-+])\d{3}-\d{2}-\d{2}(?![\w-])/g)) add(raw, m.index, `телефон недопустим: ${m[0]}`);
  // длинные числа: реквизиты организации и прочие идентификаторы
  const DIGIT_MSG = {
    9: 'КПП-подобное число (9 цифр) недопустимо',
    10: 'ИНН-подобное число (10/12 цифр) недопустимо',
    11: 'телефон/СНИЛС-подобное число (11 цифр) недопустимо',
    12: 'ИНН-подобное число (10/12 цифр) недопустимо',
    13: 'ОГРН-подобное число (13/15 цифр) недопустимо',
    15: 'ОГРН-подобное число (13/15 цифр) недопустимо',
  };
  for (const m of raw.matchAll(/(?<![\w.-])\d{9,20}(?![\w.])/g)) {
    add(raw, m.index, DIGIT_MSG[m[0].length] ?? `длинное число (${m[0].length} цифр) недопустимо`);
  }
  // реквизит с подписью, даже если цифры разбиты пробелами
  for (const m of raw.matchAll(/(?<![А-Яа-яЁё])(?:ИНН|КПП|ОГРНИП|ОГРН|ОКПО|БИК|СНИЛС)(?:\s*[:№]?\s*)\d[\d\s-]{4,}/g)) {
    add(raw, m.index, `реквизит «${m[0].split(/[\s:№]/)[0]}» с номером недопустим`);
  }
  // хосты - по сырому тексту, ВКЛЮЧАЯ комментарии: комментарий в публичном репо так же публичен
  for (const m of raw.matchAll(/\b[a-z][a-z0-9+.-]*:\/\/(?:[^/\s'"<>@]*@)?([a-z0-9а-яё][^/\s'"<>:?#)\]\\`,…]*)/gi)) {
    const host = m[1].toLowerCase().replace(/\.+$/, '');
    if (!hostAllowed(host)) add(raw, m.index, `хост «${host}» вне белого списка`);
  }
  const bareHost = new RegExp(`(?<![\\w.-])[a-zа-яё0-9-]+(?:\\.[a-zа-яё0-9-]+)*\\.(?:${HOST_TLDS})(?![\\w.-]*[\\wа-яё])`, 'gi');
  const noJsCode = blankJsCode(raw);
  for (const m of noJsCode.matchAll(bareHost)) {
    const host = m[0].toLowerCase();
    if (!hostAllowed(host)) add(raw, m.index, `хост «${host}» вне белого списка`);
  }
  for (const m of raw.matchAll(/\bPC-[A-Za-z0-9]+(?:-[A-Za-z0-9]+)*/g)) {
    if (m[0] !== ALLOWED_PC) add(raw, m.index, `имя ПК «${m[0]}» вне белого списка`);
  }
  for (const m of raw.matchAll(/[A-Za-z]:\\{1,2}Users\\{1,2}([^\\\s'"<]+)/g)) {
    if (m[1].toLowerCase() !== ALLOWED_USER_DIR) add(raw, m.index, 'профиль пользователя в пути вне белого списка');
  }
  for (const m of raw.matchAll(/(?<![\w.~-])\/(?:Users|home)\/([^/\s'"<>)\]`]+)/g)) {
    if (m[1].toLowerCase() !== ALLOWED_USER_DIR) add(raw, m.index, 'профиль пользователя в пути вне белого списка');
  }
  const mocks = sectionRange(raw, 'mocks');
  if (mocks) {
    const body = stripped.slice(mocks.start, mocks.end);
    const allowed = new Set([...ALLOWED_ROOMS, ...MOCK_QUOTED_ALLOW]);
    for (const m of body.matchAll(/«([^»]*)»/g)) {
      if (!allowed.has(m[1])) add(stripped, mocks.start + m.index, `фраза «${m[1]}» в mocks вне списка комнат`);
    }
  }
  return hits;
}

// ---------- основной разбор ----------

export function checkSource(src, { file = '<src>', kind = kindOf(file), final = false } = {}) {
  const stripped = stripComments(src);
  const hits = [];
  hits.push(...checkV01(stripped, file));
  hits.push(...checkV02(src, stripped, file));
  hits.push(...checkV03(stripped, file, kind, final));
  hits.push(...checkV04(stripped, file, kind, final));
  hits.push(...checkV05(stripped, file, kind, final));
  hits.push(...checkPrivacy(src, { file }));
  hits.push(...checkV08(src, stripped, file));
  hits.push(...checkContrast(stripped, file, final).hits);
  hits.push(...checkV10(src, stripped, file, kind, final));
  return hits;
}

function walk(dir, acc = []) {
  if (!fs.existsSync(dir)) return acc;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) {
      if (e.name === 'node_modules') continue;
      walk(p, acc);
    } else acc.push(p);
  }
  return acc;
}

export function checkDirFiles(dir) {
  const hits = [];
  for (const f of walk(dir)) {
    const ext = path.extname(f).toLowerCase();
    if (BINARY_EXT.has(ext)) {
      hits.push({ file: path.relative(dir, f), line: 1, rule: 'V-11', msg: `бинарный файл «${ext}» в прототипе запрещён`, level: 'error' });
    }
  }
  return hits;
}

/** V-11: размер html - ошибка выше 16 MiB, предупреждение выше 2 MiB. */
export function checkSize(file, size) {
  if (size > MAX_HTML_BYTES) return [{ file, line: 1, rule: 'V-11', msg: `размер ${size} Б > 16 MiB`, level: 'error' }];
  if (size > WARN_HTML_BYTES) return [{ file, line: 1, rule: 'V-11', msg: `размер ${size} Б > 2 MiB`, level: 'warn' }];
  return [];
}

export function scanFiles(files, opts = {}) {
  const hits = [];
  for (const f of files) {
    hits.push(...checkSize(f, fs.statSync(f).size));
    const src = fs.readFileSync(f, 'utf8');
    hits.push(...checkSource(src, { file: f, kind: opts.kind ?? kindOf(f), final: !!opts.final }));
  }
  return hits;
}

export function report(hits) {
  let errors = 0;
  let warns = 0;
  for (const h of hits) {
    if (h.level === 'warn') {
      warns++;
      console.error(`${TAG} warn ${h.file}:${h.line}: [${h.rule}] ${h.msg}`);
    } else {
      errors++;
      console.error(`${TAG} ${h.file}:${h.line}: [${h.rule}] ${h.msg}`);
    }
  }
  return { errors, warns };
}

// ---------- V-14, V-15 ----------

export const APPROVED_FILES = ['index.html', 'rubezh-1.html'];
const sha256 = (buf) => createHash('sha256').update(buf).digest('hex');

/** Текст цитаты: остаток строки «Цитата пользователя…» и следующие строки `>` (пустые между ними). */
function quoteAfter(text, at) {
  const lines = text.slice(at).split('\n');
  const out = [lines[0].replace(/^[^:]*:?/, '')];
  let seen = false;
  for (const l of lines.slice(1)) {
    if (/^\s*>/.test(l)) {
      seen = true;
      out.push(l.replace(/^\s*>\s?/, ''));
    } else if (!l.trim() && !seen) continue;
    else if (!l.trim()) continue;
    else break;
  }
  return out.join('\n');
}

/**
 * V-14. opts.files: { 'index.html': Buffer|null, ... } - файлы прототипа рядом с APPROVAL
 * (`prototype/`); opts.commitFile(hash, name) -> Buffer | null (нет файла в коммите) | undefined
 * (коммит недоступен, напр. shallow-клон CI: тогда warn). Без opts.files проверка не проходит:
 * сверка sha256 с файлами - смысл утверждения (WR-03).
 */
export function checkApproval(src, file = '46-APPROVAL.md', opts = {}) {
  const hits = [];
  const bad = (msg, level = 'error') => hits.push({ file, line: 1, rule: 'V-14', msg, level });
  if (!/^##\s+Рубеж 1\b/m.test(src)) bad('нет раздела «## Рубеж 1»');
  if (!/^##\s+Рубеж 2\b/m.test(src)) bad('нет раздела «## Рубеж 2»');
  // «утверждаю» ищется в цитате раздела «Рубеж 2»: у Рубежа 1 своя цитата (выбор направления),
  // и проверка по первой цитате файла давала ложный провал (46-14)
  const r2 = src.search(/^##\s+Рубеж 2\b/m);
  const sec2 = r2 === -1 ? '' : src.slice(r2);
  if (!/\b\d{4}-\d{2}-\d{2}\b/.test(sec2)) bad('нет даты YYYY-MM-DD в разделе «Рубеж 2»');
  const q = sec2.search(/Цитата пользователя/i);
  if (q === -1) bad('нет блока «Цитата пользователя» в разделе «Рубеж 2»');
  else {
    const quote = quoteAfter(sec2, q);
    if (/(?<![а-яё])не\s*утверждаю/iu.test(quote)) bad('в цитате Рубежа 2 «не утверждаю» - это отказ, а не утверждение');
    else if (!/(?<![а-яё])утверждаю(?![а-яё])/iu.test(quote)) bad('в цитате Рубежа 2 нет слова «утверждаю»');
  }
  const recorded = {};
  for (const name of APPROVED_FILES) {
    const re = new RegExp(`^\\s*(?:[-*]\\s+)?sha256 ${name.replace('.', '\\.')}: ([0-9a-f]{64})\\s*$`, 'm');
    const m = re.exec(sec2);
    if (!m) bad(`нет строки «sha256 ${name}: <64 hex>» в разделе «Рубеж 2»`);
    else recorded[name] = m[1];
  }
  const commit = /Коммит прототипа[^\n]*?\b([0-9a-f]{7,40})\b/.exec(sec2);
  if (!commit) bad('нет хэша в строке «Коммит прототипа» раздела «Рубеж 2»');
  if (!/Артефакт:[^\n]*(?:https?:\/\/\S+|\]\(\S+\))/.test(sec2)) bad('нет строки «Артефакт:» со ссылкой в разделе «Рубеж 2»');

  if (!opts.files) {
    bad('нет файлов прототипа для сверки sha256');
    return hits;
  }
  for (const name of APPROVED_FILES) {
    const buf = opts.files[name];
    if (!buf) {
      bad(`нет файла prototype/${name} для сверки sha256`);
      continue;
    }
    const actual = sha256(buf);
    if (recorded[name] && recorded[name] !== actual) {
      bad(`sha256 ${name} не совпадает с утверждённым: файл ${actual}, в APPROVAL ${recorded[name]}`);
    }
    if (commit && recorded[name] && opts.commitFile) {
      const atCommit = opts.commitFile(commit[1], name);
      if (atCommit === undefined) bad(`коммит ${commit[1]} недоступен - содержимое ${name} в нём не сверено`, 'warn');
      else if (atCommit === null) bad(`в коммите ${commit[1]} нет prototype/${name}`);
      else if (sha256(atCommit) !== recorded[name]) bad(`sha256 ${name} в коммите ${commit[1]} не совпадает с утверждённым`);
    }
  }
  return hits;
}

/** Файлы прототипа рядом с APPROVAL и чтение их из коммита через git (для main). */
function approvalContext(approvalPath) {
  const dir = path.join(path.dirname(approvalPath), 'prototype');
  const files = Object.fromEntries(
    APPROVED_FILES.map((n) => {
      const f = path.join(dir, n);
      return [n, fs.existsSync(f) ? fs.readFileSync(f) : null];
    }),
  );
  const git = (args) => spawnSync('git', ['-C', dir, ...args], { maxBuffer: 64 * 1024 * 1024 });
  const commitFile = (hash, name) => {
    if (!fs.existsSync(dir)) return null;
    const prefix = git(['rev-parse', '--show-prefix']);
    if (prefix.status !== 0) return undefined;
    if (git(['cat-file', '-e', `${hash}^{commit}`]).status !== 0) return undefined;
    const r = git(['show', `${hash}:${prefix.stdout.toString().trim()}${name}`]);
    return r.status === 0 ? r.stdout : null;
  };
  return { files, commitFile };
}

export function checkDsCoverage(indexSrc, mdSrc, file = 'index.html') {
  const { dirs, common } = parseTokenBlocks(stripComments(indexSrc));
  const names = new Set();
  for (const th of [common.light, common.dark]) for (const k of th.keys()) names.add(k);
  for (const d of dirs.values()) for (const th of [d.light, d.dark]) for (const k of th.keys()) names.add(k);
  const miss = [...names].filter((n) => !new RegExp(`${n.replace(/[-]/g, '\\-')}(?![a-z0-9-])`).test(mdSrc)).sort();
  if (!miss.length) return [];
  return [{ file, line: 1, rule: 'V-15', msg: `токены не описаны в дизайн-системе: ${miss.join(', ')}`, level: 'error' }];
}

// ---------- selftest (46-02): гейт не вакуумный ----------
// Чистая база собирается кодом; каждый мутант - правка базы по УНИКАЛЬНОМУ якорю (ровно одно
// вхождение, иначе selftest падает: неуникальный якорь молча снимает соседнюю проверку).
// Мутант считается пойманным, только если среди нарушений есть ошибка НУЖНОГО правила с НУЖНЫМ
// сообщением (подстрока msg обязательна, см. stCaught).

const ST_LIGHT = {
  '--lk-bg': '#FFFFFF', '--lk-side': '#F4F6F8', '--lk-sunken': '#EEF1F4', '--lk-surface': '#FFFFFF',
  '--lk-mention-soft': '#FFF4CC', '--lk-accent-soft': '#E3EEFF', '--lk-own': '#E3EEFF',
  '--lk-text': '#111418', '--lk-text-2': '#4A5560', '--lk-text-3': '#5B6670',
  '--lk-side-hover': '#E6EAEE', '--lk-side-selected': '#DCE3EA', '--lk-side-text': '#111418',
  '--lk-side-text-2': '#4A5560', '--lk-on-accent': '#FFFFFF', '--lk-accent': '#1F5FBF',
  '--lk-accent-hover': '#1A52A6', '--lk-accent-text': '#1A52A6', '--lk-focus': '#1F5FBF',
  '--lk-border-strong': '#6B7783', '--lk-danger': '#B3261E', '--lk-on-danger': '#FFFFFF',
  '--lk-danger-text': '#B3261E', '--lk-danger-soft': '#FDECEA', '--lk-warning-text': '#7A4B00',
  '--lk-warning-soft': '#FFF1D6', '--lk-warning': '#A66300',
};
const ST_DARK = {
  '--lk-bg': '#14171A', '--lk-side': '#1B1F23', '--lk-sunken': '#0F1214', '--lk-surface': '#1B1F23',
  '--lk-mention-soft': '#3A3000', '--lk-accent-soft': '#16284A', '--lk-own': '#16284A',
  '--lk-text': '#F2F4F6', '--lk-text-2': '#B4BDC6', '--lk-text-3': '#9AA5AF',
  '--lk-side-hover': '#262B30', '--lk-side-selected': '#2F353B', '--lk-side-text': '#F2F4F6',
  '--lk-side-text-2': '#B4BDC6', '--lk-on-accent': '#0B1220', '--lk-accent': '#6EA8FF',
  '--lk-accent-hover': '#8DBBFF', '--lk-accent-text': '#8DBBFF', '--lk-focus': '#8DBBFF',
  '--lk-border-strong': '#6B7783', '--lk-danger': '#B3261E', '--lk-on-danger': '#FFFFFF',
  '--lk-danger-text': '#FF8A80', '--lk-danger-soft': '#3A1512', '--lk-warning-text': '#FFC266',
  '--lk-warning-soft': '#3A2A00', '--lk-warning': '#FFB020',
};
/** Тёмный сайдбар со своим светлым текстом (направление В, светлая тема). */
const ST_SIDE_INVERTED = {
  '--lk-side': '#1B1F23', '--lk-side-hover': '#262B30', '--lk-side-selected': '#2F353B',
  '--lk-side-text': '#F2F4F6', '--lk-side-text-2': '#B4BDC6',
};
const ST_AVATARS = ['#B3261E', '#1F5FBF', '#2E7D32', '#7B1FA2', '#C2185B', '#00695C', '#8D4B00', '#455A64'];

const stBlock = (sel, map) =>
  `${sel}{${Object.entries(map).map(([k, v]) => `${k}:${v};`).join('')}}`;
const stSlot = (n) => `<i data-slot="${n}"></i>`;
/** Число свободных слотов s1..sN в разметке базы index.html: по одному на мутанта. */
const ST_SLOTS = 40;

const stAvatars = () => Object.fromEntries(ST_AVATARS.map((c, i) => [`--lk-avatar-${i + 1}`, c]));

function stTokens(dirs) {
  const av = stAvatars();
  const out = ['<!-- @section: tokens -->', '<style>'];
  for (const d of dirs) {
    out.push(stBlock(`.lk-root[data-dir="${d}"][data-theme="light"]`, ST_LIGHT));
    out.push(stBlock(`.lk-root[data-dir="${d}"][data-theme="dark"]`, ST_DARK));
  }
  out.push(stBlock('.lk-root[data-theme="light"]', av), stBlock('.lk-root[data-theme="dark"]', av));
  out.push('</style>', '<!-- @endsection: tokens -->');
  return out.join('\n');
}

function stScreens(ids) {
  return ids.map((id) => `<div data-screen="${id}">${id === 'S-19' ? stSlot('scr-19') : ''}</div>`).join('\n');
}

export function selftestBaseIndex() {
  const ids = expectedScreens('index');
  return [
    '<!DOCTYPE html>',
    '<html lang="ru"><head><meta charset="utf-8"><title>Trackly Link</title>',
    // хост вне белого списка V-01, но в белом списке V-07: V-07 смотрит и в комментарии
    '<!-- ссылка в комментарии допустима: https://github.com/docs -->',
    stTokens(['A', 'B', 'V']),
    '</head><body>',
    '<div class="lk-root" data-dir="A" data-theme="light">',
    '<button data-action="set-theme">Тема</button>',
    '<div id="uniq-a"></div><div id="uniq-b"></div>',
    '<!-- @section: emoji-twemoji -->',
    '<svg xmlns="http://www.w3.org/2000/svg" style="display:none">',
    '<!-- Twemoji: jdecked/twemoji, графика CC-BY 4.0 -->',
    '<symbol id="tw-1f44d" viewBox="0 0 36 36"></symbol>',
    '<symbol id="tw-1f44e" viewBox="0 0 36 36"></symbol>',
    '<symbol id="tw-1f600" viewBox="0 0 36 36"></symbol>',
    stSlot('tw'),
    '</svg>',
    '<!-- @endsection: emoji-twemoji -->',
    '<!-- @section: icons -->',
    '<svg xmlns="http://www.w3.org/2000/svg" style="display:none">',
    '<symbol id="i-x" viewBox="0 0 24 24"><path d="M6 6L18 18M18 6L6 18"/></symbol>',
    stSlot('icn'),
    '</svg>',
    '<!-- @endsection: icons -->',
    '<!-- @section: mocks -->',
    '<div>',
    '<p data-m="n1">Иванов И.И.</p>',
    '<p data-m="n2">Петров П.П.</p>',
    '<p data-m="n3">Отдел снабжения</p>',
    stSlot('m1'), stSlot('m2'), stSlot('m3'),
    '</div>',
    '<!-- @endsection: mocks -->',
    '<!-- @section: screens -->',
    stScreens(ids),
    '<div data-keys="all">',
    ...KEY_STRINGS_INDEX.map((s) => `<p>${s}</p>`),
    '</div>',
    ...Array.from({ length: ST_SLOTS }, (_, k) => stSlot(`s${k + 1}`)),
    '<!-- @endsection: screens -->',
    '<!-- @section: about -->',
    '<section id="about"><p>Версия 1.5.0</p><p>Эмодзи: Twemoji, лицензия CC-BY 4.0</p>' + stSlot('about') + '</section>',
    '<!-- @endsection: about -->',
    '</div>',
    '<script>',
    `const SCREEN_MAP=[${ids.map((id) => `{id:'${id}',t:1}`).join(',')}];`,
    'var syn=1;',
    '</script>',
    '</body></html>',
    '',
  ].join('\n');
}

export function selftestBaseRubezh() {
  const ids = expectedScreens('rubezh');
  return [
    '<!DOCTYPE html>',
    '<html lang="ru"><head><meta charset="utf-8"><title>Рубеж 1</title>',
    stTokens(['A', 'B', 'V']),
    '</head><body>',
    '<div class="lk-root" data-dir="A" data-theme="light">',
    '<button data-action="set-theme">Тема</button>',
    ...KEY_STRINGS_RUBEZH.map((s) => `<h2>${s}</h2>`),
    stScreens(ids),
    '</div>',
    '<script>',
    `const SCREEN_MAP=[${ids.map((id) => `{id:'${id}',t:1}`).join(',')}];`,
    '</script>',
    '</body></html>',
    '',
  ].join('\n');
}

/** Образец APPROVAL: sha256 - от чистых баз selftest, коммит - условный (сверяется через stCommit). */
function stApproval(bases) {
  return [
    '# Утверждение прототипа', '',
    '## Рубеж 1', 'Дата: 2026-12-05', '',
    'Цитата пользователя: «Направление: А»', '',
    `sha256 rubezh-1.html: ${sha256(bases['rubezh-1.html'])}`,
    'Коммит прототипа: abc1234',
    'Артефакт: https://example.org/artifact', '',
    '## Рубеж 2', 'Дата: 2026-12-06', '',
    'Цитата пользователя:', '', '> утверждаю', '',
    'Что утверждено: всё.', '',
    'Артефакт: https://example.org/artifact2', '',
    `sha256 index.html: ${sha256(bases['index.html'])}`,
    `sha256 rubezh-1.html: ${sha256(bases['rubezh-1.html'])}`, '',
    'Коммит прототипа: def5678',
    '',
  ].join('\n');
}

export function selftestMutants() {
  const I = 'index.html';
  const R = 'rubezh-1.html';
  const slot = (n, to) => [`${stSlot(n)}`, to];
  return [
    { name: 'внешний script src', file: I, edits: [slot('s1', '<script src="x.js"></script>')], rule: 'V-01', msg: '<script src> запрещён' },
    { name: 'fetch(', file: I, edits: [slot('s2', "<script>fetch('x');</script>")], rule: 'V-01', msg: 'fetch() запрещён' },
    { name: '@import', file: I, edits: [slot('s3', '<style>@import url(x.css);</style>')], rule: 'V-01', msg: '@import запрещён' },
    { name: 'http-хост в img', file: I, edits: [slot('s4', '<img src="https://cdn.example.org/a.svg" alt="">')], rule: 'V-01', msg: 'внешняя картинка запрещена' },
    { name: 'data:-картинка', file: I, edits: [slot('s5', '<img src="data:image/png;base64,AAAA" alt="">')], rule: 'V-01', msg: 'data:-URI запрещён' },
    // CR-01: комментарий - понятие языка области; эти вставки прятали код от прежнего stripComments
    { name: 'url(//…) в CSS', file: I, edits: [slot('s9', '<style>.m{background:url(//cdn.example.org/x.svg)}</style>')], rule: 'V-01', msg: 'url(//…) запрещён' },
    { name: 'accept="*/*" в разметке, затем fetch', file: I, edits: [slot('s10', '<input type="file" accept="*/*">'), ['var syn=1;', "var syn=1; fetch('x'); /* конец */"]], rule: 'V-01', msg: 'fetch() запрещён' },
    { name: 'строка "/*" в JS, затем fetch', file: I, edits: [['var syn=1;', "var syn=\"/*\"; fetch('x'); var syt=\"*/\";"]], rule: 'V-01', msg: 'fetch() запрещён' },
    { name: 'регэксп с /* в JS, затем fetch', file: I, edits: [['var syn=1;', "var syn=/a\\/*/.test('a'); fetch('x'); /* конец */"]], rule: 'V-01', msg: 'fetch() запрещён' },
    { name: 'шаблонная строка ${}//, затем fetch', file: I, edits: [['var syn=1;', "var syn=`${1}//`; fetch('x');"]], rule: 'V-01', msg: 'fetch() запрещён' },
    { name: '<link rel=stylesheet>', file: I, edits: [slot('s11', '<link rel="stylesheet" href="x.css">')], rule: 'V-01', msg: 'внешний stylesheet запрещён' },
    { name: 'WebSocket', file: I, edits: [['var syn=1;', "var syn=1; new WebSocket('wss://trackly.example.local');"]], rule: 'V-01', msg: 'WebSocket() запрещён' },
    { name: 'type=module', file: I, edits: [slot('s12', '<script type="module">var q=1;</script>')], rule: 'V-01', msg: 'type="module" запрещён' },
    // WR-05: относительные ресурсы и прочие каналы загрузки
    { name: 'относительный src', file: I, edits: [slot('s15', '<img src="pic.svg" alt="">')], rule: 'V-01', msg: 'src/srcset/poster запрещены' },
    { name: 'src в JS', file: I, edits: [['var syn=1;', "var syn=new Image(); syn.src='pic.svg';"]], rule: 'V-01', msg: 'src/srcset/poster запрещены' },
    { name: '<use href="sprite.svg#">', file: I, edits: [slot('s16', '<svg><use href="sprite.svg#a"/></svg>')], rule: 'V-01', msg: '<use>/<image> href не на #id' },
    { name: '<use xlink:href> на файл', file: I, edits: [slot('s17', "<svg><use xlink:href='sprite.svg#a'/></svg>")], rule: 'V-01', msg: '<use>/<image> href не на #id' },
    { name: '<link rel=icon href>', file: I, edits: [slot('s18', '<link rel="icon" href="favicon.svg">')], rule: 'V-01', msg: '<link href> запрещён' },
    { name: 'import()', file: I, edits: [['var syn=1;', "var syn=1; import('./x.js');"]], rule: 'V-01', msg: 'import() запрещён' },
    { name: 'EventSource', file: I, edits: [['var syn=1;', "var syn=new EventSource('x');"]], rule: 'V-01', msg: 'EventSource запрещён' },
    { name: 'Worker', file: I, edits: [['var syn=1;', "var syn=new Worker('w.js');"]], rule: 'V-01', msg: 'Worker/serviceWorker запрещены' },
    { name: 'iframe', file: I, edits: [slot('s6', '<iframe></iframe>')], rule: 'V-01', msg: 'iframe/object/embed/base запрещены' },
    { name: 'дубль id', file: I, edits: [['id="uniq-b"', 'id="uniq-a"']], rule: 'V-02', msg: 'дубль id="uniq-a"' },
    { name: 'синтаксис inline-скрипта', file: I, edits: [['var syn=1;', 'var syn=;']], rule: 'V-02', msg: 'синтаксис inline-скрипта' },
    { name: 'незакрытый тег', file: I, edits: [slot('s7', '<div>')], rule: 'V-02', msg: 'тег <div> не закрыт' },
    { name: 'нет data-screen S-12', file: I, edits: [['data-screen="S-12"', 'data-scr="S-12"']], rule: 'V-03', msg: 'нет data-screen="S-12"' },
    { name: 'нет S-07 в SCREEN_MAP', file: I, edits: [["{id:'S-07',", "{xx:'S-07',"]], rule: 'V-03', msg: "нет {id:'S-07'}" },
    { name: 'data-screen S-12 только в CSS', file: I, edits: [['data-screen="S-12"', 'data-scr="S-12"'], slot('s13', '<style>.x[data-screen="S-12"]{color:red}</style>')], rule: 'V-03', msg: 'нет data-screen="S-12"' },
    { name: 'data-screen S-12 только в селекторе JS', file: I, edits: [['data-screen="S-12"', 'data-scr="S-12"'], ['var syn=1;', "var syn=document.querySelector('[data-screen=\"S-12\"]');"]], rule: 'V-03', msg: 'нет data-screen="S-12"' },
    { name: 'чужой массив после строки SCREEN_MAP', file: I, edits: [["{id:'S-07',", "{xx:'S-07',"], slot('s14', "<script>var mapName='SCREEN_MAP'; var full=[{id:'S-07'}];</script>")], rule: 'V-03', msg: "нет {id:'S-07'}" },
    { name: 'второе объявление SCREEN_MAP', file: I, edits: [['var syn=1;', 'var syn=1; SCREEN_MAP=[];']], rule: 'V-03', msg: 'SCREEN_MAP объявлен 2 раз' },
    { name: 'нет R1-3 в rubezh', file: R, edits: [['data-screen="R1-3"', 'data-scr="R1-3"']], rule: 'V-03', msg: 'нет data-screen="R1-3"' },
    { name: 'удалён тёмный блок токенов', file: I, edits: [['[data-dir="B"][data-theme="dark"]{', '[data-dir="B"][data-themeX="dark"]{']], rule: 'V-04', msg: 'у направления «B» нет токенов тёмной темы' },
    { name: 'нет переключателя темы', file: I, edits: [['data-action="set-theme"', 'data-action="set-themeX"']], rule: 'V-04', msg: 'нет переключателя темы' },
    { name: 'нет направления V (index)', file: I, edits: [['[data-dir="V"][data-theme="light"]{', '[data-dir="V"][data-themeX="light"]{'], ['[data-dir="V"][data-theme="dark"]{', '[data-dir="V"][data-themeX="dark"]{']], rule: 'V-04', msg: 'нет направления «V»' },
    { name: 'нет направления V (rubezh)', file: R, edits: [['[data-dir="V"][data-theme="light"]{', '[data-dir="V"][data-themeX="light"]{'], ['[data-dir="V"][data-theme="dark"]{', '[data-dir="V"][data-themeX="dark"]{']], rule: 'V-04', msg: 'нет направления «V»' },
    { name: 'нет тёмной темы V (rubezh)', file: R, edits: [['[data-dir="V"][data-theme="dark"]{', '[data-dir="V"][data-themeX="dark"]{']], rule: 'V-04', msg: 'у направления «V» нет токенов тёмной темы' },
    { name: 'нет ключевой строки', file: I, edits: [['<p>Информация о сообщении</p>', '<p>x</p>']], rule: 'V-05', msg: 'нет ключевой строки «Информация о сообщении»' },
    { name: 'ФИО вне белого списка', file: I, edits: [slot('m1', '<p data-m="n9">Образцов О.О.</p>')], rule: 'V-07', msg: 'ФИО вне белого списка' },
    { name: 'e-mail', file: I, edits: [slot('m2', '<p>user@trackly.example.local</p>')], rule: 'V-07', msg: 'e-mail недопустим' },
    { name: 'IPv4', file: I, edits: [slot('m3', '<p>10.20.30.40</p>')], rule: 'V-07', msg: 'IPv4 недопустим' },
    // WR-04: под-правила V-07 (все данные вымышленные)
    { name: 'UNC-путь', file: I, edits: [slot('s19', String.raw`<p>\\srv-files\share</p>`)], rule: 'V-07', msg: 'UNC-путь' },
    { name: 'ИНН 10 цифр', file: I, edits: [slot('s20', '<p>1234567890</p>')], rule: 'V-07', msg: 'ИНН-подобное число' },
    { name: 'ИНН 12 цифр', file: I, edits: [slot('s20', '<p>123456789012</p>')], rule: 'V-07', msg: 'ИНН-подобное число' },
    { name: 'ОГРН 13 цифр', file: I, edits: [slot('s20', '<p>1234567890123</p>')], rule: 'V-07', msg: 'ОГРН-подобное число' },
    { name: 'ОГРНИП 15 цифр', file: I, edits: [slot('s20', '<p>123456789012345</p>')], rule: 'V-07', msg: 'ОГРН-подобное число' },
    { name: 'КПП 9 цифр', file: I, edits: [slot('s20', '<p>123456789</p>')], rule: 'V-07', msg: 'КПП-подобное число' },
    { name: 'ИНН с пробелами и подписью', file: I, edits: [slot('s20', '<p>ИНН 1234 567890</p>')], rule: 'V-07', msg: 'реквизит «ИНН»' },
    { name: 'телефон +7 (…)', file: I, edits: [slot('s21', '<p>+7 (900) 000-00-00</p>')], rule: 'V-07', msg: 'телефон недопустим' },
    { name: 'телефон 8 с пробелами', file: I, edits: [slot('s21', '<p>8 900 000 00 00</p>')], rule: 'V-07', msg: 'телефон недопустим' },
    { name: 'телефон 11 цифр слитно', file: I, edits: [slot('s21', '<p>89000000000</p>')], rule: 'V-07', msg: 'телефон недопустим' },
    { name: 'городской телефон', file: I, edits: [slot('s21', '<p>доб. 000-00-00</p>')], rule: 'V-07', msg: 'телефон недопустим' },
    { name: 'ФИО через &nbsp;', file: I, edits: [slot('s22', '<p>Образцов&nbsp;О.О.</p>')], rule: 'V-07', msg: 'ФИО вне белого списка' },
    { name: 'ФИО с двумя пробелами', file: I, edits: [slot('s22', '<p>Образцов  О. О.</p>')], rule: 'V-07', msg: 'ФИО вне белого списка' },
    { name: 'ФИО с одним инициалом', file: I, edits: [slot('s22', '<p>Образцов О.</p>')], rule: 'V-07', msg: 'ФИО вне белого списка' },
    { name: 'ФИО капсом', file: I, edits: [slot('s22', '<p>ОБРАЗЦОВ О.О.</p>')], rule: 'V-07', msg: 'ФИО вне белого списка' },
    { name: 'ФИО инициалами вперёд', file: I, edits: [slot('s22', '<p>О.О. Образцов</p>')], rule: 'V-07', msg: 'ФИО вне белого списка' },
    { name: 'имя-отчество', file: I, edits: [slot('s22', '<p>Олег Олегович</p>')], rule: 'V-07', msg: 'полное ФИО' },
    { name: 'полное ФИО капсом', file: I, edits: [slot('s22', '<p>ОБРАЗЦОВ ОЛЕГ ОЛЕГОВИЧ</p>')], rule: 'V-07', msg: 'полное ФИО' },
    { name: 'ФИО в секции icons', file: I, edits: [slot('icn', '<title>Образцов О.О.</title>')], rule: 'V-07', msg: 'ФИО вне белого списка' },
    { name: 'телефон в секции emoji-twemoji', file: I, edits: [slot('tw', '<desc>+7 900 000-00-00</desc>')], rule: 'V-07', msg: 'телефон недопустим' },
    { name: 'незакрытая секция icons', file: I, edits: [['<!-- @endsection: icons -->', '']], rule: 'V-07', msg: 'секция «icons» без @endsection' },
    { name: 'хост .ru', file: I, edits: [slot('s23', '<p>files.example.ru</p>')], rule: 'V-07', msg: 'хост «files.example.ru»' },
    { name: 'хост в HTML-комментарии', file: I, edits: [slot('s23', '<!-- см. https://intranet.example.ru/x -->')], rule: 'V-07', msg: 'хост «intranet.example.ru»' },
    { name: 'хост .ru в строке JS', file: I, edits: [['var syn=1;', "var syn='files.example.ru';"]], rule: 'V-07', msg: 'хост «files.example.ru»' },
    { name: 'хост .local в шаблоне JS', file: I, edits: [['var syn=1;', 'var syn=`${1} srv.example.local`;']], rule: 'V-07', msg: 'хост «srv.example.local»' },
    { name: 'хост без зоны в JS-комментарии', file: I, edits: [['var syn=1;', 'var syn=1; // http://srv01/x']], rule: 'V-07', msg: 'хост «srv01»' },
    { name: 'хост на другой схеме', file: I, edits: [slot('s23', '<p>ldaps://dc01.example.test</p>')], rule: 'V-07', msg: 'хост «dc01.example.test»' },
    { name: 'имя ПК', file: I, edits: [slot('s24', '<p>PC-ACC-07</p>')], rule: 'V-07', msg: 'имя ПК «PC-ACC-07»' },
    { name: 'C:\\Users\\<имя>', file: I, edits: [slot('s25', String.raw`<p>C:\Users\obrazcov\x</p>`)], rule: 'V-07', msg: 'профиль пользователя' },
    { name: '/Users/<имя>', file: I, edits: [slot('s25', '<p>/Users/obrazcov/x</p>')], rule: 'V-07', msg: 'профиль пользователя' },
    { name: '/home/<имя>', file: I, edits: [slot('s25', '<p>/home/obrazcov/x</p>')], rule: 'V-07', msg: 'профиль пользователя' },
    { name: 'фраза в mocks', file: I, edits: [slot('m1', '<p>«Бухгалтерия»</p>')], rule: 'V-07', msg: 'фраза «Бухгалтерия» в mocks' },
    { name: 'слово «канал» в about', file: I, edits: [slot('about', '<p>канал обновлений</p>')], rule: 'V-08', msg: 'слово «канал»' },
    { name: 'слово «стабильн» на S-19', file: I, edits: [slot('scr-19', '<p>стабильная версия</p>')], rule: 'V-08', msg: 'слово «стабильн»' },
    // якорь — целый блок A/light: после поправки Рубежа 1 значение повторяется в трёх направлениях
    {
      name: 'токен --lk-text-3 ниже порога',
      file: I,
      edits: [[
        stBlock('.lk-root[data-dir="A"][data-theme="light"]', ST_LIGHT),
        stBlock('.lk-root[data-dir="A"][data-theme="light"]', { ...ST_LIGHT, '--lk-text-3': '#B0B8C0' }),
      ]],
      rule: 'V-09',
      msg: 'A light: --lk-text-3 на --lk-bg',
    },
    // WR-07: V-09 на другой паре, другом направлении, аватарах и при инвертированном сайдбаре
    {
      name: 'B dark: --lk-side-text-2 ниже порога',
      file: I,
      edits: [[
        stBlock('.lk-root[data-dir="B"][data-theme="dark"]', ST_DARK),
        stBlock('.lk-root[data-dir="B"][data-theme="dark"]', { ...ST_DARK, '--lk-side-text-2': '#3A3F44' }),
      ]],
      rule: 'V-09',
      msg: 'B dark: --lk-side-text-2 на --lk-side',
    },
    {
      name: 'A light: светло-серый сайдбар не инвертирован',
      file: I,
      edits: [[
        stBlock('.lk-root[data-dir="A"][data-theme="light"]', ST_LIGHT),
        stBlock('.lk-root[data-dir="A"][data-theme="light"]', { ...ST_LIGHT, '--lk-side': '#9AA0A6' }),
      ]],
      rule: 'V-09',
      msg: 'A light: --lk-text на --lk-side',
    },
    {
      name: 'V light: инвертированный сайдбар, слабый --lk-side-text-2',
      file: I,
      edits: [[
        stBlock('.lk-root[data-dir="V"][data-theme="light"]', ST_LIGHT),
        stBlock('.lk-root[data-dir="V"][data-theme="light"]', { ...ST_LIGHT, ...ST_SIDE_INVERTED, '--lk-side-text-2': '#4A5058' }),
      ]],
      rule: 'V-09',
      msg: 'V light: --lk-side-text-2 на --lk-side',
    },
    {
      name: 'белые инициалы на светлом аватаре',
      file: I,
      edits: [[stBlock('.lk-root[data-theme="light"]', stAvatars()), stBlock('.lk-root[data-theme="light"]', { ...stAvatars(), '--lk-avatar-3': '#FFD54F' })]],
      rule: 'V-09',
      msg: 'light: белые инициалы на --lk-avatar-3',
    },
    { name: 'дубль id символа', file: I, edits: [['id="tw-1f44e"', 'id="tw-1f44d"']], rule: 'V-10', msg: 'дубль id символа «tw-1f44d»' },
    {
      name: 'нет атрибуции CC-BY 4.0',
      file: I,
      edits: [['графика CC-BY 4.0', 'графика CC-BY 3.0'], ['лицензия CC-BY 4.0', 'лицензия CC-BY 3.0']],
      rule: 'V-10',
      msg: '«CC-BY 4.0» для Twemoji',
    },
  ];
}

/** Контр-мутанты: правки, после которых нарушений быть НЕ должно. */
export function selftestCounters() {
  return [
    { name: 'URL в HTML-комментарии', file: 'index.html', edits: [[stSlot('s1'), '<!-- https://github.com/x.js -->']] },
    { name: 'https в placeholder', file: 'index.html', edits: [[stSlot('s2'), '<input placeholder="https://trackly.example.local/x">']] },
    { name: 'URL и fetch в // комментарии JS', file: 'index.html', edits: [['var syn=1;', 'var syn=1; // https://github.com/x fetch(1)']] },
    { name: 'url(//) и @import в CSS-комментарии', file: 'index.html', edits: [[stSlot('s3'), '<style>/* url(//x) @import */ .m{color:red}</style>']] },
    { name: 'accept="*/*" без кода', file: 'index.html', edits: [[stSlot('s4'), '<input type="file" accept="*/*">']] },
    // IN-03: `<script>` в HTML-комментарии - не скрипт, его текст не идёт в node --check
    { name: '<script> в HTML-комментарии', file: 'index.html', edits: [[stSlot('s5'), '<!-- <script>var x=;</script> -->']] },
    { name: '<use href="#id">', file: 'index.html', edits: [[stSlot('s6'), '<svg><use href="#i-x"/><use xlink:href="#i-y"/></svg>']] },
    { name: 'data-src не src', file: 'index.html', edits: [[stSlot('s7'), '<i data-src="1" data-source="1"></i>']] },
    // WR-04: то, на чём новые правила V-07 НЕ должны срабатывать
    { name: 'sha256, версии, дата', file: 'index.html', edits: [[stSlot('s8'), `<p>${'0123456789abcdef'.repeat(4)} 1.5.0-phase45.1 131.0.2903.70 2026-12-05 12:30 16777216</p>`]] },
    { name: 'длинные числа в геометрии SVG', file: 'index.html', edits: [[stSlot('s9'), '<svg viewBox="0 0 1234567890 24"><path d="M123456789 0L1234567890123 1"/><polyline points="1234567890,1 2,3"/></svg>']] },
    { name: 'белый список во всех написаниях', file: 'index.html', edits: [[stSlot('s10'), '<p>И.И. Иванов, Петров&nbsp;П.П., Сидорова  А. В., Кузнецов Д.О.</p>']] },
    { name: 'вымышленные хост, ПК, профиль', file: 'index.html', edits: [[stSlot('s11'), String.raw`<p>https://trackly.example.local/x PC-EXAMPLE-01 C:\Users\ivanov\x /Users/ivanov/x file:// https://…</p>`]] },
    { name: 'свойства JS вида x.info / x.by', file: 'index.html', edits: [['var syn=1;', 'var syn={info:1,by:2,ru:3}; syn.info; syn.by; syn.ru;']] },
    // исключение V-09 для инвертированного сайдбара: тёмный сайдбар при светлой ленте - текст ленты на нём не меряется
    {
      name: 'V light: инвертированный сайдбар',
      file: 'index.html',
      edits: [[
        stBlock('.lk-root[data-dir="V"][data-theme="light"]', ST_LIGHT),
        stBlock('.lk-root[data-dir="V"][data-theme="light"]', { ...ST_LIGHT, ...ST_SIDE_INVERTED }),
      ]],
    },
    { name: 'вымышленное ФИО', file: 'index.html', edits: [[stSlot('m1'), '<p>Сидорова А.В.</p>']] },
  ];
}

/**
 * Мутант пойман, только если среди ОШИБОК есть нарушение нужного правила И с нужным сообщением:
 * иначе мутант «нет направления» засчитывался бы соседней под-проверкой того же правила (WR-07).
 */
function stCaught(hits, rule, msg) {
  if (!msg) throw new Error(`мутант правила ${rule} без msg: ожидаемое сообщение обязательно`);
  return hits.some((h) => h.level === 'error' && h.rule === rule && h.msg.includes(msg));
}

function stApply(base, edits, label, fails) {
  let text = base;
  for (const [anchor, to] of edits) {
    const n = text.split(anchor).length - 1;
    if (n !== 1) {
      fails.push(`${label}: якорь «${anchor}» встречается ${n} раз, нужно ровно 1`);
      return null;
    }
    text = text.replace(anchor, () => to);
  }
  return text;
}

export function selftest() {
  const fails = [];
  const bases = { 'index.html': selftestBaseIndex(), 'rubezh-1.html': selftestBaseRubezh() };

  for (const [file, src] of Object.entries(bases)) {
    for (const final of [true, false]) {
      const hits = checkSource(src, { file, final });
      const bad = hits.filter((h) => h.level === 'error');
      if (bad.length) fails.push(`чистая база ${file} (final=${final}) не чиста: ${bad.map((h) => `[${h.rule}] ${h.msg}`).join('; ')}`);
    }
  }

  let caught = 0;
  const mutants = selftestMutants();
  for (const m of mutants) {
    const text = stApply(bases[m.file], m.edits, `мутант «${m.name}»`, fails);
    if (text == null) continue;
    const hits = checkSource(text, { file: m.file, final: m.final ?? true });
    if (stCaught(hits, m.rule, m.msg)) caught++;
    else {
      const got = hits.filter((h) => h.level === 'error').map((h) => `[${h.rule}] ${h.msg}`).join('; ') || 'ничего';
      fails.push(`мутант «${m.name}» не пойман правилом ${m.rule} с сообщением «${m.msg}» (сработало: ${got})`);
    }
  }

  for (const c of selftestCounters()) {
    const text = stApply(bases[c.file], c.edits, `контр-мутант «${c.name}»`, fails);
    if (text == null) continue;
    const bad = checkSource(text, { file: c.file, final: true }).filter((h) => h.level === 'error');
    if (bad.length) fails.push(`контр-мутант «${c.name}» должен проходить: ${bad.map((h) => `[${h.rule}] ${h.msg}`).join('; ')}`);
  }

  // V-11: бинарь в каталоге прототипа + интеграция main() на временном каталоге
  const tmpRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'cp-selftest-'));
  const tmp = path.join(tmpRoot, 'phase', 'prototype');
  try {
    fs.mkdirSync(tmp, { recursive: true });
    for (const [f, s] of Object.entries(bases)) fs.writeFileSync(path.join(tmp, f), s);
    const quiet = (fn) => {
      const l = console.log;
      const e = console.error;
      console.log = () => {};
      console.error = () => {};
      try {
        return fn();
      } finally {
        console.log = l;
        console.error = e;
      }
    };
    if (quiet(() => main(['--final', `--dir=${tmp}`])) !== 0) fails.push('main(--final) на чистой базе должен вернуть 0');
    fs.writeFileSync(path.join(tmp, 'x.png'), 'x');
    if (!stCaught(checkDirFiles(tmp), 'V-11', 'бинарный файл «.png»')) fails.push('мутант «png в каталоге» не пойман V-11');
    else caught++;
    if (quiet(() => main(['--final', `--dir=${tmp}`])) !== 1) fails.push('main(--final) с png должен вернуть 1');
    fs.rmSync(path.join(tmp, 'x.png'));
    const bad = path.join(tmp, 'index.html');
    fs.writeFileSync(bad, stApply(bases['index.html'], [[stSlot('s1'), '<script src="x.js"></script>']], 'main-мутант', fails) ?? '');
    if (quiet(() => main(['--final', `--dir=${tmp}`])) !== 1) fails.push('main(--final) с мутантом должен вернуть 1');
    fs.writeFileSync(bad, bases['index.html']);

    // WR-02/WR-06/IN-01: отсутствие - ошибка; режимы и флаги
    const gone = path.join(tmpRoot, 'archived', 'prototype');
    const expect = (args, code, what) => {
      const got = quiet(() => main(args));
      if (got !== code) fails.push(`main(${args.join(' ')}) ${what}: ждали ${code}, получили ${got}`);
      else caught++;
    };
    expect(['--final', `--dir=${gone}`], 1, 'нет каталога прототипа');
    expect(['--all', `--dir=${gone}`], 1, 'нет каталога прототипа');
    expect(['--contrast', `--dir=${gone}`], 1, 'нет каталога прототипа');
    expect(['--privacy', `--dir=${gone}`], 1, 'нет каталога прототипа');
    expect(['--final', `--dir=${gone}`, '--allow-missing'], 0, 'явное --allow-missing');
    expect(['--privacy', `--dir=${tmp}`], 1, 'нет артефактов фазы рядом с prototype/');
    for (const n of PRIVACY_PHASE_FILES) fs.writeFileSync(path.join(tmpRoot, 'phase', n), '# Иванов И.И.\n');
    expect(['--privacy', `--dir=${tmp}`], 0, 'чистые артефакты фазы');
    fs.writeFileSync(path.join(tmpRoot, 'phase', '46-01-SUMMARY.md'), 'Образцов О.О. — пример мутанта\n');
    expect(['--privacy', `--dir=${tmp}`], 0, 'SUMMARY вне охвата --privacy');
    fs.writeFileSync(path.join(tmpRoot, 'phase', PRIVACY_PHASE_FILES[0]), 'Образцов О.О.\n');
    expect(['--privacy', `--dir=${tmp}`], 1, 'нарушение в артефакте фазы');
    expect(['--privacy', '--contrast', `--dir=${tmp}`], 2, 'два режима');
    expect(['--all', path.join(tmp, 'index.html')], 2, '--all с файлами');
    expect(['--final=1', `--dir=${tmp}`], 2, 'значение у булева флага');
    const eqDir = path.join(tmpRoot, 'a=b');
    fs.mkdirSync(eqDir);
    fs.writeFileSync(path.join(eqDir, 'APPROVAL.md'), '# x\n');
    expect([`--approval=${path.join(eqDir, 'APPROVAL.md')}`], 1, 'путь с «=» доходит до V-14');
  } finally {
    fs.rmSync(tmpRoot, { recursive: true, force: true });
  }

  const tmpBig = fs.mkdtempSync(path.join(os.tmpdir(), 'cp-selftest-big-'));
  // V-11: порог размера (сама функция и её подключение в scanFiles)
  if (stCaught(checkSize('index.html', MAX_HTML_BYTES + 1), 'V-11', '> 16 MiB')) caught++;
  else fails.push('мутант «html > 16 MiB» не пойман V-11');
  if (checkSize('index.html', MAX_HTML_BYTES).some((h) => h.level === 'error')) fails.push('ровно 16 MiB - не ошибка V-11');
  if (!checkSize('index.html', WARN_HTML_BYTES + 1).some((h) => h.level === 'warn')) fails.push('html > 2 MiB - warn V-11');
  {
    const big = path.join(tmpBig, 'index.html');
    fs.writeFileSync(big, Buffer.alloc(MAX_HTML_BYTES + 1, 0x20));
    if (stCaught(scanFiles([big]), 'V-11', '> 16 MiB')) caught++;
    else fails.push('мутант «файл > 16 MiB на диске» не пойман V-11 в scanFiles');
    fs.rmSync(tmpBig, { recursive: true, force: true });
  }

  // V-14 (WR-03): структура, цитата, sha256 против файлов и против коммита
  const apprFiles = Object.fromEntries(APPROVED_FILES.map((n) => [n, Buffer.from(bases[n])]));
  const stCommit = (hash, name) => (hash === 'def5678' ? Buffer.from(bases[name]) : undefined);
  const appr = (text, files = apprFiles, commitFile = stCommit) => checkApproval(text, '46-APPROVAL.md', { files, commitFile });
  const ST_APPROVAL = stApproval(bases);
  const apprClean = appr(ST_APPROVAL).filter((h) => h.level === 'error');
  if (apprClean.length) fails.push(`образец APPROVAL должен проходить V-14: ${apprClean.map((h) => h.msg).join('; ')}`);
  const idxSha = sha256(bases['index.html']);
  const apprMutants = [
    { name: 'нет «утверждаю»', edits: [['> утверждаю', '> ок']], msg: 'нет слова «утверждаю»' },
    { name: '«утверждаю» только в Рубеже 1', edits: [['> утверждаю', '> ок'], ['«Направление: А»', '«утверждаю»']], msg: 'нет слова «утверждаю»' },
    { name: '«не утверждаю»', edits: [['> утверждаю', '> не утверждаю']], msg: '«не утверждаю» - это отказ' },
    { name: '«неутверждаю»', edits: [['> утверждаю', '> Неутверждаю']], msg: '«не утверждаю» - это отказ' },
    { name: '«утверждаю» вне цитаты', edits: [['> утверждаю', '> ок'], ['Что утверждено: всё.', 'Что утверждено: утверждаю всё.']], msg: 'нет слова «утверждаю»' },
    { name: 'sha256 не совпадает с файлом', edits: [[`sha256 index.html: ${idxSha}`, `sha256 index.html: ${'0'.repeat(64)}`]], msg: 'sha256 index.html не совпадает с утверждённым' },
    { name: 'нет строки sha256', edits: [[`sha256 index.html: ${idxSha}`, '']], msg: 'нет строки «sha256 index.html' },
    { name: 'нет раздела Рубеж 1', edits: [['## Рубеж 1', '## Рубеж один']], msg: 'нет раздела «## Рубеж 1»' },
    { name: 'нет раздела Рубеж 2', edits: [['## Рубеж 2', '## Рубеж два']], msg: 'нет раздела «## Рубеж 2»' },
    { name: 'нет даты в Рубеже 2', edits: [['Дата: 2026-12-06', 'Дата: вчера']], msg: 'нет даты YYYY-MM-DD' },
    { name: 'нет коммита в Рубеже 2', edits: [['Коммит прототипа: def5678', 'Коммит прототипа: —']], msg: 'нет хэша в строке «Коммит прототипа»' },
    { name: 'нет артефакта в Рубеже 2', edits: [['Артефакт: https://example.org/artifact2', 'Артефакт: —']], msg: 'нет строки «Артефакт:»' },
  ];
  for (const m of apprMutants) {
    const text = stApply(ST_APPROVAL, m.edits, `мутант APPROVAL «${m.name}»`, fails);
    if (text == null) continue;
    if (stCaught(appr(text), 'V-14', m.msg)) caught++;
    else fails.push(`мутант APPROVAL «${m.name}» не пойман V-14 с «${m.msg}»: ${appr(text).map((h) => h.msg).join('; ') || 'ничего'}`);
  }
  // файл изменён после утверждения (sha в APPROVAL старый)
  const changed = { ...apprFiles, 'index.html': Buffer.from(`${bases['index.html']}<!-- правка -->\n`) };
  if (stCaught(appr(ST_APPROVAL, changed), 'V-14', 'sha256 index.html не совпадает с утверждённым')) caught++;
  else fails.push('мутант «прототип изменён после утверждения» не пойман V-14');
  if (stCaught(appr(ST_APPROVAL, { ...apprFiles, 'rubezh-1.html': null }), 'V-14', 'нет файла prototype/rubezh-1.html')) caught++;
  else fails.push('мутант «нет файла прототипа» не пойман V-14');
  const otherCommit = (hash, name) => (name === 'index.html' ? Buffer.from('другое') : stCommit(hash, name));
  if (stCaught(appr(ST_APPROVAL, apprFiles, otherCommit), 'V-14', 'sha256 index.html в коммите def5678 не совпадает')) caught++;
  else fails.push('мутант «в коммите другой файл» не пойман V-14');
  if (!stCaught(checkApproval(ST_APPROVAL), 'V-14', 'нет файлов прототипа для сверки')) fails.push('V-14 без файлов прототипа должен падать');
  if (appr(ST_APPROVAL, apprFiles, () => undefined).some((h) => h.level === 'error')) fails.push('недоступный коммит - warn, а не error');

  // V-15
  const names = [...new Set([...Object.keys(ST_LIGHT), ...Object.keys(ST_DARK)])];
  const ds = names.map((n) => `- ${n}`).join('\n');
  if (checkDsCoverage(bases['index.html'], `${ds}\n${ST_AVATARS.map((_, i) => `--lk-avatar-${i + 1}`).join('\n')}\n`).length) {
    fails.push('полное описание токенов должно проходить V-15');
  }
  const dsMiss = ds.replace('- --lk-focus', '- (убрано)');
  if (dsMiss === ds) fails.push('мутант V-15: якорь «- --lk-focus» не найден');
  else if (stCaught(checkDsCoverage(bases['index.html'], `${dsMiss}\n${ST_AVATARS.map((_, i) => `--lk-avatar-${i + 1}`).join('\n')}\n`), 'V-15', '--lk-focus')) caught++;
  else fails.push('мутант «токен не описан в ДС» не пойман V-15');

  if (fails.length) {
    for (const f of fails) console.error(`${TAG} selftest: ${f}`);
    console.error(`${TAG} selftest FAIL: ${fails.length} провалов`);
    return 1;
  }
  console.log(`${TAG} selftest PASS — ${caught} мутантов пойманы`);
  return 0;
}

// ---------- CLI ----------

const MODE_FLAGS = new Set(['--privacy', '--contrast', '--ds-coverage', '--approval']);
const KNOWN_FLAGS = new Set(['--selftest', '--all', '--final', '--allow-missing', ...MODE_FLAGS]);
/** Артефакты фазы рядом с prototype/, которые сканирует --privacy без аргументов (WR-06). */
export const PRIVACY_PHASE_FILES = ['46-APPROVAL.md', '46-LINK-DESIGN-SYSTEM.md'];

function usageError(msg) {
  console.error(`${TAG} ${msg}`);
  return 2;
}

function listProtoHtml(dir) {
  return walk(dir).filter((f) => f.toLowerCase().endsWith('.html')).sort();
}

/**
 * Каталог прототипа или его файлы не найдены. По умолчанию это ОШИБКА: при архивации фазы
 * гейт иначе молча выключается (WR-02). `--allow-missing` - явный выбор «ещё не создан».
 */
function missing(o, what) {
  if (o.allowMissing) {
    console.log(`${TAG} PASS — ${what} нет (--allow-missing)`);
    return 0;
  }
  console.error(`${TAG} FAIL: ${what} нет; каталог прототипа: ${o.dir} (переопределяется --dir=, ` +
    'отсутствие разрешает только --allow-missing)');
  return 1;
}

export function main(argv) {
  if (argv.includes('--selftest')) return selftest();
  const o = { all: false, final: false, allowMissing: false, mode: 'full', files: [], dir: PROTO_DIR, arg: null };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a.startsWith('--dir=')) {
      o.dir = path.resolve(a.slice(6));
      continue;
    }
    if (a.startsWith('--')) {
      // значение - всё после ПЕРВОГО «=» (IN-01: split('=') резал пути с «=»)
      const eq = a.indexOf('=');
      const flag = eq === -1 ? a : a.slice(0, eq);
      const val = eq === -1 ? undefined : a.slice(eq + 1);
      if (!KNOWN_FLAGS.has(flag)) return usageError(`неизвестный флаг ${a}`);
      if (val !== undefined && flag !== '--ds-coverage' && flag !== '--approval') return usageError(`флаг ${flag} без значения`);
      if (flag === '--all') o.all = true;
      else if (flag === '--final') o.final = true;
      else if (flag === '--allow-missing') o.allowMissing = true;
      else {
        if (o.mode !== 'full') return usageError(`режимы --${o.mode} и ${flag} взаимоисключающие`);
        o.mode = flag.slice(2);
        if (flag === '--ds-coverage' || flag === '--approval') {
          o.arg = val ?? argv[++i];
          if (!o.arg) return usageError(`${flag} требует файл`);
        }
      }
      continue;
    }
    o.files.push(path.resolve(a));
  }
  if (o.all && (o.files.length || o.mode !== 'full')) {
    return usageError('--all - весь каталог прототипа; с файлами и режимами не сочетается');
  }
  for (const f of [...o.files, ...(o.arg ? [path.resolve(o.arg)] : [])]) {
    if (!fs.existsSync(f)) return usageError(`нет файла ${f}`);
  }

  const finish = (hits, okMsg) => {
    const { errors } = report(hits);
    if (errors) {
      console.error(`${TAG} FAIL: ${errors} нарушений`);
      return 1;
    }
    console.log(`${TAG} PASS — ${okMsg}`);
    return 0;
  };

  if (o.mode === 'approval') {
    const p = path.resolve(o.arg);
    return finish(checkApproval(fs.readFileSync(p, 'utf8'), p, approvalContext(p)), 'APPROVAL в порядке: структура, цитата, sha256 файлов prototype/');
  }
  if (o.mode === 'ds-coverage') {
    const idx = path.join(o.dir, 'index.html');
    if (!fs.existsSync(idx)) return missing(o, idx);
    const p = path.resolve(o.arg);
    return finish(checkDsCoverage(fs.readFileSync(idx, 'utf8'), fs.readFileSync(p, 'utf8'), idx), 'все токены описаны');
  }
  if (o.mode === 'privacy') {
    let files = o.files;
    if (!files.length) {
      // Узкий охват: сам прототип (html, md) и артефакты фазы рядом с ним. Планы и SUMMARY
      // описывают мутанты словами; их стережёт чёрный список check-privacy (WR-06).
      if (!fs.existsSync(o.dir)) return missing(o, `каталога ${o.dir}`);
      const phase = path.dirname(o.dir);
      const extra = PRIVACY_PHASE_FILES.map((n) => path.join(phase, n));
      const absent = extra.filter((f) => !fs.existsSync(f));
      if (absent.length) return missing(o, absent.join(', '));
      files = [...walk(o.dir).filter((f) => /\.(?:md|html)$/i.test(f)).sort(), ...extra];
    }
    const hits = files.flatMap((f) => checkPrivacy(fs.readFileSync(f, 'utf8'), { file: f }));
    return finish(hits, `приватность: ${files.length} файл(ов) чисты`);
  }
  if (o.mode === 'contrast') {
    let files = o.files;
    if (!files.length) {
      files = APPROVED_FILES.map((n) => path.join(o.dir, n));
      const absent = files.filter((f) => !fs.existsSync(f));
      if (absent.length) return missing(o, absent.join(', '));
    }
    const all = [];
    for (const f of files) {
      const { hits, margins } = checkContrast(stripComments(fs.readFileSync(f, 'utf8')), f, o.final);
      all.push(...hits);
      const rows = [...margins.entries()].sort((a, b) => a[1].margin - b[1].margin);
      console.log(`${TAG} ${path.basename(f)}: минимальные запасы контраста (запас = значение - порог)`);
      for (const [k, v] of rows) {
        console.log(`  ${k}: ${v.ratio.toFixed(2)} (порог ${v.min}, запас ${v.margin.toFixed(2)}, ${v.where})`);
      }
    }
    return finish(all, 'контраст в норме');
  }

  // полный прогон
  let files = o.files;
  const useDir = !files.length;
  if (useDir) {
    files = listProtoHtml(o.dir);
    if (!files.length) return missing(o, `*.html в ${o.dir}`);
  }
  const hits = [];
  if (o.final && useDir) {
    for (const n of APPROVED_FILES) {
      if (!fs.existsSync(path.join(o.dir, n))) {
        hits.push({ file: n, line: 1, rule: 'V-03', msg: 'итоговый файл отсутствует', level: 'error' });
      }
    }
  }
  hits.push(...scanFiles(files, { final: o.final }));
  if (fs.existsSync(o.dir)) hits.push(...checkDirFiles(o.dir));
  return finish(hits, `${files.length} файл(ов) в порядке`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === __filename) {
  process.exit(main(process.argv.slice(2)));
}
