// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Версии фото и право менять своё (Фаза 55.3, AVA-02, AVA-03): начальное состояние - POST
// avatar_snapshot, дальше события avatar_changed и avatar_policy_changed. Подписка идёт прямо на
// @trackly/transport/ws: realtime чата пропускает только im_*. Соединение открывает приложение.
//
// Событие меняет запись, только если его `rev` больше. Снимок заменяет всё, даже если его `rev`
// меньше: после восстановления базы из копии счётчик на сервере идёт назад. Перевешивают снимок
// только изменения, пришедшие, пока он был в пути. Стёртое фото хранится записью с `version: null`: без её `rev` опоздавшее событие его воскресило бы.
//
// Обрыв связи фото не убирает (UI-SPEC §10): прежние видны до ответа снимка после ресинка.
import type { AvatarUrls } from '@trackly/link-design/avatarSource';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { onWsEvent, onWsResync, type WsEvent } from '@trackly/transport/ws';
import { getAvatarHost } from '../avatar/host';
import { getChatHost } from '../host';

/** Паузы повтора снимка после отказа; дальше последней не растут. */
const SNAPSHOT_RETRY_MS = [2000, 5000, 15_000];
/** До ответа сервера; настоящий предел приходит в снимке. */
const DEFAULT_MAX_BYTES = 20 * 1024 * 1024;
/** Версия становится частью адреса: разделителей в ней быть не может. */
const VERSION_RE = /^[\w-]+$/;

export interface AvatarChange {
  userId: number;
  rev: number;
  version: string | null;
}

interface Photo {
  rev: number;
  version: string | null;
  /** Строится при первом чтении и живёт с записью: Avatar сравнивает объекты по ссылке. */
  urls: AvatarUrls | null;
}

/** Может ли вошедший менять СВОЁ фото (D-05), и что принимает сервер. */
export const avatarPolicy = $state({
  status: 'loading' as 'loading' | 'ready' | 'error',
  canChange: false,
  heicSupported: false,
  maxBytes: DEFAULT_MAX_BYTES,
});

/** Меняется только целиком; незатронутые записи переходят в новую Map теми же объектами. */
let photos = $state.raw<ReadonlyMap<number, Photo>>(new Map());

let started = 0;
let offs: Array<() => void> = [];
/** Токен гонок: применяется ответ только последнего запроса. */
let token = 0;
let retryTimer: ReturnType<typeof setTimeout> | null = null;
/** Изменения, пришедшие после отправки последнего запроса снимка. */
const sinceRequest = new Map<number, AvatarChange>();
/** Отказов подряд: индекс паузы в SNAPSHOT_RETRY_MS. */
let retryAttempt = 0;
/** Ближайший удачный снимок - первый или после ресинка: сообщить о своём фото. */
let signalDue = true;
const ownListeners = new Set<() => void>();

export function avatarVersionOf(userId: number): string | null {
  return photos.get(userId)?.version ?? null;
}

/** Источник для setAvatarSource. Один и тот же объект, пока фото не сменилось и не было ресинка. */
export function avatarOf(userId: number): AvatarUrls | null {
  const photo = photos.get(userId);
  if (!photo || photo.version === null) return null;
  if (photo.urls === null) {
    const host = getAvatarHost();
    photo.urls = {
      small: host.url(userId, photo.version, 'small'),
      large: host.url(userId, photo.version, 'large'),
    };
  }
  return photo.urls;
}

function parseChange(raw: unknown): AvatarChange | null {
  const r = raw as { userId?: unknown; rev?: unknown; version?: unknown } | null | undefined;
  if (typeof r?.userId !== 'number' || typeof r.rev !== 'number') return null;
  const version = r.version ?? null;
  if (version !== null && (typeof version !== 'string' || !VERSION_RE.test(version))) return null;
  return { userId: r.userId, rev: r.rev, version };
}

/** Новее ли изменение того, что известно. */
const isNewer = (c: AvatarChange, known: { rev: number } | undefined): boolean =>
  known === undefined || c.rev > known.rev;

/** Событие сервера или ответ на своё сохранение: событие тогда можно не ждать. */
export function applyAvatarChange(e: AvatarChange): void {
  const c = parseChange(e);
  if (c === null) return;
  // Запоминается и то, что сейчас не новее известного: снимок может вернуть `rev` назад.
  if (isNewer(c, sinceRequest.get(c.userId))) sinceRequest.set(c.userId, c);
  if (!isNewer(c, photos.get(c.userId))) return;
  photos = new Map(photos).set(c.userId, { rev: c.rev, version: c.version, urls: null });
}

function replaceAll(items: unknown[]): void {
  const latest = new Map<number, AvatarChange>();
  for (const c of [...items.map(parseChange), ...sinceRequest.values()])
    if (c !== null && isNewer(c, latest.get(c.userId))) latest.set(c.userId, c);
  const next = new Map<number, Photo>();
  for (const [id, { rev, version }] of latest) {
    const old = photos.get(id);
    const same = old?.rev === rev && old.version === version;
    next.set(id, same ? old : { rev, version, urls: null });
  }
  photos = next;
}

