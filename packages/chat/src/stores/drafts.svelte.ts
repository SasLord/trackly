// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Черновики бесед. Источник истины — сервер (im_draft_put / im_draft_list, D-01): запись уходит
// через 500 мс после изменения. Пока сервер недоступен, текст лежит локальной копией
// (localStorage, ключ по пользователю, D-03) и уходит при ресинке. Конфликт двух мест —
// «последний писавший» (D-02): сигнал scope=draft обновляет только serverDrafts (превью в
// сайдбаре), в редактор открытой беседы чужая версия не вталкивается. Индикации сохранения в
// редакторе нет (D-04): состояния «сохраняется» наружу не отдаётся.
//
// Ветка вне списка бесед (Фаза 56): в im_draft_list её черновика нет, он приходит вместе с беседой
// через openDraft(conv, { server }) и applyServerDraft. Здесь чужая версия встаёт и в открытое поле,
// но только в нетронутое. Пока версия сервера неизвестна (после перезапуска или обрыва), копия такой
// ветки на сервер не уходит: при открытии расходящиеся тексты склеиваются, ни один не пропадает.
//
// Порядок по беседе: put, flush и отправка идут по одной цепочке (queue). Метки stamp растут
// монотонно; отправка ставит clearedAt, и всё, что старше метки, отбрасывается — put,
// ушедший до отправки, не воскрешает черновик, который стёр im_send.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import { bodyPlain, canonBody, isWireBody, mergeRestore } from '../policies/draftDoc';
import { isOutdated, pickInitial, type DraftEntry } from '../policies/draftMerge';
import { previewText } from '../policies/preview';
import { isGoneOrForbidden } from '../policies/sendPolicy';
import { draftKey, getStorage, noteUser, releaseUser } from '../storage';
import type { ImDraft } from '../types';
import { loadConversations, onDraftSignal } from './conversations.svelte';
import { subscribeResync } from './realtime.svelte';

/** Задержка отправки черновика после последнего изменения. */
export const DRAFT_DEBOUNCE_MS = 500;
/** Столько после своей записи ответ с другим текстом и не новее её считается прочитанным раньше. */
export const OWN_WRITE_MS = 5000;

export const chatDrafts = $state({
  /** Текст в редакторе открытой беседы; сервер сюда не пишет (D-02). */
  editorValue: '',
  conversationId: null as number | null,
  /** Серверные черновики: превью «Черновик:» в сайдбаре. */
  serverDrafts: {} as Record<number, DraftEntry>,
  loaded: false,
});

interface LocalEntry extends DraftEntry {
  base: number;
  stamp: number;
  /** Прочитана из хранилища: другая вкладка могла её уже отправить. */
  hydrated?: boolean;
}

/** Отправка в пути (или «Не отправлено»): серверный черновик с этими текстами не показывается. */
interface SendHold {
  bodies: Set<string>;
  /** На сервере, вероятно, лежит черновик уходящего текста. */
  onServer: boolean;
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
const putBody = new Map<number, { text: string; stamp: number }>();
/** Последнее тело, с которым уходил put (ответ мог не дойти, а запись — пройти). */
const attempted = new Map<number, string>();
/** Наибольшая серверная метка черновика беседы, которую мы видели. */
const seenTs = new Map<number, number>();
/** Отправки в пути: беседа -> метка beginSend -> что скрыть. */
const holds = new Map<number, Map<number, SendHold>>();
/** Беседы, где сервер отказал в черновике (403/404): больше не пишем до нового открытия. */
const blocked = new Set<number>();
/** Беседы вне im_draft_list: их черновик приносит applyServerDraft. */
const outside = new Set<number>();
/** Из них те, чья серверная версия известна: копию есть с чем сравнить. */
const fresh = new Set<number>();
/** Последняя своя запись беседы (put, отправка, стирание): когда (Date.now) и что осталось. */
const ownWrite = new Map<number, { at: number; body: string }>();
/** Серверный текст, поставленный в поле открытой беседы: пока он там же, поле не тронуто. */
let shown = '';
let started = 0;
/** Из запущенных - тех, кому нужен im_draft_list (раздел «Чат»). */
let withList = 0;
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
  attempted.clear();
  seenTs.clear();
  holds.clear();
  blocked.clear();
  outside.clear();
  fresh.clear();
  ownWrite.clear();
  shown = '';
  local = new Map();
  hydratedFor = null;
  chatDrafts.editorValue = '';
  chatDrafts.conversationId = null;
  chatDrafts.serverDrafts = {};
  chatDrafts.loaded = false;
}

