// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Участники открытой беседы (im_members_list). Токен гонок: ответ прежнего запроса или
// прежнего пользователя отбрасывается. Стор общий для меню (преемник Автора) и панели
// «Участники» (План 32).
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

/** Перечитывает участников беседы; возвращает список (пустой при ошибке). */
export async function loadMembers(conversationId: number): Promise<MenuMember[]> {
  const mine = ++token;
  if (chatMembers.conversationId !== conversationId) {
    chatMembers.list = [];
    chatMembers.loaded = false;
  }
  chatMembers.conversationId = conversationId;
  try {
    const res = await getChatHost().call('im_members_list', { conversationId });
    if (mine !== token) return [];
    if (!Array.isArray(res) || !res.every(isMember)) {
      chatMembers.error = true;
      return [];
    }
    chatMembers.list = res;
    chatMembers.loaded = true;
    chatMembers.error = false;
    return res;
  } catch {
    if (mine !== token) return [];
    chatMembers.error = true;
    return [];
  }
}

export function clearMembers(): void {
  token += 1;
  chatMembers.conversationId = null;
  chatMembers.list = [];
  chatMembers.loaded = false;
  chatMembers.error = false;
}
