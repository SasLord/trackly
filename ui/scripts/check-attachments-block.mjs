#!/usr/bin/env node
// [check-attachments-block] Статический гейт блока «Вложения» (фаза 41.3, план 13).
//
// Что держит (сообщение начинается с кода правила в квадратных скобках):
//   [G0] защита от пропуска: каждый обязательный файл присутствует в наборе;
//        отсутствующий файл — красный, а не «нечего проверять»;
//   [G1] нигде в packages/attachments/src/*.svelte нет `{@html}` (имена файлов и людей
//        только интерполяцией; T-41.3-57);
//   [G2] intakeQueue подписан через onWsEvent на 'attachments_changed', а
//        AttachmentsBlock запускает подписку при монтировании (D-15/D-25);
//   [G3] каждый `<AttachmentViewer` стоит на верхнем уровне, а не внутри тела
//        чужого `<Modal>` (просмотрщик — соседний Modal, не вложенный);
//   [G4] intakeAllowed сравнивает глубину host-Modal с самым верхним
//        (`data-modal-depth`, `hostDepth === topDepth`), а handlePaste и
//        handleDrop зовут intakeAllowed() РАНЬШЕ enqueue( — по порядку исходника;
//   [G5] в handlePaste охрана редактируемой цели (`input, textarea` и
//        `isContentEditable`) стоит РАНЬШЕ intakeAllowed() и enqueue( (T-41.3-58);
//   [G6] api.ts: uploadAttachment и downloadAttachment не идут через apiCall
//        (на HTTP-пути он портит бинарное тело);
//   [G8] слушатель paste на window подключается только при canAttach;
//   [G9] (план 14) в каждой из четырёх карточек `<AttachmentsBlock` стоит РАНЬШЕ
//        первого заголовка истории (заявка «История», принтер «Журнал опросов»,
//        картридж «Журнал операций», просмотр места «История»);
//   [G10] (план 14) RequestDetail отбрасывает custom:attachment_* на клиенте и
//        берёт события вложений через attachments.history('request', ...);
//        CartridgeDetail тоже отбрасывает сырые custom:attachment_*.
//        Время записей «Истории» заявки - formatDateTimeShort, как в строках вложений: иначе в
//        одном списке UTC и местное время;
//   [G11] (UAT G1) attachmentUrl кодирует в convertFileSrc только id: строка
//        с `/` превращается в `%2F`, и схема trackly-att отвечает 404;
//   [G12] (UAT G5) коды событий истории совпадают с сервером: Rust отрезает
//        префикс `custom:attachment_`, а AttachmentHistory подписывает именно
//        added/deleted/restored/purged и не сравнивает с полной строкой;
//   [G13] (UAT G2) подпись автора/удалившего идёт через actorLabel (пустой id —
//        действие из приложения, а не удалённая учётная запись), литерал
//        «Пользователь удалён» в плитке и просмотрщике не встречается;
//   [G14] (41.5 D-16) плитка показывает значок «Из чата» по item.fromMessage.
//   [G15] (41.3-SECURITY набл. 7, quick 261121-hjw) iframe предпросмотра PDF в
//        AttachmentViewer либо несёт атрибут sandbox, либо рядом с ним (в
//        пределах 6 строк выше) стоит маркер принятого риска
//        `PDF-IFRAME-NO-SANDBOX: принятый риск 41.3-SECURITY.md` — одно из
//        двух. Замер 2026-11-21: Chrome и Edge (движок WebView2) не рендерят
//        PDF в iframe ни с одним вариантом sandbox, поэтому сейчас стоит маркер.
//
// Счёт имён слеп к порядку, поэтому G4/G5 сравнивают ПОЗИЦИИ в теле функции,
// а самопроверка (--selftest) включает мутации-перестановки, не только удаление.
//
// Запуск: node scripts/check-attachments-block.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { stripComments } from './_strip.mjs';

