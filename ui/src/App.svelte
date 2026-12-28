<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Router from 'svelte-spa-router';
  import { routes, employeeRoutes } from './routes';
  import Layout from './features/layout/Layout.svelte';
  import EmployeeLayout from './features/layout/EmployeeLayout.svelte';
  import ToastHost from '@trackly/kit/components/ToastHost.svelte';
  import LoginPage from './features/auth/LoginPage.svelte';
  import FirstRunWizard from './features/auth/FirstRunWizard.svelte';
  import { apiCall } from '@trackly/transport/client';
  import { trySilentAdSso } from '$lib/api/adSso';
  import { authStore } from '$lib/stores/auth.svelte';
  import { startSessionAccessWatch } from '$lib/stores/sessionAccess';
  import { resetUserScoped } from '@trackly/kit/stores/userScoped.svelte';
  import { setAvatarSource } from '@trackly/link-design/avatarSource';
  import { avatarOf, startAvatars } from '@trackly/chat/stores/avatars.svelte';
  import { startBrowserAvatarNotice } from './features/profile/avatarNotice';
  import ProfileModal from './features/profile/ProfileModal.svelte';
  import { watchServerLink } from './features/profile/profileState.svelte';
  import { clearToasts } from '@trackly/kit/stores/toast.svelte';
  import type { UserRole } from '$lib/stores/auth.svelte';
  import type { AuthStatusDto } from './bindings';

  // D-Desktop-01: detect Tauri context.
  const isTauri = typeof (window as any).__TAURI_INTERNALS__ !== 'undefined';

  // Фото людей на всех экранах, а не только в чате (D-16).
  setAvatarSource(avatarOf);

  let appLoading = $state(true);
  let bootstrapNeeded = $state(false);

  // Fetch auth status and populate authStore. Returns true if a user was resolved.
  async function loadAuthStatus(): Promise<boolean> {
    const status = await apiCall<AuthStatusDto>('auth_status', {});
    bootstrapNeeded = status.needs_bootstrap;

    if (status.user) {
      // Backend returned an authenticated user (HTTP session case).
      authStore.user = {
        id: status.user.id,
        login: status.user.login,
        fullName: status.user.full_name,
        role: status.user.role as UserRole,
      };
      return true;
    }
    if (isTauri && !status.desktop_lock_enabled) {
      // D-Desktop-01: unlocked desktop (desktop_lock_enabled=false) — auto-set trusted-admin UI state.
      // D-Desktop-02: when desktop_lock_enabled=true this branch is skipped → LoginPage is shown.
      // All API calls still go through backend authorization regardless of this UI sentinel.
      authStore.user = {
        id: 0,
        login: 'desktop',
        fullName: 'Рабочий стол',
        role: 'admin',
      };
      return true;
    }
    // If desktop_lock_enabled=true or web browser: authStore.user remains null.
    return false;
  }

  // An authenticated user must never sit on the `#/login` route. This happens after an
  // AD-SSO login (the SSO button reloads the page while the hash is still `#/login`, left
  // over from client.ts's 401 redirect) — the router would then render LoginPage INSIDE the
  // Layout: sidebar + a stuck "Вход в систему". Send them to the role's default page (`#/`
  // → Dashboard for admin/manager, Заявки for employee).
  function redirectAwayFromLogin() {
    const h = window.location.hash;
    if (h === '#/login' || h === '#login' || h === '' || h === '#') {
      window.location.hash = '#/';
    }
  }

  // D-39: смена пользователя в той же вкладке не переносит клиентское состояние.
  // $effect.pre, а не $effect: сброс должен пройти ДО монтирования дочерних
  // экранов, иначе их onMount успел бы начать загрузку справочника, а сброс
  // отбросил бы её результат и оставил стор в 'idle'. Читает только
  // authStore.user?.id; запись в $state-сторы идёт внутри untrack.
  // prevUserId: undefined — первый прогон (не смена); null — никто не вошёл.
  // Восстановление сессии и первый вход (null -> id) хеш и тосты НЕ трогают:
  // перезагрузка страницы с #/requests?id=N под тем же пользователем сохраняет
  // ссылку. Хеш и тосты чистятся, только когда прежний пользователь был (не null).
  let prevUserId: number | null | undefined = undefined;
  $effect.pre(() => {
    const id = authStore.user?.id ?? null;
    untrack(() => {
      if (prevUserId !== undefined && prevUserId !== id) {
        resetUserScoped();
        if (prevUserId !== null) {
          clearToasts();
          if (/[?&]id=/.test(window.location.hash)) window.location.hash = '#/';
        }
      }
      prevUserId = id;
    });
  });

  // Фаза 55: пока кто-то вошёл, следим за изменением своей роли и блокировкой.
  const signedIn = $derived(authStore.user !== null);
  $effect(() => {
    if (!signedIn) return;
    return untrack(() => startSessionAccessWatch());
  });

  // Фаза 55.3: Администратор изменил или удалил фото вошедшего. До startAvatars: сигнал не
  // повторяется; своя подписка у каждого пользователя, иначе ответ прежнего увидел бы новый.
  const noticeUserId = $derived(authStore.user?.id ?? null);
  $effect(() => {
    const id = noticeUserId;
    return untrack(() => startBrowserAvatarNotice(id));
  });

  // Фаза 55.3: версии фото и право менять своё - только для вошедшего.
  $effect(() => {
    if (!signedIn) return;
    return untrack(() => startAvatars());
  });
  $effect(() => {
    if (!signedIn) return;
    return untrack(() => watchServerLink());
  });

  onMount(async () => {
    try {
      let authed = await loadAuthStatus();

      // Passwordless AD SSO (spike-002/003): only in a server-mode/LAN browser, only when
      // not already authenticated and not on the first-run bootstrap screen. On success the
      // backend has issued a session cookie — re-load status to populate the real user.
      // On failure `trySilentAdSso` self-suppresses (ad_skip) and we fall through to LoginPage.
      if (!authed && !isTauri && !bootstrapNeeded) {
        const ssoOk = await trySilentAdSso();
        if (ssoOk) authed = await loadAuthStatus();
      }

      if (authed) redirectAwayFromLogin();
    } catch {
      // Ignore — apiCall 401 redirect is handled in client.ts.
    } finally {
      appLoading = false;
    }
  });
</script>

{#if appLoading}
  <div class="app-loading">Загрузка...</div>
{:else if bootstrapNeeded && !authStore.user}
  <FirstRunWizard />
{:else if !authStore.user}
  <LoginPage />
{:else if authStore.user.role === 'employee'}
  <EmployeeLayout>
    <Router routes={employeeRoutes} />
  </EmployeeLayout>
{:else}
  <Layout>
    <Router {routes} />
  </Layout>
{/if}
<ProfileModal />
<ToastHost />

<style lang="scss">
  .app-loading {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 100vh;
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-secondary);
    background: var(--tr-bg);
  }
</style>
