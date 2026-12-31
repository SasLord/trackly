// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Логика секции «Вложения» без разметки (Фаза 57, план 21): список с токеном, очередь загрузки,
// вставка и перетаскивание, права, действия и все тексты. Рисуют её AttachmentsBlock (Trackly) и
// LkAttachments (Link). Родитель файла запоминается, когда файл встал в очередь: смена карточки
// во время загрузки не прикладывает его к другой (T-57-21-01).
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { onWsEvent, onWsResync } from '@trackly/transport/ws';
import { attachments, downloadAttachment, loadAttachmentList, uploadAttachment } from './api';
import { currentUser } from './host';
import { rejectLine } from './rejectText';
import type { AttachmentDto, AttachmentListDto } from './types';

export type AttachmentParentKind = 'request' | 'device' | 'cartridge';
export type AttachmentGroup = 'active' | 'deleted';

/** Что предлагает окно выбора файлов карточки. Окончательно тип решает сервер. */
export const CARD_ACCEPT =
  '.jpg,.jpeg,.png,.webp,.gif,.heic,.heif,.pdf,.doc,.docx,.xls,.xlsx,.odt,.ods,.txt,.csv,.log,.zip,.7z';

export const BLOCK_TEXT = {
  attach: 'Приложить файлы',
  drop: 'Отпустите, чтобы приложить',
  loadError: 'Не удалось загрузить вложения.',
  retry: 'Повторить',
  emptyTitle: 'Файлов пока нет',
  emptyHint:
    'Перетащите файлы сюда, вставьте скриншот из буфера (Ctrl+V) или нажмите «Приложить файлы».',
  emptyPlain: 'Файлов нет',
  hideErrors: 'Скрыть',
  cancel: 'Отмена',
  deleteTitle: 'Удалить вложение?',
  deleteLabel: 'Удалить',
  purgeTitle: 'Удалить навсегда?',
  purgeLabel: 'Удалить навсегда',
};

export const headingText = (count: number): string => `Вложения${count > 0 ? ` (${count})` : ''}`;
export const deletedText = (count: number): string => `Удалённые (${count})`;
export const rejectedText = (count: number): string => `Не приложено файлов: ${count}`;

/** Текст подтверждения: тот, кто управляет удалёнными, может вернуть файл сам. */
export const deleteText = (name: string, canManageDeleted: boolean): string =>
  canManageDeleted
    ? `Файл «${name}» переместится в «Удалённые» этой карточки. Его можно будет восстановить или удалить навсегда.`
    : `Файл «${name}» исчезнет из карточки. Вернуть его сможет только администратор.`;
export const purgeText = (name: string): string =>
  `Вложение «${name}» будет удалено безвозвратно. Восстановить его из интерфейса будет нельзя.`;

export interface IntakeOwner {
  kind: () => AttachmentParentKind;
  id: () => number;
  readonly?: () => boolean;
  /** Видна ли секция и нет ли окна поверх неё: вставка и перетаскивание иначе не принимаются. */
  intakeAllowed: () => boolean;
  toast: (kind: 'success' | 'error', text: string) => void;
}

/** Чей файл и куда он идёт: запоминается, когда файл выбрали. */
interface Target {
  parentKind: AttachmentParentKind;
  parentId: number;
  /** Номер показа карточки: ответ прежней в новую не попадает. */
  view: number;
  userId: number | null;
  epoch: number;
}

interface QueueEntry {
  key: number;
  file: globalThis.File;
  target: Target;
}

/** Растёт при выходе и смене пользователя: очереди прежнего останавливаются. */
let userEpoch = 0;
registerUserScopedReset(() => {
  userEpoch += 1;
});

/** Номер есть только у заявки: у устройства и картриджа id пользователю ничего не говорит. */
const AWAY_PARENT: Record<AttachmentParentKind, (id: number) => string> = {
  request: (id) => `Заявка №${id}`,
  device: () => 'Карточка устройства',
  cartridge: () => 'Карточка картриджа',
};

