#!/usr/bin/env node
// [check-release-isolation] Гейт изоляции выпусков Trackly и Trackly Link (D-11, D-20).
//
// Зачем: выпуск Link не должен ни запускаться тегами Trackly (v*.*.*), ни публиковать
// GitHub Release, ни задевать release.yml. Нарушение молча ломает релиз Trackly или
// публикует недоделанный Link, поэтому условие держится гейтом в ci-fast.
//
// Правила (комментарии `#` в workflow до проверок отбрасываются):
//   [I0] оба файла (release.yml, release-link.yml) существуют и непусты;
//   [I1] у release.yml on.push.tags содержит только `v*.*.*`;
//   [I2] у release-link.yml все теги начинаются с `link-v`, паттерна `v*.*.*` нет;
//   [I3] glob-сопоставление в духе GitHub (`*` не пересекает `/`, паттерн покрывает
//        имя тега целиком): `v1.4.0` — release.yml да, release-link.yml нет;
//        `link-v0.1.0` — release-link.yml да, release.yml нет;
//   [I4] release-link.yml: есть верхнеуровневый `contents: read` и upload-artifact;
//        releaseId, releaseDraft, createRelease, softprops запрещены всегда. Публикация
//        (`gh release`, tagName, `contents: write`) допустима ТОЛЬКО в job `publish` с
//        `if:` по refs/tags/link-v; tagName начинается с link-v, `gh release create`
//        ссылается на "$GITHUB_REF_NAME" или link-v (D-11, UPD-07);
//   [I5] в release-link.yml нет `--features heic` и vcpkg (Link не линкует libheif);
//   [I6] в release.yml нет `link-app`, `link-v`, `crates/link-app`;
//   [I7] секреты подписи в release-link.yml доступны только тегу link-v* и ручному запуску
//        с main (WR-08): шаг с `secrets.TAURI_SIGNING*` имеет `if:` с refs/tags/link-v и
//        refs/heads/main; каждая строка с `secrets.LINK_SIGN_PFX*` содержит то же условие.
//
// Чего не видит: фактическую работу GitHub-фильтров (проверяется только текст и
// собственная модель glob) и сам запуск workflow — это dry-run плана 19.
//
// Self-test (`--selftest`): мутанты на строках реальных файлов; каждый обязан дать
// своё правило. Мутатор требует РОВНО одно вхождение якоря, иначе мутация могла бы
// сработать не там, где задумано.
//
// Zero-dependency: node:fs, node:path, node:url.
//
// Usage:
//   node scripts/check-release-isolation.mjs
//   node scripts/check-release-isolation.mjs --selftest

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, '..');
const TAG = '[check-release-isolation]';
const TRACKLY_REL = '.github/workflows/release.yml';
const LINK_REL = '.github/workflows/release-link.yml';

