// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Режим правки своего сообщения (Фаза 50, MOP-01, D-01..D-04). Живёт в памяти: правка не
// переживает перезагрузку. Тело правки и чипы файлов ведутся отдельно от черновика беседы
// (черновик нового сообщения не трогается и возвращается после выхода из режима).
//
// Файлы: вложения самого сообщения показываются готовыми чипами; добавленные при правке грузятся
// в im_draft беседы и записываются в `uploaded`: при отмене они удаляются на сервере (T-50-28),
// при сохранении сервер забирает их к сообщению (im_edit берёт итоговый набор из документа).
import { chatRejectLine } from '@trackly/attachments/rejectText';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import { checkAddFiles } from '../policies/attachmentLimits';
import { buildSendWire, dropAttachmentBlocks, isWireBody } from '../policies/draftDoc';
import { EDIT_ERROR_TEXT, editErrorText, isEditable } from '../policies/editPolicy';
import { isUnauthorized } from '../policies/sendPolicy';
import { showChatToast } from '../toast.svelte';
import type { DraftFileChip, ImMessage } from '../types';
import { clearEditReserve, releaseForEdit, reserveForEdit } from './editReserve';
import { ingestUpdate } from './messages.svelte';

const PARENT_KIND = 'im_draft';

/** Сетевой слой вложений грузится лениво: лента сообщений импортирует стор правки статически. */
const loadApi = () => import('@trackly/attachments/api');
/** Пределы размера, байт; 0 — неизвестен (решает сервер). */
let limits = { maxBytes: 0, maxVideoBytes: 0 };
const MAX_PARALLEL = 3;

export const chatEdit = $state({
  conversationId: null as number | null,
  messageId: null as number | null,
  /** Текущее тело правки: обёртка документа либо простой текст прежнего сообщения. */
  body: '',
  /** Чипы файлов правки (вложения сообщения и добавленные), отдельно от черновика беседы. */
  files: [] as DraftFileChip[],
  /** id файлов, с которыми сообщение вошло в правку; уже удалённые (`deleted`) не в счёт. */
  sourceFileIds: [] as number[],
  saving: false,
});

let token = 0;
let seq = 0;
/** id файлов, загруженных только для правки: при отмене удаляются на сервере. */
const uploaded = new Set<number>();
/**
 * id файлов, ушедших с im_edit, ответа на который ещё нет (ревью 50, C-CR-02). Сервер мог уже
 * привязать их к сообщению: отмена правки их не удаляет, судьбу решает ответ saveEdit.
 */
const inFlight = new Set<number>();
const retryFiles = new Map<string, globalThis.File>();
const queue: Array<() => Promise<void>> = [];
let active = 0;

function reset(): void {
  token += 1;
  chatEdit.conversationId = null;
  chatEdit.messageId = null;
  chatEdit.body = '';
  chatEdit.files = [];
  chatEdit.sourceFileIds = [];
  chatEdit.saving = false;
  queue.length = 0;
  retryFiles.clear();
}

registerUserScopedReset(() => {
  uploaded.clear();
  inFlight.clear();
  clearEditReserve();
  limits = { maxBytes: 0, maxVideoBytes: 0 };
  reset();
});

/** Идёт ли правка в этой беседе. */
export function isEditing(conversationId: number): boolean {
  return chatEdit.messageId !== null && chatEdit.conversationId === conversationId;
}

function chipFromAttachment(a: NonNullable<ImMessage['attachments']>[number]): DraftFileChip {
  return {
    key: `msg-${a.id}`,
    attachmentId: a.id,
    name: a.name,
    size: a.size,
    mime: a.mime,
    state: 'ready',
    progress: 1,
    errorText: '',
    hasThumb: a.hasThumb,
    deleted: a.deleted === true,
  };
}