function placeholder(key: number, file: globalThis.File): AttachmentDto {
  return {
    id: -key,
    originalName: file.name,
    mime: file.type,
    sizeBytes: file.size,
    hasThumbnail: false,
    viewable: false,
    missing: false,
    uploadedByName: null,
    uploadedById: null,
    createdAtUtc: 0,
    deletedByName: null,
    deletedById: null,
    deletedAtUtc: null,
    fromMessage: false,
    removedByEdit: false,
  };
}

function pad(n: number): string {
  return String(n).padStart(2, '0');
}

function screenshotName(ext: string): string {
  const d = new Date();
  return `Скриншот ${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}-${pad(d.getMinutes())}-${pad(d.getSeconds())}.${ext}`;
}

function hasFiles(e: globalThis.DragEvent): boolean {
  return Array.from(e.dataTransfer?.types ?? []).includes('Files');
}

/**
 * Состояние одной секции. Владелец зовёт `reset()` при показе карточки и при смене родителя, а
 * `start()` - при монтировании; возвращённая функция снимает подписки, а очередь доходит до конца.
 */
export function createIntakeQueue(owner: IntakeOwner) {
  let list = $state<AttachmentListDto | null>(null);
  let loading = $state(true);
  let loadError = $state(false);
  let loadToken = 0;
  let destroyed = false;
  let view = 0;

  let queue: QueueEntry[] = [];
  /** Файл, который уходит сейчас. */
  let current: QueueEntry | null = null;
  let processing = false;
  let nextKey = 1;
  let pending = $state<AttachmentDto[]>([]);
  let errors = $state<string[]>([]);
  let batchTotal = 0;
  let batchDone = 0;
  let announce = $state('');
  let dragging = $state(false);

  let viewerOpen = $state(false);
  let viewerStartId = $state<number | null>(null);
  let viewerGroup = $state<AttachmentGroup>('active');

  let confirmDelete = $state<AttachmentDto | null>(null);
  let confirmPurge = $state<AttachmentDto | null>(null);
  let busy = $state(false);
  let deletedOpen = $state(false);

  const readonly = $derived(owner.readonly?.() ?? false);
  const canAttach = $derived(!readonly && (list?.canAttach ?? false));
  const canManageDeleted = $derived(list?.canManageDeleted ?? false);
  const items = $derived(list?.items ?? []);
  const deletedItems = $derived(list?.deleted ?? []);
  const maxBytes = $derived(list?.maxSizeBytes ?? 0);
  const viewerItems = $derived(
    (viewerGroup === 'deleted' ? deletedItems : items).filter((i) => i.viewable && !i.missing),
  );

  // --- загрузка списка -------------------------------------------------

  async function load(silent: boolean): Promise<void> {
    const token = ++loadToken;
    if (!silent) {
      loading = true;
      loadError = false;
    }
    try {
      const res = await loadAttachmentList(owner.kind(), owner.id());
      if (token !== loadToken || destroyed) return;
      list = res;
      loadError = false;
    } catch {
      if (token !== loadToken || destroyed) return;
      if (!silent || list === null) loadError = true;
    } finally {
      if (token === loadToken) loading = false;
    }
  }

  /** Куда попадёт файл, выбранный сейчас. */
  function here(): Target {
    return {
      parentKind: owner.kind(),
      parentId: owner.id(),
      view,
      userId: currentUser()?.id ?? null,
      epoch: userEpoch,
    };
  }

  function sameUser(t: Target): boolean {
    return t.epoch === userEpoch && t.userId === (currentUser()?.id ?? null);
  }

  /** Карточка файла на экране: до `reset()` владелец уже может называть следующую. */
  function shown(t: Target): boolean {
    return (
      !destroyed &&
      sameUser(t) &&
      t.view === view &&
      t.parentKind === owner.kind() &&
      t.parentId === owner.id()
    );
  }

  /**
   * Показана другая карточка: всё прежнее стирается, список читается заново. Начатая очередь идёт
   * дальше; если вернулись к её карточке, оставшиеся файлы снова видны.
   */
  function reset(): void {
    view += 1;
    const mine = here();
    const left = [current, ...queue].filter(
      (e): e is QueueEntry =>
        e !== null &&
        sameUser(e.target) &&
        e.target.parentKind === mine.parentKind &&
        e.target.parentId === mine.parentId,
    );
    for (const entry of left) entry.target.view = view;
    pending = left.map((e) => placeholder(e.key, e.file));
    errors = [];
    batchTotal = left.length;
    batchDone = 0;
    announce = '';
    list = null;
    deletedOpen = false;
    viewerOpen = false;
    confirmDelete = null;
    confirmPurge = null;
    dragging = false;
    void load(false);
  }

  /** Живое обновление (D-15, D-25; ресинк D-08). */
  function start(): () => void {
    const off = onWsEvent((ev) => {
      if (
        ev.type === 'attachments_changed' &&
        ev.parentKind === owner.kind() &&
        ev.parentId === owner.id()
      ) {
        void load(true);
      }
    });
    const offResync = onWsResync(() => {
      void load(true);
    });
    return () => {
      destroyed = true;
      off();
      offResync();
    };
  }

  // --- приём файлов ----------------------------------------------------

  function enqueue(files: globalThis.File[], folderNames: string[] = []): void {
    if (destroyed) return;
    const lines: string[] = folderNames.map((n) => `«${n}» — это папка. Приложите файлы из неё.`);
    const oversized: globalThis.File[] = [];
    const target = here();
    const known = pending.length > 0;
    let accepted = 0;
    for (const file of files) {
      if (file.size === 0) {
        lines.push(rejectLine(file.name, 'empty', 0, maxBytes));
        continue;
      }
      if (maxBytes > 0 && file.size > maxBytes) {
        // Лимит прочитан при открытии карточки и мог устареть (G3): решение
        // откладывается до перечитывания списка в recheckOversized.
        oversized.push(file);
        continue;
      }
      const key = nextKey++;
      queue.push({ key, file, target });
      pending = [...pending, placeholder(key, file)];
      accepted += 1;
    }
    if (lines.length > 0) errors = [...errors, ...lines];
    if (oversized.length > 0) void recheckOversized(oversized);
    if (accepted === 0) return;
    // Впереди могут идти файлы прежней карточки: в счёт этой они не входят.
    if (!known) {
      batchTotal = 0;
      batchDone = 0;
    }
    batchTotal += accepted;
    announce = `Загружается файлов: ${batchTotal}`;
    if (!processing) void processQueue();
  }

  // Файлы, превысившие лимит из списка, проверяются заново по свежему лимиту:
  // после повышения лимита они уходят в загрузку, иначе отказ называет
  // действующее значение, а не прочитанное при открытии карточки (G3).
  async function recheckOversized(files: globalThis.File[]): Promise<void> {
    const target = here();
    await load(true);
    if (shown(target)) {
      const fits = files.filter((f) => !(maxBytes > 0 && f.size > maxBytes));
      const lines = files
        .filter((f) => maxBytes > 0 && f.size > maxBytes)
        .map((f) => rejectLine(f.name, 'too_large', f.size, maxBytes));
      if (lines.length > 0) errors = [...errors, ...lines];
      if (fits.length > 0) enqueue(fits);
      return;
    }
    const limit = await limitOf(target);
    if (!sameUser(target)) return;
    for (const file of files) {
      if (limit > 0 && file.size > limit) toastAway(target, file, 'too_large', limit);
      else queue.push({ key: nextKey++, file, target });
    }
    if (!processing) void processQueue();
  }

  /** Действующий предел чужой карточки; 0 - не узнали. */
  async function limitOf(target: Target): Promise<number> {
    try {
      return (await loadAttachmentList(target.parentKind, target.parentId)).maxSizeBytes;
    } catch {
      return 0;
    }
  }

  /** Отказ файлу карточки, которой уже нет на экране. */
  function toastAway(target: Target, file: globalThis.File, code: string, limit: number): void {
    const line = rejectLine(file.name, code, file.size, limit);
    owner.toast('error', `${AWAY_PARENT[target.parentKind](target.parentId)}: ${line}`);
  }

  /** Очередь доходит до конца и после ухода с карточки: файл остаётся за своей (WR-B3). */
  async function processQueue(): Promise<void> {
    processing = true;
    try {
      while (queue.length > 0) {
        const entry = queue.shift()!;
        const { file, target } = entry;
        if (!sameUser(target)) {
          forget();
          continue;
        }
        current = entry;
        const res = await uploadAttachment(target.parentKind, target.parentId, file);
        current = null;
        if (!sameUser(target)) {
          forget();
          continue;
        }
        const code = res.attachment === null ? (res.rejectCode ?? 'network') : res.rejectCode;
        if (!shown(target)) {
          if (code === null) continue;
          const limit = code === 'too_large' ? await limitOf(target) : 0;
          if (sameUser(target)) toastAway(target, file, code, limit);
          continue;
        }
        pending = pending.filter((p) => p.id !== -entry.key);
        if (code === null) {
          batchDone += 1;
          await load(true);
          continue;
        }
        // Отказ по размеру пришёл от сервера: лимит в списке устарел, его
        // нужно перечитать до того, как он попадёт в текст отказа (G3).
        if (code === 'too_large') await load(true);
        if (!sameUser(target)) continue;
        if (shown(target)) errors = [...errors, rejectLine(file.name, code, file.size, maxBytes)];
        else toastAway(target, file, code, code === 'too_large' ? await limitOf(target) : 0);
      }
    } finally {
      processing = false;
      current = null;
      if (!destroyed && batchTotal > 0) {
        announce = `Загружено файлов: ${batchDone} из ${batchTotal}`;
        await load(true);
      }
    }
  }

  /** Файлы прежнего пользователя: ни загрузки, ни следа на экране. */
  function forget(): void {
    pending = [];
    batchTotal = 0;
    batchDone = 0;
    announce = '';
  }

  function intakeAllowed(): boolean {
    return canAttach && owner.intakeAllowed();
  }

  function handlePaste(e: globalThis.ClipboardEvent): void {
    const target = e.target as HTMLElement | null;
    if (target) {
      if (target.closest('input, textarea, [contenteditable]') || target.isContentEditable) {
        return;
      }
    }
    if (!intakeAllowed()) return;
    const raw: globalThis.File[] = [];
    for (const it of Array.from(e.clipboardData?.items ?? [])) {
      if (it.kind !== 'file') continue;
      const f = it.getAsFile();
      if (f) raw.push(f);
    }
    if (raw.length === 0) return;
    e.preventDefault();
    const files = raw.map((f) => {
      if (f.type.startsWith('image/') && (f.name === '' || /^image\.[a-z0-9]+$/i.test(f.name))) {
        const ext = f.type.split('/')[1]?.replace('jpeg', 'jpg') || 'png';
        return new globalThis.File([f], screenshotName(ext), { type: f.type });
      }
      return f;
    });
    enqueue(files);
  }

  function handleDragOver(e: globalThis.DragEvent): void {
    if (!hasFiles(e) || !intakeAllowed()) return;
    e.preventDefault();
    dragging = true;
  }

  function handleDragLeave(e: globalThis.DragEvent): void {
    const next = e.relatedTarget as Node | null;
    if (next && (e.currentTarget as HTMLElement).contains(next)) return;
    dragging = false;
  }

  function handleDrop(e: globalThis.DragEvent): void {
    if (!hasFiles(e)) return;
    e.preventDefault();
    dragging = false;
    if (!intakeAllowed()) return;
    const files: globalThis.File[] = [];
    const folders: string[] = [];
    for (const it of Array.from(e.dataTransfer?.items ?? [])) {
      if (it.kind !== 'file') continue;
      const entry = typeof it.webkitGetAsEntry === 'function' ? it.webkitGetAsEntry() : null;
      if (entry?.isDirectory) {
        folders.push(entry.name);
        continue;
      }
      const f = it.getAsFile();
      if (f) files.push(f);
    }
    enqueue(files, folders);
  }

  function handlePicked(e: Event): void {
    const input = e.currentTarget as globalThis.HTMLInputElement;
    const files = Array.from(input.files ?? []);
    input.value = '';
    if (files.length > 0 && canAttach) enqueue(files);
  }

  // --- просмотр и скачивание -------------------------------------------

  function openViewer(item: AttachmentDto, group: AttachmentGroup): void {
    viewerGroup = group;
    viewerStartId = item.id;
    viewerOpen = true;
  }

  /** Открыть вложение по id из истории карточки: просмотр или скачивание. */
  function open(attachmentId: number): void {
    const active = items.find((i) => i.id === attachmentId);
    const deleted = active ? undefined : deletedItems.find((i) => i.id === attachmentId);
    const item = active ?? deleted;
    if (!item) return;
    if (item.viewable && !item.missing) {
      openViewer(item, active ? 'active' : 'deleted');
    } else if (!item.missing) {
      void download(item);
    }
  }

  async function download(item: AttachmentDto): Promise<void> {
    try {
      await downloadAttachment(item);
    } catch {
      owner.toast('error', 'Не удалось скачать файл. Попробуйте ещё раз.');
    }
  }

  // --- удаление / восстановление ---------------------------------------

  function canDeleteItem(item: AttachmentDto): boolean {
    if (readonly || !list) return false;
    if (list.canDeleteAny) return true;
    return item.uploadedById !== null && item.uploadedById === currentUser()?.id;
  }

  async function doDelete(): Promise<void> {
    const item = confirmDelete;
    if (!item || !canDeleteItem(item) || busy) return;
    busy = true;
    try {
      await attachments.remove(item.id);
      confirmDelete = null;
      owner.toast('success', `Вложение «${item.originalName}» удалено`);
      await load(true);
    } catch {
      owner.toast('error', 'Не удалось удалить вложение. Попробуйте ещё раз.');
    } finally {
      busy = false;
    }
  }

  async function doRestore(item: AttachmentDto): Promise<void> {
    if (!canManageDeleted) return;
    try {
      await attachments.restore(item.id);
      owner.toast('success', `Вложение «${item.originalName}» восстановлено`);
      await load(true);
    } catch {
      owner.toast('error', 'Не удалось восстановить вложение. Попробуйте ещё раз.');
    }
  }

  async function doPurge(): Promise<void> {
    const item = confirmPurge;
    if (!item || !canManageDeleted || busy) return;
    busy = true;
    try {
      await attachments.purge(item.id);
      confirmPurge = null;
      owner.toast('success', `Вложение «${item.originalName}» удалено навсегда`);
      await load(true);
    } catch {
      owner.toast('error', 'Не удалось удалить вложение навсегда. Попробуйте ещё раз.');
    } finally {
      busy = false;
    }
  }

  return {
    get list() {
      return list;
    },
    get loading() {
      return loading;
    },
    get loadError() {
      return loadError;
    },
    get canAttach() {
      return canAttach;
    },
    get canManageDeleted() {
      return canManageDeleted;
    },
    get items() {
      return items;
    },
    get deletedItems() {
      return deletedItems;
    },
    /** Файлы в очереди и в пути, в виде плиток. */
    get pending() {
      return pending;
    },
    get errors() {
      return errors;
    },
    hideErrors: () => (errors = []),
    get announce() {
      return announce;
    },
    get dragging() {
      return dragging;
    },
    get deletedOpen() {
      return deletedOpen;
    },
    toggleDeleted: () => (deletedOpen = !deletedOpen),
    get viewerOpen() {
      return viewerOpen;
    },
    get viewerStartId() {
      return viewerStartId;
    },
    get viewerItems() {
      return viewerItems;
    },
    closeViewer: () => (viewerOpen = false),
    get confirmDelete() {
      return confirmDelete;
    },
    set confirmDelete(item) {
      confirmDelete = item;
    },
    get confirmPurge() {
      return confirmPurge;
    },
    set confirmPurge(item) {
      confirmPurge = item;
    },
    get busy() {
      return busy;
    },
    load,
    reset,
    start,
    enqueue,
    handlePaste,
    handleDragOver,
    handleDragLeave,
    handleDrop,
    handlePicked,
    openViewer,
    open,
    download,
    canDeleteItem,
    doDelete,
    doRestore,
    doPurge,
  };
}
