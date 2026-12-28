// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Мост уведомителя чата и нативного слоя Link (Phase 51, ALR-01/02/04/06, D-12/D-13/D-18/D-23..D-27):
// решения принимает уведомитель пакета chat, здесь — только показ: внутренний тост, окно
// уведомления, системное уведомление, звук, число для трея и оформление значка.
// Таймеров нет: скрытая страница троттлит их, решения идут по событиям. Тексты не логируются,
// ошибки команд тихие (следующий кадр или ресинк повторит).
import { untrack } from 'svelte';
import { listen } from '@tauri-apps/api/event';
import { themeStore } from '@trackly/kit/stores/theme.svelte';
import { getChatHost } from '@trackly/chat/host';
import { playNotifySound, setNativeFallback } from '@trackly/chat/soundPlayer';
import { avatarVersionOf } from '@trackly/chat/stores/avatars.svelte';
import { chatConversations, upsertConversation } from '@trackly/chat/stores/conversations.svelte';
import {
  AVATAR_NOTICE_KEY,
  dismissNotify,
  getNotifyStack,
  removeNotifyForConversation,
  startNotifier,
  type NotifierView,
} from '@trackly/chat/stores/notifier.svelte';
import { systemText, type NotifyItem } from '@trackly/chat/policies/notifyCards';
import { DEFAULT_PREFS, type LinkPrefs } from '@trackly/link-design/prefs';
import { linkPrefs } from './linkPrefs';
import { linkUserName } from './linkUser.svelte';
import { notifyState, playSoundNative, setLook, setUnread, systemNotify } from './linkApi';

/** Внутренние тосты в углу окна Link (читает App через NotifyToastHost). */
export const toastView = $state({
  visible: [] as NotifyItem[],
  moreCount: 0,
  moreLabel: '',
  mode: 'timed' as 'timed' | 'sticky',
});

const SYSTEM_KEYS_MAX = 50;
/** Rust: главное окно показано, не свёрнуто и в фокусе (runtime.rs FOCUS_EVENT, U-WR-06). */
const FOCUS_EVENT = 'link-window-focus';

function setToast(
  v: Pick<NotifierView, 'visible' | 'moreCount' | 'moreLabel'> & { mode: 'timed' | 'sticky' },
) {
  toastView.visible = v.visible;
  toastView.moreCount = v.moreCount;
  toastView.moreLabel = v.moreLabel;
  toastView.mode = v.mode;
}

function clearToast(): void {
  setToast({ visible: [], moreCount: 0, moreLabel: '', mode: toastView.mode });
}

/** Беседа, к которой относится карточка (для сводки по одной беседе — её цель). */
function targetConv(item: NotifyItem): number | null {
  if (item.kind === 'summary') return item.summary?.targetConvId ?? null;
  return item.convId;
}

/** Куда ведёт щелчок: беседа, чат без беседы (null) или «Настройки → Профиль». */
type ClickTarget = number | null | 'profile';

function clickTarget(item: NotifyItem): ClickTarget {
  return item.kind === 'avatar' ? 'profile' : targetConv(item);
}

/** Версии фото авторов показанных карточек: у окна уведомления своего доступа к ним нет. */
function photoVersions(items: readonly NotifyItem[]): Record<string, string> {
  const out: Record<string, string> = {};
  for (const { authorUserId: id } of items) {
    if (id == null) continue;
    const version = avatarVersionOf(id);
    if (version !== null) out[id] = version;
  }
  return out;
}

