#!/usr/bin/env node
// [check-avatar-intake] Гейт приёма фото окном кадрирования (ф.55.3, план 07, AVA-01, D-09).
//
// Исполняет настоящий packages/link-design/src/photoIntake.ts на дереве узлов, которое соблюдает
// фазы захвата и всплытия, stopPropagation и stopImmediatePropagation:
//   [I1] вставленный файл не доходит до слушателя вложений на том же window;
//   [I2] то же для перетаскивания;
//   [I3] вставка и перетаскивание текста не тронуты;
//   [I4] файл над подложкой погашен, но не принят;
//   [I5] после снятия слушатель вложений снова получает файл, окно - нет;
//   [I6] из двух файлов взят первый, extra = 1;
//   [I7] во время сохранения файл не принят и не пропущен дальше;
//   [I8] подсветка «файл над окном» не мигает между элементами и гаснет при уходе и после drop.
// Слушатель вложений здесь НАМЕРЕННО без проверки «поверх нет другого окна», которая есть в
// AttachmentsBlock (intakeAllowed): с ней вложения молчали бы и без перехвата, а тест был бы пустым.
// Ограничение: события подставные. Настоящее перетаскивание проверяется в приложении.
//
// Usage: node scripts/check-avatar-intake.mjs [--selftest]

import { gateMain, installHarness, pkgUrl } from './_rune-harness.mjs';

const TAG = '[check-avatar-intake]';
const REL = '../../packages/link-design/src/photoIntake.ts';

/** Узел дерева событий: порядок вызова как в DOM (захват от корня, затем всплытие). */
class FakeNode {
  constructor(parent = null) {
    this.parent = parent;
    this.listeners = [];
  }
  addEventListener(type, fn, options) {
    this.listeners.push({ type, fn, capture: isCapture(options) });
  }
  removeEventListener(type, fn, options) {
    const capture = isCapture(options);
    this.listeners = this.listeners.filter(
      (l) => l.type !== type || l.fn !== fn || l.capture !== capture,
    );
  }
  contains(node) {
    for (let n = node; n; n = n.parent) if (n === this) return true;
    return false;
  }
}

const isCapture = (o) => (typeof o === 'object' ? Boolean(o?.capture) : Boolean(o));

function dispatch(target, type, props) {
  let stopped = false;
  let immediate = false;
  const e = {
    ...props,
    type,
    target,
    defaultPrevented: false,
    preventDefault: () => (e.defaultPrevented = true),
    stopPropagation: () => (stopped = true),
    stopImmediatePropagation: () => (stopped = immediate = true),
  };
  const path = [];
  for (let n = target; n; n = n.parent) path.push(n);
  const visit = (node, capture) => {
    for (const l of [...node.listeners]) {
      if (immediate) return;
      if (l.type === type && l.capture === capture) l.fn(e);
    }
  };
  for (const node of [...path].reverse()) if (!stopped) visit(node, true);
  for (const node of path) if (!stopped) visit(node, false);
  return e;
}

const file = (name) => ({ name });
const clipboard = (files, text = false) => ({
  clipboardData: {
    items: [
      ...(text ? [{ kind: 'string', getAsFile: () => null }] : []),
      ...files.map((f) => ({ kind: 'file', getAsFile: () => f })),
    ],
  },
});
const dragged = (files, relatedTarget = null) => ({
  relatedTarget,
  dataTransfer: { types: files.length ? ['Files'] : ['text/plain'], files, dropEffect: '' },
});

/** Страница: window > (подложка > окно > две кнопки). Вложения подписаны раньше окна. */
function page(attachPhotoIntake) {
  const win = new FakeNode();
  const backdrop = new FakeNode(win);
  const dialog = new FakeNode(backdrop);
  const inner = new FakeNode(dialog);
  const other = new FakeNode(dialog);
  const p = {
    win,
    backdrop,
    inner,
    other,
    enabled: true,
    got: [],
    over: [],
    attachments: [],
  };
  // Блок вложений: всплытие на window, своей защиты нет.
  const attachments = (e) => p.attachments.push(e.type);
  win.addEventListener('paste', attachments);
  win.addEventListener('drop', attachments);
  p.detach = attachPhotoIntake({
    target: win,
    dialog: () => dialog,
    enabled: () => p.enabled,
    onfile: (f, extra) => p.got.push(`${f.name}+${extra}`),
    ondrag: (o) => p.over.push(o),
  });
  // Ещё один слушатель захвата на том же window: его останавливает только Immediate.
  win.addEventListener('paste', attachments, true);
  win.addEventListener('drop', attachments, { capture: true });
  return p;
}

