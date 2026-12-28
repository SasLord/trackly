// Чистые функции вкладки «Удалённые сообщения» (фаза 52, план 12; ADM-03, D-04, D-09, D-14).
// Без DOM и без рантайм-импортов: модуль грузится гейтом check-chat-moderation в Node (там
// типы снимает typescript), поэтому здесь только `import type`.
import type { AttachmentDto } from '@trackly/attachments/types';
import type { DeletedRowDto, ModAttachmentDto } from './modApi';

export const PAGE_SIZE = 50;

/** Подсказка над таблицей, пока режим расследования выключен (UI-SPEC §3, O-2). */
export const SHOW_HINT = 'Текст удалённых сообщений открывается только в режиме расследования.';
export const NO_TEXT = 'Текста нет';

export interface DeletedRowView {
  key: string;
  conversation: string;
  author: string;
  deletedAtUtc: number;
  /** Вторая строка колонки «Удалено»: только если удалил администратор. */
  byAdminLine: string | null;
  attachments: number;
}

export function rowKey(r: { conversationId: number; messageId: number }): string {
  return `${r.conversationId}:${r.messageId}`;
}

export function formatDeletedRow(r: DeletedRowDto): DeletedRowView {
  return {
    key: rowKey(r),
    conversation: r.conversationTitle,
    author: r.authorName,
    deletedAtUtc: r.deletedAtUtc,
    byAdminLine: r.deletedByAdmin ? 'удалил администратор' : null,
    attachments: r.attachmentCount,
  };
}

/** Куда уходит фокус после стирания строки `idx`: следующая, иначе предыдущая, иначе поиск. */
export type FocusTarget = { kind: 'row'; key: string } | { kind: 'search' };

export function nextFocusAfterPurge(keys: readonly string[], idx: number): FocusTarget {
  if (idx < 0 || idx >= keys.length) return { kind: 'search' };
  if (idx + 1 < keys.length) return { kind: 'row', key: keys[idx + 1] };
  if (idx - 1 >= 0) return { kind: 'row', key: keys[idx - 1] };
  return { kind: 'search' };
}

export type ExpandStatus = 'loading' | 'ready' | 'error';

/** Раскрытая строка: тексты живут только здесь и только пока строка раскрыта (T-52-12-01). */
export interface ExpandEntry {
  status: ExpandStatus;
  text: string;
  attachments: ModAttachmentDto[];
}

export type ExpandMap = Record<string, ExpandEntry>;

export function expandedState(map: ExpandMap, key: string): 'collapsed' | ExpandStatus {
  return map[key]?.status ?? 'collapsed';
}

export function withEntry(map: ExpandMap, key: string, entry: ExpandEntry): ExpandMap {
  return { ...map, [key]: entry };
}

/** «Скрыть»: запись и текст убираются из состояния целиком. */
export function withoutEntry(map: ExpandMap, key: string): ExpandMap {
  const next = { ...map };
  delete next[key];
  return next;
}

/** Выключение режима: все строки сворачиваются, тексты не остаются. */
export function collapseAll(): ExpandMap {
  return {};
}

export function bodyOrNull(text: string): string | null {
  return text.trim() === '' ? null : text;
}

export function attachmentLabel(a: ModAttachmentDto): string {
  return a.unavailable ? `${a.name} · Файл недоступен` : a.name;
}

/** Подпись под таблицей: число известно точно только когда загружено всё. */
export function footerText(shown: number, hasMore: boolean): string {
  return hasMore ? `Показано ${shown}` : `Показано ${shown} из ${shown}`;
}

/** Просмотр открывают картинки, PDF, аудио и видео (55.4 D-08); остальные вложения показываются строкой. */
export function isViewable(a: ModAttachmentDto): boolean {
  const m = a.mime.toLowerCase();
  return !a.unavailable && (/^(image|audio|video)\//.test(m) || m === 'application/pdf');
}

/** Вложение удалённого сообщения -> элемент для AttachmentViewer. */
export function toViewerItem(a: ModAttachmentDto, deletedAtUtc: number): AttachmentDto {
  return {
    id: a.id,
    originalName: a.name,
    mime: a.mime,
    sizeBytes: a.size,
    hasThumbnail: false,
    viewable: isViewable(a),
    missing: !!a.unavailable,
    uploadedByName: null,
    uploadedById: null,
    createdAtUtc: deletedAtUtc,
    deletedByName: null,
    deletedById: null,
    deletedAtUtc,
    fromMessage: true,
  };
}