/** openConversation(null) — нажатие на карточку без одной беседы: показать чат. */
export function startNotifyBridge(
  openConversation: (convId: number | null) => void,
  openProfile: () => void,
): () => void {
  let stopped = false;
  let prefs: LinkPrefs = DEFAULT_PREFS;
  let focused = typeof document !== 'undefined' && document.hasFocus();
  // Фокус от Rust (WindowEvent::Focused + видимость) — главный источник: в WebView2 после показа
  // из трея DOM-фокус приходит, только когда фокус дошёл до контроллера webview. DOM-события —
  // запасной путь, пока Rust ничего не прислал (U-WR-06).
  let nativeFocus: boolean | null = null;
  let lastView: NotifierView | null = null;
  /** Что показывает окно уведомления; null - спрятано. */
  let popupView = $state.raw<NotifierView | null>(null);
  let sentPhotos = '';
  let lookKey = '';
  const offs: Array<() => void> = [];
  const systemKeys = new Map<string, ClickTarget>();

  const readFocus = (): boolean => document.visibilityState === 'visible' && document.hasFocus();

  function hidePopup(): void {
    if (popupView === null) return;
    popupView = null;
    void notifyState({ items: [] }, 0).catch(() => {});
  }

  function showPopup(v: NotifierView): void {
    popupView = v;
    const avatars = photoVersions(v.visible);
    sentPhotos = JSON.stringify(avatars);
    void notifyState(
      {
        items: v.visible,
        avatars,
        moreCount: v.moreCount,
        moreLabel: v.moreLabel,
        mode: v.mode,
        dir: prefs.direction,
        theme: themeStore.resolved,
        icon: prefs.icon,
      },
      v.visible.length,
    ).catch(() => {});
  }

  // Фото автора сменилось, пока карточка на экране: окно уведомления получает новую версию.
  offs.push(
    $effect.root(() => {
      $effect(() => {
        const v = popupView;
        if (v === null) return;
        const now = JSON.stringify(photoVersions(v.visible));
        untrack(() => {
          if (now !== sentPhotos) showPopup(v);
        });
      });
    }),
  );

  // Куда идёт стопка: окно Link в фокусе — тост, иначе окно уведомления (вид «свои»).
  function routeView(): void {
    const v = lastView;
    if (!v || !prefs.notifEnabled || v.visible.length === 0) {
      clearToast();
      hidePopup();
      return;
    }
    if (focused) {
      setToast({ ...v, mode: v.mode });
      hidePopup();
    } else if (v.kind === 'own') {
      clearToast();
      showPopup(v);
    } else {
      // Карточки сообщений без фокуса скрыты: они ушли системными. Карточка о своём фото остаётся
      // в окне Link до закрытия (DSN-08).
      const kept = v.visible.filter((i) => i.kind === 'avatar');
      setToast({ visible: kept, moreCount: 0, moreLabel: '', mode: v.mode });
      hidePopup();
    }
  }

  function applyLook(): void {
    // Без ответа сервера выбор неизвестен: умолчания переписали бы значок ярлыков (55.4 D-13).
    if (!linkPrefs.loaded()) return;
    const key = `${prefs.direction}:${prefs.icon}`;
    if (key === lookKey) return;
    lookKey = key;
    void setLook(prefs.direction, prefs.icon).catch(() => {});
  }

  function onFocusState(next: boolean): void {
    if (stopped || next === focused) return;
    focused = next;
    if (focused && chatConversations.openId !== null) {
      removeNotifyForConversation(chatConversations.openId);
    }
    routeView();
  }

  const offPrefs = linkPrefs.subscribe((p) => {
    prefs = p;
    // Выключили уведомления: после включения старая карточка о фото не всплывёт (UI-SPEC §8.3).
    if (!p.notifEnabled) dismissNotify(AVATAR_NOTICE_KEY);
    applyLook();
    routeView();
  });
  offs.push(offPrefs);

  setNativeFallback(playSoundNative);

  const stopNotifier = startNotifier({
    getPrefs: () => ({
      enabled: prefs.notifEnabled,
      kind: prefs.notifKind,
      mode: prefs.notifMode,
      sound: prefs.notifSound,
      reactions: prefs.notifReactions,
    }),
    windowFocused: () => focused,
    now: () => Date.now(),
    userName: linkUserName,
    sinks: {
      onStack(view) {
        lastView = view;
        routeView();
      },
      onSystem(item) {
        if (!prefs.notifEnabled) return;
        systemKeys.set(item.key, clickTarget(item));
        if (systemKeys.size > SYSTEM_KEYS_MAX) {
          const first = systemKeys.keys().next().value;
          if (first !== undefined) systemKeys.delete(first);
        }
        const t = systemText(item);
        void systemNotify(t.title, t.body, item.key).catch(() => {});
      },
      onSound(kind) {
        if (!prefs.notifEnabled) return;
        void playNotifySound(kind, { enabled: prefs.notifSound, set: prefs.notifSoundSet });
      },
      onBadge(count) {
        void setUnread(count).catch(() => {});
      },
    },
  });
  offs.push(stopNotifier);

  async function markRead(convId: number): Promise<void> {
    const conv = chatConversations.list.find((c) => c.id === convId);
    if (!conv) return;
    try {
      const res = await getChatHost().call('im_mark_read', {
        conversationId: convId,
        upToSeq: conv.lastSeq,
      });
      upsertConversation(res);
    } catch {
      // повтор придёт со следующим кадром или ресинком
    }
  }

  function openTarget(target: ClickTarget): void {
    if (target === 'profile') openProfile();
    else openConversation(target);
  }

  function onAction(p: unknown): void {
    if (!p || typeof p !== 'object') return;
    const { kind, key } = p as { kind?: string; key?: string };
    if (typeof key !== 'string') return;
    // Ключ сопоставляется с собственной стопкой: чужой ключ ничего не делает.
    const item = getNotifyStack().find((i) => i.key === key);
    if (kind === 'more') return;
    if (!item) return;
    if (kind === 'open') {
      openTarget(clickTarget(item));
      dismissNotify(key);
    } else if (kind === 'read') {
      const id = targetConv(item);
      dismissNotify(key);
      if (id !== null) void markRead(id);
    } else if (kind === 'close') {
      dismissNotify(key);
    }
  }

  function onSystemClick(p: unknown): void {
    if (typeof p !== 'string') return;
    const target = systemKeys.get(p);
    if (target === undefined) return;
    systemKeys.delete(p);
    openTarget(target);
    if (target === 'profile') dismissNotify(p);
  }

  function subscribe<T>(event: string, fn: (payload: unknown) => void): void {
    void listen<T>(event, (e) => fn(e.payload))
      .then((un) => {
        if (stopped) un();
        else offs.push(un);
      })
      .catch(() => {});
  }
  subscribe(FOCUS_EVENT, (p) => {
    if (typeof p !== 'boolean') return;
    nativeFocus = p;
    onFocusState(p);
  });
  subscribe('link-notify-action', onAction);
  subscribe('link-system-notify-click', onSystemClick);

  const onDomFocus = (): void => onFocusState(nativeFocus ?? readFocus());
  window.addEventListener('focus', onDomFocus);
  window.addEventListener('blur', onDomFocus);
  document.addEventListener('visibilitychange', onDomFocus);
  offs.push(() => {
    window.removeEventListener('focus', onDomFocus);
    window.removeEventListener('blur', onDomFocus);
    document.removeEventListener('visibilitychange', onDomFocus);
  });
  return () => {
    if (stopped) return;
    stopped = true;
    for (const off of offs) off();
    setNativeFallback(null);
    clearToast();
    hidePopup();
  };
}
