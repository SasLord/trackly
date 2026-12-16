// Проигрыватель звуков уведомлений (Phase 51, D-25/D-26/D-27).
// Без vite-ресурсов: URL файлов подаёт приложение через setSoundUrls (link-ui и ui импортируют
// .wav через ?url сами), поэтому модуль проверяется в Node. Ошибки воспроизведения глотаются.
// Маркеры [S-…] — якоря мутаций гейта check-chat-sound.

import { nextSound, type SoundState } from './policies/notifyPolicy';

export type SoundKind = 'normal' | 'call';

export interface SoundUrls {
  normal: string;
  call: string;
}

/** Минимум от HTMLAudioElement, нужный проигрывателю (подменяется в тестах). */
export interface AudioLike {
  play(): Promise<unknown> | unknown;
}

export type CreateAudio = (url: string) => AudioLike;

/** Запасной нативный путь: true — звук проигран; null/false — нет. */
export type NativeFallback = (kind: SoundKind) => Promise<boolean | null> | boolean | null;

export interface PlayOptions {
  enabled: boolean;
  now?: number;
  createAudio?: CreateAudio;
}

let urls: SoundUrls | null = null;
let fallback: NativeFallback | null = null;
let state: SoundState = { lastNormalAt: null, lastCallAt: null };

export function setSoundUrls(next: SoundUrls | null): void {
  urls = next;
}

/** Запасной путь на случай, когда webview отказывает играть звук (автоплей, RDS). */
export function setNativeFallback(fn: NativeFallback | null): void {
  fallback = fn;
}

function urlFor(kind: SoundKind): string | null {
  const u = urls === null ? null : kind === 'call' ? urls.call : urls.normal;
  return u ? u : null;
}

const defaultAudio: CreateAudio = (url) =>
  new (globalThis as { Audio: new (u: string) => AudioLike }).Audio(url);

async function runFallback(kind: SoundKind): Promise<boolean> {
  if (fallback === null) return false;
  try {
    return (await fallback(kind)) === true;
  } catch {
    return false;
  }
}

async function attempt(kind: SoundKind, url: string, createAudio: CreateAudio): Promise<boolean> {
  try {
    await createAudio(url).play();
    return true;
  } catch {
    // [S-FALLBACK]
    return runFallback(kind);
  }
}

/** Звук уведомления: только при включённой настройке и не чаще интервала (D-25, D-26). */
export async function playNotifySound(kind: SoundKind, opts: PlayOptions): Promise<boolean> {
  // [S-ENABLED]
  if (!opts.enabled) return false;
  const url = urlFor(kind);
  if (url === null) return false;
  // [S-THROTTLE]
  const r = nextSound(state, kind, opts.now ?? Date.now());
  if (!r.play) return false;
  state = r.state;
  return attempt(kind, url, opts.createAudio ?? defaultAudio);
}

/** Кнопки «Прослушать» в «Настройках»: без антидребезга, но не при выключенной настройке. */
export async function previewSound(
  kind: SoundKind,
  opts: { enabled: boolean; createAudio?: CreateAudio },
): Promise<boolean> {
  // [S-PREVIEW-ENABLED]
  if (!opts.enabled) return false;
  const url = urlFor(kind);
  if (url === null) return false;
  return attempt(kind, url, opts.createAudio ?? defaultAudio);
}
