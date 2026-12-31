// .svelte.ts — руны. Каркас «Модерации» в Link (фаза 52, план 46; D-25, UI-SPEC §13.2, §13.3, §13.8).
//
// Права и режим решает сервер; здесь только видимость пункта, состояние экрана и очистка чужого.
// canModerate берётся из состояния connected и СОХРАНЯЕТСЯ в offline: иначе обрыв связи гасил бы
// сверку и забывал режим. До первого connected — false, пункт не мигает.
// Гейт ui/scripts/check-mode-sync-effect исполняет этот файл на настоящем рантайме рун (R-1).
import { untrack } from 'svelte';
import { showChatToast } from '@trackly/chat/toast.svelte';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import {
  clearLoaded,
  refresh,
  resetMode,
  resetOnForbidden,
  startModeSync,
} from '@trackly/chatmod/modeStore.svelte';
import { FORBIDDEN_TOAST } from '@trackly/chatmod/texts';
import type { LinkState } from './linkState';
import { showTab } from './requestsNav.svelte';

export type ModTab = 'deleted' | 'rooms' | 'investigation' | 'journal';

/** Поиск и фильтры вкладки по именам; живут до выхода из учётной записи или закрытия Link (L-4). */
type Filters = Record<ModTab, Record<string, string>>;

const emptyFilters = (): Filters => ({ deleted: {}, rooms: {}, investigation: {}, journal: {} });

export const moderation = $state({
  canModerate: false,
  offline: false,
  open: false,
  tab: 'deleted' as ModTab,
  filters: emptyFilters(),
  /** Окно в трее: чужие тексты стёрты, тело вкладки не смонтировано. */
  hidden: false,
  /** Растёт, когда открытую вкладку надо перечитать (возврат из трея, восстановление связи). */
  reload: 0,
});

/** Сервер ответил ролевым 403: пункт не возвращается до нового подключения. */
let denied = false;
let openChat: ((id: number) => void) | null = null;

function loseRights(): void {
  resetOnForbidden();
  moderation.open = false;
  moderation.canModerate = false;
  showChatToast('error', FORBIDDEN_TOAST);
}

/** Экран, поиск и право прежнего пользователя; режим забывает его стор. */
function forgetScreen(): void {
  denied = false;
  moderation.canModerate = false;
  moderation.offline = false;
  moderation.open = false;
  moderation.hidden = false;
  moderation.tab = 'deleted';
  moderation.filters = emptyFilters();
}

registerUserScopedReset(forgetScreen);

function endSession(): void {
  forgetScreen();
  resetMode();
}

/** Из эффекта App на каждое состояние Link. Ничего реактивного вызывающему эффекту не передаёт. */
export function followLinkState(st: LinkState): void {
  untrack(() => {
    switch (st.kind) {
      case 'connected': {
        const restored = moderation.offline;
        moderation.offline = false;
        if (restored) denied = false;
        const can = st.user.can_moderate && !denied;
        if (!can && moderation.canModerate) loseRights();
        else moderation.canModerate = can;
        if (restored && moderation.canModerate) {
          void refresh();
          moderation.reload += 1;
        }
        break;
      }
      case 'offline':
        moderation.offline = true;
        break;
      case 'starting':
        break;
      default:
        endSession();
    }
  });
}

/**
 * Сверка режима для эффекта App: запуск и остановка в untrack (R-1), иначе эффект подписался бы
 * на стор режима и перезапускал сам себя.
 */
export function startModeration(): () => void {
  const stop = untrack(() => startModeSync());
  return () =>
    untrack(() => {
      stop();
      resetMode();
    });
}

/** Ролевой 403 на chatmod_* (администратора понизили). */
export function onModerationForbidden(): void {
  denied = true;
  if (moderation.canModerate) loseRights();
  else resetOnForbidden();
}

/** Экран «Модерация» показан, чат в это время скрыт. */
export function moderationScreenOpen(): boolean {
  return moderation.canModerate && moderation.open;
}

export function openModeration(): void {
  if (moderation.canModerate) moderation.open = true;
}

/** Уход с экрана на прежнюю вкладку: загруженное чужое стирается, режим остаётся. */
export function leaveModeration(): void {
  if (!moderation.open) return;
  moderation.open = false;
  clearLoaded();
}

/** Событие link-window-hidden: безопасно при повторе и при выключенном режиме. */
export function onWindowHidden(): void {
  if (moderation.hidden) return;
  moderation.hidden = true;
  clearLoaded();
}

/** Окно снова видно и в фокусе: сверить режим и перечитать открытую вкладку. */
export function onWindowShown(): void {
  if (!moderation.hidden) return;
  moderation.hidden = false;
  if (!moderation.canModerate) return;
  void refresh();
  moderation.reload += 1;
}

/** ChatView отдаёт сюда ChatShell.openById. */
export function setConversationOpener(fn: (id: number) => void): () => void {
  openChat = fn;
  return () => {
    if (openChat === fn) openChat = null;
  };
}

/** Своя беседа открывается на вкладке «Чат» (L-8). */
export function openOwnConversation(id: number): void {
  showTab('chat');
  openChat?.(id);
}
