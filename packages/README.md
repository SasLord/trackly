# packages/ — общие пакеты фронтенда

Рабочие пакеты pnpm-монорепо: `@trackly/design`, `@trackly/kit`, `@trackly/transport`,
`@trackly/attachments`, `@trackly/chat`, `@trackly/chatmod`, `@trackly/requests`, `@trackly/link-design`. Их потребители — `ui/` (Trackly) и `link-ui/` (Trackly Link).
Решение о составе — ADR 0001.

`@trackly/chatmod` — общая логика модерации чата (фаза 52, D-25): обёртки `chatmod_*`, чистые
функции экранов, стор режима расследования, стор чужой ленты и окно «История правок». Экраны-вкладки
у каждого клиента свои. Тосты клиент внедряет через `setModToast` из
`@trackly/chatmod/modeStore.svelte` (до `mount`): без этого тост о выключении режима не покажется.
Пакет не берёт `--tr-*`, компоненты и тосты kit Trackly (гейт `[B7]`).

`@trackly/requests` — общая логика заявок без экранов (фаза 57, D-01): вызовы сервера и типы, лента,
поиск, непрочитанное, чат заявки и полоса состояния, подписи истории и статусов, источник и тексты
уведомлений, правила формы и отмены. Экраны у каждого клиента свои (D-02), обработка заявки и акты
остаются в `ui/`. Зависимость односторонняя: `requests` берёт `chat`, `kit`, `transport`,
`attachments`, а `chat` о заявках не знает. Пакет не берёт `--tr-*`, компоненты и тосты kit Trackly:
тост показывает клиент через адаптер (гейт `[B7]`).

## Правило содержимого

В пакет идёт только код без зависимости от домена Trackly: никаких импортов `ui/`,
`bindings*`, `auth`, `features/*`, `$lib/*`. Гейт `ui/scripts/check-workspace-boundaries.mjs`
(в `pnpm --dir ui lint`) это проверяет. Код, тянущий домен, остаётся в `ui/`.

## Механизм разрешения импортов (спайк A1, решение)

Принят вариант (a): **source-package с wildcard-`exports`**, без алиасов в `vite.config.ts`
и без `paths` в `tsconfig.json`. Пакет не собирается заранее: Vite компилирует `.svelte` и
`.ts` прямо из `packages/<имя>/src` (workspace-символическая ссылка резолвится вне
`node_modules`, поэтому `@sveltejs/vite-plugin-svelte` обрабатывает файлы как исходники).
Спайк на `Button.svelte` (вместе с его зависимостью `Spinner.svelte`): `vite build`
и `svelte-check` зелёные.

Пример `packages/kit/package.json`:

```json
"exports": {
  "./components/*": { "svelte": "./src/components/*", "default": "./src/components/*" },
  "./utils/*": "./src/utils/*.ts",
  "./stores/*": "./src/stores/*.ts"
}
```

Ограничение: `ui/vite.config.ts` и будущий `link-ui/vite.config.ts` обязаны разрешать
`@trackly/*` одинаково — через workspace-зависимость (`"@trackly/kit": "workspace:*"` в
`package.json` потребителя) и без собственных алиасов на эти имена.

## Формат спецификаторов

`@trackly/<пакет>/<подпуть от packages/<пакет>/src>`: для `.svelte` — с расширением
(`@trackly/kit/components/Button.svelte`), для `.ts` — без (`@trackly/kit/utils/date`,
`.svelte.ts` -> `.svelte`: `@trackly/kit/stores/toast.svelte`). Внутри одного пакета
остаются относительные импорты. Реэкспорт-прокладок в `ui/` нет.

Новый подкаталог пакета требует записи в `exports` пакета.

## Переезд файлов

Только кодмодом `ui/scripts/_move-codemod.mjs`:

```
node ui/scripts/_move-codemod.mjs --classify <from>...      # можно ли переносить
node ui/scripts/_move-codemod.mjs --apply <from>=<to>...    # git mv + правка спецификаторов + move-map
```

Пути — относительно корня репозитория. После `--apply`: `pnpm --dir ui lint`,
`pnpm --dir ui svelte-check`, `pnpm --dir ui exec vite build`. Если переехавший файл
был входом гейта вне `walk()` (раздел `pinned` в `gate-coverage.baseline.json`),
в том же коммите перенацелить гейт и осознанно обновить `pinned`.

