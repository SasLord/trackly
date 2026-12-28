<script lang="ts">
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import LkRoot from '@trackly/link-design/LkRoot.svelte';
  import LinkMark from '@trackly/link-design/LinkMark.svelte';
  import { setTheme, themeStore } from '@trackly/kit/stores/theme.svelte';
  import AccountMenu from './components/AccountMenu.svelte';
  import AboutModal from './components/AboutModal.svelte';
  import SettingsModal from './components/SettingsModal.svelte';
  import OfflineBanner from './components/OfflineBanner.svelte';
  import UpdateRequiredBanner from './components/UpdateRequiredBanner.svelte';
  import ChatView from './components/ChatView.svelte';
  import ChatToastHost from '@trackly/chat/components/ChatToastHost.svelte';
  import NotifyToastHost from '@trackly/chat/components/NotifyToastHost.svelte';
  import {
    AVATAR_NOTICE_KEY,
    dismissNotify,
    raiseAvatarNotice,
  } from '@trackly/chat/stores/notifier.svelte';
  import { startAvatarNotice } from '@trackly/chat/avatar/notice';
  import { presenceOf } from '@trackly/chat/stores/presence.svelte';
  import { stopAllTyping } from '@trackly/chat/stores/typingSender';
  import { setPresenceSource } from '@trackly/link-design/presence';
  import { setAvatarSource } from '@trackly/link-design/avatarSource';
  import { avatarOf, startAvatars } from '@trackly/chat/stores/avatars.svelte';
  import { toastView } from './lib/notifyBridge.svelte';
  import ModBanner from './components/moderation/ModBanner.svelte';
  import ModerationScreen from './components/moderation/ModerationScreen.svelte';
  import { modeStore } from '@trackly/chatmod/modeStore.svelte';
  import {
    followLinkState,
    leaveModeration,
    moderation,
    moderationScreenOpen,
    onWindowHidden,
    onWindowShown,
    openModeration,
    openOwnConversation,
    startModeration,
  } from './lib/moderation.svelte';
  import ConnectingScreen from './components/ConnectingScreen.svelte';
  import SetupScreen from './components/SetupScreen.svelte';
  import PinMismatchScreen from './components/PinMismatchScreen.svelte';
  import LoginScreen from './components/LoginScreen.svelte';
  import { linkStore, screenFor } from './lib/linkState';
  import { linkPrefs } from './lib/linkPrefs';
  import { installLinkChatHost } from './lib/chatHost';
  import { linkUserId, linkUserName } from './lib/linkUser.svelte';
  import { chatUnreadConvs, startChatBoot, stopChatBoot } from './lib/chatBoot.svelte';

  const THEMES = [
    { key: 'light', label: 'Светлая', aria: 'Светлая тема' },
    { key: 'system', label: 'Системная', aria: 'Использовать системную тему' },
    { key: 'dark', label: 'Тёмная', aria: 'Тёмная тема' },
  ] as const;

  // Кружки присутствия на аватарах чата и модерации (D-09).
  setPresenceSource(presenceOf);
  // Фото людей там же (Фаза 55.3, D-16).
  setAvatarSource(avatarOf);

  let aboutOpen = $state(false);
  let settingsOpen = $state(false);
  /** Раздел, с которого открываются «Настройки»; undefined - последний открытый. */
  let settingsSection = $state<'profile' | undefined>(undefined);
  /** «Настройки → Профиль», в том числе поверх уже открытых на другом разделе. */
  async function openProfile() {
    if (settingsOpen) {
      settingsSection = undefined;
      await tick();
    }
    settingsSection = 'profile';
    settingsOpen = true;
  }
  const unlisteners: (() => void)[] = [];
  let destroyed = false;

  /** Подписка на событие Rust; после уничтожения компонента снимается сразу. */
  function subscribeNative(event: string, fn: (payload: unknown) => void) {
    void listen(event, (e) => fn(e.payload))
      .then((un) => {
        if (destroyed) un();
        else unlisteners.push(un);
      })
      .catch(() => {});
  }

  onMount(() => {
    void linkStore.init();
    // Событие из пункта «О программе» трея (Rust, без полезной нагрузки). Вне Tauri — нет-оп.
    if ('__TAURI_INTERNALS__' in window) {
      void listen('link-open-about', () => {
        aboutOpen = true;
      })
        .then((un) => {
          if (destroyed) un();
          else unlisteners.push(un);
        })
        .catch(() => {});
      // «Модерация»: окно ушло в трей — чужие тексты стираются; снова видно — перечитать.
      subscribeNative('link-window-hidden', () => {
        onWindowHidden();
        // «Закрыл окно» гасит набор сразу (D-16).
        stopAllTyping();
      });
      subscribeNative('link-window-focus', (visible) => {
        if (visible === true) onWindowShown();
      });
    }
  });

  onDestroy(() => {
    destroyed = true;
    for (const un of unlisteners) un();
  });

  const st = $derived($linkStore.state);
  const screen = $derived(screenFor(st));
  // Признак «трея нет» приходит из Rust, webview его не угадывает (D-20).
  const showQuit = $derived(!$linkStore.tray_available);
  const updateRequired = $derived($linkStore.update_required);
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
  // D-19: сигнал scope=prefs (запись из другого окна) перечитывает настройки.
  $effect(() => {
    if (st.kind !== 'connected') return;
    return linkPrefs.bindSignals();
  });
  // D-20, LNK-12: тема хранится на сервере; до входа и после выхода — «как в системе».
  // Шапка и «Настройки → Тема» пишут одно значение (linkPrefs.set), откат тоже доходит сюда.
  $effect(() => {
    setTheme($linkPrefs.theme);
  });
  function pickTheme(key: (typeof THEMES)[number]['key']) {
    setTheme(key);
    void linkPrefs.set({ theme: key });
  }
  // Чат живёт, пока пользователь вошёл (connected/offline): хост ставится один раз,
  // список бесед и счётчик запускаются и гасятся по входу/выходу.
  const inShell = $derived(st.kind === 'connected' || st.kind === 'offline');
  $effect(() => {
    if (!inShell) return;
    untrack(() => {
      installLinkChatHost();
      startChatBoot();
    });
    return () => stopChatBoot();
  });
  // Иначе «Настройки», открытые при выходе, сами появились бы у вошедшего следом.
  $effect(() => {
    if (!inShell) settingsOpen = false;
  });
  // Имя и id не теряются в offline: своё фото остаётся на месте.
  const accountId = $derived(linkUserId());
  const accountName = $derived(linkUserName());
  const account = $derived(
    accountId !== null && accountName !== null ? { id: accountId, name: accountName } : null,
  );
  // Версии фото и право менять своё - пока пользователь вошёл, в том числе на «Модерации» (D-16).
  // Стоит после установки хостов. resetUserScoped Link не зовёт, поэтому при смене учётной записи
  // стор останавливается (это его очищает) и запускается заново.
  $effect(() => {
    if (!inShell || accountId === null) return;
    return untrack(() => {
      // Показ идёт через уведомитель: ChatView запускает его в onMount, раньше этого эффекта.
      const stopNotice = startAvatarNotice(raiseAvatarNotice);
      const stopStore = startAvatars();
      return () => {
        stopStore();
        stopNotice();
        // Чужая карточка о фото вошедшему следом не достаётся.
        dismissNotify(AVATAR_NOTICE_KEY);
      };
    });
  });
  // «Модерация» (D-25): признак права и сверка режима. Эффект зависит только от canModerate,
  // который переживает offline (R-1, гейт check-mode-sync-effect).
  $effect(() => {
    followLinkState(st);
  });
  const canModerate = $derived(moderation.canModerate);
  $effect(() => {
    if (!canModerate) return;
    return startModeration();
  });
  const screenOpen = $derived(moderationScreenOpen());
  const investigationOn = $derived(canModerate && modeStore.state === 'on');
  const unread = $derived(chatUnreadConvs());
  const unreadLabel = $derived(unread > 99 ? '99+' : String(unread));
  const aboutServer = $derived('server' in st ? st.server : null);
