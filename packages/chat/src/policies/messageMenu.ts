// Пункты контекстного меню сообщения (UI-SPEC §7.9, MOP-04, D-11, D-16).
// Чистая функция: меню только удобство, права проверяет сервер. Реакции (облачко) — не пункты.
import { isEditable } from './editPolicy';
import { canReply } from './replyPolicy';

export type MessageMenuId =
  | 'reply'
  | 'forward'
  | 'copy'
  | 'pin'
  | 'unpin'
  | 'info'
  | 'edit'
  | 'delete';

export interface MessageMenuItem {
  id: MessageMenuId;
  label: string;
  danger?: boolean;
  separatorBefore?: boolean;
}

export interface MessageMenuCtx {
  isOwn: boolean;
  kind: string;
  deleted: boolean;
  pending: boolean;
  /** Беседа только для чтения (архив, отключённый собеседник, вышедший): D-11. */
  readOnly: boolean;
  /** Вправе ли закреплять: Автор комнаты, администратор, участник диалога (D-16). */
  canPin: boolean;
  pinned: boolean;
  /** У сообщения есть текст (для «Копировать текст»). */
  hasText: boolean;
  /** Пересланная копия: удалить можно, править нельзя (D-33). */
  forwarded?: boolean;
}

export function messageMenuItems(ctx: MessageMenuCtx): MessageMenuItem[] {
  if (ctx.deleted || ctx.pending || ctx.kind === 'system' || ctx.kind === 'deleted') return [];
  const items: MessageMenuItem[] = [];
  if (!ctx.readOnly && canReply({ kind: ctx.kind, pending: ctx.pending, deleted: ctx.deleted })) {
    items.push({ id: 'reply', label: 'Ответить' });
  }
  items.push({ id: 'forward', label: 'Переслать' });
  if (ctx.hasText) items.push({ id: 'copy', label: 'Копировать текст' });
  if (!ctx.readOnly && ctx.canPin) {
    items.push(
      ctx.pinned ? { id: 'unpin', label: 'Открепить' } : { id: 'pin', label: 'Закрепить' },
    );
  }
  items.push({ id: 'info', label: 'Информация', separatorBefore: true });
  if (!ctx.readOnly && ctx.isOwn) {
    if (
      isEditable({
        id: 0,
        kind: ctx.kind,
        isOwn: ctx.isOwn,
        deleted: ctx.deleted,
        pending: ctx.pending,
        forwardedFrom: ctx.forwarded === true ? true : null,
      })
    ) {
      items.push({ id: 'edit', label: 'Изменить', separatorBefore: true });
    }
    items.push({ id: 'delete', label: 'Удалить', danger: true, separatorBefore: true });
  }
  return items;
}
