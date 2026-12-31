<script lang="ts">
  // Экран чата Link: ChatShell (тосты монтирует App — этот экран бывает скрыт); события сервера (trackly-event, trackly-resync)
  // доходят через connectWs, после ресинка список и лента перечитываются по im_sync.
  import { onDestroy, onMount } from 'svelte';
  import { connectWs } from '@trackly/transport/ws';
  import ChatShell from '@trackly/chat/components/ChatShell.svelte';
  import { setSurface } from '@trackly/link-design/surface';
  import { startNotifyBridge } from '../lib/notifyBridge.svelte';
  import { installLinkChatHost } from '../lib/chatHost';
  import { openOwnConversation, setConversationOpener } from '../lib/moderation.svelte';
  import {
    currentTab,
    openedRequest,
    openRequest,
    requestThreadVisible,
    showTab,
  } from '../lib/requestsNav.svelte';

  /** Щелчок по уведомлению о своём фото: «Настройки → Профиль». */
  let { onprofile }: { onprofile: () => void } = $props();

  // Хост чата ставится при инициализации, ДО монтирования ChatShell: дочерние onMount
  // в Svelte 5 идут раньше $effect родителя (App.svelte), и getChatHost() падал при входе.
  installLinkChatHost();
  // Окна и меню чата не остаются поверх «Заявок» и «Модерации».
  setSurface(() => currentTab() === 'chat');

  let release: (() => void) | null = null;
  let destroyed = false;
  let shell: ChatShell | null = $state(null);
  let stopBridge: (() => void) | null = null;
  let stopOpener: (() => void) | null = null;

  onMount(() => {
    // Уведомления: тосты, окно, системные уведомления, звук и трей (ALR-01).
    // Нажатие на уведомление уводит с «Модерации» в беседу (D-25) или в заявку (Фаза 57, D-22).
    stopBridge = startNotifyBridge(
      (id) => (id === null ? showTab('chat') : openOwnConversation(id)),
      () => onprofile(),
      {
        openRequest: (id, place) => openRequest(id, { ...place, focus: true }),
        openList: () => showTab('requests'),
        opened: openedRequest,
      },
    );
    // «Модерация»: своя беседа открывается здесь (D-25).
    stopOpener = setConversationOpener((id) => shell?.openById(id));
    void connectWs().then((rel) => {
      if (destroyed) rel();
      else release = rel;
    });
  });

  onDestroy(() => {
    destroyed = true;
    release?.();
    stopBridge?.();
    stopOpener?.();
  });
</script>

<div class="chat-view">
  <ChatShell
    bind:this={shell}
    externalToasts
    chatHidden={currentTab() !== 'chat'}
    suspended={requestThreadVisible()}
    onreveal={() => showTab('chat')}
  />
</div>

<style lang="scss">
  .chat-view {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
</style>
