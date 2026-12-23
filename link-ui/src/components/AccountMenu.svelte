<script lang="ts">
  // UI-SPEC §6.7: блок учётной записи в шапке. Триггер - двухстрочная кнопка, меню -
  // собственная разметка на токенах --lk-* (внутри .lk-root, без kit).
  import { logout, quit } from '../lib/linkApi';
  import type { LoginMethod } from '../lib/linkState';

  type Connection = 'connected' | 'connecting' | 'offline';

  interface Props {
    displayName?: string | null;
    method?: LoginMethod | null;
    server: string;
    connection: Connection;
    /** Linux без трея: добавляет «Закрыть Link» (D-20). */
    showQuit?: boolean;
    /** Пункт «О программе» (§11.2). */
    onabout?: () => void;
    /** Пункт «Настройки» (ALR-07). */
    onsettings?: () => void;
    /** Право модерации от сервера (D-25): без него пункта «Модерация» нет. */
    canModerate?: boolean;
    onmoderation?: () => void;
  }

  const {
    displayName = null,
    method = null,
    server,
    connection,
    showQuit = false,
    onabout,
    onsettings,
    canModerate = false,
    onmoderation,
  }: Props = $props();

  let root = $state<HTMLDivElement | null>(null);
  let expanded = $state(false);

  const STATE_WORD: Record<Connection, string> = {
    connected: 'В сети',
    connecting: 'Подключение…',
    offline: 'Нет связи',
  };

  const stateWord = $derived(STATE_WORD[connection]);
  const methodWord = $derived(
    method === 'sso' ? 'Доменный вход' : method === 'password' ? 'Вход по паролю' : null,
  );
  const line1 = $derived(displayName ?? 'Ожидание сервера');
  const line2 = $derived(methodWord ? `${methodWord} · ${server}` : server);
  const fullTitle = $derived(
    [displayName ?? 'Ожидание сервера', methodWord, server, stateWord].filter(Boolean).join(' · '),
  );
  const ariaLabel = $derived(
    displayName
      ? `Учётная запись: ${displayName}, ${stateWord.toLowerCase()}`
      : `Учётная запись: ожидание сервера, ${stateWord.toLowerCase()}`,
  );

  function toggle() {
    expanded = !expanded;
  }

  function close() {
    expanded = false;
  }

  function onWindowPointer(e: MouseEvent) {
    if (expanded && root && !root.contains(e.target as Node)) close();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && expanded) {
      e.preventDefault();
      close();
    }
  }

  function doLogout() {
    // D-11: без подтверждения
    close();
    logout().catch(() => {});
  }

  function doModeration() {
    close();
    onmoderation?.();
  }

  function doSettings() {
    close();
    onsettings?.();
  }

  function doAbout() {
    close();
    onabout?.();
  }
</script>

<svelte:window onmousedown={onWindowPointer} onkeydown={onKey} />

<div class="account" bind:this={root}>
  <button
    type="button"
    class="trigger"
    aria-haspopup="menu"
    aria-expanded={expanded}
    aria-label={ariaLabel}
    title={fullTitle}
    onclick={toggle}
  >
    <span class="line1">
      <span
        class="dot"
        class:dot-ok={connection === 'connected'}
        class:dot-wait={connection === 'connecting'}
        class:dot-off={connection === 'offline'}
        aria-hidden="true"
      ></span>
      <span class="name">{line1}</span>
    </span>
    <span class="line2">{line2}</span>
  </button>

  {#if expanded}
    <div class="menu" role="menu">
      <div class="menu-account">
        <span class="menu-account-name">{line1}</span>
        <span class="menu-account-meta">{line2} · {stateWord}</span>
      </div>
      <hr />
      {#if canModerate}
        <button type="button" role="menuitem" onclick={doModeration}>Модерация</button>
        <hr />
      {/if}
      <button type="button" role="menuitem" onclick={doSettings}>Настройки</button>
      <button type="button" role="menuitem" onclick={doAbout}>О программе</button>
      <button type="button" role="menuitem" onclick={doLogout}>Выйти из учётной записи</button>
      {#if showQuit}
        <hr />
        <button
          type="button"
          role="menuitem"
          onclick={() => {
            close();
            quit().catch(() => {});
          }}>Закрыть Link</button
        >
      {/if}
    </div>
  {/if}
</div>

<style lang="scss">
  .account {
    position: relative;
    flex: 0 1 240px;
    min-width: 160px;
    max-width: 240px;
  }

  .trigger {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    width: 100%;
    min-width: 0;
    padding: var(--lk-space-1) var(--lk-space-2);
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-text);
    font-family: inherit;
    text-align: left;
    cursor: pointer;

    &:hover {
      background: var(--lk-sunken);
    }
  }

  .line1 {
    display: flex;
    align-items: center;
    gap: var(--lk-space-1);
    max-width: 100%;
    font-size: var(--lk-fs-body);
    font-weight: 600;
    line-height: 1.5;
  }

  .name,
  .line2 {
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .line2 {
    font-size: var(--lk-fs-caption);
    line-height: 1.35;
    color: var(--lk-text-2);
  }

  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }

  .dot-ok {
    background: var(--lk-accent);
  }

  .dot-wait {
    background: var(--lk-text-3);
  }

  .dot-off {
    background: var(--lk-warning-text);
  }

  .menu {
    position: absolute;
    top: 100%;
    right: 0;
    z-index: 40;
    min-width: 240px;
    max-width: 280px;
    margin-top: var(--lk-space-1);
    padding: var(--lk-space-1) 0;
    background: var(--lk-surface);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    box-shadow: var(--lk-shadow-2);

    hr {
      margin: var(--lk-space-1) 0;
      border: 0;
      border-top: 1px solid var(--lk-border);
    }

    button[role='menuitem'] {
      display: block;
      width: 100%;
      padding: var(--lk-space-2) var(--lk-space-4);
      border: 0;
      background: transparent;
      color: var(--lk-text);
      font: inherit;
      text-align: left;
      cursor: pointer;

      &:hover {
        background: var(--lk-sunken);
      }
    }
  }

  .menu-account {
    display: flex;
    flex-direction: column;
    padding: var(--lk-space-2) var(--lk-space-4);
  }

  .menu-account-name {
    font-weight: 600;
    color: var(--lk-text);
    overflow-wrap: anywhere;
  }

  .menu-account-meta {
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
    overflow-wrap: anywhere;
  }
</style>
