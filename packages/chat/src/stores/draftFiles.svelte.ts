// .svelte.ts extension REQUIRED — руны.
//
// Фаза 49, план 12: файлы черновика сообщения (RTE-08, D-01..D-05). Источник правды — сервер:
// после перезагрузки и на другом ПК чипы восстанавливаются из списка вложений `im_draft`
// (владелец + беседа), браузерное хранилище не используется (D-03). Чип живёт, пока жив черновик:
// крестик удаляет вложение на сервере, отправка сообщения переносит файлы к нему (D-04).
import { attachments, uploadAttachment } from '@trackly/attachments/api';
import { chatRejectLine } from '@trackly/attachments/rejectText';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { checkAddFiles } from '../policies/attachmentLimits';
import { fetchDraftFiles } from './draftFilesApi';
import { clearEditReserve, isReservedForEdit } from './editReserve';
import type { DraftFileChip } from '../types';
import { subscribeResync } from './realtime.svelte';

const PARENT_KIND = 'im_draft';
const MAX_PARALLEL = 3;

export const chatDraftFiles = $state({
  byConversation: {} as Record<number, DraftFileChip[]>,
  /** Лимит размера файла, байт; 0 — ещё неизвестен (решает сервер). */
  maxBytes: 0,
  /** Предел для видео (55.4 D-03); 0 — ещё неизвестен. */
  maxVideoBytes: 0,
});

let epoch = 0;
let seq = 0;
let active = 0;
let activeConversation: number | null = null;
const queue: Array<() => Promise<void>> = [];
/** Файлы, ждущие повтора после ошибки: по ключу чипа. */
const retryFiles = new Map<string, globalThis.File>();

registerUserScopedReset(() => {
  epoch += 1;
  chatDraftFiles.byConversation = {};
  chatDraftFiles.maxBytes = 0;
  chatDraftFiles.maxVideoBytes = 0;
  activeConversation = null;
  queue.length = 0;
  retryFiles.clear();
  clearEditReserve();
});

function chipsOf(conv: number): DraftFileChip[] {
  return chatDraftFiles.byConversation[conv] ?? [];
}

function setChips(conv: number, next: DraftFileChip[]): void {
  chatDraftFiles.byConversation = { ...chatDraftFiles.byConversation, [conv]: next };
}

function patchChip(conv: number, key: string, patch: Partial<DraftFileChip>): void {
  setChips(
    conv,
    chipsOf(conv).map((c) => (c.key === key ? { ...c, ...patch } : c)),
  );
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

function enqueue(job: () => Promise<void>): void {
  queue.push(job);
  pump();
}

/** Имя файла из буфера обмена (скриншот приходит как «image.png» без смысла). */
export function screenshotName(ext: string): string {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, '0');
  return `Скриншот ${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}-${pad(d.getMinutes())}-${pad(d.getSeconds())}.${ext}`;
}

function applyLimits(dto: { maxSizeBytes: number; maxVideoBytes: number }): void {
  if (dto.maxSizeBytes > 0) chatDraftFiles.maxBytes = dto.maxSizeBytes;
  if (dto.maxVideoBytes > 0) chatDraftFiles.maxVideoBytes = dto.maxVideoBytes;
}

/** Пределы приходят со списком файлов: отдельная команда предела доступна только администратору. */
async function ensureLimits(conversationId: number): Promise<void> {
  if (chatDraftFiles.maxBytes > 0 && chatDraftFiles.maxVideoBytes > 0) return;
  const mine = epoch;
  try {
    const dto = await fetchDraftFiles(conversationId);
    if (mine === epoch) applyLimits(dto);
  } catch {
    // лимит неизвестен — решает сервер
  }
}

/** Перечитать серверный список файлов черновика беседы (D-03). Загружающиеся и ошибочные чипы остаются. */
export async function loadForConversation(conversationId: number): Promise<void> {
  activeConversation = conversationId;
  await refreshDraftFiles(conversationId);
}

/**
 * Сверить чипы беседы с сервером, не меняя открытую беседу: сообщение доставила другая вкладка
 * (WR-04), и id чипов могли уже уйти к сообщению.
 */
export async function refreshDraftFiles(conversationId: number): Promise<void> {
  const mine = epoch;
  try {
    const dto = await fetchDraftFiles(conversationId);
    if (mine !== epoch) return;
    applyLimits(dto);
    const local = chipsOf(conversationId).filter((c) => c.state !== 'ready');
    const pendingIds = new Set(local.map((c) => c.attachmentId).filter((x) => x !== null));
    const ready: DraftFileChip[] = dto.items
      .filter((a) => !pendingIds.has(a.id) && !isReservedForEdit(a.id))
      .map((a) => ({
        key: `srv-${a.id}`,
        attachmentId: a.id,
        name: a.originalName,
        size: a.sizeBytes,
        mime: a.mime,
        state: 'ready' as const,
        progress: 1,
        errorText: '',
        hasThumb: a.hasThumbnail,
      }));
    setChips(conversationId, [...ready, ...local]);
  } catch {
    // сеть недоступна: оставляем то, что есть; ресинк повторит
  }
}

