<script lang="ts">
  import type { Snippet } from 'svelte';
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import { pluralizeRu } from '@trackly/kit/utils/pluralize';
  import type { ImConversation } from '../types';

  // Шапка беседы (UI-SPEC §6.4): аватар, название, строка «Диалог» / «Пользователь отключён» /
  // «N участников». Правый слот `actions` — место под кнопки «Участники» и «Ещё» (Планы 31, 32).
  let {
    conversation,
    actions,
    onsubtitle,
  }: {
    conversation: ImConversation;
    actions?: Snippet<[ImConversation]>;
    /** Щелчок по строке «N участников» (открыть панель участников). */
    onsubtitle?: () => void;
  } = $props();

  const isRoom = $derived(conversation.kind === 'room');
  const title = $derived(
    (isRoom ? conversation.title : (conversation.peerFullName ?? conversation.title)) ?? '',
  );
  const avatarId = $derived(
    isRoom ? conversation.id : (conversation.peerUserId ?? conversation.id),
  );
  const subtitle = $derived(
    isRoom
      ? `${conversation.memberNames.length} ${pluralizeRu(conversation.memberNames.length, ['участник', 'участника', 'участников'])}`
      : conversation.readOnlyReason === 'peer_disabled'
        ? 'Пользователь отключён'
        : 'Диалог',
  );
</script>

<header class="head">
  <Avatar kind={isRoom ? 'room' : 'person'} name={title} id={avatarId} size={32} />
  <div class="txt">
    <h2 class="title">
      {#if conversation.muted}<span class="mute" title="Уведомления беседы отключены"
          ><Icon name="bell-off" size={14} /></span
        >{/if}{title}
    </h2>
    {#if onsubtitle && isRoom}
      <button type="button" class="sub link" onclick={onsubtitle}>{subtitle}</button>
    {:else}
      <div class="sub">{subtitle}</div>
    {/if}
  </div>
  <div class="actions">
    {@render actions?.(conversation)}
  </div>
</header>

<style>
  .head {
    flex: none;
    height: 56px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: var(--lk-space-3);
    padding: 0 var(--lk-space-4);
    border-bottom: 1px solid var(--lk-border);
  }

  .txt {
    flex: 1;
    min-width: 0;
  }

  .title {
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 16px;
    font-weight: 600;
    line-height: 20px;
    color: var(--lk-text);
  }

  .mute {
    display: inline-flex;
    vertical-align: -2px;
    margin-right: 4px;
    color: var(--lk-text-2);
  }

  .sub {
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    cursor: pointer;
    font: inherit;
    font-size: var(--lk-fs-caption);
  }

  .link:hover {
    text-decoration: underline;
  }

  .link:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .actions {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--lk-space-1);
  }
</style>
