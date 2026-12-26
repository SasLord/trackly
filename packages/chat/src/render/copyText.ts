// Копирование текста в буфер (D-10). navigator.clipboard недоступен вне безопасного контекста
// (LAN по http), поэтому запасной путь — временный textarea и execCommand('copy').

/** `host` — элемент внутри острова: запасной textarea вставляется в него, не в document.body. */
export async function copyText(text: string, host?: HTMLElement | null): Promise<boolean> {
  try {
    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // уходим в запасной путь
  }
  try {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.setAttribute('readonly', '');
    ta.style.position = 'fixed';
    ta.style.top = '-1000px';
    ta.style.opacity = '0';
    const parent = host?.closest('.lk-root') ?? host;
    if (!parent) return false;
    parent.appendChild(ta);
    ta.select();
    const ok = document.execCommand('copy');
    parent.removeChild(ta);
    return ok;
  } catch {
    return false;
  }
}

/* global ClipboardItem */
/**
 * Два формата буфера разом (`text/html` и `text/plain`, D-18). Без `navigator.clipboard.write`
 * (LAN по http) — временное выделение внутри острова и подмена данных в событии `copy`.
 */
export async function copyRich(
  data: { html: string; text: string },
  host?: HTMLElement | null,
): Promise<boolean> {
  try {
    if (
      typeof navigator !== 'undefined' &&
      navigator.clipboard?.write &&
      typeof ClipboardItem !== 'undefined'
    ) {
      await navigator.clipboard.write([
        new ClipboardItem({
          'text/html': new Blob([data.html], { type: 'text/html' }),
          'text/plain': new Blob([data.text], { type: 'text/plain' }),
        }),
      ]);
      return true;
    }
  } catch {
    // уходим в запасной путь
  }
  try {
    const parent = host?.closest('.lk-root') ?? host;
    if (!parent) return false;
    const holder = document.createElement('textarea');
    // Пустое выделение не даёт события copy: в поле всегда есть хотя бы пробел.
    holder.value = data.text || ' ';
    holder.setAttribute('readonly', '');
    holder.style.position = 'fixed';
    holder.style.top = '-1000px';
    holder.style.opacity = '0';
    let written = false;
    holder.addEventListener('copy', (e) => {
      if (!e.clipboardData) return;
      e.preventDefault();
      e.clipboardData.setData('text/html', data.html);
      e.clipboardData.setData('text/plain', data.text);
      written = true;
    });
    parent.appendChild(holder);
    holder.select();
    const ok = document.execCommand('copy');
    parent.removeChild(holder);
    return ok && written;
  } catch {
    return false;
  }
}
