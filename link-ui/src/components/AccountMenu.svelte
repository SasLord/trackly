<script lang="ts">
  // UI-SPEC §6.7: блок учётной записи в шапке. Триггер - двухстрочная кнопка, меню -
  // собственная разметка на токенах --lk-* (внутри .lk-root, без kit).
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import { logout, quit } from '../lib/linkApi';
  import type { LoginMethod } from '../lib/linkState';

  type Connection = 'connected' | 'connecting' | 'offline';

  interface Props {
    /** Не теряется в offline; null - до первого входа. */
    userId?: number | null;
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
    /** Щелчок по аватарке или имени в меню: «Настройки → Профиль» (D-02). */
    onprofile?: () => void;
    /** Право модерации от сервера (D-25): без него пункта «Модерация» нет. */
    canModerate?: boolean;
    onmoderation?: () => void;
  }

  const {
    userId = null,
    displayName = null,
    method = null,
    server,
    connection,
    showQuit = false,
    onabout,
    onsettings,
    onprofile,
    canModerate = false,
    onmoderation,
  }: Props = $props();

  let root = $state<HTMLDivElement | null>(null);
  let trigger = $state<HTMLButtonElement | null>(null);
  let expanded = $state(false);

  const STATE_WORD: Record<Connection, string> = {
    connected: 'В сети',
    connecting: 'Подключение…',
    offline: 'Нет связи',
  };

  const person = $derived(
    userId !== null && displayName !== null ? { id: userId, name: displayName } : null,
  );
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

  function doProfile() {
    // Пункт исчезнет вместе с меню: «Настройки» вернут фокус на кнопку в шапке.
    trigger?.focus();
    close();
    onprofile?.();
  }

  function doAbout() {
    close();
    onabout?.();
  }
</script>

<svelte:window onmousedown={onWindowPointer} onkeydown={onKey} />

{#snippet accountLines()}
  <span class="lines">
    <span class="menu-account-name">{line1}</span>
    <span class="menu-account-meta">{line2} · {stateWord}</span>
  </span>
{/snippet}

<div class="account" bind:this={root}>
  <button
    type="button"
    class="trigger"
    bind:this={trigger}
    aria-haspopup="menu"
    aria-expanded={expanded}
    aria-label={ariaLabel}
    title={fullTitle}
    onclick={toggle}
  >
    {#if person}
      <Avatar id={person.id} name={person.name} size={32} presence={false} />
    {:else}
      <span class="blank small"></span>
    {/if}
    <span class="lines">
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
    </span>
  </button>

  {#if expanded}
    <div class="menu" role="menu">
      {#if person}
        <button type="button" role="menuitem" class="menu-account" onclick={doProfile}>
          <Avatar id={person.id} name={person.name} size={40} presence={false} />
          {@render accountLines()}
        </button>
      {:else}
        <div class="menu-account">
          <span class="blank"></span>
          {@render accountLines()}
        </div>
      {/if}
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
    flex: 0 1 280px;
    min-width: 160px;
    max-width: 280px;
  }

  .trigger {
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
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

  .lines {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    min-width: 0;
  }

  // Имя ещё неизвестно: место аватарки занято, строка не прыгает.
  .blank {
    flex: none;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    background: var(--lk-sunken);

    &.small {
      width: 32px;
      height: 32px;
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

  .menu-account,
  .menu button.menu-account {
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    padding: var(--lk-space-2) var(--lk-space-4);
  }

  .menu button.menu-account:focus-visible {
    outline: none;
    box-shadow: inset 0 0 0 2px var(--lk-focus);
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
