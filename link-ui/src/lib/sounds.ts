// Звуки чата: файлы собирает vite как ассеты 'self' (CSP media-src), URL отдаём плееру пакета.
import { setSoundUrls } from '@trackly/chat/soundPlayer';
import normalUrl from '@trackly/chat/sounds/message.wav?url';
import callUrl from '@trackly/chat/sounds/mention.wav?url';

export function initSounds(): void {
  setSoundUrls({ normal: normalUrl, call: callUrl });
}
