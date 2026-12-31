#!/usr/bin/env node
// [check-lk-controls] Гейт элементов форм ДС Link (Фаза 57, план 09; D-01, DSN-10, T-57-09-01).
//
// Исполняет НАСТОЯЩИЕ элементы, окно и меню в _component-harness.
//
//   [LC1] LkCombobox ищет по названию, подсказке и названию группы без регистра и с «ё = е», пустые
//         группы скрыты, закреплённая строка видна всегда и последней; разметка в названии - текст;
//   [LC2] стрелки идут через границы групп и по кругу, Enter подтверждает, Esc закрывает список, не
//         меняет значение, возвращает фокус полю и не всплывает; Tab закрывает;
//   [LC3] выбор вызывает onchange один раз, повторный выбор того же значения - ни разу;
//   [LC4] у LkSegment нажата ровно одна кнопка, она следует за value;
//   [LC5] LkTextarea показывает ошибку и ставит aria-invalid, без ошибки их нет;
//   [LC6] LkConfirm без cancelLabel показывает «Отмена», с ним - переданное слово;
//   [LC7] в этих файлах нет {@html};
//   [LC8] открытый список LkCombobox и LkSelect закрывает прокрутка вокруг поля, а чужая - нет;
//   [LC9] на скрытом экране (surface.ts) окна не видно, а с показом оно возвращается; меню и списки
//         закрываются.
// Ограничение: раскладка, прокрутка и фокус браузера здесь не исполняются.
//
// Usage: node scripts/check-lk-controls.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { gateMain, PKGS, pkgUrl } from './_rune-harness.mjs';

const DIR = '../../packages/link-design/src/';
const file = (name) => path.join(PKGS, 'link-design/src', name);
const NAMES = [
  'LkCombobox.svelte',
  'LkSelect.svelte',
  'LkSegment.svelte',
  'LkTextarea.svelte',
  'LkConfirm.svelte',
  'LkModal.svelte',
  'LkMenu.svelte',
];
const [COMBO, SELECT, SEGMENT, TEXTAREA, CONFIRM, MODAL, MENU] = NAMES.map(file);
const MARKUP = '<img src=x onerror=1>';

const GROUPS = [
  {
    label: 'Ноутбуки',
    options: [
      { value: 'n1', label: 'Альфа', hint: 'ИНВ-101' },
      { value: 'n2', label: 'Бета', hint: 'ИНВ-102', badge: 'уже в ремонте' },
    ],
  },
  { label: 'Чёрные мониторы', options: [{ value: 'm1', label: 'Гамма', hint: 'ИНВ-201' }] },
  { label: 'Прочее', options: [{ value: 'x1', label: MARKUP }] },
];
const PINNED = { value: 'other', label: 'Другое' };

/** Исходник с правками мутанта: их накладывает загрузчик, на диске файл прежний. */
function source(f, overrides) {
  let src = fs.readFileSync(f, 'utf8');
  for (const [from, to] of overrides[f] ?? []) src = src.replace(from, () => to);
  return src;
}

