// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Порядок «выбрать, кадрировать, сохранить» (Фаза 55.3, UI-SPEC §3.2, §3.3, §3.7), один на Link и
// Trackly. Разметки здесь нет: оболочка вставляет AvatarCropper в своё окно и связывает с потоком.
//
// Прежние фото, кадр и текст ошибки живут, пока новый файл не прочитан: прерывание и отказ просто
// возвращают фазу. Токен операции отбрасывает опоздавшие ответы (T-55.3-38).
import type { CropperPhase } from '@trackly/link-design/AvatarCropper.svelte';
import { sameFrame, startFrame, type Frame } from '@trackly/link-design/cropGeometry';
import {
  decodeUpright,
  ImageDecodeError,
  sniffImage,
  type DecodedImage,
} from '@trackly/link-design/imageDecode';
import { getChatHost } from '../host';
import { applyAvatarChange, avatarPolicy } from '../stores/avatars.svelte';
import {
  AvatarSourceError,
  convertHeic,
  fetchAvatarSource,
  getAvatarCrop,
  saveAvatar,
  setAvatarCrop,
} from './api';
import { AVATAR_TEXTS, rejectText } from './texts';

export interface AvatarFlow {
  readonly open: boolean;
  /** `edit` - пока правится прежнее фото; после выбора нового файла `new`. */
  readonly mode: 'new' | 'edit';
  readonly phase: CropperPhase;
  readonly photo: DecodedImage | null;
  readonly frame: Frame | null;
  readonly error: string | null;
  readonly notice: string | null;
  readonly canSave: boolean;
  readonly dirty: boolean;
  /** Открыт вопрос «Закрыть без сохранения?». */
  readonly confirmClose: boolean;
  /** `userId: null` - своё фото. Повторный вызов начинает заново, во время сохранения не действует. */
  start(target: { userId: number | null; mode: 'new' | 'edit' }): void;
  pick(file: File, extra: number): void;
  setFrame(f: Frame): void;
  save(): Promise<void>;
  /** «Отмена», «×», Esc, подложка. */
  requestClose(): void;
  discard(): void;
  keep(): void;
  dispose(): void;
}

const HEAD_BYTES = 32;

/** Отказ с кодом для rejectText. */
class Refusal extends Error {
  constructor(readonly code: string) {
    super(code);
  }
}

function codeOf(e: unknown, fallback: string): string {
  return e instanceof Refusal || e instanceof ImageDecodeError || e instanceof AvatarSourceError
    ? e.code
    : fallback;
}

const describe = (code: string, op: 'save' | 'source'): string =>
  rejectText(code, {
    heic: avatarPolicy.heicSupported,
    maxMb: Math.round(avatarPolicy.maxBytes / (1024 * 1024)),
    op,
  });

