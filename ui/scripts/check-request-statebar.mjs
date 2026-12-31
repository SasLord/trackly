#!/usr/bin/env node
// [check-request-statebar] События заявки и полоса состояния (Фаза 56, план 20; D-04, D-05,
// UI-SPEC §2.2, §3.2). Исполняет НАСТОЯЩИЕ eventPresentation.ts, threadEvent.ts, stateBar.ts,
// historyLabels.ts и packages/chat dates.ts через _rune-harness. Тексты §2.3 закрепляет
// check-history-labels [H7].
//
//   [B1] каждая строка таблицы §3.2: точный текст, иконка, тон;
//   [B2] четыре формы даты результата и четыре формы даты начала;
//   [B3] настоящие коды сервера custom:complete и custom:reject находят событие, комментарий есть;
//   [B4] из двух заходов в ремонт берётся последний: исполнитель, дата и место;
//   [B5] «Отменена» серая, «Отклонена» красная - и в ленте, и в полосе (DSN-03);
//   [V1] eventView: уровень, тон, иконка, статус и признак результата каждого кода (§2.2);
//   [B6] неизвестное пропускается с разделителем; чужое состояние ремонта не берётся; событие не
//        найдено - targetKey null; подсказка с полным путём; кнопка объединённой заявки;
//   [E1] repair_receive рядом с repair_complete той же секунды - рядовое, секундой раньше -
//        заметное; событие файла между ними не мешает;
//   [E2] ключ, автор, «своё», комментарий только при showNotes, файл и ссылка на заявку;
//   [C1] каждый код, который Rust пишет для entity_type = "request", известен eventView и подписан;
//   [C2] он же в том виде, как записан, подписан и в «Истории» заявки (entryText, U-1 фазы 56).
// Чего не проверяет: вид полосы и строк - это компоненты и живая проверка.
//
// Usage: node scripts/check-request-statebar.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, srcUrl, UI } from './_rune-harness.mjs';

const TAG = '[check-request-statebar]';
const VIEW = '../../packages/requests/src/chat/eventPresentation.ts';
const THREAD = '../../packages/requests/src/chat/threadEvent.ts';
const LABELS = '../../packages/requests/src/historyLabels.ts';
const BAR = '../../packages/requests/src/chat/stateBar.ts';
const DATES = '../../packages/chat/src/policies/dates.ts';
const CRATES = path.resolve(UI, '../crates');

// У заявки «Регистрация в AD» чата нет (UI-SPEC §2.2): до ленты эти коды не доходят.
const NO_CHAT = ['ad_register_approve'];
// В «Истории» удалённую заявку не открыть (сервер отвечает 404), а события файлов показывает
// AttachmentHistory: RequestDetail их отбрасывает (check-attachments-block [G10]).
const NO_HISTORY = (raw) => raw === 'custom:delete' || raw.startsWith('custom:attachment_');

// ---------------------------------------------------------------- коды из исходников Rust

/** Коды аудита заявки в тексте одного файла: `raw` - как записаны, `codes` - без custom:; `bad` - записи, код которых прочитать не вышло. */
function codesIn(src, transitionCodes) {
  const codes = new Set();
  const raw = new Set();
  const bad = [];
  const add = (c) => {
    raw.add(c);
    codes.add(c.replace(/^custom:/, ''));
  };
  for (const m of src.matchAll(/entity_type:\s*"request"\s*,/g)) {
    const field = /^[^}]*?\baction\s*(?::\s*([^,]+))?,/.exec(src.slice(m.index));
    const expr = field && (field[1]?.trim() ?? 'action');
    const lit = expr && /^"([^"]+)"$/.exec(expr);
    if (lit) add(lit[1]);
    else if (expr === 'op.audit_action()') transitionCodes.forEach(add);
    // Код пришёл переменной `action`: годятся все коды этого файла, без них запись не прочитана.
    // Строка на `_` - префикс для разбора, а не код.
    else if (expr === 'action' && /"custom:[a-z_]*[a-z]"/.test(src))
      for (const c of src.matchAll(/"(custom:[a-z_]*[a-z])"/g)) add(c[1]);
    else bad.push(`не прочитан код аудита: ${expr ?? src.slice(m.index, m.index + 80)}`);
  }
  // Вторая запись той же операции: `entry.action = "…"`.
  if (/entity_type:\s*"request"/.test(src))
    for (const m of src.matchAll(/\.action\s*=\s*"([^"]+)"/g)) add(m[1]);
  // Прямой SQL.
  for (const m of src.matchAll(/VALUES\s*\(\s*'request'\s*,\s*[^,]+,\s*([^,]+),/g)) {
    const lit = /^'([^']+)'$/.exec(m[1].trim());
    if (lit) add(lit[1]);
    else bad.push(`не прочитан код в SQL: ${m[1]}`);
  }
  // Общий сервис вложений: вид родителя приходит переменной.
  for (const m of src.matchAll(/"(custom:attachment_[a-z_]+)"/g)) add(m[1]);
  return { codes, raw, bad };
}