const TAG = '[check-attachments-block]';
const HERE = path.dirname(fileURLToPath(import.meta.url));
// Подсистема вложений живёт в пакете (план 17); карточки и Rust-сервис — по прежним путям.
const DIR = path.resolve(HERE, '../../packages/attachments/src');
const FEATURES = path.resolve(HERE, '../src/features');
// Карточки, во встраивание которых блок обязан попасть (план 14). Ключ в наборе
// файлов — `card:<имя>`, чтобы не путать с файлами каталога attachments.
const CARDS = {
  'card:RequestDetail.svelte': { rel: 'requests/RequestDetail.svelte', heading: 'История' },
  'card:PrinterDetail.svelte': {
    rel: 'printers/PrinterDetail.svelte',
    heading: 'Журнал опросов',
  },
  'card:CartridgeDetail.svelte': {
    rel: 'cartridges/CartridgeDetail.svelte',
    heading: 'Журнал операций',
  },
  'card:PlaceEntityViewModal.svelte': {
    rel: 'places/PlaceEntityViewModal.svelte',
    heading: 'История',
  },
};
// Серверная сторона контракта истории (G12).
const RUST_SERVICE = path.resolve(
  HERE,
  '../../crates/trackly-app/src/services/attachment_service.rs',
);
const REQUIRED = [
  'AttachmentsBlock.svelte',
  'intakeQueue.svelte.ts',
  'AttachmentTile.svelte',
  'AttachmentViewer.svelte',
  'AttachmentHistory.svelte',
  'api.ts',
  'rust:attachment_service.rs',
  ...Object.keys(CARDS),
];

/** Тело функции `name` (между фигурными скобками) либо null. */
function functionBody(text, name) {
  const m = new RegExp(`function\\s+${name}\\s*\\(`).exec(text);
  if (!m) return null;
  let i = m.index + m[0].length;
  let depth = 1;
  while (i < text.length && depth > 0) {
    if (text[i] === '(') depth++;
    else if (text[i] === ')') depth--;
    i++;
  }
  const open = text.indexOf('{', i);
  if (open === -1) return null;
  let d = 0;
  for (let j = open; j < text.length; j++) {
    if (text[j] === '{') d++;
    else if (text[j] === '}') {
      d--;
      if (d === 0) return text.slice(open + 1, j);
    }
  }
  return null;
}

/** Глубина вложенности `<Modal` ... `</Modal>` в позиции pos. */
function modalDepthAt(text, pos) {
  const re = /<Modal\b|<\/Modal>/g;
  let depth = 0;
  let m;
  while ((m = re.exec(text)) && m.index < pos) {
    if (m[0] === '</Modal>') depth--;
    else {
      // самозакрывающийся <Modal ... /> тела не имеет
      const end = text.indexOf('>', m.index);
      if (text[end - 1] !== '/') depth++;
    }
  }
  return depth;
}

/**
 * @param {Record<string,string>} files имя файла -> исходник
 * @returns {{code:string,msg:string}[]}
 */
