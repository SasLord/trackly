<script lang="ts">
  // UI-SPEC §13.3: полоса «К чату» или «К заявкам», вкладки и тело «Модерации». Esc экран не закрывает.
  import { tick } from 'svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import {
    MODERATION_LABEL,
    TAB_DELETED,
    TAB_INVESTIGATION,
    TAB_JOURNAL,
    TAB_ROOMS,
  } from '@trackly/chatmod/texts';
  import { foreignFeedUi } from '@trackly/chatmod/foreignFeedStore.svelte';
  import { leaveModeration, moderation, type ModTab } from '../../lib/moderation.svelte';
  import { requestsNav } from '../../lib/requestsNav.svelte';
  import DeletedTab from './DeletedTab.svelte';
  import InvestigationTab from './InvestigationTab.svelte';
  import JournalTab from './JournalTab.svelte';
  import RoomsTab from './RoomsTab.svelte';

  const TABS: { key: ModTab; label: string }[] = [
    { key: 'deleted', label: TAB_DELETED },
    { key: 'rooms', label: TAB_ROOMS },
    { key: 'investigation', label: TAB_INVESTIGATION },
    { key: 'journal', label: TAB_JOURNAL },
  ];

  let tablist = $state<HTMLDivElement | null>(null);

  async function onKey(e: KeyboardEvent) {
    const at = TABS.findIndex((t) => t.key === moderation.tab);
    let next: number;
    if (e.key === 'ArrowRight') next = (at + 1) % TABS.length;
    else if (e.key === 'ArrowLeft') next = (at - 1 + TABS.length) % TABS.length;
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = TABS.length - 1;
    else return;
    e.preventDefault();
    moderation.tab = TABS[next].key;
    await tick();
    tablist?.querySelector<HTMLButtonElement>('[aria-selected="true"]')?.focus();
  }
</script>

<section class="moderation" aria-label={MODERATION_LABEL}>
  <!-- Открыта чужая лента: полосу даёт она сама, вкладки скрыты. Тело не пересоздаётся. -->
  {#if !foreignFeedUi.open}
    <div class="strip">
      <LkButton variant="ghost" onclick={leaveModeration}>
        <span class="back-icon"><Icon name="chevron-down" size={16} /></span>
        {requestsNav.tab === 'requests' ? 'К заявкам' : 'К чату'}
      </LkButton>
      <h1>{MODERATION_LABEL}</h1>
    </div>
    <div class="tabs" role="tablist" aria-label={MODERATION_LABEL} bind:this={tablist}>
      {#each TABS as t (t.key)}
        <button
          type="button"
          role="tab"
          class="tab"
          aria-selected={moderation.tab === t.key}
          tabindex={moderation.tab === t.key ? 0 : -1}
          onclick={() => (moderation.tab = t.key)}
          onkeydown={onKey}>{t.label}</button
        >
      {/each}
    </div>
  {/if}
  <div class="body" class:full={foreignFeedUi.open} role="tabpanel">
    {#if moderation.offline}
      <p class="offline">Нет связи с сервером — действия модерации недоступны.</p>
    {/if}
    {#if moderation.hidden}
      <!-- Окно в трее: вкладка размонтирована, чужих текстов в DOM нет. -->
      <div class="waiting"><LkSpinner size={24} /></div>
    {:else if moderation.tab === 'deleted'}
      <DeletedTab />
    {:else if moderation.tab === 'rooms'}
      <RoomsTab />
    {:else if moderation.tab === 'investigation'}
      <InvestigationTab />
    {:else}
      <JournalTab />
    {/if}
  </div>
</section>

<style lang="scss">
  .moderation {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--lk-bg);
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

    h1 {
      margin: 0;
      font-size: 16px;
      font-weight: 600;
      color: var(--lk-text);
    }
  }

  .back-icon {
    display: inline-flex;
    transform: rotate(90deg);
  }

  .tabs {
    flex: none;
    display: flex;
    gap: var(--lk-space-4);
    height: 40px;
    padding: 0 var(--lk-space-4);
    border-bottom: 1px solid var(--lk-border);
    background: var(--lk-surface);
  }

  .tab {
    height: 100%;
    padding: 0;
    border: 0;
    border-bottom: 2px solid transparent;
    background: transparent;
    color: var(--lk-text-2);
    font: inherit;
    font-size: var(--lk-fs-body);
    white-space: nowrap;
    cursor: pointer;

    &:hover {
      color: var(--lk-text);
    }

    &[aria-selected='true'] {
      border-bottom-color: var(--lk-accent);
      color: var(--lk-text);
      font-weight: 600;
    }
  }

  .body {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-2);
    min-height: 0;
    padding: var(--lk-space-4) 24px;

    @media (max-width: 859px) {
      padding: var(--lk-space-4);
    }
  }

  .body.full {
    gap: 0;
    padding: 0;

    .offline {
      padding: var(--lk-space-1) var(--lk-space-4);
    }
  }

  .offline {
    margin: 0;
    font-size: var(--lk-fs-body);
    color: var(--lk-text-2);
  }

  .waiting {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }
</style>