export function createAvatarFlow(opts: { onsaved: () => void }): AvatarFlow {
  let open = $state(false);
  let phase = $state<CropperPhase>('empty');
  let photo = $state.raw<DecodedImage | null>(null);
  let frame = $state.raw<Frame | null>(null);
  /** Новый файл к отправке; для HEIC - JPEG от сервера. */
  let file = $state.raw<Blob | null>(null);
  /** Прежнее фото при правке: версия и сохранённый кадр. */
  let original = $state.raw<{ version: string; frame: Frame } | null>(null);
  let startedMode = $state<'new' | 'edit'>('new');
  let error = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let confirmClose = $state(false);

  let token = 0;
  // Цель фиксирует start: сменить её при открытом окне нельзя (T-55.3-37).
  let requestId: number | null = null;
  let ownerId: number | null = null;

  const busy = $derived(phase === 'reading' || phase === 'heic' || phase === 'loading');
  const dirty = $derived(
    file !== null || (original !== null && frame !== null && !sameFrame(frame, original.frame)),
  );

  function reset(): void {
    token += 1;
    phase = 'empty';
    photo = null;
    frame = null;
    file = null;
    original = null;
    error = null;
    notice = null;
    confirmClose = false;
  }

  function close(): void {
    reset();
    open = false;
  }

  /** Фаза без идущей операции. */
  const settle = (): void => {
    phase = photo ? 'ready' : 'empty';
  };

  async function loadOriginal(): Promise<void> {
    const mine = token;
    phase = 'loading';
    try {
      if (ownerId === null) throw new Refusal('network');
      const crop = await getAvatarCrop(requestId);
      if (mine !== token) return;
      if (crop.rejectCode !== null) throw new Refusal(crop.rejectCode);
      if (crop.version === null || crop.frame === null) throw new Refusal('network');
      const source = await fetchAvatarSource(ownerId, crop.version);
      if (mine !== token) return;
      const decoded = await decodeUpright(source);
      if (mine !== token) return;
      original = { version: crop.version, frame: crop.frame };
      photo = decoded;
      frame = crop.frame;
    } catch (e) {
      if (mine !== token) return;
      error = describe(codeOf(e, 'network'), 'source');
    }
    settle();
  }

  async function readFile(picked: File, extra: number): Promise<void> {
    const mine = ++token;
    phase = 'reading';
    try {
      if (picked.size === 0) throw new Refusal('empty');
      if (picked.size > avatarPolicy.maxBytes) throw new Refusal('too_large');
      const kind = sniffImage(new Uint8Array(await picked.slice(0, HEAD_BYTES).arrayBuffer()));
      if (mine !== token) return;
      if (kind === 'gif') throw new Refusal('gif');
      if (kind === 'other') throw new Refusal('type_not_allowed');
      let image: Blob = picked;
      if (kind === 'heic') {
        if (!avatarPolicy.heicSupported) throw new Refusal('heic_unsupported');
        phase = 'heic';
        const converted = await convertHeic(picked);
        if (mine !== token) return;
        if (converted.jpeg === null) throw new Refusal(converted.rejectCode ?? 'heic_failed');
        image = converted.jpeg;
      }
      const decoded = await decodeUpright(image);
      if (mine !== token) return;
      file = image;
      photo = decoded;
      // Масштаб поля потоку неизвестен: к пределам экрана кадр прижмёт AvatarCropper.
      frame = startFrame({ w: decoded.width, h: decoded.height }, 0, 1);
      error = null;
      notice = extra > 0 ? AVATAR_TEXTS.crop.firstOfMany : null;
    } catch (e) {
      if (mine !== token) return;
      error = describe(codeOf(e, 'broken'), 'source');
      notice = null;
    }
    settle();
  }

  return {
    get open() {
      return open;
    },
    get mode() {
      return file === null ? startedMode : 'new';
    },
    get phase() {
      return phase;
    },
    get photo() {
      return photo;
    },
    get frame() {
      return frame;
    },
    // Пока идёт чтение, прежний текст не показывается, но после прерывания возвращается.
    get error() {
      return busy ? null : error;
    },
    get notice() {
      return busy ? null : notice;
    },
    get canSave() {
      return phase === 'ready' && dirty;
    },
    get dirty() {
      return dirty;
    },
    get confirmClose() {
      return confirmClose;
    },

    start({ userId, mode }) {
      if (phase === 'saving') return;
      reset();
      requestId = userId;
      ownerId = userId ?? getChatHost().userId();
      startedMode = mode;
      open = true;
      if (mode === 'edit') void loadOriginal();
    },

    pick(picked, extra) {
      // Под вопросом о закрытии вставка файла всё ещё доходит сюда из AvatarCropper.
      if (!open || confirmClose || phase === 'saving') return;
      void readFile(picked, extra);
    },

    setFrame(f) {
      if (phase !== 'ready' || confirmClose || frame === null) return;
      if (!sameFrame(f, frame)) notice = null;
      frame = f;
    },

    async save() {
      if (phase !== 'ready' || confirmClose || !dirty || photo === null || frame === null) return;
      const mine = ++token;
      phase = 'saving';
      error = null;
      const view = { w: photo.viewW, h: photo.viewH };
      const res =
        file !== null
          ? await saveAvatar(requestId, file, view, frame)
          : await setAvatarCrop(requestId, original?.version ?? '', frame);
      if (mine !== token) return;
      if (res.rejectCode !== null) {
        error = describe(res.rejectCode, 'save');
        phase = 'ready';
        return;
      }
      // Владелец неизвестен: фото придёт событием avatar_changed.
      if (ownerId !== null && res.rev !== null)
        applyAvatarChange({ userId: ownerId, rev: res.rev, version: res.version });
      close();
      opts.onsaved();
    },

    requestClose() {
      if (!open || confirmClose || phase === 'saving') return;
      if (phase === 'reading' || phase === 'heic') {
        token += 1;
        settle();
      } else if (dirty) confirmClose = true;
      else close();
    },

    discard() {
      if (confirmClose) close();
    },

    keep() {
      confirmClose = false;
    },

    dispose: close,
  };
}
