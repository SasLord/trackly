// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Беседа, открытая вне списка бесед (Phase 56): чат заявки живёт в карточке заявки, а в разделе «Чат»
// и в его счётчике не появляется. Сюда кладут только беседу, которой нет в chatConversations.list.
//
// conversations.svelte.ts и этот файл импортируют друг друга: на уровне модуля ни один не читает
// состояние другого, поэтому порядок загрузки не важен.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import type { ImConversation } from '../types';
import { chatConversations } from './conversations.svelte';

export const openContext = $state({
  conversation: null as ImConversation | null,
});

registerUserScopedReset(clearOpenContext);

export function setOpenContext(conversation: ImConversation): void {
  openContext.conversation = conversation;
}

export function clearOpenContext(): void {
  openContext.conversation = null;
}

/** Открыта вне списка: сводку такой беседы im_list не отдаёт, а в десктопе этой команды нет. */
export function isOutsideList(id: number): boolean {
  return openContext.conversation?.id === id;
}

/** Беседа по id: сначала открытая вне списка, затем список. */
export function findConversation(id: number): ImConversation | undefined {
  if (openContext.conversation?.id === id) return openContext.conversation;
  return chatConversations.list.find((c) => c.id === id);
}

/** Меняет поля известной беседы там, где она лежит; незнакомую не добавляет. */
export function patchConversation(id: number, patch: Partial<Omit<ImConversation, 'id'>>): void {
  if (openContext.conversation?.id === id) {
    openContext.conversation = { ...openContext.conversation, ...patch };
    return;
  }
  const i = chatConversations.list.findIndex((c) => c.id === id);
  if (i < 0) return;
  const next = chatConversations.list.slice();
  next[i] = { ...next[i], ...patch };
  chatConversations.list = next;
}
