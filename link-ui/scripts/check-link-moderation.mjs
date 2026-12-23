#!/usr/bin/env node
// [check-link-moderation] Структурный гейт каркаса «Модерации» в Link (фаза 52, план 46; D-25).
//
// Правила (комментарии вырезаются; отсутствие файла — нарушение, не SKIP):
//   [LM1]  пункт меню «Модерация» только внутри {#if canModerate}; App передаёт признак сервера;
//   [LM2]  App держит ChatView смонтированным и скрытым (hidden + CSS, не {#if}), сверка режима
//          запускается только через startModeration(); App слушает уход окна в трей и возврат;
//   [LM3]  в link-ui/src нет собственных имён вызовов chatmod_* мимо @trackly/chatmod/modApi;
//   [LM4]  баннер: LkCallout warning с иконкой eye, общий текст и «Выключить», крестика нет;
//   [LM5]  накрывающие слои в components/moderation не на --lk-sunken и --lk-side (R-2);
//   [LM6]  в components/moderation нет нативного select, слова «Создатель», цветовых литералов;
//   [LM18] строка «нет связи» ровно одна и только в ModerationScreen; «Выключить» в баннере
//          неактивна без связи.
//
// Поведение (эффекты, offline, трей) держит ui/scripts/check-mode-sync-effect.mjs.
// Чего гейт не видит: визуальный результат и WebView2 (проверяется вручную).
//
// Usage:
//   node scripts/check-link-moderation.mjs [--root=<копия репозитория>]
//   node scripts/check-link-moderation.mjs --selftest

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { stripComments } from './check-link-layout.mjs';

const TAG = '[check-link-moderation]';
const __filename = fileURLToPath(import.meta.url);
const REPO = path.resolve(path.dirname(__filename), '..', '..');

const SRC = 'link-ui/src';
const APP = `${SRC}/App.svelte`;
const MENU = `${SRC}/components/AccountMenu.svelte`;
const DIR = `${SRC}/components/moderation`;
const SCREEN = `${DIR}/ModerationScreen.svelte`;
const BANNER = `${DIR}/ModBanner.svelte`;
const TEXTS = 'packages/chatmod/src/texts.ts';
const OFFLINE_LINE = 'Нет связи с сервером — действия модерации недоступны.';

function walk(dir, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) walk(p, out);
    else out.push(p);
  }
  return out;
}

