// Отправка сигнала набора (ONL-02, D-14..D-16). Компоненты зовут эти функции только из
// обработчиков событий, не из $effect. Желаемое состояние беседы: sticker, пока открыт хоть один
// источник; иначе typing, если ввод был меньше 5 с назад; иначе stop. typing и sticker
// повторяются каждые 3 с (TTL получателя 6 с). Очередь на беседу: в полёте не больше одного
// запроса, после него уходит только последнее состояние - stop не обгоняет typing. Ошибки
// глотаются (старый сервер отвечает 404), тостов нет. Скрытое окно гасит сигнал; панель, оставшаяся
// открытой, снова подаёт его, когда окно вернулось на экран.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';

export const TYPING_REPEAT_MS = 3000;
export const TYPING_IDLE_MS = 5000;

/** Ключ устройства для сервера; длина не больше 64 (потолок сервера). */
function makeDeviceKey(): string {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}

/**
 * Ключ этого окна (вкладки браузера, окна Link) - один на загрузку страницы. Сервер по нему
 * не рассылает stop одного окна, пока другое окно того же пользователя печатает (IN-01).
 */
export const TYPING_DEVICE = makeDeviceKey();

export type StickerSource = 'composer' | 'reaction';
type SignalState = 'typing' | 'sticker' | 'stop';

interface Conv {
  lastInput: number | null;
  sticker: Set<StickerSource>;
  /** Окно скрыто: открытая панель не сигналит, пока его не покажут снова. */
  paused: boolean;
  /** Последнее желаемое состояние и когда оно выставлено. */
  want: SignalState;
  wantAt: number;
  timer: ReturnType<typeof setTimeout> | undefined;
  busy: boolean;
  /** Состояние выставлено, пока запрос был в полёте. */
  queued: boolean;
}

const convs = new Map<number, Conv>();
/** Поколение пользователя: запросы прежнего ничего не досылают. */
let session = 0;

function entry(id: number): Conv {
  let c = convs.get(id);
  if (!c) {
    c = {
      lastInput: null,
      sticker: new Set(),
      paused: false,
      want: 'stop',
      wantAt: 0,
      timer: undefined,
      busy: false,
      queued: false,
    };
    convs.set(id, c);
  }
  return c;
}

function desired(c: Conv, now: number): SignalState {
  if (c.sticker.size > 0 && !c.paused) return 'sticker';
  return c.lastInput !== null && now - c.lastInput < TYPING_IDLE_MS ? 'typing' : 'stop';
}

function hidden(): boolean {
  return typeof document !== 'undefined' && document.visibilityState === 'hidden';
}

async function post(conversationId: number, state: SignalState): Promise<void> {
  try {
    await getChatHost().call('im_typing', { conversationId, state, device: TYPING_DEVICE });
  } catch {
    // Молча: строка у получателя гаснет по TTL.
  }
}

function drop(id: number, c: Conv): void {
  if (!c.busy && c.want === 'stop' && c.sticker.size === 0) convs.delete(id);
}

async function send(id: number, c: Conv): Promise<void> {
  const mine = session;
  c.busy = true;
  let state = c.want;
  for (;;) {
    await post(id, state);
    if (mine !== session) return;
    if (!c.queued) break;
    c.queued = false;
    if (state === 'stop' && c.want === 'stop') break;
    state = c.want;
  }
  c.busy = false;
  drop(id, c);
}

function disarm(c: Conv): void {
  if (c.timer !== undefined) clearTimeout(c.timer);
  c.timer = undefined;
}

/** Таймер до ближайшего повтора или до конца паузы без ввода. */
function arm(id: number, c: Conv, now: number): void {
  disarm(c);
  if (c.want === 'stop') return;
  let at = c.wantAt + TYPING_REPEAT_MS;
  if (c.want === 'typing' && c.lastInput !== null) at = Math.min(at, c.lastInput + TYPING_IDLE_MS);
  c.timer = setTimeout(
    () => {
      c.timer = undefined;
      evaluate(id, c);
    },
    Math.max(0, at - now),
  );
}

