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
