<script lang="ts">
  // Экран чата: остров ДС Link на всю область (UI-SPEC §14.1). Тема — Trackly, направление —
  // серверная настройка link_prefs_get (умолчание A); выбора направления в браузере нет (D-08, D-10).
  import { onMount } from 'svelte';
  import { themeStore } from '@trackly/kit/stores/theme.svelte';
  import { apiCall } from '@trackly/transport/client';
  import LkRoot from '@trackly/link-design/LkRoot.svelte';
  import { DEFAULT_PREFS, normalizePrefs, type LinkPrefs } from '@trackly/link-design/prefs';
  import ChatShell from '@trackly/chat/components/ChatShell.svelte';
  import { onPrefsSignal } from '@trackly/chat/stores/conversations.svelte';

  let prefs = $state<LinkPrefs>(DEFAULT_PREFS);
  let alive = true;
  let seq = 0;

  async function loadPrefs(): Promise<void> {
    const mine = ++seq;
    try {
      const res = await apiCall<unknown>('link_prefs_get', {});
      if (alive && mine === seq) prefs = normalizePrefs(res);
    } catch {
      // ошибка чтения: остаётся направление по умолчанию, без сообщения
    }
  }

  onMount(() => {
    void loadPrefs();
    const off = onPrefsSignal(() => void loadPrefs());
    return () => {
      alive = false;
      off();
    };
  });
</script>

<div class="chat-screen">
  <LkRoot dir={prefs.direction} theme={themeStore.resolved}>
    <ChatShell />
  </LkRoot>
</div>

<style lang="scss">
  .chat-screen {
    height: 100%;
    min-height: 0;
  }
</style>
