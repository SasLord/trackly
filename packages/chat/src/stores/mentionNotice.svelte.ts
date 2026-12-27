// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Пометки «упоминание не получат» открытой беседы (G2): под своим сообщением отправитель видит
// упомянутых, которых нет в беседе. Список отдаёт сервер только автору (im_mention_notices),
// «Скрыть» сохраняется там же (im_mention_notice_hide) и действует на всех устройствах.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import { subscribeFrames, subscribeResync } from './realtime.svelte';

export const mentionNotices = $state({
  conversationId: null as number | null,
  /** id сообщения -> ФИО отсутствующих упомянутых. */
  byMessage: {} as Record<number, string[]>,
});

/** Сигналы объединяются: серия кадров даёт одно перечитывание. */
export const MENTION_NOTICE_DEBOUNCE_MS = 300;

/** Поколение беседы/пользователя: отписка прежнего наблюдения нового не снимает. */
let session = 0;
/** Токен гонок: применяется ответ только последнего запроса. */
let token = 0;
let timer: ReturnType<typeof setTimeout> | null = null;
/** Скрытые, но ещё не подтверждённые сервером: из ответа списка их не возвращаем. */
const hiding = new Set<number>();
let offFrames: (() => void) | null = null;
let offResync: (() => void) | null = null;

function reset(): void {
  session += 1;
  token += 1;
  if (timer !== null) clearTimeout(timer);
  timer = null;
  hiding.clear();
  offFrames?.();
  offFrames = null;
  offResync?.();
  offResync = null;
  mentionNotices.conversationId = null;
  mentionNotices.byMessage = {};
}

registerUserScopedReset(reset);

async function fetchNotices(conversationId: number): Promise<void> {
  const mine = ++token;
  try {
    const res = await getChatHost().call('im_mention_notices', { conversationId });
    if (mine !== token) return;
    const raw = (res as { notices?: unknown } | null)?.notices;
    if (!Array.isArray(raw)) return;
    const next: Record<number, string[]> = {};
    for (const n of raw as Array<Record<string, unknown> | null>) {
      if (typeof n?.messageId !== 'number' || !Array.isArray(n.fullNames)) continue;
      const names = n.fullNames.filter((x): x is string => typeof x === 'string');
      if (names.length > 0 && !hiding.has(n.messageId)) next[n.messageId] = names;
    }
    // Тот же список не переприсваивается: лента на него подтягивается к низу.
    if (JSON.stringify(next) !== JSON.stringify(mentionNotices.byMessage))
      mentionNotices.byMessage = next;
  } catch {
    // Молча: повтор по следующему сигналу или ресинку.
  }
}

function schedule(conversationId: number): void {
  if (timer !== null) return;
  timer = setTimeout(() => {
    timer = null;
    void fetchNotices(conversationId);
  }, MENTION_NOTICE_DEBOUNCE_MS);
}

/** Загружает пометки беседы и следит за ними; возвращает отписку (она же очищает пометки). */
export function watchMentionNotices(conversationId: number): () => void {
  reset();
  const mine = session;
  mentionNotices.conversationId = conversationId;
  offFrames = subscribeFrames((f) => {
    const relevant =
      f.type === 'im_changed' || (f.type === 'im_state_changed' && f.scope === 'mention_notice');
    if (!relevant) return;
    if (f.conversationId !== conversationId) return;
    schedule(conversationId);
  });
  offResync = subscribeResync(() => schedule(conversationId));
  void fetchNotices(conversationId);
  return () => {
    if (mine === session) reset();
  };
}

/** «Скрыть»: пометка убирается сразу; после ответа сервера список перечитывается. */
export async function hideMentionNotice(messageId: number): Promise<void> {
  const conversationId = mentionNotices.conversationId;
  if (conversationId === null || !(messageId in mentionNotices.byMessage)) return;
  const mine = session;
  hiding.add(messageId);
  const rest = { ...mentionNotices.byMessage };
  delete rest[messageId];
  mentionNotices.byMessage = rest;
  try {
    await getChatHost().call('im_mention_notice_hide', { conversationId, messageId });
  } catch {
    // Не сохранилось: перечитывание вернёт пометку.
  }
  if (mine !== session) return;
  hiding.delete(messageId);
  // Новый запрос заодно отбрасывает ответы, начатые до того, как сервер записал скрытие.
  await fetchNotices(conversationId);
}
