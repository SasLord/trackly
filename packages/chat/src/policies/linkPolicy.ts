// Политика ссылок редактора чата (Phase 49, D-09, D-12). Чистые функции: без рун, DOM и TipTap,
// проверяются гейтом check-chat-linkify-editor. Допустимость адреса решает ТОЛЬКО isAllowedHref
// (зеркало серверной грамматики D-19); здесь — классификация, выбор кандидата и подтверждение.

import { isAllowedHref } from '../doc/docSchema';

export type HrefKind = 'web' | 'mail' | 'unc' | 'file' | 'bad';

/** Вид адреса: http/https, mailto, сетевая папка UNC, file://сервер; иначе `bad`. */
export function classifyHref(href: string): HrefKind {
  if (!isAllowedHref(href)) return 'bad';
  if (href.startsWith('\\\\')) return 'unc';
  const scheme = href.slice(0, href.indexOf(':')).toLowerCase();
  if (scheme === 'http' || scheme === 'https') return 'web';
  if (scheme === 'mailto') return 'mail';
  if (scheme === 'file') return 'file';
  return 'bad';
}

const TRAILING_PUNCT = new Set(['.', ',', ';', ':', '!', '?', ')']);

/**
 * Адрес-кандидат из одного слова (D-09). Слово — без пробельных символов (пути с пробелами
 * автоматически не ловятся, их задают через Ctrl+K). Хвостовая пунктуация срезается, затем
 * адрес обязан пройти isAllowedHref; локальные пути и запрещённые схемы дают null.
 */
export function linkCandidate(token: string): string | null {
  if (token === '' || /\s/u.test(token)) return null;
  let end = token.length;
  while (end > 0 && TRAILING_PUNCT.has(token[end - 1] as string)) end -= 1;
  const cand = token.slice(0, end);
  if (cand === '') return null;
  return isAllowedHref(cand) ? cand : null;
}

export interface TextPart {
  text: string;
  /** Адрес ссылки или null у обычного текста. */
  href: string | null;
}

/**
 * Простой текст (комментарий специалиста, Фаза 56) -> куски «текст / ссылка» по тем же правилам,
 * что у слова в сообщении (linkCandidate). Скобки и кавычки вокруг адреса остаются текстом;
 * склейка кусков всегда даёт исходный текст.
 */
export function linkParts(text: string): TextPart[] {
  const out: TextPart[] = [];
  let plain = '';
  for (const token of text.split(/(\s+)/u)) {
    const from = /^[(«"'„]*/u.exec(token)?.[0].length ?? 0;
    const href = linkCandidate(token.slice(from).replace(/[»"'“”.,;:!?)]+$/u, ''));
    if (href === null) {
      plain += token;
      continue;
    }
    plain += token.slice(0, from);
    if (plain !== '') out.push({ text: plain, href: null });
    out.push({ text: href, href });
    plain = token.slice(from + href.length);
  }
  if (plain !== '') out.push({ text: plain, href: null });
  return out;
}

/** Текст без схемы, регистра и хвостового слэша — для сравнения с адресом. */
function normalizeAddress(s: string): string {
  let t = s.trim().toLowerCase();
  t = t.replace(/^(?:https?:\/\/|mailto:)/u, '');
  while (t.endsWith('/')) t = t.slice(0, -1);
  return t;
}

/** Похож ли видимый текст ссылки на адрес (схема, домен.зона или почта). */
function looksLikeAddress(text: string): boolean {
  const t = text.trim();
  if (t === '' || /\s/u.test(t)) return false;
  if (t.includes('://') || /^mailto:/iu.test(t)) return true;
  if (/^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/u.test(t)) return true;
  return /^[\p{L}\p{N}-]+(?:\.[\p{L}\p{N}-]+)*\.\p{L}{2,}(?:[/?#]\S*)?$/u.test(t);
}

/**
 * Нужно ли подтверждение перед открытием (D-12): UNC и file:// — всегда (утечка NTLM, IN-01);
 * http/https/mailto — когда видимый текст похож на адрес и не совпадает с настоящим.
 * Недопустимый адрес не открывается вообще — для него тоже требуется подтверждение.
 */
export function needsLinkConfirm(href: string, visibleText: string): boolean {
  const kind = classifyHref(href);
  if (kind === 'unc' || kind === 'file' || kind === 'bad') return true;
  if (!looksLikeAddress(visibleText)) return false;
  return normalizeAddress(visibleText) !== normalizeAddress(href);
}
