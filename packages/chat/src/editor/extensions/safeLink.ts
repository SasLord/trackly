import Link from '@tiptap/extension-link';
import { isAllowedHref } from '../../doc/docSchema';

/**
 * Ссылка строго по грамматике D-19: единственный атрибут `href`, схема проверяется тем же
 * зеркалом, что и на сервере (ftp/tel/sms/относительные отвергаются). Автоссылки и открытие по
 * клику выключены: клик по ссылке в поле ввода не должен уводить из редактора.
 */
export const SafeLink = Link.extend({
  addAttributes() {
    return { href: { default: null } };
  },
}).configure({
  openOnClick: false,
  autolink: false,
  linkOnPaste: false,
  isAllowedUri: (url: string) => isAllowedHref(url),
});