/**
 * Сигнал «проверь уведомление о своём фото»: каждое своё событие, первый снимок и снимок после
 * ресинка. Подписываться до startAvatars: прошедший сигнал не повторяется.
 */
export function onOwnAvatarSignal(cb: () => void): () => void {
  ownListeners.add(cb);
  return () => {
    ownListeners.delete(cb);
  };
}

function emitOwnSignal(): void {
  for (const cb of [...ownListeners]) cb();
}

function cancelRetry(): void {
  if (retryTimer !== null) clearTimeout(retryTimer);
  retryTimer = null;
}

function clearState(): void {
  token += 1;
  cancelRetry();
  retryAttempt = 0;
  signalDue = true;
  sinceRequest.clear();
  photos = new Map();
  avatarPolicy.status = 'loading';
  avatarPolicy.canChange = false;
  avatarPolicy.heicSupported = false;
  avatarPolicy.maxBytes = DEFAULT_MAX_BYTES;
}

registerUserScopedReset(() => {
  clearState();
  // Вошёл другой пользователь, а остановки не было: снимок ему больше никто не запросит.
  if (started > 0 && getChatHost().userId() !== null) void loadSnapshot();
});

/** Отсутствие маршрута у старого сервера: повтор бесполезен, ждём ресинка. */
function isMissingRoute(e: unknown): boolean {
  const code = (e as { code?: unknown } | null | undefined)?.code;
  return code === 'HTTP_404' || code === 'NOT_FOUND';
}

interface Snapshot {
  items: unknown[];
  canChange: boolean;
  heicSupported: boolean;
  maxBytes: number;
}

function parseSnapshot(raw: unknown): Snapshot | null {
  const r = raw as Partial<Record<keyof Snapshot, unknown>> | null | undefined;
  if (!Array.isArray(r?.items) || typeof r.canChange !== 'boolean') return null;
  return {
    items: r.items,
    canChange: r.canChange,
    heicSupported: r.heicSupported === true,
    maxBytes: typeof r.maxBytes === 'number' && r.maxBytes > 0 ? r.maxBytes : DEFAULT_MAX_BYTES,
  };
}

/** Отказ глотается: прежние фото и прежнее право остаются, повтор по SNAPSHOT_RETRY_MS. */
async function loadSnapshot(): Promise<void> {
  cancelRetry();
  const mine = ++token;
  sinceRequest.clear();
  let snapshot: Snapshot | null = null;
  let missing = false;
  try {
    snapshot = parseSnapshot(await getChatHost().call('avatar_snapshot', {}));
  } catch (e) {
    missing = isMissingRoute(e);
  }
  if (mine !== token) return;

  if (missing) {
    // Старый сервер фото не знает: инициалы, раздел «Профиль» в состоянии ошибки.
    photos = new Map();
    avatarPolicy.canChange = false;
    avatarPolicy.status = 'error';
    return;
  }
  if (snapshot === null) {
    if (avatarPolicy.status !== 'ready') avatarPolicy.status = 'error';
    const delay = SNAPSHOT_RETRY_MS[Math.min(retryAttempt, SNAPSHOT_RETRY_MS.length - 1)];
    retryAttempt += 1;
    retryTimer = setTimeout(() => {
      retryTimer = null;
      void loadSnapshot();
    }, delay);
    return;
  }

  retryAttempt = 0;
  replaceAll(snapshot.items);
  avatarPolicy.canChange = snapshot.canChange;
  avatarPolicy.heicSupported = snapshot.heicSupported;
  avatarPolicy.maxBytes = snapshot.maxBytes;
  avatarPolicy.status = 'ready';
  if (signalDue) {
    signalDue = false;
    emitOwnSignal();
  }
}

/** «Повторить» после ошибки права. Завершается с ответом на этот запрос, исключений нет. */
export function reloadAvatars(): Promise<void> {
  if (avatarPolicy.status === 'error') avatarPolicy.status = 'loading';
  retryAttempt = 0;
  return loadSnapshot();
}

function onEvent(ev: WsEvent): void {
  switch (ev.type) {
    case 'avatar_changed':
      applyAvatarChange(ev);
      // Даже при известном `rev`: своё сохранение могло применить его раньше события.
      if (ev.userId === getChatHost().userId()) emitOwnSignal();
      return;
    case 'access_changed':
    case 'avatar_policy_changed':
      void loadSnapshot();
      return;
  }
}

function onResync(): void {
  // Новые объекты при тех же адресах: Avatar повторит загрузку, сорванную обрывом.
  photos = new Map([...photos].map(([id, p]) => [id, { ...p, urls: null }]));
  signalDue = true;
  retryAttempt = 0;
  void loadSnapshot();
}

/** Запускает подписки и снимок (refcount); возвращает остановку. Хосты уже должны быть заданы. */
export function startAvatars(): () => void {
  started += 1;
  if (started === 1) {
    offs = [onWsEvent(onEvent), onWsResync(onResync)];
    void loadSnapshot();
  }
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    started -= 1;
    if (started > 0) return;
    for (const off of offs) off();
    offs = [];
    clearState();
  };
}
