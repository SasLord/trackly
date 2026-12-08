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
}

export type ComposerKeyAction = 'send' | 'newline' | 'none';

/** Что делает клавиша: Enter отправляет, Shift+Enter — новая строка, при IME — ничего. */
export function composerKeyAction(e: ComposerKeyEvent): ComposerKeyAction {
  if (e.key !== 'Enter') return 'none';
  if (e.isComposing || e.keyCode === 229) return 'none';
  return e.shiftKey ? 'newline' : 'send';
}

/** Можно ли отправить: не пусто (после обрезки) и не длиннее лимита. */
export function canSend(text: string): boolean {
  if (text.trim() === '') return false;
  return [...text].length <= COMPOSER_MAX_CHARS;
}
