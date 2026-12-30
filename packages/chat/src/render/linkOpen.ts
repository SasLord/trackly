// Открытие ссылок в отрисованном сообщении (Phase 49, D-12; CR-01, WR-02 ревью фазы 49).
// Функции без рун, DOM только параметром: проверяются гейтом check-chat-linkify-editor.
//
// DocView рекурсивен: ссылка рисуется в экземпляре узла `text` (doc -> paragraph -> text), а
// модальное окно LinkConfirm — только в корневом. Поэтому состояние подтверждения живёт в корне,
// а потомки получают по ctx функцию-открыватель корня (`confirmOpener`), а не своё состояние.

import { classifyHref, needsLinkConfirm } from '../policies/linkPolicy';

export type OpenConfirm = (href: string) => void;

/**
 * Открыватель подтверждения для экземпляра DocView. Корень открывает своё окно (`own`),
 * некорневой экземпляр передаёт дальше открыватель родителя (`inherited`). Свой открыватель у
 * некорневого — это CR-01: состояние пишется туда, где окно не нарисовано.
 */
export function confirmOpener(
  root: boolean,
  own: OpenConfirm,
  inherited: OpenConfirm | undefined,
): OpenConfirm {
  if (root) return own;
  return inherited ?? own;
}

interface Prevent {
  preventDefault(): void;
}

/**
 * Клик по ссылке. Нужна проверка (UNC, file://, недопустимый адрес, подменённый видимый текст) —
 * окно подтверждения корня. Иначе web/mail открывает хост (если умеет), без хоста — браузер.
 */
export function activateLink(
  e: Prevent,
  href: string,
  visible: string,
  open: OpenConfirm,
  openExternal?: (url: string) => void,
): void {
  if (needsLinkConfirm(href, visible)) {
    e.preventDefault();
    open(href);
    return;
  }
  const k = classifyHref(href);
  if ((k === 'web' || k === 'mail') && openExternal) {
    e.preventDefault();
    openExternal(href);
  }
}

/**
 * «Открыть» в окне подтверждения. Без хоста щёлкает временную ссылку target=_blank, а не зовёт
 * window.open: в десктопном Trackly webview его молча гасит, а клик по ссылке перехватывает
 * plugin-shell и открывает внешний браузер. В LAN-браузере это обычная новая вкладка.
 */
export function openWebHref(
  href: string,
  openExternal?: (url: string) => void,
  doc: Pick<typeof document, 'createElement' | 'body'> = document,
): void {
  const k = classifyHref(href);
  if (k !== 'web' && k !== 'mail') return;
  if (openExternal) {
    openExternal(href);
    return;
  }
  const a = doc.createElement('a');
  a.href = href;
  a.target = '_blank';
  a.rel = 'noopener noreferrer';
  a.hidden = true;
  doc.body.appendChild(a);
  a.click();
  a.remove();
}

/** Enter/пробел на ссылке без href (UNC/file/недопустимый адрес): окно подтверждения корня. */
export function keyActivateLink(
  e: Prevent & { key: string },
  href: string,
  open: OpenConfirm,
): void {
  if (e.key !== 'Enter' && e.key !== ' ') return;
  e.preventDefault();
  open(href);
}

type Obj = Record<string, unknown>;

/** Адрес метки link у text-узла или null. */
function linkHref(n: Obj): string | null {
  if (n['type'] !== 'text' || !Array.isArray(n['marks'])) return null;
  for (const m of n['marks'] as unknown[]) {
    if (typeof m !== 'object' || m === null) continue;
    const mo = m as Obj;
    const a = mo['attrs'];
    if (mo['type'] === 'link' && typeof a === 'object' && a !== null) {
      const h = (a as Obj)['href'];
      if (typeof h === 'string') return h;
    }
  }
  return null;
}

/**
 * Полный видимый текст ссылки для каждого ребёнка абзаца (WR-02). Соседние text-узлы с одним и
 * тем же адресом ссылки склеиваются: ссылка «bank.r» жирным + «u» обычным показывает «bank.ru»,
 * и сравнивать с адресом надо склеенный текст, а не кусок. Для не-ссылок — undefined.
 */
export function linkRunTexts(children: readonly Obj[]): (string | undefined)[] {
  const out: (string | undefined)[] = children.map(() => undefined);
  let i = 0;
  while (i < children.length) {
    const href = linkHref(children[i] as Obj);
    if (href === null) {
      i += 1;
      continue;
    }
    let j = i;
    let text = '';
    while (j < children.length && linkHref(children[j] as Obj) === href) {
      const t = (children[j] as Obj)['text'];
      text += typeof t === 'string' ? t : '';
      j += 1;
    }
    for (let k = i; k < j; k++) out[k] = text;
    i = j;
  }
  return out;
}
