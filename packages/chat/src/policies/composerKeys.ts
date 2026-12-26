// Чистая политика простого поля ввода (UI-SPEC §9.1, CHT-09). Без рун и DOM: проверяется
// гейтом check-chat-send. Фаза 49 заменит поле на редактор; клавиши и лимит останутся.

import type { LimitReason } from '../editor/extensions/limits';
import { isWireBody, plainLength } from './draftDoc';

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

/**
 * Режим и место курсора (фаза 49). G-2, решение пользователя: смысл Enter определяет ТОЛЬКО панель
 * «Aa» (`toolbarOpen`), а не положение курсора; `inList`/`inCodeBlock` нужны лишь для Shift+Enter.
 */
export interface ComposerKeyContext {
  toolbarOpen: boolean;
  inList: boolean;
  inCodeBlock: boolean;
  /** Фаза 54 (D-04): курсор в таблице. */
  inTable: boolean;
  suggestOpen: boolean;
  /** Фаза 50 (D-03): идёт правка сообщения. */
  editing?: boolean;
  /** Фаза 50 (D-03): поле ввода пусто. */
  fieldEmpty?: boolean;
}

/**
 * `continue` — Enter обрабатывает сам редактор (панель «Aa» открыта);
 * `suggest` — клавишу обрабатывает список подсказок (@, :, эмодзи);
 * `newlineInCode` — перевод строки внутри блока кода (штатный Shift+Enter вышел бы из блока);
 * `splitItem` — новый пункт списка (панель закрыта, Shift+Enter);
 * `editLast` — ↑ в пустом поле: правка последнего своего сообщения (D-03);
 * `cancelEdit` — Esc в режиме правки (D-03).
 */
export type ComposerKeyAction =
  | 'send'
  | 'newline'
  | 'none'
  | 'continue'
  | 'suggest'
  | 'newlineInCode'
  | 'splitItem'
  | 'editLast'
  | 'cancelEdit';

const SUGGEST_KEYS = new Set(['Enter', 'Tab', 'Escape', 'ArrowUp', 'ArrowDown']);

/**
 * В таблице (фаза 54, D-04) — исключение из правила «Enter определяет панель Aa»: Enter и
 * Shift+Enter всегда штатные (`continue`), отправка только Ctrl/Cmd+Enter.
 * Что делает клавиша: Enter отправляет, Shift+Enter — новая строка, при IME — ничего.
 * С контекстом (редактор фазы 49): при открытых подсказках Enter/Tab/Esc/стрелки — им; Ctrl/Cmd+Enter
 * отправляет везде; при открытой панели «Aa» Enter штатный (новая строка), при закрытой — отправка;
 * Shift+Enter при закрытой панели: код — перевод строки в коде, список — новый пункт.
 */
