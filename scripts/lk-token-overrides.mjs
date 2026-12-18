// Поправки токенов ДС Link поверх замороженного прототипа Фазы 46 (46-APPROVAL.md, sha256).
// Прототип после утверждения не правится; решения пользователя, принятые позже, живут здесь.
// Читают gen-lk-tokens.mjs и ui/scripts/check-lk-tokens.mjs. Ключ — «направление/тема».
//
// 2026-12-18 (261218-uy2): «свои» чертой слева без подложки во всех направлениях;
// светлый сайдбар у светлой «Малины».
const own = (bar) => ({ '--lk-own': 'transparent', '--lk-own-bar': bar });

export const LK_TOKEN_OVERRIDES = {
  'B/light': own('#A84B24'),
  'B/dark': own('#E58457'),
  'V/light': {
    ...own('#A82D66'),
    '--lk-side': '#F7F2F6',
    '--lk-side-text': '#1C1B22',
    '--lk-side-text-2': '#524F66',
    '--lk-side-hover': '#EEE5EC',
    '--lk-side-selected': '#F4DDE8',
    '--lk-accent-on-side': '#A82D66',
    '--lk-focus-side': '#A82D66',
  },
  'V/dark': own('#E2689F'),
};

/** Накладывает поправки на CSS блока токенов; неизвестный селектор или токен — ошибка. */
export function applyOverrides(css) {
  let out = css;
  for (const [key, decls] of Object.entries(LK_TOKEN_OVERRIDES)) {
    const [dir, theme] = key.split('/');
    const sel = `.lk-root[data-dir="${dir}"][data-theme="${theme}"]{`;
    const a = out.indexOf(sel);
    if (a < 0 || out.indexOf(sel, a + 1) >= 0) throw new Error(`поправка ${key}: нужен один «${sel}»`);
    const b = out.indexOf('}', a);
    let body = out.slice(a, b);
    for (const [name, value] of Object.entries(decls)) {
      const re = new RegExp(`([{;]${name}:)[^;]+`);
      if (!re.test(body)) throw new Error(`поправка ${key}: в прототипе нет ${name}`);
      body = body.replace(re, `$1${value}`);
    }
    out = out.slice(0, a) + body + out.slice(b);
  }
  return out;
}
