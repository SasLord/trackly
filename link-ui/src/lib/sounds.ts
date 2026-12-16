// Звуки чата: файлы собирает vite как ассеты 'self' (CSP media-src), URL отдаём плееру пакета.
import { setSoundUrls } from '@trackly/chat/soundPlayer';
import normalUrl from '../../../packages/chat/src/sounds/message.wav?url';
import callUrl from '../../../packages/chat/src/sounds/mention.wav?url';

export function initSounds(): void {
  setSoundUrls({ normal: normalUrl, call: callUrl });
}
