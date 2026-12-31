import type { IconName } from '@trackly/link-design/icons';

const TYPE_ICONS: Record<string, IconName> = { repair: 'wrench', cartridge_replace: 'printer' };

/** Значок типа заявки: один в списке и в шапке карточки. */
export const requestTypeIcon = (type: string): IconName => TYPE_ICONS[type] ?? 'request';
