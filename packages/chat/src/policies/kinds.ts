// Различитель вида беседы (Phase 55.1, D-14, UI-SPEC §1.3). Чистый TS.
// Комната «для всех» (`everyone`) - тоже комната: сравнения вида на `room` напрямую
// молча приняли бы её за диалог.

/** Комната: обычная или «для всех». */
export function isRoomLike(kind: string): boolean {
  return kind === 'room' || kind === 'everyone';
}

/** Комната «для всех»: состав вычисляется правилом доступа, а не списком. */
export function isEveryone(kind: string): boolean {
  return kind === 'everyone';
}

/** Чат заявки: не комната и не диалог, в списке бесед его нет (Phase 56). */
export function isRequest(kind: string): boolean {
  return kind === 'request';
}
