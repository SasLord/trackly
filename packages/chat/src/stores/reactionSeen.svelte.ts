// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Непрочитанные реакции открытой беседы (ALR-08, D-08). Реакция гаснет, когда сообщение с ней
// прошло то же решение «просмотрено», что и прочтение: readTracker сообщает подтверждённые seq
// через setConfirmedListener(noteConfirmed), второго наблюдателя нет. Просмотренные id уходят
// пакетом im_reactions_seen (500 мс), после ответа сводка беседы перечитывается (кроме открытой
// вне списка: в im_list её нет).
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import { scheduleRefresh } from './conversations.svelte';
import { isOutsideList } from './openContext.svelte';
import { reofferSeen } from './readTracker.svelte';
import { subscribeFrames, subscribeResync } from './realtime.svelte';

export interface ChatReactionItem {
  messageId: number;
  seq: number;
  emoji: string;
  reactor: string;
}

export const chatReactions = $state({
  conversationId: null as number | null,
  items: [] as ChatReactionItem[],
});

export const REACTION_SEEN_DEBOUNCE_MS = 500;
/** Потолок размера пакета (сервер принимает не больше 200). */
const MAX_BATCH = 200;

/** Поколение беседы/пользователя: ответ прежнего не применяется. */
let session = 0;
/** Беседа открыта вне списка; запоминается при открытии: к ответу контекст могут уже очистить. */
let outsideList = false;
let timer: ReturnType<typeof setTimeout> | null = null;
const queued = new Set<number>();
/** Уже отправленные id: повторно не шлём. */
const sent = new Set<number>();
let offFrames: (() => void) | null = null;
let offResync: (() => void) | null = null;

/**
 * flushQueued — уход из беседы: просмотренное за последние 500 мс уходит сразу, как у прочтения
 * (readTracker reset(true)); смена пользователя (flushQueued=false) очередь отбрасывает (U-WR-03).
 */
function reset(flushQueued = false): void {
  const leaving = chatReactions.conversationId;
  const refresh = !outsideList;
  if (flushQueued && leaving !== null && queued.size > 0) {
    const ids = [...queued].slice(0, MAX_BATCH);
    getChatHost()
      .call('im_reactions_seen', { conversationId: leaving, messageIds: ids })
      .then(
        () => {
          if (refresh) scheduleRefresh();
        },
        () => {
          // Тихо: реакция останется непрочитанной до следующего просмотра.
        },
      );
  }
  session += 1;
  if (timer !== null) clearTimeout(timer);
  timer = null;
  queued.clear();
  sent.clear();
  offFrames?.();
  offFrames = null;
  offResync?.();
  offResync = null;
  chatReactions.conversationId = null;
  chatReactions.items = [];
}

registerUserScopedReset(() => reset(false));

/** Закрытие беседы: состояние сбрасывается. */
export function resetReactions(): void {
  reset(true);
}

async function fetchItems(conversationId: number): Promise<void> {
  const mine = session;
  try {
    const res = await getChatHost().call('im_reactions_unread', { conversationId });
    if (mine !== session) return;
    const raw = (res as { items?: unknown } | null)?.items;
    if (!Array.isArray(raw)) return;
    const next: ChatReactionItem[] = [];
    for (const r of raw as Array<Record<string, unknown>>) {
      if (typeof r.messageId !== 'number' || typeof r.seq !== 'number') continue;
      if (typeof r.conversationId === 'number' && r.conversationId !== conversationId) continue;
      next.push({
        messageId: r.messageId,
        seq: r.seq,
        emoji: typeof r.emoji === 'string' ? r.emoji : '',
        reactor: typeof r.reactorFullName === 'string' ? r.reactorFullName : '',
      });
    }
    chatReactions.items = next;
    // Реакция на сообщение, уже просмотренное и не уходившее с экрана, и подтверждение, пришедшее
    // раньше этого ответа, иначе не дошли бы до noteConfirmed (D-08, U-WR-03).
    reofferSeen(
      conversationId,
      next.map((r) => r.seq),
    );
  } catch {
    // Сеть: повтор по следующему сигналу или ресинку.
  }
}

/** Загружает непрочитанные реакции беседы и подписывается на сигналы reaction и ресинк. */
export async function loadForConversation(conversationId: number): Promise<void> {
  reset(true);
  chatReactions.conversationId = conversationId;
  outsideList = isOutsideList(conversationId);
  offFrames = subscribeFrames((f) => {
    if (f.type !== 'im_state_changed' || f.scope !== 'reaction') return;
    if (f.conversationId !== null && f.conversationId !== conversationId) return;
    void fetchItems(conversationId);
  });
  offResync = subscribeResync(() => void fetchItems(conversationId));
  await fetchItems(conversationId);
}

async function flush(): Promise<void> {
  timer = null;
  const id = chatReactions.conversationId;
  if (id === null || queued.size === 0) return;
  const ids = [...queued].slice(0, MAX_BATCH);
  for (const m of ids) queued.delete(m);
  const mine = session;
  try {
    await getChatHost().call('im_reactions_seen', { conversationId: id, messageIds: ids });
  } catch {
    if (mine !== session) return;
    // Вернуть в очередь: повтор при следующем подтверждении.
    for (const m of ids) sent.delete(m);
    return;
  }
  if (mine !== session) return;
  const gone = new Set(ids);
  chatReactions.items = chatReactions.items.filter((r) => !gone.has(r.messageId));
  if (!outsideList) scheduleRefresh();
  if (queued.size > 0 && timer === null)
    timer = setTimeout(() => void flush(), REACTION_SEEN_DEBOUNCE_MS);
}

/** Сообщения с этими seq подтверждённо просмотрены: реакции на них гасятся пакетом. */
export function noteConfirmed(seqs: readonly number[]): void {
  if (chatReactions.conversationId === null || chatReactions.items.length === 0) return;
  let added = false;
  for (const seq of seqs) {
    for (const r of chatReactions.items) {
      if (r.seq !== seq || sent.has(r.messageId)) continue;
      sent.add(r.messageId);
      queued.add(r.messageId);
      added = true;
    }
  }
  if (added && timer === null) timer = setTimeout(() => void flush(), REACTION_SEEN_DEBOUNCE_MS);
}

/**
 * seq самого раннего сообщения с непрочитанной реакцией вне видимой области. С fromSeq — следующее
 * по возрастанию после него (по кругу). null — таких нет.
 */
export function nextTarget(
  visibleSeqs: ReadonlySet<number> | readonly number[],
  fromSeq?: number,
): number | null {
  const vis = visibleSeqs instanceof Set ? visibleSeqs : new Set(visibleSeqs);
  const seqs = [...new Set(chatReactions.items.map((r) => r.seq))]
    .filter((s) => !vis.has(s))
    .sort((a, b) => a - b);
  if (seqs.length === 0) return null;
  if (fromSeq === undefined) return seqs[0];
  return seqs.find((s) => s > fromSeq) ?? seqs[0];
}

/** Самая ранняя непрочитанная реакция беседы (переход из списка). */
export function earliestReactionSeq(): number | null {
  let min: number | null = null;
  for (const r of chatReactions.items) if (min === null || r.seq < min) min = r.seq;
  return min;
}
