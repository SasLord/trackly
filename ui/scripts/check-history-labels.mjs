#!/usr/bin/env node
// [check-history-labels] Поведенческий гейт общего словаря подписей событий заявки
// (фаза 41.5, план 10 т.3; Nyquist 41.5 G6; MSG-02, UI-SPEC §9.1, REP-07).
//
// Выполняет НАСТОЯЩИЙ historyLabels.ts (типы снимаются typescript, как в стенде _rune-harness:
// Node 20 в CI не импортирует .ts напрямую) и проверяет:
//   [H1] «История» и «Чат» — один словарь: ФИО в «Истории» стоит после « ; » сразу за текстом события,
//        а слова события те же, что в ленте (eventText); расхождения перечислены в DIFFERS;
//   [H2] сырые коды (create, custom:*, repair_*) пользователю не показываются (REP-07);
//   [H3] пример UI-SPEC §9.1 для «Истории»: «Устройство передано в сервис «Сервис-центр»; Петров П.П.»;
//   [H4] mergedIntoId отдаёт relatedRequestId только для repair_merged_into (и custom:-варианта);
//   [H5] пустое/пробельное примечание хвоста не даёт, непустое — обрезается;
//   [H6] завершение ремонта (custom:repair_complete) в «Истории» = «Выполнена» с итогом работ;
//   [H7] eventText: тексты ленты на модели чата дословно по 56-UI-SPEC §2.3; имя файла стёрто
//        вместе с сообщением - так и сказано;
//   [H8] одобрение «Регистрации в AD» (ad_register_approve, U-1 фазы 56) в «Истории» = «Одобрена».
//        В ленте этого кода нет: у такой заявки нет чата, поэтому в CODES его не вносить.
//
// Usage:
//   node scripts/check-history-labels.mjs
//   node scripts/check-history-labels.mjs --selftest   (мутанты настоящего исходника)

import { Buffer } from 'node:buffer';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const TAG = '[check-history-labels]';
const TARGET = path.resolve(__dirname, '../../packages/requests/src/historyLabels.ts');

const ACTOR = 'Петров П.П.';
const CODES = [
  'create',
  'accept',
  'complete',
  'reject',
  'cancel',
  'custom:create',
  'custom:accept',
  'custom:complete',
  'custom:reject',
  'custom:cancel',
  'repair_accept',
  'repair_move',
  'repair_send',
  'repair_receive',
  'repair_cancel',
  'repair_join',
  'repair_merge',
  'repair_merged_into',
  'repair_assign_device',
  'repair_complete',
  'custom:repair_send',
  'custom:repair_complete',
  'repair_something_new',
  'something_new',
];

/** Где лента говорит иначе, чем «История» (56-UI-SPEC §2.3): место и заявка вынесены из фразы. */
const DIFFERS = {
  repair_merge: 'К заявке присоединена',
  repair_merged_into: 'Объединена с',
};

async function load(src) {
  const ts = createRequire(import.meta.url)('typescript');
  const js = ts.transpileModule(src, {
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext },
    fileName: 'historyLabels.ts',
    reportDiagnostics: false,
  }).outputText;
  return import(`data:text/javascript;base64,${Buffer.from(js, 'utf8').toString('base64')}`);
}