registerUserScopedReset(() => {
  resetState();
  releaseUser(getChatHost().userId());
});

function uid(): number | null {
  const id = getChatHost().userId();
  noteUser(id);
  return id;
}

/** `out` - беседа вне im_draft_list. */
type StoredDrafts = Record<string, { body: string; ts: number; base?: number; out?: true }>;

function readStored(id: number): StoredDrafts {
  const out: StoredDrafts = {};
  const raw = getStorage().get(draftKey(id));
  if (!raw) return out;
  try {
    const obj = JSON.parse(raw) as Record<string, unknown>;
    for (const [k, v] of Object.entries(obj)) {
      const e = v as { body?: unknown; ts?: unknown; base?: unknown; out?: unknown } | null;
      if (!Number.isInteger(Number(k)) || !e) continue;
      if (typeof e.body !== 'string' || typeof e.ts !== 'number') continue;
      out[k] = { body: e.body, ts: e.ts };
      if (typeof e.base === 'number') out[k].base = e.base;
      if (e.out === true) out[k].out = true;
    }
  } catch {
    // битая запись: копий нет
  }
  return out;
}

// Ключ общий на все вкладки: правим в нём только свою беседу, чужие записи не затираем.
function editStored(edit: (obj: StoredDrafts) => void): void {
  const id = uid();
  if (id === null) return;
  const obj = readStored(id);
  edit(obj);
  if (Object.keys(obj).length === 0) getStorage().remove(draftKey(id));
  else getStorage().set(draftKey(id), JSON.stringify(obj));
}

/** Читает копии из хранилища один раз на пользователя (после перезагрузки страницы). */
function hydrateLocal(): void {
  const id = uid();
  if (id === null || hydratedFor === id) return;
  hydratedFor = id;
  local = new Map();
  for (const [k, e] of Object.entries(readStored(id))) {
    if (e.out) outside.add(Number(k));
    local.set(Number(k), {
      body: e.body,
      ts: e.ts,
      base: e.base ?? e.ts,
      stamp: ++clock,
      hydrated: true,
    });
  }
}

/** Беседы нет в im_draft_list: её черновик приходит только с самой беседой. */
export function isOutside(conv: number): boolean {
  return outside.has(conv);
}

/** Серверная версия беседы вне списка неизвестна: запись могла бы молча стереть чужую. */
function isWaiting(conv: number): boolean {
  return outside.has(conv) && !fresh.has(conv);
}

/** Серверная метка, поверх которой набран текст. */
function baseFor(conv: number): number {
  if (isWaiting(conv)) return local.get(conv)?.base ?? 0;
  if (chatDrafts.loaded || outside.has(conv)) return seenTs.get(conv) ?? 0;
  // Серверных версий ещё не видели: сравнивать не с чем, набранное важнее.
  return Number.MAX_SAFE_INTEGER;
}

function writeLocal(conv: number, body: string, stamp: number): void {
  hydrateLocal();
  const base = baseFor(conv);
  const e: LocalEntry = { body, ts: getChatHost().now(), base, stamp };
  local.set(conv, e);
  editStored((obj) => {
    obj[String(conv)] = { body, ts: e.ts, base, ...(outside.has(conv) ? { out: true } : {}) };
  });
}

function sameStored(a: { body: string; ts: number } | undefined, e: LocalEntry): boolean {
  return !!a && a.body === e.body && a.ts === e.ts;
}

function dropLocal(conv: number, onlyStamp?: number): void {
  const e = local.get(conv);
  if (!e) return;
  if (onlyStamp !== undefined && e.stamp !== onlyStamp) return;
  local.delete(conv);
  editStored((obj) => {
    // В хранилище могла лечь более новая копия другой вкладки.
    if (sameStored(obj[String(conv)], e)) delete obj[String(conv)];
  });
}

function cancelTimer(conv: number): void {
  const t = timers.get(conv);
  if (t !== undefined) clearTimeout(t);
  timers.delete(conv);
}

