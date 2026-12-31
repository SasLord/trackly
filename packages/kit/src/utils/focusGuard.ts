// Кому достаётся фокус, когда элемент появился сам, а не по щелчку в него (Фаза 57, WR-C1, IN-C5).

const KEEP = 'data-keep-focus';

/** Верхнее открытое окно. Признак окна общий у обеих ДС. */
function topDialog(): HTMLElement | undefined {
  const dialogs = document.querySelectorAll<HTMLElement>('[aria-modal="true"]');
  return dialogs[dialogs.length - 1];
}

/** Поверх `el` открыто окно: фокус под него не уходит. */
export function coveredByDialog(el: HTMLElement | null | undefined): boolean {
  const top = topDialog();
  return top !== undefined && !(el && top.contains(el));
}

/** Нажатой кнопки (карточки уведомления) на экране уже нет: фокус возвращается в открытое окно. */
export function refocusDialog(): void {
  if (document.activeElement === document.body) topDialog()?.focus();
}

/** Выбор сделан с клавиатуры: пока фокус здесь, появившееся поле его не забирает. */
export function focusFromKeyboard(el: HTMLElement | null | undefined): void {
  if (!el) return;
  el.setAttribute(KEEP, '');
  el.addEventListener('blur', () => el.removeAttribute(KEEP), { once: true });
  el.focus();
}

/** Может ли появившееся поле взять фокус себе. */
export function mayTakeFocus(el: HTMLElement): boolean {
  if (document.activeElement?.hasAttribute(KEEP)) return false;
  return !coveredByDialog(el);
}
