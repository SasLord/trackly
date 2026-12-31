// .svelte.ts — руны. Стор режима расследования (фаза 52, план 06; ADM-04, D-01, D-03).
//
// Источник истины — сервер. Клиентский стор только отображает его ответ и НИКОГДА не решает,
// можно ли читать чужое: каждое чтение чужого содержимого проверяет сервер (409 INVESTIGATION_OFF).
// Тексты сообщений в стор не кэшируются; всё, что экраны загрузили сами, они регистрируют через
// registerClear и теряют при выключении режима (T-52-06-02).
//
// Сверка с сервером: старт приложения, возврат фокуса окну, onWsResync и срок expiresAtUtc,
// сообщённый сервером. Всё подвешено в startModeSync() — одно место.
import { untrack } from 'svelte';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { onWsResync } from '@trackly/transport/ws';
import { modApi, type ModeStateDto } from './modApi';

export type ModeState = 'unknown' | 'loading' | 'off' | 'on' | 'offAuto' | 'error';
export type ModeOffReason = 'timeout' | 'button' | 'other';

export const MODE_OFF_TIMEOUT_TOAST =
  'Режим расследования выключен: час без просмотров чужих бесед.';
export const MODE_OFF_TOAST = 'Режим расследования выключен.';

/** Допуск между часами клиента и сервера при определении «выключился по сроку». */
const SKEW_MS = 30_000;
/** Не повторять info-тост об одном и том же выключении от пачки одновременных отказов. */
const ANNOUNCE_GAP_MS = 3_000;

/** expiresAtUtc приходит в секундах; на случай миллисекунд различаем по порядку величины. */
function toMs(v: number): number {
  return v < 1e11 ? v * 1000 : v;
}

export const modeStore = $state({
  state: 'unknown' as ModeState,
  expiresAtUtc: null as number | null,
  via: null as string | null,
});

type ModToast = (kind: 'info' | 'error', text: string) => void;
let toast: ModToast = () => {};

/**
 * Тосты у каждого клиента свои (Trackly — kit, Link — своя ДС), пакет их не знает.
 * Клиент передаёт функцию показа один раз, до mount; по умолчанию тост не показывается.
 */
export function setModToast(fn: ModToast): void {
  toast = fn;
}

type OffListener = (reason: ModeOffReason) => void;
const offListeners = new Set<OffListener>();
const clearHooks = new Set<() => void>();
let timer: ReturnType<typeof setTimeout> | undefined;
let seq = 0;
/** Запущенные сверки. */
let syncs = 0;
let lastAnnounceAt = 0;

/** Подписка на «режим выключился» (экраны закрывают чужую ленту, меню, модалки). */
export function onModeOff(fn: OffListener): () => void {
  offListeners.add(fn);
  return () => offListeners.delete(fn);
}

/** Хук очистки загруженных чужих текстов; вызывается при on -> off и при ролевом 403. */
export function registerClear(fn: () => void): () => void {
  clearHooks.add(fn);
  return () => clearHooks.delete(fn);
}

function runClear(): void {
  for (const fn of [...clearHooks]) {
    try {
      fn();
    } catch {
      // Сбой одного хука не должен оставить чужие тексты в остальных.
    }
  }
}

function announce(reason: ModeOffReason): void {
  if (reason === 'button') return;
  const now = Date.now();
  if (now - lastAnnounceAt < ANNOUNCE_GAP_MS) return;
  lastAnnounceAt = now;
  toast('info', reason === 'timeout' ? MODE_OFF_TIMEOUT_TOAST : MODE_OFF_TOAST);
}

function armTimer(): void {
  if (timer !== undefined) clearTimeout(timer);
  timer = undefined;
  if (modeStore.state !== 'on' || modeStore.expiresAtUtc === null) return;
  const wait = Math.max(toMs(modeStore.expiresAtUtc) - Date.now(), 0) + 1_000;
  timer = setTimeout(() => {
    void refresh();
  }, wait);
}

function guessOffReason(): ModeOffReason {
  const exp = modeStore.expiresAtUtc;
  if (exp !== null && Date.now() >= toMs(exp) - SKEW_MS) return 'timeout';
  return 'other';
}

function goOff(reason: ModeOffReason): void {
  const wasOn = modeStore.state === 'on';
  modeStore.state = reason === 'timeout' ? 'offAuto' : 'off';
  modeStore.expiresAtUtc = null;
  modeStore.via = null;
  armTimer();
  if (wasOn) {
    runClear();
    for (const fn of [...offListeners]) fn(reason);
    announce(reason);
  }
}

