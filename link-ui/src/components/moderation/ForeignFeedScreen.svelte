<script lang="ts">
  // Открытая чужая лента в Link (фаза 52, план 49; D-25, ADM-04, ADM-05, UI-SPEC §5.4, §13.6).
  // Здесь только полоса Link (назад, путь, «Обновить») и тосты; сама лента — общее тело
  // ForeignFeedBody со своим изолированным стором. Остров ДС Link уже снаружи (App), сторов чата
  // Link этот экран не касается.
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import { showChatToast } from '@trackly/chat/toast.svelte';
  import ForeignFeedBody from '@trackly/chatmod/ForeignFeedBody.svelte';
  import type { ModConversationOpenResponse } from '@trackly/chatmod/modApi';
  import {
    BACK_TO_LIST,
    MODERATION_LABEL,
    REFRESH_BUTTON,
    TAB_INVESTIGATION,
  } from '@trackly/chatmod/texts';
  import { moderation } from '../../lib/moderation.svelte';

  interface Props {
    /** Результат открытия беседы (запись в журнале уже сделана карточкой «Открыть беседу»). */
    opened: ModConversationOpenResponse;
    /** «К списку бесед». Esc ленту не закрывает. */
    onBack: () => void;
  }
  const { opened, onBack }: Props = $props();

  const PATH = `${MODERATION_LABEL} · ${TAB_INVESTIGATION}`;

  let body = $state<ReturnType<typeof ForeignFeedBody> | null>(null);
  let refreshing = $state(false);

  // Связь восстановилась: лента перечитывается (записи в журнал это не создаёт).
  let seen = moderation.reload;
  $effect(() => {
    const now = moderation.reload;
    if (now === seen) return;
    seen = now;
    void body?.refresh();
  });

  function toast(kind: 'success' | 'error', text: string): void {
    showChatToast(kind === 'error' ? 'error' : 'info', text);
  }
</script>

<div class="foreign-screen">
  <div class="strip">
    <LkButton variant="ghost" onclick={onBack}>
      <span class="back-icon"><Icon name="chevron-down" size={16} /></span>
      {BACK_TO_LIST}
    </LkButton>
    <span class="path" title={PATH}>{PATH}</span>
    <LkButton
      variant="ghost"
      loading={refreshing}
      disabled={moderation.offline}
      onclick={() => void body?.refresh()}>{REFRESH_BUTTON}</LkButton
    >
  </div>
  <div class="feed">
    <ForeignFeedBody
      bind:this={body}
      bind:refreshing
      {opened}
      onToast={toast}
      disabled={moderation.offline}
    />
  </div>
</div>

<style>
  .foreign-screen {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
  }

  .strip {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
    height: 48px;
    padding: 0 var(--lk-space-4);
    border-bottom: 1px solid var(--lk-border);
    background: var(--lk-surface);
  }

  .back-icon {
    display: inline-flex;
    transform: rotate(90deg);
  }

  .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--lk-text-2);
    font-size: 14px;
  }

  @media (max-width: 859px) {
    /* Путь скрыт, но место остаётся: «Обновить» держится у правого края. */
    .path {
      visibility: hidden;
    }
  }

  .feed {
    flex: 1;
    min-height: 0;
  }
</style>
