<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { router } from 'svelte-spa-router';
  import { connectWs, onWsEvent, onWsResync } from '@trackly/transport/ws';
  import { startChatRealtime } from '../requests/chat/chatNotifications.svelte';
  import { notifyEntitiesChanged } from '$lib/stores/placeContentEvents.svelte';
  import type { WsEvent } from '../../bindings-phase6';
  import { startChatBadge, stopChatBadge } from '../chat/chatBadge.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import IconEye from '@trackly/kit/components/icons/IconEye.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { authStore } from '$lib/stores/auth.svelte';
  import {
    modeStore,
    resetMode,
    setEnabled as setInvestigationMode,
    startModeSync,
  } from '@trackly/chatmod/modeStore.svelte';
  import {
    MODE_BANNER_OFF_BUTTON,
    MODE_BANNER_TEXT,
    TOAST_DISABLE_FAILED,
  } from '@trackly/chatmod/texts';
  import Sidebar from './Sidebar.svelte';
  import { sidebarNav, closeNav } from './layout-state.svelte';

  interface Props {
    children?: Snippet;
  }

  const { children }: Props = $props();

  // Reactive desktop/mobile flag — the ONE intentional matchMedia exception in this plan:
  // `inert` is a DOM attribute, not stylable via pure CSS (UI-SPEC §6.1).
  let isDesktop = $state(true);
  let asideEl = $state<HTMLElement | null>(null);
  let prevFocus: HTMLElement | null = null;

  // Фаза 41.7 (D-17/D-18): оболочка Admin/Manager держит WS-сокет и переводит
  // entities_changed в перезагрузку деревьев/составов (стор placeContentEvents).
  // Образец — EmployeeLayout: флаг disposed (WR-01), идемпотентный release,
  // общий refcount-singleton ws.ts. Поля deviceIds/groupIds мост игнорирует
  // осознанно — они для Фаз 43–45.
  function handleEntitiesWsEvent(event: WsEvent): void {
    if (event.type === 'entities_changed') {
      notifyEntitiesChanged(event.placeIds);
    }
  }

  // D-08/D-10: после обрыва/Lagged перечитываем всё (пустой список = «всё»), без сброса ввода.
  function handleResync(): void {
    notifyEntitiesChanged([], { all: true });
  }

  // Баннер режима расследования (фаза 52, план 06): состояние только с сервера (modeStore),
  // клиент сам его не решает. Сверку держит один вызов startModeSync, и только у администратора:
  // у менеджера chatmod_* отвечает 403, лишний тост «нет прав» не нужен.
  const isAdmin = $derived(authStore.user?.role === 'admin');
  const investigationOn = $derived(isAdmin && modeStore.state === 'on');
  let switchingOff = $state(false);

  $effect(() => {
    if (!isAdmin) return;
    const stop = startModeSync();
    return () => {
      stop();
      // Выход или смена пользователя: состояние режима и загруженное чужое забываются.
      resetMode();
    };
  });

  async function switchOffInvestigation() {
    if (switchingOff) return;
    switchingOff = true;
    try {
      await setInvestigationMode(false);
    } catch {
      pushToast('error', TOAST_DISABLE_FAILED);
    } finally {
      switchingOff = false;
    }
  }

  onMount(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    connectWs()
      .then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {
        // Сбой сокета не фатален: локальные вызовы инвалидации продолжают работать.
      });
    const unsubscribe = onWsEvent(handleEntitiesWsEvent);
    const unsubscribeResync = onWsResync(handleResync);
    const stopChat = startChatRealtime();
    startChatBadge();

    return () => {
      disposed = true;
      unsubscribe();
      unsubscribeResync();
      stopChat();
      stopChatBadge();
      unlisten?.();
    };
  });

  $effect(() => {
    if (typeof window === 'undefined') return;
    const mql = window.matchMedia('(min-width: 1024px)');
    isDesktop = mql.matches;

    function handleChange(e: MediaQueryListEvent) {
      isDesktop = e.matches;
      // Crossing back to desktop while the drawer was open — close it so state
      // does not desync across a resize.
      if (e.matches && sidebarNav.open) {
        closeNav();
      }
    }

    mql.addEventListener('change', handleChange);
    return () => mql.removeEventListener('change', handleChange);
  });

  // Auto-close on route change — covers both "click any nav link" (a nav-link click
  // always triggers a route change via use:link) and direct hash navigation.
  $effect(() => {
    void router.location;
    closeNav();
  });

  // Focus management — mirrors Modal.svelte's focus-trap-entry pattern: capture the
  // previously-focused element, move focus into the drawer, restore on close.
  $effect(() => {
    if (!sidebarNav.open || isDesktop) return;

    prevFocus = document.activeElement as HTMLElement | null;
    const focusable = asideEl
      ? Array.from(asideEl.querySelectorAll<HTMLElement>('a[href], button:not([disabled])')).filter(
          (n) => n.offsetParent !== null,
        )
      : [];
    (focusable[0] ?? asideEl)?.focus();

    return () => {
      prevFocus?.focus();
    };
  });

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      closeNav();
    }
  }

  let mouseDownOnBackdrop = $state(false);

  function handleBackdropMousedown(e: MouseEvent) {
    mouseDownOnBackdrop = e.target === e.currentTarget;
  }

  function handleBackdropMouseup(e: MouseEvent) {
    if (mouseDownOnBackdrop && e.target === e.currentTarget) {
      closeNav();
    }
    mouseDownOnBackdrop = false;
  }
