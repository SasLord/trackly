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

// Добавления: токены, которых в прототипе нет. 2026-12-27 (Фаза 55.2, D-08): цвета присутствия.
const presence = (online, away, offline) => ({
  '--lk-presence-online': online,
  '--lk-presence-away': away,
  '--lk-presence-offline': offline,
});

// 2026-12-29 (Фаза 56, DSN-04): тона событий и статусов заявки, одинаковые во всех направлениях.
// Акцент для статусов не годится: в «Б» он терракота, в «В» малина и путается с «отклонена».
const STATUS = {
  light: { '--lk-info-text': '#2a63b8', '--lk-success-text': '#186a41' },
  dark: { '--lk-info-text': '#7db0f5', '--lk-success-text': '#3fbf7f' },
};

export const LK_TOKEN_ADDITIONS = {
  'A/light': { ...presence('#1e7f4f', '#ad7400', '#7d8792'), ...STATUS.light },
  'A/dark': { ...presence('#3fbf7f', '#e0a82e', '#6f7984'), ...STATUS.dark },
  'B/light': { ...presence('#1e7f4f', '#ad7400', '#8c7b6a'), ...STATUS.light },
  'B/dark': { ...presence('#3fbf7f', '#e0a82e', '#85776a'), ...STATUS.dark },
  'V/light': { ...presence('#1e7f4f', '#ad7400', '#817e94'), ...STATUS.light },
  'V/dark': { ...presence('#3fbf7f', '#e0a82e', '#76728a'), ...STATUS.dark },
};

// Единая шкала заголовков (G-6, Фаза 49): общая для всех направлений, в блоке «.lk-root».
// Раньше была вписана в tokens.scss руками, и перегенерация её стирала.
const headings = Object.fromEntries(
  [
    [26, 32],
    [22, 28],
    [18, 24],
    [16, 22],
    [15, 20],
    [14, 20],
  ].flatMap(([fs, lh], i) => [
    [`--lk-h${i + 1}-fs`, `${fs}px`],
    [`--lk-h${i + 1}-lh`, `${lh}px`],
  ]),
);

// Кадрирование и кольцо фото (Фаза 55.3): лежат на фотографии, поэтому от темы не зависят.
export const LK_ROOT_ADDITIONS = {
  ...headings,
  '--lk-crop-dim': 'rgba(0, 0, 0, 0.55)',
  '--lk-crop-ring': '#ffffff',
  '--lk-crop-ring-outer': 'rgba(0, 0, 0, 0.6)',
  '--lk-avatar-ring': 'rgba(127, 127, 127, 0.35)',
};

/** Дописывает объявления в конец блока; уже существующий токен — ошибка. */
function appendDecls(block, key, decls) {
  let body = block.replace(/;?\s*$/, ';');
  for (const [name, value] of Object.entries(decls)) {
    if (new RegExp(`[{;\\s]${name}\\s*:`).test(block))
      throw new Error(`добавление ${key}: в прототипе уже есть ${name}`);
    body += `${name}:${value};`;
  }
  return body;
}

/** Правит блок «направление/тема» (или общий «.lk-root») функцией edit; селектор обязан встречаться ровно раз. */
function editBlock(css, key, edit) {
  const [dir, theme] = key.split('/');
  const sel =
    key === 'root' ? '.lk-root{' : `.lk-root[data-dir="${dir}"][data-theme="${theme}"]{`;
  const a = css.indexOf(sel);
  if (a < 0 || css.indexOf(sel, a + 1) >= 0) throw new Error(`поправка ${key}: нужен один «${sel}»`);
  const b = css.indexOf('}', a);
  return css.slice(0, a) + edit(css.slice(a, b)) + css.slice(b);
}

/**
 * Накладывает поправки и добавления на CSS блока токенов. Ошибка: неизвестный селектор,
 * замена токена, которого нет, добавление токена, который уже есть.
 */
export function applyOverrides(css) {
  let out = css;
  for (const [key, decls] of Object.entries(LK_TOKEN_OVERRIDES)) {
    out = editBlock(out, key, (block) => {
      let body = block;
      for (const [name, value] of Object.entries(decls)) {
        const re = new RegExp(`([{;]${name}:)[^;]+`);
        if (!re.test(body)) throw new Error(`поправка ${key}: в прототипе нет ${name}`);
        body = body.replace(re, `$1${value}`);
      }
      return body;
    });
  }
  for (const [key, decls] of Object.entries(LK_TOKEN_ADDITIONS))
    out = editBlock(out, key, (block) => appendDecls(block, key, decls));
  out = editBlock(out, 'root', (block) => appendDecls(block, 'root', LK_ROOT_ADDITIONS));
  return out;
}
