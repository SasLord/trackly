// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Черновики бесед. Источник истины — сервер (im_draft_put / im_draft_list, D-01): запись уходит
// через 500 мс после изменения. Пока сервер недоступен, текст лежит локальной копией
// (localStorage, ключ по пользователю, D-03) и уходит при ресинке. Конфликт двух мест —
// «последний писавший» (D-02): сигнал scope=draft обновляет только serverDrafts (превью в
// сайдбаре), в редактор открытой беседы чужая версия не вталкивается. Индикации сохранения в
// редакторе нет (D-04): состояния «сохраняется» наружу не отдаётся.
//
// Порядок по беседе: put, flush и отправка идут по одной цепочке (queue). Метки stamp растут
// монотонно; отправка ставит clearedAt, и всё, что старше метки, отбрасывается — put,
// ушедший до отправки, не воскрешает черновик, который стёр im_send.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import { pickInitial, restoreText, type DraftEntry } from '../policies/draftMerge';
import { draftKey, getStorage, noteUser, purgeRememberedUser } from '../storage';
import type { ImDraft } from '../types';
import { onDraftSignal } from './conversations.svelte';
import { subscribeResync } from './realtime.svelte';

/** Задержка отправки черновика после последнего изменения. */
export const DRAFT_DEBOUNCE_MS = 500;

export const chatDrafts = $state({
  /** Текст в редакторе открытой беседы; сервер сюда не пишет (D-02). */
  editorValue: '',
  conversationId: null as number | null,
  /** Серверные черновики: превью «Черновик:» в сайдбаре. */
  serverDrafts: {} as Record<number, DraftEntry>,
  loaded: false,
});

interface LocalEntry extends DraftEntry {
  stamp: number;
}

let clock = 0;
let session = 0;
let listToken = 0;
let openToken = 0;
/** Локальные копии текущего пользователя (зеркало хранилища). */
let local = new Map<number, LocalEntry>();
let hydratedFor: number | null = null;
const timers = new Map<number, ReturnType<typeof setTimeout>>();
/** Последний набранный текст беседы, ещё не ушедший на сервер. */
const latest = new Map<number, { text: string; stamp: number }>();
const clearedAt = new Map<number, number>();
const tails = new Map<number, Promise<void>>();
/** Последнее подтверждённое сервером тело беседы (повтор того же текста не отправляется). */
const putBody = new Map<number, string>();
let started = 0;
let offs: Array<() => void> = [];

function resetState(): void {
  session += 1;
  listToken += 1;
  openToken += 1;
  for (const t of timers.values()) clearTimeout(t);
  timers.clear();
  latest.clear();
  clearedAt.clear();
  tails.clear();
  putBody.clear();
  local = new Map();
  hydratedFor = null;
  chatDrafts.editorValue = '';
  chatDrafts.conversationId = null;
  chatDrafts.serverDrafts = {};
  chatDrafts.loaded = false;
}

registerUserScopedReset(() => {
  purgeRememberedUser();
  resetState();
});

function uid(): number | null {
  const id = getChatHost().userId();
  noteUser(id);
  return id;
}

function persistLocal(): void {
  const id = uid();
  if (id === null) return;
  if (local.size === 0) {
    getStorage().remove(draftKey(id));
    return;
  }
  const obj: Record<string, DraftEntry> = {};
  for (const [c, e] of local) obj[String(c)] = { body: e.body, ts: e.ts };
  getStorage().set(draftKey(id), JSON.stringify(obj));
}

/** Читает копии из хранилища один раз на пользователя (после перезагрузки страницы). */
function hydrateLocal(): void {
  const id = uid();
  if (id === null || hydratedFor === id) return;
  hydratedFor = id;
  local = new Map();
  const raw = getStorage().get(draftKey(id));
  if (!raw) return;
  try {
    const obj = JSON.parse(raw) as Record<string, unknown>;
    for (const [k, v] of Object.entries(obj)) {
      const conv = Number(k);
      const e = v as { body?: unknown; ts?: unknown } | null;
      if (!Number.isInteger(conv) || !e || typeof e.body !== 'string' || typeof e.ts !== 'number')
        continue;
      local.set(conv, { body: e.body, ts: e.ts, stamp: ++clock });
    }
  } catch {
    // битая запись: копии нет
  }
}

function writeLocal(conv: number, body: string, stamp: number): void {
  hydrateLocal();
  local.set(conv, { body, ts: getChatHost().now(), stamp });
  persistLocal();
}

function dropLocal(conv: number, onlyStamp?: number): void {
  const e = local.get(conv);
  if (!e) return;
  if (onlyStamp !== undefined && e.stamp !== onlyStamp) return;
  local.delete(conv);
  persistLocal();
}