async function runCases(overrides) {
  const bad = [];
  installHarness({ overrides });
  const { attachPhotoIntake } = await import(pkgUrl('link-design', 'photoIntake.ts'));
  const open = () => page(attachPhotoIntake);
  const same = (code, what, got, want) => {
    const [g, w] = [JSON.stringify(got), JSON.stringify(want)];
    if (g !== w) bad.push(`[${code}] ${what}: ${g}, нужно ${w}`);
  };
  const one = [file('a')];

  let p = open();
  let e = dispatch(p.inner, 'paste', clipboard(one, true));
  same('I1', 'файл принят окном', p.got, ['a+0']);
  same('I1', 'вставка погашена', e.defaultPrevented, true);
  same('I1', 'дошло до вложений', p.attachments, []);

  p = open();
  e = dispatch(p.inner, 'dragover', dragged(one));
  same('I2', 'dragover над окном', [e.defaultPrevented, e.dataTransfer.dropEffect], [true, 'copy']);
  e = dispatch(p.inner, 'drop', dragged(one));
  same('I2', 'файл принят окном', p.got, ['a+0']);
  same('I2', 'drop погашен', e.defaultPrevented, true);
  same('I2', 'дошло до вложений', p.attachments, []);

  p = open();
  e = dispatch(p.inner, 'paste', clipboard([], true));
  same('I3', 'вставка текста погашена', e.defaultPrevented, false);
  e = dispatch(p.inner, 'drop', dragged([]));
  same('I3', 'drop текста погашен', e.defaultPrevented, false);
  same('I3', 'текст дошёл до остальных', p.attachments, ['paste', 'paste', 'drop', 'drop']);
  same('I3', 'окно приняло текст', p.got, []);

  p = open();
  e = dispatch(p.backdrop, 'dragover', dragged(one));
  same(
    'I4',
    'dragover над подложкой',
    [e.defaultPrevented, e.dataTransfer.dropEffect],
    [true, 'none'],
  );
  e = dispatch(p.backdrop, 'drop', dragged(one));
  same('I4', 'drop над подложкой погашен', e.defaultPrevented, true);
  same('I4', 'принято над подложкой', [p.got, p.over, p.attachments], [[], [], []]);

  p = open();
  p.detach();
  dispatch(p.inner, 'paste', clipboard(one));
  e = dispatch(p.inner, 'drop', dragged(one));
  dispatch(p.inner, 'dragenter', dragged(one));
  same('I5', 'вложения снова получают файл', p.attachments, ['paste', 'paste', 'drop', 'drop']);
  same('I5', 'снятое окно приняло файл', [p.got, p.over, e.defaultPrevented], [[], [], false]);
  same('I5', 'слушателей на window', p.win.listeners.length, 4);

  p = open();
  dispatch(p.inner, 'paste', clipboard([file('a'), file('b')]));
  dispatch(p.inner, 'drop', dragged([file('c'), file('d')]));
  same('I6', 'из двух файлов', p.got, ['a+1', 'c+1']);

  p = open();
  p.enabled = false;
  dispatch(p.inner, 'paste', clipboard(one));
  dispatch(p.inner, 'dragenter', dragged(one));
  e = dispatch(p.inner, 'drop', dragged(one));
  same('I7', 'принято при сохранении', [p.got, p.over], [[], []]);
  same('I7', 'пропущено дальше', [p.attachments, e.defaultPrevented], [[], true]);

  for (const related of [true, false]) {
    const to = (node) => dragged(one, related ? node : null);
    p = open();
    dispatch(p.inner, 'dragenter', dragged(one));
    dispatch(p.other, 'dragenter', to(p.inner));
    dispatch(p.inner, 'dragleave', to(p.other));
    dispatch(p.other, 'dragover', dragged(one));
    same('I8', `между элементами, relatedTarget ${related}`, p.over, [true]);
    dispatch(p.other, 'dragleave', dragged(one));
    same('I8', `унесли из окна, relatedTarget ${related}`, p.over, [true, false]);
    dispatch(p.inner, 'dragenter', dragged(one));
    dispatch(p.inner, 'drop', dragged(one));
    same('I8', `после drop, relatedTarget ${related}`, p.over, [true, false, true, false]);
  }
  return bad;
}

const mutant = (name, from, to, expect) => ({ name, file: REL, from, to, expect });

const MUTANTS = [
  mutant('без захвата', '{ capture: true }', '{ capture: false }', 'I1'),
  mutant(
    'stopPropagation вместо Immediate',
    'e.stopImmediatePropagation()',
    'e.stopPropagation()',
    'I1',
  ),
  mutant('приём без проверки окна', 'if (inDialog(e.target)) accept(', 'accept(', 'I4'),
  mutant(
    'забытое снятие paste',
    "target.removeEventListener('paste', onPaste, CAPTURE);",
    '',
    'I5',
  ),
  mutant('забытое снятие drop', "target.removeEventListener('drop', onDrop, CAPTURE);", '', 'I5'),
  mutant('гасится и текст', 'if (items.length === 0) return;', '', 'I3'),
  mutant('приём во время сохранения', 'first && opts.enabled()', 'first', 'I7'),
  mutant('мигание между элементами', 'e.target === lastEntered', 'true', 'I8'),
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
