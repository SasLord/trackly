// .svelte.ts — руны. Изолированный стор чужой ленты (фаза 52, план 16; ADM-04, D-01, D-04, D-12).
//
// Чужая лента не пользуется общими сторами чата: не двигает прочтение, не трогает черновики,
// счётчики и беседу, открытую в «Чате». Все чужие тексты живут только здесь и теряются при
// выключении режима (registerClear), при отказе 409 INVESTIGATION_OFF и при закрытии ленты.
// Страницы грузятся через chatmod_history: журнал записей не получает (D-05), срок режима
// продлевает сервер.
import type { ImConversation, ImMessage, ImMessageInfo } from '@trackly/chat/types';
import { isInvestigationOff } from '@trackly/transport/errors';
import {
  FOREIGN_PAGE,
  isAlreadyDeleted,
  markDeleted,
  mergeLatest,
  mergeOlder,
  sortRevisions,
  toConversation,
  toForeignMembers,
  toImMessage,
  toMessageInfo,
} from './foreignFeedView';
import { modApi, type ModConversationOpenResponse, type ModRevisionDto } from './modApi';
import { registerClear } from './modeStore.svelte';

/** Чужая лента сейчас открыта: вкладки страницы «Link» прячутся (UI-SPEC §5.4). */
export const foreignFeedUi = $state({ open: false });

export type DeleteResult = 'ok' | 'already' | 'off' | 'error';

