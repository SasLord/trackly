// Модель карточек уведомлений, стопка, сводка и тексты системного уведомления
// (Phase 51, D-11/D-17, UI-SPEC §4). Чистый TS: только строки, никакого HTML (T-51-04-01).
// Заявки - та же карточка: другие только метка и строка «где» (Фаза 57, D-17, UI-SPEC §9).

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
  | 'avatar'
  | 'request_new'
  | 'request_status'
  | 'request_event';

/** Заявка для подписи: `type` - готовая подпись типа («Ремонт»), не код. */
export interface RequestRef {
  id: number;
  type: string;
}

/** Заявка карточки и место, куда ведёт щелчок. */
export interface NotifyRequest extends RequestRef {
  /** Устройство или принтер: только в строке новой заявки. */
  subject?: string;
  tab: 'info' | 'chat';
  /** Беседа заявки: ею отмечают прочтение. У событий неизвестна. */
  conversationId?: number;
  seq?: number;
  auditId?: number;
}

export type AvatarAction = 'changed' | 'deleted';

export interface NotifyItem {
  key: string;
  kind: NotifyKind;
  convId: number;
  /** У карточек заявки всегда 'dm': аватар человека, а не комнаты. */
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
  /** Карточка относится к заявке. */
  request?: NotifyRequest;
  /** Только у вида request_status: текст события («Выполнена»); `text` - комментарий специалиста. */
  eventText?: string;
  count: number;
  createdAt: number;
  summary?: {
    messages: number;
    conversations: number;
    targetConvId: number | null;
    targetTitle?: string;
    /** Сколько заявок с новым; нет поля - только беседы. */
    requests?: number;
    targetRequest?: RequestRef | null;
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

function events(n: number): string {
  return `${n} ${plural(n, ['новое событие', 'новых события', 'новых событий'])}`;
}

function inConversations(n: number): string {
  return `${n} ${plural(n, ['беседе', 'беседах', 'беседах'])}`;
}

function inRequests(n: number): string {
  return `${n} ${plural(n, ['заявке', 'заявках', 'заявках'])}`;
}

/** «Заявка №118 · Ремонт»; у новой заявки ещё предмет. Тип бывает неизвестен (старый сервер). */
function requestLine(it: NotifyItem, r: NotifyRequest): string {
  const subject = it.kind === 'request_new' ? r.subject?.trim() : '';
  return clip(`Заявка №${r.id}${r.type ? ` · ${r.type}` : ''}${subject ? ` · ${subject}` : ''}`);
}

/** Имя сделавшего; у заявки неизвестный - «Участник», как автор сообщения в чате. */
export function authorOf(it: NotifyItem): string {
  return it.authorName || (it.request ? 'Участник' : '');
}

function bodyText(it: NotifyItem): string {
  const t = it.text.trim();
  if (t) return clip(t);
  if (it.isImage) return 'Изображение';
  if (it.attachmentName) return clip(`Файл: ${it.attachmentName}`);
  return '';
}

export function cardModel(it: NotifyItem): CardModel {
  const roomLine = it.request
    ? requestLine(it, it.request)
    : it.convKind === 'room'
      ? `в «${it.convTitle}»`
      : '';
  const base: CardModel = {
    title: authorOf(it),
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
    case 'request_new':
      return { ...base, label: 'Новая заявка', canRead: false };
    case 'request_status':
      return { ...base, label: clip(it.eventText ?? '') };
    case 'request_event':
      return { ...base, label: it.count >= 2 ? events(it.count) : '' };
    case 'summary': {
      const s = it.summary ?? { messages: it.count, conversations: 1, targetConvId: null };
      const requests = s.requests ?? 0;
      if (requests > 0) {
        const card = { ...base, title: 'Пока не было связи', roomLine: '', canRead: false };
        if (s.messages > 0) {
          return {
            ...card,
            text: `${msgs(s.messages)} в ${inConversations(s.conversations)}, новое в ${inRequests(requests)}`,
            actionLabel: 'Открыть Link',
          };
        }
        const one = requests === 1 ? s.targetRequest : null;
        return {
          ...card,
          text: one
            ? clip(`Новое в заявке №${one.id} · ${one.type}`)
            : `Новое в ${inRequests(requests)}`,
          actionLabel: one ? 'Открыть заявку' : 'Открыть заявки',
        };
      }
      if (s.conversations > 1 || s.targetConvId === null) {
        return {
          ...base,
          title: 'Пока не было связи',
          roomLine: '',
          text: `${msgs(s.messages)} в ${inConversations(s.conversations)}`,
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

/** Одна беседа или одна заявка. */
function sameThread(a: NotifyItem, b: NotifyItem): boolean {
  if (a.request || b.request) return a.request?.id === b.request?.id;
  return a.convId === b.convId;
}

/** Виды, которые складываются подряд: сообщения и прочие события заявки (DSN-11). */
function folds(kind: NotifyKind): boolean {
  return kind === 'message' || kind === 'request_event';
}

/**
 * Подряд идущее обычное сообщение той же беседы сливается в одну карточку, прочие события одной
 * заявки - тоже. Новый статус снимает прежнюю карточку о статусе той же заявки, где бы она ни
 * стояла, и показывается заново со своим ключом (DSN-11).
 */
export function foldBurst(items: readonly NotifyItem[], incoming: NotifyItem): NotifyItem[] {
  if (incoming.kind === 'request_status') {
    const rest = items.filter((i) => i.kind !== 'request_status' || !sameThread(i, incoming));
    return [...rest, incoming];
  }
  const last = items[items.length - 1];
  if (last && folds(incoming.kind) && last.kind === incoming.kind && sameThread(last, incoming)) {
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

/**
 * Сводка после обрыва: одна на беседы и заявки (DSN-12). `requests` - заявки с новым; заглушённые
 * и с выключенными поводами отбирает вызывающий. Без заявок полей `requests` в ответе нет.
 */
export function summarize(
  events: readonly SummaryEvent[],
  requests: readonly RequestRef[] = [],
): {
  messages: number;
  conversations: number;
  targetConvId: number | null;
  requests?: number;
  targetRequest?: RequestRef | null;
} {
  const convs = new Set<number>();
  let messages = 0;
  for (const e of events) {
    if (e.kind !== 'message' || e.muted) continue;
    messages += 1;
    convs.add(e.convId);
  }
  const only = convs.size === 1 ? ([...convs][0] as number) : null;
  const byId = new Map(requests.map((r) => [r.id, r]));
  if (byId.size === 0) return { messages, conversations: convs.size, targetConvId: only };
  // Беседы и заявки вместе: одной цели нет, щелчок открывает Link.
  const target = messages === 0 && byId.size === 1 ? [...byId.values()][0] : null;
  return {
    messages,
    conversations: convs.size,
    targetConvId: null,
    requests: byId.size,
    targetRequest: target ?? null,
  };
}

export function systemText(it: NotifyItem): { title: string; body: string } {
  const c = cardModel(it);
  let title: string;
  if (it.kind === 'summary') title = 'Пока не было связи';
  else if (it.kind === 'avatar') title = c.title;
  else if (it.kind === 'added') title = it.convTitle;
  else if (it.request) title = `${authorOf(it)} в заявке №${it.request.id}`;
  else title = it.convKind === 'room' ? `${it.authorName} в «${it.convTitle}»` : it.authorName;
  if (it.kind === 'request_new' && it.request) {
    // Предмет важнее начала описания: строки «где» у системного уведомления нет.
    const { type, subject } = it.request;
    const what = subject?.trim() ? `${type} · ${subject.trim()}` : type;
    return { title, body: `${c.label}: ${clip(what)}` };
  }
  const body = c.label && c.text ? `${c.label}: ${c.text}` : c.text || c.label;
  return { title, body };
}
