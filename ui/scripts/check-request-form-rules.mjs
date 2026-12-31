#!/usr/bin/env node
// [check-request-form-rules] Правила формы «Новая заявка» (фаза 57, план 15; D-05, UI-SPEC §4).
//
// Исполняет НАСТОЯЩИЕ form/requestForm.ts, form/submitRequest.ts, requestIdPolicy.ts, api.ts,
// labels.ts пакета @trackly/requests и sendWithRetry транспорта; заглушен только apiCall. Паузы
// повтора сжаты до нуля, их длина записывается.
//
//   [RF1] обязательные поля трёх типов, точные тексты §4.2, подписи кнопки;
//   [RF2] «Другое» последним и при пустом поиске; устройства по типу и названию;
//   [RF3] устройство с открытым ремонтом: присоединение и «Присоединиться к заявке»;
//   [RF4] после обрыва те же данные несут тот же id, изменённые и новая форма - новый; данные
//         повтора - те, с которыми нажали «Отправить»;
//   [RF5] ремонт при обрыве отправлен ровно один раз, причина `network_repair`;
//   [RF6] 403 принтера - `printer_forbidden`; отказ по полю - текст сервера; английский и сырой
//         тексты в `text` не попадают;
//   [RF7] второй вызов во время отправки не создаёт второго запроса;
//   [RF8] подписи типа, тон и группа статуса, предмет заявки.
// Чего не проверяет: сами окна Trackly и Link.
//
// Usage: node scripts/check-request-form-rules.mjs [--selftest]

import { isDeepStrictEqual } from 'node:util';
import { gateMain, installHarness, pkgUrl } from './_rune-harness.mjs';

const TAG = '[check-request-form-rules]';
const PKG = '../../packages/requests/src/';
const FORM = PKG + 'form/requestForm.ts';
const SUBMIT = PKG + 'form/submitRequest.ts';
const LABELS = PKG + 'labels.ts';
const STUBS = {
  '@trackly/transport/client': `export const apiCall = async (name, args) => {
    globalThis.__h.calls.push([name, structuredClone(args.dto)]);
    return globalThis.__h.answer(name, args.dto);
  };`,
};

const device = (id, name, typeName, extra = {}) => ({
  id,
  name,
  typeName,
  inventoryNo: null,
  place: null,
  inRepair: false,
  ...extra,
});
const DEVICES = [
  device(1, 'Адаптер', 'Ящик'),
  device(2, 'Ноутбук Б', 'Ноутбук', { inventoryNo: 'ИНВ-7', inRepair: true }),
  device(3, 'Ноутбук А', 'Ноутбук'),
];
const form = (extra = {}) => ({
  requestType: 'cartridge_replace',
  printerDeviceId: null,
  repairChoice: null,
  categoryId: null,
  description: '',
  ...extra,
});
const CARTRIDGE = form({ printerDeviceId: 5 });
const FREE = form({ requestType: 'free_form', categoryId: 3, description: ' Нужен стол ' });
const REPAIR = form({ requestType: 'repair', repairChoice: '3', description: ' Не включается ' });
const NETWORK = { code: 'NETWORK_ERROR', message: 'Нет связи с сервером' };

