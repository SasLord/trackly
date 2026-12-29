<script lang="ts">
  // Вместо RequestThread в check-request-chat-tab: записывает монтирования и каждое значение jumpSeq.
  import { onDestroy } from 'svelte';

  const p = $props();
  const probe = (globalThis as unknown as { __h: { thread: (_p: unknown) => () => void } }).__h;
  onDestroy(probe.thread(p));
  $effect(() => {
    (probe as unknown as { jumps: unknown[] }).jumps.push([p.request.id, p.jumpSeq]);
  });
</script>
