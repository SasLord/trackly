<script lang="ts">
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import { getChatHost } from '../host';
  import { listTime } from '../policies/dates';
  import { isEveryone, isRoomLike } from '../policies/kinds';
  import { rowBadges } from '../policies/notifyBadge';
  import { previewLine } from '../policies/preview';
  import { typingLine, typingWithNames } from '../policies/typingLine';
  import { presenceOf } from '../stores/presence.svelte';
  import { typingEntries } from '../stores/typing.svelte';
  import type { ImConversation } from '../types';
  import TypingLine from './TypingLine.svelte';

  // Строка беседы сайдбара (UI-SPEC §6.2). Все тексты — текстовые узлы.
  let {
    conversation,
    selected = false,
    meId,
    draft,
    onopen,
    oncontextmenu,
  }: {
    conversation: ImConversation;
    selected?: boolean;
    meId: number | null;
    /** Текст черновика беседы: вытесняет превью. */
    draft?: string;
    onopen: (c: ImConversation) => void;
    oncontextmenu?: (c: ImConversation, e: MouseEvent) => void;
  } = $props();

  const isRoom = $derived(isRoomLike(conversation.kind));
  const everyone = $derived(isEveryone(conversation.kind));
  const title = $derived(
    (isRoom ? conversation.title : (conversation.peerFullName ?? conversation.title)) ?? '',
  );
  const avatarId = $derived(
    isRoom ? conversation.id : (conversation.peerUserId ?? conversation.id),
  );
  const preview = $derived(previewLine(conversation, meId, draft));
  // D-21, DSN-04: набор вытесняет и черновик, и превью.
  const typing = $derived(
    typingLine(typingEntries(conversation.id), typingWithNames(conversation.kind)),
  );
  // Хвост подписи личной беседы (UI-SPEC §6): те же условия, что у кружка на аватаре.
  const presenceTail = $derived.by(() => {
    if (isRoom || conversation.peerUserId == null) return '';
    const state = presenceOf(conversation.peerUserId);
    if (state === 'online') return ', в сети';
    if (state === 'away') return ', отошёл';
    return state === 'offline' ? ', не в сети' : '';
  });
  const peerDisabled = $derived(conversation.readOnlyReason === 'peer_disabled');
  const pinned = $derived(conversation.pinnedAtUtc != null);
  const time = $derived(
    conversation.lastMessage
      ? listTime(getChatHost().now(), conversation.lastMessage.createdAtUtc)
      : '',
  );
  const unread = $derived(conversation.unreadCount);
  const muted = $derived(conversation.muted === true);
  const badges = $derived(
    rowBadges({
      id: conversation.id,
      muted,
      unreadCount: conversation.unreadCount,
      unreadMentionCount: conversation.unreadMentionCount ?? 0,
      unreadReactionCount: conversation.unreadReactionCount ?? 0,
    }),
  );
  // Хвост подписи строки: что скрыто за значками.
  const ariaTail = $derived(
    (muted ? ', уведомления отключены' : '') +
      (badges.mention ? ', вас упомянули' : '') +
      (badges.reaction ? ', новая реакция на ваше сообщение' : ''),
  );
  // Вид «для всех» несёт только значок, поэтому подпись строки называет его всегда.
  const ariaLabel = $derived(
    `${title}${everyone ? ', комната для всех' : ''}${unread > 0 ? `, непрочитанных: ${unread}` : ''}${ariaTail}${presenceTail}`,
  );
</script>

<button
  type="button"
  class="row"
  class:selected
  role="option"
  aria-selected={selected}
  aria-label={ariaTail || everyone || presenceTail ? ariaLabel : undefined}
  data-conv={conversation.id}
  onclick={() => onopen(conversation)}
  oncontextmenu={(e) => {
    if (oncontextmenu) {
      e.preventDefault();
      oncontextmenu(conversation, e);
    }
  }}
