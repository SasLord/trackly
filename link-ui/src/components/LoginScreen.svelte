<script lang="ts">
  // UI-SPEC §6.5-§6.6: вход, «после выхода» (D-11), «отозван» (D-14).
  // Пароль отправляется только по submit формы и нигде не хранится (D-09, T-44-34, T-44-35).
  import { onDestroy } from 'svelte';
  import ServiceCard from './ServiceCard.svelte';
  import Field from './Field.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkCallout from '@trackly/link-design/LkCallout.svelte';
  import ResetEnrollmentModal from './ResetEnrollmentModal.svelte';
  import { login as loginCmd, retrySso, retryNow, quit, formActivity } from '../lib/linkApi';
  import type { LinkState, LoginReason } from '../lib/linkState';

  interface Props {
    linkState: Extract<LinkState, { kind: 'needs_login' | 'revoked' }>;
    secretsPersistent?: boolean;
    platform?: string;
    showQuit?: boolean;
    resetAvailable?: boolean;
  }

  const {
    linkState,
    secretsPersistent = true,
    platform = '',
    showQuit = false,
    resetAvailable = false,
  }: Props = $props();

  const REASON_TEXT: Record<LoginReason, string> = {
    ip_address:
      'Сервер подключён по IP-адресу, а автовход работает только по имени сервера. Войдите по логину и паролю.',
    sso_disabled: 'Автовход выключен на сервере. Войдите по логину и паролю.',
    kerberos:
      'Компьютер не смог подтвердить вашу доменную учётную запись. Войдите по логину и паролю или повторите позже.',
    not_mapped:
      'Ваша доменная учётная запись не найдена в Trackly. Обратитесь к администратору или войдите по логину и паролю.',
    no_answer:
      'Сервер не ответил на автоматический вход. Повторите позже или войдите по логину и паролю.',
    clock_skew:
      'Часы этого компьютера и сервера расходятся больше чем на 5 минут. Синхронизируйте время и повторите автовход или войдите по логину и паролю.',
  };

  let loginValue = $state('');
  let password = $state('');
  let loading = $state(false);
  let ssoLoading = $state(false);
  let loginError = $state<string | null>(null);
  let passwordError = $state<string | null>(null);
  let formError = $state<string | null>(null);
  let checkingNow = $state(false);
  let resetOpen = $state(false);

  const isRevoked = $derived(linkState.kind === 'revoked');
  const reason = $derived(linkState.kind === 'needs_login' ? linkState.reason : null);
  const canRetrySso = $derived(linkState.kind === 'needs_login' && linkState.can_retry_sso);
  // Callout причины автовхода: был автовход и он не удался; после выхода причины нет.
  const showReason = $derived(linkState.kind === 'needs_login' && reason !== null);
  const showAfterLogout = $derived(
    linkState.kind === 'needs_login' && linkState.after_logout && platform === 'windows',
  );

  async function runSso() {
    formError = null;
    ssoLoading = true;
    try {
      await retrySso();
    } catch (e) {
      formError = (e as { message: string }).message;
    } finally {
      ssoLoading = false;
    }
  }

  async function checkNow() {
    checkingNow = true;
    try {
      await retryNow();
    } catch {
      // экран остаётся; новое состояние придёт событием link-event
    } finally {
      checkingNow = false;
    }
  }

  async function submit() {
    loginError = null;
    passwordError = null;
    formError = null;
    let bad = false;
    if (!loginValue.trim()) {
      loginError = 'Введите логин';
      bad = true;
    }
    if (!password) {
      passwordError = 'Введите пароль';
      bad = true;
    }
    if (bad) return;

    loading = true;
    try {
      await loginCmd(loginValue.trim(), password);
    } catch (e) {
      formError = (e as { message: string }).message;
      password = '';
      // фокус в «Пароль» после снятия disabled
      window.queueMicrotask(() => document.getElementById('link-password')?.focus());
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    document.getElementById('link-login')?.focus();
  });

  // Сообщаем Rust-стороне, что сотрудник вводит данные: установка обновления ждёт.
  // Троттлинг по Date.now() в обработчике, не по таймеру: в скрытом окне таймеры не идут.
  const ACTIVITY_THROTTLE_MS = 10_000;
  let lastActivityAt = 0;
  let wasActive = false;
  $effect(() => {
    const typing = loginValue !== '' || password !== '';
    if (typing) {
      const now = Date.now();
      if (now - lastActivityAt >= ACTIVITY_THROTTLE_MS) {
        lastActivityAt = now;
        formActivity(true).catch(() => {});
      }
      wasActive = true;
    } else if (wasActive) {
      wasActive = false;
      lastActivityAt = 0;
      formActivity(false).catch(() => {});
    }
  });
  onDestroy(() => {
    formActivity(false).catch(() => {});
  });
