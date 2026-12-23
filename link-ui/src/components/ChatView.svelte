<script lang="ts">
  // Экран чата Link: ChatShell (тосты внутри него); события сервера (trackly-event, trackly-resync)
  // доходят через connectWs, после ресинка список и лента перечитываются по im_sync.
  import { onDestroy, onMount } from 'svelte';
  import { connectWs } from '@trackly/transport/ws';
  import ChatShell from '@trackly/chat/components/ChatShell.svelte';
  import NotifyToastHost from '@trackly/chat/components/NotifyToastHost.svelte';
  import { dismissNotify } from '@trackly/chat/stores/notifier.svelte';
  import { startNotifyBridge, toastView } from '../lib/notifyBridge.svelte';
  import { installLinkChatHost } from '../lib/chatHost';
  import { setConversationOpener } from '../lib/moderation.svelte';

  // Хост чата ставится при инициализации, ДО монтирования ChatShell: дочерние onMount
  // в Svelte 5 идут раньше $effect родителя (App.svelte), и getChatHost() падал при входе.
  installLinkChatHost();

  let release: (() => void) | null = null;
  let destroyed = false;
  let shell: ChatShell | null = $state(null);
  let stopBridge: (() => void) | null = null;
  let stopOpener: (() => void) | null = null;

  onMount(() => {
    // Уведомления: тосты, окно, системные уведомления, звук и трей (ALR-01).
    stopBridge = startNotifyBridge((id) => shell?.openById(id));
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
  <ChatShell bind:this={shell} />
</div>
<NotifyToastHost
  view={toastView}
  onOpen={(it) => {
    const id = it.kind === 'summary' ? (it.summary?.targetConvId ?? null) : it.convId;
    if (id !== null) shell?.openById(id);
    dismissNotify(it.key);
  }}
  onClose={(it) => dismissNotify(it.key)}
/>

<style lang="scss">
  .chat-view {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
</style>
