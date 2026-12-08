<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import LkRoot from '@trackly/link-design/LkRoot.svelte';
  import LinkMark from '@trackly/link-design/LinkMark.svelte';
  import { setTheme, themeStore } from '@trackly/kit/stores/theme.svelte';
  import AccountMenu from './components/AccountMenu.svelte';
  import AboutModal from './components/AboutModal.svelte';
  import OfflineBanner from './components/OfflineBanner.svelte';
  import ConnectingScreen from './components/ConnectingScreen.svelte';
  import SetupScreen from './components/SetupScreen.svelte';
  import PinMismatchScreen from './components/PinMismatchScreen.svelte';
  import LoginScreen from './components/LoginScreen.svelte';
  import { linkStore, screenFor } from './lib/linkState';
  import { linkPrefs } from './lib/linkPrefs';

  const THEMES = [
    { key: 'light', label: 'Светлая', aria: 'Светлая тема' },
    { key: 'system', label: 'Системная', aria: 'Использовать системную тему' },
    { key: 'dark', label: 'Тёмная', aria: 'Тёмная тема' },
  ] as const;

  let aboutOpen = $state(false);
  let unlistenAbout: (() => void) | null = null;
  let destroyed = false;

  onMount(() => {
    void linkStore.init();
    // Событие из пункта «О программе» трея (Rust, без полезной нагрузки). Вне Tauri — нет-оп.
    if ('__TAURI_INTERNALS__' in window) {
      void listen('link-open-about', () => {
        aboutOpen = true;
      })
        .then((un) => {
          if (destroyed) un();
          else unlistenAbout = un;
        })
        .catch(() => {});
    }
  });

  onDestroy(() => {
    destroyed = true;
    unlistenAbout?.();
  });

  const st = $derived($linkStore.state);
  const screen = $derived(screenFor(st));
  // Признак «трея нет» приходит из Rust, webview его не угадывает (D-20).
  const showQuit = $derived(!$linkStore.tray_available);
  const resetAvailable = $derived($linkStore.reset_available);
  // D-09: оформление читается один раз при входе; до входа и после выхода умолчания.
  $effect(() => {
    const kind = st.kind;
    untrack(() => {
      if (kind === 'connected') void linkPrefs.refresh();
      else if (kind === 'needs_setup' || kind === 'needs_login' || kind === 'revoked')
        linkPrefs.reset();
    });
  });
  const aboutServer = $derived('server' in st ? st.server : null);
</script>

<LkRoot dir={$linkPrefs.direction} theme={themeStore.resolved}>
  {#if screen === 'shell' && (st.kind === 'connected' || st.kind === 'offline')}
    <div class="shell" class:has-banner={st.kind === 'offline'}>
      <header class="topbar">
        <div class="logo-cell">
          <span class="mark"><LinkMark variant={$linkPrefs.icon} size={24} title="Link" /></span>
        </div>
        <div class="tabs-cell" role="tablist" aria-label="Разделы Link">
          <button type="button" role="tab" class="tab" aria-selected="true">Чат</button>
        </div>
        <AccountMenu
          displayName={st.kind === 'connected' ? st.user.display_name : null}
          method={st.kind === 'connected' ? st.method : null}
          server={st.server}
          connection={st.kind === 'connected' ? 'connected' : 'offline'}
          {showQuit}
          onabout={() => (aboutOpen = true)}
        />
        <div class="theme-cell" role="group" aria-label="Переключение темы">
          {#each THEMES as t (t.key)}
            <button
              type="button"
              class="segment"
              class:active={themeStore.preference === t.key}
              aria-label={t.aria}
              aria-pressed={themeStore.preference === t.key}
              onclick={() => setTheme(t.key)}>{t.label}</button
            >
          {/each}
        </div>
      </header>
      {#if st.kind === 'offline'}
        <OfflineBanner />
      {/if}
      <aside class="sidebar" aria-label="Список бесед">
        <p class="sidebar-stub">Беседы появятся здесь</p>
      </aside>
      <main class="content">
        <div class="stub">
          <p class="stub-text">Здесь скоро будет чат</p>
        </div>
      </main>
    </div>
  {:else if st.kind === 'needs_setup'}
    <div class="screen"><SetupScreen {showQuit} /></div>
  {:else if st.kind === 'pin_mismatch'}
    <div class="screen">
      <PinMismatchScreen
        server={st.server}
        expected={st.expected}
        got={st.got}
        {showQuit}
        {resetAvailable}
      />
    </div>
  {:else if st.kind === 'needs_login' || st.kind === 'revoked'}
    <div class="screen">
      <LoginScreen
        linkState={st}
        secretsPersistent={$linkStore.secrets_persistent}
        platform={$linkStore.platform}
        {showQuit}
        {resetAvailable}
      />
    </div>
  {:else}
    <div class="screen"><ConnectingScreen {showQuit} /></div>
  {/if}
  <AboutModal open={aboutOpen} server={aboutServer} onClose={() => (aboutOpen = false)} />
</LkRoot>

<style lang="scss">
  :global(html, body, #app) {
    height: 100%;
    margin: 0;
  }

  .shell {
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
    height: 100%;
    min-height: 0;
    overflow: hidden;
    background: var(--lk-bg);
    color: var(--lk-text);
  }

  .shell.has-banner {
    grid-template-rows: auto auto minmax(0, 1fr);
  }

  .screen {
    height: 100%;
    overflow-y: auto;
    background: var(--lk-bg);
  }

  .topbar {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: var(--lk-space-4);
    padding: 0 var(--lk-space-4);
    height: 56px;
    border-bottom: 1px solid var(--lk-border);
    background: var(--lk-surface);
  }

  .logo-cell {
    flex: none;
    display: flex;
    align-items: center;
  }

  .mark {
    color: var(--lk-accent);
    display: inline-flex;
  }

  .tabs-cell {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    height: 100%;
  }

  .tab {
    height: 100%;
    padding: 0 var(--lk-space-4);
    border: 0;
    border-bottom: 2px solid var(--lk-accent);
    background: transparent;
    color: var(--lk-text);
    font: inherit;
    font-weight: 600;
    cursor: default;
  }

  .theme-cell {
    flex: none;
    display: flex;
    gap: 2px;
    padding: 2px;
    background: var(--lk-sunken);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
  }

  .segment {
    height: 26px;
    padding: 0 var(--lk-space-2);
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text-2);
    font: inherit;
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    cursor: pointer;

    &:hover:not(.active) {
      color: var(--lk-text);
    }

    &.active {
      background: var(--lk-surface);
      color: var(--lk-text);
      box-shadow: var(--lk-shadow-1);
    }
  }

  .sidebar {
    height: 100%;
    min-height: 0;
    overflow-y: auto;
    padding: var(--lk-space-4);
    border-right: 1px solid var(--lk-border);
    background: var(--lk-sunken);
  }

  .sidebar-stub {
    margin: 0;
    color: var(--lk-text-3);
    font-size: var(--lk-fs-caption);
  }

  .content {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    overflow: hidden;
  }

  .stub {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .stub-text {
    margin: 0;
    color: var(--lk-text-2);
    font-size: var(--lk-fs-heading);
  }
</style>
