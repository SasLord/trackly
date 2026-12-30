#!/usr/bin/env node
// [check-link-prefs-mirror] Гейт зеркала нормализации настроек Link (Phase 51, план 18,
// ALR-04, ALR-07, LNK-12, D-19, D-20, D-21).
//
// Поведение (стенд _rune-harness, настоящий packages/link-design/src/prefs.ts, данные —
// fixtures/link-prefs-golden.json; Rust сверяется с той же фикстурой тестом link_prefs.rs):
//   [M1] normalizePrefs на каждом случае golden-фикстуры даёт ожидаемое;
//   [M2] белые списки theme/notifKind/notifMode (и направлений) в prefs.ts совпадают со
//        списками PREF_* в im_ops.rs и с CHECK в V068 (разбор исходников, комментарии
//        вырезаются; отсутствие файла или списка — нарушение, не SKIP);
//   [M3] умолчания JS (normalizePrefs({})) совпадают с DEFAULT в V068 и в LinkPrefsRow::default;
//        умолчание, сменённое позже, берётся из V070 (DEFAULT столбца в SQLite не изменить, строки
//        всегда вставляет Rust с явным значением); поводы «Чат» и «Заявки» берутся из V081:
//        имена, DEFAULT, CHECK (0, 1) и перенос прежнего выбора реакций (Phase 57, D-18, D-19);
//   [M4] поведение очереди настроек (настоящий packages/link-design/src/prefsSync.ts, сервер —
//        заглушка с задержками): эхо scope=prefs своей записи не пропускает записи из очереди и
//        не откатывает переключатели (U-CR-02); чтение, начатое до ответа записи, не применяется;
//        ошибка записи снимает только её patch — показывается подтверждённое сервером (U-WR-05);
//        сброс (выход) отменяет ещё не начатые записи.
// Ограничение: сверяется текст исходников и нормализация; вид «Настроек» проверяется в приложении.
//
// Usage: node scripts/check-link-prefs-mirror.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS, UI } from './_rune-harness.mjs';

const TAG = '[check-link-prefs-mirror]';
const ROOT = path.resolve(UI, '..');
const POL = path.join(PKGS, 'link-design/src/prefs.ts');
const REL = '../../packages/link-design/src/prefs.ts';
const IM = path.join(ROOT, 'crates/trackly-infra/src/repos/im_ops.rs');
const REL_IM = '../../crates/trackly-infra/src/repos/im_ops.rs';
const SQL = path.join(ROOT, 'migrations/V068__link_notify_prefs.sql');
const REL_SQL = '../../migrations/V068__link_notify_prefs.sql';
const SQL_70 = path.join(ROOT, 'migrations/V070__link_notify_sticky_default.sql');
const SQL_71 = path.join(ROOT, 'migrations/V071__link_notify_sound_set.sql');
const SQL_81 = path.join(ROOT, 'migrations/V081__request_notify_prefs.sql');
const REL_SQL_81 = '../../migrations/V081__request_notify_prefs.sql';
const FIX = path.join(UI, 'scripts/fixtures/link-prefs-golden.json');
const SYNC = path.join(PKGS, 'link-design/src/prefsSync.ts');
const REL_SYNC = '../../packages/link-design/src/prefsSync.ts';

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

/** Сервер настроек: запись применяется сразу, ответ и эхо — с задержкой; чтение — снимок. */
function fakeServer(m, { failSet = () => false } = {}) {
  const srv = { prefs: m.normalizePrefs({}), sets: [], onEcho: null };
  srv.api = {
    get: async () => {
      const snap = { ...srv.prefs };
      await wait(srv.getDelay ?? 4);
      return snap;
    },
    set: async (patch) => {
      srv.sets.push(patch);
      await wait(2);
      if (failSet(patch)) throw new Error('сервер отказал');
      srv.prefs = { ...srv.prefs, ...patch };
      // Сервер шлёт scope=prefs всем сеансам пользователя, в т.ч. пишущему (im_service.rs).
      srv.onEcho?.();
      await wait(1);
      return { ...srv.prefs };
    },
  };
  return srv;
}