/** Убирает строки-комментарии и хвостовые `# ...` (в кавычках `#` у нас не встречается). */
function stripComments(text) {
  return text
    .split('\n')
    .map((l) => l.replace(/(^|\s)#.*$/, ''))
    .join('\n');
}

/** Теги из on.push.tags: блочный список или inline `[a, b]`. */
function parseTags(text) {
  const lines = stripComments(text).split('\n');
  const tags = [];
  for (let i = 0; i < lines.length; i++) {
    const inline = lines[i].match(/^\s*tags:\s*\[(.*)\]\s*$/);
    if (inline) {
      for (const t of inline[1].split(',')) {
        const v = t.trim().replace(/^['"]|['"]$/g, '');
        if (v) tags.push(v);
      }
      continue;
    }
    if (/^\s*tags:\s*$/.test(lines[i])) {
      for (let j = i + 1; j < lines.length; j++) {
        const m = lines[j].match(/^\s*-\s*['"]?([^'"\s]+)['"]?\s*$/);
        if (!m) {
          if (lines[j].trim() === '') continue;
          break;
        }
        tags.push(m[1]);
      }
    }
  }
  return tags;
}

/** Модель glob GitHub: `**` — что угодно, `*` — без `/`; совпадение по всему имени. */
function globMatches(pattern, name) {
  let re = '';
  for (let i = 0; i < pattern.length; i++) {
    const c = pattern[i];
    if (c === '*') {
      if (pattern[i + 1] === '*') {
        re += '.*';
        i++;
      } else re += '[^/]*';
    } else re += c.replace(/[.+^${}()|[\]\\?]/g, '\\$&');
  }
  return new RegExp(`^${re}$`).test(name);
}

const matchesAny = (patterns, name) => patterns.some((p) => globMatches(p, name));

/** Делит workflow на верхнеуровневую часть и job'ы (ключи с отступом в 2 пробела под `jobs:`). */
function splitJobs(text) {
  const lines = text.split('\n');
  const idx = lines.findIndex((x) => /^jobs:\s*$/.test(x));
  if (idx === -1) return { top: text, jobs: {} };
  const jobs = {};
  let cur = null;
  for (const line of lines.slice(idx + 1)) {
    const m = line.match(/^ {2}([A-Za-z0-9_-]+):\s*$/);
    if (m) {
      cur = m[1];
      jobs[cur] = '';
    } else if (cur) jobs[cur] += line + '\n';
  }
  return { top: lines.slice(0, idx).join('\n'), jobs };
}

/** Правило I4 (текст без комментариев). */
function checkI4(l) {
  const v = [];
  for (const bad of ['releaseId', 'releaseDraft', 'createRelease', 'softprops']) {
    if (l.includes(bad)) v.push(`[I4] release-link.yml содержит «${bad}»`);
  }
  const { top, jobs } = splitJobs(l);
  if (!/^permissions:\s*\n\s+contents: read\s*$/m.test(top))
    v.push('[I4] release-link.yml: верхнеуровневые permissions должны быть «contents: read»');
  if (/contents: write/.test(top)) v.push('[I4] release-link.yml: «contents: write» на верхнем уровне');
  if (!l.includes('upload-artifact')) v.push('[I4] release-link.yml: нет upload-artifact');
  if (/gh release|tagName/.test(top)) v.push('[I4] release-link.yml: публикация вне job publish (верхний уровень)');

  for (const [name, body] of Object.entries(jobs)) {
    const publishing = /gh release|tagName|contents: write/.test(body);
    if (!publishing) continue;
    if (name !== 'publish') {
      v.push(`[I4] release-link.yml: публикация (gh release/tagName/contents: write) вне job publish (job «${name}»)`);
      continue;
    }
    if (!/^ {4}if:.*refs\/tags\/link-v/m.test(body))
      v.push('[I4] release-link.yml: job publish без `if:` по refs/tags/link-v');
    for (const m of body.matchAll(/tagName:\s*['"]?([^'"\s]+)/g)) {
      if (!m[1].startsWith('link-v')) v.push(`[I4] release-link.yml: tagName «${m[1]}» не начинается с link-v`);
    }
    const bl = body.split('\n');
    bl.forEach((line, i) => {
      if (!line.includes('gh release create')) return;
      let stmt = line;
      for (let j = i; j < bl.length && /[\\`]\s*$/.test(bl[j]); j++) stmt += ' ' + (bl[j + 1] ?? '');
      if (!/GITHUB_REF_NAME|link-v/.test(stmt))
        v.push('[I4] release-link.yml: `gh release create` без "$GITHUB_REF_NAME" или link-v');
    });
  }
  return v;
}

/** Правило I7 (WR-08): подпись только для тега link-v* и ручного запуска с main. */
function checkI7(l) {
  const v = [];
  const condOk = (t) => t.includes('refs/tags/link-v') && t.includes('refs/heads/main');
  for (const line of l.split('\n')) {
    if (line.includes('secrets.LINK_SIGN_PFX') && !condOk(line))
      v.push(`[I7] release-link.yml: секрет Authenticode без условия main/link-v в той же строке: ${line.trim()}`);
  }
  for (const step of l.split(/^ {6}- /m)) {
    if (!step.includes('secrets.TAURI_SIGNING')) continue;
    const ifLine = step.split('\n').find((x) => /^ {8}if:/.test(x)) ?? '';
    if (!condOk(ifLine))
      v.push('[I7] release-link.yml: шаг с ключом обновлений без `if:` по refs/tags/link-v и refs/heads/main');
  }
  return v;
}

/** Возвращает список нарушений вида `[Ix] текст`. */
function check(trackly, link) {
  const v = [];
  if (!trackly || !trackly.trim()) v.push(`[I0] ${TRACKLY_REL} отсутствует или пуст`);
  if (!link || !link.trim()) v.push(`[I0] ${LINK_REL} отсутствует или пуст`);
  if (v.length) return v;

  const tTags = parseTags(trackly);
  const lTags = parseTags(link);
  if (tTags.length !== 1 || tTags[0] !== 'v*.*.*')
    v.push(`[I1] release.yml: теги должны быть ровно ['v*.*.*'], найдено [${tTags.join(', ')}]`);

  if (lTags.length === 0) v.push('[I2] release-link.yml: нет push.tags');
  for (const t of lTags) {
    if (!t.startsWith('link-v')) v.push(`[I2] release-link.yml: тег «${t}» не начинается с link-v`);
  }
  if (lTags.includes('v*.*.*')) v.push('[I2] release-link.yml: есть паттерн v*.*.*');

  if (!matchesAny(tTags, 'v1.4.0')) v.push('[I3] v1.4.0 не совпал с release.yml');
  if (matchesAny(lTags, 'v1.4.0')) v.push('[I3] v1.4.0 совпал с release-link.yml');
  if (!matchesAny(lTags, 'link-v0.1.0')) v.push('[I3] link-v0.1.0 не совпал с release-link.yml');
  if (matchesAny(tTags, 'link-v0.1.0')) v.push('[I3] link-v0.1.0 совпал с release.yml');

  const l = stripComments(link);
  v.push(...checkI4(l));

  for (const bad of ['--features heic', 'vcpkg']) {
    if (l.includes(bad)) v.push(`[I5] release-link.yml содержит «${bad}»`);
  }

  v.push(...checkI7(l));

  const t = stripComments(trackly);
  for (const bad of ['link-app', 'link-v', 'crates/link-app']) {
    if (t.includes(bad)) v.push(`[I6] release.yml содержит «${bad}»`);
  }
  return v;
}

function readOrNull(rel) {
  try {
    return fs.readFileSync(path.join(REPO_ROOT, rel), 'utf8');
  } catch {
    return null;
  }
}

const PUBLISH_FIXTURE = `name: release-link
on:
  push:
    tags:
      - 'link-v*.*.*'
permissions:
  contents: read
jobs:
  build:
    runs-on: windows-latest
    steps:
      - uses: actions/upload-artifact@v4
  publish:
    if: startsWith(github.ref, 'refs/tags/link-v')
    needs: build
    runs-on: ubuntu-latest
    permissions:
      contents: write
    steps:
      - run: gh release create "$GITHUB_REF_NAME" --draft
      - run: echo mark
        with:
          tagName: link-v1.0.0
`;

function selftest() {
  const trackly = readOrNull(TRACKLY_REL);
  const link = readOrNull(LINK_REL);
  let failed = 0;
  const expect = (name, cond) => {
    console.log(`${cond ? 'ok  ' : 'FAIL'} ${name}`);
    if (!cond) failed++;
  };
  const mutate = (text, anchor, repl) => {
    const n = text.split(anchor).length - 1;
    if (n !== 1) throw new Error(`якорь «${anchor}» встречается ${n} раз(а), нужно ровно 1`);
    return text.replace(anchor, repl);
  };
  const has = (list, rule) => list.some((x) => x.startsWith(rule));

  expect('реальные файлы: PASS', check(trackly, link).length === 0);
  expect(
    'пустой release-link.yml: [I0]',
    has(check(trackly, ''), '[I0]'),
  );
  expect(
    'мутант: release-link.yml с тегом v*.*.* -> [I2]',
    has(check(trackly, mutate(link, "'link-v*.*.*'", "'v*.*.*'")), '[I2]'),
  );
  expect(
    'мутант: release-link.yml с softprops -> [I4]',
    has(
      check(trackly, mutate(link, 'contents: read', 'contents: read\n  # x\n  uses: softprops/action-gh-release')),
      '[I4]',
    ),
  );
  expect(
    'мутант: release-link.yml с releaseId -> [I4]',
    has(check(trackly, mutate(link, 'contents: read', 'contents: read\n  releaseId: 1')), '[I4]'),
  );
  expect(
    'мутант: release.yml упоминает link-app -> [I6]',
    has(check(mutate(trackly, 'projectPath: crates/trackly-app', 'projectPath: crates/link-app'), link), '[I6]'),
  );
  expect(
    'мутант: release.yml с лишним тегом -> [I1]',
    has(check(mutate(trackly, "- 'v*.*.*'", "- 'v*.*.*'\n      - 'x*'"), link), '[I1]'),
  );
  expect(
    'мутант: release-link.yml с vcpkg -> [I5]',
    has(check(trackly, mutate(link, 'contents: read', 'contents: read\n  VCPKG: vcpkg')), '[I5]'),
  );
  expect(
    'комментарий с softprops не считается',
    check(trackly, mutate(link, 'contents: read', 'contents: read\n  # softprops')).length === 0,
  );
  // Публикация (D-11, UPD-07): корректный fixture зелёный, мутанты красные.
  // Каждый якорь обязан встречаться в fixture РОВНО один раз (mutate это проверяет).
  const pf = PUBLISH_FIXTURE;
  expect('fixture публикации из job publish: PASS', check(trackly, pf).length === 0);
  expect(
    'мутант: publish без if refs/tags/link-v -> [I4]',
    has(check(trackly, mutate(pf, "    if: startsWith(github.ref, 'refs/tags/link-v')\n", '')), '[I4]'),
  );
  expect(
    'мутант: contents: write в верхнем permissions -> [I4]',
    has(check(trackly, mutate(pf, 'permissions:\n  contents: read', 'permissions:\n  contents: write')), '[I4]'),
  );
  expect(
    'мутант: tagName без link-v -> [I4]',
    has(check(trackly, mutate(pf, 'tagName: link-v1.0.0', 'tagName: v1.0.0')), '[I4]'),
  );
  expect(
    'мутант: softprops в publish -> [I4]',
    has(check(trackly, mutate(pf, '      - run: echo mark', '      - uses: softprops/action-gh-release@v2')), '[I4]'),
  );
  expect(
    'мутант: contents: write в job build -> [I4]',
    has(check(trackly, mutate(pf, '    runs-on: windows-latest', '    runs-on: windows-latest\n    permissions:\n      contents: write')), '[I4]'),
  );
  expect(
    'мутант: gh release create без ссылки на тег -> [I4]',
    has(check(trackly, mutate(pf, '"$GITHUB_REF_NAME"', 'latest')), '[I4]'),
  );
  expect(
    'мутант: gh release в реальном workflow вне publish -> [I4]',
    has(check(trackly, mutate(link, 'contents: read', 'contents: read\n  X: gh release create v1')), '[I4]'),
  );
  // WR-08: подпись только для main / тега.
  const COND = "(startsWith(github.ref, 'refs/tags/link-v') || (github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main'))";
  const SIGN_HEAD = `        if: \${{ ${COND} }}\n        shell: bash\n        env:\n          TAURI_SIGNING_PRIVATE_KEY:`;
  expect(
    'мутант: Sign descriptor без if: -> [I7]',
    has(check(trackly, mutate(link, SIGN_HEAD, '        shell: bash\n        env:\n          TAURI_SIGNING_PRIVATE_KEY:')), '[I7]'),
  );
  expect(
    'мутант: if: Sign descriptor без refs/heads/main -> [I7]',
    has(
      check(
        trackly,
        mutate(link, SIGN_HEAD, "        if: ${{ startsWith(github.ref, 'refs/tags/link-v') }}\n        shell: bash\n        env:\n          TAURI_SIGNING_PRIVATE_KEY:"),
      ),
      '[I7]',
    ),
  );
  expect(
    'мутант: пароль PFX без условия -> [I7]',
    has(check(trackly, mutate(link, `\${{ ${COND} && secrets.LINK_SIGN_PFX_PASSWORD || '' }}`, '${{ secrets.LINK_SIGN_PFX_PASSWORD }}')), '[I7]'),
  );
  expect(
    'мутант: детект PFX без условия -> [I7]',
    has(
      check(
        trackly,
        mutate(link, `LINK_SIGN_PFX_BASE64: \${{ ${COND} && secrets.LINK_SIGN_PFX_BASE64 || '' }}\n        run: |`, 'LINK_SIGN_PFX_BASE64: ${{ secrets.LINK_SIGN_PFX_BASE64 }}\n        run: |'),
      ),
      '[I7]',
    ),
  );
  if (failed) {
    console.error(`${TAG} selftest: провалено ${failed}`);
    process.exit(1);
  }
  console.log(`${TAG} selftest: PASS`);
}

if (process.argv.includes('--selftest')) {
  selftest();
} else {
  const violations = check(readOrNull(TRACKLY_REL), readOrNull(LINK_REL));
  if (violations.length) {
    for (const x of violations) console.error(`${TAG} ${x}`);
    process.exit(1);
  }
  console.log(`${TAG} PASS`);
}
