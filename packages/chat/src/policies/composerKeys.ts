// Чистая политика простого поля ввода (UI-SPEC §9.1, CHT-09). Без рун и DOM: проверяется
// гейтом check-chat-send. Фаза 49 заменит поле на редактор; клавиши и лимит останутся.

/** Лимит текста сообщения, как IM_MAX_TEXT_CHARS на сервере (сервер всё равно проверяет). */
export const COMPOSER_MAX_CHARS = 20000;

export interface ComposerKeyEvent {
  key: string;
  shiftKey: boolean;
  isComposing: boolean;
  /** Safari шлёт keydown 229 уже после compositionend: тоже считаем композицией. */
  keyCode?: number;
  ctrlKey?: boolean;
  metaKey?: boolean;
  /** Физическая клавиша (`KeyB`): не зависит от раскладки (D-11). */
  code?: string;
}

/** Где стоит курсор и открыт ли список подсказок (фаза 49): от этого зависит смысл Enter. */
export interface ComposerKeyContext {
  inList: boolean;
  inCodeBlock: boolean;
  suggestOpen: boolean;
}

/**
 * `continue` — Enter продолжает блок (список, код) штатным поведением редактора;
 * `suggest` — клавишу обрабатывает список подсказок (@, :, эмодзи).
 */
export type ComposerKeyAction = 'send' | 'newline' | 'none' | 'continue' | 'suggest';

const SUGGEST_KEYS = new Set(['Enter', 'Tab', 'Escape', 'ArrowUp', 'ArrowDown']);

/**
 * Что делает клавиша: Enter отправляет, Shift+Enter — новая строка, при IME — ничего.
 * С контекстом (редактор фазы 49): при открытых подсказках Enter/Tab/Esc/стрелки — им; Ctrl/Cmd+Enter
 * отправляет везде; в списке и блоке кода Enter продолжает блок.
 */
export function composerKeyAction(
  e: ComposerKeyEvent,
  ctx?: ComposerKeyContext,
): ComposerKeyAction {
  if (ctx?.suggestOpen && SUGGEST_KEYS.has(e.key) && !e.isComposing && e.keyCode !== 229)
    return 'suggest';
  if (e.key !== 'Enter') return 'none';
  if (e.isComposing || e.keyCode === 229) return 'none';
  if (ctx !== undefined) {
    if (e.ctrlKey || e.metaKey) return 'send';
    if ((ctx.inList || ctx.inCodeBlock) && !e.shiftKey) return 'continue';
  }
  return e.shiftKey ? 'newline' : 'send';
}

export type PhysicalShortcut = 'bold' | 'italic' | 'underline' | 'link' | 'undo' | 'redo';

const PHYSICAL_CODES: Record<string, PhysicalShortcut> = {
  KeyB: 'bold',
  KeyI: 'italic',
  KeyU: 'underline',
  KeyK: 'link',
  KeyZ: 'undo',
  KeyY: 'redo',
};

/**
 * Горячая клавиша по физической клавише на НЕ-латинской раскладке (D-11). На латинской (`key` —
 * ASCII-буква) возвращает null: её обрабатывает штатный keymap редактора. Shift+Z — повтор.
 * Во время композиции IME (isComposing, keyCode 229) — всегда null.
 */
export function physicalShortcut(e: ComposerKeyEvent): PhysicalShortcut | null {
  if (e.isComposing || e.keyCode === 229) return null;
  if (!(e.ctrlKey || e.metaKey)) return null;
  if (/^[A-Za-z]$/u.test(e.key)) return null;
  const action = e.code === undefined ? undefined : PHYSICAL_CODES[e.code];
  if (action === undefined) return null;
  if (action === 'undo' && e.shiftKey) return 'redo';
  return action;
}

/** Можно ли отправить: не пусто (после обрезки) и не длиннее лимита. */
export function canSend(text: string): boolean {
  if (text.trim() === '') return false;
  return [...text].length <= COMPOSER_MAX_CHARS;
}