async function behaviour(overrides) {
  const bad = [];
  const m = await import(pathToFileURL(POL).href);
  const { createPrefsSync } = await import(pathToFileURL(SYNC).href);

  // Три переключения подряд; эхо каждой записи перечитывает настройки.
  {
    const srv = fakeServer(m);
    const seen = [];
    const sync = createPrefsSync(srv.api, (st) => seen.push(st));
    srv.onEcho = () => void sync.refresh();
    const a = sync.set({ notifSound: false });
    const b = sync.set({ notifReactions: false });
    const c = sync.set({ notifKind: 'system' });
    const from = seen.length;
    await Promise.all([a, b, c]);
    await wait(30);
    if (srv.sets.length !== 3)
      bad.push(`[M4] эхо пропустило записи: на сервер ушло ${srv.sets.length}`);
    const flip = seen
      .slice(from)
      .find(
        (st) =>
          st.prefs.notifSound !== false ||
          st.prefs.notifReactions !== false ||
          st.prefs.notifKind !== 'system',
      );
    if (flip) bad.push(`[M4] переключатель отскочил: ${JSON.stringify(flip.prefs)}`);
    const fin = sync.current();
    if (fin.failed) bad.push('[M4] успешные записи дали failed');
  }

  // Чтение (сигнал с другого места), начатое до ответа записи, пришло после него.
  {
    const srv = fakeServer(m);
    srv.getDelay = 12;
    const seen = [];
    const sync = createPrefsSync(srv.api, (st) => seen.push(st));
    const w = sync.set({ notifSound: false });
    void sync.refresh();
    await w;
    await wait(40);
    const back = seen.find((st) => st.prefs.notifSound !== false);
    if (back) bad.push('[M4] устаревшее чтение вернуло звук после записи');
    if (sync.current().prefs.notifSound !== false) bad.push('[M4] итог чтения потерял запись');
  }

  // Две неудачные записи подряд: показывается подтверждённое сервером, а не patch первой.
  {
    const srv = fakeServer(m, { failSet: () => true });
    const sync = createPrefsSync(srv.api, () => {});
    const a = sync.set({ notifSound: false });
    const b = sync.set({ notifReactions: false });
    await Promise.all([a, b]);
    const st = sync.current();
    if (st.prefs.notifSound !== true || st.prefs.notifReactions !== true)
      bad.push(`[M4] откат показал непринятое сервером: ${JSON.stringify(st.prefs)}`);
    if (!st.failed) bad.push('[M4] неудачная запись без failed');
  }

  // Неудача второй записи не снимает успешную первую.
  {
    const srv = fakeServer(m, { failSet: (p) => 'notifReactions' in p });
    const sync = createPrefsSync(srv.api, () => {});
    await Promise.all([sync.set({ notifSound: false }), sync.set({ notifReactions: false })]);
    const st = sync.current();
    if (st.prefs.notifSound !== false || st.prefs.notifReactions !== true)
      bad.push(`[M4] откат второй записи: ${JSON.stringify(st.prefs)}`);
  }

  // Выход пользователя отменяет записи, ещё не ушедшие на сервер.
  {
    const srv = fakeServer(m);
    const sync = createPrefsSync(srv.api, () => {});
    const a = sync.set({ notifSound: false });
    sync.reset();
    await a;
    await wait(10);
    if (srv.sets.length !== 0) bad.push('[M4] запись прежнего пользователя ушла после сброса');
    if (sync.current().prefs.notifSound !== true) bad.push('[M4] сброс не вернул умолчания');
  }
  // `loaded`: умолчания до первого ответа сервера не выдаются за выбор пользователя.
  {
    const sync = createPrefsSync(
      { get: async () => ({}), set: async () => Promise.reject(new Error('нет связи')) },
      () => {},
    );
    await sync.set({ notifSound: false });
    if (sync.current().loaded) bad.push('[M4] неудачная запись выдана за ответ сервера');
    await sync.refresh();
    if (!sync.current().loaded) bad.push('[M4] ответ сервера не отмечен');
    sync.reset();
    if (sync.current().loaded) bad.push('[M4] после выхода умолчания выданы за выбор');
  }
  void overrides;
  return bad;
}

