<script lang="ts">
  import type { Snippet } from 'svelte';
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import { pluralizeRu } from '@trackly/kit/utils/pluralize';
  import type { ImConversation } from '../types';

  // Шапка беседы (UI-SPEC §6.4): аватар, название, строка «Диалог» / «Пользователь отключён» /
  // «N участников». Правый слот `actions` — место под кнопки «Участники» и «Ещё» (Планы 31, 32).
  let {
    conversation,
    actions,
  }: {
    conversation: ImConversation;
    actions?: Snippet<[ImConversation]>;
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
    <h2 class="title">{title}</h2>
    <div class="sub">{subtitle}</div>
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

  .sub {
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }

  .actions {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--lk-space-1);
  }
</style>