function setServerDraft(conv: number, entry: DraftEntry | null): void {
  if (entry === null && !(conv in chatDrafts.serverDrafts)) return;
  const next = { ...chatDrafts.serverDrafts };
  if (entry === null) delete next[conv];
  else next[conv] = entry;
  chatDrafts.serverDrafts = next;
}

function noteServerTs(conv: number, ts: number): void {
  seenTs.set(conv, Math.max(seenTs.get(conv) ?? 0, ts));
}

/** Текст уже уходит сообщением: показать его ещё и черновиком — значит дать отправить дважды. */
function isHeld(conv: number, body: string): boolean {
  for (const h of holds.get(conv)?.values() ?? []) if (h.bodies.has(body)) return true;
  return false;
}

function releaseHold(conv: number, stamp: number): SendHold | null {
  const m = holds.get(conv);
  const h = m?.get(stamp) ?? null;
  m?.delete(stamp);
  if (m && m.size === 0) holds.delete(conv);
  return h;
}

function isStale(conv: number, stamp: number): boolean {
  return stamp < (clearedAt.get(conv) ?? 0);
}

/** Ставит работу в цепочку беседы; ошибки наружу не идут, работа прежнего пользователя не идёт. */
function queue(conv: number, fn: () => Promise<void>): Promise<void> {
  const prev = tails.get(conv) ?? Promise.resolve();
  const sess = session;
  const next = prev.then(() => (sess === session ? fn() : undefined)).catch(() => {});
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
    // Их в ответе не бывает: отсутствие не значит, что черновика нет.
    for (const conv of outside) {
      const known = chatDrafts.serverDrafts[conv];
      if (known) next[conv] = known;
    }
    for (const d of list) {
      const conv = d.conversationId;
      if (outside.has(conv)) continue;
      noteServerTs(conv, d.updatedAtUtc);
      const e = local.get(conv);
      // Документ приходит в канонической форме сервера: порядок ключей приводится к нашему.
      const body = canonBody(d.body, d.format);
      // Наша же запись, ответ на которую не дошёл: набранное поверх неё не устарело.
      if (e && attempted.get(conv) === body) e.base = Math.max(e.base, d.updatedAtUtc);
      if (body !== '' && !isHeld(conv, body)) {
        next[conv] = { body, ts: d.updatedAtUtc };
      }
    }
    chatDrafts.serverDrafts = next;
    chatDrafts.loaded = true;
  } catch {
    // сервер недоступен: прежние данные остаются
  }
}

function noteOwnWrite(conv: number, body: string): void {
  ownWrite.set(conv, { at: Date.now(), body });
}

/** Ответ сервера прочитан раньше версии, которую мы уже знаем или только что записали сами. */
function isOldAnswer(conv: number, draft: { body: string; ts: number } | null): boolean {
  const seen = seenTs.get(conv) ?? 0;
  if (draft !== null && draft.ts < seen) return true;
  const own = ownWrite.get(conv);
  if (!own || Date.now() - own.at > OWN_WRITE_MS) return false;
  return (draft?.body ?? '') !== own.body && (draft === null || draft.ts <= seen);
}

/**
 * Серверный черновик беседы вне im_draft_list (null - его нет). В поле открытой беседы встаёт, только
 * если его не трогали: оно пусто или показывает прежний серверный текст. Набранное не теряется.
 */
export function applyServerDraft(conv: number, draft: ImDraft | null): void {
  outside.add(conv);
  hydrateLocal();
  const waited = isWaiting(conv);
  fresh.add(conv);
  const got = draft && { body: canonBody(draft.body, draft.format), ts: draft.updatedAtUtc };
  if (!isOldAnswer(conv, got)) noteServerDraft(conv, got);
  else if (!waited) return;
  if (waited) settleCopy(conv);
  if (conv !== chatDrafts.conversationId || latest.has(conv)) return;
  if (chatDrafts.editorValue !== '' && chatDrafts.editorValue !== shown) return;
  showStored(conv);
}

function noteServerDraft(conv: number, got: { body: string; ts: number } | null): void {
  if (got) {
    noteServerTs(conv, got.ts);
    const e = local.get(conv);
    // Наша же запись, ответ на которую не дошёл: набранное поверх неё не устарело.
    if (e && attempted.get(conv) === got.body) e.base = Math.max(e.base, got.ts);
  }
  setServerDraft(conv, got && got.body !== '' && !isHeld(conv, got.body) ? got : null);
}