function isStale(conv: number, stamp: number): boolean {
  return stamp < (clearedAt.get(conv) ?? 0);
}

/** Ставит работу в цепочку беседы; ошибки наружу не идут. */
function queue(conv: number, fn: () => Promise<void>): Promise<void> {
  const prev = tails.get(conv) ?? Promise.resolve();
  const next = prev.then(fn).catch(() => {});
  tails.set(conv, next);
  return next;
}

function isDraft(d: unknown): d is ImDraft {
  return (
    !!d &&
    typeof d === 'object' &&
    typeof (d as ImDraft).conversationId === 'number' &&
    typeof (d as ImDraft).body === 'string' &&
    typeof (d as ImDraft).updatedAtUtc === 'number'
  );
}

/** Перечитывает im_draft_list. Редактор открытой беседы не трогает (D-02). */
export async function loadDrafts(): Promise<void> {
  const mine = ++listToken;
  const sess = session;
  try {
    const res = await getChatHost().call('im_draft_list', {});
    if (mine !== listToken || sess !== session) return;
    const list = (res as { drafts?: unknown } | null)?.drafts;
    if (!Array.isArray(list) || !list.every(isDraft)) return;
    const next: Record<number, DraftEntry> = {};
    for (const d of list) {
      if (d.body !== '') next[d.conversationId] = { body: d.body, ts: d.updatedAtUtc };
    }
    chatDrafts.serverDrafts = next;
    chatDrafts.loaded = true;
  } catch {
    // сервер недоступен: прежние данные остаются
  }
}

/** Открывает черновик беседы: локальная копия новее серверной — она, иначе серверная. */
export async function openDraft(conv: number): Promise<void> {
  const mine = ++openToken;
  chatDrafts.conversationId = conv;
  chatDrafts.editorValue = '';
  hydrateLocal();
  if (!chatDrafts.loaded) await loadDrafts();
  if (mine !== openToken || chatDrafts.conversationId !== conv) return;
  // Пользователь уже начал печатать, пока грузился список: его ввод важнее.
  if (chatDrafts.editorValue !== '') return;
  const typed = latest.get(conv);
  if (typed) {
    chatDrafts.editorValue = typed.text;
    return;
  }
  const e = local.get(conv);
  const loc = e ? { body: e.body, ts: e.ts } : null;
  const text = pickInitial(loc, chatDrafts.serverDrafts[conv] ?? null);
  if (chatDrafts.editorValue !== text) chatDrafts.editorValue = text;
}

/** Закрывает беседу в редакторе; отложенные отправки по ней не отменяются. */
export function closeDraft(): void {
  openToken += 1;
  chatDrafts.conversationId = null;
  chatDrafts.editorValue = '';
}

async function doPut(conv: number, body: string, stamp: number): Promise<void> {
  if (isStale(conv, stamp)) return;
  const sess = session;
  try {
    const res = await getChatHost().call('im_draft_put', {
      conversationId: conv,
      body,
      format: 'text',
    });
    if (sess !== session || isStale(conv, stamp)) return;
    const at = (res as { updatedAtUtc?: unknown } | null)?.updatedAtUtc;
    const ts = typeof at === 'number' ? at : getChatHost().now();
    putBody.set(conv, body);
    const next = { ...chatDrafts.serverDrafts };
    if (body === '') delete next[conv];
    else next[conv] = { body, ts };
    chatDrafts.serverDrafts = next;
    dropLocal(conv, stamp);
  } catch {
    // сервер недоступен: локальная копия остаётся до flushLocal
  }
}

function schedule(conv: number, text: string): void {
  const stamp = ++clock;
  latest.set(conv, { text, stamp });
  writeLocal(conv, text, stamp);
  const old = timers.get(conv);
  if (old !== undefined) clearTimeout(old);
  timers.set(
    conv,
    setTimeout(() => {
      timers.delete(conv);
      const cur = latest.get(conv);
      if (!cur || cur.stamp !== stamp) return;
      latest.delete(conv);
      void queue(conv, () => doPut(conv, cur.text, cur.stamp));
    }, DRAFT_DEBOUNCE_MS),
  );
}

/** Изменение текста редактора: отправка черновика через 500 мс после последнего ввода. */
export function setText(conv: number, text: string): void {
  if (conv === chatDrafts.conversationId && chatDrafts.editorValue !== text) {
    chatDrafts.editorValue = text;
  }
  const known = putBody.get(conv) ?? chatDrafts.serverDrafts[conv]?.body ?? '';
  const cur = latest.get(conv);
  // Тот же текст, что уже на сервере, и ничего нового в пути: слать нечего.
  if (!cur && !local.has(conv) && text === known) return;
  schedule(conv, text);
}

