<script lang="ts">
  // Вкладка «Модерация» (фаза 52, план 06; ADM-04, UI-SPEC §2): четыре подвкладки второго
  // уровня. Адрес `#/link?tab=moderation&mod=deleted|rooms|investigation|journal` через
  // replaceState; неизвестное значение ведёт на «Удалённые сообщения». id чужой беседы в адрес
  // НЕ кладётся (T-52-06-04): ссылкой нельзя миновать промежуточный экран.
  // Загрузки подвкладок отдельны от loadAll страницы Link: ошибка одной не портит соседние.
  import Tabs from '@trackly/kit/components/Tabs.svelte';
  import DeletedTab from './DeletedTab.svelte';
  import RoomsTab from './RoomsTab.svelte';
  import InvestigationTab from './InvestigationTab.svelte';
  import JournalTab from './JournalTab.svelte';
  import { foreignFeedUi } from '@trackly/chatmod/foreignFeedStore.svelte';
  import {
    MODERATION_LABEL,
    TAB_DELETED,
    TAB_ROOMS,
    TAB_INVESTIGATION,
    TAB_JOURNAL,
  } from '@trackly/chatmod/texts';

  type ModKey = 'deleted' | 'rooms' | 'investigation' | 'journal';

  const MOD_TABS = [
    { key: 'deleted', label: TAB_DELETED },
    { key: 'rooms', label: TAB_ROOMS },
    { key: 'investigation', label: TAB_INVESTIGATION },
    { key: 'journal', label: TAB_JOURNAL },
  ];

  function modFromHash(): ModKey {
    const m = /[?&]mod=(deleted|rooms|investigation|journal)\b/.exec(window.location.hash);
    return (m?.[1] as ModKey | undefined) ?? 'deleted';
  }

  let mod = $state<ModKey>(modFromHash());

  function onModChange(key: string) {
    const next: ModKey =
      key === 'rooms' || key === 'investigation' || key === 'journal' ? key : 'deleted';
    mod = next;
    window.history.replaceState(null, '', `#/link?tab=moderation&mod=${next}`);
  }
</script>

<div class="moderation-tab">
  <!-- Открытая чужая лента занимает всё место: подвкладки скрыты (UI-SPEC §5.4). -->
  {#if !foreignFeedUi.open}
    <div class="moderation-subtabs">
      <Tabs
        variant="underline"
        ariaLabel={MODERATION_LABEL}
        tabs={MOD_TABS}
        active={mod}
        onchange={onModChange}
      />
    </div>
  {/if}

  <div class="moderation-body">
    {#if mod === 'rooms'}
      <RoomsTab />
    {:else if mod === 'investigation'}
      <InvestigationTab />
    {:else if mod === 'journal'}
      <JournalTab />
    {:else}
      <DeletedTab />
    {/if}
  </div>
</div>

<style lang="scss">
  .moderation-tab {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
  }

  .moderation-subtabs {
    margin-top: var(--tr-space-md);
    margin-bottom: var(--tr-space-md);
  }

  .moderation-body {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
  }
</style>
