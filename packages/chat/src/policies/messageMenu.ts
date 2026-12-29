// Пункты контекстного меню сообщения (UI-SPEC §7.9, MOP-04, D-11, D-16).
// Чистая функция: меню только удобство, права проверяет сервер. Реакции (облачко) — не пункты.
import { isEditable } from './editPolicy';
import { canReply } from './replyPolicy';

export type MessageMenuId =
  | 'reply'
  | 'forward'
  | 'copy'
  | 'copyTable'
  | 'pin'
  | 'unpin'
  | 'info'
  | 'history'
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
  /** Меню открыто правым щелчком по таблице сообщения (для «Копировать таблицу»). */
  hasTable?: boolean;
  /** Пересланная копия: удалить можно, править нельзя (D-33). */
  forwarded?: boolean;
  /** Проводное тело сообщения: с неизвестным узлом «Изменить» нет (RTE-16). */
  bodyJson?: string;
  /**
   * Чужая лента режима расследования (Фаза 52, D-12): отдельный состав меню. Без признака
   * состав прежний, «Истории правок» в обычной ленте нет даже при включённом режиме.
   */
  foreign?: boolean;
  /** Сообщение правилось (для «История правок» в чужой ленте). */
  edited?: boolean;
  /** Есть ли у хоста пересылка; false убирает «Переслать» (Фаза 56, D-15). По умолчанию есть. */
  canForward?: boolean;
  /** Автора больше нет: такое сообщение не правит и не удаляет никто (Фаза 56, D-28). */
  authorless?: boolean;
}

/**
 * Меню чужой ленты (UI-SPEC §5.5, D-12): «Ответить», «Переслать», «Закрепить», «Изменить» нет вовсе,
 * не отключены. Обычное: копировать, информация, история правок (только изменённое), удалить.
 * Удалённое: копировать и история правок. Системная строка и неотправленное: меню нет.
 */
function foreignMenuItems(ctx: MessageMenuCtx): MessageMenuItem[] {
  if (ctx.pending || ctx.kind === 'system' || ctx.kind === 'deleted') return [];
  const out: MessageMenuItem[] = [];
  if (ctx.hasText) out.push({ id: 'copy', label: 'Копировать текст' });
  if (ctx.hasTable) out.push({ id: 'copyTable', label: 'Копировать таблицу' });
  if (ctx.deleted) {
    if (ctx.edited === true) out.push({ id: 'history', label: 'История правок' });
    return out;
  }
  out.push({ id: 'info', label: 'Информация', separatorBefore: out.length > 0 });
  if (ctx.edited === true) out.push({ id: 'history', label: 'История правок' });
  out.push({ id: 'delete', danger: true, label: 'Удалить', separatorBefore: true });
  return out;
}

/**
 * Актуальная версия сообщения для открытого меню или облачка реакций (ревью 50, C-WR-05): по id
 * из текущей группы, а не снимок на момент открытия. Удалённое или пропавшее — null: меню
 * закрывается, а не предлагает действия, на которые сервер ответит отказом.
 */
export function liveMessage<T extends { id: number; deleted?: boolean }>(
  messages: readonly T[],
  id: number,
): T | null {
  const m = messages.find((x) => x.id === id);
  return m && m.deleted !== true ? m : null;
}

export function messageMenuItems(ctx: MessageMenuCtx): MessageMenuItem[] {
  if (ctx.foreign === true) return foreignMenuItems(ctx);
  if (ctx.deleted || ctx.pending || ctx.kind === 'system' || ctx.kind === 'deleted') return [];
  const items: MessageMenuItem[] = [];
  if (!ctx.readOnly && canReply({ kind: ctx.kind, pending: ctx.pending, deleted: ctx.deleted })) {
    items.push({ id: 'reply', label: 'Ответить' });
  }
  if (ctx.canForward !== false) items.push({ id: 'forward', label: 'Переслать' });
  if (ctx.hasText) items.push({ id: 'copy', label: 'Копировать текст' });
  if (ctx.hasTable) items.push({ id: 'copyTable', label: 'Копировать таблицу' });
  if (!ctx.readOnly && ctx.canPin) {
    items.push(
      ctx.pinned ? { id: 'unpin', label: 'Открепить' } : { id: 'pin', label: 'Закрепить' },
    );
  }
  items.push({ id: 'info', label: 'Информация', separatorBefore: true });
  if (!ctx.readOnly && ctx.isOwn && ctx.authorless !== true) {
    if (
      isEditable({
        id: 0,
        kind: ctx.kind,
        isOwn: ctx.isOwn,
        deleted: ctx.deleted,
        pending: ctx.pending,
        forwardedFrom: ctx.forwarded === true ? true : null,
        bodyJson: ctx.bodyJson,
      })
    ) {
      items.push({ id: 'edit', label: 'Изменить', separatorBefore: true });
    }
    items.push({ id: 'delete', label: 'Удалить', danger: true, separatorBefore: true });
  }
  return items;
}
