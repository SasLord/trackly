import type { UserRole } from '$lib/stores/auth.svelte';

export type SidebarItem = {
  kind: 'item';
  route: string;
  label: string;
  phase?: number | string;
  /** If set, only users with one of these roles see this item. Omit = visible to all. */
  roles?: UserRole[];
  /** Серверный счётчик у пункта (Фаза 41.5). */
  counter?: 'requestsUnread' | 'chatUnread';
};
export type SidebarDivider = { kind: 'divider' };
export type SidebarEntry = SidebarItem | SidebarDivider;

// PINNED: 15 items + 4 dividers = 19 entries — source of truth per UI-SPEC §Copywriting Sidebar.
// Dividers after: Места (entry 4), Акты (entry 8), Чат (entry 13), Link (entry 17).
export const SIDEBAR_ITEMS: SidebarEntry[] = [
  { kind: 'item', route: '/', label: 'Дашборд', phase: 7 },
  { kind: 'item', route: '/map', label: 'Карта', phase: 'v2' },
  { kind: 'item', route: '/places', label: 'Места', phase: 39, roles: ['admin', 'manager'] },
  { kind: 'divider' },
  { kind: 'item', route: '/devices', label: 'Устройства' },
  { kind: 'item', route: '/groups', label: 'Группы', phase: 41, roles: ['admin', 'manager'] },
  { kind: 'item', route: '/acts', label: 'Акты' },
  { kind: 'divider' },
  { kind: 'item', route: '/printers', label: 'Принтеры', phase: 6 },
  { kind: 'item', route: '/cartridges', label: 'Картриджи' },
  { kind: 'item', route: '/requests', label: 'Заявки', phase: 6, counter: 'requestsUnread' },
  { kind: 'item', route: '/chat', label: 'Чат', phase: 48, counter: 'chatUnread' },
  { kind: 'divider' },
  { kind: 'item', route: '/reports', label: 'Отчёты', phase: 7 },
  { kind: 'item', route: '/users', label: 'Пользователи', phase: 5, roles: ['admin'] },
  { kind: 'item', route: '/link', label: 'Link', phase: 44, roles: ['admin'] },
  { kind: 'divider' },
  { kind: 'item', route: '/settings', label: 'Настройки', phase: 7, roles: ['admin'] },
  { kind: 'item', route: '/showcase', label: 'Витрина компонентов', roles: ['admin'] },
];

/**
 * Returns sidebar entries visible to the given role.
 * Items without a `roles` field are visible to everyone.
 * В десктопе (`isTauri`, передаёт Sidebar) пункт «Чат» скрыт (T-48-25-01).
 * Dividers adjacent to hidden items are preserved (cosmetic—layout handles them).
 */
export function getVisibleItems(role: UserRole | null, isTauri = false): SidebarEntry[] {
  return SIDEBAR_ITEMS.filter((entry) => {
    if (entry.kind === 'divider') return true;
    // Чат в десктопе скрыт (T-48-25-01).
    if (isTauri && entry.route === '/chat') return false;
    if (!entry.roles) return true;
    if (role === null) return false;
    return entry.roles.includes(role);
  });
}

/**
 * Шаблон активного пункта сайдбара для `use:active` svelte-spa-router.
 * Причина: `use:active` сверяет шаблон с `location + '?' + querystring`, а
 * шаблон строкового пути (regexparam) querystring не допускает, из-за чего
 * любой переход `#/<раздел>?id=N` снимал подсветку пункта. Здесь хвост `?...`
 * допускается; сопоставление остаётся строгим по сегменту.
 */
export function sidebarActivePattern(route: string): RegExp {
  const base = route.replace(/\/+$/, '').replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  return new RegExp('^' + base + '/?(?:\\?.*)?$', 'i');
}
