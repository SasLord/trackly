#!/usr/bin/env node
// [check-chat-reveal] Гейт G-11 (Фаза 49, план 34): показ UNC/file-пути в Проводнике из чата.
// Структурный: рантайм кнопки доказывает только живая проверка (R-27).
//
// Держит:
//   [R1] openPath/openPathLabel в chatHost.ts присваиваются только в ТЕЛЕ if-блока на
//        __TAURI_INTERNALS__ (тело вырезается подсчётом скобок, а не «индекс после гарда»),
//        литерал `const host: ChatHost = {` их не содержит, setChatHost получает `host`;
//   [R2] вызов именно apiCall('reveal_share_path', ...); без plugin-shell/window.open/openExternal/bindings;
//   [R3] в блоке openPath адрес не попадает в pushToast/console;
//   [R4] LinkConfirm: openPath выходит по !isPath, кнопка стоит под host.openPath, подпись из openPathLabel;
//   [R5] ChatHost объявляет openPath? и openPathLabel?;
//   [R6] текст тоста — details.message (не err.message с префиксом «validation [path]:»).
//
// Usage: node scripts/check-chat-reveal.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const TAG = '[check-chat-reveal]';
const FILES = {
  host: path.resolve(__dirname, '../../packages/chat/src/host.ts'),
  confirm: path.resolve(__dirname, '../../packages/chat/src/render/LinkConfirm.svelte'),
  chatHost: path.resolve(__dirname, '../src/features/chat/chatHost.ts'),
};

/** Текст между `{` на позиции `open` и парной `}`; `null`, если пары нет. */
function braceBody(text, open) {
  if (text[open] !== '{') return null;
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === '{') depth++;
    else if (text[i] === '}') {
      depth--;
      if (depth === 0) return text.slice(open + 1, i);
    }
  }
  return null;
}

