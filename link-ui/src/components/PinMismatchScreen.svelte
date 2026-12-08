<script lang="ts">
  // UI-SPEC §6.4 (D-07): только ошибка и сведения для администратора.
  // Ни полей входа, ни кода приглашения, ни способа принять новый сертификат.
  import ServiceCard from './ServiceCard.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import AdminPinBlock, { formatFingerprint } from './AdminPinBlock.svelte';
  import ResetEnrollmentModal from './ResetEnrollmentModal.svelte';
  import { recheckPin, quit } from '../lib/linkApi';

  interface Props {
    server: string;
    expected: string;
    got: string;
    showQuit?: boolean;
    resetAvailable?: boolean;
  }

  const { server, expected, got, showQuit = false, resetAvailable = false }: Props = $props();

  let checking = $state(false);
  let copied = $state(false);
  let resetOpen = $state(false);
  let copyTimer: ReturnType<typeof setTimeout> | undefined;

  async function copyDetails() {
    const text = [
      `Сервер: ${server}`,
      `Ожидаемый отпечаток (SPKI): ${formatFingerprint(expected)}`,
      `Полученный отпечаток (SPKI): ${formatFingerprint(got)}`,
    ].join('\n');
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      clearTimeout(copyTimer);
      copyTimer = setTimeout(() => (copied = false), 2000);
    } catch {
      // отказ буфера: текст остаётся выделяемым в блоке, ошибку не показываем
    }
  }

  async function check() {
    checking = true;
    try {
      await recheckPin();
    } catch {
      // экран остаётся; обновлённое состояние придёт событием link-event
    } finally {
      checking = false;
    }
  }

  $effect(() => {
    document.getElementById('pin-recheck')?.focus();
  });
</script>

<ServiceCard>
  <div class="icon" aria-hidden="true">
    <Icon name="warning" size={32} />
  </div>
  <h1 class="title" tabindex="-1">Сертификат сервера изменился</h1>
  <p class="text" role="alert">
    Link не может безопасно подключиться к серверу и ничего ему не отправляет. Обратитесь к
    администратору Trackly.
  </p>

  <AdminPinBlock {server} {expected} {got} />

  <div class="actions">
    <LkButton variant="secondary" onclick={copyDetails}>
      {copied ? 'Скопировано' : 'Скопировать сведения'}
    </LkButton>
    <LkButton variant="primary" loading={checking} onclick={check}>Проверить снова</LkButton>
  </div>
  <p class="server">Сервер: {server}</p>
  <div class="reset">
    {#if resetAvailable}
      <!-- D-07: пин не обходится, новый код приносит собственный отпечаток -->
      <LkButton variant="ghost" onclick={() => (resetOpen = true)}>Подключиться заново</LkButton>
    {:else}
      <p class="note">Подключение задано администратором. Сменить сервер можно только у него.</p>
    {/if}
  </div>
  {#if showQuit}
    <div class="quit">
      <LkButton variant="link" onclick={() => quit().catch(() => {})}>Закрыть Link</LkButton>
    </div>
  {/if}
</ServiceCard>
<ResetEnrollmentModal open={resetOpen} onClose={() => (resetOpen = false)} />

<style lang="scss">
  .icon {
    display: flex;
    justify-content: center;
    margin-bottom: var(--lk-space-3);
    color: var(--lk-danger-text);
  }

  .title {
    margin: 0 0 var(--lk-space-4);
    font-size: var(--lk-fs-heading);
    font-weight: 600;
    color: var(--lk-text);
    text-align: center;
  }

  .text {
    margin: 0 0 var(--lk-space-4);
    font-size: var(--lk-fs-body);
    color: var(--lk-text);
  }

  .actions {
    display: flex;
    gap: var(--lk-space-2);
    margin-top: var(--lk-space-4);

    > :global(*) {
      flex: 1;
    }
  }

  .server {
    margin: var(--lk-space-4) 0 0;
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-3);
    text-align: center;
  }

  .reset {
    display: flex;
    justify-content: center;
    margin-top: var(--lk-space-2);
    text-align: center;
  }

  .note {
    margin: 0;
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }

  .quit {
    display: flex;
    justify-content: center;
    margin-top: var(--lk-space-4);
  }
</style>