export function composerKeyAction(
  e: ComposerKeyEvent,
  ctx?: ComposerKeyContext,
): ComposerKeyAction {
  if (ctx?.suggestOpen && SUGGEST_KEYS.has(e.key) && !e.isComposing && e.keyCode !== 229)
    return 'suggest';
  if (ctx?.editing && e.key === 'Escape' && !e.isComposing && e.keyCode !== 229)
    return 'cancelEdit';
  if (
    ctx !== undefined &&
    ctx.editing !== true &&
    ctx.fieldEmpty === true &&
    e.key === 'ArrowUp' &&
    !e.shiftKey &&
    !e.ctrlKey &&
    !e.metaKey &&
    !e.isComposing &&
    e.keyCode !== 229
  )
    return 'editLast';
  if (e.key !== 'Enter') return 'none';
  if (e.isComposing || e.keyCode === 229) return 'none';
  if (ctx !== undefined) {
    if (e.ctrlKey || e.metaKey) return 'send';
    if (ctx.inTable) return 'continue';
    if (ctx.toolbarOpen && !e.shiftKey) return 'continue';
    if (e.shiftKey) {
      if (ctx.inCodeBlock) return 'newlineInCode';
      if (!ctx.toolbarOpen && ctx.inList) return 'splitItem';
      return 'newline';
    }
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

/**
 * Можно ли отправить документ: есть содержимое (текст или файлы-чипы) и длина проекции не больше
 * лимита. `plainLen` — длина по живому документу редактора, когда тело в сторе отстало из-за
 * отказа зеркала схемы; без неё берётся длина тела. `liveInvalid` — зеркало схемы отвергло живой
 * документ: тело в сторе устарело, и отправка ушла бы не тем, что на экране (CR-02).
 */
export function canSendDoc(
  body: string,
  chipCount: number,
  plainLen?: number,
  liveInvalid = false,
): boolean {
  if (liveInvalid) return false;
  const hasText = isWireBody(body) ? true : body.trim() !== '';
  if (!hasText && chipCount <= 0) return false;
  return (plainLen ?? plainLength(body)) <= COMPOSER_MAX_CHARS;
}

/**
 * Нейтральный текст под полем, когда редактор отклонил ввод или вставку по лимиту документа
 * (WR-06): без него большая вставка просто «не происходит».
 */
export function limitText(reason: LimitReason): string {
  return LIMIT_TEXT[reason];
}

const LIMIT_TEXT: Record<LimitReason, string> = {
  depth: 'Слишком глубокая вложенность: вставка не выполнена',
  nodes: 'Слишком много элементов: вставка не выполнена',
  tableRows: 'Не больше 100 строк в таблице',
  tableCols: 'Не больше 20 столбцов в таблице',
  tableCells: 'Не больше 500 ячеек в сообщении',
  tables: 'Не больше 5 таблиц в сообщении',
  cellContent: 'В ячейке таблицы это недоступно',
};

/** Что сейчас происходит: открыт ли список подсказок и панель «Aa» (G-2: режим = панель). */
export interface ComposerHintContext {
  suggestOpen: boolean;
  toolbarOpen: boolean;
  /** Курсор в таблице: подсказка про Tab и Ctrl+Enter (D-04). */
  inTable?: boolean;
  /** Идёт правка: Ctrl+Enter сохраняет, Esc отменяет (UAT фазы 54, Q3). */
  editing?: boolean;
}

/**
 * Подсказка под полем по режиму; на macOS Ctrl показывается как ⌘. При правке смысл клавиш тот же,
 * что при отправке (Enter решает панель «Aa», в таблице — Tab), меняется только глагол: «сохранить»
 * и «Esc — отмена».
 */
export function composerHint(ctx: ComposerHintContext, isMac: boolean): string {
  const mod = isMac ? '⌘' : 'Ctrl';
  if (ctx.suggestOpen) return '↑↓ — выбрать, Enter — вставить, Esc — закрыть';
  const verb = ctx.editing === true ? 'сохранить' : 'отправить';
  const esc = ctx.editing === true ? ', Esc — отмена' : '';
  if (ctx.inTable) return `Tab — следующая ячейка, ${mod}+Enter — ${verb}${esc}`;
  if (ctx.toolbarOpen) return `Enter — новая строка, ${mod}+Enter — ${verb}${esc}`;
  if (ctx.editing === true) return 'Enter — сохранить, Esc — отмена';
  return 'Enter — отправить, Shift+Enter — новая строка';
}

/** Подсказка акцентного цвета только в режиме «Aa» и не поверх списка подсказок. */
export function hintAccent(ctx: ComposerHintContext): boolean {
  return ctx.toolbarOpen && !ctx.suggestOpen;
}

/** Счётчик «18 400 / 20 000» (неразрывный пробел тысяч); null, пока длина меньше 90% лимита. */
export function counterText(length: number): string | null {
  if (length < Math.floor(COMPOSER_MAX_CHARS * 0.9)) return null;
  const f = (n: number): string => String(n).replace(/\B(?=(\d{3})+(?!\d))/g, '\u00a0');
  return `${f(length)} / ${f(COMPOSER_MAX_CHARS)}`;
}