export function createForeignFeed() {
  const state = $state({
    conversationId: null as number | null,
    conversation: null as ImConversation | null,
    members: [] as { userId: number; fullName: string; role?: string }[],
    items: [] as ImMessage[],
    hasOlder: false,
    loadingOlder: false,
    olderError: false,
    refreshing: false,
    loadError: false,
    /** Окно «Информация о сообщении»: данные из chatmod_message_info, общего стора чата нет. */
    info: {
      open: false,
      message: null as ImMessage | null,
      data: null as ImMessageInfo | null,
      loading: false,
      error: false,
    },
    /** Окно «История правок»: версии (чужие тексты) живут только здесь и стираются в clear(). */
    revisions: {
      open: false,
      message: null as ImMessage | null,
      list: [] as ModRevisionDto[],
      loading: false,
      error: false,
    },
  });
  // Поколение: ответ, пришедший после clear() или нового open(), отбрасывается.
  let gen = 0;

  /** Забыть всё чужое. Зовётся при выключении режима, 409 и закрытии ленты. */
  function clear(): void {
    gen += 1;
    state.conversationId = null;
    state.conversation = null;
    state.members = [];
    state.items = [];
    state.hasOlder = false;
    state.loadingOlder = false;
    state.olderError = false;
    state.refreshing = false;
    state.loadError = false;
    state.info.open = false;
    state.info.message = null;
    state.info.data = null;
    state.info.loading = false;
    state.info.error = false;
    state.revisions.open = false;
    state.revisions.message = null;
    state.revisions.list = [];
    state.revisions.loading = false;
    state.revisions.error = false;
  }
  const offClear = registerClear(clear);

  function open(res: ModConversationOpenResponse): void {
    gen += 1;
    state.conversationId = res.conversation.id;
    state.conversation = toConversation(res);
    state.members = toForeignMembers(res.participants, res.conversation.kind);
    state.items = res.messages.map(toImMessage);
    state.hasOlder = res.hasMore;
    state.loadingOlder = false;
    state.olderError = false;
    state.refreshing = false;
    state.loadError = false;
  }

  /** Более ранняя страница. true — страница получена (или догружать нечего). */
  async function loadOlder(): Promise<boolean> {
    const id = state.conversationId;
    if (id === null || state.loadingOlder || !state.hasOlder || state.items.length === 0)
      return false;
    const my = gen;
    state.loadingOlder = true;
    state.olderError = false;
    try {
      const res = await modApi.history({
        conversationId: id,
        beforeSeq: state.items[0].seq,
        limit: FOREIGN_PAGE,
      });
      if (my !== gen) return false;
      state.items = mergeOlder(state.items, res.messages.map(toImMessage));
      state.hasOlder = res.hasMore;
      return true;
    } catch (e) {
      if (my !== gen) return false;
      if (isInvestigationOff(e)) clear();
      else state.olderError = true;
      return false;
    } finally {
      if (my === gen) state.loadingOlder = false;
    }
  }

  /** «Обновить»: последняя страница; записи в журнале нет. true — получено. */
  async function refresh(): Promise<boolean> {
    const id = state.conversationId;
    if (id === null || state.refreshing) return false;
    const my = gen;
    state.refreshing = true;
    try {
      const res = await modApi.history({ conversationId: id, limit: FOREIGN_PAGE });
      if (my !== gen) return false;
      const page = res.messages.map(toImMessage);
      const before = state.items.length;
      state.items = mergeLatest(state.items, page);
      // Пока в окне есть сообщения старше страницы, «ещё выше» решает прежний ответ сервера.
      if (before === 0 || state.items.length === page.length) state.hasOlder = res.hasMore;
      state.loadError = false;
      return true;
    } catch (e) {
      if (my !== gen) return false;
      if (isInvestigationOff(e)) clear();
      else state.loadError = true;
      return false;
    } finally {
      if (my === gen) state.refreshing = false;
    }
  }

  /** Удаление чужого сообщения. Подтверждение показывает лента; здесь только вызов и итог. */
  async function deleteMessage(m: ImMessage): Promise<DeleteResult> {
    const id = state.conversationId;
    if (id === null) return 'error';
    const my = gen;
    try {
      await modApi.messageDelete({ conversationId: id, messageId: m.id });
      if (my !== gen) return 'off';
      state.items = markDeleted(state.items, m.id, Math.floor(Date.now() / 1000));
      return 'ok';
    } catch (e) {
      if (my !== gen) return 'off';
      if (isInvestigationOff(e)) {
        clear();
        return 'off';
      }
      return isAlreadyDeleted(e) ? 'already' : 'error';
    }
  }

  async function loadInfo(m: ImMessage): Promise<void> {
    const id = state.conversationId;
    if (id === null) return;
    const my = gen;
    state.info.loading = true;
    state.info.error = false;
    try {
      const res = await modApi.messageInfo({ conversationId: id, messageId: m.id });
      if (my !== gen) return;
      state.info.data = toMessageInfo(res);
    } catch (e) {
      if (my !== gen) return;
      if (isInvestigationOff(e)) clear();
      else state.info.error = true;
    } finally {
      if (my === gen) state.info.loading = false;
    }
  }

  function openInfo(m: ImMessage): void {
    state.info.open = true;
    state.info.message = m;
    state.info.data = null;
    void loadInfo(m);
  }

  function closeInfo(): void {
    state.info.open = false;
    state.info.message = null;
    state.info.data = null;
    state.info.error = false;
  }

  function retryInfo(): void {
    if (state.info.message) void loadInfo(state.info.message);
  }

  async function loadRevisions(m: ImMessage): Promise<void> {
    const id = state.conversationId;
    if (id === null) return;
    const my = gen;
    state.revisions.loading = true;
    state.revisions.error = false;
    try {
      const res = await modApi.revisions({ conversationId: id, messageId: m.id });
      if (my !== gen) return;
      state.revisions.list = sortRevisions(res.revisions);
    } catch (e) {
      if (my !== gen) return;
      if (isInvestigationOff(e)) clear();
      else state.revisions.error = true;
    } finally {
      if (my === gen) state.revisions.loading = false;
    }
  }

  function openRevisions(m: ImMessage): void {
    state.revisions.open = true;
    state.revisions.message = m;
    state.revisions.list = [];
    void loadRevisions(m);
  }

  function closeRevisions(): void {
    state.revisions.open = false;
    state.revisions.message = null;
    state.revisions.list = [];
    state.revisions.error = false;
  }

  function retryRevisions(): void {
    if (state.revisions.message) void loadRevisions(state.revisions.message);
  }

  /** Лента закрыта: тексты забываются, подписка на выключение режима снимается. */
  function destroy(): void {
    clear();
    offClear();
  }

  return {
    state,
    open,
    loadOlder,
    refresh,
    deleteMessage,
    openInfo,
    closeInfo,
    retryInfo,
    openRevisions,
    closeRevisions,
    retryRevisions,
    clear,
    destroy,
  };
}

export type ForeignFeed = ReturnType<typeof createForeignFeed>;