const strip = (s) =>
  s
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/^\s*\/\/.*$/gm, '')
    .replace(/\s\/\/.*$/gm, '')
    .replace(/^\s*--.*$/gm, '');

/** Читает файл, применяя правки мутанта (якорь обязан быть уникальным). */
function source(file, overrides) {
  if (!fs.existsSync(file)) return null;
  const s = (overrides[file] ?? []).reduce(
    (acc, [from, to]) => {
      const n = acc.split(from).length - 1;
      if (n !== 1) throw new Error(`якорь «${from}» встречается ${n} раз в ${file}`);
      return acc.replace(from, to);
    },
    fs.readFileSync(file, 'utf8'),
  );
  return strip(s);
}

const items = (txt) => [...txt.matchAll(/['"]([^'"]+)['"]/g)].map((m) => m[1]).join(',');

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const m = await import(pathToFileURL(POL).href);
  const fx = JSON.parse(fs.readFileSync(FIX, 'utf8'));
  const bad = await behaviour(overrides);
  for (const c of fx) {
    const got = JSON.stringify(m.normalizePrefs(c.input));
    // порядок ключей фиксирован интерфейсом; сравниваем по ключам фикстуры
    const want = c.expected;
    const obj = m.normalizePrefs(c.input);
    for (const k of Object.keys(want)) {
      if (obj[k] !== want[k])
        bad.push(`[M1] ${c.name}: ${k}=${JSON.stringify(obj[k])} != ${JSON.stringify(want[k])}`);
    }
    if (Object.keys(obj).length !== Object.keys(want).length)
      bad.push(`[M1] ${c.name}: набор полей ${got}`);
  }

  const ovr = {};
  for (const [k, v] of Object.entries(overrides)) ovr[k] = v;
  const js = source(POL, ovr);
  const rs = source(IM, ovr);
  const sql68 = source(SQL, ovr);
  const sql71 = source(SQL_71, ovr);
  const sql81 = source(SQL_81, ovr);
  const sql = [sql68, sql71, sql81].includes(null) ? null : `${sql68}\n${sql71}\n${sql81}`;
  for (const [name, txt] of [
    ['prefs.ts', js],
    ['im_ops.rs', rs],
    ['V068/V071/V081', sql],
  ])
    if (txt === null) bad.push(`[M2] нет файла ${name}`);
  if (js === null || rs === null || sql === null) return bad;

  const grab = (txt, re, what) => {
    const r = txt.match(re);
    if (!r) bad.push(`[M2] не найден ${what}`);
    return r ? items(r[1]) : null;
  };
  const lists = [
    [
      'theme',
      /THEMES\s*=\s*\[([^\]]*)\]/,
      /PREF_THEMES[^=]*=\s*\[([^\]]*)\]/,
      /theme\s+TEXT[^;]*?CHECK\s*\(\s*theme\s+IN\s*\(([^)]*)\)/,
    ],
    [
      'notifKind',
      /NOTIF_KINDS\s*=\s*\[([^\]]*)\]/,
      /PREF_NOTIF_KINDS[^=]*=\s*\[([^\]]*)\]/,
      /notif_kind\s+TEXT[^;]*?CHECK\s*\(\s*notif_kind\s+IN\s*\(([^)]*)\)/,
    ],
    [
      'notifMode',
      /NOTIF_MODES\s*=\s*\[([^\]]*)\]/,
      /PREF_NOTIF_MODES[^=]*=\s*\[([^\]]*)\]/,
      /notif_mode\s+TEXT[^;]*?CHECK\s*\(\s*notif_mode\s+IN\s*\(([^)]*)\)/,
    ],
    [
      'notifSoundSet',
      /SOUND_SETS\s*=\s*\[([^\]]*)\]/,
      /PREF_SOUND_SETS[^=]*=\s*\[([^\]]*)\]/,
      /notif_sound_set\s+TEXT[^;]*?CHECK\s*\(\s*notif_sound_set\s+IN\s*\(([^)]*)\)/,
    ],
  ];
  for (const [name, reJs, reRs, reSql] of lists) {
    const a = grab(js, reJs, `список ${name} в prefs.ts`);
    const b = grab(rs, reRs, `PREF_ список ${name} в im_ops.rs`);
    const c = grab(sql, reSql, `CHECK ${name} в V068`);
    if (a !== null && b !== null && a !== b) bad.push(`[M2] ${name}: JS «${a}» != Rust «${b}»`);
    if (a !== null && c !== null && a !== c) bad.push(`[M2] ${name}: JS «${a}» != V068 «${c}»`);
  }
  // направления: JS (normalizeDir) принимает A|B|V, как PREF_DIRECTIONS
  const dirs = grab(rs, /PREF_DIRECTIONS[^=]*=\s*\[([^\]]*)\]/, 'PREF_DIRECTIONS');
  if (dirs !== null) {
    const accepted = ['A', 'B', 'V', 'Z', 'a', ''].filter(
      (d) => m.normalizePrefs({ direction: d }).direction === d,
    );
    if (accepted.join(',') !== dirs)
      bad.push(`[M2] direction: JS «${accepted.join(',')}» != Rust «${dirs}»`);
  }

  // [M3] умолчания
  const def = m.normalizePrefs({});
  const cols = {
    theme: 'theme',
    notifEnabled: 'notif_enabled',
    notifKind: 'notif_kind',
    notifMode: 'notif_mode',
    notifSound: 'notif_sound',
    notifReactions: 'notif_reactions',
    notifSoundSet: 'notif_sound_set',
  };
  // Поводы: столбцы V081 и поля JS обязаны совпасть по именам в обе стороны.
  const camel = (c) => c.replace(/_([a-z])/g, (_, x) => x.toUpperCase());
  const added = [...sql81.matchAll(/ADD COLUMN\s+(\w+)/g)].map((x) => x[1]);
  const inJs = Object.keys(def).filter((k) => /^notif(Chat|Req)[A-Z]/.test(k));
  const want = added.map(camel).sort().join(',');
  if (added.length !== 9) bad.push(`[M2] в V081 столбцов поводов ${added.length}, а не 9`);
  if (inJs.sort().join(',') !== want) bad.push(`[M2] поводы: JS «${inJs}» != V081 «${want}»`);
  for (const col of added) {
    cols[camel(col)] = col;
    if (!new RegExp(`CHECK\\s*\\(\\s*${col}\\s+IN\\s*\\(0, 1\\)\\s*\\)`).test(sql81))
      bad.push(`[M2] нет CHECK (0, 1) у ${col} в V081`);
  }
  for (const col of ['notif_chat_reactions', 'notif_req_reactions'])
    if (!new RegExp(`${col}\\s*=\\s*notif_reactions\\b`).test(sql81))
      bad.push(`[M3] V081 не переносит прежний выбор реакций в ${col}`);
  const sql70 = fs.readFileSync(SQL_70, 'utf8').replace(/--.*$/gm, '');
  const defBlock = rs.match(/impl Default for LinkPrefsRow[\s\S]*?\n\}\n/);
  if (!defBlock) bad.push('[M3] не найден impl Default for LinkPrefsRow');
  for (const [key, col] of Object.entries(cols)) {
    const dm = sql.match(
      new RegExp(`${col}\\s+(?:TEXT|INTEGER)\\s+NOT NULL\\s+DEFAULT\\s+('?[\\w]+'?)`),
    );
    if (!dm) {
      bad.push(`[M3] нет DEFAULT ${col} в V068`);
      continue;
    }
    const moved = sql70.match(new RegExp(`SET ${col} = ('?[\\w]+'?)`));
    const raw = (moved ?? dm)[1].replace(/'/g, '');
    const sqlVal = typeof def[key] === 'boolean' ? raw === '1' : raw;
    if (sqlVal !== def[key])
      bad.push(`[M3] ${key}: JS ${JSON.stringify(def[key])} != V068 ${JSON.stringify(sqlVal)}`);
    if (defBlock) {
      const rm = defBlock[0].match(
        new RegExp(`${col}:\\s*("[\\w]+"\\.to_string\\(\\)|true|false)`),
      );
      if (!rm) bad.push(`[M3] нет умолчания ${col} в LinkPrefsRow::default`);
      else {
        const rv = rm[1].startsWith('"') ? rm[1].slice(1, rm[1].indexOf('"', 1)) : rm[1] === 'true';
        if (rv !== def[key])
          bad.push(`[M3] ${key}: JS ${JSON.stringify(def[key])} != Rust ${JSON.stringify(rv)}`);
      }
    }
  }
  return bad;
}

