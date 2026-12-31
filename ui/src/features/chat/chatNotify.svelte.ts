// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Браузерный мост уведомителя чата Trackly (Phase 51, D-14/D-15/D-16, D-26/D-27; ALR-01, ALR-02,
// ALR-09, ALR-10). Решения принимает уведомитель пакета chat (те же правила D-05/D-06, снятие
// D-12/D-13); здесь только показ: внутренний тост острова, число бесед в заголовке вкладки,
// уведомление браузера (Notification API) и звук. Вид «своё окно Link» к браузеру не применяется.
//
// Фокус — document.hasFocus() через appHasFocus(), НЕ document.hidden: при переключении между
// приложениями hidden остаётся false. Тост — только при открытом экране чата (chatScreenFocused). По HTTP и без разрешения Notification API не вызывается
// вовсе: остаются счётчик и тосты. Тексты сообщений не логируются, ошибки тихие.
import { apiCall } from '@trackly/transport/client';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '@trackly/chat/host';
import { DEFAULT_PREFS, normalizePrefs, type LinkPrefs } from '@trackly/link-design/prefs';
import { playNotifySound } from '@trackly/chat/soundPlayer';
import { chatConversations, onPrefsSignal } from '@trackly/chat/stores/conversations.svelte';
import {
  dismissNotify,
  getNotifyStack,
  removeNotifyForConversation,
  startNotifier,
  type NotifierView,
} from '@trackly/chat/stores/notifier.svelte';
import { systemText, type NotifyItem } from '@trackly/chat/policies/notifyCards';
import { notifyPrefsFrom } from '@trackly/chat/policies/notifyPrefs';
import { browserEnv, browserNotifyAllowed, tabTitle } from '@trackly/chat/policies/notifyBrowser';
import {
  appHasFocus,
  armPermissionPrompt,
  isDesktopApp,
  showSystemNotification,
} from '$lib/platform/systemNotify';

/** Внутренние тосты острова чата (читает ChatScreen через NotifyToastHost). */
export const browserToast = $state({
  visible: [] as NotifyItem[],
  moreCount: 0,
  moreLabel: '',
  mode: 'timed' as 'timed' | 'sticky',
});

let refs = 0;
let stopAll: (() => void) | null = null;

// Открытие беседы по щелчку на уведомлении браузера: экран чата может быть ещё не смонтирован.
let pendingOpen: number | null = null;
let openHandler: ((convId: number) => void) | null = null;
/** Растёт со сменой пользователя: щелчок по уведомлению прежнего его беседу не открывает. */
let userEpoch = 0;

registerUserScopedReset(() => {
  userEpoch += 1;
  pendingOpen = null;
});

/** Просит открыть беседу: сразу, если экран чата смонтирован, иначе при его монтировании. */
export function requestOpenConversation(convId: number): void {
  if (openHandler) openHandler(convId);
  else pendingOpen = convId;
}

/**
 * Экран чата регистрирует открытие беседы и забирает отложенную просьбу; возвращает отписку.
 * Зарегистрированный обработчик = экран чата смонтирован: только тогда есть NotifyToastHost и
 * таймеры карточек. При уходе с экрана стопка снимается — иначе карточки без таймеров копились бы
 * и всплывали разом при возврате (U-WR-07); непрочитанное остаётся в счётчиках.
 */
export function registerOpenHandler(fn: (convId: number) => void): () => void {
  openHandler = fn;
  if (pendingOpen !== null) {
    const id = pendingOpen;
    pendingOpen = null;
    fn(id);
  }
  return () => {
    if (openHandler !== fn) return;
    openHandler = null;
    for (const it of getNotifyStack()) dismissNotify(it.key);
  };
}

/**
 * Тост виден, только когда вкладка в фокусе И открыт экран чата (на нём NotifyToastHost). Вкладка
 * в фокусе на другом экране — для уведомителя «не в фокусе»: событие идёт системным каналом, а не
 * в невидимую стопку (U-WR-07).
 */
function chatScreenFocused(): boolean {
  return appHasFocus() && openHandler !== null;
}

/** Беседа, к которой относится карточка (для сводки по одной беседе — её цель). */
export function targetConv(item: NotifyItem): number | null {
  if (item.kind === 'summary') return item.summary?.targetConvId ?? null;
  return item.convId;
}

function setToast(v: Pick<NotifierView, 'visible' | 'moreCount' | 'moreLabel' | 'mode'>): void {
  browserToast.visible = v.visible;
  browserToast.moreCount = v.moreCount;
  browserToast.moreLabel = v.moreLabel;
  browserToast.mode = v.mode;
}

