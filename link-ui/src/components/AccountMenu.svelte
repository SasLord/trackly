<script lang="ts">
  // Блок учётной записи в шапке по прототипу «Рубеж 2» (55.4 D-17, D-18): аватарка с точкой связи,
  // имя и стрелка; способ входа и сервер - в меню. Разметка на токенах --lk-* (без kit).
  import Avatar from '@trackly/link-design/Avatar.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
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
    title={ariaLabel}
    onclick={toggle}
  >
    <span class="face">
      {#if person}
        <Avatar id={person.id} name={person.name} size={28} presence={false} />
      {:else}
        <span class="blank small"></span>
      {/if}
      <span
        class="dot"
        class:dot-wait={connection === 'connecting'}
        class:dot-off={connection === 'offline'}
        aria-hidden="true"
      ></span>
    </span>
    <span class="name">{line1}</span>
    <Icon name="chevron-down" size={16} />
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
        <button type="button" role="menuitem" onclick={doModeration}
          ><Icon name="eye" size={16} />Модерация</button
        >
        <hr />
      {/if}
      <button type="button" role="menuitem" onclick={doSettings}
        ><Icon name="gear" size={16} />Настройки</button
      >
      <button type="button" role="menuitem" onclick={doAbout}
        ><Icon name="info" size={16} />О программе</button
      >
      <hr />
      <button type="button" role="menuitem" onclick={doLogout}
        ><Icon name="leave" size={16} />Выйти из учётной записи</button
      >
      {#if showQuit}
        <hr />
        <button
          type="button"
          role="menuitem"
          onclick={() => {
            close();
            quit().catch(() => {});
          }}><Icon name="close" size={16} />Закрыть Link</button
        >
      {/if}
    </div>
  {/if}
</div>

<style lang="scss">
  .account {
    position: relative;
    flex: none;
  }

  .trigger {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 8px 0 4px;
    border: 0;
    border-radius: var(--lk-radius-md);
    background: transparent;
    color: var(--lk-side-text);
    font: inherit;
    font-weight: 600;
    cursor: pointer;

    &:hover {
      background: var(--lk-side-hover);
    }

    &:focus-visible {
      outline: 2px solid var(--lk-focus-side);
      outline-offset: 1px;
    }
  }

  .face {
    position: relative;
    flex: none;
    display: inline-flex;
  }

  .name {
    max-width: 200px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  // Точка связи: кольцо цветом шапки отделяет её от фото.
  .dot {
    position: absolute;
    right: -2px;
    bottom: -2px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--lk-success);
    box-shadow: 0 0 0 2px var(--lk-side);
  }

  .dot-wait {
    background: var(--lk-text-3);
  }

  .dot-off {
    background: var(--lk-warning);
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
      width: 28px;
      height: 28px;
    }
  }

  .menu {
    position: absolute;
    top: calc(100% + 4px);
    right: 0;
    z-index: 40;
    box-sizing: border-box;
    width: max-content;
    min-width: 208px;
    max-width: 320px;
    padding: 4px;
    background: var(--lk-surface);
    color: var(--lk-text);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    box-shadow: var(--lk-shadow-2);

    hr {
      margin: 4px 0;
      border: 0;
      border-top: 1px solid var(--lk-border);
    }

    button[role='menuitem'] {
      display: flex;
      align-items: center;
      gap: 8px;
      width: 100%;
      min-height: 32px;
      padding: 0 12px;
      border: 0;
      border-radius: var(--lk-radius-sm);
      background: transparent;
      color: var(--lk-text);
      font: inherit;
      text-align: left;
      cursor: pointer;

      &:hover {
        background: var(--lk-sunken);
      }

      &:focus-visible {
        outline: none;
        box-shadow: inset 0 0 0 2px var(--lk-focus);
      }

      > :global(.lk-icon) {
        color: var(--lk-text-2);
      }
    }
  }

  .menu-account,
  .menu button.menu-account {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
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
