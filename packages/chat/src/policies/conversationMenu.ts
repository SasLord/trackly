// Пункты меню беседы «⋯» (UI-SPEC §6.4.1, D-14) и текст подтверждения выхода (§13).
// Чистые функции: права отражаются составом пунктов, сервер всё равно проверяет сам.
// «Отключить / Включить уведомления» стоит сразу после закрепления (Фаза 51, D-01/D-02); у вышедшего его нет.

import { isRoomLike } from './kinds';

export interface MenuItem {
  id: 'pin' | 'unpin' | 'mute' | 'unmute' | 'members' | 'leave' | 'hide';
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
}

export function conversationMenuItems(conv: MenuConv): MenuItem[] {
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
    items.push({ id: 'hide', label: 'Убрать из списка' });
    return items;
  }
  items.push({ id: 'members', label: 'Участники' });
  if (conv.readOnlyReason !== 'archived') {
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