async function runCases(overrides) {
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  for (const f of NAMES)
    if (source(file(f), overrides).includes('{@html')) bad.push(`[LC7] ${f}: {@html}`);
  if (bad.length > 0) return bad;

  const ui = await installComponents({ real: NAMES.map(file), overrides });
  const { SvelteMap } = await import('svelte/reactivity');
  const { SURFACE } = await import(pkgUrl('link-design', 'surface.ts'));
  const { document, window } = globalThis;
  window.innerHeight = 800;
  globalThis.HTMLElement.prototype.querySelectorAll = () => [];
  // Его ищет svelte при подписке на события без всплытия (blur).
  globalThis.HTMLMediaElement ??= class {};
  globalThis.HTMLElement.prototype.getBoundingClientRect = () => ({
    left: 0,
    top: 100,
    bottom: 132,
    width: 300,
  });

  const all = (node = document.body) => [node, ...node.childNodes.flatMap((n) => all(n))];
  const attr = (el, name) => el?.getAttribute?.(name) ?? null;
  const by = (name, value) => all().filter((n) => attr(n, name) === value);
  const tag = (name) => all().filter((n) => n.localName === name);
  const text = (el) => el.textContent.replace(/\s+/g, ' ').trim();

  let bubbled = [];
  document.body.addEventListener('keydown', (e) => bubbled.push(e.key));
  /** Событие с погружением и всплытием; возвращает, отменено ли действие браузера. */
  async function fire(el, type, init = {}) {
    const chain = [];
    for (let x = el; x; x = x.parentNode) chain.push(x);
    chain.push(document, window);
    const event = {
      type,
      target: el,
      cancelBubble: false,
      defaultPrevented: false,
      composedPath: () => chain,
      preventDefault() {
        this.defaultPrevented = true;
      },
      stopPropagation() {
        this.cancelBubble = true;
      },
      ...init,
    };
    for (const [capture, list] of [
      [true, [...chain].reverse()],
      [false, chain],
    ])
      for (const node of list) {
        if (event.cancelBubble) break;
        Object.defineProperty(event, 'currentTarget', { configurable: true, value: node });
        node.fire(event, capture);
      }
    await ui.settle();
    return event.defaultPrevented;
  }

  // --- LkCombobox ---
  const changes = [];
  const combo = async (extra = {}) => {
    await ui.closeAll();
    changes.length = 0;
    bubbled = [];
    await ui.open(COMBO, {
      id: 'c',
      value: null,
      groups: GROUPS,
      pinned: PINNED,
      placeholder: 'Выберите',
      searchPlaceholder: 'Название',
      emptyText: 'Пусто',
      onchange: (v) => changes.push(v),
      ...extra,
    });
  };
  const field = () => by('id', 'c')[0];
  const input = () => tag('input')[0];
  const rows = () => by('role', 'option');
  const labels = () => rows().map((r) => text(r.childNodes.find((n) => n.nodeType === 1)));
  const heads = () => by('role', 'group').map((g) => attr(g, 'aria-label'));
  const press = (key, init) => fire(input() ?? field(), 'keydown', { key, ...init });
  const search = async (q) => {
    input().value = q;
    await fire(input(), 'input');
  };
  /** Строка, на которую указывает aria-activedescendant. */
  const active = () => {
    const id = attr(input(), 'aria-activedescendant');
    const i = rows().findIndex((r) => attr(r, 'id') === id);
    return i < 0 ? null : labels()[i];
  };
  const A = 'Альфа ИНВ-101';
  const B = 'Бета ИНВ-102';
  const C = 'Гамма ИНВ-201';
  const D = 'Другое';

  await combo();
  eq('LC2', 'закрыт до щелчка', rows().length, 0);
  await fire(field(), 'click');
  eq('LC1', 'все строки', labels(), [A, B, C, MARKUP, D]);
  eq('LC1', 'подписи групп', heads(), ['Ноутбуки', 'Чёрные мониторы', 'Прочее']);
  eq('LC1', 'разметка не стала узлом', tag('img').length, 0);
  eq('LC1', 'метка справа', text(rows()[1]).endsWith('уже в ремонте'), true);
  for (const [q, want, groups] of [
    ['бЕТ', [B, D], ['Ноутбуки']],
    ['инв-20', [C, D], ['Чёрные мониторы']],
    ['черные', [C, D], ['Чёрные мониторы']],
    ['  ноутбук ', [A, B, D], ['Ноутбуки']],
    ['уже в ремонте', [D], []],
    ['нет такого', [D], []],
  ]) {
    await search(q);
    eq('LC1', `поиск «${q}»`, labels(), want);
    eq('LC1', `группы по «${q}»`, heads(), groups);
  }
  eq('LC1', 'сказано, что не найдено', text(by('role', 'status')[0]), 'Ничего не найдено');
  await combo({ groups: [] });
  await fire(field(), 'click');
  eq('LC1', 'пустой список', [labels(), text(by('role', 'status')[0])], [[D], 'Пусто']);
  await combo({ groups: [], loading: true, loadingText: 'Загрузка списка' });
  await fire(field(), 'click');
  eq('LC1', 'загрузка', [labels(), text(by('role', 'status')[0])], [[D], 'Загрузка списка']);

  for (const key of ['ArrowDown', 'Enter']) {
    await combo();
    eq('LC2', `${key} открывает и гасит щелчок кнопки`, await press(key), true);
    eq('LC2', `${key}: список открыт, фокус в поиске`, document.activeElement === input(), true);
  }
  const seen = [active()];
  for (let i = 0; i < 5; i++) {
    await press('ArrowDown');
    seen.push(active());
  }
  await press('ArrowUp');
  eq('LC2', 'стрелки', [...seen, active()], [A, B, C, MARKUP, D, A, D]);
  bubbled = [];
  eq('LC2', 'Esc отменён', await press('Escape'), true);
  eq('LC2', 'Esc закрывает список', rows().length, 0);
  eq('LC2', 'Esc не всплывает', bubbled, []);
  eq('LC2', 'Esc значения не меняет', changes, []);
  eq('LC2', 'после Esc фокус на поле', document.activeElement === field(), true);
  await press('Escape');
  eq('LC2', 'Esc при закрытом списке достаётся окну', bubbled, ['Escape']);
  await press('ArrowDown');
  eq('LC2', 'Tab не отменён', await press('Tab'), false);
  eq('LC2', 'Tab закрывает список', [rows().length, changes.length], [0, 0]);
  await combo({ value: 'm1' });
  await press('ArrowDown');
  eq('LC2', 'открывается на выбранном', active(), C);
  await search('бет');
  eq('LC2', 'после поиска активна первая', active(), B);
  await press('Enter', { repeat: true });
  eq('LC2', 'удержанный Enter не выбирает', [rows().length, changes.length], [2, 0]);
  await press('Enter');
  eq('LC3', 'Enter: один вызов', changes, ['n2']);
  eq('LC2', 'Enter закрывает список', rows().length, 0);

  await combo();
  await fire(field(), 'click');
  await fire(rows()[2], 'click');
  eq('LC3', 'щелчок: один вызов', changes, ['m1']);
  await combo({ value: 'm1' });
  await fire(field(), 'click');
  await fire(rows()[2], 'click');
  eq('LC3', 'то же значение', [changes.length, rows().length], [0, 0]);
  await combo({ disabled: true });
  await press('ArrowDown');
  eq('LC3', 'отключённое не открывается', rows().length, 0);

  // --- Прокрутка под открытым списком ---
  const select = async () => {
    await ui.closeAll();
    await ui.open(SELECT, {
      value: 'a',
      options: [
        { v: 'a', label: 'Первая' },
        { v: 'b', label: 'Вторая' },
      ],
      label: 'Поле',
      onchange() {},
    });
  };
  const other = document.createElement('div');
  document.body.append(other);
  for (const [name, show, opener] of [
    ['LkCombobox', () => combo(), field],
    ['LkSelect', select, () => by('role', 'combobox')[0]],
  ]) {
    for (const [what, target, open] of [
      ['лента рядом', () => other, true],
      ['сам список', () => by('role', 'listbox')[0], true],
      ['страница', () => document, false],
      ['окно вокруг поля', () => opener().parentNode, false],
    ]) {
      await show();
      await fire(opener(), 'click');
      if (rows().length === 0) bad.push(`[LC8] ${name}: список не открылся`);
      await fire(target(), 'scroll');
      eq('LC8', `${name}: ${what}`, rows().length > 0, open);
    }
  }
  other.remove();

  // --- Экран скрыли ---
  const at = new SvelteMap([['shown', true]]);
  const show = async (shown) => {
    at.set('shown', shown);
    await ui.settle();
  };
  const context = new Map([[SURFACE, () => at.get('shown')]]);
  const dialogs = () => by('aria-modal', 'true').length;
  await ui.closeAll();
  await ui.open(MODAL, { open: true, title: 'Окно', onClose() {} }, context);
  eq('LC9', 'окно', dialogs(), 1);
  await show(false);
  eq('LC9', 'окно на скрытом экране', dialogs(), 0);
  await show(true);
  eq('LC9', 'окно вернулось', dialogs(), 1);
  await ui.closeAll();
  await ui.open(MODAL, { open: true, title: 'Окно', onClose() {} });
  eq('LC9', 'окно вне экранов', dialogs(), 1);
  await ui.closeAll();
  let closed = 0;
  const anchor = { x: 0, y: 0 };
  const items = [{ id: 'a', label: 'Пункт' }];
  await ui.open(MENU, { items, anchor, onselect() {}, onclose: () => closed++ }, context);
  eq('LC9', 'меню', closed, 0);
  await show(false);
  eq('LC9', 'меню на скрытом экране', closed, 1);
  for (const [name, el, props, opener] of [
    [
      'LkCombobox',
      COMBO,
      {
        id: 'c',
        value: null,
        groups: GROUPS,
        placeholder: '',
        searchPlaceholder: '',
        emptyText: '',
      },
      field,
    ],
    [
      'LkSelect',
      SELECT,
      { value: 'a', options: [{ v: 'a', label: 'Первая' }], label: 'Поле' },
      () => by('role', 'combobox')[0],
    ],
  ]) {
    await ui.closeAll();
    await show(true);
    await ui.open(el, { ...props, onchange() {} }, context);
    await fire(opener(), 'click');
    if (rows().length === 0) bad.push(`[LC9] ${name}: список не открылся`);
    await show(false);
    await show(true);
    eq('LC9', `${name}: список на скрытом экране`, rows().length, 0);
  }

  // --- LkSegment ---
  const picked = [];
  const pressed = () => by('aria-pressed', 'true').map(text);
  for (const [value, want] of [
    ['a', 'Активные'],
    ['b', 'Закрытые'],
    ['c', 'Все'],
  ]) {
    await ui.closeAll();
    const seg = await ui.open(SEGMENT, {
      options: [
        { value: 'a', label: 'Активные' },
        { value: 'b', label: 'Закрытые' },
        { value: 'c', label: 'Все' },
      ],
      value,
      ariaLabel: 'Фильтр',
      tone: 'panel',
      onchange: (v) => picked.push(v),
    });
    eq('LC4', `нажата при ${value}`, pressed(), [want]);
    eq('LC4', 'остальные отжаты', by('aria-pressed', 'false').length, 2);
    await seg.click(want);
    await seg.click(value === 'a' ? 'Все' : 'Активные');
  }
  eq('LC4', 'вызовы onchange', picked, ['c', 'a', 'a']);

  // --- LkTextarea ---
  const typed = [];
  const area = async (error) => {
    await ui.closeAll();
    await ui.open(TEXTAREA, {
      id: 't',
      value: '',
      error,
      describedby: 'tip',
      oninput: (v) => typed.push(v),
    });
    const el = tag('textarea')[0];
    return [
      attr(el, 'aria-invalid'),
      attr(el, 'aria-describedby'),
      by('role', 'alert').map((n) => [attr(n, 'id'), text(n)]),
    ];
  };
  eq('LC5', 'без ошибки', await area(undefined), [null, 'tip', []]);
  eq('LC5', 'с ошибкой', await area('Заполните'), [
    'true',
    'tip t-error',
    [['t-error', 'Заполните']],
  ]);
  tag('textarea')[0].value = 'текст';
  await fire(tag('textarea')[0], 'input');
  eq('LC5', 'ввод', typed, ['текст']);

  // --- LkConfirm ---
  for (const [cancelLabel, want] of [
    [undefined, 'Отмена'],
    ['Не отменять', 'Не отменять'],
  ]) {
    await ui.closeAll();
    let cancelled = 0;
    const dlg = await ui.open(CONFIRM, {
      open: true,
      title: 'Вопрос',
      text: 'Текст',
      confirmLabel: 'Да',
      ...(cancelLabel ? { cancelLabel } : {}),
      onconfirm() {},
      oncancel: () => cancelled++,
    });
    eq('LC6', 'кнопки', dlg.labels(), ['Закрыть', want, 'Да']);
    if (dlg.labels().includes(want)) await dlg.click(want);
    eq('LC6', 'отмена вызвана', cancelled, 1);
  }
  return bad;
}

