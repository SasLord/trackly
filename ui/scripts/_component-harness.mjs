// [_component-harness] Запуск настоящих .svelte в Node поверх _rune-harness (jsdom в проекте нет).
//
// Компоненты из `real` компилируются для клиента и монтируются в маленький подставной DOM: щелчки,
// эффекты и повторная отрисовка настоящие. Остальные .svelte заменяет заглушка: она запоминает
// свойства (`seen`), при open !== false рисует children и footer, а Button и LkButton - кнопкой.
// Стили вырезаются. Ограничение: раскладки, фокуса браузера и вида на экране здесь нет.

import { Buffer } from 'node:buffer';
import { register } from 'node:module';
import { pathToFileURL } from 'node:url';
import { CACHE_DIR, CACHED, installHarness, UI } from './_rune-harness.mjs';

const HOOKS = `
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath, pathToFileURL } from 'node:url';
${CACHED}
let cfg;
let req;
export async function initialize(data) {
  cfg = data;
  req = createRequire(pathToFileURL(path.join(cfg.ui, 'package.json')));
}
export async function resolve(spec, ctx, next) {
  // Без условия browser пакет svelte отдаёт серверную сборку: onMount в ней ничего не делает.
  // Берётся всегда из ui: не у каждого пакета он есть в node_modules.
  if (spec === 'svelte' || spec.startsWith('svelte/')) {
    const parentURL = pathToFileURL(path.join(cfg.ui, 'package.json')).href;
    return next(spec, { ...ctx, parentURL, conditions: ['browser', ...ctx.conditions] });
  }
  return next(spec, ctx);
}
const BUTTON = '<button type="button" disabled={p.disabled} onclick={p.onclick}>{@render p.children?.()}</button>';
const OTHER = '{#if p.open !== false}{@render p.children?.()}{@render p.footer?.()}{/if}';
function stub(name) {
  // Не onDestroy: ветку, созданную и отброшенную за одно обновление, svelte не монтирует, onDestroy
  // в ней не сработает, и заглушка осталась бы в списке живых.
  return '<script>const p = $props(); const gone = globalThis.__ui.seen(' + JSON.stringify(name) + ', p);' +
    '$effect.pre(() => gone);</script>' +
    (/^(Lk)?Button$/.test(name) ? BUTTON : OTHER);
}
export async function load(url, ctx, next) {
  if (!url.startsWith('file:') || !url.endsWith('.svelte')) return next(url, ctx);
  const p = fileURLToPath(url);
  const name = path.basename(p, '.svelte');
  let src;
  if (cfg.real.includes(p)) {
    src = fs.readFileSync(p, 'utf8');
    for (const [from, to] of cfg.overrides[p] ?? []) {
      const n = src.split(from).length - 1;
      if (n !== 1) throw new Error('[_component-harness] якорь мутации встречается ' + n + ' раз в ' + p + ': ' + from);
      src = src.replace(from, () => to);
    }
    src = src.replace(/<style[\\s\\S]*?<\\/style>/g, '');
  } else src = stub(name);
  const source = cached(cfg.cache, p, src, () => {
    const { compile } = req('svelte/compiler');
    return compile(src, { filename: p, name, generate: 'client', fragments: 'tree', dev: false }).js.code;
  });
  return { format: 'module', source, shortCircuit: true };
}
`;

// --- Подставной DOM: ровно то, что нужно клиентской сборке svelte с fragments: 'tree'. ---