const MUTANTS = [
  {
    name: 'тема dark убрана из белого списка JS',
    file: REL,
    from: "THEMES = ['system', 'light', 'dark'] as const",
    to: "THEMES = ['system', 'light'] as const",
    expect: 'M2',
  },
  {
    name: 'режим sticky убран из белого списка JS',
    file: REL,
    from: "NOTIF_MODES = ['timed', 'sticky'] as const",
    to: "NOTIF_MODES = ['timed'] as const",
    expect: 'M2',
  },
  {
    name: 'вид system убран из PREF_NOTIF_KINDS',
    file: REL_IM,
    from: 'PREF_NOTIF_KINDS: [&str; 2] = ["own", "system"]',
    to: 'PREF_NOTIF_KINDS: [&str; 2] = ["own", "other"]',
    expect: 'M2',
  },
  {
    name: 'CHECK режима в V068 сужен',
    file: REL_SQL,
    from: "CHECK (notif_mode IN ('timed', 'sticky'))",
    to: "CHECK (notif_mode IN ('timed'))",
    expect: 'M2',
  },
  {
    name: 'подмена умолчания темы в JS',
    file: REL,
    from: "theme: 'system',",
    to: "theme: 'dark',",
    expect: 'M3',
  },
  {
    name: 'подмена умолчания звука в Rust',
    file: REL_IM,
    from: 'notif_sound: true,\n            notif_reactions: true,\n            notif_sound_set',
    to: 'notif_sound: false,\n            notif_reactions: true,\n            notif_sound_set',
    expect: 'M3',
  },
  {
    name: 'набор bell убран из белого списка JS',
    file: REL,
    from: "SOUND_SETS = ['bright', 'soft', 'bell'] as const",
    to: "SOUND_SETS = ['bright', 'soft'] as const",
    expect: 'M2',
  },
  {
    name: 'подмена умолчания режима в Rust',
    file: REL_IM,
    from: 'notif_mode: "sticky".to_string()',
    to: 'notif_mode: "timed".to_string()',
    expect: 'M3',
  },
  {
    name: 'числа 0/1 принимаются как булевы',
    file: REL,
    from: "return typeof v === 'boolean' ? v : d;",
    to: "return typeof v === 'boolean' ? v : v === 0 || v === 1 ? v === 1 : d;",
    expect: 'M1',
  },
  {
    name: 'проверка типа булева переставлена: любое значение приводится',
    file: REL,
    from: "return typeof v === 'boolean' ? v : d;",
    to: 'return v === undefined ? d : Boolean(v);',
    expect: 'M1',
  },
  {
    name: 'неверная тема не сводится к умолчанию',
    file: REL,
    from: '(list as readonly string[]).includes(v) ? (v as T) : d;',
    to: 'true ? (v as T) : d;',
    expect: 'M1',
  },
  {
    name: 'ожидающие записи не накладываются поверх чтения (U-CR-02)',
    file: REL_SYNC,
    from: '    pending.length === 0\n',
    to: '    true\n',
    expect: 'M4',
  },
  {
    name: 'чтение, начатое до ответа записи, применяется',
    file: REL_SYNC,
    from: 'if (writes !== writesDone) {',
    to: 'if (false) {',
    expect: 'M4',
  },
  {
    name: 'ошибка записи оставляет её patch (U-WR-05)',
    file: REL_SYNC,
    from: '          failed = true;\n',
    to: '          failed = true;\n          confirmed = normalizePrefs({ ...confirmed, ...patch });\n',
    expect: 'M4',
  },
  {
    name: 'после выхода умолчания считаются выбором',
    file: REL_SYNC,
    from: '      loaded = false;\n',
    to: '',
    expect: 'M4',
  },
  {
    name: 'сброс не отменяет записи в очереди',
    file: REL_SYNC,
    from: '        if (re !== resetEpoch) return; // выход пользователя между вызовом и записью\n',
    to: '',
    expect: 'M4',
  },
  {
    name: 'повод «Изменения статуса» потерян в normalizePrefs',
    file: REL,
    from: '    notifReqStatus: pickBool(o.notifReqStatus, DEFAULT_PREFS.notifReqStatus),\n',
    to: '',
    expect: 'M1',
  },
  {
    name: 'повод читается из соседнего поля',
    file: REL,
    from: 'pickBool(o.notifReqNew,',
    to: 'pickBool(o.notifReqOther,',
    expect: 'M1',
  },
  {
    name: 'умолчание «Прочих событий» выключено в JS',
    file: REL,
    from: '  notifReqOther: true,\n',
    to: '  notifReqOther: false,\n',
    expect: 'M3',
  },
  {
    name: 'умолчание повода выключено в Rust',
    file: REL_IM,
    from: '            notif_req_other: true,\n',
    to: '            notif_req_other: false,\n',
    expect: 'M3',
  },
  {
    name: 'умолчание повода выключено в V081',
    file: REL_SQL_81,
    from: 'notif_req_new INTEGER NOT NULL DEFAULT 1',
    to: 'notif_req_new INTEGER NOT NULL DEFAULT 0',
    expect: 'M3',
  },
  {
    name: 'реакции чата не берутся из прежнего поля старого сервера',
    file: REL,
    from: 'pickBool(o.notifChatReactions, reactions)',
    to: 'pickBool(o.notifChatReactions, true)',
    expect: 'M1',
  },
  {
    name: 'реакции заявок не берутся из прежнего поля старого сервера',
    file: REL,
    from: 'pickBool(o.notifReqReactions, reactions)',
    to: 'pickBool(o.notifReqReactions, true)',
    expect: 'M1',
  },
  {
    name: 'столбец V081 переименован',
    file: REL_SQL_81,
    from: 'ADD COLUMN notif_req_mentions',
    to: 'ADD COLUMN notif_req_mention',
    expect: 'M2',
  },
  {
    name: 'CHECK повода в V081 расширен',
    file: REL_SQL_81,
    from: 'CHECK (notif_chat_messages IN (0, 1))',
    to: 'CHECK (notif_chat_messages IN (0, 1, 2))',
    expect: 'M2',
  },
  {
    name: 'V081 не переносит реакции в группу «Заявки»',
    file: REL_SQL_81,
    from: 'notif_req_reactions = notif_reactions',
    to: 'notif_req_reactions = 1',
    expect: 'M3',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
