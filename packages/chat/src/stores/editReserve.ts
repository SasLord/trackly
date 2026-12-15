// Файлы, загруженные для правки сообщения (Фаза 50, D-02): лежат в im_draft на сервере, но чипы
// черновика нового сообщения их не показывают, пока правка не сохранена или не отменена.
// Отдельный лёгкий модуль без зависимостей: стор правки грузит сетевой слой вложений лениво,
// чтобы лента сообщений не тянула его статически.

const reserved = new Set<number>();

export function reserveForEdit(attachmentId: number): void {
  reserved.add(attachmentId);
}

export function releaseForEdit(attachmentId: number): void {
  reserved.delete(attachmentId);
}

export function isReservedForEdit(attachmentId: number): boolean {
  return reserved.has(attachmentId);
}

export function clearEditReserve(): void {
  reserved.clear();
}
