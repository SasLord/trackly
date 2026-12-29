// Чистые функции чужой ленты (фаза 52, план 16; ADM-03, ADM-04, D-04, D-12).
// Без DOM; единственный рантайм-импорт - чистый policies/kinds: модуль грузится гейтом
// check-chat-moderation в Node, остальные импорты только `import type`.
//
// Контракт тела удалённого сообщения. Сервер (план 11) не заполняет ChatModMessageDto.deleted_body:
// у удалённого сообщения bodyJson/bodyText несут последний живой снимок, а deleted = true.
// Клиент поэтому кладёт bodyJson как есть и оставляет deletedBody пустым; MessageGroup в режиме
// foreign берёт тело удалённого из deletedBody, а при его отсутствии из bodyJson (план 10).
import { isEveryone, isRequest, isRoomLike } from '@trackly/chat/policies/kinds';
import type { ImConversation, ImMessage, ImMessageInfo } from '@trackly/chat/types';
import type {
  ChatModMessageDto,
  ModConversationOpenResponse,
  ModMessageInfoResponse,
  ModParticipantDto,
  ModRevisionDto,
} from './modApi';

export const FOREIGN_PAGE = 50;

export const TEXT_LOAD_FAILED = 'Не удалось загрузить сообщения.';
export const TEXT_OLDER_FAILED = 'Не удалось загрузить более ранние сообщения.';
export const TEXT_EMPTY = 'В этой беседе сообщений нет.';
export const TEXT_RETRY = 'Повторить';
export const TOAST_DELETED = 'Сообщение удалено';
export const TOAST_DELETE_FAILED = 'Не удалось удалить сообщение. Повторите.';
export const DELETE_TEXT =
  'Сообщение исчезнет у всех участников. Вместо него останется пометка «Сообщение удалено». Текст и файлы останутся в «Удалённых сообщениях», пока их не удалят навсегда. Действие запишется в журнал аудита.';
export const DELETE_LABEL = 'Удалить';
export const REV_TITLE = 'История правок';
export const REV_ERROR = 'Не удалось загрузить историю правок.';
export const REV_REMOVED = 'Убрано при правке';
export const REV_FILE_DELETED = 'Файл удалён';
export const TOAST_DOWNLOAD_LOG_FAILED =
  'Не удалось записать скачивание в журнал. Файл не сохранён.';
export const TOAST_EVENT_JUMP_FAILED = 'Не удалось перейти к событию. Повторите.';
export const PATH_TEXT = 'Link · Модерация · Расследование';

/** Серверное сообщение чужой ленты -> сообщение компонентов чата. Реакций, цитат и закрепа в DTO нет. */
export function toImMessage(d: ChatModMessageDto): ImMessage {
  const deleted = d.deleted === true;
  return {
    id: d.id,
    conversationId: d.conversationId,
    seq: d.seq,
    rev: d.rev,
    kind: d.kind,
    authorUserId: d.authorUserId,
    clientMsgId: null,
    isOwn: false,
    bodyJson: d.bodyJson,
    bodyText: d.bodyText,
    createdAtUtc: d.createdAtUtc,
    authorFullName: d.authorFullName ?? null,
    editedAtUtc: d.editedAtUtc ?? null,
    deleted,
    ...(deleted
      ? {
          deletedAtUtc: d.deletedAtUtc ?? null,
          deletedByAdmin: d.deletedByAdmin === true,
          deletedBody: d.deletedBody ?? null,
        }
      : {}),
    attachments: (d.attachments ?? []).map((a) => ({
      id: a.id,
      name: a.name,
      mime: a.mime,
      size: a.size,
      hasThumb: a.mime.startsWith('image/') && a.unavailable !== true,
    })),
  };
}

function bySeq(a: ImMessage, b: ImMessage): number {
  return a.seq - b.seq || a.id - b.id;
}

/** Более ранняя страница: дубли по id отбрасываются, порядок по seq. */
export function mergeOlder(items: readonly ImMessage[], page: readonly ImMessage[]): ImMessage[] {
  const have = new Set(items.map((m) => m.id));
  return [...page.filter((m) => !have.has(m.id)), ...items].sort(bySeq);
}

/**
 * «Обновить»: последняя страница заменяет всё, что не старше её первого сообщения (так исчезают
 * стёртые навсегда и обновляются удалённые); более ранние загруженные сообщения остаются.
 */
export function mergeLatest(items: readonly ImMessage[], page: readonly ImMessage[]): ImMessage[] {
  if (page.length === 0) return [];
  const first = Math.min(...page.map((m) => m.seq));
  return [...items.filter((m) => m.seq < first), ...page].sort(bySeq);
}

/** Своё удаление видно сразу: сообщение остаётся на месте, но уже «Удалено …». */
export function markDeleted(items: readonly ImMessage[], id: number, atUtc: number): ImMessage[] {
  return items.map((m) =>
    m.id === id && m.deleted !== true
      ? { ...m, deleted: true, deletedAtUtc: atUtc, deletedByAdmin: true, reactions: undefined }
      : m,
  );
}

