#!/usr/bin/env node
// [check-chat-mention-people] Гейт списка «@» с внешним источником людей (Фаза 56, план 23; RCH-01,
// D-12, UI-SPEC §6.2). Исполняет НАСТОЯЩИЕ policies/mentionList.ts и extensions/mentionSuggest.ts
// через _rune-harness; компоненты без DOM не поднять, их проводка проверяется по исходнику.
// Имена вымышленные.
//
//   [P1] группа 0 раньше группы 1, порядок внутри группы - как у источника;
//   [P2] всего не больше 6 человек на обе группы;
//   [P3] поиск по подстроке идёт по обеим группам, «ё» = «е», без учёта регистра;
//   [P4] себя в списке нет;
//   [P5] пустая группа без подписи, пустой результат без подписей;
//   [P6] при источнике «@все» нет, даже если право есть; без источника список комнаты прежний;
//   [P7] подпись не выбирается: стрелки её пропускают, вставка для неё ничего не даёт;
//   [P8] показ: подпись стоит вне строк, место строки совпадает с местом пункта;
//   [P9] проводка Editor: источник вместо участников, токен запроса, перечитывание по кадру и
//        ресинку, выбор через pickableIndex, пустой текст источника;
//   [P10] MentionList: группа с aria-label, подпись вне доступного дерева, щелчок только у строк;
//   [P11] Composer: кнопка «Упомянуть» и список включаются признаком mentions, а не только комнатой.
// Ограничение: фокус, вид и экранный диктор - только в приложении.
//
// Usage: node scripts/check-chat-mention-people.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, SRC } from './_rune-harness.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-chat-mention-people]';
const CHAT = '../../packages/chat/src/';
const POL = `${CHAT}policies/mentionList.ts`;
const EXT = `${CHAT}editor/extensions/mentionSuggest.ts`;
const EDITOR = `${CHAT}editor/Editor.svelte`;
const LIST = `${CHAT}editor/MentionList.svelte`;
const COMP = `${CHAT}components/Composer.svelte`;