export function check(src) {
  const bad = [];
  const ch = src.chatHost;

  // R1: присваивания openPath/openPathLabel только в теле if-блока с __TAURI_INTERNALS__.
  const guard = ch.match(
    /if \(typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window\) \{/,
  );
  const body = guard ? braceBody(ch, guard.index + guard[0].length - 1) : null;
  if (!guard) bad.push('[R1] нет условия на __TAURI_INTERNALS__ вокруг openPath');
  else if (body === null) bad.push('[R1] тело if-блока __TAURI_INTERNALS__ не разобрано');
  for (const name of ['host.openPath = ', 'host.openPathLabel = ']) {
    const total = ch.split(name).length - 1;
    const inside = body === null ? 0 : body.split(name).length - 1;
    if (total !== 1 || inside !== 1) {
      bad.push(
        `[R1] «${name.trim()}» вне тела условия __TAURI_INTERNALS__ (всего ${total}, внутри ${inside})`,
      );
    }
  }
  const lit = ch.match(/const host: ChatHost = \{/);
  const litBody = lit ? braceBody(ch, lit.index + lit[0].length - 1) : null;
  if (litBody === null) bad.push('[R1] литерал `const host: ChatHost = {` не найден');
  else if (/openPath/.test(litBody)) bad.push('[R1] openPath задан безусловно в литерале хоста');
  if ((ch.match(/setChatHost\(/g) ?? []).length !== 1 || !ch.includes('setChatHost(host);')) {
    bad.push('[R1] setChatHost вызывается не ровно один раз с `host`');
  }

  // Блок openPath: от присваивания до конца тела if.
  const at = body === null ? -1 : body.indexOf('host.openPath = ');
  const block = at >= 0 ? body.slice(at) : '';
  if (!block) bad.push('[R2] блок openPath не найден');

  // R2
  if ((ch.match(/apiCall\('reveal_share_path'/g) ?? []).length !== 1) {
    bad.push("[R2] ожидался ровно один вызов apiCall('reveal_share_path'");
  }
  for (const f of ['plugin-shell', 'window.open', 'openExternal', 'bindings']) {
    if (ch.includes(f)) bad.push(`[R2] chatHost.ts содержит запрещённое «${f}»`);
  }

  // R3
  if (/pushToast\([^)]*\$\{|pushToast\([^)]*\bpath\b|console\./.test(block)) {
    bad.push('[R3] адрес попал в тост или консоль');
  }

  // R6: человеческий текст только из details.message (WR-01).
  if (!/details\?\.message/.test(block)) bad.push('[R6] текст тоста не из details.message');
  if (/\berr\??\.message\b/.test(block)) {
    bad.push('[R6] в тост идёт err.message с техническим префиксом');
  }

  // R4
  const cf = src.confirm;
  const fn = cf.match(/function openPath\(\) \{[\s\S]*?\n {2}\}/);
  if (!fn || !/!isPath/.test(fn[0])) bad.push('[R4] LinkConfirm.openPath без выхода по !isPath');
  if (!/\{#if host\.openPath\}[\s\S]*?onclick=\{openPath\}/.test(cf)) {
    bad.push('[R4] кнопка не стоит под {#if host.openPath}');
  }
  if (!cf.includes('host.openPathLabel')) bad.push('[R4] подпись не из host.openPathLabel');

  // R5
  if (!/openPath\?\(/.test(src.host)) bad.push('[R5] в host.ts нет openPath?');
  if (!/openPathLabel\?:/.test(src.host)) bad.push('[R5] в host.ts нет openPathLabel?');
  return bad;
}

function load() {
  return Object.fromEntries(Object.entries(FILES).map(([k, p]) => [k, fs.readFileSync(p, 'utf8')]));
}

const MUTANTS = [
  {
    name: 'гард isTauri снят',
    file: 'chatHost',
    from: "if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {",
    to: 'if (true) {',
    expect: 'R1',
  },
  {
    name: 'openPath в литерале host (безусловно)',
    file: 'chatHost',
    from: '    onUnauthorized: () => {',
    to: '    openPath: () => {},\n    onUnauthorized: () => {',
    expect: 'R1',
  },
  {
    name: 'присваивание openPath вынесено за закрывающую } блока if',
    file: 'chatHost',
    from: '    host.openPath = (path: string) => {',
    to: '  }\n  {\n    host.openPath = (path: string) => {',
    expect: 'R1',
  },
  {
    name: 'повторное присваивание openPath после блока if',
    file: 'chatHost',
    from: '  setChatHost(host);',
    to: '  host.openPath = () => {};\n  setChatHost(host);',
    expect: 'R1',
  },
  {
    name: 'setChatHost получает литерал с openPath',
    file: 'chatHost',
    from: '  setChatHost(host);',
    to: '  setChatHost({ ...host, openPath: () => {} });',
    expect: 'R1',
  },
  {
    name: 'вместо reveal_share_path вызван plugin-shell open',
    file: 'chatHost',
    from: "apiCall('reveal_share_path', { path })",
    to: "import('@tauri-apps/plugin-shell').then((m) => m.open(path))",
    expect: 'R2',
  },
  {
    name: 'адрес в тосте',
    file: 'chatHost',
    from: "pushToast('error', text);",
    to: "pushToast('error', `${text} ${path}`);",
    expect: 'R3',
  },
  {
    name: 'гард isPath снят в LinkConfirm',
    file: 'confirm',
    from: 'if (href === null || !isPath) return;',
    to: 'if (href === null) return;',
    expect: 'R4',
  },
  {
    name: 'кнопка без условия host.openPath',
    file: 'confirm',
    from: '{#if host.openPath}',
    to: '{#if true}',
    expect: 'R4',
  },
  {
    name: 'текст тоста из err.message вместо details.message',
    file: 'chatHost',
    from: 'const human = err?.details?.message;',
    to: 'const human = err?.message;',
    expect: 'R6',
  },
];

function selftest() {
  const base = load();
  const failures = [];
  const baseBad = check(base);
  if (baseBad.length) failures.push(`исходники красные до мутации: ${baseBad.join('; ')}`);
  for (const m of MUTANTS) {
    const count = base[m.file].split(m.from).length - 1;
    if (count !== 1) {
      failures.push(`«${m.name}»: якорь найден ${count} раз (нужен ровно 1)`);
      continue;
    }
    const mutated = { ...base, [m.file]: base[m.file].replace(m.from, () => m.to) };
    const bad = check(mutated);
    if (!bad.some((b) => b.startsWith(`[${m.expect}]`))) {
      failures.push(`«${m.name}»: мутант не пойман (ожидался ${m.expect})`);
    } else console.log(`${TAG} мутант пойман: ${m.name}`);
  }
  if (failures.length) {
    console.error(`${TAG} selftest красный:\n  ${failures.join('\n  ')}`);
    process.exit(1);
  }
  console.log(`${TAG} selftest OK (${MUTANTS.length} мутантов)`);
}

if (process.argv.includes('--selftest')) selftest();
else {
  const bad = check(load());
  if (bad.length) {
    console.error(`${TAG} нарушения:\n  ${bad.join('\n  ')}`);
    process.exit(1);
  }
  console.log(`${TAG} OK`);
}
