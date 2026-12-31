#!/usr/bin/env node
// [check-request-flow] Гейт UI раунда 2 фазы 41.4 (D-35 / D-36 / D-37).
//
// Структурный: рантайм (выбор созданной заявки, переход по ссылке) он не доказывает —
// svelte-check и build его тоже не видят; живая проверка в UAT.
//
// Правила:
//  [A] historyLabels.ts / RequestDetail: mergedIntoId() отдаёт relatedRequestId только для
//      'repair_merged_into'; в истории Button variant="link" внутри
//      {#if mergedIntoId(...)} зовёт openRequest(...); onMerged зовёт openRequest,
//      а не openRepairRequest напрямую.
//  [B] RequestDetail: .description-text :global(.field-value) { white-space: pre-wrap },
//      класс description-text стоит на обёртке DetailField label="Описание" (обе ветки).
//  [C] RequestFormModal: каждый onSuccess( с аргументом, в ветке repair — res.request (41.6-04: с признаком joined).
//      RequestsPage: onSuccess формы присваивает selectedId из аргумента и не зовёт
//      handleStatusFilterChange; RequestDetail получает onOpenRequest, ставящий selectedId.
//  [D] RepairSendModal: receiverName предзаполняется из lastReceiverName.
//  [E] RequestsPage (D-40): ошибка чтения выбранной заявки идёт через
//      handleSelectedLoadError; он берёт решение selectedErrorAction по коду отказа ДО
//      сырого pushToast('error', ...), снимает выбор и показывает info-тост; каждый
//      requests.get(...) страницы имеет такой обработчик.
//  [F] RequestFormModal (D-41): пояснение FORM_TEXTS.printer.empty («Нет доступных принтеров…») стоит внутри
//      {#if printersLoaded && availablePrinters.length === 0}, без printersLoading в
//      условии; printersLoaded = true только сразу после await requests.printerOptions()
//      (не в finally); клиентского отбора availablePrinters (.filter/.slice) нет:
//      область принтеров определяет сервер.
//  [G] RequestFormModal (R2-3): внутри блока `if (isOpen && !_wasOpen) {` есть
//      `repairDevices = [];` и `repairLoadGen += 1`; в loadRepairDevices присваивание
//      `repairDevices =` стоит под проверкой `gen === repairLoadGen` (проверка раньше).
//      RepairAssignDeviceModal: эффект зовёт repairs.deviceOptions() после
//      `if (!open) return;` и без кэширующего `devices.length`.
//  [H] RequestDetail (Фаза 57, D-02): условия «Отменить заявку» прежние - ровно три кнопки; правило Link
//      (canCancelRequest) здесь не действует; repairFresh берётся из isRepairFresh(curState).
//
// Usage:
//   node scripts/check-request-flow.mjs
//   node scripts/check-request-flow.mjs --selftest

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { stripComments } from './_strip.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const DIR = path.resolve(__dirname, '../src/features/requests');
const LABELS = path.resolve(__dirname, '../../packages/requests/src/historyLabels.ts');
const ACCESS = path.resolve(__dirname, '../../packages/requests/src/requestsAccess.ts');
const TEXTS = path.resolve(__dirname, '../../packages/requests/src/form/requestForm.ts');
const TAG = '[check-request-flow]';