const GROUPS = ['Участвуют', 'Другие'];
const P = (userId, fullName, group) => ({ userId, fullName, group });
// Порядок намеренно не по группам и не по алфавиту: сортировать обязан не клиент.
const PEOPLE = [
  P(7, 'Кузнецов К.К.', 1),
  P(3, 'Фёдоров Ф.Ф.', 0),
  P(1, 'Иванов И.И.', 0),
  P(5, 'Федотов А.А.', 1),
  P(2, 'Петров П.П.', 0),
];

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const pol = await import(pkgUrl('chat', 'policies/mentionList.ts'));
  const ext = await import(pkgUrl('chat', 'editor/extensions/mentionSuggest.ts'));
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };
  const shape = (items) =>
    items.map((i) => {
      if (i.kind === 'group') return `#${i.label}`;
      return i.kind === 'all' ? '@все' : i.userId;
    });
  const list = (people, q = '', me = null) => shape(pol.filterPeopleItems(people, q, me, GROUPS));

  eq('P1', 'порядок', list(PEOPLE), ['#Участвуют', 3, 1, 2, '#Другие', 7, 5]);

  const crowd = (n, group, base) =>
    Array.from({ length: n }, (_, i) => P(base + i, `Аникин ${base + i}`, group));
  eq('P2', 'предел на обе группы', list([...crowd(4, 0, 10), ...crowd(4, 1, 20)]), [
    '#Участвуют',
    10,
    11,
    12,
    13,
    '#Другие',
    20,
    21,
  ]);
  eq('P2', 'первая группа заняла всё', list([...crowd(8, 0, 10), ...crowd(2, 1, 20)]), [
    '#Участвуют',
    10,
    11,
    12,
    13,
    14,
    15,
  ]);

  eq('P3', 'обе группы, ё = е', list(PEOPLE, 'ФЕД'), ['#Участвуют', 3, '#Другие', 5]);
  eq('P3', 'ё в запросе', list(PEOPLE, 'федо'), ['#Участвуют', 3, '#Другие', 5]);
  eq('P3', 'ё в запросе буквой', list(PEOPLE, 'фёдот'), ['#Другие', 5]);
  eq('P3', 'подстрока не с начала', list(PEOPLE, 'нов'), ['#Участвуют', 1]);

  eq('P4', 'себя нет', list(PEOPLE, '', 1), ['#Участвуют', 3, 2, '#Другие', 7, 5]);
  eq('P4', 'себя нет и в поиске', list(PEOPLE, 'иван', 1), []);

  eq('P5', 'только вторая группа', list(PEOPLE, 'кузн'), ['#Другие', 7]);
  eq('P5', 'никого', list(PEOPLE, 'яяя'), []);

  const members = [
    { userId: 1, fullName: 'Иванов И.И.' },
    { userId: 9, fullName: 'Сидоров С.С.' },
  ];
  const opts = { getMembers: () => members, canMentionAll: () => true };
  const people = { list: () => PEOPLE, meId: 1, groups: GROUPS };
  eq('P6', 'источник', shape(ext.mentionItems({ ...opts, people }, '')), [
    '#Участвуют',
    3,
    2,
    '#Другие',
    7,
    5,
  ]);
  eq('P6', 'источник, запрос «все»', shape(ext.mentionItems({ ...opts, people }, 'все')), []);
  eq('P6', 'комната', shape(ext.mentionItems({ ...opts, people: null }, '')), ['@все', 1, 9]);

  const items = pol.filterPeopleItems(PEOPLE, '', null, GROUPS); // #, 3, 1, 2, #, 7, 5
  const walk = (step) => {
    const seen = [];
    let i = pol.pickableIndex(items, 0, 1);
    for (let k = 0; k < 6; k += 1) {
      seen.push(i);
      i = pol.pickableIndex(items, i + step, step);
    }
    return seen;
  };
  eq('P7', 'стрелка вниз', walk(1), [1, 2, 3, 5, 6, 1]);
  eq('P7', 'стрелка вверх', walk(-1), [1, 6, 5, 3, 2, 1]);
  eq('P7', 'прежнее место стало подписью', pol.pickableIndex(items, 4, 1), 5);
  const room = pol.filterMentionItems(members, '', { canMentionAll: true });
  eq(
    'P7',
    'в комнате без пропусков',
    [0, 1, 2, 3].map((i) => pol.pickableIndex(room, i, 1)),
    [0, 1, 2, 0],
  );
  eq('P7', 'пустой список', pol.pickableIndex([], 0, 1), 0);
  eq('P7', 'вставка подписи', ext.mentionContent(items[0]), null);
  eq('P7', 'вставка человека', ext.mentionContent(items[1]), [
    { type: 'mention', attrs: { kind: 'user', userId: 3, label: 'Фёдоров Ф.Ф.' } },
    { type: 'text', text: ' ' },
  ]);
  eq('P7', 'вставка «@все»', ext.mentionContent(room[0])?.[0]?.attrs, {
    kind: 'all',
    userId: null,
    label: 'все',
  });

  const flat = (list) =>
    pol.mentionSections(list).map((s) => [s.label, s.rows.map((r) => r.index)]);
  eq('P8', 'группы', flat(items), [
    ['Участвуют', [1, 2, 3]],
    ['Другие', [5, 6]],
  ]);
  eq('P8', 'комната', flat(room), [[null, [0, 1, 2]]]);
  eq('P8', 'пусто', flat([]), []);

  // Проводка компонентов по исходнику без комментариев.
  const read = (rel) => {
    const abs = path.join(SRC, rel);
    let src = fs.readFileSync(abs, 'utf8');
    for (const [from, to] of overrides[abs] ?? []) {
      const n = src.split(from).length - 1;
      if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${rel}: ${from}`);
      src = src.replace(from, () => to);
    }
    return stripComments(src).replace(/\s+/g, ' ');
  };
  const has = (code, src, text, why) => expect(code, src.includes(text), why);

  const ed = read(EDITOR);
  has(
    'P9',
    ed,
    'const withMentions = isRoom || mentions;',
    'Editor: список не по isRoom || mentions',
  );
  has('P9', ed, 'enabled: withMentions,', 'Editor: подсказка включена не тем признаком');
  has('P9', ed, 'buildExtensions({ isRoom: withMentions })', 'Editor: расширения без признака');
  has(
    'P9',
    ed,
    '(source ? loadPeople(source) : loadRoomMembers())',
    'Editor: источник не заменяет участников',
  );
  has(
    'P9',
    ed,
    'people: source ? { list: () => people, meId: me, groups: source.groups } : null,',
    'Editor: список людей не передан подсказке',
  );
  const loader = ed.slice(ed.indexOf('const loadPeople ='), ed.indexOf('const loadRoomMembers ='));
  expect(
    'P9',
    loader.includes('const mine = ++membersRequest;') &&
      /if \(!alive \|\| mine !== membersRequest \|\| list === null\) return; people = list;/.test(
        loader,
      ),
    'Editor: устаревший или неудачный ответ источника меняет список (T-56-23-02)',
  );
  expect(
    'P9',
    /setTimeout\(\(\) => void load\(\), REFRESH_DEBOUNCE_MS\)/.test(ed) &&
      ed.includes("if (f.type === 'im_changed' && f.conversationId === cid) reload();") &&
      ed.includes('subscribeResync(reload)'),
    'Editor: список не перечитывается по кадру своей беседы и ресинку',
  );
  has('P9', ed, 'emptyText={peopleSource?.emptyText}', 'Editor: пустой текст источника не передан');
  const mr = ed.slice(ed.indexOf('function mentionRender('), ed.indexOf('function emojiRender('));
  expect(
    'P7',
    mr.includes('index: pickableIndex(p.items, 0, 1),') &&
      mr.includes('index: pickableIndex(p.items, keep, 1),') &&
      mr.includes('(from, step) => pickableIndex(m.items, from, step)') &&
      ed.includes('land(state.index + 1, 1)') &&
      ed.includes('land(state.index - 1, -1)'),
    'Editor: выбор может встать на подпись группы',
  );

  const ml = read(LIST);
  has(
    'P10',
    ml,
    '<div role="group" aria-label={section.label}>',
    'MentionList: нет группы с именем',
  );
  expect(
    'P10',
    /<div class="group" aria-hidden="true"[^]*?> \{section\.label\} <\/div>/.test(ml),
    'MentionList: подпись группы читается дважды или не выводится',
  );
  expect(
    'P10',
    ml.split('onPick(').length === 2 && ml.split('role="option"').length === 2,
    'MentionList: выбор возможен не только щелчком по строке человека',
  );
  has('P10', ml, '{@render row(r.item, r.index)}', 'MentionList: место строки не из списка');
  has(
    'P10',
    ml,
    '<div class="empty">{emptyText}</div>',
    'MentionList: пустой текст не из параметра',
  );

  const co = read(COMP);
  has(
    'P11',
    co,
    'const showAt = $derived(roomTitle !== null || mentions);',
    'Composer: признак «@»',
  );
  expect(
    'P11',
    /\{#if showAt\} <button type="button" class="tool" title="Упомянуть"/.test(co),
    'Composer: кнопка «Упомянуть» не по признаку',
  );
  expect(
    'P11',
    /<Editor [^]*?\{mentions\} \{peopleSource\}/.test(co),
    'Composer: признак и источник не переданы редактору',
  );
  return bad;
}

const MUTANTS = [
  {
    name: 'группы в обратном порядке',
    file: POL,
    from: 'of [0, 1] as const',
    to: 'of [1, 0] as const',
    expect: 'P1',
  },
  {
    name: 'предел на каждую группу, а не на всех',
    file: POL,
    from: '    left -= part.length;\n',
    to: '',
    expect: 'P2',
  },
  {
    name: 'поиск различает ё и е',
    file: POL,
    from: ".replaceAll('ё', 'е')",
    to: '',
    expect: 'P3',
  },
  {
    name: 'себя видно в списке',
    file: POL,
    from: 'p.userId !== meId && ',
    to: '',
    expect: 'P4',
  },
  {
    name: 'подпись у пустой группы',
    file: POL,
    from: '    if (part.length === 0) continue;\n',
    to: '',
    expect: 'P5',
  },
  {
    name: '«@все» при внешнем источнике',
    file: EXT,
    from: '  if (p) return filterPeopleItems(p.list(), query, p.meId, p.groups);',
    to: "  if (p) return [{ kind: 'all', label: 'все' }, ...filterPeopleItems(p.list(), query, p.meId, p.groups)];",
    expect: 'P6',
  },
  {
    name: 'стрелки встают на подпись',
    file: POL,
    from: "if (items[i]?.kind !== 'group') return i;",
    to: 'return i;',
    expect: 'P7',
  },
  {
    name: 'подпись вставляется в текст',
    file: EXT,
    from: "  if (item.kind === 'group') return null;\n",
    to: '',
    expect: 'P7',
  },
  {
    name: 'Editor шагает по списку мимо pickableIndex',
    file: EDITOR,
    from: '(from, step) => pickableIndex(m.items, from, step),',
    to: '',
    expect: 'P7',
  },
  {
    name: 'место строки сбито подписями',
    file: POL,
    from: 'rows.push({ item, index });',
    to: 'rows.push({ item, index: index - out.length });',
    expect: 'P8',
  },
  {
    name: 'устаревший ответ источника принимается',
    file: EDITOR,
    from: 'mine !== membersRequest || list === null) return;\n        people = list;',
    to: 'list === null) return;\n        people = list;',
    expect: 'P9',
  },
  {
    name: 'источник не используется',
    file: EDITOR,
    from: '(source ? loadPeople(source) : loadRoomMembers())',
    to: 'loadRoomMembers()',
    expect: 'P9',
  },
  {
    name: 'подпись группы без имени для диктора',
    file: LIST,
    from: '<div role="group" aria-label={section.label}>',
    to: '<div>',
    expect: 'P10',
  },
  {
    name: 'кнопка «Упомянуть» только в комнате',
    file: COMP,
    from: 'roomTitle !== null || mentions',
    to: 'roomTitle !== null',
    expect: 'P11',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
