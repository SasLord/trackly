<script lang="ts">
  // Вкладка «Заявки» (Фаза 57, UI-SPEC §2, §3, §4): панель списка, карточка и окно «Новая заявка».
  // Смонтирована, пока пользователь вошёл; прячет её App атрибутом hidden, поэтому состояние
  // переживает уход с вкладки.
  import { tick, untrack } from 'svelte';
  import { showChatToast } from '@trackly/chat/toast.svelte';
  import { setSurface } from '@trackly/link-design/surface';
  import { refreshFeed, requestsFeed, setFeedGroup } from '@trackly/requests/feed.svelte';
  import { FORM_TEXTS } from '@trackly/requests/form/requestForm';
  import { clearRequestSearch } from '@trackly/requests/search.svelte';
  import { linkUserId } from '../../lib/linkUser.svelte';
  import { currentTab, openRequest, requestsNav } from '../../lib/requestsNav.svelte';
  import RequestCard from './RequestCard.svelte';
  import RequestCreateModal from './RequestCreateModal.svelte';
  import RequestsSidebar from './RequestsSidebar.svelte';

  // Окна и меню заявок не остаются поверх «Чата» и «Модерации».
  setSurface(() => currentTab() === 'requests');

  let creating = $state(false);
  /** Форма с введённым убрана с экрана: «Создать заявку» вернёт её. */
  let shelved = $state(false);
  let form = $state<RequestCreateModal>();
  let view = $state<HTMLDivElement>();
  let opener: HTMLElement | null = null;

  // Форма прежнего пользователя следующему не достаётся.
  $effect(() => {
    void linkUserId();
    return () => {
      creating = false;
      shelved = false;
    };
  });

  // Перешли к заявке из уведомления: окно формы её не закрывает. До обновления экрана - иначе
  // окно успело бы показаться и забрать фокус.
  let focusSeen = untrack(() => requestsNav.focusAsked);
  $effect.pre(() => {
    const asked = requestsNav.focusAsked;
    untrack(() => {
      if (asked === focusSeen) return;
      focusSeen = asked;
      if (!creating) return;
      if (form?.isEmpty()) creating = false;
      else shelved = true;
    });
  });

  function create(): void {
    opener = document.activeElement as HTMLElement | null;
    creating = true;
    shelved = false;
  }

  async function close(): Promise<void> {
    creating = false;
    await tick();
    opener?.focus();
    // Кнопки могло не стать, или без связи она отключена.
    if (document.activeElement === document.body) view?.focus();
  }

  function done(result: { id: number; joined: boolean; late: boolean; shelved: boolean }): void {
    const { id, joined, late } = result;
    showChatToast('info', joined ? FORM_TEXTS.done.joined : FORM_TEXTS.done.sent);
    if (late) {
      // Закрытую раньше форму могла сменить новая: её не трогаем.
      if (result.shelved) creating = shelved = false;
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

{#if creating}
  <RequestCreateModal bind:this={form} {shelved} onclose={close} ondone={done} />
{/if}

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
