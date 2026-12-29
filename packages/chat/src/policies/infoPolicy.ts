// Политика «Информации о сообщении» (Фаза 50, MOP-05, D-24..D-26, D-31). Чистые функции без рун и
// DOM: проверяются гейтом check-chat-info. Клиент время прочтения не вычисляет: берёт readAtUtc
// сервера и только форматирует (D-24); нет времени — «время неизвестно», приблизительное не рисуем.
import type { ImInfoReader, ImInfoReaction, ImMessage, ImMessageInfo } from '../types';
import { dayKey, fullDateTitle, timeHHmm } from './dates';
import { ownTick, type TickConv } from './feed';

export const TIME_UNKNOWN_TEXT = 'время неизвестно';
export const DIALOG_UNREAD_TEXT = 'Ещё не прочитано';
export const FROZEN_INFO_TEXT = 'Нет данных: вы больше не участник комнаты.';
export const ALL_READ_TEXT = 'Все прочитали';
export const DIALOG_LEGEND = '✓ — отправлено, ✓✓ — прочитано';
export const REQUEST_ALL_READ_TEXT = 'Все участвующие прочитали';
export const REQUEST_NOBODY_TEXT = 'Заявкой пока никто не занимается.';

/** Чьё прочтение даёт ✓✓ в заявке (Фаза 56, D-08): код присылает сервер. */
const REQUEST_LEGENDS: Record<NonNullable<ImMessageInfo['legend']>, string> = {
  employee: '✓ — отправлено, ✓✓ — прочитал специалист',
  specialist: '✓ — отправлено, ✓✓ — прочитал автор заявки или участник',
  specialistParty: '✓ — отправлено, ✓✓ — прочитал участник заявки или другой специалист',
};

/** Пояснение галочек внизу «Информации»: только у своего сообщения заявки. */
export function requestLegend(isOwn: boolean, legend: ImMessageInfo['legend']): string | null {
  return isOwn && legend ? (REQUEST_LEGENDS[legend] ?? null) : null;
}

/** «сегодня, 14:35» / «вчера, 14:35» / «3 декабря 2026, 14:35» (локальное время, секунды unix). */
export function readTimeText(nowSec: number, tsSec: number): string {
  if (dayKey(tsSec) === dayKey(nowSec)) return `сегодня, ${timeHHmm(tsSec)}`;
  if (dayKey(tsSec) === dayKey(nowSec - 86_400)) return `вчера, ${timeHHmm(tsSec)}`;
  return fullDateTitle(tsSec);
}

/** Подпись времени прочтения в списке «Прочитали». */
export function readerLabel(
  r: Pick<ImInfoReader, 'readAtUtc' | 'timeUnknown'>,
  nowSec: number,
): string {
  if (r.timeUnknown === true || r.readAtUtc == null) return TIME_UNKNOWN_TEXT;
  return readTimeText(nowSec, r.readAtUtc);
}

/** Заголовок секции: «Прочитали · 3». */
export function sectionTitle(base: string, count: number): string {
  return `${base} · ${count}`;
}

/** Пометка секции, обрезанной по потолку сервера. */
export function moreNote(count: number): string {
  return `Показаны первые ${count}`;
}

/** Строка диалога 1:1: «Прочитано: сегодня, 14:35» | «Прочитано: время неизвестно» | «Ещё не прочитано». */
export function dialogReadLine(
  info: { peerReadAtUtc?: number | null; peerReadTimeUnknown?: boolean },
  nowSec: number,
): string {
  if (info.peerReadTimeUnknown === true) return `Прочитано: ${TIME_UNKNOWN_TEXT}`;
  if (info.peerReadAtUtc == null) return DIALOG_UNREAD_TEXT;
  return `Прочитано: ${readTimeText(nowSec, info.peerReadAtUtc)}`;
}

/** ✓/✓✓ только на своих неудалённых сообщениях диалога и заявки (D-26). */
export function tickFor(
  m: Pick<ImMessage, 'seq' | 'isOwn' | 'kind' | 'deleted'>,
  conv: TickConv,
): 'sent' | 'read' | null {
  if (m.deleted === true) return null;
  return ownTick(m as ImMessage, conv);
}

export interface ReactionTab {
  /** null — вкладка «Все». */
  emoji: string | null;
  label: string;
  count: number;
}

/** Вкладки-чипы реакций: «Все · 5», «👍 · 3». Пусто, если реакций нет. */
export function reactionTabs(reactions: ImInfoReaction[]): ReactionTab[] {
  const withUsers = reactions.filter((r) => r.users.length > 0);
  if (withUsers.length === 0) return [];
  const total = withUsers.reduce((n, r) => n + r.users.length, 0);
  return [
    { emoji: null, label: `Все · ${total}`, count: total },
    ...withUsers.map((r) => ({
      emoji: r.emoji,
      label: `${r.emoji} · ${r.users.length}`,
      count: r.users.length,
    })),
  ];
}

/** Люди выбранной вкладки (null — все реакции с эмодзи у каждого). */
export function tabPeople(
  reactions: ImInfoReaction[],
  emoji: string | null,
): { userId: number; fullName: string; emoji: string }[] {
  return reactions
    .filter((r) => emoji === null || r.emoji === emoji)
    .flatMap((r) =>
      r.users.map((u) => ({ userId: u.userId, fullName: u.fullName, emoji: r.emoji })),
    );
}

/** Пустой список «Ещё не прочитали»: у вышедшего данные заморожены, «Все прочитали» было бы ложью. */
export function unreadEmptyText(
  info: { frozen?: boolean } | null | undefined,
  request = false,
): string {
  if (info?.frozen === true) return FROZEN_INFO_TEXT;
  return request ? REQUEST_ALL_READ_TEXT : ALL_READ_TEXT;
}

/** Заявкой никто не занимается: ни прочитавших, ни участвующих; вместо второй секции одна строка. */
export function nobodyInvolved(
  info: Pick<ImMessageInfo, 'readers' | 'unread'>,
  request: boolean,
): boolean {
  return request && (info.readers ?? []).length === 0 && (info.unread ?? []).length === 0;
}