</script>

<svelte:window onkeydown={sidebarNav.open ? handleKeydown : undefined} />

<a href="#main" class="skip-link">Перейти к основному содержимому</a>

<div class="app-layout" class:with-banner={investigationOn}>
  {#if investigationOn}
    <div class="investigation-banner" role="status">
      <span class="investigation-banner__icon"><IconEye size={18} /></span>
      <span class="investigation-banner__text">{MODE_BANNER_TEXT}</span>
      <Button
        variant="secondary"
        size="sm"
        loading={switchingOff}
        onclick={() => void switchOffInvestigation()}>{MODE_BANNER_OFF_BUTTON}</Button
      >
    </div>
  {/if}
  {#if sidebarNav.open && !isDesktop}
    <div
      class="nav-backdrop"
      role="presentation"
      onmousedown={handleBackdropMousedown}
      onmouseup={handleBackdropMouseup}
    ></div>
  {/if}
  <aside
    id="app-sidebar"
    class="sidebar-container"
    class:open={sidebarNav.open}
    bind:this={asideEl}
    inert={!isDesktop && !sidebarNav.open}
  >
    <Sidebar />
  </aside>
  <main id="main" class="content" inert={!isDesktop && sidebarNav.open}>
    {@render children?.()}
  </main>
</div>

<svelte:head>
  {#if sidebarNav.open && !isDesktop}
    <style>
      body {
        overflow: hidden;
      }
    </style>
  {/if}
</svelte:head>

<style lang="scss">
  @use '@trackly/design/breakpoints' as bp;

  .app-layout {
    display: grid;
    grid-template-columns: var(--sidebar-width) 1fr;
    grid-template-rows: minmax(0, 1fr);
    height: 100vh;
    overflow: hidden;
    background: var(--tr-surface);
  }

  // Баннер режима расследования — первая строка сетки на всю ширину. Без баннера
  // правила не применяются и раскладка не меняется.
  .app-layout.with-banner {
    grid-template-rows: auto minmax(0, 1fr);

    .sidebar-container,
    .content {
      height: 100%;
      min-height: 0;
    }
  }

  .investigation-banner {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: var(--tr-space-sm);
    min-height: 40px;
    padding: 4px 16px;
    // Непрозрачная подложка: полупрозрачный --tr-warning-soft не должен просвечивать на экран.
    background: linear-gradient(var(--tr-warning-soft), var(--tr-warning-soft)), var(--tr-surface);
    color: var(--tr-warning-text);
    font-size: var(--tr-font-size-body);
    font-weight: 600;
    border-bottom: 1px solid var(--tr-warning-muted-border);

    &__icon {
      display: inline-flex;
      flex-shrink: 0;
    }

    &__text {
      flex: 1 1 auto;
      min-width: 0;
    }

    @media (max-width: 767px) {
      // Текст в две строки, «Выключить» справа.
      align-items: flex-start;
      padding-block: 6px;
    }

    @media print {
      display: none;
    }
  }

  .sidebar-container {
    position: sticky;
    top: 0;
    height: 100vh;
    overflow: hidden;
  }

  @media (max-width: (bp.$bp-lg - 1px)) {
    .app-layout {
      grid-template-columns: 1fr;
    }

    .sidebar-container {
      position: fixed;
      inset-block: 0;
      left: 0;
      width: 236px;
      z-index: 60;
      transform: translateX(-100%);
      transition: transform 0.18s ease;
      box-shadow: var(--tr-elev-3);

      &.open {
        transform: translateX(0);
      }

      @media (prefers-reduced-motion: reduce) {
        transition: none;
      }
    }
  }

  .nav-backdrop {
    position: fixed;
    inset: 0;
    background: var(--tr-overlay);
    z-index: 55;
  }

  .content {
    display: flex;
    flex-direction: column;
    // The app shell must NEVER scroll — every page (*-page) is `height: 100%` and
    // owns an internal scroll region (verified across Devices/Cartridges/Printers/
    // Requests/Reports/Users/Acts). `overflow: hidden` here makes that structural:
    // no matter how a page's content sizes in any engine (WKWebView included), the
    // shell cannot produce a second scrollbar on top of the page's own inner scroll.
    // `height: 100vh` keeps a definite, viewport-absolute height so the pages'
    // `height: 100%` resolves. This is exactly the Acts-page model (Gap 2, QA-03).
    height: 100vh;
    overflow: hidden;
    min-height: 0;
    background: var(--tr-surface);
  }

  .skip-link {
    position: absolute;
    left: -9999px;
    top: -9999px;
    z-index: 9999;
    padding: var(--tr-space-md);
    background: var(--tr-accent);
    color: var(--tr-text-inverse);
    font-size: var(--tr-font-size-body);
    text-decoration: none;
    border-radius: var(--tr-radius-xs);

    &:focus {
      left: 0;
      top: 0;
    }
  }
</style>