function startUpload(conv: number, key: string, file: globalThis.File): void {
  const mine = epoch;
  enqueue(async () => {
    if (mine !== epoch) return;
    const res = await uploadAttachment(PARENT_KIND, conv, file);
    if (mine !== epoch) return;
    if (res.attachment) {
      retryFiles.delete(key);
      // Чип убрали крестиком, пока файл грузился (WR-04): файл не должен остаться в im_draft и
      // всплыть при следующем чтении, заняв слот лимита.
      if (!chipsOf(conv).some((c) => c.key === key)) {
        void attachments.remove(res.attachment.id).catch(() => {});
        return;
      }
      patchChip(conv, key, {
        attachmentId: res.attachment.id,
        state: 'ready',
        progress: 1,
        errorText: '',
        mime: res.attachment.mime || file.type,
        hasThumb: res.attachment.hasThumbnail,
      });
      return;
    }
    patchChip(conv, key, {
      state: 'error',
      progress: 0,
      errorText: chatRejectLine(file, res.rejectCode ?? 'network', chatDraftFiles),
    });
  });
}

/** Добавить файлы: клиентская подсказка лимитов (D-01, D-02), затем загрузка не более чем по 3 сразу. */
export async function addFiles(conversationId: number, files: globalThis.File[]): Promise<void> {
  if (files.length === 0) return;
  await ensureLimits(conversationId);
  const { accepted, rejected } = checkAddFiles({
    // Слоты лимита занимают только живые файлы: чипы с ошибкой не загружены (WR-04).
    existing: chipsOf(conversationId).filter((c) => c.state === 'uploading' || c.state === 'ready')
      .length,
    incoming: files,
    limits: chatDraftFiles,
  });
  const next = [...chipsOf(conversationId)];
  for (const f of accepted) {
    seq += 1;
    const key = `loc-${seq}`;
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
    startUpload(conversationId, key, f);
  }
  // Отклонённые клиентом показываются чипом с ошибкой (D-01); «Повторить» им не нужен.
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
  setChips(conversationId, next);
}

/** Крестик: серверное удаление вложения (D-04) и уход чипа. Ошибочные и загружающиеся чипы просто уходят. */
export async function remove(conversationId: number, key: string): Promise<void> {
  const chip = chipsOf(conversationId).find((c) => c.key === key);
  if (!chip) return;
  retryFiles.delete(key);
  setChips(
    conversationId,
    chipsOf(conversationId).filter((c) => c.key !== key),
  );
  if (chip.attachmentId !== null) {
    try {
      await attachments.remove(chip.attachmentId);
    } catch {
      // не удалилось: серверный список вернёт чип при следующем чтении
      await loadForConversation(conversationId);
    }
  }
}

/** «Повторить» у чипа с ошибкой загрузки. */
export function retry(conversationId: number, key: string): void {
  const file = retryFiles.get(key);
  if (!file) return;
  patchChip(conversationId, key, { state: 'uploading', progress: 0, errorText: '' });
  startUpload(conversationId, key, file);
}

/** id готовых чипов в порядке загрузки (для toWireDoc / отправки). */
export function readyIds(conversationId: number): number[] {
  return chipsOf(conversationId)
    .filter((c) => c.state === 'ready' && c.attachmentId !== null)
    .map((c) => c.attachmentId as number);
}

/**
 * После успешной отправки файлы уже у сообщения: их чипы снимаются локально, без серверного
 * удаления. Только `sentIds` — файлы, добавленные после нажатия «Отправить», в сообщение не
 * вошли и остаются в черновике (WR-04).
 */
export function clearAfterSend(conversationId: number, sentIds: readonly number[]): void {
  const sent = new Set(sentIds);
  setChips(
    conversationId,
    chipsOf(conversationId).filter((c) => c.attachmentId === null || !sent.has(c.attachmentId)),
  );
}

/**
 * В беседу больше нельзя писать: чипы снимаются здесь, на сервере файлы стирает само закрытие.
 * Загрузка, которая ещё идёт, без чипа сама удалит свой файл.
 */
export function dropDraftFiles(conversationId: number): void {
  for (const c of chipsOf(conversationId)) retryFiles.delete(c.key);
  setChips(conversationId, []);
}

/** Подписка на ресинк: перечитать файлы открытой беседы. Вызывает монтирующий компонент/стор. */
export function startChatDraftFiles(): () => void {
  const off = subscribeResync(() => {
    if (activeConversation !== null) void loadForConversation(activeConversation);
  });
  return off;
}

/** Можно ли повторить загрузку чипа (файл ещё в памяти; отклонённые клиентом повторять нечем). */
export function canRetry(key: string): boolean {
  return retryFiles.has(key);
}