/** @returns {string[]} нарушения */
export function check({ detail, labels, form, texts, page, send, assign, access }) {
  const bad = [];
  const d = stripComments(detail);
  const lb = stripComments(labels);
  const f = stripComments(form);
  const p = stripComments(page);
  const s = stripComments(send);
  const a = stripComments(assign);
  const ac = stripComments(access);

  // [A]
  // 41.5-10: словарь подписей вынесен из RequestDetail в historyLabels.ts.
  const fn = /function mergedIntoId\([^)]*\)[^{]*\{([\s\S]*?)\n\}/.exec(lb);
  if (!fn) bad.push('[A] нет функции mergedIntoId');
  else if (!/'repair_merged_into'/.test(fn[1]) || !/relatedRequestId/.test(fn[1]))
    bad.push('[A] mergedIntoId не привязана к repair_merged_into и relatedRequestId');
  const blk = /\{#if mergedIntoId\([^)]*\)[^}]*\}([\s\S]*?)\{\/if\}/.exec(d);
  if (!blk) bad.push('[A] нет {#if mergedIntoId(...)} в истории');
  else if (!/<Button[^>]*variant="link"[^>]*onclick=\{\(\) => openRequest\(\w+\)\}/.test(blk[1]))
    bad.push('[A] ссылка в истории не Button variant="link" с openRequest(id)');
  const merged = /onMerged=\{\(targetId\) => \{([\s\S]*?)\}\}/.exec(d);
  if (!merged) bad.push('[A] нет onMerged');
  else if (!/openRequest\(targetId\)/.test(merged[1]) || /openRepairRequest/.test(merged[1]))
    bad.push('[A] onMerged должен звать openRequest(targetId), не openRepairRequest');
  if (!/function openRequest\(/.test(d) || !/onOpenRequest/.test(d))
    bad.push('[A] нет openRequest/onOpenRequest');
  if (/\{@html/.test(d)) bad.push('[A] {@html} запрещён');

  // [B]
  if (!/\.description-text :global\(\.field-value\) \{[^}]*white-space:\s*pre-wrap/.test(d))
    bad.push('[B] нет .description-text :global(.field-value) с white-space: pre-wrap');
  const wraps = d.match(
    /<div class="field-wide description-text">\s*<DetailField label="Описание"/g,
  );
  if ((wraps?.length ?? 0) !== 2)
    bad.push(`[B] description-text на обёртке «Описание»: ${wraps?.length ?? 0} из 2`);

  // [C]
  const calls = f.match(/onSuccess\([^)]*\)/g) ?? [];
  const real = calls.filter((c) => !/onSuccess: /.test(c));
  if (real.length < 2) bad.push('[C] RequestFormModal: меньше двух вызовов onSuccess(...)');
  if (real.some((c) => c === 'onSuccess()'))
    bad.push('[C] RequestFormModal: onSuccess() без аргумента');
  if (!/onSuccess\(\{ \.\.\.res\.request, joined: res\.joined \}\)/.test(f))
    bad.push('[C] ветка repair не передаёт onSuccess({ ...res.request, joined })');
  const h = /<RequestFormModal[\s\S]*?onSuccess=\{\((\w+)\) => \{([\s\S]*?)\n {2}\}\}\s*\/>/.exec(
    p,
  );
  if (!h) bad.push('[C] RequestsPage: нет onSuccess={(created) => …} у RequestFormModal');
  else {
    if (!new RegExp(`selectedId = ${h[1]}\\.id`).test(h[2]))
      bad.push('[C] RequestsPage: onSuccess не присваивает selectedId = created.id');
    if (/handleStatusFilterChange/.test(h[2]))
      bad.push('[C] RequestsPage: onSuccess зовёт handleStatusFilterChange (сбросит выбор)');
  }
  if (!/<RequestDetail[\s\S]*?onOpenRequest=\{\((\w+)\) => \(selectedId = \1\)\}/.test(p))
    bad.push('[C] RequestsPage: RequestDetail без onOpenRequest, ставящего selectedId');

  // [D]
  if (!/receiverName = last\.lastReceiverName/.test(s))
    bad.push('[D] RepairSendModal не предзаполняет receiverName из lastReceiverName');

  // [E]
  const fe = /function handleSelectedLoadError\([^)]*\)[^{]*\{([\s\S]*?)\n {2}\}\n/.exec(p);
  if (!fe) bad.push('[E] RequestsPage: нет handleSelectedLoadError');
  else {
    const body = fe[1];
    const nf = body.search(/selectedErrorAction\(parseAppError\([^)]*\)\.code/);
    const raw = body.indexOf("pushToast('error'");
    if (nf < 0) bad.push('[E] handleSelectedLoadError не решает по коду отказа');
    else if (raw >= 0 && nf > raw)
      bad.push("[E] решение по коду стоит после сырого pushToast('error')");
    if (
      !/if \(action\.close\) \{\s*closeSelected\(\);/.test(body.slice(0, raw < 0 ? undefined : raw))
    )
      bad.push('[E] при NOT_FOUND выбор не снимается');
    if (
      !/pushToast\('info', action\.toast\)/.test(body) ||
      !ac.includes('Заявка не найдена: возможно, её удалили')
    )
      bad.push('[E] нет русского info-тоста «Заявка не найдена: возможно, её удалили»');
  }
  const gets = (p.match(/requests\s*\.get\(/g) ?? []).length;
  const handled = (p.match(/\.catch\(\(e: unknown\) => handleSelectedLoadError\(/g) ?? []).length;
  if (gets !== handled)
    bad.push(`[E] RequestsPage: requests.get — ${gets}, с handleSelectedLoadError — ${handled}`);

  // [F]
  if (
    !/\bempty:\s*'Нет доступных принтеров: [^']*связан с вашей группой/.test(stripComments(texts))
  )
    bad.push('[F] в FORM_TEXTS.printer.empty нет пояснения «Нет доступных принтеров…»');
  const em = /\{#if ([^}]*)\}\s*<span[^>]*>\{FORM_TEXTS\.printer\.empty\}/.exec(f);
  if (!em) bad.push('[F] пояснение FORM_TEXTS.printer.empty не внутри {#if …}');
  else {
    if (!/printersLoaded/.test(em[1]) || !/availablePrinters\.length === 0/.test(em[1]))
      bad.push('[F] условие пояснения не printersLoaded && availablePrinters.length === 0');
    if (/printersLoading/.test(em[1])) bad.push('[F] условие пояснения содержит printersLoading');
  }
  const lp = /async function loadPrinters\(\)[^{]*\{([\s\S]*?)\n {2}\}\n/.exec(f);
  if (!lp) bad.push('[F] нет loadPrinters');
  else {
    const t = lp[1];
    const fin = t.indexOf('finally');
    const call = t.indexOf('await requests.printerOptions()');
    const set = t.search(/printersLoaded = true/);
    if (call < 0) bad.push('[F] loadPrinters не зовёт await requests.printerOptions()');
    if (set < 0 || (call >= 0 && set < call) || (fin >= 0 && set > fin))
      bad.push('[F] printersLoaded = true не сразу после await printerOptions (вне finally)');
  }
  if (/availablePrinters\s*(\.filter\(|\.slice\(|=\s*availablePrinters\b)/.test(f))
    bad.push('[F] клиентский отбор availablePrinters запрещён (D-41: область у сервера)');

  // [G]
  const ob = /if \(isOpen && !_wasOpen\) \{([\s\S]*?)\n {4}\}\n/.exec(f);
  if (!ob) bad.push('[G] нет блока if (isOpen && !_wasOpen)');
  else {
    if (!/repairDevices = \[\];/.test(ob[1]))
      bad.push('[G] блок открытия не сбрасывает repairDevices = []');
    if (!/repairLoadGen \+= 1/.test(ob[1]))
      bad.push('[G] блок открытия не увеличивает repairLoadGen');
  }
  const lr = /async function loadRepairDevices\(\)[^{]*\{([\s\S]*?)\n {2}\}\n/.exec(f);
  if (!lr) bad.push('[G] нет loadRepairDevices');
  else {
    const guard = lr[1].search(/gen === repairLoadGen/);
    const assignAt = lr[1].search(/repairDevices = /);
    if (guard < 0 || assignAt < 0 || guard > assignAt)
      bad.push('[G] присваивание repairDevices не под проверкой gen === repairLoadGen');
  }
  const ae = /\$effect\(\(\) => \{([\s\S]*?repairs\.deviceOptions\(\)[\s\S]*?)\n {2}\}\);/.exec(a);
  if (!ae) bad.push('[G] RepairAssignDeviceModal: нет эффекта с repairs.deviceOptions()');
  else {
    const op = ae[1].search(/if \(!open\) return;/);
    const call = ae[1].indexOf('repairs.deviceOptions()');
    if (op < 0 || op > call)
      bad.push('[G] RepairAssignDeviceModal: нет if (!open) return; до загрузки');
    if (/devices\.length/.test(ae[1]))
      bad.push('[G] RepairAssignDeviceModal: кэширующее условие devices.length');
  }

  // [H]
  const shown = [
    ...d.matchAll(
      /\{(?:#|:else )if ([^\n]*)\}\s*<Button variant="destructive" onclick=\{\(\) => \(cancelModalOpen = true\)\}>/g,
    ),
  ].map((m) => m[1]);
  const want = [
    "isOwnRequest && request.status === 'in_progress' && repairFresh",
    "isOwnRequest && (request.status === 'open' || (request.status === 'in_progress' && repairFresh))",
    "isOwnRequest && request.status === 'open'",
  ];
  if (JSON.stringify(shown) !== JSON.stringify(want))
    bad.push(`[H] условия «Отменить заявку» изменились: ${JSON.stringify(shown)}`);
  const opens = d.split('cancelModalOpen = true').length - 1;
  if (opens !== want.length)
    bad.push(`[H] подтверждение отмены открывают ${opens} раз вместо ${want.length}`);
  if (/canCancelRequest/.test(d)) bad.push('[H] видимость отмены решает правило Link');
  if (!/const repairFresh = \$derived\(isRepairFresh\(curState\)\);/.test(d))
    bad.push('[H] repairFresh не из isRepairFresh(curState)');
  return bad;
}

function load() {
  const rd = (n) => fs.readFileSync(path.join(DIR, n), 'utf8');
  return {
    detail: rd('RequestDetail.svelte'),
    labels: fs.readFileSync(LABELS, 'utf8'),
    form: rd('RequestFormModal.svelte'),
    texts: fs.readFileSync(TEXTS, 'utf8'),
    page: rd('RequestsPage.svelte'),
    send: rd('RepairSendModal.svelte'),
    access: fs.readFileSync(ACCESS, 'utf8'),
    assign: rd('RepairAssignDeviceModal.svelte'),
  };
}

function selftest() {
  const real = load();
  const count = (s, n) => s.split(n).length - 1;
  const mut = (key, find, repl) => {
    if (count(real[key], find) !== 1) {
      console.error(
        `${TAG} FAIL: selftest: якорь «${find}» не уникален (${count(real[key], find)})`,
      );
      process.exit(1);
    }
    return { ...real, [key]: real[key].replace(find, repl) };
  };
  const results = [['real', check(real).length === 0]];
  const mutants = {
    'onSuccess-no-arg': mut(
      'form',
      'onSuccess({ ...res.request, joined: res.joined })',
      'onSuccess()',
    ),
    'merged-fn-unbound': mut(
      'labels',
      "!== 'repair_merged_into') return null;",
      "!== 'x') return null;",
    ),
    'link-no-merged-cond': mut('detail', '{#if mergedIntoId(row.entry) !== null}', '{#if true}'),
    'no-pre-wrap': mut('detail', 'white-space: pre-wrap;', ''),
    'onMerged-direct': mut(
      'detail',
      '      openRequest(targetId);',
      '      openRepairRequest(targetId);',
    ),
    'no-lastReceiverName': mut('send', "receiverName = last.lastReceiverName ?? '';", ''),
    'filter-change-resets': mut(
      'page',
      '      filter = { ...filter, status: null };',
      '      handleStatusFilterChange({ ...filter, status: null });',
    ),
    'no-notfound-check': mut(
      'page',
      'selectedErrorAction(parseAppError(e).code, mode)',
      'ignore(mode)',
    ),
    'raw-catch-left': mut(
      'page',
      '.catch((e: unknown) => handleSelectedLoadError(e, mode, current()))',
      '.catch(() => {})',
    ),
    'no-empty-text': mut('texts', 'Нет доступных принтеров', 'Пусто'),
    'empty-not-shown': mut('form', '{FORM_TEXTS.printer.empty}', 'Пусто'),
    'empty-uses-loading': mut(
      'form',
      '{#if printersLoaded && availablePrinters.length === 0}',
      '{#if printersLoading && availablePrinters.length === 0}',
    ),
    'loaded-before-await': mut(
      'form',
      '      availablePrinters = await requests.printerOptions();\n      printersLoaded = true;',
      '      printersLoaded = true;\n      availablePrinters = await requests.printerOptions();',
    ),
    'client-filter': mut(
      'form',
      'options={availablePrinters}',
      'options={availablePrinters.filter((p) => p.id > 0)}',
    ),
    'no-selectedId': mut('page', '      selectedId = created.id;', ''),
    'g-no-reset': mut('form', '      repairDevices = [];\n', ''),
    'g-reset-outside-block': (() => {
      const m = mut('form', '      repairDevices = [];\n', '');
      const anchor = '    _wasOpen = isOpen;\n';
      if (count(m.form, anchor) !== 1) {
        console.error(`${TAG} FAIL: selftest: якорь _wasOpen не уникален`);
        process.exit(1);
      }
      return { ...m, form: m.form.replace(anchor, anchor + '    repairDevices = [];\n') };
    })(),
    'g-no-gen-guard': mut(
      'form',
      'if (gen === repairLoadGen) repairDevices = list;',
      'repairDevices = list;',
    ),
    'g-assign-cached': mut(
      'assign',
      '    if (!open) return;\n    let cancelled = false;',
      '    if (!open) return;\n    if (devices.length > 0) return;\n    let cancelled = false;',
    ),
    'h-role': mut(
      'detail',
      "{:else if isOwnRequest && request.status === 'open'}\n          <Button",
      "{:else if request.status === 'open'}\n          <Button",
    ),
    'h-staff-repair': mut(
      'detail',
      "{#if isOwnRequest && request.status === 'in_progress' && repairFresh}",
      '{#if isOwnRequest && repairFresh}',
    ),
    'h-repair': mut(
      'detail',
      "(request.status === 'open' || (request.status === 'in_progress' && repairFresh))}",
      "request.status === 'open'}",
    ),
    'h-own-fresh': mut(
      'detail',
      '$derived(isRepairFresh(curState))',
      '$derived(curState !== null)',
    ),
    'h-extra-button': mut(
      'detail',
      '<Button variant="primary" onclick={handleAccept}>Принять в работу</Button>',
      '<Button onclick={() => (cancelModalOpen = true)}>Отменить заявку</Button>',
    ),
    'no-onOpenRequest': mut('page', 'onOpenRequest={(id) => (selectedId = id)}', ''),
  };
  for (const [n, m] of Object.entries(mutants)) results.push([n, check(m).length > 0]);
  const failed = results.filter(([, ok]) => !ok).map(([n]) => n);
  if (failed.length > 0) {
    console.error(`${TAG} FAIL: selftest не отличает плохие фикстуры: ${failed.join(', ')}`);
    process.exit(1);
  }
  console.log(`${TAG} selftest OK`);
}

if (process.argv.includes('--selftest')) {
  selftest();
} else {
  const bad = check(load());
  if (bad.length > 0) {
    for (const b of bad) console.error(`${TAG} FAIL: ${b}`);
    process.exit(1);
  }
  console.log(`${TAG} OK`);
}