function rustFiles() {
  return fs
    .readdirSync(CRATES, { recursive: true })
    .map(String)
    .filter((f) => /^[^/\\]+[/\\]src[/\\].*\.rs$/.test(f))
    .map((f) => path.join(CRATES, f));
}

function serverCodes() {
  const printers = fs.readFileSync(
    path.join(CRATES, 'trackly-core/src/domain/printers.rs'),
    'utf8',
  );
  const body = /fn audit_action\(&self\)[^{]*\{([\s\S]*?)\n {4}\}/.exec(printers)?.[1] ?? '';
  const transition = [...body.matchAll(/=>\s*"([^"]+)"/g)].map((m) => m[1]);
  const codes = new Set();
  const raw = new Set();
  const bad = transition.length === 0 ? ['RequestTransitionOp::audit_action не прочитан'] : [];
  for (const f of rustFiles()) {
    const r = codesIn(fs.readFileSync(f, 'utf8'), transition);
    r.codes.forEach((c) => codes.add(c));
    r.raw.forEach((c) => raw.add(c));
    bad.push(...r.bad.map((b) => `${path.relative(CRATES, f)}: ${b}`));
  }
  return { codes, raw, bad };
}

// ---------------------------------------------------------------------------- проверки

/** Локальное время: проверка не зависит от пояса. */
const at = (y, mo, d, h = 14, mi = 35) =>
  Math.floor(new Date(y, mo - 1, d, h, mi).getTime() / 1000);
const NOW = at(2026, 12, 20, 16, 0);
const D12 = at(2026, 12, 12);
const D14 = at(2026, 12, 14);
const PETROV = 'Петров П.П.';
const IVANOV = 'Иванов И.И.';
const SKLAD = 'Корпус А / Склад';
const SERVICE = 'Подрядчики / Сервис-центр';

let nextId = 1;
const ev = (action, atUtc, actorName = PETROV, more = {}) => ({
  auditId: nextId++,
  action,
  atUtc,
  actorUserId: 5,
  actorName,
  notes: null,
  relatedRequestId: null,
  placePath: null,
  showNotes: false,
  resolutionNotes: null,
  attachment: null,
  ...more,
});
const file = (action, atUtc, more = {}) =>
  ev(action, atUtc, IVANOV, {
    attachment: { id: 70, name: 'foto.jpg', mime: 'image/jpeg', available: true },
    ...more,
  });
const req = (status, requestType = 'repair', more = {}) => ({
  id: 10,
  requestType,
  status,
  printerDeviceId: requestType === 'repair' ? 3 : null,
  resolutionNotes: null,
  ...more,
});
const rep = (more = {}) => ({ requestId: 10, currentPlacePath: SKLAD, visits: [], ...more });
const visit = (servicePlacePath, returnedAtUtc = null) => ({ servicePlacePath, returnedAtUtc });

/** Первая строка так, как её собирает StateBar.svelte. */
const line = (m) => [m.status, m.place?.short, ...m.details].filter((s) => !!s).join(' · ');

/** [код, уровень, тон, иконка, статус, результат] */
const VIEWS = [
  ['create', 'plain', 'info', 'plus-circle', 'open', false],
  ['accept', 'notable', 'work', 'play', 'in_progress', false],
  ['repair_accept', 'notable', 'work', 'play', 'in_progress', false],
  ['repair_send', 'notable', 'work', 'wrench', 'in_repair', false],
  ['repair_receive', 'notable', 'work', 'return', 'in_progress', false],
  ['complete', 'notable', 'success', 'check', 'completed', true],
  ['repair_complete', 'notable', 'success', 'check', 'completed', true],
  ['reject', 'notable', 'danger', 'close-circle', 'rejected', true],
  ['cancel', 'notable', 'neutral', 'ban', 'cancelled', false],
  ['repair_cancel', 'notable', 'neutral', 'ban', 'cancelled', false],
  ['repair_merged_into', 'notable', 'neutral', 'merge', 'cancelled', false],
  ['delete', 'notable', 'danger', 'trash', null, false],
  ['repair_move', 'plain', 'work', 'arrow-right', null, false],
  ['repair_assign_device', 'plain', 'work', 'device', null, false],
  ['repair_join', 'plain', 'info', 'user-add', null, false],
  ['repair_merge', 'plain', 'info', 'merge', null, false],
  ['attachment_added', 'plain', 'info', 'paperclip', null, false],
  ['attachment_deleted', 'plain', 'danger', 'trash', null, false],
  ['attachment_purged', 'plain', 'danger', 'trash', null, false],
  ['attachment_restored', 'plain', 'success', 'rotate', null, false],
  ['something_unknown', 'plain', 'neutral', 'info', null, false],
];

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const { eventView } = await import(srcUrl(VIEW));
  const { toThreadEvents, eventKey } = await import(srcUrl(THREAD));
  const { buildStateBar } = await import(srcUrl(BAR));
  const { eventText, entryText } = await import(srcUrl(LABELS));
  const { iconName } = await import(
    new URL('../../packages/link-design/src/icons.ts', import.meta.url).href
  );
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const bar = (request, events, repair = null) =>
    buildStateBar({ request, repair, events, nowSec: NOW });

  // B1: таблица §3.2
  const created = ev('create', D12, IVANOV);
  const accepted = ev('custom:repair_accept', D12);
  const sent = ev('custom:repair_send', D12);
  const inRepair = rep({ visits: [visit(SERVICE)] });
  const done = { resolutionNotes: 'Заменён блок питания,\n  проверено' };
  const merged = ev('custom:repair_merged_into', D14, PETROV, { relatedRequestId: 23 });
  const free = [created, ev('custom:accept', D12)];
  const since = 'с 12 декабря · Петров П.П.';
  const rows = [
    [
      'open',
      bar(req('open', 'free_form'), [created]),
      'Создана · Иванов И.И. · 12 декабря',
      'plus-circle',
      'info',
    ],
    [
      'в работе, место известно',
      bar(req('in_progress'), [created, accepted], rep()),
      `В работе · устройство: «Склад» · ${since}`,
      'play',
      'work',
    ],
    [
      'в работе, место неизвестно',
      bar(req('in_progress'), [created, accepted], rep({ currentPlacePath: null })),
      `В работе · ${since}`,
      'play',
      'work',
    ],
    [
      'в работе без устройства',
      bar(
        req('in_progress', 'repair', { printerDeviceId: null }),
        [created, accepted],
        rep({ currentPlacePath: null }),
      ),
      `В работе · устройство не указано · ${since}`,
      'play',
      'work',
    ],
    [
      'в работе, картридж',
      bar(req('in_progress', 'cartridge_replace'), free),
      `В работе · ${since}`,
      'play',
      'work',
    ],
    [
      'в работе, свободная форма',
      bar(req('in_progress', 'free_form'), free),
      `В работе · ${since}`,
      'play',
      'work',
    ],
    [
      'в ремонте',
      bar(req('in_repair'), [created, accepted, sent], inRepair),
      `В ремонте · «Сервис-центр» · ${since}`,
      'wrench',
      'work',
    ],
    [
      'выполнена',
      bar(req('completed', 'free_form', done), [created, ev('custom:complete', D14)]),
      'Выполнена · Петров П.П. · 14 декабря',
      'check',
      'success',
    ],
    [
      'отклонена',
      bar(req('rejected', 'free_form', done), [created, ev('custom:reject', D14)]),
      'Отклонена · Петров П.П. · 14 декабря',
      'close-circle',
      'danger',
    ],
    [
      'отменена',
      bar(req('cancelled', 'free_form'), [created, ev('custom:cancel', D14, IVANOV)]),
      'Отменена · Иванов И.И. · 14 декабря',
      'ban',
      'neutral',
    ],
    [
      'ремонт отменён',
      bar(req('cancelled'), [created, ev('custom:repair_cancel', D14)], rep()),
      'Отменена · ремонт отменён · Петров П.П. · 14 декабря',
      'ban',
      'neutral',
    ],
    [
      'объединена',
      bar(req('cancelled'), [created, merged], rep()),
      'Отменена · объединена с заявкой №23 · Петров П.П. · 14 декабря',
      'merge',
      'neutral',
    ],
    [
      'неизвестный статус',
      bar(req('paused'), [created]),
      'Состояние заявки изменено',
      'info',
      'neutral',
    ],
  ];
  if (rows.length !== 13) bad.push('[B1] в таблице не 13 строк');
  for (const [name, m, text, icon, tone] of rows) {
    eq('B1', name, [line(m), m.icon, m.tone], [text, icon, tone]);
    eq('B1', `${name}: иконка есть в ДС`, iconName(m.icon), m.icon);
  }

  // B2: формы дат
  const dateOf = (status, action, ts) => bar(req(status, 'free_form'), [ev(action, ts)]).date;
  for (const [ts, result, start] of [
    [at(2026, 12, 20), 'сегодня, 14:35', 'с 14:35'],
    [at(2026, 12, 19), 'вчера, 14:35', 'со вчера'],
    [D12, '12 декабря', 'с 12 декабря'],
    [at(2025, 12, 14), '14 декабря 2025', 'с 14 декабря 2025'],
    [at(2026, 12, 2), '2 декабря', 'со 2 декабря'],
    [at(2026, 12, 19, 0, 1), 'вчера, 00:01', 'со вчера'],
  ]) {
    eq('B2', 'результат', dateOf('completed', 'custom:complete', ts), result);
    eq('B2', 'начало', dateOf('in_progress', 'custom:accept', ts), start);
  }

  // B3: настоящие коды результата; у отмены комментария в полосе нет
  for (const [status, action] of [
    ['completed', 'custom:complete'],
    ['completed', 'custom:repair_complete'],
    ['rejected', 'custom:reject'],
    ['rejected', 'reject'],
  ]) {
    const e = ev(action, D14);
    const m = bar(req(status, 'free_form', done), [created, e]);
    eq(
      'B3',
      action,
      [m.targetKey, m.comment],
      [`evt:${e.auditId}`, 'Заменён блок питания, проверено'],
    );
  }
  eq('B3', 'отмена', bar(req('cancelled', 'free_form', done), [created]).comment, null);
  eq(
    'B3',
    'пустой комментарий',
    bar(req('completed', 'free_form', { resolutionNotes: ' \n ' }), []).comment,
    null,
  );

  // B4: два захода в ремонт
  const second = ev('custom:repair_send', at(2026, 12, 16), IVANOV);
  const twice = [created, accepted, sent, ev('custom:repair_receive', D14), second];
  const visits = [visit('Подрядчики / Первый сервис', D14), visit(SERVICE)];
  const m4 = bar(req('in_repair'), twice, rep({ visits }));
  eq(
    'B4',
    'второй заход',
    [line(m4), m4.targetKey],
    ['В ремонте · «Сервис-центр» · с 16 декабря · Иванов И.И.', `evt:${second.auditId}`],
  );
  const back = bar(req('in_progress'), twice.slice(0, 4), rep({ visits: visits.slice(0, 1) }));
  eq(
    'B4',
    'вернули из сервиса',
    [line(back), back.icon],
    ['В работе · устройство: «Склад» · с 14 декабря · Петров П.П.', 'play'],
  );

  // B5: тона
  for (const [action, tone] of [
    ['custom:cancel', 'neutral'],
    ['custom:repair_cancel', 'neutral'],
    ['custom:repair_merged_into', 'neutral'],
    ['custom:reject', 'danger'],
  ]) {
    const [e] = toThreadEvents([ev(action, D14)], { meId: 1 });
    eq('B5', action, [e.level, e.tone], ['notable', tone]);
  }

  // V1: таблица §2.2 целиком
  for (const [action, level, tone, icon, status, result] of VIEWS) {
    const want = { level, tone, icon, status, result };
    for (const code of [action, `custom:${action}`]) {
      const got = eventView(code);
      eq('V1', code, Object.fromEntries(Object.keys(want).map((k) => [k, got[k]])), want);
    }
    eq('V1', `${action}: иконка есть в ДС`, iconName(icon), icon);
  }

  // B6: неизвестное, чужое, отсутствующее
  const anon = bar(req('completed', 'free_form'), [ev('custom:complete', D14, null)]);
  eq('B6', 'без автора', line(anon), 'Выполнена · 14 декабря');
  const old = bar(req('completed', 'free_form', done), [created]);
  eq('B6', 'событий нет', [line(old), old.targetKey, old.date], ['Выполнена', null, null]);
  eq('B6', 'событий нет: комментарий', old.comment, 'Заменён блок питания, проверено');
  const alien = bar(req('in_progress'), [accepted], rep({ requestId: 11 }));
  eq('B6', 'состояние другой заявки', alien.place, null);
  eq('B6', 'ремонт не пришёл', line(bar(req('in_progress'), [accepted])), `В работе · ${since}`);
  const full = bar(req('in_repair'), [sent], inRepair);
  eq(
    'B6',
    'полный путь',
    [full.title, full.place.full],
    [`В ремонте · «${SERVICE}» · ${since}`, SERVICE],
  );
  const joined = bar(req('cancelled'), [merged]);
  eq('B6', 'кнопка', joined.related, { id: 23, label: 'Открыть заявку №23' });
  eq('B6', 'кнопки нет', anon.related, null);

  // E1: возврат вместе с выполнением
  const levels = (list) => toThreadEvents(list, { meId: 1 }).map((e) => e.level);
  const recv = (ts) => ev('custom:repair_receive', ts);
  const fin = (ts) => ev('custom:repair_complete', ts);
  eq('E1', 'та же секунда', levels([recv(D14), fin(D14)]), ['plain', 'notable']);
  eq('E1', 'секундой раньше', levels([recv(D14 - 1), fin(D14)]), ['notable', 'notable']);
  eq('E1', 'файл между ними', levels([recv(D14), file('custom:attachment_added', D14), fin(D14)]), [
    'plain',
    'plain',
    'notable',
  ]);
  eq(
    'E1',
    'между ними другое событие',
    levels([recv(D14), ev('custom:repair_move', D14), fin(D14)]),
    ['notable', 'plain', 'notable'],
  );

  // E2: строка целиком
  const src = [
    ev('custom:complete', D12, PETROV, { notes: 'старое', resolutionNotes: 'старое' }),
    ev('custom:complete', D14, PETROV, {
      actorUserId: 1,
      notes: 'новое',
      showNotes: true,
      resolutionNotes: 'новое',
    }),
    file('custom:attachment_deleted', D14, { auditId: null }),
    file('custom:attachment_purged', D14),
    merged,
  ];
  const [a, b, c, d, f] = toThreadEvents(src, { meId: 1 });
  eq('E2', 'прежний результат', [a.comment, a.second, a.own], [null, null, false]);
  eq('E2', 'последний результат', [b.comment, b.second, b.own], ['новое', null, true]);
  eq('E2', 'автор', [b.actor, b.text], [PETROV, 'Выполнена']);
  eq('E2', 'ключ без аудита', c.key, `evt:att:70:custom:attachment_deleted:${D14}`);
  eq('E2', 'ключ', [b.key, eventKey(src[1])], [`evt:${b.auditId}`, `evt:${b.auditId}`]);
  eq('E2', 'файл', c.file, { id: 70, name: 'foto.jpg', available: true });
  eq('E2', 'имя внутри фразы', [d.text, d.file], ['Файл «foto.jpg» удалён навсегда', null]);
  eq('E2', 'заявка', [f.text, f.request], ['Объединена с', { id: 23, label: 'заявкой №23' }]);
  const [nobody] = toThreadEvents([ev('create', D12, null, { actorUserId: null })], { meId: null });
  eq('E2', 'без автора', [nobody.own, nobody.actor], [false, null]);

  // C1: сначала сам поиск, потом полнота
  const probe = codesIn(
    'AuditEntry { entity_type: "request", entity_id: 1, action: "custom:new_code", }\n' +
      'AuditEntry { entity_type: "request", entity_id: 1, action: pick(), }\n' +
      'entry.action = "custom:next_code";\n' +
      "VALUES ('request', ?1, 'sql_code', ?2)",
    [],
  );
  eq('C1', 'поиск кодов', [...probe.codes], ['new_code', 'next_code', 'sql_code']);
  eq('C1', 'непрочитанный код', probe.bad.length, 1);
  const short = 'AuditEntry { entity_type: "request", entity_id: 1, action, user_id, }\n';
  const named = codesIn(`let action = "custom:short_code";\n${short}`, []);
  eq('C1', 'код переменной', [[...named.codes], named.bad.length], [['short_code'], 0]);
  eq('C1', 'код переменной неизвестно откуда', codesIn(short, []).bad.length, 1);
  const server = serverCodes();
  bad.push(...server.bad.map((x) => `[C1] ${x}`));
  if (server.codes.size < 20) bad.push(`[C1] найдено кодов: ${server.codes.size}, ожидалось от 20`);
  const other = eventText({ action: 'нет такого' }).text;
  for (const code of server.codes) {
    if (NO_CHAT.includes(code)) continue;
    // Иконка `info` есть только у ветки «любой другой».
    const view = eventView(`custom:${code}`);
    if (view.icon === 'info') bad.push(`[C1] ${code}: нет в eventView`);
    if (iconName(view.icon) !== view.icon) bad.push(`[C1] ${code}: нет иконки ${view.icon}`);
    if (eventText({ action: `custom:${code}` }).text === other)
      bad.push(`[C1] ${code}: нет подписи`);
  }
  // C2: «История» подписывает код ровно в том виде, в каком его пишет сервер.
  eq('C2', 'поиск кодов', [...probe.raw], ['custom:new_code', 'custom:next_code', 'sql_code']);
  const vague = entryText({ action: 'нет такого' });
  eq('C2', 'подпись неизвестного', vague, other);
  for (const raw of server.raw)
    if (!NO_HISTORY(raw) && entryText({ action: raw }) === vague)
      bad.push(`[C2] ${raw}: нет подписи в «Истории»`);
  for (const code of NO_CHAT)
    if (!server.codes.has(code)) bad.push(`[C1] исключение ${code} больше не нужно`);
  eq('C1', 'неизвестный код', eventView('custom:whatever'), {
    level: 'plain',
    tone: 'neutral',
    icon: 'info',
    status: null,
    result: false,
  });
  eq('C1', 'подпись неизвестного', other, 'Изменение заявки');
  return bad;
}

