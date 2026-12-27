<script lang="ts">
  // Экран чата: остров ДС Link на всю область (UI-SPEC §14.1). Тема — Trackly, направление —
  // серверная настройка link_prefs_get (умолчание A); выбора направления в браузере нет (D-08, D-10).
  import { onMount } from 'svelte';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import { authStore } from '$lib/stores/auth.svelte';
  import { themeStore } from '@trackly/kit/stores/theme.svelte';
  import { apiCall } from '@trackly/transport/client';
  import LkRoot from '@trackly/link-design/LkRoot.svelte';
  import { DEFAULT_PREFS, normalizePrefs, type LinkPrefs } from '@trackly/link-design/prefs';
  import ChatShell from '@trackly/chat/components/ChatShell.svelte';
  import NotifyToastHost from '@trackly/chat/components/NotifyToastHost.svelte';
  import { dismissNotify } from '@trackly/chat/stores/notifier.svelte';
  import { presenceOf } from '@trackly/chat/stores/presence.svelte';
  import { setPresenceSource } from '@trackly/link-design/presence';
  import { browserToast, registerOpenHandler, targetConv } from './chatNotify.svelte';
  import { onPrefsSignal } from '@trackly/chat/stores/conversations.svelte';

  // Кружки присутствия на аватарах чата (D-09).
  setPresenceSource(presenceOf);

  let prefs = $state<LinkPrefs>(DEFAULT_PREFS);
  let alive = true;
  let shell: ChatShell | null = $state(null);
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
    // Беседа из уведомления браузера: отложенная просьба забирается при монтировании.
    const offOpen = registerOpenHandler((id) => shell?.openById(id));
    return () => {
      alive = false;
      off();
      offOpen();
    };
  });
</script>

<div class="chat-screen">
  {#if authStore.user?.role !== 'employee'}
    <!-- Ниже 1024px боковая панель Trackly спрятана: без шапки с «≡» из чата не выйти. -->
    <div class="narrow-header"><PageHeader title="Чат" /></div>
  {/if}
  <div class="island">
    <LkRoot dir={prefs.direction} theme={themeStore.resolved}>
      <ChatShell bind:this={shell} />
      <NotifyToastHost
        view={browserToast}
        onOpen={(it) => {
          const id = targetConv(it);
          if (id !== null) shell?.openById(id);
          dismissNotify(it.key);
        }}
        onClose={(it) => dismissNotify(it.key)}
      />
    </LkRoot>
  </div>
</div>

<style lang="scss">
  @use '@trackly/design/breakpoints' as bp;

  .chat-screen {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .island {
    flex: 1;
    min-height: 0;
  }

  @media (min-width: bp.$bp-lg) {
    .narrow-header {
      display: none;
    }
  }
</style>
