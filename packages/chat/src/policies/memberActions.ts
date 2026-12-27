// Что доступно вызывающему в панели «Участники» (UI-SPEC §6.4.2, D-14) и тексты подтверждений
// (§13). Чистые функции: клиент лишь не предлагает недоступное, права проверяет сервер.
// В комнате «для всех» добавлять и исключать нельзя никому (Phase 55.1, D-06, D-07).
import { isEveryone } from './kinds';

export type MemberAction = 'remove' | 'makeAuthor';

export interface ActionConv {
  kind?: string;
  /** `left` | `archived` | `peer_disabled`. */
  readOnlyReason?: string | null;
  readOnly?: boolean;
  archived?: boolean;
}

export interface ActionMember {
  userId: number;
  fullName: string;
  /** `creator` | `member`. */
  role?: string;
  /** Вышел из комнаты «для всех». */
  left?: boolean;
}

export interface MemberRow {
  userId: number;
  fullName: string;
  /** Бейдж «Автор» (нейтральный). */
  isAuthor: boolean;
  /** Метка «Вы». */
  isMe: boolean;
  actions: MemberAction[];
  /** Только у вышедшего: строка погашена, действий нет. */
  left?: boolean;
}

export interface MemberView {
  canAdd: boolean;
  rows: MemberRow[];
}

export function memberActions(
  conv: ActionConv,
  members: ActionMember[],
  meId: number | null,
): MemberView {
  const frozen = !!conv.readOnly || !!conv.archived || !!conv.readOnlyReason;
  const me = members.find((m) => m.userId === meId);
  const iAmAuthor = !frozen && !!me && me.role === 'creator';
  const everyone = isEveryone(conv.kind ?? '');
  const authorActions = everyone
    ? (['makeAuthor'] as MemberAction[])
    : (['remove', 'makeAuthor'] as MemberAction[]);
  const rows = members.map((m): MemberRow => {
    const isMe = m.userId === meId;
    return {
      userId: m.userId,
      fullName: m.fullName,
      isAuthor: m.role === 'creator',
      isMe,
      // Вышедшему роль не передать: сервер откажет.
      actions: iAmAuthor && !isMe && !m.left ? authorActions : [],
      ...(m.left ? { left: true } : {}),
    };
  });
  return { canAdd: iAmAuthor && !everyone, rows };
}

export interface ConfirmTexts {
  title: string;
  text: string;
  confirmLabel: string;
}

/** Имя + конец предложения: у «Петров П.П.» точка уже есть. */
function sentenceEnd(name: string): string {
  return name.endsWith('.') ? name : `${name}.`;
}

export function removeConfirm(memberName: string): ConfirmTexts {
  return {
    title: 'Исключить из комнаты?',
    text: `Участник: ${sentenceEnd(memberName)} Он перестанет получать сообщения комнаты. Вернуть его сможет Автор.`,
    confirmLabel: 'Исключить',
  };
}

export function transferConfirm(memberName: string): ConfirmTexts {
  return {
    title: 'Сделать Автором?',
    text: `Роль Автора перейдёт участнику: ${sentenceEnd(memberName)} Вы останетесь участником комнаты.`,
    confirmLabel: 'Сделать Автором',
  };
}

/** Подписи пунктов меню ⋯ в строке участника. */
export const ACTION_LABELS: Record<MemberAction, string> = {
  remove: 'Исключить из комнаты',
  makeAuthor: 'Сделать Автором',
};
