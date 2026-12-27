// Пункты меню беседы «⋯» (UI-SPEC §6.4.1, D-14) и текст подтверждения выхода (§13).
// Чистые функции: права отражаются составом пунктов, сервер всё равно проверяет сам.
// Комната «для всех» (Phase 55.1, UI-SPEC §5): выход обратим, поэтому «Выйти из комнаты» не danger
// и «Убрать из списка» нет; обычную комнату открывают для всех Автор и Администратор (D-04).
// «Отключить / Включить уведомления» стоит сразу после закрепления (Фаза 51, D-01/D-02); у вышедшего его нет.

import { isEveryone, isRoomLike } from './kinds';

export interface MenuItem {
  id: 'pin' | 'unpin' | 'mute' | 'unmute' | 'members' | 'openToAll' | 'leave' | 'hide';
  label: string;
  /** Имя иконки ДС Link (подмножество IconName). */
  icon?: 'bell' | 'bell-off';
  danger?: boolean;
  separatorBefore?: boolean;
}

export interface MenuConv {
  kind: string;
  pinnedAtUtc?: number | null;
  /** `left` | `archived` | `peer_disabled`. */
  readOnlyReason?: string | null;
  myRole?: string | null;
  /** Беседа заглушена самим пользователем. */
  muted?: boolean;
}

export interface MenuMember {
  userId: number;
  fullName: string;
  role?: string;
  joinedAtUtc: number;
  /** Получит роль Автора при выходе (комната «для всех», называет сервер, только Автору). */
  isSuccessor?: boolean;
  /** Вышел из комнаты «для всех»: в составе виден, но не присутствует. */
  left?: boolean;
}

/**
 * `everyoneEligible` — сам пользователь входит во «всех» (D-03). Системной записи десктопа
 * «Открыть для всех» не предлагается ни Автором, ни Администратором: сервер откажет (WR-02).
 */
export function conversationMenuItems(
  conv: MenuConv,
  isAdmin = false,
  everyoneEligible = true,
): MenuItem[] {
  const pin: MenuItem =
    conv.pinnedAtUtc != null
      ? { id: 'unpin', label: 'Открепить беседу' }
      : { id: 'pin', label: 'Закрепить беседу' };
  const items: MenuItem[] = [pin];
  if (conv.readOnlyReason !== 'left') {
    items.push(
      conv.muted === true
        ? { id: 'unmute', label: 'Включить уведомления', icon: 'bell' }
        : { id: 'mute', label: 'Отключить уведомления', icon: 'bell-off' },
    );
  }
  if (!isRoomLike(conv.kind)) return items;
  if (conv.readOnlyReason === 'left') {
    if (!isEveryone(conv.kind)) items.push({ id: 'hide', label: 'Убрать из списка' });
    return items;
  }
  items.push({ id: 'members', label: 'Участники' });
  if (conv.readOnlyReason !== 'archived') {
    if (isEveryone(conv.kind)) {
      items.push({ id: 'leave', label: 'Выйти из комнаты', separatorBefore: true });
      return items;
    }
    if (everyoneEligible && (conv.myRole === 'creator' || isAdmin)) {
      items.push({ id: 'openToAll', label: 'Открыть для всех' });
    }
    items.push({ id: 'leave', label: 'Покинуть комнату', danger: true, separatorBefore: true });
  }
  return items;
}

/**
 * ФИО, к кому перейдёт роль Автора при выходе `meId`: самый давний участник (joinedAtUtc, затем
 * userId) среди остальных, как pick_successor на сервере. null, если выходит не Автор или
 * преемника нет. Клиент не знает, отключён ли участник, поэтому это подсказка, а не гарантия.
 */
export function successorOnLeave(members: MenuMember[], meId: number | null): string | null {
  const me = members.find((m) => m.userId === meId);
  if (!me || me.role !== 'creator') return null;
  const rest = members.filter((m) => m.userId !== meId);
  if (rest.length === 0) return null;
  const next = rest.reduce((a, b) =>
    b.joinedAtUtc < a.joinedAtUtc || (b.joinedAtUtc === a.joinedAtUtc && b.userId < a.userId)
      ? b
      : a,
  );
  return next.fullName;
}

export const LEAVE_TITLE = 'Покинуть комнату?';

export function leaveConfirmText(roomTitle: string, successor: string | null): string {
  const base = `Вы перестанете получать сообщения комнаты «${roomTitle}». Вернуться можно, если вас снова пригласят.`;
  return successor ? `${base} Роль Автора перейдёт участнику: ${successor}` : base;
}

export const EVERYONE_LEAVE_TITLE = 'Выйти из комнаты?';

/** Преемника комнаты «для всех» называет сервер (D-18): дат вступления у её состава нет. */
export function everyoneSuccessor(members: MenuMember[]): string | null {
  return members.find((m) => m.isSuccessor === true)?.fullName ?? null;
}

export function everyoneLeaveConfirmText(successor: string | null): string {
  const base =
    'Комната исчезнет из списка, уведомления прекратятся. Вернуться можно в любой момент — через «Написать» или поиск по названию.';
  if (!successor) return base;
  const end = successor.endsWith('.') ? '' : '.';
  return `${base} Роль Автора перейдёт участнику: ${successor}${end}`;
}

export const OPEN_TO_ALL_TITLE = 'Открыть комнату для всех?';

export function openToAllConfirmText(roomTitle: string): string {
  return `Комнату «${roomTitle}» и всю её историю увидят все сотрудники, в том числе новые. Добавлять и исключать участников станет нельзя. Вернуть комнату в прежний вид нельзя.`;
}

/** Сколько знаков названия видно в тосте (UI-SPEC §5.4). */
const TOAST_TITLE_MAX = 40;

/** Тост выхода: длинное название обрезается по кодовым точкам, полный текст — отдельно. */
export function leftToast(roomTitle: string): { text: string; fullText: string } {
  const chars = Array.from(roomTitle);
  const shown =
    chars.length > TOAST_TITLE_MAX ? `${chars.slice(0, TOAST_TITLE_MAX - 1).join('')}…` : roomTitle;
  const wrap = (t: string) => `Вы вышли из комнаты «${t}»`;
  return { text: wrap(shown), fullText: wrap(roomTitle) };
}