/** Версия сервера стала известна: ждавшая копия склеивается с более новой чужой или уходит сама. */
function settleCopy(conv: number): void {
  const e = local.get(conv);
  if (!e || takenElsewhere(conv, e)) return;
  const server = chatDrafts.serverDrafts[conv] ?? null;
  if (server === null || isStale(conv, e.stamp) || !isOutdated(e, server)) {
    void flushOne(conv);
    return;
  }
  const merged = mergeRestore(e.body, server.body);
  if (merged === server.body) dropLocal(conv);
  else setText(conv, merged);
}

/** Ставит в поле сохранённое: локальная копия, если сервер её не обогнал, иначе серверная версия. */
function showStored(conv: number): void {
  const text = pickInitial(local.get(conv) ?? null, chatDrafts.serverDrafts[conv] ?? null);
  shown = text;
  if (chatDrafts.editorValue !== text) chatDrafts.editorValue = text;
}

/**
 * Открывает черновик беседы: локальная копия новее серверной — она, иначе серверная. `server` -
 * черновик, пришедший вместе с беседой (null - его нет): im_draft_list для неё не читается.
 */
export async function openDraft(
  conv: number,
  opts: { server?: ImDraft | null } = {},
): Promise<void> {
  const mine = ++openToken;
  chatDrafts.conversationId = conv;
  chatDrafts.editorValue = '';
  shown = '';
  blocked.delete(conv);
  hydrateLocal();
  if (opts.server !== undefined) applyServerDraft(conv, opts.server);
  else if (!chatDrafts.loaded) await loadDrafts();
  if (mine !== openToken || chatDrafts.conversationId !== conv) return;
  // Пользователь уже начал печатать, пока грузился список: его ввод важнее.
  if (chatDrafts.editorValue !== '') return;
  const typed = latest.get(conv);
  if (typed) {
    chatDrafts.editorValue = typed.text;
    return;
  }
  showStored(conv);
}

/**
 * Черновик больше не нужен (в беседу нельзя писать): убирается здесь, на сервер ничего не уходит -
 * там его стирает само закрытие.
 */
export function dropDraft(conv: number): void {
  clearedAt.set(conv, ++clock);
  cancelTimer(conv);
  latest.delete(conv);
  putBody.delete(conv);
  attempted.delete(conv);
  // Неотправленное, удалённое потом, не должно стирать на сервере уже стёртое.
  holds.delete(conv);
  hydrateLocal();
  dropLocal(conv);
  setServerDraft(conv, null);
  noteOwnWrite(conv, '');
  if (conv === chatDrafts.conversationId) chatDrafts.editorValue = '';
}

/** Закрывает беседу в редакторе; отложенные отправки по ней не отменяются. */
export function closeDraft(): void {
  openToken += 1;
  chatDrafts.conversationId = null;
  chatDrafts.editorValue = '';
}

async function doPut(conv: number, body: string, stamp: number): Promise<void> {
  if (isStale(conv, stamp) || blocked.has(conv)) return;
  if (isWaiting(conv)) return; // копия ждёт открытия беседы (settleCopy)
  const sess = session;
  attempted.set(conv, body);
  try {
    const res = await getChatHost().call('im_draft_put', {
      conversationId: conv,
      body,
      // Редактор пишет документ; прежний простой текст остаётся текстом, пока его не правили.
      format: isWireBody(body) ? 'doc' : 'text',
    });
    if (sess !== session) return;
    const at = (res as { updatedAtUtc?: unknown } | null)?.updatedAtUtc;
    const ts = typeof at === 'number' ? at : getChatHost().now();
    noteServerTs(conv, ts);
    if (isStale(conv, stamp)) return;
    putBody.set(conv, { text: body, stamp });
    noteOwnWrite(conv, body);
    setServerDraft(conv, body === '' ? null : { body, ts });
    dropLocal(conv, stamp);
  } catch (e) {
    if (sess !== session || !isGoneOrForbidden(e)) return; // нет связи: копия ждёт flushLocal
    // Писать в беседу больше нельзя (исключён, архив): копия не нужна, список обновит беседу.
    blocked.add(conv);
    cancelTimer(conv);
    latest.delete(conv);
    dropLocal(conv);
    if (!outside.has(conv)) void loadConversations();
  }
}