class Target {
  #on = [];
  addEventListener(type, fn, opts) {
    this.#on.push({ type, fn, capture: opts === true || opts?.capture === true });
  }
  removeEventListener(type, fn, opts) {
    const capture = opts === true || opts?.capture === true;
    this.#on = this.#on.filter((l) => l.type !== type || l.fn !== fn || l.capture !== capture);
  }
  fire(event, capture) {
    for (const l of [...this.#on])
      if (l.type === event.type && l.capture === capture) l.fn.call(this, event);
  }
}

class Node extends Target {
  parentNode = null;
  childNodes = [];
  get firstChild() {
    return this.childNodes[0] ?? null;
  }
  get lastChild() {
    return this.childNodes.at(-1) ?? null;
  }
  get nextSibling() {
    const all = this.parentNode?.childNodes;
    return all?.[all.indexOf(this) + 1] ?? null;
  }
  get isConnected() {
    return this === globalThis.document.body || (this.parentNode?.isConnected ?? false);
  }
  get textContent() {
    return this.childNodes.map((n) => (n instanceof Comment ? '' : n.textContent)).join('');
  }
  set textContent(text) {
    for (const n of [...this.childNodes]) n.remove();
    if (text !== '') this.append(new Text(text));
  }
  insertAt(at, nodes) {
    for (const node of nodes) {
      const list = node instanceof DocumentFragment ? [...node.childNodes] : [node];
      for (const n of list) {
        n.remove();
        const i = at === null ? this.childNodes.length : this.childNodes.indexOf(at);
        this.childNodes.splice(i, 0, n);
        n.parentNode = this;
      }
    }
  }
  append(...nodes) {
    this.insertAt(null, nodes);
  }
  appendChild(node) {
    this.append(node);
    return node;
  }
  insertBefore(node, at) {
    this.insertAt(at, [node]);
    return node;
  }
  // Без родителя вставка ничего не делает, как в браузере: так svelte готовит новые строки {#each}.
  before(...nodes) {
    this.parentNode?.insertAt(this, nodes);
  }
  after(...nodes) {
    this.parentNode?.insertAt(this.nextSibling, nodes);
  }
  remove() {
    if (this.parentNode === null) return;
    this.parentNode.childNodes = this.parentNode.childNodes.filter((n) => n !== this);
    this.parentNode = null;
  }
  removeChild(node) {
    node.remove();
    return node;
  }
  contains(node) {
    for (let n = node; n; n = n.parentNode) if (n === this) return true;
    return false;
  }
  cloneNode(deep) {
    const copy = this.copy();
    if (deep) copy.append(...this.childNodes.map((n) => n.cloneNode(true)));
    return copy;
  }
  getRootNode() {
    return globalThis.document;
  }
}

class Text extends Node {
  nodeType = 3;
  constructor(data) {
    super();
    this.data = String(data);
  }
  get nodeValue() {
    return this.data;
  }
  set nodeValue(v) {
    this.data = String(v);
  }
  get textContent() {
    return this.data;
  }
  set textContent(v) {
    this.data = String(v);
  }
  copy() {
    return new Text(this.data);
  }
}

class Comment extends Text {
  nodeType = 8;
  copy() {
    return new Comment(this.data);
  }
}

class DocumentFragment extends Node {
  nodeType = 11;
  copy() {
    return new DocumentFragment();
  }
}

class Element extends Node {
  nodeType = 1;
  attrs = new Map();
  style = {
    setProperty(name, value) {
      this[name] = value;
    },
    removeProperty(name) {
      delete this[name];
    },
  };
  constructor(tag) {
    super();
    this.localName = tag.toLowerCase();
    this.nodeName = this.tagName = tag.toUpperCase();
  }
  get attributes() {
    return [...this.attrs].map(([name, value]) => ({ name, value }));
  }
  getAttribute(name) {
    return this.attrs.get(name) ?? null;
  }
  setAttribute(name, value) {
    this.attrs.set(name, String(value));
  }
  removeAttribute(name) {
    this.attrs.delete(name);
  }
  hasAttribute(name) {
    return this.attrs.has(name);
  }
  get className() {
    return this.getAttribute('class') ?? '';
  }
  set className(v) {
    this.setAttribute('class', v);
  }
  get classList() {
    const has = (c) => this.className.split(/\s+/).includes(c);
    return {
      contains: has,
      toggle: (c, on = !has(c)) => {
        const rest = this.className.split(/\s+/).filter((x) => x !== c && x !== '');
        this.className = (on ? [...rest, c] : rest).join(' ');
      },
    };
  }
  // Поиск по селектору не поддержан: он нужен компонентам только для фокуса.
  closest() {
    return null;
  }
  querySelector() {
    return null;
  }
  focus() {
    globalThis.document.activeElement = this;
  }
  copy() {
    const el = new this.constructor(this.localName);
    for (const [k, v] of this.attrs) el.attrs.set(k, v);
    return el;
  }
}
class HTMLElement extends Element {}
class HTMLButtonElement extends HTMLElement {
  // Свойство, а не атрибут: так его ставит svelte.
  disabled = false;
}

function installDom() {
  const doc = new Target();
  const create = (tag) =>
    tag.toLowerCase() === 'button' ? new HTMLButtonElement(tag) : new HTMLElement(tag);
  Object.assign(doc, {
    nodeType: 9,
    visibilityState: 'visible',
    createElement: create,
    createElementNS: (_ns, tag) => create(tag),
    createTextNode: (t) => new Text(t),
    createComment: (t) => new Comment(t),
    createDocumentFragment: () => new DocumentFragment(),
    importNode: (n, deep) => n.cloneNode(deep),
    querySelector: () => null,
    querySelectorAll: () => [],
    contains: (n) => n === doc || doc.body.contains(n),
    getElementById: () => null,
    hasFocus: () => true,
  });
  doc.body = new HTMLElement('body');
  doc.activeElement = doc.body;
  doc.documentElement = doc.head = new HTMLElement('html');
  const win = new Target();
  Object.assign(win, { document: doc, location: { hash: '#/' } });
  Object.assign(globalThis, {
    window: win,
    document: doc,
    Node,
    Text,
    Comment,
    Element,
    HTMLElement,
    DocumentFragment,
  });
  // Node 20 в CI: глобального navigator нет.
  if (globalThis.navigator === undefined) globalThis.navigator = { userAgent: 'node' };
}

const squash = (s) => s.replace(/\s+/g, ' ').trim();

/**
 * Ставит стенд. `real` - абсолютные пути компонентов, которые исполняются настоящими; остальные
 * параметры - как у installHarness. Вызывать до первого import() компонентов.
 */
export async function installComponents({ real, stubs = {}, overrides = {}, roots = [] }) {
  installDom();
  let live = [];
  globalThis.__ui = {
    seen(name, props) {
      const item = { name, props };
      live.push(item);
      return () => (live = live.filter((x) => x !== item));
    },
  };
  installHarness({ stubs, overrides, roots });
  register('data:text/javascript;base64,' + Buffer.from(HOOKS).toString('base64'), {
    data: { ui: UI, real, overrides, cache: CACHE_DIR },
  });
  const { flushSync, mount, unmount } = await import('svelte');
  // Сразу все: чужой якорь мутации или ошибка сборки обязаны уронить гейт, а не один из кейсов.
  for (const file of real) await import(pathToFileURL(file).href);

  const settle = async () => {
    for (let i = 0; i < 5; i++) {
      flushSync();
      await new Promise((r) => globalThis.setImmediate(r));
      // apiCall каждый раз зовёт import(), а в Node 20 ответ на него идёт через поток загрузчика
      // дольше любого числа setImmediate. Свой import встаёт в ту же очередь и ждёт прежние.
      await import('svelte');
    }
  };

  const opened = new Set();
  /** Убирает всё, что осталось на экране: сорвавшийся кейс не роняет следующие. */
  const closeAll = async () => {
    for (const close of [...opened]) await close();
  };

  /** Монтирует компонент по абсолютному пути; `context` - Map для getContext. */
  async function open(file, props = {}, context = undefined) {
    const { default: Component } = await import(pathToFileURL(file).href);
    const target = new HTMLElement('div');
    globalThis.document.body.append(target);
    const app = mount(Component, { target, props, context });
    await settle();
    const close = async () => {
      opened.delete(close);
      await unmount(app);
      target.remove();
      await settle();
    };
    opened.add(close);
    const all = (node = target) => [node, ...node.childNodes.flatMap((n) => all(n))];
    const label = (el) => el.getAttribute('aria-label') ?? squash(el.textContent);
    const buttons = () => all().filter((n) => n instanceof HTMLButtonElement);
    return {
      text: () => squash(target.textContent),
      /** Подписи кнопок по порядку. */
      labels: () => buttons().map(label),
      /** Щелчок по n-й кнопке с такой подписью; нет кнопки или она отключена - исключение. */
      async click(name, n = 0) {
        const el = buttons().filter((b) => label(b) === name)[n];
        if (!el) throw new Error(`нет кнопки «${name}»: ${buttons().map(label).join(', ')}`);
        if (el.disabled) throw new Error(`кнопка «${name}» отключена`);
        const chain = [];
        for (let x = el; x; x = x.parentNode) chain.push(x);
        chain.push(globalThis.document, globalThis.window);
        const event = {
          type: 'click',
          target: el,
          cancelBubble: false,
          composedPath: () => chain,
          preventDefault() {},
          stopPropagation() {
            this.cancelBubble = true;
          },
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
        await settle();
      },
      close,
    };
  }

  /** Свойства живых заглушек с таким именем; читаются в момент обращения. */
  const seen = (name) => live.filter((x) => x.name === name).map((x) => x.props);
  /** Единственная заглушка с таким именем. */
  const one = (name) => {
    const found = seen(name);
    if (found.length !== 1) throw new Error(`${name}: на экране ${found.length}, нужен один`);
    return found[0];
  };
  return { open, closeAll, seen, one, settle };
}
