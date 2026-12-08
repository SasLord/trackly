import { invoke } from '@tauri-apps/api/core';

export interface LinkInfo {
  version: string;
  webview: string | null;
  install_path: string;
  /** Имя компьютера; пустая строка, если ОС его не отдала. */
  computer: string;
}

/** Данные окна «О программе» из команды `link_info`; вне Tauri — null. */
export async function loadLinkInfo(): Promise<LinkInfo | null> {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return null;
  try {
    return await invoke<LinkInfo>('link_info');
  } catch {
    return null;
  }
}

/** Пустое значение в окне и диагностике показывается тире. */
function orDash(v: string | null | undefined): string {
  return v && v.trim() ? v : '—';
}

/**
 * Текст диагностики для буфера: «Подпись: значение» по строке. Строка WebView2 есть,
 * только если значение пришло (на macOS и Linux его нет). Только версия, WebView2,
 * папка программы, сервер и имя компьютера (T-48-28-01).
 */
export function formatDiagnostics(info: LinkInfo | null, server: string | null): string {
  const lines = [`Версия: ${orDash(info?.version)}`];
  if (info?.webview) lines.push(`WebView2: ${info.webview}`);
  lines.push(
    `Папка программы: ${orDash(info?.install_path)}`,
    `Сервер: ${orDash(server)}`,
    `Компьютер: ${orDash(info?.computer)}`,
  );
  return lines.join('\n');
}
