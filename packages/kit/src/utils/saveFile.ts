/**
 * Deliver in-memory bytes to the user as a saved file, in both webviews the
 * app runs in:
 *
 * - Tauri desktop webview: native save dialog (`@tauri-apps/plugin-dialog`)
 *   + `writeFile` (`@tauri-apps/plugin-fs`).
 * - LAN browser (server mode): Blob + detached `<a download>` click, with
 *   the anchor appended to the DOM before `click()` (required for the click
 *   to actually fire in some browsers) and `revokeObjectURL` deferred via
 *   `setTimeout` (revoking synchronously races the download start).
 *
 * Pattern copied from the existing `isTauri` + dynamic-import guard used in
 * `StorageSettings.svelte` / `OrgSettings.svelte` — not re-exported from
 * `$lib/api/client` because it isn't exported there (this is the third
 * independent copy of the same guard in the codebase).
 */

export type SaveFileResult = 'saved' | 'cancelled';

/** Диалог «Сохранить как» окна Tauri; `null` — отменён. */
async function pickPath(suggestedName: string): Promise<string | null> {
  const extension = suggestedName.includes('.') ? suggestedName.split('.').pop()! : '';
  const { save } = await import('@tauri-apps/plugin-dialog');
  return save({
    defaultPath: suggestedName,
    filters: extension ? [{ name: extension.toUpperCase(), extensions: [extension] }] : [],
  });
}

/** Скачивание силами браузера: файл пишется сразу на диск, не проходя через память страницы. */
export function saveFromUrl(url: string, suggestedName: string): void {
  const a = document.createElement('a');
  a.href = url;
  a.download = suggestedName;
  document.body.appendChild(a);
  a.click();
  a.remove();
}

export async function saveFile(
  bytes: Uint8Array,
  suggestedName: string,
  mimeType: string,
): Promise<SaveFileResult> {
  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  if (isTauri) {
    const path = await pickPath(suggestedName);
    if (!path) return 'cancelled';
    const { writeFile } = await import('@tauri-apps/plugin-fs');
    await writeFile(path, bytes);
    return 'saved';
  }

  const arrayBuffer = bytes.buffer.slice(
    bytes.byteOffset,
    bytes.byteOffset + bytes.byteLength,
  ) as ArrayBuffer;
  const blob = new Blob([arrayBuffer], { type: mimeType });
  const url = URL.createObjectURL(blob);
  saveFromUrl(url, suggestedName);
  setTimeout(() => URL.revokeObjectURL(url), 1000);
  return 'saved';
}
