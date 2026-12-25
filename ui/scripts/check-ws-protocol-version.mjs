#!/usr/bin/env node
// [check-ws-protocol-version] Гейт сверки трёх копий версии WS-протокола (Phase 53, план 01,
// DBT-01).
//
// Копии: источник — SUPPORTED_WS_PROTOCOL в crates/link-proto/src/update.rs (им пользуется
// Link); сервер crates/trackly-app/src/http/ws.rs берёт его алиасом; TS-клиент
// packages/transport/src/ws.ts держит литерал (генерации из Rust нет). Расхождение молча
// отключает клиентов после обновления.
//
// Правила (комментарии вырезаются, пути явные):
//   [V1] отсутствие файла или значения — нарушение, не SKIP;
//   [V2] число в update.rs равно числу const WS_PROTOCOL_VERSION в ws.ts;
//   [V3] определение в ws.rs ссылается на link_proto::SUPPORTED_WS_PROTOCOL, а не на литерал.
//
// Ограничение: сверяется текст исходников, а не поведение клиента при hello.
//
// Usage: node scripts/check-ws-protocol-version.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, SRC } from './_rune-harness.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-ws-protocol-version]';

// Пути относительно ui/src: так их ждёт gateMain в ключах overrides.
const REL_PROTO = '../../crates/link-proto/src/update.rs';
const REL_SERVER = '../../crates/trackly-app/src/http/ws.rs';
const REL_TS = '../../packages/transport/src/ws.ts';
const PROTO = path.join(SRC, REL_PROTO);
const SERVER = path.join(SRC, REL_SERVER);
const TS = path.join(SRC, REL_TS);

const RE_PROTO = /^[ \t]*pub const SUPPORTED_WS_PROTOCOL: u32 = (\d+);/m;
const RE_SERVER = /^[ \t]*pub const WS_PROTOCOL_VERSION: u32 = ([^;]+);/m;
const RE_TS = /^[ \t]*(?:export )?const WS_PROTOCOL_VERSION = (\d+);/m;
const ALIAS = 'link_proto::SUPPORTED_WS_PROTOCOL';

/** Читает файл, применяя правки мутанта (якорь обязан встречаться ровно один раз). */
function source(file, overrides) {
  if (!fs.existsSync(file)) return null;
  let s = fs.readFileSync(file, 'utf8');
  for (const [from, to] of overrides[file] ?? []) {
    const n = s.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь «${from}» встречается ${n} раз в ${file}`);
    s = s.replace(from, to);
  }
  return stripComments(s);
}

async function runCases(overrides) {
  const bad = [];
  const value = (file, re, what) => {
    const src = source(file, overrides);
    if (src === null) {
      bad.push(`[V1] нет файла ${file}`);
      return null;
    }
    const m = src.match(re);
    if (!m) {
      bad.push(`[V1] в ${path.basename(file)} не найдено значение: ${what}`);
      return null;
    }
    return m[1].trim();
  };

  const proto = value(PROTO, RE_PROTO, 'pub const SUPPORTED_WS_PROTOCOL');
  const server = value(SERVER, RE_SERVER, 'pub const WS_PROTOCOL_VERSION');
  const ts = value(TS, RE_TS, 'const WS_PROTOCOL_VERSION');

  if (proto !== null && ts !== null && proto !== ts) {
    bad.push(`[V2] версия протокола: update.rs = ${proto}, ws.ts = ${ts}`);
  }
  if (server !== null && server !== ALIAS) {
    bad.push(`[V3] ws.rs задаёт «${server}», а не ${ALIAS}`);
  }
  return bad;
}

// Якоря мутантов строятся от текущего значения: законный подъём версии не ломает selftest.
const current = source(PROTO, {})?.match(RE_PROTO)?.[1] ?? '?';
const next = String(Number(current) + 1);

const MUTANTS = [
  {
    name: 'число в update.rs изменено',
    file: REL_PROTO,
    from: `pub const SUPPORTED_WS_PROTOCOL: u32 = ${current};`,
    to: `pub const SUPPORTED_WS_PROTOCOL: u32 = ${next};`,
    expect: 'V2',
  },
  {
    name: 'число в ws.ts изменено',
    file: REL_TS,
    from: `const WS_PROTOCOL_VERSION = ${current};`,
    to: `const WS_PROTOCOL_VERSION = ${next};`,
    expect: 'V2',
  },
  {
    name: 'алиас в ws.rs заменён литералом',
    file: REL_SERVER,
    from: `pub const WS_PROTOCOL_VERSION: u32 = ${ALIAS};`,
    to: `pub const WS_PROTOCOL_VERSION: u32 = ${current};`,
    expect: 'V3',
  },
  {
    name: 'константа в ws.ts удалена',
    file: REL_TS,
    from: `const WS_PROTOCOL_VERSION = ${current};`,
    to: '',
    expect: 'V1',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
