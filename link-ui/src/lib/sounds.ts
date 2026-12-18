// Звуки чата: URL файлов наборов отдаём плееру пакета.
import { SOUND_URLS } from '@trackly/chat/soundAssets';
import { setSoundUrls } from '@trackly/chat/soundPlayer';

export function initSounds(): void {
  setSoundUrls(SOUND_URLS);
}