/** Шлёт состояние на переходе и повтор не раньше чем через 3 с. */
function evaluate(id: number, c: Conv): void {
  const now = Date.now();
  const state = desired(c, now);
  const repeat = state === c.want;
  if (repeat && state === 'stop') {
    drop(id, c);
    return;
  }
  if (repeat && now - c.wantAt < TYPING_REPEAT_MS) {
    arm(id, c, now);
    return;
  }
  c.want = state;
  c.wantAt = now;
  arm(id, c, now);
  // Из скрытой вкладки повторы не уходят.
  if (repeat && state !== 'stop' && hidden()) return;
  if (c.busy) c.queued = true;
  else void send(id, c);
}

/** Ввод нового сообщения или правки (D-14); пустое поле - stop. */
export function typingInput(conversationId: number, hasText: boolean): void {
  const c = entry(conversationId);
  c.lastInput = hasText ? Date.now() : null;
  evaluate(conversationId, c);
}

/** Открытие и закрытие панели эмодзи или выбора реакции (D-15). */
export function stickerOpen(conversationId: number, source: StickerSource, open: boolean): void {
  const c = entry(conversationId);
  if (open) {
    c.sticker.add(source);
    c.paused = false;
  } else c.sticker.delete(source);
  evaluate(conversationId, c);
}

/** Отправка, очистка, уход из беседы: гасит оба вида сигнала. */
export function typingStop(conversationId: number): void {
  const c = convs.get(conversationId);
  if (!c) return;
  c.lastInput = null;
  c.sticker.clear();
  evaluate(conversationId, c);
}

/** Держателей источника 'reaction' по беседам: облачко «☺+» и окно эмодзи меню (IN-05). */
const reactionHolds = new Map<number, number>();

function holdReaction(conversationId: number): void {
  const n = reactionHolds.get(conversationId) ?? 0;
  reactionHolds.set(conversationId, n + 1);
  if (n === 0) stickerOpen(conversationId, 'reaction', true);
}

function releaseReaction(conversationId: number): void {
  const n = reactionHolds.get(conversationId) ?? 0;
  if (n <= 1) {
    reactionHolds.delete(conversationId);
    if (n === 1) stickerOpen(conversationId, 'reaction', false);
  } else reactionHolds.set(conversationId, n - 1);
}

/**
 * Держит сигнал «выбирает стикер», пока узел в DOM (облачко реакций, полное окно эмодзи):
 * гаснет при любом исчезновении - закрытие, удаление сообщения, уход из беседы. Держателей
 * считается несколько: снятие одного не гасит сигнал другого; смена беседы без
 * размонтирования переносит сигнал (IN-05).
 */
export function holdReactionSignal(
  _node: unknown,
  conversationId: number,
): { update: (next: number) => void; destroy: () => void } {
  let current = conversationId;
  let held = true;
  holdReaction(current);
  return {
    update: (next) => {
      if (!held || next === current) return;
      releaseReaction(current);
      current = next;
      holdReaction(current);
    },
    // Повторное снятие того же держателя чужой счёт не уменьшает.
    destroy: () => {
      if (!held) return;
      held = false;
      releaseReaction(current);
    },
  };
}

/** Окно скрыто: stop по всем беседам (Link зовёт на link-window-hidden). */
export function stopAllTyping(): void {
  for (const [id, c] of [...convs]) {
    c.lastInput = null;
    c.paused = true;
    evaluate(id, c);
  }
}

/** Окно снова на экране: открытые панели подают сигнал заново (D-15). */
function resumeTyping(): void {
  for (const [id, c] of [...convs]) {
    if (!c.paused) continue;
    c.paused = false;
    evaluate(id, c);
  }
}

/** pagehide (D-16): stop уходит сразу, минуя очередь - ждать ответа уже некогда. */
function stopNow(): void {
  for (const [id, c] of [...convs]) {
    const owed = c.want !== 'stop' || c.queued;
    disarm(c);
    c.lastInput = null;
    c.sticker.clear();
    c.want = 'stop';
    c.queued = false;
    if (owed) void post(id, 'stop');
    drop(id, c);
  }
}

function reset(): void {
  session += 1;
  for (const c of convs.values()) disarm(c);
  convs.clear();
  reactionHolds.clear();
}

registerUserScopedReset(reset);

if (typeof document !== 'undefined') {
  document.addEventListener('visibilitychange', () => {
    if (hidden()) stopAllTyping();
    if (!hidden()) resumeTyping();
  });
}
if (typeof window !== 'undefined') {
  window.addEventListener('pagehide', stopNow);
  // Link: окно из трея возвращается без visibilitychange.
  window.addEventListener('focus', resumeTyping);
}
