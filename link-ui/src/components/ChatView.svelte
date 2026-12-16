<script lang="ts">
  // Экран чата Link: ChatShell (тосты внутри него); события сервера (trackly-event, trackly-resync)
  // доходят через connectWs, после ресинка список и лента перечитываются по im_sync.
  import { onDestroy, onMount } from 'svelte';
  import { connectWs } from '@trackly/transport/ws';
  import ChatShell from '@trackly/chat/components/ChatShell.svelte';

  let release: (() => void) | null = null;
  let destroyed = false;

  onMount(() => {
    void connectWs().then((rel) => {
      if (destroyed) rel();
      else release = rel;
    });
  });

  onDestroy(() => {
    destroyed = true;
    release?.();
  });
</script>

<div class="chat-view">
  <ChatShell />
</div>

<style lang="scss">
  .chat-view {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
</style>
