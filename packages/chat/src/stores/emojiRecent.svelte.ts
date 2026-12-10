// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// «Часто используемые» эмодзи (Phase 49, D-18). Источник истины — сервер
// (im_emoji_recent_list / im_emoji_use), localStorage не используется: на общем ПК чужой
// список не остаётся. При смене пользователя стор сбрасывается (registerUserScopedReset).
// Выбор эмодзи оптимистично поднимает его наверх; ответ сервера заменяет список целиком.
// Ошибка сети список не стирает и тостов не показывает: список — удобство, не данные.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import { bumpRecent } from '../policies/emojiRecent';
import type { ImEmojiRecent } from '../types';
import { subscribeResync } from './realtime.svelte';

export const chatEmojiRecent = $state({ items: [] as string[], loaded: false });

/** Поколение пользователя: ответ, пришедший после смены пользователя, отбрасывается. */
let generation = 0;

function isRecent(r: unknown): r is ImEmojiRecent {
  return (
    !!r &&
    typeof r === 'object' &&
    Array.isArray((r as ImEmojiRecent).items) &&
    (r as ImEmojiRecent).items.every((c) => typeof c === 'string')
  );
}

registerUserScopedReset(() => {
  generation += 1;
  chatEmojiRecent.items = [];
  chatEmojiRecent.loaded = false;
});

export async function loadEmojiRecent(): Promise<void> {
  const gen = generation;
  try {
    const res = await getChatHost().call('im_emoji_recent_list', {});
    if (gen !== generation || !isRecent(res)) return;
    chatEmojiRecent.items = res.items;
    chatEmojiRecent.loaded = true;
  } catch {
    /* список — удобство: локальный остаётся */
  }
}

export async function useEmoji(char: string): Promise<void> {
  const gen = generation;
  chatEmojiRecent.items = bumpRecent(chatEmojiRecent.items, char);
  try {
    const res = await getChatHost().call('im_emoji_use', { emoji: char });
    if (gen !== generation || !isRecent(res)) return;
    chatEmojiRecent.items = res.items;
  } catch {
    /* оптимистичный список остаётся */
  }
}

subscribeResync(() => void loadEmojiRecent());
