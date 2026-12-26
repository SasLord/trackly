// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Тосты острова чата: очередь коротких сообщений (ошибка / сведение), автоскрытие ~5 с,
// два одинаковых подряд не множатся. Тост с действием живёт 8 с и замирает, пока на нём курсор или
// фокус (UI-SPEC 55.1 §5.4). Рисует ChatToastHost (монтируется в ChatShell).
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';

export const CHAT_TOAST_MS = 5000;
export const CHAT_ACTION_TOAST_MS = 8000;

/** Что держит тост на экране. */
export type ToastHold = 'hover' | 'focus';

export interface ChatToast {
  id: number;
  kind: 'error' | 'info';
  text: string;
  /** Кнопка-ссылка в тосте (например «Открыть беседу»). */
  action?: { label: string; run: () => void };
  /** Текст без сокращений: подсказка и доступное имя. */
  fullText?: string;
}

export const chatToasts = $state({ items: [] as ChatToast[] });

let nextId = 1;
const timers = new Map<number, ReturnType<typeof setTimeout>>();
const holds = new Map<number, Set<ToastHold>>();

function arm(id: number): void {
  const old = timers.get(id);
  if (old !== undefined) clearTimeout(old);
  if (holds.get(id)?.size) return;
  const item = chatToasts.items.find((x) => x.id === id);
  if (!item) return;
  const ms = item.action ? CHAT_ACTION_TOAST_MS : CHAT_TOAST_MS;
  timers.set(
    id,
    setTimeout(() => dismissChatToast(id), ms),
  );
}

export function holdChatToast(id: number, reason: ToastHold): void {
  const set = holds.get(id) ?? new Set<ToastHold>();
  set.add(reason);
  holds.set(id, set);
  const t = timers.get(id);
  if (t !== undefined) clearTimeout(t);
  timers.delete(id);
}

/** Отпустили всё — срок начинается заново, полный. */
export function releaseChatToast(id: number, reason: ToastHold): void {
  const set = holds.get(id);
  if (!set?.delete(reason) || set.size > 0) return;
  holds.delete(id);
  arm(id);
}

export function dismissChatToast(id: number): void {
  const t = timers.get(id);
  if (t !== undefined) clearTimeout(t);
  timers.delete(id);
  holds.delete(id);
  chatToasts.items = chatToasts.items.filter((x) => x.id !== id);
}

export function showChatToast(
  kind: 'error' | 'info',
  text: string,
  action?: { label: string; run: () => void },
  fullText?: string,
): void {
  const last = chatToasts.items[chatToasts.items.length - 1];
  if (last && last.kind === kind && last.text === text && !action) {
    arm(last.id);
    return;
  }
  const id = nextId++;
  chatToasts.items = [...chatToasts.items, { id, kind, text, action, fullText }];
  arm(id);
}

registerUserScopedReset(() => {
  for (const t of timers.values()) clearTimeout(t);
  timers.clear();
  holds.clear();
  chatToasts.items = [];
});
