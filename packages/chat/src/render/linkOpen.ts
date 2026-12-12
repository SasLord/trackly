// Открытие ссылок в отрисованном сообщении (Phase 49, D-12; CR-01 ревью фазы 49).
// Чистые функции без рун и DOM: проверяются гейтом check-chat-linkify-editor.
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