/** Отправляет локальные копии на сервер (ресинк, возврат сети); устаревшие стирает. */
export async function flushLocal(): Promise<void> {
  hydrateLocal();
  const convs = [...local.keys()];
  await Promise.all(
    convs.map((conv) =>
      queue(conv, async () => {
        const e = local.get(conv);
        if (!e) return;
        // Копия старше отправки или старше серверной версии с другого места — не нужна.
        const srv = chatDrafts.serverDrafts[conv];
        if (isStale(conv, e.stamp) || (srv && srv.ts > e.ts)) {
          dropLocal(conv, e.stamp);
          return;
        }
        if (timers.has(conv)) return; // свежий ввод уже в пути
        await doPut(conv, e.body, e.stamp);
      }),
    ),
  );
}

/**
 * Начало отправки. СИНХРОННО снимает текст, очищает редактор и локальную копию, отменяет таймер
 * и ставит метку отправки: повторный Enter сразу видит пустое поле. `ready` завершается, когда
 * ушедший put беседы закончился: im_send вызывается после него.
 */
export function beginSend(conv: number): { text: string; ready: Promise<void> } {
  const open = conv === chatDrafts.conversationId;
  const text = open ? chatDrafts.editorValue : (latest.get(conv)?.text ?? '');
  if (text === '') return { text: '', ready: tails.get(conv) ?? Promise.resolve() };
  if (open) chatDrafts.editorValue = '';
  const t = timers.get(conv);
  if (t !== undefined) clearTimeout(t);
  timers.delete(conv);
  latest.delete(conv);
  clearedAt.set(conv, ++clock);
  dropLocal(conv);
  return { text, ready: tails.get(conv) ?? Promise.resolve() };
}

/**
 * После успешной отправки: серверный черновик стёрт im_send, превью возвращается к последнему
 * сообщению. Набранное за время отправки сохраняется и переутверждается новым put.
 */
export function clearAfterSend(conv: number): void {
  clearedAt.set(conv, ++clock);
  const t = timers.get(conv);
  if (t !== undefined) clearTimeout(t);
  timers.delete(conv);
  latest.delete(conv);
  dropLocal(conv);
  putBody.delete(conv);
  if (conv in chatDrafts.serverDrafts) {
    const next = { ...chatDrafts.serverDrafts };
    delete next[conv];
    chatDrafts.serverDrafts = next;
  }
  const typed = conv === chatDrafts.conversationId ? chatDrafts.editorValue : '';
  if (typed !== '') schedule(conv, typed);
}

/** Текущий текст беседы в черновике (редактор открытой, иначе набранное или сохранённое). */
export function peekText(conv: number): string {
  if (conv === chatDrafts.conversationId) return chatDrafts.editorValue;
  return latest.get(conv)?.text ?? '';
}

/** Что лежит в черновике закрытой беседы: новейшая из локальной копии и серверной версии. */
function storedText(conv: number): string {
  hydrateLocal();
  const e = local.get(conv);
  return pickInitial(e ? { body: e.body, ts: e.ts } : null, chatDrafts.serverDrafts[conv] ?? null);
}

/**
 * Возврат неотправленного текста в черновик (D-12, только после перезагрузки): склейка с тем,
 * что уже есть, через перевод строки. Равные тексты не удваиваются.
 */
export function restore(conv: number, sentText: string): string {
  const cur =
    conv === chatDrafts.conversationId
      ? chatDrafts.editorValue
      : (latest.get(conv)?.text ?? storedText(conv));
  const merged = restoreText(sentText, cur);
  setText(conv, merged);
  return merged;
}

/** Текст превью «Черновик:» для беседы; null — черновика нет. */
export function draftPreviewFor(conv: number): string | null {
  if (conv === chatDrafts.conversationId && chatDrafts.editorValue.trim() !== '') {
    return chatDrafts.editorValue;
  }
  if (conv === chatDrafts.conversationId) return null;
  const typed = latest.get(conv);
  if (typed) return typed.text.trim() === '' ? null : typed.text;
  const srv = chatDrafts.serverDrafts[conv];
  if (srv && srv.body.trim() !== '') return srv.body;
  const loc = local.get(conv);
  return loc && loc.body.trim() !== '' ? loc.body : null;
}

/** Подписки на сигнал draft и ресинк (refcount); возвращает остановку. */
export function startChatDrafts(): () => void {
  started += 1;
  if (started === 1) {
    offs = [
      onDraftSignal(() => void loadDrafts()),
      subscribeResync(() => void loadDrafts().then(flushLocal)),
    ];
  }
  hydrateLocal();
  void loadDrafts().then(flushLocal);
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    started -= 1;
    if (started > 0) return;
    for (const off of offs) off();
    offs = [];
  };
}
