// Файлы звуков по наборам: vite собирает их как ассеты 'self' (CSP media-src). Отдельно от
// soundPlayer.ts, чтобы проигрыватель проверялся в Node без vite. Файлы делает
// scripts/gen-link-sounds.mjs; те же файлы вшиты в Link (crates/link-app/src/sound.rs).
import type { SoundSet } from '@trackly/link-design/prefs';
import type { SoundUrls } from './soundPlayer';
import brightNormal from './sounds/message.wav?url';
import brightCall from './sounds/mention.wav?url';
import softNormal from './sounds/soft-message.wav?url';
import softCall from './sounds/soft-mention.wav?url';
import bellNormal from './sounds/bell-message.wav?url';
import bellCall from './sounds/bell-mention.wav?url';

export const SOUND_URLS: Record<SoundSet, SoundUrls> = {
  bright: { normal: brightNormal, call: brightCall },
  soft: { normal: softNormal, call: softCall },
  bell: { normal: bellNormal, call: bellCall },
};