export function check(root) {
  const violations = [];
  const need = (ok, msg) => {
    if (!ok) violations.push(msg);
  };
  const read = (rel, code) => {
    const p = path.join(root, rel);
    if (!fs.existsSync(p)) {
      violations.push(`[${code}] нет файла ${rel}`);
      return null;
    }
    return stripComments(fs.readFileSync(p, 'utf8'));
  };
  const files = walk(path.join(root, SRC))
    .filter((f) => /\.(svelte|ts)$/.test(f))
    .map((f) => [
      path.relative(root, f).split(path.sep).join('/'),
      stripComments(fs.readFileSync(f, 'utf8')),
    ]);

  const menu = read(MENU, 'LM1');
  const app = read(APP, 'LM2');
  if (menu !== null) {
    const items = menu.match(/>Модерация<\/button>/g) ?? [];
    const guarded = /\{#if canModerate\}(?:(?!\{\/if\})[\s\S])*?>Модерация<\/button>/.test(menu);
    need(items.length === 1 && guarded, '[LM1] AccountMenu: «Модерация» не под {#if canModerate}');
    need(
      /canModerate = false,/.test(menu),
      '[LM1] AccountMenu: по умолчанию пункт должен быть скрыт',
    );
  }
  if (app !== null) {
    need(
      /const canModerate = \$derived\(moderation\.canModerate\)/.test(app) &&
        /<AccountMenu[\s\S]*?\{canModerate\}/.test(app),
      '[LM1] App: признак меню не из moderation.canModerate',
    );
    need(
      /<div class="chat-pane" hidden=\{screenOpen\}>\s*<ChatView \/>\s*<\/div>/.test(app),
      '[LM2] App: ChatView не скрытый атрибутом hidden контейнер',
    );
    need(
      !/\{#if[^}]*\}\s*(<div[^>]*>\s*)?<ChatView/.test(app) &&
        !/\{:else[^}]*\}\s*(<div[^>]*>\s*)?<ChatView/.test(app),
      '[LM2] App: ChatView монтируется по условию — чат выгружается вместе с экраном',
    );
    need(
      /&\[hidden\]\s*\{\s*display:\s*none;/.test(app),
      '[LM2] App: нет правила [hidden] { display: none } — скрытый чат остаётся на экране',
    );
    need(
      /return startModeration\(\);/.test(app) && !/startModeSync/.test(app),
      '[LM2] App: сверка режима не через startModeration()',
    );
    need(
      /'link-window-hidden',[^;]*onWindowHidden\(\)/.test(app),
      '[LM2] App: уход окна в трей не стирает чужое',
    );
    need(
      /'link-window-focus',[\s\S]{0,80}?onWindowShown\(\)/.test(app),
      '[LM2] App: возврат окна не перечитывает вкладку',
    );
    need(
      /\{#if investigationOn\}<ModBanner \/>\{\/if\}/.test(app),
      '[LM4] App: нет баннера режима',
    );
    need(
      /const investigationOn = \$derived\(canModerate && modeStore\.state === 'on'\)/.test(app),
      '[LM4] App: баннер выводится не из права и modeStore.state',
    );
  }

  for (const [rel, src] of files) {
    need(!/chatmod_[a-z]/.test(src), `[LM3] ${rel}: имя вызова chatmod_* мимо modApi`);
    if (rel !== SCREEN)
      need(
        !src.includes('действия модерации недоступны'),
        `[LM18] ${rel}: вторая строка «нет связи»`,
      );
  }

  const banner = read(BANNER, 'LM4');
  if (banner !== null) {
    need(
      /<LkCallout tone="warning" align="center" icon="eye">/.test(banner),
      '[LM4] ModBanner: не LkCallout warning с иконкой eye',
    );
    need(/\{MODE_BANNER_TEXT\}/.test(banner), '[LM4] ModBanner: нет общего текста баннера');
    need(/>\{MODE_BANNER_OFF_BUTTON\}<\/LkButton/.test(banner), '[LM4] ModBanner: нет «Выключить»');
    need(/setEnabled\(false\)/.test(banner), '[LM4] ModBanner: кнопка не выключает режим');
    need(
      (banner.match(/<LkButton/g) ?? []).length === 1 &&
        !/<button|name="x"|name="close"|Закрыть|Скрыть/.test(banner),
      '[LM4] ModBanner: лишняя кнопка или крестик',
    );
    need(
      /disabled=\{moderation\.offline\}/.test(banner),
      '[LM18] ModBanner: «Выключить» активна без связи',
    );
  }
  const texts = read(TEXTS, 'LM4');
  if (texts !== null)
    need(
      /MODE_BANNER_OFF_BUTTON = 'Выключить'/.test(texts),
      '[LM4] texts.ts: подпись кнопки баннера не «Выключить»',
    );

  const screen = read(SCREEN, 'LM18');
  if (screen !== null)
    need(
      screen.split(OFFLINE_LINE).length === 2 &&
        /\{#if moderation\.offline\}\s*<p class="offline">Нет связи/.test(screen),
      '[LM18] ModerationScreen: строка «нет связи» должна быть ровно одна и только в offline',
    );

  const mod = files.filter(([rel]) => rel.startsWith(`${DIR}/`));
  need(mod.length >= 6, `[LM6] в ${DIR} меньше 6 файлов — гейт вакуумный`);
  for (const [rel, src] of mod) {
    const style = [...src.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((m) => m[1]).join('\n');
    for (const block of style.match(/\{[^{}]*\}/g) ?? []) {
      const covering = /position:\s*(absolute|fixed)|\binset:/.test(block);
      need(
        !(covering && /background[^;]*var\(--lk-(sunken|side)\b/.test(block)),
        `[LM5] ${rel}: накрывающий слой на --lk-sunken / --lk-side`,
      );
    }
    need(!/<select\b/i.test(src), `[LM6] ${rel}: нативный select`);
    need(!/Создател/.test(src), `[LM6] ${rel}: слово «Создатель»`);
    need(
      !/#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(/.test(style),
      `[LM6] ${rel}: цветовой литерал в <style>`,
    );
  }
  return { violations };
}

function copyTree() {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'link-moderation-'));
  for (const rel of [SRC, TEXTS]) {
    const to = path.join(tmp, rel);
    fs.mkdirSync(path.dirname(to), { recursive: true });
    fs.cpSync(path.join(REPO, rel), to, { recursive: true });
  }
  return tmp;
}

function selftest() {
  // [код, файл, якорь (ровно один раз), замена]
  const mutants = [
    ['LM1', MENU, '{#if canModerate}', '{#if true}'],
    // перестановка: пункт вынесен за условие
    [
      'LM1',
      MENU,
      '{#if canModerate}\n        <button type="button" role="menuitem" onclick={doModeration}>Модерация</button>',
      '<button type="button" role="menuitem" onclick={doModeration}>Модерация</button>\n      {#if canModerate}',
    ],
    [
      'LM2',
      APP,
      '<div class="chat-pane" hidden={screenOpen}>',
      '{#if !screenOpen}<div class="chat-pane">',
    ],
    ['LM2', APP, 'display: none;', 'display: flex;'],
    ['LM2', APP, 'return startModeration();', 'return startModeSync();'],
    ['LM2', APP, '() => onWindowHidden()', '() => {}'],
    ['LM3', APP, 'followLinkState(st);', "followLinkState(st);\n    void api('chatmod_mode_get');"],
    ['LM4', BANNER, 'tone="warning"', 'tone="info"'],
    ['LM4', BANNER, '>{MODE_BANNER_OFF_BUTTON}</LkButton', '>×</LkButton'],
    ['LM4', BANNER, '</LkCallout>', '<button aria-label="Закрыть">×</button></LkCallout>'],
    [
      'LM5',
      SCREEN,
      '  .waiting {\n    flex: 1;',
      '  .waiting {\n    position: absolute;\n    background: var(--lk-sunken);\n    flex: 1;',
    ],
    ['LM6', SCREEN, '<h1>', '<select></select><h1>'],
    ['LM6', SCREEN, '<h1>', '<h1 title="Создатель">'],
    [
      'LM6',
      SCREEN,
      '    color: var(--lk-text-2);\n  }\n\n  .waiting',
      '    color: #777777;\n  }\n\n  .waiting',
    ],
    ['LM18', BANNER, 'disabled={moderation.offline}', ''],
    ['LM18', SCREEN, '{#if moderation.offline}', '{#if false}'],
    ['LM18', BANNER, '<div class="banner">', `<div class="banner" title="${OFFLINE_LINE}">`],
  ];
  const base = check(REPO);
  if (base.violations.length) {
    console.error(`${TAG} selftest: чистое дерево уже красное:\n${base.violations.join('\n')}`);
    process.exit(1);
  }
  let bad = 0;
  const run = (label, code, mutate) => {
    const tmp = copyTree();
    const ok = mutate(tmp) && check(tmp).violations.some((v) => v.startsWith(`[${code}]`));
    console.log(`  ${ok ? 'ok  ' : 'FAIL'} мутант [${code}] ${label}`);
    if (!ok) bad++;
    fs.rmSync(tmp, { recursive: true, force: true });
  };
  for (const [code, rel, from, to] of mutants) {
    run(`${rel}: «${from.split('\n')[0]}»`, code, (tmp) => {
      const p = path.join(tmp, rel);
      const src = fs.readFileSync(p, 'utf8');
      const n = src.split(from).length - 1;
      if (n !== 1) {
        console.error(`  ANCHOR ${rel}: «${from}» встречается ${n} раз (нужно ровно 1)`);
        return false;
      }
      fs.writeFileSync(
        p,
        src.replace(from, () => to),
      );
      return true;
    });
  }
  run('нет ModBanner.svelte', 'LM4', (tmp) => {
    fs.rmSync(path.join(tmp, BANNER));
    return true;
  });
  if (bad) {
    console.error(`${TAG} selftest: провалов ${bad}`);
    process.exit(1);
  }
  console.log(`${TAG} selftest: все мутанты пойманы (${mutants.length + 1})`);
}

if (process.argv[1] === __filename) {
  if (process.argv.includes('--selftest')) selftest();
  else {
    const arg = process.argv.find((a) => a.startsWith('--root='));
    const { violations } = check(arg ? path.resolve(arg.slice(7)) : REPO);
    if (violations.length) {
      console.error(`${TAG} FAIL\n${violations.join('\n')}`);
      process.exit(1);
    }
    console.log(`${TAG} PASS`);
  }
}
