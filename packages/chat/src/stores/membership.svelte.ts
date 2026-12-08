// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Участники открытой беседы (im_members_list). Токен гонок: ответ прежнего запроса или
// прежнего пользователя отбрасывается. В стор пишет только панель «Участники» (План 32); меню
// (преемник Автора) берёт список через fetchMembers, чтобы не подменить состав открытой панели.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import type { MenuMember } from '../policies/conversationMenu';

export const chatMembers = $state({
  conversationId: null as number | null,
  list: [] as MenuMember[],
  loaded: false,
  error: false,
});

let token = 0;

registerUserScopedReset(() => {
  token += 1;
  chatMembers.conversationId = null;
  chatMembers.list = [];
  chatMembers.loaded = false;
  chatMembers.error = false;
});

function isMember(m: unknown): m is MenuMember {
  return (
    !!m &&
    typeof m === 'object' &&
    typeof (m as MenuMember).userId === 'number' &&
    typeof (m as MenuMember).fullName === 'string' &&
    typeof (m as MenuMember).joinedAtUtc === 'number'
  );
}

/** Участники беседы без записи в стор (подтверждение выхода); null — не удалось. */
export async function fetchMembers(conversationId: number): Promise<MenuMember[] | null> {
  try {
    const res = await getChatHost().call('im_members_list', { conversationId });
    return Array.isArray(res) && res.every(isMember) ? res : null;
  } catch {
    return null;
  }
}

/** Перечитывает участников беседы в стор панели. */
export async function loadMembers(conversationId: number): Promise<void> {
  const mine = ++token;
  if (chatMembers.conversationId !== conversationId) {
    chatMembers.list = [];
    chatMembers.loaded = false;
  }
  chatMembers.conversationId = conversationId;
  const res = await fetchMembers(conversationId);
  if (mine !== token) return;
  if (res !== null) {
    chatMembers.list = res;
    chatMembers.loaded = true;
  }
  chatMembers.error = res === null;
}

/** Очищает стор, если в нём участники этой беседы (панель закрыта). */
export function clearMembers(conversationId: number): void {
  if (chatMembers.conversationId !== conversationId) return;
  token += 1;
  chatMembers.conversationId = null;
  chatMembers.list = [];
  chatMembers.loaded = false;
  chatMembers.error = false;
}
