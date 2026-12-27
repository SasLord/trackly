// Отправка сигнала набора (ONL-02, D-14..D-16). Компоненты зовут эти функции только из
// обработчиков событий, не из $effect. Желаемое состояние беседы: sticker, пока открыт хоть один
// источник; иначе typing, если ввод был меньше 5 с назад; иначе stop. typing и sticker
// повторяются каждые 3 с (TTL получателя 6 с). Очередь на беседу: в полёте не больше одного
// запроса, после него уходит только последнее состояние - stop не обгоняет typing. Ошибки
// глотаются (старый сервер отвечает 404), тостов нет.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';

export const TYPING_REPEAT_MS = 3000;
export const TYPING_IDLE_MS = 5000;

export type StickerSource = 'composer' | 'reaction';
type SignalState = 'typing' | 'sticker' | 'stop';

interface Conv {
  lastInput: number | null;
  sticker: Set<StickerSource>;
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
  if (c.sticker.size > 0) return 'sticker';
  return c.lastInput !== null && now - c.lastInput < TYPING_IDLE_MS ? 'typing' : 'stop';
}

function hidden(): boolean {
  return typeof document !== 'undefined' && document.visibilityState === 'hidden';
}

async function post(conversationId: number, state: SignalState): Promise<void> {
  try {
    await getChatHost().call('im_typing', { conversationId, state });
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
  if (open) c.sticker.add(source);
  else c.sticker.delete(source);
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

/** Окно скрыто: stop по всем беседам (Link зовёт на link-window-hidden). */
export function stopAllTyping(): void {
  for (const id of [...convs.keys()]) typingStop(id);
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
}

registerUserScopedReset(reset);

if (typeof document !== 'undefined') {
  document.addEventListener('visibilitychange', () => {
    if (hidden()) stopAllTyping();
  });
}
if (typeof window !== 'undefined') {
  window.addEventListener('pagehide', stopNow);
}