const combo = (name, from, to, expect) => ({
  name,
  file: DIR + 'LkCombobox.svelte',
  from,
  to,
  expect,
});

await gateMain({
  tag: '[check-lk-controls]',
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    combo('поиск не смотрит на название', 'norm(o.label).includes(q) || ', '', 'LC1'),
    combo('поиск не смотрит на подсказку', " || norm(o.hint ?? '').includes(q)", '', 'LC1'),
    combo('поиск не смотрит на группу', ' || norm(g.label).includes(q)', '', 'LC1'),
    combo('«ё» отличается от «е»', ".replaceAll('ё', 'е')", '', 'LC1'),
    combo('поиск с регистром', 's.toLowerCase()', 's', 'LC1'),
    {
      name: 'пустые группы видны',
      file: DIR + 'LkCombobox.svelte',
      // Ключ меняется вместе: у пустой группы номер первой строки совпал бы с соседним.
      edits: [
        ['if (options.length === 0) continue;', ''],
        ['as g (g.start)', 'as g (g)'],
      ],
      expect: 'LC1',
    },
    combo(
      'поиск прячет «Другое»',
      '{#if pinned}{@render',
      "{#if pinned && query === ''}{@render",
      'LC1',
    ),
    combo('стрелки не ходят по кругу', '(active + step + n) % n', 'active + step', 'LC2'),
    combo(
      'номер строки начинается заново в каждой группе',
      '{@render row(o, g.start + i)}',
      '{@render row(o, i)}',
      'LC2',
    ),
    combo(
      'Esc не закрывает',
      "if (e.key === 'Escape') hide(true);",
      "if (e.key === 'Escape');",
      'LC2',
    ),
    combo(
      'Esc всплывает до окна',
      '    else return;\n    e.preventDefault();\n    e.stopPropagation();',
      '    else return;\n    e.preventDefault();',
      'LC2',
    ),
    combo('фокус не возвращается', 'if (refocus) btn?.focus', 'if (false) btn?.focus', 'LC2'),
    combo('удержанный Enter выбирает', 'if (!e.repeat) pick(active)', 'pick(active)', 'LC2'),
    combo(
      'выбор вызывает onchange дважды',
      'if (o.value !== value) onchange(o.value);',
      'onchange(o.value);\n    onchange(o.value);',
      'LC3',
    ),
    combo('то же значение сообщается снова', 'if (o.value !== value) onchange', 'onchange', 'LC3'),
    combo('название выводится разметкой', '{o.label}</span>', '{@html o.label}</span>', 'LC7'),
    ...['LkCombobox', 'LkSelect'].flatMap((name) => [
      {
        name: `${name}: закрывает любая прокрутка`,
        file: `${DIR}${name}.svelte`,
        from: 'if (btn && (e.target as Node).contains(btn)) hide(',
        to: 'hide(',
        expect: 'LC8',
      },
      {
        name: `${name}: прокрутка не закрывает`,
        file: `${DIR}${name}.svelte`,
        from: 'if (btn && (e.target as Node).contains(btn)) hide(',
        to: 'if (false) hide(',
        expect: 'LC8',
      },
    ]),
    {
      name: 'окно не прячется с экраном',
      file: `${DIR}LkModal.svelte`,
      from: '$derived(open && onScreen())',
      to: '$derived(open)',
      expect: 'LC9',
    },
    {
      name: 'меню не закрывается с экраном',
      file: `${DIR}LkMenu.svelte`,
      from: 'if (!onScreen()) close();',
      to: '',
      expect: 'LC9',
    },
    ...['LkCombobox', 'LkSelect'].map((name) => ({
      name: `${name}: список остаётся без экрана`,
      file: `${DIR}${name}.svelte`,
      from: 'disabled || !onScreen()',
      to: 'disabled',
      expect: 'LC9',
    })),
    {
      name: 'нажаты все кнопки',
      file: DIR + 'LkSegment.svelte',
      from: 'aria-pressed={o.value === value}',
      to: 'aria-pressed={true}',
      expect: 'LC4',
    },
    {
      name: 'нажатая сообщает о себе снова',
      file: DIR + 'LkSegment.svelte',
      from: 'if (v !== value) ',
      to: '',
      expect: 'LC4',
    },
    {
      name: 'нет aria-invalid',
      file: DIR + 'LkTextarea.svelte',
      from: "aria-invalid={error ? 'true' : undefined}",
      to: '',
      expect: 'LC5',
    },
    {
      name: 'ошибка не показана',
      file: DIR + 'LkTextarea.svelte',
      from: '{#if error}',
      to: '{#if false}',
      expect: 'LC5',
    },
    {
      name: 'другое слово по умолчанию',
      file: DIR + 'LkConfirm.svelte',
      from: "cancelLabel = 'Отмена'",
      to: "cancelLabel = 'Закрыть'",
      expect: 'LC6',
    },
    {
      name: 'cancelLabel не используется',
      file: DIR + 'LkConfirm.svelte',
      from: '>{cancelLabel}<',
      to: '>Отмена<',
      expect: 'LC6',
    },
  ],
});