function schedule(conv: number, text: string): void {
  const stamp = ++clock;
  latest.set(conv, { text, stamp });
  writeLocal(conv, text, stamp);
  cancelTimer(conv);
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

/** Изменение документа редактора (тело — обёртка документа или ''); то же, что setText. */
export function setDoc(conv: number, body: string): void {
  setText(conv, body);
}

/** Изменение текста редактора: отправка черновика через 500 мс после последнего ввода. */
export function setText(conv: number, text: string): void {
  if (conv === chatDrafts.conversationId && chatDrafts.editorValue !== text) {
    chatDrafts.editorValue = text;
  }
  if (blocked.has(conv)) return;
  const known = putBody.get(conv)?.text ?? chatDrafts.serverDrafts[conv]?.body ?? '';
  const cur = latest.get(conv);
  // Тот же текст, что уже на сервере, и ничего нового в пути: слать нечего.
  if (!cur && !local.has(conv) && text === known) return;
  schedule(conv, text);
}

/** Копию из хранилища уже убрала или заменила другая вкладка: здесь она снимается. */
function takenElsewhere(conv: number, e: LocalEntry): boolean {
  const id = uid();
  if (!e.hydrated || id === null || sameStored(readStored(id)[String(conv)], e)) return false;
  local.delete(conv);
  return true;
}

function flushOne(conv: number): Promise<void> {
  return queue(conv, async () => {
    const e = local.get(conv);
    if (!e || isWaiting(conv) || takenElsewhere(conv, e)) return;
    // Копия старше отправки или обогнана версией с другого места — не нужна.
    if (isStale(conv, e.stamp) || isOutdated(e, chatDrafts.serverDrafts[conv] ?? null)) {
      dropLocal(conv, e.stamp);
      return;
    }
    if (timers.has(conv)) return; // свежий ввод уже в пути
    await doPut(conv, e.body, e.stamp);
  });
}

/** Отправляет локальные копии на сервер (ресинк, возврат сети); устаревшие стирает. */
export async function flushLocal(): Promise<void> {
  hydrateLocal();
  await Promise.all([...local.keys()].map(flushOne));
}

/**
 * Перечитывает список и отправляет копии. Одной ветке список не нужен, а в десктопе его и нет: уходят
 * только копии бесед вне списка, остальные без свежего списка могли бы стереть версию новее.
 */
async function refreshDrafts(): Promise<void> {
  if (withList > 0) {
    await loadDrafts();
    await flushLocal();
    return;
  }
  hydrateLocal();
  await Promise.all([...local.keys()].filter(isOutside).map(flushOne));
}

/** Связь вернулась: за время обрыва черновик ветки могли сменить с другого ПК. */
function onResync(): void {
  for (const conv of local.keys()) fresh.delete(conv);
  void refreshDrafts();
}

/**
 * Начало отправки. СИНХРОННО снимает текст, очищает редактор и локальную копию, отменяет таймер
 * и ставит метку отправки: повторный Enter сразу видит пустое поле. `ready` завершается, когда
 * ушедший put беседы закончился: im_send вызывается после него.
 */
export function beginSend(
  conv: number,
  /** Готовое к отправке тело (документ с чипами файлов); без него уходит набранное. */
  sendBody?: string,
): { text: string; ready: Promise<void>; stamp: number } {
  const open = conv === chatDrafts.conversationId;
  const text = open ? chatDrafts.editorValue : (latest.get(conv)?.text ?? '');
  const ready = tails.get(conv) ?? Promise.resolve();
  if (text === '' && sendBody === undefined) return { text: '', ready, stamp: 0 };
  if (open) chatDrafts.editorValue = '';
  cancelTimer(conv);
  latest.delete(conv);
  const stamp = ++clock;
  clearedAt.set(conv, stamp);
  dropLocal(conv);
  // Черновик на сервере сотрёт сам im_send; до того он не должен вернуться в поле рядом с
  // «Отправляется…» (сам текст уже лежит записью неотправленного).
  const known = [
    chatDrafts.serverDrafts[conv]?.body,
    putBody.get(conv)?.text,
    attempted.get(conv),
  ].filter((b): b is string => b !== undefined && b !== '');
  const byStamp = holds.get(conv) ?? new Map<number, SendHold>();
  byStamp.set(stamp, { bodies: new Set([text, ...known]), onServer: known.length > 0 });
  holds.set(conv, byStamp);
  putBody.delete(conv);
  attempted.delete(conv);
  setServerDraft(conv, null);
  return { text: sendBody ?? text, ready, stamp };
}

/** Набранное после отправки с меткой sentStamp: новейшее из неушедшего, копии и ушедшего put. */
function typedAfter(conv: number, sentStamp: number): string {
  const l = local.get(conv);
  const all = [
    latest.get(conv),
    l ? { text: l.body, stamp: l.stamp } : undefined,
    putBody.get(conv),
  ];
  let best = sentStamp;
  let text = '';
  for (const c of all) {
    if (!c || c.stamp <= best) continue;
    best = c.stamp;
    text = c.text;
  }
  return text;
}

/**
 * После успешной отправки (sentStamp — метка её beginSend): серверный черновик стёрт im_send,
 * превью возвращается к последнему сообщению. Набранное ПОСЛЕ отправки, в том числе в уже
 * закрытой беседе, сохраняется и переутверждается новым put.
 */
export function clearAfterSend(conv: number, sentStamp: number): void {
  const newer = typedAfter(conv, sentStamp);
  releaseHold(conv, sentStamp);
  clearedAt.set(conv, ++clock);
  cancelTimer(conv);
  latest.delete(conv);
  dropLocal(conv);
  putBody.delete(conv);
  noteOwnWrite(conv, '');
  setServerDraft(conv, null);
  const open = conv === chatDrafts.conversationId;
  const typed = open && chatDrafts.editorValue !== '' ? chatDrafts.editorValue : newer;
  if (typed !== '') schedule(conv, typed);
}

/**
 * Сообщение больше не уходит: удалено пользователем (discarded) или возвращено в черновик другой
 * вкладкой. Удалённое не должно всплыть черновиком: серверная копия его текста стирается.
 */
export function endSend(conv: number, sentStamp: number, discarded: boolean): void {
  const newer = typedAfter(conv, sentStamp);
  const h = releaseHold(conv, sentStamp);
  if (!discarded) {
    if (!outside.has(conv)) void loadDrafts();
    return;
  }
  const open = conv === chatDrafts.conversationId && chatDrafts.editorValue !== '';
  if (!h?.onServer || open || newer !== '' || holds.has(conv)) return;
  const stamp = ++clock;
  void queue(conv, () => doPut(conv, '', stamp));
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
  return pickInitial(e ?? null, chatDrafts.serverDrafts[conv] ?? null);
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
  const merged = mergeRestore(sentText, cur);
  setText(conv, merged);
  return merged;
}

/** Текст превью «Черновик:» для беседы; null — черновика нет. */
export function draftPreviewFor(conv: number): string | null {
  const shown = (body: string): string | null => {
    // Документ с таблицей идёт по D-15: пустая таблица даёт «Таблица», а не пустую строку.
    const t = bodyPlain(body);
    const line = isWireBody(body) ? previewText(body, t) : t;
    return line.trim() === '' ? null : line;
  };
  if (conv === chatDrafts.conversationId) return shown(chatDrafts.editorValue);
  const typed = latest.get(conv);
  if (typed) return shown(typed.text);
  const srv = chatDrafts.serverDrafts[conv];
  if (srv && srv.body.trim() !== '') return shown(srv.body);
  const loc = local.get(conv);
  return loc && loc.body.trim() !== '' ? shown(loc.body) : null;
}

/**
 * Подписки на сигнал draft и ресинк (refcount); возвращает остановку. `list: false` - ветка вне списка
 * бесед: im_draft_list не читается.
 */
export function startChatDrafts({ list = true }: { list?: boolean } = {}): () => void {
  started += 1;
  if (list) withList += 1;
  if (started === 1) {
    offs = [onDraftSignal(() => void (withList > 0 && loadDrafts())), subscribeResync(onResync)];
  }
  hydrateLocal();
  void refreshDrafts();
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    started -= 1;
    if (list) withList -= 1;
    if (started > 0) return;
    for (const off of offs) off();
    offs = [];
  };
}