async function runCases(overrides) {
  const H = { calls: [], answer: null };
  globalThis.__h = H;
  const delays = [];
  const realTimeout = globalThis.setTimeout;
  globalThis.setTimeout = (fn, ms, ...rest) => {
    if (ms >= 1000) delays.push(ms);
    return realTimeout(fn, ms >= 1000 ? 0 : ms, ...rest);
  };
  installHarness({ stubs: STUBS, overrides });
  const F = await import(pkgUrl('requests', 'form/requestForm.ts'));
  const { createSubmitter } = await import(pkgUrl('requests', 'form/submitRequest.ts'));
  const L = await import(pkgUrl('requests', 'labels.ts'));

  const bad = [];
  const eq = (code, name, got, want) => {
    if (!isDeepStrictEqual(got, want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const fails = (e) => () => {
    throw e;
  };
  const created = (name, dto) => {
    const request = { id: 40, status: 'open', requestType: dto.requestType ?? 'repair' };
    return name === 'repairs_create' ? { request, joined: false } : request;
  };
  /** Отправить с этим ответом сервера; вернуть итог и вызовы. */
  const send = async (submitter, state, answer) => {
    H.calls.length = 0;
    delays.length = 0;
    H.answer = answer;
    return { res: await submitter.submit(state), calls: [...H.calls] };
  };
  const ids = (calls) => [...new Set(calls.map(([, dto]) => dto.clientRequestId))];
  const brief = (r) => (r.ok ? 'ok' : [r.reason, r.field ?? null, r.text]);

  // RF1
  const v = F.validateRequestForm;
  eq('RF1', 'картридж пустой', v(form()), { printer: 'Выберите принтер' });
  eq('RF1', 'картридж', v(CARTRIDGE), {});
  eq('RF1', 'ремонт пустой', v(form({ requestType: 'repair', description: ' \n' })), {
    device: 'Выберите устройство.',
    description: 'Опишите неисправность.',
  });
  eq('RF1', 'ремонт «Другое»', v({ ...REPAIR, repairChoice: F.OTHER_DEVICE_KEY }), {});
  eq('RF1', 'свободная пустая', v(form({ requestType: 'free_form', description: '  ' })), {
    description: 'Опишите вашу заявку',
  });
  eq('RF1', 'свободная без категории', v({ ...FREE, categoryId: null }), {});
  eq(
    'RF1',
    'подписи кнопки',
    [CARTRIDGE, FREE, REPAIR].map((s) => F.submitLabel(s, DEVICES)),
    ['Отправить заявку', 'Отправить заявку', 'Создать заявку'],
  );
  const T = F.FORM_TEXTS;
  eq(
    'RF1',
    'placeholder',
    [T.printer, T.comment, T.device, T.fault, T.description].map((t) => t.placeholder),
    [
      'Выберите принтер',
      'Опишите проблему (необязательно)',
      'Выберите устройство',
      'Что случилось с устройством',
      'Опишите вашу заявку',
    ],
  );

  // RF2
  const list = (q) => F.repairOptions(DEVICES, q).map((o) => o.label);
  eq('RF2', 'порядок', list(''), ['Ноутбук А', 'Ноутбук Б', 'Адаптер', 'Другое']);
  eq('RF2', 'поиск по номеру', list(' инв-7 '), ['Ноутбук Б', 'Другое']);
  eq('RF2', 'поиск по типу', list('ящик'), ['Адаптер', 'Другое']);
  eq('RF2', 'ничего не нашлось', list('нет такого'), ['Другое']);
  eq('RF2', 'строка устройства', F.repairOptions(DEVICES)[1], {
    id: '2',
    label: 'Ноутбук Б',
    sub: 'ИНВ-7',
    meta: 'уже в ремонте',
    section: 'Ноутбук',
  });

  // RF3
  const inRepair = { ...REPAIR, repairChoice: '2' };
  const other = { ...REPAIR, repairChoice: F.OTHER_DEVICE_KEY };
  const joins = (s) => F.joinsOpenRepair(s, DEVICES);
  eq('RF3', 'присоединение', [inRepair, REPAIR, other].map(joins), [true, false, false]);
  eq('RF3', 'другой тип', joins({ ...inRepair, requestType: 'free_form' }), false);
  eq('RF3', 'кнопка', F.submitLabel(inRepair, DEVICES), 'Присоединиться к заявке');
  {
    const { res, calls } = await send(createSubmitter(), inRepair, () => ({
      request: { id: 9 },
      joined: true,
    }));
    eq('RF3', 'итог', [res.ok, res.id, res.joined], [true, 9, true]);
    eq('RF3', 'запрос', calls, [['repairs_create', { deviceId: 2, description: 'Не включается' }]]);
    const o = await send(createSubmitter(), other, created);
    eq('RF3', '«Другое» без устройства', o.calls[0][1].deviceId, null);
  }

  // RF4
  for (const [name, state, changed, body] of [
    [
      'картридж',
      CARTRIDGE,
      { ...CARTRIDGE, printerDeviceId: 6 },
      { requestType: 'cartridge_replace', printerDeviceId: 5, categoryId: null, description: null },
    ],
    [
      'свободная',
      FREE,
      { ...FREE, description: 'Другое' },
      {
        requestType: 'free_form',
        printerDeviceId: null,
        categoryId: 3,
        description: 'Нужен стол',
      },
    ],
  ]) {
    const s = createSubmitter();
    const first = await send(s, state, fails(NETWORK));
    eq('RF4', `${name}: обрыв`, brief(first.res), [
      'network',
      null,
      'Не удалось отправить: нет связи с сервером. Повторите попытку.',
    ]);
    eq('RF4', `${name}: паузы`, delays, [1000, 2000, 4000]);
    const id = ids(first.calls)[0];
    eq('RF4', `${name}: попытки`, [first.calls.length, ids(first.calls)], [4, [id]]);
    eq('RF4', `${name}: id задан`, typeof id === 'string' && id.length > 0, true);
    eq('RF4', `${name}: тело`, first.calls[0][1], {
      ...body,
      cartridgeModelId: null,
      clientRequestId: id,
    });
    const again = await send(s, state, fails(NETWORK));
    eq('RF4', `${name}: те же данные`, ids(again.calls), [id]);
    const next = await send(s, changed, created);
    eq('RF4', `${name}: изменённые данные`, ids(next.calls).includes(id), false);
    s.reset();
    const fresh = await send(s, changed, created);
    eq('RF4', `${name}: новая форма`, ids(fresh.calls)[0] === ids(next.calls)[0], false);
    eq('RF4', `${name}: итог`, [fresh.res.ok, fresh.res.id, fresh.res.joined], [true, 40, false]);
  }

  {
    // Поля правят, пока идут повторы: уходит то, с чем нажали «Отправить».
    const live = { ...FREE };
    const { calls } = await send(createSubmitter(), live, () => {
      live.description = 'Правка';
      throw NETWORK;
    });
    eq('RF4', 'данные повторов', [...new Set(calls.map(([, d]) => d.description))], ['Нужен стол']);
  }

  // RF5
  const LOST = [
    'network_repair',
    null,
    'Связь прервалась. Заявка могла уже создаться: проверьте список, прежде чем отправлять ещё раз.',
  ];
  for (const [name, e] of Object.entries({
    'нет связи': NETWORK,
    'шлюз 502': { code: 'HTTP_502', message: 'x' },
    'ответ не разобран (Link)': { code: 'DECODE', message: 'x' },
    'ответ оборван (браузер)': new SyntaxError('Unexpected end of JSON input'),
  })) {
    const { res, calls } = await send(createSubmitter(), REPAIR, fails(e));
    eq('RF5', name, [calls.length, brief(res)], [1, LOST]);
  }

  // RF6
  const OTHER = ['other', null, 'Не удалось создать заявку. Повторите попытку.'];
  const validation = (field, message) => ({
    code: 'VALIDATION',
    message: `validation [${field}]: ${message}`,
    details: { field, message },
  });
  const FORBIDDEN = { code: 'FORBIDDEN', message: 'forbidden', details: {} };
  const LONG = 'Описание длиннее 4000 символов.';
  for (const [name, state, e, want] of [
    [
      '403 принтера',
      CARTRIDGE,
      FORBIDDEN,
      [
        'printer_forbidden',
        'printer',
        'Этот принтер недоступен: он не связан с вашей группой. Выберите другой.',
      ],
    ],
    ['403 у свободной', FREE, FORBIDDEN, OTHER],
    ['403 у ремонта', REPAIR, FORBIDDEN, OTHER],
    ['описание', REPAIR, validation('description', LONG), ['field', 'description', LONG]],
    ['английский текст', FREE, validation('description', 'description is required'), OTHER],
    ['поле не из формы', FREE, validation('requested_by', 'Не удалось определить автора.'), OTHER],
    ['внутренняя ошибка', FREE, { code: 'INTERNAL', message: 'internal: io' }, OTHER],
  ]) {
    const { res, calls } = await send(createSubmitter(), state, fails(e));
    eq('RF6', name, [calls.length, brief(res)], [1, want]);
    eq('RF6', `${name}: исходный текст`, res.rawMessage, e.message);
  }

  // RF7
  for (const state of [CARTRIDGE, REPAIR]) {
    const s = createSubmitter();
    let release;
    const gate = new Promise((r) => (release = r));
    H.calls.length = 0;
    H.answer = async (name, dto) => {
      await gate;
      return created(name, dto);
    };
    const both = [s.submit(state), s.submit(state)];
    release();
    const done = await Promise.all(both);
    eq('RF7', `${state.requestType}: запросов`, H.calls.length, 1);
    eq('RF7', `${state.requestType}: итог общий`, done[0] === done[1] && done[0].ok, true);
    const later = await send(s, state, created);
    eq('RF7', `${state.requestType}: после ответа отправка снова доступна`, later.calls.length, 1);
  }

  // RF8
  eq(
    'RF8',
    'типы',
    ['cartridge_replace', 'repair', 'free_form', 'ad_register'].map(L.requestTypeLabel),
    ['Замена картриджа', 'Ремонт', 'Свободная форма', 'Регистрация AD'],
  );
  eq(
    'RF8',
    'статусы',
    ['open', 'in_progress', 'in_repair', 'completed', 'rejected', 'cancelled'].map((s) => [
      L.requestStatusLabel(s),
      L.requestStatusTone(s),
      L.isActiveStatus(s),
    ]),
    [
      ['Создана', 'info', true],
      ['В работе', 'warning', true],
      ['В ремонте', 'warning', true],
      ['Выполнена', 'success', false],
      ['Отклонена', 'danger', false],
      ['Отменена', 'muted', false],
    ],
  );
  const subject = (requestType, printerName, description) =>
    L.requestSubject({ requestType, printerName, description });
  eq(
    'RF8',
    'предмет',
    [
      subject('repair', 'Ноутбук', 'Не включается'),
      subject('repair', null, ' Не\n включается '),
      subject('cartridge_replace', 'Принтер 1', 'Полосы'),
      subject('cartridge_replace', null, 'Полосы'),
      subject('free_form', null, 'Нужен стол'),
      subject('free_form', null, null),
    ],
    ['Ноутбук', 'Не включается', 'Принтер 1', 'Принтер не указан', 'Нужен стол', ''],
  );
  eq(
    'RF8',
    'длинное описание',
    subject('free_form', null, '😀'.repeat(200)),
    `${'😀'.repeat(120)}…`,
  );
  return bad;
}

await gateMain({
  tag: TAG,
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    {
      name: 'описание ремонта не обязательно',
      file: FORM,
      from: 'if (noText) errors.description = FORM_TEXTS.fault.required;',
      to: '',
      expect: 'RF1',
    },
    {
      name: 'принтер не обязателен',
      file: FORM,
      from: 'if (state.printerDeviceId === null) errors.printer',
      to: 'if (state.printerDeviceId === 0) errors.printer',
      expect: 'RF1',
    },
    {
      name: 'другой текст ошибки',
      file: FORM,
      from: "required: 'Выберите устройство.'",
      to: "required: 'Выберите устройство'",
      expect: 'RF1',
    },
    {
      name: '«Другое» первым',
      file: FORM,
      edits: [
        ['    { id: OTHER_DEVICE_KEY, label: FORM_TEXTS.device.other },\n', ''],
        [
          '    ...sorted.map((d) => ({',
          '    { id: OTHER_DEVICE_KEY, label: FORM_TEXTS.device.other },\n    ...sorted.map((d) => ({',
        ],
      ],
      expect: 'RF2',
    },
    {
      name: 'сортировка без типа',
      file: FORM,
      from: "a.typeName.localeCompare(b.typeName, 'ru') || ",
      to: '',
      expect: 'RF2',
    },
    {
      name: 'открытый ремонт не замечен',
      file: FORM,
      from: '?.inRepair === true',
      to: '?.inRepair === null',
      expect: 'RF3',
    },
    {
      name: 'новый id при каждой отправке',
      file: SUBMIT,
      from: '      const attemptId = ids.idFor(',
      to: '      ids.reset();\n      const attemptId = ids.idFor(',
      expect: 'RF4',
    },
    {
      name: 'изменение данных не меняет id',
      file: SUBMIT,
      from: 'requestSignature(requestType, printerDeviceId, categoryId, description),',
      to: "'',",
      expect: 'RF4',
    },
    {
      name: 'повтор берёт поля заново',
      file: SUBMIT,
      from: 'description: description.trim() || null',
      to: 'description: state.description.trim() || null',
      expect: 'RF4',
    },
    {
      name: 'reset не начинает новую заявку',
      file: SUBMIT,
      from: '      ids.reset();\n',
      to: '',
      expect: 'RF4',
    },
    {
      name: 'ремонт повторяется сам',
      file: SUBMIT,
      edits: [
        [
          'const res = await repairs.create({',
          'const res = await sendWithRetry(() => repairs.create({',
        ],
        [
          '          description: description.trim(),\n        });',
          '          description: description.trim(),\n        }));',
        ],
      ],
      expect: 'RF5',
    },
    {
      name: 'обрыв ремонта как обычный обрыв',
      file: SUBMIT,
      from: "fail('network_repair', FORM_TEXTS.failed.networkRepair)",
      to: "fail('network', FORM_TEXTS.failed.network)",
      expect: 'RF5',
    },
    {
      name: 'непрочитанный ответ ремонта - обычная ошибка',
      file: SUBMIT,
      from: ' || UNREAD_ANSWER.includes(code)',
      to: '',
      expect: 'RF5',
    },
    {
      name: '403 принтера не распознан',
      file: SUBMIT,
      from: "['FORBIDDEN', 'Forbidden'].includes(code)",
      to: "code === 'Forbidden'",
      expect: 'RF6',
    },
    {
      name: '403 принтера у любого типа',
      file: SUBMIT,
      from: "state.requestType === 'cartridge_replace' && [",
      to: '[',
      expect: 'RF6',
    },
    {
      name: 'английский текст сервера показан',
      file: SUBMIT,
      from: ' && /[а-яё]/i.test(message)',
      to: '',
      expect: 'RF6',
    },
    {
      name: 'второй вызов отправляет ещё раз',
      file: SUBMIT,
      from: '      if (pending !== null) return pending;\n',
      to: '',
      expect: 'RF7',
    },
    {
      name: 'после ответа отправка заблокирована',
      file: SUBMIT,
      from: 'if (pending === mine) pending = null;',
      to: '',
      expect: 'RF7',
    },
    {
      name: 'у ремонта предмет - описание',
      file: LABELS,
      from: "row.requestType === 'repair' && device !== null",
      to: 'device === undefined',
      expect: 'RF8',
    },
    {
      name: '«Отклонена» серая',
      file: LABELS,
      from: "return 'danger';",
      to: "return 'muted';",
      expect: 'RF8',
    },
  ],
});
