// Хост аватарок для Link (Фаза 55.3, AVA-03): картинки по схеме trackly-att, байты через Rust.
// Сети в webview нет (L4): исходник для правки читает пакет чата по этому же адресу.
import { convertFileSrc } from '@tauri-apps/api/core';
import type { AvatarHost } from '@trackly/chat/avatar/host';
import { sendAvatar } from './linkApi';

export const linkAvatarHost: AvatarHost = {
  // convertFileSrc кодирует слэши, а %2F схема не разбирает: путь дописывается после него.
  url: (userId, version, kind) =>
    `${convertFileSrc('avatar', 'trackly-att')}/${userId}/${version}/${kind}`,
  // Команда link_avatar_upload; ошибка приходит с полем code.
  send: sendAvatar,
};