>
  <span class="av">
    <Avatar
      kind={everyone ? 'everyone' : isRoom ? 'room' : 'person'}
      name={title}
      id={avatarId}
      size={32}
      presence={conversation.peerUserId != null}
      photo={conversation.peerUserId != null}
      announce={false}
    />
  </span>
  <span class="name">
    {#if muted}<span class="mute-ic"><Icon name="bell-off" size={12} /></span>{/if}
    <span class="t">{title}</span>
    {#if peerDisabled}<span class="sfx">· отключён</span>{/if}
    {#if conversation.archived}<span class="sfx">· архив</span>{/if}
  </span>
  <span class="time">
    {#if pinned}<Icon name="pin" size={12} />{/if}
    <span>{time}</span>
  </span>
  <span class="prev">
    {#if typing}
      <TypingLine line={typing} />
    {:else}
      {#if preview.draft}<span class="dr">Черновик:</span>{/if}
      <span class="pt" class:it={preview.italic}>{preview.prefix}{preview.text}</span>
    {/if}
  </span>
  <span class="cnt-w">
    {#if badges.reaction}
      <span
        class="bdg react"
        class:bdg--mute={badges.reactionMuted}
        title="Новая реакция на ваше сообщение"><Icon name="heart" size={12} /></span
      >
    {/if}
    {#if badges.mention}
      <span class="bdg at" title="Вас упомянули">@</span>
    {/if}
    {#if unread > 0}
      <span
        class="cnt"
        class:cnt--mute={badges.countMuted}
        aria-label={muted
          ? `Непрочитанных: ${unread}, уведомления отключены`
          : `Непрочитанных: ${unread}`}>{unread > 99 ? '99+' : unread}</span
      >
    {/if}
  </span>
</button>

<style>
  .row {
    position: relative;
    /* Ширина за вычетом полей: button не растягивается сам. */
    width: calc(100% - 4px);
    margin: 1px 2px;
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) auto;
    column-gap: 12px;
    align-items: center;
    padding: 8px 12px;
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-side-text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .row:hover {
    background: var(--lk-side-hover);
  }

  .row.selected {
    background: var(--lk-side-selected);
    box-shadow: inset 3px 0 0 var(--lk-accent-on-side);
  }

  .row:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus-side);
  }

  .row.selected:focus-visible {
    box-shadow:
      inset 3px 0 0 var(--lk-accent-on-side),
      0 0 0 2px var(--lk-focus-side);
  }

  .av {
    grid-row: 1 / 3;
    display: inline-flex;
  }

  .name {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    font-weight: 600;
  }

  .t {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }

  .sfx {
    flex: none;
    font-size: var(--lk-fs-caption);
    font-weight: 400;
    color: var(--lk-side-text-2);
  }

  .time {
    display: flex;
    align-items: center;
    gap: 4px;
    justify-self: end;
    font-size: var(--lk-fs-caption);
    color: var(--lk-side-text-2);
    font-variant-numeric: tabular-nums;
  }

  .prev {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 4px;
    overflow: hidden;
    white-space: nowrap;
    color: var(--lk-side-text-2);
  }

  .pt {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .pt.it {
    font-style: italic;
  }

  .dr {
    flex: none;
    font-weight: 600;
    color: var(--lk-side-text);
  }

  .cnt-w {
    display: flex;
    align-items: center;
    gap: 4px;
    justify-self: end;
  }

  .mute-ic {
    flex: none;
    display: inline-flex;
    color: var(--lk-side-text-2);
  }

  .bdg {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: var(--lk-accent);
    color: var(--lk-on-accent);
    font: 600 12px/20px var(--lk-font);
  }

  .bdg--mute {
    background: var(--lk-sunken);
    color: var(--lk-text-2);
    border: 1px solid var(--lk-border);
    box-sizing: border-box;
  }

  /* Двойной класс: `.cnt` ниже по файлу и с той же специфичностью иначе перебивает фон. */
  .cnt.cnt--mute {
    background: var(--lk-sunken);
    color: var(--lk-text-2);
    border: 1px solid var(--lk-border);
    box-sizing: border-box;
    line-height: 18px;
  }

  .cnt {
    display: inline-block;
    min-width: 20px;
    height: 20px;
    padding: 0 6px;
    border-radius: 10px;
    background: var(--lk-accent);
    color: var(--lk-on-accent);
    font: 600 12px/20px var(--lk-font);
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
</style>