/** Прокрутка после вставки сверху: текущая позиция плюс сдвиг якоря. */
export function keepPosition(a: {
  prevOffset: number;
  newOffset: number;
  scrollTop: number;
}): number {
  return a.scrollTop + (a.newOffset - a.prevOffset);
}

/** Действующие участники: их число — вторая строка шапки комнаты. */
export function activeNames(list: readonly ModParticipantDto[]): string[] {
  return list.filter((p) => p.active).map((p) => p.name);
}

/**
 * Беседа в виде, который ждут шапка, плашка закреплённого и панель участников. Только чтение:
 * `readOnly` всегда true. «Пользователь отключён» — диалог, в котором кто-то уже не состоит.
 */
export function toConversation(res: ModConversationOpenResponse): ImConversation {
  const c = res.conversation;
  const isDialog = !isRoomLike(c.kind) && !isRequest(c.kind);
  const readOnlyReason = c.archived
    ? 'archived'
    : isDialog && res.participants.some((p) => !p.active)
      ? 'peer_disabled'
      : null;
  const last = res.messages.length > 0 ? res.messages[res.messages.length - 1].seq : 0;
  return {
    id: c.id,
    kind: c.kind,
    title: c.title,
    lastSeq: last,
    lastReadSeq: last,
    readOnly: true,
    leftSeq: null,
    archived: c.archived,
    readOnlyReason,
    peerFullName: null,
    unreadCount: 0,
    memberNames: activeNames(res.participants),
    // Шапка «Для всех · N сотрудников» берёт число отсюда.
    memberCount: c.memberCount ?? null,
    pinnedMessage: null,
  };
}

/**
 * Участники для панели «Участники» (только чтение); ушедшие в неё не попадают. У комнаты «для
 * всех» выход - личное состояние, а доступ остаётся (UI-SPEC §6): сервер присылает только
 * имеющих доступ, и все они в составе, включая вышедших. Вышедший (`active = false`) идёт с
 * `left`, как в собственной панели (G1, WR-06).
 */
export function toForeignMembers(
  list: readonly ModParticipantDto[],
  kind = 'room',
): { userId: number; fullName: string; role?: string; left?: boolean }[] {
  return list
    .filter((p) => isEveryone(kind) || p.active)
    .map((p) => ({
      userId: p.userId,
      fullName: p.name,
      role: p.role,
      ...(isEveryone(kind) && !p.active ? { left: true } : {}),
    }));
}

/** «Информация о сообщении»: прочитавшие и ещё не прочитавшие из chatmod_message_info. */
export function toMessageInfo(res: ModMessageInfoResponse): ImMessageInfo {
  const readers = res.reads
    .filter((r) => r.readAtUtc !== null && r.readAtUtc !== undefined)
    .map((r) => ({ userId: r.userId, fullName: r.name, readAtUtc: r.readAtUtc ?? null }));
  const unread = res.reads
    .filter((r) => r.readAtUtc === null || r.readAtUtc === undefined)
    .map((r) => ({ userId: r.userId, fullName: r.name }));
  return {
    readers,
    unread,
    reactions: [],
    peerReadAtUtc: readers.length > 0 ? readers[0].readAtUtc : null,
    peerReadTimeUnknown: false,
  };
}

/** Повторное удаление: сервер отвечает ошибкой проверки по полю message_id. */
export function isAlreadyDeleted(e: unknown): boolean {
  if (e === null || typeof e !== 'object') return false;
  const x = e as { code?: unknown; details?: { field?: unknown } };
  return x.code === 'VALIDATION' && x.details?.field === 'message_id';
}

const MONTHS = [
  'января',
  'февраля',
  'марта',
  'апреля',
  'мая',
  'июня',
  'июля',
  'августа',
  'сентября',
  'октября',
  'ноября',
  'декабря',
];

/** «5 декабря 2026, 14:40» (локальное время, с годом). */
export function revisionDate(sec: number): string {
  const d = new Date(sec * 1000);
  const two = (n: number): string => String(n).padStart(2, '0');
  return `${d.getDate()} ${MONTHS[d.getMonth()]} ${d.getFullYear()}, ${two(d.getHours())}:${two(d.getMinutes())}`;
}

/** Подпись версии: «изменено …» или «Исходный текст · …». */
export function revisionLabel(r: Pick<ModRevisionDto, 'atUtc' | 'original'>): string {
  return r.original
    ? `Исходный текст · ${revisionDate(r.atUtc)}`
    : `изменено ${revisionDate(r.atUtc)}`;
}

/** От новой версии к исходной (исходная — последней), при равном времени — по прежнему порядку. */
export function sortRevisions(list: readonly ModRevisionDto[]): ModRevisionDto[] {
  return list
    .map((r, i) => ({ r, i }))
    .sort(
      (a, b) => Number(a.r.original) - Number(b.r.original) || b.r.atUtc - a.r.atUtc || a.i - b.i,
    )
    .map((x) => x.r);
}

/** Подпись недоступного файла версии. */
export function unavailableLabel(name: string): string {
  return `${name} · Файл недоступен`;
}
