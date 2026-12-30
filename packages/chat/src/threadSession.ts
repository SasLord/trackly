// Открытие и закрытие беседы одной последовательностью (Фаза 56): раздел «Чат» и ветка вне списка
// бесед (Thread.svelte). Сторы пакета держат одну открытую беседу, поэтому каждый шаг после ожидания
// проверяет токен `sel`: ответ прежней беседы в новую не попадает (T-56-25-01).
import type { FeedPlace } from './policies/scroll';
import {
  chatMessages,
  closeConversation,
  jumpToMessage,
  openConversation,
} from './stores/messages.svelte';
import {
  applyServerDraft,
  closeDraft,
  loadDrafts,
  openDraft,
  startChatDrafts,
} from './stores/drafts.svelte';
import { startChatConversations } from './stores/conversations.svelte';
import { RECONCILE_WAIT_MS, awaitReconcile, reconcileAll } from './stores/pending.svelte';
import { startChatPresence } from './stores/presence.svelte';
import { startTracking, stopTracking, type TrackingOpts } from './stores/readTracker.svelte';
import {
  earliestReactionSeq,
  loadForConversation,
  resetReactions,
} from './stores/reactionSeen.svelte';
import { startChatRealtime, stopChatRealtime, subscribeResync } from './stores/realtime.svelte';
import type { ThreadOwner } from './stores/threadOwner.svelte';
import { startChatTyping } from './stores/typing.svelte';
import type { ImConversation, ImDraft } from './types';

export interface ThreadPhase {
  /** Выбранная беседа; null - ничего не открыто. */
  id: number | null;
  /** Лента готова к показу: беседа открыта и отслеживается (или открыть не удалось). */
  feedReady: boolean;
  /** Черновик открыт: поле ввода можно показывать. */
  draftReady: boolean;
  /** Первая загрузка не удалась: ждёт retry() или retryFailed(). */
  failed: boolean;
}

export const THREAD_CLOSED: ThreadPhase = {
  id: null,
  feedReady: false,
  draftReady: false,
  failed: false,
};

export interface ThreadOpenOpts extends Omit<TrackingOpts, 'owner'> {
  /** Сводка с курсором прочтения; без неё берётся известная беседа. */
  summary?: ImConversation;
  /** Черновик, пришедший вместе с беседой (null - его нет); не передан - из im_draft_list. */
  draft?: ImDraft | null;
  /** Вернуться на прежнее место: окно вокруг него, а не вокруг непрочитанного. */
  place?: FeedPlace | null;
  /** Перейти к самой ранней непрочитанной реакции. */
  toReaction?: boolean;
}

export interface ThreadSession {
  select(id: number, opts?: ThreadOpenOpts): Promise<void>;
  close(): void;
  /** Открыть ту же беседу заново. */
  retry(): void;
  /** То же, но только после неудачного открытия (ресинк). */
  retryFailed(): void;
  /** Свежий серверный черновик открытой беседы. */
  setDraft(draft: ImDraft | null): void;
}

export function createThreadSession(cfg: {
  onphase: (phase: ThreadPhase) => void;
  isAlive: () => boolean;
  /** Чью ленту ведёт сессия; по умолчанию раздел «Чат». */
  owner?: ThreadOwner;
}): ThreadSession {
  let sel = 0;
  let phase = THREAD_CLOSED;
  let opts: ThreadOpenOpts = {};

  function emit(patch: Partial<ThreadPhase>): void {
    phase = { ...phase, ...patch };
    cfg.onphase(phase);
  }

  async function select(id: number, next: ThreadOpenOpts = {}): Promise<void> {
    const mine = ++sel;
    const gone = (): boolean => mine !== sel || !cfg.isAlive();
    opts = { ...next };
    emit({ id, feedReady: false, draftReady: false, failed: false });
    stopTracking();
    // До сверки: возвращаемый ею текст склеивается с этим черновиком.
    if (opts.draft !== undefined) applyServerDraft(id, opts.draft);
    const { place } = next;
    const ok = await openConversation(id, {
      summary: next.summary,
      aroundSeq: place ? (place.atBottom ? null : place.seq) : undefined,
    });
    if (gone()) return;
    if (ok) {
      startTracking(id, chatMessages.readSeqAtOpen, {
        owner: cfg.owner,
        onreadevents: next.onreadevents,
      });
    }
    const reactionsLoad = ok ? loadForConversation(id) : null;
    emit({ feedReady: true, failed: !ok });
    if (!ok) return;
    if (next.toReaction && reactionsLoad) {
      // Открытие щелчком по строке с непрочитанной реакцией: к самой ранней из них (D-08).
      await reactionsLoad;
      if (gone()) return;
      const seq = earliestReactionSeq();
      if (seq !== null) void jumpToMessage(id, seq);
    }
    // Сверка прошлого сеанса может вернуть текст в черновик: открытие ждёт её, но не дольше таймаута.
    await awaitReconcile(RECONCILE_WAIT_MS, id);
    if (gone()) return;
    // opts, а не next: за время ожидания setDraft мог принести свежий черновик.
    await openDraft(id, { server: opts.draft });
    if (gone()) return;
    emit({ draftReady: true });
  }

  function retry(): void {
    if (phase.id !== null) void select(phase.id, { ...opts, toReaction: false });
  }

  return {
    select,
    retry,
    retryFailed: () => {
      if (phase.failed) retry();
    },
    close: () => {
      sel += 1;
      opts = {};
      emit(THREAD_CLOSED);
      stopTracking();
      resetReactions();
      closeDraft();
      closeConversation();
    },
    setDraft: (draft) => {
      if (phase.id === null) return;
      opts.draft = draft;
      applyServerDraft(phase.id, draft);
    },
  };
}

/**
 * Фоновые части открытой ветки: подписки, присутствие, набор, черновики, сверка неотправленного.
 * Списки бесед и черновиков (im_list, im_draft_list) нужны только разделу «Чат». Возвращает остановку: снимает всё в обратном
 * порядке.
 */
export function startThreadRuntime(cfg: {
  withConversations: boolean;
  onresync?: () => void;
  /** Окно показали, скрыли, оно получило или потеряло фокус. */
  onforeground?: () => void;
}): () => void {
  let stopped = false;
  const stops: Array<() => void> = [];
  // Порядок: realtime и список не ждут сверку; затем черновики; затем сверка неотправленного.
  startChatRealtime();
  stops.push(stopChatRealtime);
  if (cfg.withConversations) stops.push(startChatConversations());
  stops.push(startChatPresence());
  stops.push(startChatTyping());
  stops.push(startChatDrafts({ list: cfg.withConversations }));
  stops.push(subscribeResync(() => cfg.onresync?.()));
  void (async () => {
    if (cfg.withConversations) await loadDrafts();
    if (!stopped) void reconcileAll();
  })();
  const onFg = (): void => cfg.onforeground?.();
  document.addEventListener('visibilitychange', onFg);
  window.addEventListener('focus', onFg);
  window.addEventListener('blur', onFg);
  stops.push(() => {
    document.removeEventListener('visibilitychange', onFg);
    window.removeEventListener('focus', onFg);
    window.removeEventListener('blur', onFg);
  });
  return () => {
    if (stopped) return;
    stopped = true;
    for (const stop of stops.reverse()) stop();
  };
}