function clearToast(): void {
  setToast({ visible: [], moreCount: 0, moreLabel: '', mode: browserToast.mode });
}

function start(): () => void {
  let stopped = false;
  let prefs: LinkPrefs = DEFAULT_PREFS;
  let seq = 0;
  let lastView: NotifierView | null = null;
  const baseTitle = typeof document !== 'undefined' ? document.title : '';
  const offs: Array<() => void> = [];

  async function loadPrefs(): Promise<void> {
    const mine = ++seq;
    try {
      const res = await apiCall<unknown>('link_prefs_get', {});
      if (!stopped && mine === seq) {
        prefs = normalizePrefs(res);
        routeView();
      }
    } catch {
      // ошибка чтения: остаются настройки по умолчанию, без сообщения
    }
  }

  // Настройка читается в момент показа, а не в момент решения: звук догонки играет позже.
  function routeView(): void {
    const v = lastView;
    // [B-ENABLED-STACK]
    if (!v || !prefs.notifEnabled || v.visible.length === 0) {
      clearToast();
      return;
    }
    setToast(v);
  }

  function onFocusChange(): void {
    if (stopped || !chatScreenFocused()) return;
    const open = chatConversations.openId;
    if (open !== null) removeNotifyForConversation(open);
  }

  offs.push(onPrefsSignal(() => void loadPrefs()));
  // Оболочка при смене пользователя может не пересоздаться: настройки читаются заново.
  offs.push(
    registerUserScopedReset(() => {
      seq += 1;
      prefs = DEFAULT_PREFS;
      if (getChatHost().userId() !== null) void loadPrefs();
    }),
  );
  void loadPrefs();
  offs.push(armPermissionPrompt());

  const stopNotifier = startNotifier({
    // Принудительно kind 'system': без фокуса решение уходит в onSystem, в фокусе — в тост.
    // enabled — из настроек: при выключенных уведомлениях уведомитель стопку не копит (U-WR-07);
    // приёмники проверяют его ещё раз в момент показа (звук догонки играет позже решения).
    getPrefs: () => ({ ...notifyPrefsFrom(prefs), kind: 'system' }),
    // [B-FOCUS-SOURCE]
    windowFocused: () => chatScreenFocused(),
    now: () => Date.now(),
    sinks: {
      onStack(view) {
        lastView = view;
        routeView();
      },
      onSystem(item) {
        // [B-ENABLED-SYSTEM]
        if (!prefs.notifEnabled) return;
        // [B-SECURE-GATE] Браузер: HTTPS/localhost, разрешение Notification, вкладка без фокуса.
        // Десктоп Trackly: разрешение плагина проверяет showSystemNotification (U-WR-08).
        if (
          !isDesktopApp() &&
          !browserNotifyAllowed({ ...browserEnv(), focused: chatScreenFocused() })
        )
          return;
        const t = systemText(item);
        const id = targetConv(item);
        const epoch = userEpoch;
        void showSystemNotification(t.title, t.body, {
          href: '#/chat',
          label: 'Открыть чат',
          activate: () => {
            if (id !== null && epoch === userEpoch) requestOpenConversation(id);
            dismissNotify(item.key);
            window.location.hash = '#/chat';
          },
        }).catch(() => {});
      },
      onSound(kind) {
        // [B-ENABLED-SOUND]
        if (!prefs.notifEnabled) return;
        // Без жеста пользователя браузер отклоняет воспроизведение: ошибка глотается плеером.
        void playNotifySound(kind, { enabled: prefs.notifSound, set: prefs.notifSoundSet }).catch(
          () => {},
        );
      },
      onBadge(count) {
        if (typeof document !== 'undefined') document.title = tabTitle(baseTitle, count);
      },
    },
  });
  offs.push(stopNotifier);

  if (typeof window !== 'undefined') {
    window.addEventListener('focus', onFocusChange);
    offs.push(() => window.removeEventListener('focus', onFocusChange));
  }

  return () => {
    if (stopped) return;
    stopped = true;
    for (const off of offs) off();
    clearToast();
    lastView = null;
    if (typeof document !== 'undefined') document.title = baseTitle;
  };
}

/** Запускает мост (refcount, повтор идемпотентен). */
export function startBrowserNotify(): void {
  refs += 1;
  if (refs > 1) return;
  stopAll = start();
}

export function stopBrowserNotify(): void {
  if (refs === 0) return;
  refs -= 1;
  if (refs > 0) return;
  stopAll?.();
  stopAll = null;
}
