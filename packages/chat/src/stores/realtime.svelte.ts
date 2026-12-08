// .svelte.ts extension REQUIRED — файл живёт рядом со сторами рун.
//
// Единая подписка на кадры IM (im_changed, im_state_changed) и на ресинк WebSocket для всего
// пакета чата (D-08/D-09, ADR 0003 §7). Модули чата регистрируют обработчики здесь и сами
// сокет не открывают: соединение держат layout'ы (refcount-singleton в ws.ts).
import { onWsEvent, onWsResync } from '@trackly/transport/ws';
import type { ImFrame } from '../types';

type FrameHandler = (frame: ImFrame) => void;
type ResyncHandler = () => void;

const frameHandlers = new Set<FrameHandler>();
const resyncHandlers = new Set<ResyncHandler>();

let refs = 0;
let offEvent: (() => void) | null = null;
let offResync: (() => void) | null = null;

/**
 * Приведение WS-кадра к ImFrame. Union WsEvent не расширяем (D-03): кадры IM приходят как
 * неизвестный тип, поэтому поля проверяются по одному. Иное или битое — null.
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

/** Запускает единственную подписку на WS (refcount: повтор не плодит подписок). */
export function startChatRealtime(): void {
  refs += 1;
  if (refs > 1) return;
  offEvent = onWsEvent((e) => {
    const frame = parseImFrame(e);
    if (!frame) return;
    for (const h of [...frameHandlers]) h(frame);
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