## Покрытие гейтов кода (спайк A4)

`pnpm --dir ui lint` и `pnpm --dir ui svelte-check` покрывают `packages/*/src` и `link-ui/src`:

- **svelte-check**: `ui/tsconfig.json` `include` расширен на `../packages/*/src/**/*` и
  `../link-ui/src/**/*`. Каждому каталогу нужен `svelte.config.js` (реэкспорт
  `ui/svelte.config.js`): без него svelte-check берёт fallback `svelte-preprocess` и падает
  на `<script lang="ts">`. Файлы `packages/svelte.config.js`, `link-ui/svelte.config.js`.
- **eslint**: ESLint 9 не линтует файлы вне каталога конфига, поэтому `eslint .` в `ui/`
  пакеты не видит. Обёртка `ui/scripts/_eslint-workspaces.mjs` запускает eslint из
  `packages/` (и `link-ui/`, когда появится `src/`) с конфигом-реэкспортом
  `eslint.config.mjs`. Пустой `packages/` — ошибка.
- **prettier**: `prettier --check . ../packages ../link-ui`; prettier ищет конфиг вверх от
  файла, поэтому в `packages/prettier.config.mjs` (и `link-ui/prettier.config.mjs`) лежит
  конфиг, повторяющий `ui/.prettierrc.json` с плагином, резолвленным из `ui/node_modules`.

Покрытие доказано мутациями на `packages/kit/src/components/Button.svelte`:
TS-ошибка -> svelte-check красный; сдвиг отступа -> prettier красный; `var` без
использования -> eslint красный; после возврата всё зелёное.

## Иконки ДС Link (`@trackly/link-design`)

Каждая иконка — файл `packages/link-design/icons/<имя>.svg`. `src/icons.ts` собирается из
папки, руками его не правят. Заменить иконку:

1. положить свой SVG под тем же именем;
2. из корня репозитория запустить `node scripts/gen-lk-icons.mjs`;
3. закоммитить SVG и `src/icons.ts` вместе. Иконка сменится всюду со следующей сборкой.

Новая иконка — новый файл; его имя без `.svg` сразу доступно как `name` в `Icon.svelte`.

Требования к файлу (иначе генератор назовёт файл и причину, а `icons.ts` не изменит):

- имя из строчных латинских букв, цифр и дефиса;
- у `<svg>` только `viewBox="0 0 20 20"` и `xmlns`. Иконку с сетки 24×24 надо пересчитать в
  редакторе: поменять одно число в `viewBox` нельзя, контур выйдет за край;
- внутри только `path` (`d`), `circle` (`cx`, `cy`, `r`) и `rect` (`x`, `y`, `width`, `height`, `rx`),
  без групп, комментариев, стилей и сценариев;
- без цветов и толщины линий: цвет текста и штрих 1.5 задаёт `Icon.svelte`. Залитая фигура без
  штриха — `fill="currentColor"` у `path`.

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20">
  <circle cx="9" cy="9" r="5.5"/>
  <path d="M13.2 13.2L17 17"/>
</svg>
```

`everyone-sm` — упрощённый вариант `everyone` для размера до 14px, менять их вместе. Источник и
лицензию чужой иконки записать в `THIRD-PARTY-NOTICES.md`. Расхождение папки и `icons.ts` ловит
`ui/scripts/check-lk-icons.mjs` (в `pnpm --dir ui lint`).

## Стили и тема (`@trackly/design`, спайк A2)

Токены, брейкпоинты и глобальные стили живут в `packages/design/src/styles/`;
`theme-init.js` — в `packages/design/public/`. Принятая форма (вариант 0 из ряда
loadPaths / алиас / относительный путь — ничего из них не понадобилось): Sass внутри
Vite резолвит пакет через `exports` workspace-зависимости.

- глобально: `import '@trackly/design/global.scss';` в точке входа приложения
  (`scss.prependData` не используется — отвергнуто);
- в компоненте: `@use '@trackly/design/breakpoints' as bp;`;
- `theme-init.js`: `import themeInit from '@trackly/design/vite-plugin'` в `plugins`
  `vite.config.ts` — отдаёт файл в dev и эмитит в корень `dist`; `index.html` ссылается
  на внешний `/theme-init.js` (CSP `script-src 'self'`).

Подтверждено `vite build` (токены в CSS), `svelte-check` и `pnpm lint`.