export function check(files) {
  const v = [];
  for (const name of REQUIRED) {
    if (typeof files[name] !== 'string') {
      v.push({ code: 'G0', msg: `нет файла ${name} в наборе: гейту нечего проверять` });
    }
  }
  if (v.length > 0) return v;

  const src = {};
  for (const [name, text] of Object.entries(files)) src[name] = stripComments(text);

  for (const [name, text] of Object.entries(src)) {
    if (name.endsWith('.svelte') && !name.startsWith('card:') && /\{@html\b/.test(text)) {
      v.push({ code: 'G1', msg: `${name}: найден {@html}` });
    }
  }

  const block = src['AttachmentsBlock.svelte'];

  const queue = src['intakeQueue.svelte.ts'];

  if (!/onWsEvent\s*\(/.test(queue) || !/['"]attachments_changed['"]/.test(queue)) {
    v.push({ code: 'G2', msg: 'intakeQueue не подписан на attachments_changed через onWsEvent' });
  }
  if (!/onMount\(q\.start\)/.test(block)) {
    v.push({ code: 'G2', msg: 'AttachmentsBlock не запускает подписку: нет onMount(q.start)' });
  }

  const viewerRe = /<AttachmentViewer\b/g;
  let vm;
  let viewers = 0;
  while ((vm = viewerRe.exec(block))) {
    viewers++;
    if (modalDepthAt(block, vm.index) !== 0) {
      v.push({ code: 'G3', msg: '<AttachmentViewer внутри тела другого <Modal>' });
    }
  }
  if (viewers === 0) v.push({ code: 'G3', msg: 'в AttachmentsBlock нет <AttachmentViewer' });

  const intake = functionBody(block, 'intakeAllowed');
  if (
    intake === null ||
    !intake.includes('data-modal-depth') ||
    !/hostDepth\s*===\s*topDepth/.test(intake)
  ) {
    v.push({
      code: 'G4',
      msg: 'intakeAllowed не сравнивает глубину host-Modal с верхним (data-modal-depth, hostDepth === topDepth)',
    });
  }
  if (
    !/^\s*intakeAllowed,$/m.test(block) ||
    !/return canAttach && owner\.intakeAllowed\(\);/.test(
      functionBody(queue, 'intakeAllowed') ?? '',
    )
  ) {
    v.push({ code: 'G4', msg: 'очередь не спрашивает у AttachmentsBlock про верхнее окно' });
  }
  for (const fn of ['handlePaste', 'handleDrop']) {
    const body = functionBody(queue, fn);
    if (body === null) {
      v.push({ code: 'G4', msg: `нет функции ${fn}` });
      continue;
    }
    const guard = body.indexOf('intakeAllowed()');
    const enq = body.indexOf('enqueue(');
    if (guard === -1 || enq === -1 || guard > enq) {
      v.push({ code: 'G4', msg: `${fn}: intakeAllowed() должен стоять раньше enqueue(` });
    }
  }

  const paste = functionBody(queue, 'handlePaste');
  if (paste !== null) {
    const a = paste.indexOf('input, textarea');
    const b = paste.indexOf('isContentEditable');
    const guard = paste.indexOf('intakeAllowed()');
    const enq = paste.indexOf('enqueue(');
    if (a === -1 || b === -1 || enq === -1 || Math.max(a, b) > guard || Math.max(a, b) > enq) {
      v.push({
        code: 'G5',
        msg: 'handlePaste: охрана редактируемой цели (input, textarea / isContentEditable) должна стоять раньше intakeAllowed() и enqueue(',
      });
    }
  }

  const api = src['api.ts'];
  for (const fn of ['uploadAttachment', 'downloadAttachment']) {
    const body = functionBody(api, fn);
    if (body === null) v.push({ code: 'G6', msg: `api.ts: нет функции ${fn}` });
    else if (/\bapiCall\b/.test(body))
      v.push({ code: 'G6', msg: `api.ts: ${fn} идёт через apiCall` });
  }

  if (!/onpaste=\{\s*canAttach\s*\?\s*q\.handlePaste\s*:\s*undefined\s*\}/.test(block)) {
    v.push({ code: 'G8', msg: 'слушатель paste подключён не только при canAttach' });
  }

  for (const [key, card] of Object.entries(CARDS)) {
    const text = src[key];
    const at = text.indexOf('<AttachmentsBlock');
    const head = text.indexOf(`heading="${card.heading}"`);
    if (at === -1) {
      v.push({ code: 'G9', msg: `${card.rel}: нет <AttachmentsBlock` });
    } else if (head === -1 || at > head) {
      v.push({
        code: 'G9',
        msg: `${card.rel}: <AttachmentsBlock должен стоять раньше заголовка «${card.heading}»`,
      });
    }
  }

  const req = src['card:RequestDetail.svelte'];
  if (!/startsWith\(\s*['"]custom:attachment_['"]\s*\)/.test(req)) {
    v.push({ code: 'G10', msg: 'RequestDetail не отбрасывает custom:attachment_* на клиенте' });
  }
  if (!req.includes("attachments.history('request'")) {
    v.push({ code: 'G10', msg: "RequestDetail не зовёт attachments.history('request', ...)" });
  }
  if (!req.includes('{formatDateTimeShort(row.entry.createdAtUtc)}') || /getUTCHours/.test(req)) {
    v.push({ code: 'G10', msg: 'RequestDetail показывает время истории не так, как вложения' });
  }
  if (!/startsWith\(\s*['"]custom:attachment_['"]\s*\)/.test(src['card:CartridgeDetail.svelte'])) {
    v.push({ code: 'G10', msg: 'CartridgeDetail не отбрасывает custom:attachment_* на клиенте' });
  }

  const urlBody = functionBody(api, 'attachmentUrl');
  if (urlBody === null) {
    v.push({ code: 'G11', msg: 'api.ts: нет функции attachmentUrl' });
  } else {
    const calls = [...urlBody.matchAll(/convertFileSrc\(\s*([^,]+),/g)].map((m) => m[1].trim());
    if (calls.length === 0 || calls.some((arg) => arg !== 'String(id)')) {
      v.push({
        code: 'G11',
        msg: `api.ts: в convertFileSrc должен уходить только String(id), а не ${calls.join(', ') || 'ничего'} (иначе «/» станет %2F)`,
      });
    }
  }

  const rust = src['rust:attachment_service.rs'];
  if (!/strip_prefix\(\s*"custom:attachment_"\s*\)/.test(rust)) {
    v.push({
      code: 'G12',
      msg: 'attachment_service.rs: history() больше не отрезает префикс — сверить контракт с AttachmentHistory',
    });
  }
  const hist = src['AttachmentHistory.svelte'];
  for (const code of ['added', 'deleted', 'restored', 'purged']) {
    if (!new RegExp(`case\\s+'${code}'\\s*:`).test(hist)) {
      v.push({ code: 'G12', msg: `AttachmentHistory: нет подписи для кода '${code}'` });
    }
  }
  if (/['"]custom:attachment_/.test(hist)) {
    v.push({
      code: 'G12',
      msg: 'AttachmentHistory сравнивает с полной строкой custom:attachment_*, а сервер её не отдаёт',
    });
  }

  for (const name of ['AttachmentTile.svelte', 'AttachmentViewer.svelte']) {
    if (src[name].includes('Пользователь удалён')) {
      v.push({ code: 'G13', msg: `${name}: литерал «Пользователь удалён» вместо actorLabel()` });
    }
    if (!/actorLabel\(/.test(src[name])) {
      v.push({ code: 'G13', msg: `${name}: подпись автора не через actorLabel()` });
    }
  }
  const tile = src['AttachmentTile.svelte'];
  if (!/\{#if item\.fromMessage\}/.test(tile) || !tile.includes('Из чата')) {
    v.push({ code: 'G14', msg: 'AttachmentTile: нет значка «Из чата» по item.fromMessage (D-16)' });
  }
  v.push(...checkPdfIframe(files['AttachmentViewer.svelte'], src['AttachmentViewer.svelte']));
  return v;
}

/** Маркер принятого риска «iframe PDF без sandbox» (41.3-SECURITY.md, набл. 7). */
export const PDF_IFRAME_RISK_MARKER = 'PDF-IFRAME-NO-SANDBOX: принятый риск 41.3-SECURITY.md';

/** G15: iframe PDF — sandbox ИЛИ маркер принятого риска рядом (raw-текст: маркер — комментарий). */
function checkPdfIframe(raw, stripped) {
  const tagRe = /<iframe\b[^>]*>/g;
  const tags = [...stripped.matchAll(tagRe)];
  if (tags.length === 0) {
    return [{ code: 'G15', msg: 'AttachmentViewer: iframe предпросмотра PDF не найден' }];
  }
  const out = [];
  for (const m of tags) {
    if (/\ssandbox\b/.test(m[0])) continue;
    // stripComments сохраняет длину и переводы строк: индекс тот же, что в raw.
    const lineNo = raw.slice(0, m.index).split('\n').length;
    const lines = raw.split('\n');
    const window = lines.slice(Math.max(0, lineNo - 7), lineNo).join('\n');
    if (!window.includes(PDF_IFRAME_RISK_MARKER)) {
      out.push({
        code: 'G15',
        msg: 'AttachmentViewer: iframe PDF без sandbox и без маркера принятого риска (41.3-SECURITY.md, набл. 7)',
      });
    }
  }
  return out;
}

function readFiles(dir) {
  const out = {};
  for (const n of fs.readdirSync(dir)) {
    if (n.endsWith('.svelte') || n === 'api.ts' || n === 'intakeQueue.svelte.ts')
      out[n] = fs.readFileSync(path.join(dir, n), 'utf8');
  }
  for (const [key, card] of Object.entries(CARDS)) {
    const file = path.join(FEATURES, card.rel);
    if (fs.existsSync(file)) out[key] = fs.readFileSync(file, 'utf8');
  }
  if (fs.existsSync(RUST_SERVICE)) {
    out['rust:attachment_service.rs'] = fs.readFileSync(RUST_SERVICE, 'utf8');
  }
  return out;
}

function once(text, anchor, name) {
  const n = text.split(anchor).length - 1;
  if (n !== 1) {
    console.error(`${TAG} SELFTEST FAIL — якорь «${name}» встречается ${n} раз (нужен ровно 1)`);
    process.exit(1);
  }
}

function mutate(files, file, anchor, replacement, name) {
  once(files[file], anchor, name);
  return { ...files, [file]: files[file].replace(anchor, () => replacement) };
}

function selftest(files) {
  const base = check(files);
  if (base.length > 0) {
    console.error(
      `${TAG} SELFTEST FAIL — реальные файлы красные: ${base.map((x) => `[${x.code}] ${x.msg}`).join('; ')}`,
    );
    process.exit(1);
  }
  const B = 'AttachmentsBlock.svelte';
  const Q = 'intakeQueue.svelte.ts';
  const mutants = [
    {
      name: 'удалена охрана редактируемой цели в paste',
      expect: 'G5',
      make: () =>
        mutate(
          files,
          Q,
          "target.closest('input, textarea, [contenteditable]') || target.isContentEditable",
          'false',
          'paste guard',
        ),
    },
    {
      name: 'перестановка: enqueue раньше охраны в paste',
      expect: 'G5',
      make: () =>
        mutate(
          files,
          Q,
          'function handlePaste(e: globalThis.ClipboardEvent): void {',
          'function handlePaste(e: globalThis.ClipboardEvent): void {\n    enqueue([]);',
          'paste reorder',
        ),
    },
    {
      name: 'перестановка: enqueue раньше intakeAllowed в drop',
      expect: 'G4',
      make: () =>
        mutate(
          files,
          Q,
          'function handleDrop(e: globalThis.DragEvent): void {',
          'function handleDrop(e: globalThis.DragEvent): void {\n    enqueue([]);',
          'drop reorder',
        ),
    },
    {
      name: 'intakeAllowed больше не сравнивает глубину',
      expect: 'G4',
      make: () => mutate(files, B, 'return hostDepth === topDepth;', 'return true;', 'host depth'),
    },
    {
      name: 'добавлен {@html} в плитку',
      expect: 'G1',
      make: () =>
        mutate(
          files,
          'AttachmentTile.svelte',
          '<li class="tile" class:tile-missing={missing}>',
          '{@html item.originalName}<li class="tile" class:tile-missing={missing}>',
          'tile li',
        ),
    },
    {
      name: 'просмотрщик перенесён внутрь Modal',
      expect: 'G3',
      make: () =>
        mutate(
          files,
          B,
          '{#if q.confirmPurge}',
          '<Modal open={true} title="x" onClose={() => {}}><AttachmentViewer items={[]} startId={null} open={false} onClose={() => {}} /></Modal>{#if q.confirmPurge}',
          'viewer in modal',
        ),
    },
    {
      name: 'снята подписка на attachments_changed',
      expect: 'G2',
      make: () =>
        mutate(files, Q, "ev.type === 'attachments_changed'", "ev.type === 'other'", 'ws type'),
    },
    {
      name: 'блок не запускает подписку',
      expect: 'G2',
      make: () => mutate(files, B, 'onMount(q.start);', '', 'ws start'),
    },
    {
      name: 'очередь не спрашивает про верхнее окно',
      expect: 'G4',
      make: () =>
        mutate(
          files,
          Q,
          'return canAttach && owner.intakeAllowed();',
          'return canAttach;',
          'owner intake',
        ),
    },
    {
      name: 'блок разрешает приём всегда',
      expect: 'G4',
      make: () =>
        mutate(
          files,
          B,
          '    intakeAllowed,\n',
          '    intakeAllowed: () => true,\n',
          'block intake',
        ),
    },
    {
      name: 'загрузка пошла через apiCall',
      expect: 'G6',
      make: () =>
        mutate(
          files,
          'api.ts',
          'const form = new FormData();',
          "void apiCall('attachments_upload', {});\n    const form = new FormData();",
          'api upload',
        ),
    },
    {
      name: 'paste подключён всегда',
      expect: 'G8',
      make: () =>
        mutate(
          files,
          B,
          'onpaste={canAttach ? q.handlePaste : undefined}',
          'onpaste={q.handlePaste}',
          'paste attach',
        ),
    },
    ...Object.entries(CARDS).map(([key, card]) => ({
      name: `блок переставлен после заголовка «${card.heading}» (${card.rel})`,
      expect: 'G9',
      make: () =>
        mutate(
          files,
          key,
          '<AttachmentsBlock',
          `<DetailSection heading="${card.heading}"></DetailSection><AttachmentsBlock`,
          `order ${key}`,
        ),
    })),
    {
      name: 'RequestDetail не фильтрует сырые custom:attachment_',
      expect: 'G10',
      make: () =>
        mutate(
          files,
          'card:RequestDetail.svelte',
          "!e.action.startsWith('custom:attachment_')",
          'true',
          'request filter',
        ),
    },
    {
      name: 'RequestDetail не берёт события через attachments.history',
      expect: 'G10',
      make: () =>
        mutate(
          files,
          'card:RequestDetail.svelte',
          "attachments.history('request', id)",
          "attachments.history('device', id)",
          'request history call',
        ),
    },
    {
      name: 'RequestDetail показывает время истории своим форматом',
      expect: 'G10',
      make: () =>
        mutate(
          files,
          'card:RequestDetail.svelte',
          '{formatDateTimeShort(row.entry.createdAtUtc)}',
          '{formatFullDate(row.entry.createdAtUtc)}',
          'request history time',
        ),
    },
    {
      name: 'CartridgeDetail не фильтрует сырые custom:attachment_',
      expect: 'G10',
      make: () =>
        mutate(
          files,
          'card:CartridgeDetail.svelte',
          "!e.action.startsWith('custom:attachment_')",
          'true',
          'cartridge filter',
        ),
    },
    {
      name: 'в convertFileSrc ушёл путь с «/» (G1 UAT)',
      expect: 'G11',
      make: () =>
        mutate(
          files,
          'api.ts',
          "`${convertFileSrc(String(id), 'trackly-att')}/${kind}`",
          "convertFileSrc(`${id}/${kind}`, 'trackly-att')",
          'url id only',
        ),
    },
    {
      name: 'сервер перестал отрезать префикс действия',
      expect: 'G12',
      make: () =>
        mutate(
          files,
          'rust:attachment_service.rs',
          '.strip_prefix("custom:attachment_")',
          '.strip_prefix("")',
          'rust strip',
        ),
    },
    {
      name: 'история снова ждёт полную строку custom:attachment_added',
      expect: 'G12',
      make: () =>
        mutate(
          files,
          'AttachmentHistory.svelte',
          "case 'added':",
          "case 'custom:attachment_added':",
          'history added',
        ),
    },
    {
      name: 'плитка снова пишет «Пользователь удалён» для пустого автора',
      expect: 'G13',
      make: () =>
        mutate(
          files,
          'AttachmentTile.svelte',
          'actorLabel(item.uploadedByName, item.uploadedById)',
          "item.uploadedByName ?? 'Пользователь удалён'",
          'tile actor',
        ),
    },
    {
      name: 'просмотрщик снова пишет «Пользователь удалён» для пустого автора',
      expect: 'G13',
      make: () =>
        mutate(
          files,
          'AttachmentViewer.svelte',
          'actorLabel(current.uploadedByName, current.uploadedById)',
          "current.uploadedByName ?? 'Пользователь удалён'",
          'viewer actor',
        ),
    },
    {
      name: 'плитка потеряла значок «Из чата»',
      expect: 'G14',
      make: () =>
        mutate(
          files,
          'AttachmentTile.svelte',
          '{#if item.fromMessage}',
          '{#if false}',
          'tile from-chat',
        ),
    },
    {
      name: 'iframe PDF: убраны и sandbox, и маркер принятого риска',
      expect: 'G15',
      make: () =>
        mutate(
          files,
          'AttachmentViewer.svelte',
          PDF_IFRAME_RISK_MARKER,
          'просто комментарий',
          'viewer pdf risk marker',
        ),
    },
    {
      name: 'iframe PDF: маркер уехал далеко от iframe',
      expect: 'G15',
      make: () => {
        const moved = mutate(
          files,
          'AttachmentViewer.svelte',
          PDF_IFRAME_RISK_MARKER,
          'просто комментарий',
          'viewer pdf risk marker (move)',
        );
        return {
          ...moved,
          'AttachmentViewer.svelte': `<!-- ${PDF_IFRAME_RISK_MARKER} -->\n${moved['AttachmentViewer.svelte']}`,
        };
      },
    },
    {
      name: 'пропал файл карточки (не «пропуск», а красный)',
      expect: 'G0',
      make: () => {
        const copy = { ...files };
        delete copy['card:PrinterDetail.svelte'];
        return copy;
      },
    },
    {
      name: 'пропал файл очереди (не «пропуск», а красный)',
      expect: 'G0',
      make: () => {
        const copy = { ...files };
        delete copy[Q];
        return copy;
      },
    },
    {
      name: 'пропал файл блока (не «пропуск», а красный)',
      expect: 'G0',
      make: () => {
        const copy = { ...files };
        delete copy[B];
        return copy;
      },
    },
  ];
  let bad = 0;
  // G15, вторая ветка «одно из двух»: sandbox без маркера — зелёный.
  {
    const noMarker = mutate(
      files,
      'AttachmentViewer.svelte',
      PDF_IFRAME_RISK_MARKER,
      'просто комментарий',
      'viewer pdf risk marker (sandbox branch)',
    );
    const withSandbox = mutate(
      noMarker,
      'AttachmentViewer.svelte',
      '<iframe class="pdf"',
      '<iframe sandbox="" class="pdf"',
      'viewer pdf iframe tag',
    );
    const g15 = check(withSandbox).filter((x) => x.code === 'G15');
    console.log(
      `${TAG} контроль «sandbox без маркера»: ${g15.length === 0 ? 'зелёный' : 'КРАСНЫЙ (ошибка гейта)'}`,
    );
    if (g15.length !== 0) bad++;
  }
  for (const m of mutants) {
    const codes = check(m.make()).map((x) => x.code);
    const ok = codes.includes(m.expect);
    console.log(`${TAG} мутант «${m.name}»: ${ok ? 'обнаружен' : 'НЕ ОБНАРУЖЕН'} [${m.expect}]`);
    if (!ok) bad++;
  }
  if (bad > 0) process.exit(1);
  console.log(`${TAG} SELFTEST PASS — реальные файлы зелёные, ${mutants.length} мутантов красные`);
}

function main() {
  let files;
  try {
    files = readFiles(DIR);
  } catch {
    console.error(`${TAG} FAIL — [G0] каталог ${DIR} не читается`);
    process.exit(1);
  }
  if (process.argv.includes('--selftest')) return selftest(files);
  const violations = check(files);
  if (violations.length > 0) {
    for (const x of violations) console.error(`${TAG} FAIL — [${x.code}] ${x.msg}`);
    process.exit(1);
  }
  console.log(`${TAG} PASS — 0 нарушений`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