const MUTANTS = [
  {
    name: 'перемещение - заметное событие',
    file: VIEW,
    from: "return plain('work', 'arrow-right');",
    to: "return notable('work', 'arrow-right', null);",
    expect: 'V1',
  },
  {
    name: 'удаление файла не красное',
    file: VIEW,
    from: "return plain('danger', 'trash');",
    to: "return plain('info', 'trash');",
    expect: 'V1',
  },
  {
    name: 'отмена с комментарием результата',
    file: VIEW,
    from: "return notable('neutral', 'ban', 'cancelled');",
    to: "return notable('neutral', 'ban', 'cancelled', true);",
    expect: 'V1',
  },
  {
    name: 'не то слово статуса',
    file: '../../packages/requests/src/labels.ts',
    from: "return 'В ремонте';",
    to: "return 'В сервисе';",
    expect: 'B1',
  },
  {
    name: 'вид полосы берётся у последнего события',
    file: BAR,
    from: "eventView(merged ? 'repair_merged_into' : known)",
    to: 'eventView(event?.action ?? known)',
    expect: 'B4',
  },
  {
    name: 'дата начала вместо даты результата',
    file: BAR,
    from: '(lasting ? sinceWhen : happenedAt)',
    to: '(lasting ? sinceWhen : sinceWhen)',
    expect: 'B2',
  },
  {
    name: 'год не пишется',
    file: DATES,
    from: ': `${base} ${d.getFullYear()}`;\n}\n\n/** Когда',
    to: ': base;\n}\n\n/** Когда',
    expect: 'B2',
  },
  {
    name: 'custom: не снимается',
    file: VIEW,
    from: "return action.startsWith('custom:') ? action.slice('custom:'.length) : action;",
    to: 'return action;',
    expect: 'B3',
  },
  {
    name: 'переводы строк остаются в комментарии',
    file: BAR,
    from: String.raw`.replace(/\s*[\r\n]\s*/g, ' ')`,
    to: '',
    expect: 'B3',
  },
  {
    name: 'берётся первое событие статуса',
    file: BAR,
    from: '[...events].reverse().find(',
    to: '[...events].find(',
    expect: 'B4',
  },
  {
    name: 'место закрытого захода',
    file: BAR,
    from: 'v.returnedAtUtc === null',
    to: 'v.returnedAtUtc !== null',
    expect: 'B4',
  },
  {
    name: '«Отменена» красная',
    file: VIEW,
    from: "return notable('neutral', 'ban', 'cancelled');",
    to: "return notable('danger', 'ban', 'cancelled');",
    expect: 'B5',
  },
  {
    name: '«Отклонена» серая',
    file: VIEW,
    from: "return notable('danger', 'close-circle', 'rejected', true);",
    to: "return notable('neutral', 'close-circle', 'rejected', true);",
    expect: 'B5',
  },
  {
    name: 'состояние ремонта другой заявки',
    file: BAR,
    from: 'if (repair.requestId !== request.id) return null;',
    to: '',
    expect: 'B6',
  },
  {
    name: 'время соседа не сверяется',
    file: THREAD,
    from: ' &&\n    next.atUtc === events[i].atUtc',
    to: '',
    expect: 'E1',
  },
  {
    name: 'событие файла мешает найти соседа',
    file: THREAD,
    from: '.find((e) => !isFileEvent(e))',
    to: '[0]',
    expect: 'E1',
  },
  {
    name: 'комментарий у каждого результата',
    file: THREAD,
    from: 'view.result && e.showNotes ?',
    to: 'view.result ?',
    expect: 'E2',
  },
  {
    name: 'пустой автор считается мной',
    file: THREAD,
    from: 'meId !== null && ',
    to: '',
    expect: 'E2',
  },
  {
    name: 'код сервера выпал из eventView',
    file: VIEW,
    from: "    case 'repair_assign_device':\n      return plain('work', 'device');\n",
    to: '',
    expect: 'C1',
  },
  {
    name: '«История»: одобрение регистрации без подписи',
    file: LABELS,
    from: "    ad_register_approve: 'Одобрена',\n",
    to: '',
    expect: 'C2',
  },
  {
    name: '«История»: событие ремонта без подписи',
    file: LABELS,
    from: "    case 'repair_assign_device':\n      return { text: 'Указано устройство', who, suffix: '' };\n",
    to: '',
    expect: 'C2',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
