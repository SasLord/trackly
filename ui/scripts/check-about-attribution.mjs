#!/usr/bin/env node
// [check-about-attribution] Гейт атрибуции Twemoji в UI Trackly (DBT-03, D-09).
//
// ЗАЧЕМ. Лицензия CC-BY 4.0 требует указывать автора эмодзи. Строка живёт в разделе
// «Настройки» → «О программе»; её удаление (или отключение раздела) ничем другим не ловится.
//
// Правила:
//   [A1] в AboutSettings.svelte вне комментариев есть «Twemoji (CC-BY 4.0»;
//   [A2] там же есть адрес creativecommons.org/licenses/by/4.0;
//   [A3] SettingsPage импортирует и рендерит AboutSettings;
//   [A4] ключ about есть и в SECTIONS (SettingsSubNav), и в SECTION_KEYS (SettingsPage).
// Отсутствие любого из трёх файлов — нарушение [A0].
//
// Чего гейт НЕ видит: стоит ли фраза в разметке, а не в неиспользуемой строке скрипта;
// видна ли она на экране.
//
// Usage:
//   node scripts/check-about-attribution.mjs                # реальный ui/
//   node scripts/check-about-attribution.mjs --src=<dir>    # копия каталога ui/
//   node scripts/check-about-attribution.mjs --selftest     # мутанты копии реальных файлов
//
// Zero-dependency: только node:fs/node:os/node:path/node:url.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { stripComments } from './_strip.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const TAG = '[check-about-attribution]';
const UI_ROOT = path.resolve(__dirname, '..');

const ABOUT = 'src/features/settings/AboutSettings.svelte';
const SUBNAV = 'src/features/settings/SettingsSubNav.svelte';
const PAGE = 'src/pages/SettingsPage.svelte';

export function check(uiRoot) {
  const failures = [];
  const read = (rel) => {
    try {
      return stripComments(fs.readFileSync(path.join(uiRoot, rel), 'utf8'));
    } catch {
      failures.push(`[A0] файл не читается: ${rel}`);
      return null;
    }
  };
  const about = read(ABOUT);
  const subnav = read(SUBNAV);
  const page = read(PAGE);

  if (about !== null) {
    // Перенос строки форматером фразу не разрывает.
    if (!about.replace(/\s+/g, ' ').includes('Twemoji (CC-BY 4.0')) {
      failures.push(`[A1] ${ABOUT}: нет фразы «Twemoji (CC-BY 4.0»`);
    }
    if (!about.includes('creativecommons.org/licenses/by/4.0')) {
      failures.push(`[A2] ${ABOUT}: нет адреса текста лицензии`);
    }
  }
  if (page !== null) {
    if (!/import\s+AboutSettings\s+from\s+'[^']*\/AboutSettings\.svelte'/.test(page)) {
      failures.push(`[A3] ${PAGE}: AboutSettings не импортирован`);
    }
    if (!/<AboutSettings[\s/>]/.test(page)) {
      failures.push(`[A3] ${PAGE}: AboutSettings не рендерится`);
    }
    const keys = page.match(/const SECTION_KEYS\s*=\s*\[([^\]]*)\]/);
    if (!keys || !/'about'/.test(keys[1])) {
      failures.push(`[A4] ${PAGE}: в SECTION_KEYS нет ключа about`);
    }
  }
  if (subnav !== null) {
    const sections = subnav.match(/const SECTIONS\s*=\s*\[([^\]]*)\]/);
    if (!sections || !/key:\s*'about'/.test(sections[1])) {
      failures.push(`[A4] ${SUBNAV}: в SECTIONS нет ключа about`);
    }
  }
  return failures;
}

// ---------------------------------------------------------------------------
// Self-test: мутанты копии трёх реальных файлов
// ---------------------------------------------------------------------------

function copyUi(from) {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'check-about-'));
  for (const rel of [ABOUT, SUBNAV, PAGE]) {
    fs.mkdirSync(path.dirname(path.join(tmp, rel)), { recursive: true });
    fs.copyFileSync(path.join(from, rel), path.join(tmp, rel));
  }
  return tmp;
}

function mutate(root, rel, from, to) {
  const p = path.join(root, rel);
  const src = fs.readFileSync(p, 'utf8');
  const count = src.split(from).length - 1;
  if (count !== 1) throw new Error(`якорь в ${rel} встречается ${count} раз, нужен 1: ${from}`);
  fs.writeFileSync(p, src.replace(from, to));
}

const PHRASE = 'Эмодзи: Twemoji (CC-BY 4.0, jdecked/twemoji).';

const MUTANTS = [
  {
    name: 'фраза атрибуции удалена',
    apply: (root) => mutate(root, ABOUT, PHRASE, 'Эмодзи.'),
    code: '[A1]',
  },
  {
    name: 'фраза осталась только в комментарии',
    apply: (root) => mutate(root, ABOUT, PHRASE, `<!-- ${PHRASE} -->`),
    code: '[A1]',
  },
  {
    name: 'тег рендера AboutSettings удалён',
    apply: (root) => mutate(root, PAGE, '<AboutSettings />', ''),
    code: '[A3]',
  },
  {
    name: 'ключ about убран из SECTION_KEYS',
    apply: (root) => mutate(root, PAGE, "'ad', 'about']", "'ad']"),
    code: '[A4]',
  },
  {
    name: 'ключ about убран из SECTIONS',
    apply: (root) => mutate(root, SUBNAV, "{ key: 'about', label: 'О программе' },", ''),
    code: '[A4]',
  },
];

function selftest(from) {
  const problems = [];
  const run = (name, fn) => {
    let tmp = null;
    try {
      tmp = copyUi(from);
      fn(tmp);
    } catch (e) {
      problems.push(`${name}: ${e.message}`);
    } finally {
      if (tmp) fs.rmSync(tmp, { recursive: true, force: true });
    }
  };
  run('контроль', (tmp) => {
    const failures = check(tmp);
    if (failures.length > 0) {
      problems.push(`контроль (немутированная копия) красный: ${failures.join(' | ')}`);
    }
  });
  for (const mu of MUTANTS) {
    run(`мутант «${mu.name}»`, (tmp) => {
      mu.apply(tmp);
      const failures = check(tmp);
      if (!failures.some((f) => f.startsWith(mu.code))) {
        problems.push(
          `мутант «${mu.name}» не пойман кодом ${mu.code}: ${failures.join(' | ') || 'зелёный'}`,
        );
      } else {
        console.log(`${TAG} мутант «${mu.name}»: пойман ${mu.code}`);
      }
    });
  }
  return problems;
}

function main() {
  const srcArg = process.argv.find((a) => a.startsWith('--src='));
  const root = srcArg ? path.resolve(srcArg.slice('--src='.length)) : UI_ROOT;
  if (process.argv.includes('--selftest')) {
    const problems = selftest(root);
    if (problems.length > 0) {
      console.error(`${TAG} SELFTEST FAIL:`);
      for (const p of problems) console.error(`  ${p}`);
      process.exit(1);
    }
    console.log(`${TAG} selftest OK — контроль зелёный, ${MUTANTS.length} мутантов красные`);
    return;
  }
  const failures = check(root);
  if (failures.length > 0) {
    console.error(`${TAG} FAIL:`);
    for (const f of failures) console.error(`  ${f}`);
    process.exit(1);
  }
  console.log(`${TAG} OK — атрибуция Twemoji на месте`);
}

main();
