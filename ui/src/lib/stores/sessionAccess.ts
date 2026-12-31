// Фаза 55, план 13: перечитывание своей роли после изменения доступа (auth_status).
// Роль в authStore нужна только для отображения; каждый запрос проверяет сервер.
import { apiCall } from '@trackly/transport/client';
import { isTauri } from '@trackly/transport/transport.svelte';
import { onWsEvent, onWsResync } from '@trackly/transport/ws';
import { authStore, type UserRole } from '$lib/stores/auth.svelte';
import { getVisibleItems } from '../../features/layout/sidebar-config';
import type { AuthStatusDto } from '../../bindings';

/** Маршруты сотрудника; routes.ts не импортируется: он тянет весь UI администратора. */
const EMPLOYEE_ROUTES = ['/', '/requests', '/devices', '/chat'];

function isRouteAllowed(role: UserRole): boolean {
  const route = window.location.hash.replace(/^#/, '').split('?')[0] || '/';
  if (role === 'employee') return EMPLOYEE_ROUTES.includes(route);
  return getVisibleItems(role).some((e) => e.kind === 'item' && e.route === route);
}

async function readOnce(): Promise<void> {
  const asked = authStore.user?.id;
  let status: AuthStatusDto;
  try {
    status = await apiCall<AuthStatusDto>('auth_status', {});
  } catch {
    // Нет связи: ничего не меняем, после восстановления придёт ресинк.
    return;
  }
  const current = authStore.user;
  // Пока шёл ответ, вышли или вошёл другой: он о прежнем пользователе.
  if (current === null || current.id !== asked) return;
  if (!status.user) {
    window.location.hash = '#/login';
    authStore.user = null;
    return;
  }
  const next = {
    id: status.user.id,
    login: status.user.login,
    fullName: status.user.full_name,
    role: status.user.role as UserRole,
  };
  // Без изменений не переприсваиваем, чтобы не перерисовывать оболочку.
  if (next.id === current.id && next.role === current.role && next.fullName === current.fullName) {
    return;
  }
  const roleChanged = next.role !== current.role;
  authStore.user = next;
  // id пользователя прежний, App хеш не сбросит: уходим с чужого раздела сами.
  if (roleChanged) {
    if (!isRouteAllowed(next.role)) window.location.hash = '#/';
  }
}

let pending: Promise<void> | null = null;
let sent = false;
let stale = false;

async function run(): Promise<void> {
  do {
    stale = false;
    // Вызовы того же тика (App и страница на одно событие) делят один запрос.
    await Promise.resolve();
    sent = true;
    await readOnce();
    sent = false;
    // Событие после отправки запроса могло в ответ не попасть: читаем ещё раз.
  } while (stale);
}

export function refreshSessionAccess(): Promise<void> {
  // Личность десктопа серверная, auth_status пользователя не возвращает.
  if (isTauri) return Promise.resolve();
  if (pending === null) {
    pending = run().finally(() => {
      pending = null;
    });
  } else {
    if (sent) stale = true;
  }
  return pending;
}

export function startSessionAccessWatch(): () => void {
  const offEvent = onWsEvent((ev) => {
    if (ev.type === 'access_changed') void refreshSessionAccess();
  });
  const offResync = onWsResync(() => {
    void refreshSessionAccess();
  });
  return () => {
    offEvent();
    offResync();
  };
}
