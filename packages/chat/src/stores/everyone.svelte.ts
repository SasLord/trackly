// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Комнаты «для всех» в окне «Новая беседа» (UI-SPEC §2.2, §2.7): число «всех», комнаты, из
// которых пользователь вышел, и возврат в них. Число и список даёт сервер.
import { parseAppError } from '@trackly/transport/errors';
import { pluralizeRu } from '@trackly/kit/utils/pluralize';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import { isUnauthorized } from '../policies/sendPolicy';
import { showChatToast } from '../toast.svelte';
import type { ImConversation } from '../types';
import { upsertConversation } from './conversations.svelte';

export interface EveryoneLeft {
  conversationId: number;
  title: string;
  lastActivityAtUtc: number;
}

export const chatEveryone = $state({
  /** null — число ещё не пришло или запрос не удался. */
  memberCount: null as number | null,
  /** Вышедшие комнаты «для всех», новые сверху. */
  left: [] as EveryoneLeft[],
  /** Комната, возврат в которую сейчас выполняется. */
  returning: null as number | null,
  /**
   * Входит ли сам пользователь во «всех» (D-03, WR-02). false — системная запись десктопа:
   * строки «Все сотрудники» и пункта «Открыть для всех» у неё нет. null — неизвестно (обзор не
   * пришёл или сервер признака не прислал): поведение прежнее, решает сервер.
   */
  eligible: null as boolean | null,
});

/** Вторая строка вышедшей комнаты (UI-SPEC §2.7, §8). */
export function leftRowNote(count: number | null): string {
  return count === null
    ? 'Вы вышли'
    : `Вы вышли · ${count} ${pluralizeRu(count, ['сотрудник', 'сотрудника', 'сотрудников'])}`;
}

/** Номер последнего запроса обзора: поздний ответ не перетирает новый. */
let token = 0;
/** Смена пользователя: ответы прежнего отбрасываются. */
let epoch = 0;

function clearAll(): void {
  token += 1;
  epoch += 1;
  chatEveryone.memberCount = null;
  chatEveryone.left = [];
  chatEveryone.returning = null;
  chatEveryone.eligible = null;
}

registerUserScopedReset(clearAll);

function isLeft(r: unknown): r is EveryoneLeft {
  return (
    !!r &&
    typeof r === 'object' &&
    typeof (r as EveryoneLeft).conversationId === 'number' &&
    typeof (r as EveryoneLeft).title === 'string' &&
    typeof (r as EveryoneLeft).lastActivityAtUtc === 'number'
  );
}

function isOverview(v: unknown): v is { memberCount: number; left: EveryoneLeft[] } {
  const o = v as { memberCount?: unknown; left?: unknown } | null;
  return !!o && typeof o.memberCount === 'number' && Array.isArray(o.left) && o.left.every(isLeft);
}

function drop(conversationId: number): void {
  chatEveryone.left = chatEveryone.left.filter((r) => r.conversationId !== conversationId);
}

/** Неудача молчит: строка «Все сотрудники» работает и без числа. */
export async function loadEveryoneOverview(query?: string): Promise<void> {
  const mine = ++token;
  try {
    const res = await getChatHost().call('im_everyone_overview', query ? { query } : {});
    if (mine !== token) return;
    if (!isOverview(res)) return;
    chatEveryone.memberCount = res.memberCount;
    chatEveryone.left = [...res.left].sort((a, b) => b.lastActivityAtUtc - a.lastActivityAtUtc);
    const eligible = (res as { eligible?: unknown }).eligible;
    chatEveryone.eligible = typeof eligible === 'boolean' ? eligible : null;
  } catch (e) {
    if (mine === token && isUnauthorized(e)) getChatHost().onUnauthorized?.();
  }
}

/** Возврат в комнату; сводка беседы при успехе, null — отказ или повторный вызов. */
export async function returnToRoom(conversationId: number): Promise<ImConversation | null> {
  if (chatEveryone.returning !== null) return null;
  chatEveryone.returning = conversationId;
  const mine = epoch;
  try {
    const dto = (await getChatHost().call('im_room_return', { conversationId })) as ImConversation;
    if (mine !== epoch) return null;
    if (!dto || typeof dto.id !== 'number') throw new Error('bad im response');
    upsertConversation(dto);
    drop(conversationId);
    return dto;
  } catch (e) {
    if (mine !== epoch) return null;
    if (isUnauthorized(e)) getChatHost().onUnauthorized?.();
    const code = parseAppError(e).code;
    if (code === 'NOT_FOUND' || code === 'HTTP_404') {
      drop(conversationId);
      showChatToast('error', 'Беседа не найдена');
    } else {
      showChatToast('error', 'Не удалось вернуться в комнату');
    }
    return null;
  } finally {
    if (mine === epoch) chatEveryone.returning = null;
  }
}