/** Войти в режим правки сообщения. Прежняя незавершённая правка отменяется. */
export function startEdit(m: ImMessage): boolean {
  if (!isEditable(m)) return false;
  if (chatEdit.messageId !== null) cancelEdit();
  token += 1;
  chatEdit.conversationId = m.conversationId;
  chatEdit.messageId = m.id;
  // Без невидимых блоков файлов: курсор встал бы после них, в отдельный пустой абзац.
  chatEdit.body = isWireBody(m.bodyJson) ? dropAttachmentBlocks(m.bodyJson) : m.bodyText;
  chatEdit.files = (m.attachments ?? []).map(chipFromAttachment);
  chatEdit.sourceFileIds = (m.attachments ?? []).filter((a) => a.deleted !== true).map((a) => a.id);
  // Администратор мог сменить пределы: каждая правка читает их заново при первом файле (IN-05).
  limits = { maxBytes: 0, maxVideoBytes: 0 };
  chatEdit.saving = false;
  return true;
}

/** В правке убран хотя бы один исходный файл сообщения (DSN-11). */
export function hasRemovedSourceFile(): boolean {
  return chatEdit.sourceFileIds.some((id) => !chatEdit.files.some((c) => c.attachmentId === id));
}

/** Правка редактора: тело правки (черновик беседы не меняется). */
export function setEditBody(body: string): void {
  if (chatEdit.messageId !== null) chatEdit.body = body;
}

/**
 * Серверное удаление файлов, загруженных только для правки (T-50-28). Файлы сохранения в полёте
 * не трогаются: их судьбу решает ответ im_edit (C-CR-02).
 */
function discardUploaded(): void {
  for (const id of uploaded) {
    if (inFlight.has(id)) continue;
    releaseForEdit(id);
    void removeOnServer(id);
  }
  uploaded.clear();
}

async function removeOnServer(id: number): Promise<void> {
  try {
    const { attachments } = await loadApi();
    await attachments.remove(id);
  } catch {
    // не удалилось: файл остался в im_draft беседы и будет виден чипом черновика
  }
}

/** Отмена правки без вопросов (Esc, крестик, удаление сообщения). Сервер не зовётся, кроме удаления файлов. */
export function cancelEdit(): void {
  if (chatEdit.messageId === null) return;
  discardUploaded();
  reset();
}

function patchChip(key: string, patch: Partial<DraftFileChip>): void {
  chatEdit.files = chatEdit.files.map((c) => (c.key === key ? { ...c, ...patch } : c));
}

function pump(): void {
  while (active < MAX_PARALLEL && queue.length > 0) {
    const job = queue.shift()!;
    active += 1;
    void job().finally(() => {
      active -= 1;
      pump();
    });
  }
}

function startUpload(conv: number, key: string, file: globalThis.File): void {
  const mine = token;
  queue.push(async () => {
    if (mine !== token) return;
    const { uploadAttachment } = await loadApi();
    const res = await uploadAttachment(PARENT_KIND, conv, file);
    if (res.attachment) {
      const id = res.attachment.id;
      // Правку отменили или чип убрали, пока файл грузился: файл не должен остаться в im_draft.
      if (mine !== token || !chatEdit.files.some((c) => c.key === key)) {
        void removeOnServer(id);
        return;
      }
      retryFiles.delete(key);
      uploaded.add(id);
      reserveForEdit(id);
      patchChip(key, {
        attachmentId: id,
        state: 'ready',
        progress: 1,
        errorText: '',
        mime: res.attachment.mime || file.type,
        hasThumb: res.attachment.hasThumbnail,
      });
      return;
    }
    if (mine !== token) return;
    patchChip(key, {
      state: 'error',
      progress: 0,
      errorText: chatRejectLine(file, res.rejectCode ?? 'network', limits),
    });
  });
  pump();
}