function runChecks(m) {
  const bad = [];
  const eq = (code, name, got, want) => {
    if (got !== want)
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} ≠ ${JSON.stringify(want)}`);
  };
  for (const action of CODES) {
    for (const notes of [null, 'Сервис-центр']) {
      const e = { action, notes, actorName: ACTOR };
      const hist = m.entryText(e);
      const raw = action.replace(/^custom:/, '');
      // H1: текст события; ФИО через «; »; затем хвост. Слова - те же, что в ленте.
      const { text, suffix } = m.entryParts(e);
      eq('H1', `${action}/${notes}`, hist, `${text}; ${ACTOR}${suffix}`);
      const feed = m.eventText({ action, notes, placePath: notes, relatedRequestId: 7 });
      eq('H1', `${action}/${notes}: лента`, feed.text, DIFFERS[raw] ?? text);
      // Без ФИО разделителя нет вовсе.
      const anon = m.entryText({ action, notes });
      eq('H1', `${action}/${notes}: без ФИО`, anon, `${text}${suffix}`);
      if (/undefined|null/.test(anon)) bad.push(`[H1] ${action}: пустое значение: ${anon}`);
      // H2: сырые коды не видны.
      for (const s of [hist, `${feed.text} ${feed.second ?? ''}`]) {
        if (s.includes('custom:') || s.includes(raw) || /\brepair_/.test(s))
          bad.push(`[H2] ${action}: сырой код в подписи: ${s}`);
      }
    }
  }
  // H3: пример из UI-SPEC §9.1.
  eq(
    'H3',
    'repair_send',
    m.entryText({ action: 'repair_send', notes: 'Сервис-центр', actorName: ACTOR }),
    `Устройство передано в сервис «Сервис-центр»; ${ACTOR}`,
  );
  // H4: mergedIntoId.
  eq('H4', 'merged_into', m.mergedIntoId({ action: 'repair_merged_into', relatedRequestId: 7 }), 7);
  eq(
    'H4',
    'custom:merged_into',
    m.mergedIntoId({ action: 'custom:repair_merged_into', relatedRequestId: 8 }),
    8,
  );
  eq('H4', 'merged_into без id', m.mergedIntoId({ action: 'repair_merged_into' }), null);
  for (const action of ['repair_merge', 'create', 'repair_join']) {
    eq('H4', action, m.mergedIntoId({ action, relatedRequestId: 9 }), null);
  }
  // H5: примечание.
  eq(
    'H5',
    'пробелы',
    m.entryText({ action: 'complete', notes: '   ', actorName: ACTOR }),
    `Выполнена; ${ACTOR}`,
  );
  eq(
    'H5',
    'обрезка',
    m.entryText({ action: 'complete', notes: '  заменён ролик  ', actorName: ACTOR }),
    `Выполнена; ${ACTOR}; заменён ролик`,
  );
  // H6: сервер пишет custom:repair_complete (repair_service.rs) — та же «Выполнена», что в чате.
  for (const action of ['custom:repair_complete', 'repair_complete']) {
    eq(
      'H6',
      action,
      m.entryText({ action, notes: 'заменён блок питания', actorName: ACTOR }),
      `Выполнена; ${ACTOR}; заменён блок питания`,
    );
  }
  // H8: request_service.rs, одобрение регистрации.
  eq(
    'H8',
    'ad_register_approve',
    m.entryText({ action: 'ad_register_approve', notes: null, actorName: ACTOR }),
    `Одобрена; ${ACTOR}`,
  );
  // H7: [код, поля события, текст, вторая строка, слово заявки, имя файла после текста]
  const place = { placePath: 'Корпус А / Склад' };
  const att = { attachment: { name: 'foto.jpg' } };
  // Сообщение стёрто навсегда: сервер отдаёт пустое имя (quick 261230-r56).
  const erased = { attachment: { name: '' } };
  const note = { notes: ' не включается ' };
  for (const [action, more, text, second = null, requestLabel = null, fileAfter = false] of [
    ['create', {}, 'Создана'],
    ['accept', {}, 'Принята в работу'],
    ['repair_accept', {}, 'Принята в работу'],
    ['repair_accept', place, 'Принята в работу', 'Устройство перемещено: «Корпус А / Склад»'],
    ['repair_send', place, 'Устройство передано в сервис «Корпус А / Склад»'],
    ['repair_send', {}, 'Устройство передано в сервис'],
    ['repair_receive', {}, 'Устройство возвращено из сервиса'],
    ['complete', note, 'Выполнена'],
    ['repair_complete', note, 'Выполнена'],
    ['reject', note, 'Отклонена'],
    ['cancel', note, 'Отменена'],
    ['repair_cancel', {}, 'Ремонт отменён'],
    ['repair_merged_into', { relatedRequestId: 23 }, 'Объединена с', null, 'заявкой №23'],
    ['repair_merged_into', {}, 'Заявка объединена с другой'],
    ['delete', {}, 'Заявка удалена'],
    ['repair_move', place, 'Устройство перемещено: «Корпус А / Склад»'],
    ['repair_move', {}, 'Устройство перемещено'],
    ['repair_assign_device', {}, 'Указано устройство'],
    ['repair_join', note, 'Присоединился к заявке', 'не включается'],
    [
      'repair_merge',
      { ...note, relatedRequestId: 24 },
      'К заявке присоединена',
      'не включается',
      'заявка №24',
    ],
    ['repair_merge', note, 'К заявке присоединена другая заявка', 'не включается'],
    ['attachment_added', att, 'Приложен файл', null, null, true],
    ['attachment_deleted', att, 'Удалён файл', null, null, true],
    ['attachment_restored', att, 'Восстановлен файл', null, null, true],
    ['attachment_purged', att, 'Файл «foto.jpg» удалён навсегда'],
    ['attachment_added', {}, 'Приложен файл'],
    ['attachment_added', erased, 'Приложен файл, имя стёрто'],
    ['attachment_deleted', erased, 'Удалён файл, имя стёрто'],
    ['attachment_restored', erased, 'Восстановлен файл, имя стёрто'],
    ['attachment_purged', erased, 'Файл удалён навсегда, имя стёрто'],
    ['repair_something_new', note, 'Изменение заявки'],
    ['something_new', note, 'Изменение заявки'],
  ]) {
    for (const code of [action, `custom:${action}`])
      eq(
        'H7',
        code,
        JSON.stringify(m.eventText({ action: code, ...more })),
        JSON.stringify({ text, second, requestLabel, fileAfter }),
      );
  }
  return bad;
}

async function main() {
  const src = fs.readFileSync(TARGET, 'utf8');
  if (process.argv.includes('--selftest')) {
    if (runChecks(await load(src)).length > 0) {
      console.error(`${TAG} SELFTEST FAIL — настоящий модуль не зелёный`);
      process.exit(1);
    }
    const mutants = [
      [
        'разделитель «Истории» заменён на « · »',
        "`${p.text}${p.who ? `; ${p.who}` : ''}${p.suffix}`",
        "`${p.text}${p.who ? ` · ${p.who}` : ''}${p.suffix}`",
        'H3',
      ],
      [
        'слова «Истории» и ленты разошлись',
        "return t('Указано устройство');",
        "return t('Устройство указано');",
        'H1',
      ],
      ['лента показывает сырой код', "return t('Изменение заявки');", 'return t(e.action);', 'H2'],
      [
        'перестановка: suffix раньше ФИО в entryText',
        "`${p.text}${p.who ? `; ${p.who}` : ''}${p.suffix}`",
        "`${p.text}${p.suffix}${p.who ? `; ${p.who}` : ''}`",
        'H1',
      ],
      [
        'инверсия условия mergedIntoId',
        "!== 'repair_merged_into') return null",
        "=== 'repair_merged_into') return null",
        'H4',
      ],
      [
        'неизвестный repair_* показывает сырой код',
        "return { text: 'Изменение заявки', who, suffix: '' };",
        "return { text: code, who, suffix: '' };",
        'H2',
      ],
      [
        'custom: не снимается в entryParts',
        "const code = e.action.replace(/^custom:/, '');",
        'const code = e.action;',
        'H1',
      ],
      [
        'подпись завершения ремонта удалена',
        "    repair_complete: 'Выполнена',\n    'custom:repair_complete': 'Выполнена',\n",
        '',
        'H6',
      ],
      [
        'примечание не обрезается',
        'const note = e.notes?.trim() ? e.notes.trim() : null;',
        'const note = e.notes ? e.notes : null;',
        'H5',
      ],
      [
        'лента: неизвестный код без подписи',
        "return t('Изменение заявки');",
        'return t(e.action);',
        'H7',
      ],
      [
        'лента: о стёртом имени не сказано',
        "const erased = e.attachment && name === null ? ', имя стёрто' : '';",
        "const erased = '';",
        'H7',
      ],
      [
        'лента: custom: не снимается',
        "switch (e.action.replace(/^custom:/, '')) {",
        'switch (e.action) {',
        'H7',
      ],
      [
        '«История»: неизвестный код показан как есть',
        "return labels[action] ?? 'Изменение заявки';",
        'return labels[action] ?? action;',
        'H2',
      ],
      ['подпись одобрения регистрации удалена', "    ad_register_approve: 'Одобрена',\n", '', 'H8'],
      [
        'лента: место перемещения потеряно',
        'second: place ? `Устройство перемещено: «${place}»` : null,',
        'second: null,',
        'H7',
      ],
    ];
    let missed = 0;
    for (const [name, from, to, code] of mutants) {
      const n = src.split(from).length - 1;
      if (n !== 1) {
        console.error(`${TAG} SELFTEST FAIL — якорь мутанта «${name}» найден ${n} раз`);
        process.exit(1);
      }
      const bad = runChecks(await load(src.replace(from, to)));
      const ok = bad.some((b) => b.startsWith(`[${code}]`));
      console.log(`${TAG} мутант «${name}»: ${ok ? 'обнаружен' : 'НЕ ОБНАРУЖЕН'} [${code}]`);
      if (!ok) missed++;
    }
    if (missed > 0) process.exit(1);
    console.log(`${TAG} selftest OK — ${mutants.length} мутантов красные`);
    return;
  }
  const bad = runChecks(await load(src));
  if (bad.length > 0) {
    console.error(`${TAG} FAIL:\n  ${bad.join('\n  ')}`);
    process.exit(1);
  }
  console.log(`${TAG} OK`);
}

main();
