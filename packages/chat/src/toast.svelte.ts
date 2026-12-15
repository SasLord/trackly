// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Тосты острова чата: очередь коротких сообщений (ошибка / сведение), автоскрытие ~5 с,
// два одинаковых подряд не множатся. Рисует ChatToastHost (монтируется в ChatShell).
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';

export const CHAT_TOAST_MS = 5000;

export interface ChatToast {
  id: number;
  kind: 'error' | 'info';
  text: string;
  /** Кнопка-ссылка в тосте (например «Открыть беседу»). */
  action?: { label: string; run: () => void };
}

export const chatToasts = $state({ items: [] as ChatToast[] });

let nextId = 1;
const timers = new Map<number, ReturnType<typeof setTimeout>>();

function arm(id: number): void {
  const old = timers.get(id);
  if (old !== undefined) clearTimeout(old);
  timers.set(
    id,
    setTimeout(() => dismissChatToast(id), CHAT_TOAST_MS),
  );
}

export function dismissChatToast(id: number): void {
  const t = timers.get(id);
  if (t !== undefined) clearTimeout(t);
  timers.delete(id);
  chatToasts.items = chatToasts.items.filter((x) => x.id !== id);
}

export function showChatToast(
  kind: 'error' | 'info',
  text: string,
  action?: { label: string; run: () => void },
): void {
  const last = chatToasts.items[chatToasts.items.length - 1];
  if (last && last.kind === kind && last.text === text && !action) {
    arm(last.id);
    return;
  }
  const id = nextId++;
  chatToasts.items = [...chatToasts.items, { id, kind, text, action }];
  arm(id);
}

registerUserScopedReset(() => {
  for (const t of timers.values()) clearTimeout(t);
  timers.clear();
  chatToasts.items = [];
});
