// Модель карточек уведомлений, стопка, сводка и тексты системного уведомления
// (Phase 51, D-11/D-17, UI-SPEC §4). Чистый TS: только строки, никакого HTML (T-51-04-01).

import { MAX_STACK } from './notifyPolicy';
import { plural } from './plural';

export type NotifyKind =
  | 'message'
  | 'mention'
  | 'reply'
  | 'edit_mention'
  | 'reaction'
  | 'added'
  | 'summary'
  | 'avatar';

export type AvatarAction = 'changed' | 'deleted';

export interface NotifyItem {
  key: string;
  kind: NotifyKind;
  convId: number;
  convKind: 'dm' | 'room';
  /** Комната «для всех»: только для плитки аватара, convKind у неё 'room'. */
  convEveryone?: boolean;
  convTitle: string;
  authorName: string;
  /** Фото и цвет инициалов (Фаза 55.3, D-14); неизвестен - только инициалы по имени. */
  authorUserId?: number | null;
  /** Только у вида avatar: что Администратор сделал с фото (D-20). */
  avatarAction?: AvatarAction;
  text: string;
  attachmentName?: string;
  isImage?: boolean;
  emoji?: string;
  addedBy?: string;
  count: number;
  createdAt: number;
  summary?: {
    messages: number;
    conversations: number;
    targetConvId: number | null;
    targetTitle?: string;
  };
}

export interface CardModel {
  title: string;
  label: string;
  roomLine: string;
  text: string;
  bar: boolean;
  canRead: boolean;
  actionLabel: string;
}

/** Имени администратора в тексте нет (D-20, T-55.3-54); тот же текст показывает браузер. */
export const AVATAR_NOTICE_TEXT: Record<AvatarAction, string> = {
  changed: 'Администратор изменил ваше фото',
  deleted: 'Администратор удалил ваше фото',
};

/** Предельная длина текста карточки. */
export const CARD_TEXT_MAX = 160;

export function clip(s: string, max: number = CARD_TEXT_MAX): string {
  const chars = [...s];
  return chars.length > max ? `${chars.slice(0, max).join('')}…` : s;
}

function msgs(n: number): string {
  return `${n} ${plural(n, ['новое сообщение', 'новых сообщения', 'новых сообщений'])}`;
}

function bodyText(it: NotifyItem): string {
  const t = it.text.trim();
  if (t) return clip(t);
  if (it.isImage) return 'Изображение';
  if (it.attachmentName) return clip(`Файл: ${it.attachmentName}`);
  return '';
}

export function cardModel(it: NotifyItem): CardModel {
  const roomLine = it.convKind === 'room' ? `в «${it.convTitle}»` : '';
  const base: CardModel = {
    title: it.authorName,
    label: '',
    roomLine,
    text: bodyText(it),
    bar: false,
    canRead: true,
    actionLabel: 'Прочитано',
  };
  switch (it.kind) {
    case 'message':
      return { ...base, label: it.count >= 2 ? msgs(it.count) : '' };
    case 'mention':
      return { ...base, label: 'Упоминание' };
    case 'reply':
      return { ...base, label: 'Ответ на ваше сообщение' };
    case 'edit_mention':
      return { ...base, label: 'Упоминание · сообщение изменено' };
    case 'reaction':
      return {
        ...base,
        label: 'Реакция на ваше сообщение',
        text: clip(`${it.emoji ?? ''} на «${it.text}»`),
        canRead: false,
      };
    case 'added':
      return {
        ...base,
        title: it.convTitle,
        label: 'Вас добавили в комнату',
        roomLine: '',
        text: it.addedBy ? `Кто добавил: ${it.addedBy}` : '',
        bar: true,
        canRead: false,
      };
    case 'avatar':
      return {
        ...base,
        title: 'Ваше фото',
        roomLine: '',
        text: AVATAR_NOTICE_TEXT[it.avatarAction ?? 'changed'],
        canRead: false,
      };
    case 'summary': {
      const s = it.summary ?? { messages: it.count, conversations: 1, targetConvId: null };
      if (s.conversations > 1 || s.targetConvId === null) {
        return {
          ...base,
          title: 'Пока не было связи',
          roomLine: '',
          text: `${msgs(s.messages)} в ${s.conversations} ${plural(s.conversations, ['беседе', 'беседах', 'беседах'])}`,
          canRead: false,
          actionLabel: 'Открыть Link',
        };
      }
      return {
        ...base,
        title: 'Пока не было связи',
        roomLine: '',
        text: `${msgs(s.messages)} · ${s.targetTitle ?? it.convTitle}`,
        canRead: false,
        actionLabel: 'Открыть беседу',
      };
    }
  }
}

export function stackView(
  items: readonly NotifyItem[],
  max: number = MAX_STACK,
): { visible: NotifyItem[]; moreCount: number; moreLabel: string } {
  const visible = items.slice(-max);
  const moreCount = items.length - visible.length;
  const moreLabel =
    moreCount > 0
      ? `Ещё ${moreCount} ${plural(moreCount, ['уведомление', 'уведомления', 'уведомлений'])}`
      : '';
  return { visible, moreCount, moreLabel };
}

/** Подряд идущее обычное сообщение той же беседы сливается в одну карточку. */
export function foldBurst(items: readonly NotifyItem[], incoming: NotifyItem): NotifyItem[] {
  const last = items[items.length - 1];
  if (
    last &&
    last.kind === 'message' &&
    incoming.kind === 'message' &&
    last.convId === incoming.convId
  ) {
    return [
      ...items.slice(0, -1),
      { ...incoming, count: last.count + Math.max(1, incoming.count), key: last.key },
    ];
  }
  return [...items, incoming];
}

export interface SummaryEvent {
  convId: number;
  muted: boolean;
  kind: NotifyKind;
}

export function summarize(events: readonly SummaryEvent[]): {
  messages: number;
  conversations: number;
  targetConvId: number | null;
} {
  const convs = new Set<number>();
  let messages = 0;
  for (const e of events) {
    if (e.kind !== 'message' || e.muted) continue;
    messages += 1;
    convs.add(e.convId);
  }
  const only = convs.size === 1 ? ([...convs][0] as number) : null;
  return { messages, conversations: convs.size, targetConvId: only };
}

export function systemText(it: NotifyItem): { title: string; body: string } {
  const c = cardModel(it);
  let title: string;
  if (it.kind === 'summary') title = 'Пока не было связи';
  else if (it.kind === 'avatar') title = c.title;
  else if (it.kind === 'added') title = it.convTitle;
  else title = it.convKind === 'room' ? `${it.authorName} в «${it.convTitle}»` : it.authorName;
  const body = c.label && c.text ? `${c.label}: ${c.text}` : c.text || c.label;
  return { title, body };
}
