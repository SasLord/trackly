// Настройки пользователя -> настройки политики уведомлений (Фаза 57, D-18, D-21).
// Единственное место перевода для Link и Trackly.
import type { LinkPrefs } from '@trackly/link-design/prefs';
import type { NotifyPrefs } from './notifyPolicy';

export function notifyPrefsFrom(p: LinkPrefs): NotifyPrefs {
  return {
    enabled: p.notifEnabled,
    kind: p.notifKind,
    mode: p.notifMode,
    sound: p.notifSound,
    chat: {
      messages: p.notifChatMessages,
      mentions: p.notifChatMentions,
      reactions: p.notifChatReactions,
    },
    requests: {
      messages: p.notifReqMessages,
      mentions: p.notifReqMentions,
      reactions: p.notifReqReactions,
      created: p.notifReqNew,
      status: p.notifReqStatus,
      other: p.notifReqOther,
    },
  };
}
