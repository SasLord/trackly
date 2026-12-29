// Подпись автора сообщения (Phase 56, D-28). Чистый TS.

/** Сообщение, у автора которого больше нет учётной записи. */
export const DELETED_AUTHOR_TEXT = 'Пользователь удалён';

/** ФИО автора; у сообщения без автора - «Пользователь удалён». Неизвестное имя остаётся пустым. */
export function authorLabel(m: {
  authorUserId?: number | null;
  authorFullName?: string | null;
}): string {
  return m.authorUserId === null ? DELETED_AUTHOR_TEXT : (m.authorFullName ?? '');
}