</script>

<svelte:window onfocus={onWindowShown} />

<LkRoot dir={$linkPrefs.direction} theme={themeStore.resolved}>
  {#if screen === 'shell' && (st.kind === 'connected' || st.kind === 'offline')}
    <div
      class="shell"
      class:has-banner={st.kind === 'offline' || updateRequired || investigationOn}
    >
      <header class="topbar">
        <div class="logo-cell">
          <span class="mark"><LinkMark variant={$linkPrefs.icon} size={24} title="Link" /></span>
        </div>
        <div class="tabs-cell" role="tablist" aria-label="Разделы Link">
          <button
            type="button"
            role="tab"
            class="tab"
            class:away={screenOpen}
            aria-selected={!screenOpen}
            aria-label={unread > 0 ? `Чат, бесед с непрочитанным: ${unread}` : 'Чат'}
            onclick={leaveModeration}
          >
            Чат
            {#if unread > 0}<span class="pill" aria-hidden="true">{unreadLabel}</span>{/if}
          </button>
        </div>
        <AccountMenu
          userId={accountId}
          displayName={accountName}
          method={st.kind === 'connected' ? st.method : null}
          server={st.server}
          connection={st.kind === 'connected' ? 'connected' : 'offline'}
          {showQuit}
          onabout={() => (aboutOpen = true)}
          onsettings={() => {
            settingsSection = undefined;
            settingsOpen = true;
          }}
          onprofile={openProfile}
          {canModerate}
          onmoderation={openModeration}
        />
        <div class="theme-cell" role="group" aria-label="Переключение темы">
          {#each THEMES as t (t.key)}
            <button
              type="button"
              class="segment"
              class:active={themeStore.preference === t.key}
              aria-label={t.aria}
              aria-pressed={themeStore.preference === t.key}
              onclick={() => pickTheme(t.key)}>{t.label}</button
            >
          {/each}
        </div>
      </header>
      {#if st.kind === 'offline' || updateRequired || investigationOn}
        <div class="banners">
          {#if updateRequired}<UpdateRequiredBanner />{/if}
          {#if st.kind === 'offline'}<OfflineBanner />{/if}
          {#if investigationOn}<ModBanner />{/if}
        </div>
      {/if}
      <main class="content">
        <!-- Чат не выгружается: WebSocket, уведомления, трей и счётчик работают как обычно. -->
        <div class="chat-pane" hidden={screenOpen}>
          <ChatView onprofile={openProfile} />
        </div>
        {#if screenOpen}<ModerationScreen />{/if}
      </main>
    </div>
    <!-- Тосты и уведомления — вне скрываемого чата: видны и на «Модерации» (D-25). -->
    <NotifyToastHost
      view={toastView}
      onOpen={(it) => {
        const id = it.kind === 'summary' ? (it.summary?.targetConvId ?? null) : it.convId;
        if (it.kind === 'avatar') void openProfile();
        else if (id !== null) openOwnConversation(id);
        else leaveModeration();
        dismissNotify(it.key);
      }}
      onClose={(it) => dismissNotify(it.key)}
    />
    <ChatToastHost />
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
  <SettingsModal
    open={settingsOpen && (st.kind === 'connected' || st.kind === 'offline')}
    offline={st.kind === 'offline'}
    platform={$linkStore.platform}
    initialSection={settingsSection}
    {account}
    onClose={() => (settingsOpen = false)}
  />
  <AboutModal open={aboutOpen} server={aboutServer} onClose={() => (aboutOpen = false)} />
</LkRoot>

<style lang="scss">
  :global(html, body, #app) {
    height: 100%;
    margin: 0;
  }

  .shell {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
    height: 100%;
    min-height: 0;
    overflow: hidden;
    background: var(--lk-bg);
    color: var(--lk-text);
  }

  .banners {
    grid-column: 1 / -1;
    display: grid;
    gap: var(--lk-space-1);
    /* Граница снизу, как у шапки сверху: плашки не сливаются с чатом (живая проверка ф.52). */
    border-bottom: 1px solid var(--lk-border);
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

    &.away {
      border-bottom-color: transparent;
      cursor: pointer;
    }
  }

  .pill {
    display: inline-block;
    margin-left: var(--lk-space-2);
    padding: 0 6px;
    min-width: 18px;
    border-radius: 9px;
    background: var(--lk-accent);
    color: var(--lk-on-accent);
    font-size: 12px;
    font-weight: 600;
    line-height: 18px;
    text-align: center;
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

  .content {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    overflow: hidden;
  }

  .chat-pane {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;

    // Без этого правила display:flex перебивает атрибут hidden.
    &[hidden] {
      display: none;
    }
  }
</style>
