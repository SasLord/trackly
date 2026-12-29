// .svelte.ts extension REQUIRED — файл живёт рядом со сторами рун.
//
// Единая подписка на кадры IM (im_changed, im_state_changed, im_presence, im_presence_batch,
// im_typing, служебный
// ws_lost) и на ресинк WebSocket для всего
// пакета чата (D-08/D-09, ADR 0003 §7). Модули чата регистрируют обработчики здесь и сами
// сокет не открывают: соединение держат layout'ы (refcount-singleton в ws.ts).
import { onWsEvent, onWsResync } from '@trackly/transport/ws';
import type { ImFrame, ImPresenceBatchFrame, ImPresenceFrame } from '../types';

type FrameHandler = (frame: ImFrame) => void;
type ResyncHandler = () => void;

const frameHandlers = new Set<FrameHandler>();
const resyncHandlers = new Set<ResyncHandler>();

let refs = 0;
let offEvent: (() => void) | null = null;
let offResync: (() => void) | null = null;

/** Неизвестное состояние присутствия - null (кружка нет). */
function presenceStateOf(s: unknown): ImPresenceFrame['state'] {
  return s === 'online' || s === 'away' || s === 'offline' ? s : null;
}

/**
 * Приведение WS-кадра к ImFrame. Union WsEvent не расширяем (D-03): кадры IM приходят как
 * неизвестный тип, поэтому поля проверяются по одному. Иное или битое — null.
 * Поле origin сюда не переносится: его ставит только сам клиент (injectFrame).
 */
export function parseImFrame(e: unknown): ImFrame | null {
  if (!e || typeof e !== 'object') return null;
  const r = e as Record<string, unknown>;
  if (r.type === 'im_changed') {
    if (typeof r.conversationId !== 'number') return null;
    return {
      type: 'im_changed',
      conversationId: r.conversationId,
      rev: typeof r.rev === 'number' ? r.rev : 0,
    };
  }
  if (r.type === 'im_state_changed') {
    if (typeof r.scope !== 'string') return null;
    return {
      type: 'im_state_changed',
      conversationId: typeof r.conversationId === 'number' ? r.conversationId : null,
      scope: r.scope,
    };
  }
  if (r.type === 'im_presence') {
    if (typeof r.userId !== 'number') return null;
    return { type: 'im_presence', userId: r.userId, state: presenceStateOf(r.state) };
  }
  if (r.type === 'im_presence_batch') {
    if (!Array.isArray(r.users)) return null;
    const users: ImPresenceBatchFrame['users'] = [];
    for (const u of r.users as unknown[]) {
      const x = u as { userId?: unknown; state?: unknown } | null;
      if (typeof x?.userId !== 'number') continue;
      users.push({ userId: x.userId, state: presenceStateOf(x.state) });
    }
    return { type: 'im_presence_batch', users };
  }
  if (r.type === 'im_typing') {
    const s = r.state;
    if (typeof r.conversationId !== 'number' || typeof r.userId !== 'number') return null;
    if (typeof r.userName !== 'string') return null;
    if (s !== 'typing' && s !== 'sticker' && s !== 'stop') return null;
    return {
      type: 'im_typing',
      conversationId: r.conversationId,
      userId: r.userId,
      userName: r.userName,
      state: s,
    };
  }
  if (r.type === 'ws_lost') return { type: 'ws_lost' };
  return null;
}

/** Подписка на типизированные кадры IM; возвращает отписку. */
export function subscribeFrames(handler: FrameHandler): () => void {
  frameHandlers.add(handler);
  return () => {
    frameHandlers.delete(handler);
  };
}

/** Подписка на ресинк (перечитать всё тихо); возвращает отписку. */
export function subscribeResync(handler: ResyncHandler): () => void {
  resyncHandlers.add(handler);
  return () => {
    resyncHandlers.delete(handler);
  };
}

/**
 * Раздаёт кадр подписчикам, как пришедший по сети. Внешний источник - чат заявки: его события
 * приходят как WsEvent, вызывающий переводит их в ImFrame и ставит origin: 'request'.
 */
export function injectFrame(frame: ImFrame): void {
  for (const h of [...frameHandlers]) h(frame);
}

/** Запускает единственную подписку на WS (refcount: повтор не плодит подписок). */
export function startChatRealtime(): void {
  refs += 1;
  if (refs > 1) return;
  offEvent = onWsEvent((e) => {
    const frame = parseImFrame(e);
    if (frame) injectFrame(frame);
  });
  offResync = onWsResync(() => {
    for (const h of [...resyncHandlers]) h();
  });
}

/** Снимает ссылку; при нуле снимает обе подписки. */
export function stopChatRealtime(): void {
  if (refs === 0) return;
  refs -= 1;
  if (refs > 0) return;
  offEvent?.();
  offResync?.();
  offEvent = null;
  offResync = null;
}
