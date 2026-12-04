// Решения вкладки «Компьютеры» (фаза 45.1, план 11; D-07, D-08, D-11, D-14, D-16, D-17).
// Чистый модуль без рун и рантайм-импортов: разметка (ComputersTab) только отображает результат,
// а решения проверяет поведенческий гейт scripts/check-computers-view.mjs.
// Формулы недоступности «Обновить сейчас» здесь НЕТ: UI читает updateNowBlock от сервера.
import type { LinkDeviceRowDto } from '../../bindings';

export type StatusTone = 'danger' | 'secondary';
export interface StatusLine {
  text: string;
  tone: StatusTone;
}

export const TXT = {
  errDownload: 'ошибка скачивания',
  errSignature: 'ошибка подписи',
  errInstall: 'ошибка установки',
  installing: 'устанавливается',
  waitIdle: 'ждёт простоя',
  downloading: 'скачивается',
  waitConnect: 'ожидает подключения',
} as const;

/** Полные формулировки для подсказки (UI-SPEC §8). */
const TIP_STATE = {
  errDownload: 'не удалось скачать сборку',
  errSignature: 'подпись сборки не прошла проверку, сборка не установлена',
  errInstall: 'установщик завершился с ошибкой',
  downloading: 'скачивается',
  downloaded: 'скачано, ждёт простоя сотрудника',
  installing: 'устанавливается',
  pending: 'ожидает подключения компьютера',
} as const;

export const REASON = {
  upToDate: 'Уже установлена назначенная версия',
  noBuild: 'Сборка для этого компьютера не назначена',
  pending: 'Уже ожидает подключения',
  deleteOnline: 'Компьютер сейчас в сети. Удалить можно только отключённый — сначала запретите его',
  laggingNone: 'Все компьютеры на назначенных версиях или уже ждут подключения',
} as const;

const isWindows = (r: LinkDeviceRowDto) => r.os.toLowerCase().includes('windows');

/** Версия совпала с целевой: прежнее состояние устарело и не показывается. */
const settled = (r: LinkDeviceRowDto) =>
  isWindows(r) && !!r.targetVersion && r.clientVersion === r.targetVersion;

type StateKey = keyof typeof TIP_STATE;

function stateKey(r: LinkDeviceRowDto): StateKey | null {
  if (settled(r)) return null;
  if (r.updateState === 'error') {
    if (r.updateReason === 'download') return 'errDownload';
    if (r.updateReason === 'signature') return 'errSignature';
    if (r.updateReason === 'install') return 'errInstall';
    return null;
  }
  if (r.updateState === 'installing') return 'installing';
  if (r.updateState === 'downloaded') return 'downloaded';
  if (r.updateState === 'downloading') return 'downloading';
  if (r.updateNowPending && !r.online) return 'pending';
  return null;
}

/** Одна строка состояния под версией по приоритету; null — строки нет. */
export function statusLine(r: LinkDeviceRowDto): StatusLine | null {
  switch (stateKey(r)) {
    case 'errDownload':
      return { text: TXT.errDownload, tone: 'danger' };
    case 'errSignature':
      return { text: TXT.errSignature, tone: 'danger' };
    case 'errInstall':
      return { text: TXT.errInstall, tone: 'danger' };
    case 'installing':
      return { text: TXT.installing, tone: 'secondary' };
    case 'downloaded':
      return { text: TXT.waitIdle, tone: 'secondary' };
    case 'downloading':
      return { text: TXT.downloading, tone: 'secondary' };
    case 'pending':
      return { text: TXT.waitConnect, tone: 'secondary' };
    default:
      return null;
  }
}

/** Подсказка ячейки «Версия»: строки без данных пропускаются. */
export function versionTooltip(r: LinkDeviceRowDto, fmt: (ts: number) => string): string {
  const lines: string[] = [];
  if (r.clientVersion) lines.push(`Установлена: ${r.clientVersion}`);
  if (r.targetVersion) lines.push(`Назначена: ${r.targetVersion}`);
  const k = stateKey(r);
  if (k) {
    const at = r.updateStateAt != null ? ` — ${fmt(r.updateStateAt)}` : '';
    lines.push(`Состояние: ${TIP_STATE[k]}${at}`);
  }
  if (r.lastCheckAt != null) lines.push(`Последняя проверка: ${fmt(r.lastCheckAt)}`);
  if (r.updateBuild) lines.push(`Сборка в работе: ${r.updateBuild}`);
  return lines.join('\n');
}

/** Не устаревшие первыми; внутри — «в сети», затем lastSeenAt по убыванию. */
export function sortRows(rows: LinkDeviceRowDto[]): LinkDeviceRowDto[] {
  return [...rows].sort((a, b) => {
    if (a.stale !== b.stale) return a.stale ? 1 : -1;
    if (a.online !== b.online) return a.online ? -1 : 1;
    return (b.lastSeenAt ?? 0) - (a.lastSeenAt ?? 0);
  });
}

/** D-08: кого затронет «Обновить все отстающие». */
export function laggingTargets(rows: LinkDeviceRowDto[]): LinkDeviceRowDto[] {
  return rows.filter((r) => !r.hidden && r.updateNowBlock == null);
}

/** D-17: кандидаты «Удалить устаревшие». */
export function staleTargets(rows: LinkDeviceRowDto[]): LinkDeviceRowDto[] {
  return rows.filter((r) => r.stale && !r.online && !r.hidden);
}

export type MenuKey =
  | 'update_now'
  | 'pin_stable'
  | 'unpin'
  | 'test_add'
  | 'test_remove'
  | 'hide'
  | 'show'
  | 'ban'
  | 'allow'
  | 'delete';

export interface MenuItem {
  key: MenuKey;
  label: string;
  /** Причина недоступности (пункт aria-disabled, причина в title); null — доступен. */
  disabledReason: string | null;
  danger: boolean;
  separatorBefore: boolean;
}

function updateNowDisabled(block: string | null): string | null {
  if (block === 'up_to_date') return REASON.upToDate;
  if (block === 'no_build') return REASON.noBuild;
  if (block === 'pending') return REASON.pending;
  return null;
}

/** Состав меню строки «⋮» (UI-SPEC §10), опасные пункты последние. */
export function menuModel(r: LinkDeviceRowDto): MenuItem[] {
  const out: MenuItem[] = [];
  let lastGroup = 0;
  const item = (
    group: number,
    key: MenuKey,
    label: string,
    disabledReason: string | null = null,
    danger = false,
  ) => {
    out.push({
      key,
      label,
      disabledReason,
      danger,
      separatorBefore: lastGroup !== 0 && lastGroup !== group,
    });
    lastGroup = group;
  };

  if (!r.banned && isWindows(r)) {
    item(1, 'update_now', 'Обновить сейчас', updateNowDisabled(r.updateNowBlock));
    const device = r.channelSource === 'device';
    if (r.channel === 'stable' && device) item(2, 'unpin', 'Снять закрепление');
    else item(2, 'pin_stable', 'Закрепить за стабильным');
    if (r.channel === 'test' && device) item(2, 'test_remove', 'Убрать из тестового состава');
    else item(2, 'test_add', 'Добавить в тестовый состав');
  }
  item(3, r.hidden ? 'show' : 'hide', r.hidden ? 'Показать' : 'Скрыть');
  if (r.banned) item(4, 'allow', 'Разрешить');
  else item(4, 'ban', 'Запретить…', null, true);
  item(4, 'delete', 'Удалить…', r.online ? REASON.deleteOnline : null, true);
  return out;
}