</script>

<ServiceCard>
  <h1 class="title" tabindex="-1">Вход в Link</h1>

  {#if isRevoked}
    <div class="callout">
      <LkCallout tone="danger">
        <p class="callout-title">Вход отозван администратором</p>
        <p class="callout-text">
          Этот компьютер отключён от Link. Войти снова можно после того, как администратор разрешит
          компьютер.
        </p>
        <div class="callout-actions">
          <LkButton variant="secondary" loading={checkingNow} onclick={checkNow}>
            Проверить сейчас
          </LkButton>
        </div>
      </LkCallout>
    </div>
  {:else if showReason && reason}
    <div class="callout">
      <LkCallout tone="warning">
        <p class="callout-title">Автоматический вход не выполнен</p>
        <p class="callout-text">{REASON_TEXT[reason]}</p>
        {#if canRetrySso && reason !== 'ip_address' && reason !== 'sso_disabled'}
          <div class="callout-actions">
            <LkButton variant="secondary" loading={ssoLoading} onclick={runSso}>
              Повторить автовход
            </LkButton>
          </div>
        {/if}
      </LkCallout>
    </div>
  {:else if showAfterLogout}
    <div class="callout">
      <LkCallout tone="info">
        <p class="callout-text">
          Вы вышли из учётной записи. Можно войти другим логином или вернуться к автоматическому
          входу.
        </p>
        <div class="callout-actions">
          <LkButton variant="secondary" loading={ssoLoading} onclick={runSso}>
            Войти автоматически
          </LkButton>
        </div>
      </LkCallout>
    </div>
  {/if}

  <form
    class="form"
    onsubmit={(e) => {
      e.preventDefault();
      submit();
    }}
  >
    <Field
      id="link-login"
      label="Логин"
      error={loginError}
      hint="Логин Trackly или доменный, например EXAMPLE\ivanov"
      bind:value={loginValue}
      disabled={loading}
      autocomplete="username"
    />

    <Field
      id="link-password"
      label="Пароль"
      type="password"
      error={passwordError}
      bind:value={password}
      disabled={loading}
      autocomplete="current-password"
    />

    {#if formError}
      <div class="form-error" role="alert">{formError}</div>
    {/if}

    <LkButton type="submit" variant="primary" {loading}>Войти</LkButton>

    {#if !secretsPersistent}
      <p class="caption">
        Вход сохранится только до закрытия Link: в системе нет хранилища паролей.
      </p>
    {/if}
  </form>

  <p class="server">Сервер: {linkState.server}</p>
  <div class="reset">
    {#if resetAvailable}
      <LkButton variant="ghost" onclick={() => (resetOpen = true)}>Подключиться заново</LkButton>
    {:else}
      <p class="caption">Подключение задано администратором. Сменить сервер можно только у него.</p>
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
  .title {
    margin: 0 0 var(--lk-space-5);
    font-size: var(--lk-fs-heading);
    font-weight: 600;
    color: var(--lk-text);
    text-align: center;
  }

  .callout {
    margin-bottom: var(--lk-space-4);
  }

  .callout-title,
  .callout-text {
    margin: 0;
  }

  .callout-title {
    font-weight: 600;
  }

  .callout-actions {
    display: flex;
    justify-content: flex-end;
    margin-top: var(--lk-space-2);
  }

  .form {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-4);
  }

  .form-error {
    font-size: var(--lk-fs-body);
    color: var(--lk-danger-text);
  }

  .caption,
  .server {
    margin: 0;
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-3);
  }

  .server {
    margin-top: var(--lk-space-4);
    text-align: center;
  }

  .reset {
    display: flex;
    justify-content: center;
    margin-top: var(--lk-space-2);
    text-align: center;
  }

  .quit {
    display: flex;
    justify-content: center;
    margin-top: var(--lk-space-4);
  }
</style>
