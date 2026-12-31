<script lang="ts">
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LinkMark from '@trackly/link-design/LinkMark.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import { byChar, normalizeEmojiChar, svgUrl } from '../emoji/emojiSet';
  import { authorOf, cardModel, clip, type NotifyItem } from '../policies/notifyCards';

  // Карточка уведомления всех видов (Phase 51, D-11/D-13/D-17, UI-SPEC §4.2, §4.3).
  // Один компонент для тоста окна Link, окна уведомления и браузерного Trackly.
  // Текст — только интерполяция (T-51-19-01).
  let {
    item,
    showHeader = false,
    icon = 3,
    onOpen,
    onRead,
    onClose,
  }: {
    item: NotifyItem;
    showHeader?: boolean;
    icon?: 1 | 2 | 3;
    onOpen: (item: NotifyItem) => void;
    onRead?: (item: NotifyItem) => void;
    onClose: (item: NotifyItem) => void;
  } = $props();

  const m = $derived(cardModel(item));
  const isSummary = $derived(item.kind === 'summary');
  const isReaction = $derived(item.kind === 'reaction');
  const isCount = $derived(item.kind === 'message' || item.kind === 'request_event');
  const emojiUrl = $derived.by(() => {
    if (!isReaction || !item.emoji) return '';
    const e = byChar.get(normalizeEmojiChar(item.emoji));
    return e ? svgUrl(e.hex) : '';
  });
  const reactionTail = $derived(`на «${item.text}»`);
  const time = $derived(
    new Date(item.createdAt).toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' }),
  );
  const aria = $derived(
    `${m.title}${m.roomLine ? ` ${m.roomLine}` : ''}${m.label ? `, ${m.label}` : ''}`,
  );
  const attachment = $derived(
    !!item.attachmentName && !item.text.trim() && !item.isImage && !isReaction,
  );

  function onKey(e: KeyboardEvent) {
    if (e.target !== e.currentTarget) return;
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      onOpen(item);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      onClose(item);
    }
  }
</script>

<!-- Карточка — группа с вложенными кнопками: role=button вложить нельзя, клавиатура — на самой группе. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="lk-nt"
  class:ment={m.bar}
  role="group"
  tabindex={0}
  aria-label={aria}
  onclick={() => onOpen(item)}
  onkeydown={onKey}
>
  {#if showHeader}
    <div class="top">
      <LinkMark variant={icon} size={12} />
      <span>Trackly Link</span>
      <span class="tm">{time}</span>
    </div>
  {/if}
  <div class="r1">
    {#if !isSummary}
      <Avatar
        kind={item.convEveryone
          ? 'everyone'
          : item.kind === 'added' || item.convKind === 'room'
            ? 'room'
            : 'person'}
        name={item.kind === 'added' ? item.convTitle : authorOf(item)}
        id={item.kind === 'added' || item.convKind === 'room'
          ? item.convId
          : (item.authorUserId ?? item.authorName)}
        size={32}
        presence={false}
        photo={item.authorUserId != null}
      />
    {/if}
    <span class="who">{m.title}</span>
    <button
      type="button"
      class="x"
      title="Закрыть"
      aria-label="Закрыть"
      onclick={(e) => {
        e.stopPropagation();
        onClose(item);
      }}
    >
      <Icon name="close" size={16} />
    </button>
  </div>
  {#if m.label}
    <div class="lb" class:cnt={isCount}>{m.label}</div>
  {/if}
  {#if m.roomLine}
    <div class="rm">{m.roomLine}</div>
  {/if}
  {#if isReaction}
    <div class="tx">
      {#if emojiUrl}
        <img class="emoji" src={emojiUrl} alt={item.emoji ?? ''} width="16" height="16" />
      {:else}{item.emoji ?? ''}{/if}
      {clip(reactionTail)}
    </div>
  {:else if m.text}
    <div class="tx" class:att={attachment}>{m.text}</div>
  {/if}
  {#if m.canRead && onRead}
    <div class="ft">
      <LkButton
        variant="secondary"
        onclick={(e: MouseEvent) => {
          e.stopPropagation();
          onRead(item);
        }}>{m.actionLabel}</LkButton
      >
    </div>
  {:else if isSummary}
    <div class="ft">
      <LkButton
        variant="secondary"
        onclick={(e: MouseEvent) => {
          e.stopPropagation();
          onOpen(item);
        }}>{m.actionLabel}</LkButton
      >
    </div>
  {/if}
</div>

<style>
  .lk-nt {
    position: relative;
    display: grid;
    gap: var(--lk-space-1);
    width: 100%;
    box-sizing: border-box;
    padding: var(--lk-space-3) var(--lk-space-4);
    background: var(--lk-surface);
    color: var(--lk-text);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-lg);
    box-shadow: var(--lk-shadow-2);
    font-size: var(--lk-fs-body);
    line-height: 1.4;
    text-align: left;
    cursor: pointer;
  }

  .lk-nt.ment {
    border-left: 3px solid var(--lk-mention-bar);
    padding-left: 14px;
  }

  .lk-nt:focus-visible {
    outline: 2px solid var(--lk-focus);
    outline-offset: 2px;
  }

  .top {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-3);
  }

  .tm {
    margin-left: auto;
    font-variant-numeric: tabular-nums;
  }

  .r1 {
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    min-width: 0;
  }

  .who {
    flex: 1;
    min-width: 0;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .x {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    margin-right: calc(-1 * var(--lk-space-2));
    border: 0;
    background: transparent;
    color: var(--lk-text-2);
    border-radius: var(--lk-radius-sm);
    cursor: pointer;
  }

  .x:hover {
    background: var(--lk-sunken);
  }

  .x:focus-visible {
    outline: 2px solid var(--lk-focus);
    outline-offset: 2px;
  }

  .lb,
  .rm {
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
    overflow-wrap: anywhere;
  }

  .lb {
    font-weight: 600;
  }

  .lb.cnt {
    color: var(--lk-accent-text);
  }

  .tx {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }

  .tx.att {
    color: var(--lk-text-2);
    font-size: var(--lk-fs-caption);
  }

  .emoji {
    vertical-align: text-bottom;
  }

  .ft {
    display: flex;
    justify-content: flex-end;
    margin-top: var(--lk-space-1);
  }
</style>
