<script lang="ts">
  // Вкладка «Заявки» (Фаза 57, UI-SPEC §2, §3, §4): панель списка, карточка и окно «Новая заявка».
  // Смонтирована, пока пользователь вошёл; прячет её App атрибутом hidden, поэтому состояние
  // переживает уход с вкладки.
  import { tick } from 'svelte';
  import { showChatToast } from '@trackly/chat/toast.svelte';
  import { refreshFeed, requestsFeed, setFeedGroup } from '@trackly/requests/feed.svelte';
  import { FORM_TEXTS } from '@trackly/requests/form/requestForm';
  import { clearRequestSearch } from '@trackly/requests/search.svelte';
  import { linkUserId } from '../../lib/linkUser.svelte';
  import { currentTab, openRequest, requestsNav } from '../../lib/requestsNav.svelte';
  import RequestCard from './RequestCard.svelte';
  import RequestCreateModal from './RequestCreateModal.svelte';
  import RequestsSidebar from './RequestsSidebar.svelte';

  let creating = $state(false);
  let view = $state<HTMLDivElement>();
  let opener: HTMLElement | null = null;

  // Форма прежнего пользователя следующему не достаётся.
  $effect(() => {
    void linkUserId();
    return () => (creating = false);
  });

  function create(): void {
    opener = document.activeElement as HTMLElement | null;
    creating = true;
  }

  async function close(): Promise<void> {
    creating = false;
    await tick();
    opener?.focus();
    // Кнопки могло не стать, или без связи она отключена.
    if (document.activeElement === document.body) view?.focus();
  }

  function done({ id, joined, late }: { id: number; joined: boolean; late: boolean }): void {
    showChatToast('info', joined ? FORM_TEXTS.done.joined : FORM_TEXTS.done.sent);
    if (late) {
      void refreshFeed();
      return;
    }
    creating = false;
    clearRequestSearch();
    if (requestsFeed.group === 'closed') setFeedGroup('active');
    else void refreshFeed();
    if (currentTab() === 'requests') openRequest(id, { focus: true });
    else {
      // Человек уже в другом разделе: заявка открыта, но экран у него не отнимается.
      requestsNav.requestId = id;
      requestsNav.jump = null;
    }
  }
</script>

<div class="requests" tabindex="-1" bind:this={view}>
  <RequestsSidebar oncreate={create} />
  <RequestCard oncreate={create} />
</div>

{#if creating}<RequestCreateModal onclose={close} ondone={done} />{/if}

<style lang="scss">
  .requests {
    flex: 1;
    display: flex;
    min-width: 0;
    min-height: 0;
    background: var(--lk-bg);
    color: var(--lk-text);

    &:focus-visible {
      outline: 2px solid var(--lk-focus);
      outline-offset: -2px;
    }
  }
</style>