function apply(dto: ModeStateDto): void {
  if (dto.active) {
    modeStore.state = 'on';
    modeStore.expiresAtUtc = dto.expiresAtUtc ?? null;
    modeStore.via = dto.via ?? null;
    armTimer();
    return;
  }
  // Сервер говорит «выключен»: если до этого мы считали режим включённым, причину
  // определяем по сроку (час без просмотров).
  goOff(modeStore.state === 'on' ? guessOffReason() : 'other');
}

/**
 * Стереть загруженные чужие данные, не выключая режим и без тоста: уход с экрана модерации и
 * уход окна в трей (Link, D-25, L-14).
 */
export function clearLoaded(): void {
  untrack(runClear);
}

/** Сверка с сервером. Устаревший ответ (пришёл позже более нового запроса) отбрасывается. */
export async function refresh(): Promise<void> {
  const my = ++seq;
  if (modeStore.state === 'unknown') modeStore.state = 'loading';
  try {
    const dto = await modApi.modeGet();
    if (my !== seq) return;
    apply(dto);
  } catch {
    if (my !== seq) return;
    // Связь пропала при включённом режиме: баннер остаётся до ответа сервера.
    if (modeStore.state === 'on') return;
    // «Не удалось узнать» — считать выключенным, ничего чужого не показывать.
    modeStore.state = 'error';
  }
}

/** Включить или выключить режим. Ошибка пробрасывается экрану (он показывает свой тост). */
export async function setEnabled(enabled: boolean): Promise<void> {
  ++seq; // ответ этой команды свежее любой сверки, ушедшей раньше
  const dto = await modApi.modeSet(enabled);
  if (!dto.active && modeStore.state === 'on') {
    goOff('button');
    return;
  }
  apply(dto);
}

/**
 * Сервер ответил 409 INVESTIGATION_OFF: режим выключен. Общий тост «нет прав» не показывается,
 * действие не повторяется; вместо этого info-тост (причина «срок» — по сроку, иначе общий).
 */
export function noteServerOff(): void {
  const wasOn = modeStore.state === 'on';
  const reason = wasOn ? guessOffReason() : 'other';
  if (wasOn) {
    goOff(reason);
  } else {
    // Стор уже считал режим выключенным (гонка или чужая вкладка): тост всё равно нужен.
    announce(reason);
    modeStore.state = modeStore.state === 'offAuto' ? 'offAuto' : 'off';
  }
  void refresh();
}

/** Ролевой 403 (администратора понизили): режим и загруженное чужое сбрасываются. */
export function resetOnForbidden(): void {
  ++seq;
  runClear();
  const wasOn = modeStore.state === 'on';
  modeStore.state = 'off';
  modeStore.expiresAtUtc = null;
  modeStore.via = null;
  armTimer();
  if (wasOn) for (const fn of [...offListeners]) fn('other');
}

/** Выход из сессии/смена пользователя: состояние забывается. */
export function resetMode(): void {
  ++seq;
  runClear();
  modeStore.state = 'unknown';
  modeStore.expiresAtUtc = null;
  modeStore.via = null;
  armTimer();
}

// Администратора сменил администратор: сверку никто не перезапустит, режим спрашивается здесь.
// Не сразу: у вошедшего без прав эффекты сначала остановят сверку, и лишнего 403 не будет.
registerUserScopedReset(() => {
  resetMode();
  queueMicrotask(() => {
    if (syncs > 0 && modeStore.state === 'unknown') void refresh();
  });
});

/**
 * Единственное место привязки сверки: старт, возврат фокуса, ресинк WS. Срок режима
 * ставит таймер сам (armTimer). Возвращает функцию остановки.
 */
export function startModeSync(): () => void {
  // refresh() синхронно читает и пишет modeStore.state. Без untrack вызывающий $effect подписался бы
  // на стор и перезапускал сам себя без конца (гейт check-mode-sync-effect).
  syncs += 1;
  untrack(() => void refresh());
  const onFocus = () => {
    void refresh();
  };
  if (typeof window !== 'undefined') window.addEventListener('focus', onFocus);
  const unsubResync = onWsResync(() => {
    void refresh();
  });
  return () => {
    syncs -= 1;
    if (typeof window !== 'undefined') window.removeEventListener('focus', onFocus);
    unsubResync();
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
  };
}
