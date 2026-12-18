// Проигрыватель звуков уведомлений (Phase 51, D-25/D-26/D-27).
// Без vite-ресурсов: URL файлов подаёт приложение через setSoundUrls (link-ui и ui импортируют
// .wav через ?url сами), поэтому модуль проверяется в Node. Ошибки воспроизведения глотаются.
// Маркеры [S-…] — якоря мутаций гейта check-chat-sound.

import { DEFAULT_SOUND_SET, type SoundSet } from '@trackly/link-design/prefs';
import { nextSound, type SoundState } from './policies/notifyPolicy';

export type SoundKind = 'normal' | 'call';

export interface SoundUrls {
  normal: string;
  call: string;
}

/** Звуки по наборам; нет набора — играет набор по умолчанию. */
export type SoundSetUrls = Partial<Record<SoundSet, SoundUrls>>;

/** Минимум от HTMLAudioElement, нужный проигрывателю (подменяется в тестах). */
export interface AudioLike {
  play(): Promise<unknown> | unknown;
}

export type CreateAudio = (url: string) => AudioLike;

/** Запасной нативный путь: true — звук проигран; null/false — нет. */
export type NativeFallback = (
  kind: SoundKind,
  set: SoundSet,
) => Promise<boolean | null> | boolean | null;

export interface PlayOptions {
  enabled: boolean;
  /** Набор из настроек пользователя. */
  set?: SoundSet;
  now?: number;
  createAudio?: CreateAudio;
}

let urls: SoundSetUrls | null = null;
let fallback: NativeFallback | null = null;
let state: SoundState = { lastNormalAt: null, lastCallAt: null };

export function setSoundUrls(next: SoundSetUrls | null): void {
  urls = next;
}

/** Запасной путь на случай, когда webview отказывает играть звук (автоплей, RDS). */
export function setNativeFallback(fn: NativeFallback | null): void {
  fallback = fn;
}

function urlFor(kind: SoundKind, set: SoundSet): string | null {
  const s = urls?.[set] ?? urls?.[DEFAULT_SOUND_SET];
  return s?.[kind] || null;
}

const defaultAudio: CreateAudio = (url) =>
  new (globalThis as { Audio: new (u: string) => AudioLike }).Audio(url);

async function runFallback(kind: SoundKind, set: SoundSet): Promise<boolean> {
  if (fallback === null) return false;
  try {
    return (await fallback(kind, set)) === true;
  } catch {
    return false;
  }
}

async function attempt(
  kind: SoundKind,
  set: SoundSet,
  url: string,
  createAudio: CreateAudio,
): Promise<boolean> {
  try {
    await createAudio(url).play();
    return true;
  } catch {
    // [S-FALLBACK]
    return runFallback(kind, set);
  }
}

/** Звук уведомления: только при включённой настройке и не чаще интервала (D-25, D-26). */
export async function playNotifySound(kind: SoundKind, opts: PlayOptions): Promise<boolean> {
  // [S-ENABLED]
  if (!opts.enabled) return false;
  const set = opts.set ?? DEFAULT_SOUND_SET;
  const url = urlFor(kind, set);
  if (url === null) return false;
  // [S-THROTTLE]
  const r = nextSound(state, kind, opts.now ?? Date.now());
  if (!r.play) return false;
  state = r.state;
  return attempt(kind, set, url, opts.createAudio ?? defaultAudio);
}

/** Кнопки «Прослушать» в «Настройках»: без антидребезга, но не при выключенной настройке. */
export async function previewSound(
  kind: SoundKind,
  opts: { enabled: boolean; set?: SoundSet; createAudio?: CreateAudio },
): Promise<boolean> {
  // [S-PREVIEW-ENABLED]
  if (!opts.enabled) return false;
  const set = opts.set ?? DEFAULT_SOUND_SET;
  const url = urlFor(kind, set);
  if (url === null) return false;
  return attempt(kind, set, url, opts.createAudio ?? defaultAudio);
}