/** Добавить файлы в правку: те же лимиты, что у черновика (не больше 10, размер). */
export async function addEditFiles(files: globalThis.File[]): Promise<void> {
  const conv = chatEdit.conversationId;
  const mine = token;
  if (conv === null || chatEdit.messageId === null || files.length === 0) return;
  if (limits.maxBytes === 0) {
    try {
      const { fetchDraftFiles } = await import('./draftFilesApi');
      const dto = await fetchDraftFiles(conv);
      limits = { maxBytes: dto.maxSizeBytes, maxVideoBytes: dto.maxVideoBytes };
    } catch {
      // лимит неизвестен: решает сервер
    }
    if (mine !== token) return;
  }
  const { accepted, rejected } = checkAddFiles({
    existing: chatEdit.files.filter((c) => c.state === 'uploading' || c.state === 'ready').length,
    incoming: files,
    limits,
  });
  const next = [...chatEdit.files];
  for (const f of accepted) {
    seq += 1;
    const key = `edit-${seq}`;
    retryFiles.set(key, f);
    next.push({
      key,
      attachmentId: null,
      name: f.name,
      size: f.size,
      mime: f.type,
      state: 'uploading',
      progress: 0,
      errorText: '',
      hasThumb: false,
    });
    startUpload(conv, key, f);
  }
  for (const r of rejected) {
    seq += 1;
    const src = files.find((f) => f.name === r.name);
    next.push({
      key: `rej-${seq}`,
      attachmentId: null,
      name: r.name,
      size: src?.size ?? 0,
      mime: src?.type ?? '',
      state: 'error',
      progress: 0,
      errorText: r.text,
      hasThumb: false,
    });
  }
  chatEdit.files = next;
}

/** Крестик у чипа правки: вложение сообщения просто выпадает из набора, загруженное для правки удаляется. */
export function removeEditFile(key: string): void {
  const chip = chatEdit.files.find((c) => c.key === key);
  if (!chip) return;
  retryFiles.delete(key);
  chatEdit.files = chatEdit.files.filter((c) => c.key !== key);
  const id = chip.attachmentId;
  if (id !== null && uploaded.has(id)) {
    uploaded.delete(id);
    releaseForEdit(id);
    void removeOnServer(id);
  }
}

/** «Повторить» у чипа правки с ошибкой загрузки. */
export function retryEditFile(key: string): void {
  const conv = chatEdit.conversationId;
  const file = retryFiles.get(key);
  if (conv === null || !file) return;
  patchChip(key, { state: 'uploading', progress: 0, errorText: '' });
  startUpload(conv, key, file);
}

export function canRetryEdit(key: string): boolean {
  return retryFiles.has(key);
}

/** id готовых чипов правки в порядке показа. */
export function editReadyIds(): number[] {
  return chatEdit.files
    .filter((c) => c.state === 'ready' && c.attachmentId !== null)
    .map((c) => c.attachmentId as number);
}

/**
 * Сохранить правку (im_edit). Итоговый документ собирается как при отправке: блоки attachment и
 * картинки вне готовых чипов снимаются, чипы дописываются. Результат вливается в ленту
 * (ingestUpdate): цитаты ответов обновляются сразу (D-04). Ошибка: тост, режим остаётся.
 */
export async function saveEdit(): Promise<boolean> {
  const conv = chatEdit.conversationId;
  const id = chatEdit.messageId;
  if (conv === null || id === null || chatEdit.saving) return false;
  const ids = editReadyIds();
  const wire = buildSendWire(chatEdit.body, ids);
  if (!wire.ok) {
    showChatToast('error', EDIT_ERROR_TEXT);
    return false;
  }
  const mine = token;
  const sent = [...uploaded];
  for (const fid of sent) inFlight.add(fid);
  chatEdit.saving = true;
  try {
    const res = (await getChatHost().call('im_edit', {
      conversationId: conv,
      messageId: id,
      doc: wire.wire,
      // Без признака сервер не даст убрать таблицу из сообщения (старые клиенты, WR-01).
      tablesSupported: true,
    })) as ImMessage;
    // Файлы правки теперь у сообщения, даже если правку успели отменить: не удалять (C-CR-02).
    for (const fid of sent) {
      inFlight.delete(fid);
      releaseForEdit(fid);
    }
    if (mine !== token) return false;
    if (res && typeof res === 'object' && 'id' in res) ingestUpdate(res);
    for (const fid of uploaded) releaseForEdit(fid);
    uploaded.clear();
    reset();
    return true;
  } catch (e) {
    for (const fid of sent) inFlight.delete(fid);
    if (mine !== token) {
      // Правку отменили, пока шло сохранение, и оно не удалось: файлы правки брошены (T-50-28).
      for (const fid of sent) {
        releaseForEdit(fid);
        void removeOnServer(fid);
      }
      return false;
    }
    chatEdit.saving = false;
    if (isUnauthorized(e)) getChatHost().onUnauthorized?.();
    showChatToast('error', editErrorText(e));
    return false;
  }
}
