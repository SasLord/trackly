// Счёт бесед и значки строки (Phase 51, D-04/D-09/D-23/D-31, UI-SPEC §3.1). Чистый TS.

export interface NotifyConvLike {
  id: number;
  muted: boolean;
  unreadCount: number;
  unreadMentionCount: number;
  unreadReactionCount: number;
}

/** Число бесед с непрочитанным (не сумма сообщений); открытая беседа не считается. */
export function unreadConvCount(convs: readonly NotifyConvLike[], openId: number | null): number {
  let n = 0;
  for (const c of convs) {
    // [B-OPEN]
    if (c.id === openId) continue;
    if (c.muted) {
      if (c.unreadMentionCount > 0) n += 1;
    } else if (c.unreadCount > 0 || c.unreadReactionCount > 0) {
      n += 1;
    }
  }
  return n;
}

export interface RowBadges {
  count: number;
  countMuted: boolean;
  mention: boolean;
  reaction: boolean;
  reactionMuted: boolean;
}

export function rowBadges(c: NotifyConvLike): RowBadges {
  return {
    count: c.unreadCount,
    countMuted: c.muted && c.unreadCount > 0,
    mention: c.unreadMentionCount > 0,
    reaction: c.unreadReactionCount > 0,
    reactionMuted: c.muted && c.unreadReactionCount > 0,
  };
}
