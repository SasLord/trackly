<script lang="ts">
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import LkRoot from '@trackly/link-design/LkRoot.svelte';
  import LinkMark from '@trackly/link-design/LinkMark.svelte';
  import { setTheme, themeStore } from '@trackly/kit/stores/theme.svelte';
  import { focusFromKeyboard } from '@trackly/kit/utils/focusGuard';
  import AccountMenu from './components/AccountMenu.svelte';
  import ThemeSwitch from './components/ThemeSwitch.svelte';
  import AboutModal from './components/AboutModal.svelte';
  import SettingsModal from './components/SettingsModal.svelte';
  import OfflineBanner from './components/OfflineBanner.svelte';
  import UpdateRequiredBanner from './components/UpdateRequiredBanner.svelte';
  import ChatView from './components/ChatView.svelte';
  import RequestsView from './components/requests/RequestsView.svelte';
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
  import { unreadRequestCount } from '@trackly/requests/chat/unreadStore.svelte';
  import { openNotify, toastView } from './lib/notifyBridge.svelte';
  import ModBanner from './components/moderation/ModBanner.svelte';
  import ModerationScreen from './components/moderation/ModerationScreen.svelte';
  import { modeStore } from '@trackly/chatmod/modeStore.svelte';
  import {
    followLinkState,
    moderation,
    moderationScreenOpen,
    onWindowHidden,
    onWindowShown,
    openModeration,
    startModeration,
  } from './lib/moderation.svelte';
  import {
    currentTab,
    requestsNav,
    requestThreadVisible,
    showTab,
    type LinkTab,
  } from './lib/requestsNav.svelte';
  import ConnectingScreen from './components/ConnectingScreen.svelte';
  import SetupScreen from './components/SetupScreen.svelte';
  import PinMismatchScreen from './components/PinMismatchScreen.svelte';
  import LoginScreen from './components/LoginScreen.svelte';
  import { linkStore, screenFor } from './lib/linkState';
  import { linkPrefs } from './lib/linkPrefs';
  import { installLinkChatHost } from './lib/chatHost';
  import { linkUserId, linkUserName, startLinkUser } from './lib/linkUser.svelte';
  import {
    chatUnreadConvs,
    resetUserData,
    startChatBoot,
    stopChatBoot,
  } from './lib/chatBoot.svelte';

  // Кружки присутствия на аватарах чата и модерации (D-09).
  setPresenceSource(presenceOf);
  // Фото людей там же (Фаза 55.3, D-16).
  setAvatarSource(avatarOf);
  // До первого экрана: иначе id вошедшего появился бы уже после монтирования «Чата».
  startLinkUser();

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
        if (typeof visible === 'boolean') nativeFocus = visible;
        syncWindow();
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
  function pickTheme(key: 'system' | 'light' | 'dark') {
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
  // Смена пользователя или выход: сторы забывают прежнего ДО обновления экранов. Уходя с экрана,
  // «Чат» сохраняет черновик и место, а записались бы они уже следующему ($effect.pre, как в Trackly).
  let lastUserId: number | null = null;
  $effect.pre(() => {
    const id = accountId;
    untrack(() => {
      if (lastUserId !== null && lastUserId !== id) {
        linkPrefs.reset();
        resetUserData();
      }
      lastUserId = id;
    });
  });
  // Версии фото и право менять своё - пока пользователь вошёл, в том числе на «Модерации» (D-16).
  // Стоит после установки хостов. При смене учётной записи запускается заново.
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
  const tabNow = $derived(currentTab());
  const unread = $derived(chatUnreadConvs());
  /** Окно видимо и в фокусе: только тогда открытый чат заявки не входит в счётчик, как и беседа. */
  // Фокус от Rust главнее DOM, как в notifyBridge: в WebView2 после показа из трея DOM-фокус
  // запаздывает, и вкладка с треем показывали бы разное.
  let nativeFocus: boolean | null = null;
  let windowActive = $state(isWindowActive());
  function isWindowActive(): boolean {
    return nativeFocus ?? (document.visibilityState === 'visible' && document.hasFocus());
  }
  function syncWindow() {
    windowActive = isWindowActive();
  }
  const unreadRequests = $derived(
    unreadRequestCount(windowActive && requestThreadVisible() ? requestsNav.requestId : null),
  );
  const TABS: LinkTab[] = ['chat', 'requests'];
  let tablist = $state<HTMLDivElement | null>(null);
  async function onTabKey(e: KeyboardEvent) {
    const at = TABS.indexOf(requestsNav.tab);
    let next: number;
    if (e.key === 'ArrowRight') next = (at + 1) % TABS.length;
    else if (e.key === 'ArrowLeft') next = (at - 1 + TABS.length) % TABS.length;
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = TABS.length - 1;
    else return;
    e.preventDefault();
    showTab(TABS[next]);
    await tick();
    focusFromKeyboard(tablist?.querySelector<HTMLButtonElement>('[aria-selected="true"]'));
  }
  /** Файл несут мимо места, где его ждут: иначе webview мог бы открыть его вместо Link. */
  function refuseStrayFiles(e: globalThis.DragEvent) {
    if (e.defaultPrevented || !e.dataTransfer?.types.includes('Files')) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'none';
  }
  const aboutServer = $derived('server' in st ? st.server : null);
</script>

<svelte:window
  ondragover={refuseStrayFiles}
  ondrop={refuseStrayFiles}
  onfocus={() => {
    syncWindow();
    onWindowShown();
  }}
  onblur={syncWindow}
/>
<svelte:document onvisibilitychange={syncWindow} />

{#snippet pill(n: number)}
  {#if n > 0}<span class="pill" aria-hidden="true">{n > 99 ? '99+' : n}</span>{/if}
{/snippet}

<LkRoot dir={$linkPrefs.direction} theme={themeStore.resolved}>
  {#if screen === 'shell' && (st.kind === 'connected' || st.kind === 'offline')}
    <div
      class="shell"
      class:has-banner={st.kind === 'offline' || updateRequired || investigationOn}
    >
      <header class="topbar">
        <div class="logo-cell">
          <span class="mark"><LinkMark variant={$linkPrefs.icon} size={24} /></span>
          <span class="word">Link</span>
        </div>
        <div class="tabs-cell" role="tablist" aria-label="Разделы Link" bind:this={tablist}>
          <!-- На «Модерации» не выбрана ни одна; Tab ведёт на ту, с которой ушли. -->
          <button
            type="button"
            role="tab"
            id="link-tab-chat"
            class="tab"
            aria-selected={tabNow === 'chat'}
            aria-controls="link-panel-chat"
            tabindex={requestsNav.tab === 'chat' ? 0 : -1}
            aria-label={unread > 0 ? `Чат, бесед с непрочитанным: ${unread}` : 'Чат'}
            onclick={() => showTab('chat')}
            onkeydown={onTabKey}
          >
            Чат
            {@render pill(unread)}
          </button>
          <button
            type="button"
            role="tab"
            id="link-tab-requests"
            class="tab"
            aria-selected={tabNow === 'requests'}
            aria-controls="link-panel-requests"
            tabindex={requestsNav.tab === 'requests' ? 0 : -1}
            aria-label={unreadRequests > 0
              ? `Заявки, с непрочитанным: ${unreadRequests}`
              : 'Заявки'}
            onclick={() => showTab('requests')}
            onkeydown={onTabKey}
          >
            Заявки
            {@render pill(unreadRequests)}
          </button>
        </div>
        <ThemeSwitch value={themeStore.preference} onpick={pickTheme} />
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
      </header>
      {#if st.kind === 'offline' || updateRequired || investigationOn}
        <div class="banners">
          {#if updateRequired}<UpdateRequiredBanner />{/if}
          {#if st.kind === 'offline'}<OfflineBanner />{/if}
          {#if investigationOn}<ModBanner />{/if}
        </div>
      {/if}
      <main class="content">
        <!-- Обе вкладки не выгружаются: WebSocket, уведомления, трей и счётчики работают как обычно,
             а место, фильтр и черновик ждут возвращения (D-15). -->
        <div
          class="pane"
          id="link-panel-chat"
          role="tabpanel"
          aria-labelledby="link-tab-chat"
          hidden={tabNow !== 'chat'}
        >
          <!-- Открытая беседа и мост уведомлений живут в компоненте: следующему они новые. -->
          {#key accountId}<ChatView onprofile={openProfile} />{/key}
        </div>
        <div
          class="pane"
          id="link-panel-requests"
          role="tabpanel"
          aria-labelledby="link-tab-requests"
          hidden={tabNow !== 'requests'}
        >
          <RequestsView />
        </div>
        {#if screenOpen}<ModerationScreen />{/if}
      </main>
    </div>
    <!-- Тосты и уведомления — вне скрываемых вкладок: видны и на «Модерации» (D-25). -->
    <NotifyToastHost view={toastView} onOpen={openNotify} onClose={(it) => dismissNotify(it.key)} />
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

  // Шапка по прототипу «Рубеж 2» (55.4 D-19): 48px на цветах боковой панели.
  .topbar {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 12px;
    height: 48px;
    min-width: 0;
    padding: 0 12px;
    border-bottom: 1px solid var(--lk-border);
    background: var(--lk-side);
    color: var(--lk-side-text);
  }

  .logo-cell {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    width: 96px;
  }

  .mark {
    color: var(--lk-accent-on-side);
    display: inline-flex;
  }

  .word {
    font-size: var(--lk-fs-heading);
    font-weight: 600;
    line-height: 1;
  }

  .tabs-cell {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    gap: 16px;
  }

  .tab {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 48px;
    padding: 2px 4px 0;
    border: 0;
    border-bottom: 2px solid transparent;
    background: transparent;
    color: var(--lk-side-text);
    font: inherit;
    font-weight: 600;
    cursor: pointer;

    &[aria-selected='true'] {
      border-bottom-color: var(--lk-accent-on-side);
      cursor: default;
    }

    &:not([aria-selected='true']):hover {
      background: var(--lk-side-hover);
    }

    &:focus-visible {
      outline: 2px solid var(--lk-focus-side);
      outline-offset: -2px;
    }
  }

  .pill {
    min-width: 20px;
    padding: 0 6px;
    border-radius: 10px;
    background: var(--lk-accent);
    color: var(--lk-on-accent);
    font-size: 12px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    line-height: 20px;
    text-align: center;
  }

  .content {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    overflow: hidden;
  }

  .pane {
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
