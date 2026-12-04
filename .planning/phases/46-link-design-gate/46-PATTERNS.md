# Фаза 46: Дизайн-прототипы чата и Link (design gate) - карта паттернов

**Составлено:** 2026-12-05
**Файлов к созданию:** 8 (кода продукта нет; правки существующих файлов — только подключение гейта в CI и, по D-35, REQUIREMENTS/ROADMAP после рубежей)
**Аналогов найдено:** 5 точных/по роли из 8; для прототипа как такового прямого аналога нет (см. «Аналога нет»)

## Классификация файлов

| Новый / изменяемый файл | Роль | Поток данных | Ближайший аналог | Качество |
|---|---|---|---|---|
| `.planning/phases/46-link-design-gate/prototype/index.html` | прототип (UI, статика) | event-driven (клики, пульт) + моки в памяти | `.planning/reference/design-system-v2/*.dc.html` (по роли «HTML-эскиз в `.planning`», по токенам); тексты и поведение служебных экранов — `link-ui/src/components/*` | role-match (самодостаточности у аналога нет) |
| `.../prototype/rubezh-1.html` | прототип (сравнение направлений) | event-driven | `.planning/reference/design-system-v2/Foundations.dc.html` (страница-витрина токенов) | role-match |
| `.../prototype/README.md` | документ | — | `.planning/phases/23-design-tokens-foundations/23-PATTERNS.md` (по тону/структуре), атрибуция — по RESEARCH «Эмодзи» | partial |
| `scripts/check-prototype.mjs` (+ ветка `--selftest`) | гейт CI/локальный (utility) | batch (статический анализ файлов) | `scripts/check-link-no-channel-words.mjs` (корневой, zero-dep, selftest мутантами, подключён в `ci-fast.yml`) | exact |
| `.github/workflows/ci-fast.yml` (+1 строка в шаге «Root gate selftests») | config | — | строки 36-42 того же файла | exact |
| `.../46-LINK-DESIGN-SYSTEM.md` | документ (токены + компоненты) | transform (значения из прототипа → таблицы) | `packages/design/src/styles/_tokens.scss` (имена и группировка токенов), `ui/scripts/check-contrast.mjs` (таблица пар и порогов) | role-match |
| `.../46-APPROVAL.md` | документ (запись утверждения) | — | нет в репо (ни одного `*APPROVAL*`) | no-analog |
| `.../46-ROUNDS.md` (необязательно, журнал раундов) | документ | — | нет | no-analog |

## Назначение паттернов

### `scripts/check-prototype.mjs` (гейт, batch)

**Аналог:** `scripts/check-link-no-channel-words.mjs` (285 строк). Копировать каркас целиком.

**Шапка и импорты** (строки 1-37) — комментарий «зачем / что сканируется / чего не видит / исключения / selftest / zero-dependency / Usage», затем:
```js
#!/usr/bin/env node
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, '..');
const TAG = '[check-prototype]';
```
Только `node:*`, совместимо с Node 20 (CI), без `--experimental`.

**Ядро: чистые экспортируемые функции + `scan(root)`** (строки 127-186): `stripUiComments(src)` снимает `<!-- -->`, `/* */`, `//` с сохранением нумерации строк (`blank = m => m.replace(/[^\n]/g,' ')`); `walk(dir, exts)` пропускает `node_modules`/`dist`; `scan(root)` возвращает массив `{file, line, word}`; `report()` печатает `${TAG} file:line: ...`. Для V-01 (внешние ссылки) и V-08 (слова UPD-05 только в секции «О программе»/диагностики) использовать ровно эту схему «сначала снять комментарии, потом искать». Атрибуционные URL в комментариях при этом автоматически разрешены (V-01).

**Ключ-исключения** (строки 39-40): `const ALLOW = new Map()` — `путь:слово -> причина`, по умолчанию пуст. Для V-07 (белый список имён) завести не ALLOW, а явный массив разрешённых имён из шапки UI-SPEC (вымышленные ФИО, «Отдел снабжения», `trackly.example.local`, `PC-EXAMPLE-01`) — в самом скрипте, без реальных данных.

**Selftest: чистая база + мутанты с ровно одним якорем** (строки 196-273):
```js
const count = src.split(m.anchor).length - 1;
if (count !== 1) return fail(`${m.name}: якорь встречается ${count} раз, нужно ровно 1`);
write(root, { ...CLEAN, [m.file]: src.replace(m.anchor, m.to) });
if (!scan(root).some((h) => h.file === m.file)) fail(`${m.name}: мутант не пойман`);
```
Мутанты для прототипа: внешний `<script src>`, `fetch(`, `@import`, дубль `id=`, пропавший `data-screen="S-12"`, ФИО вне белого списка, e-mail/IPv4, `.png` в `prototype/`, слово «канал» в секции «О программе», токен ниже порога контраста. Допустимые конструкции в базе: URL внутри комментария, `xmlns="http://www.w3.org/2000/svg"`. Учесть урок памяти: якорь обязан быть уникальным, иначе `replace(...,1)` снимет гейт у соседа.

**Контраст (V-09):** формулу WCAG 2.x не писать заново — скопировать `relativeLuminance`/`contrastRatio` и разбор цвета из `ui/scripts/check-contrast.mjs` (zero-dep, пороги 4.5 и 3.0, композит альфы source-over по каналам sRGB, запас 4.6 для композита — строки 17-60 шапки описывают договорённости). Токены читать из `<style>`-блока прототипа (`.lk-root[data-dir=..][data-theme=..]`), а не из `_tokens.scss`.

**Выход:** `process.exit(1)` при нарушениях, иначе `console.log(`${TAG} PASS — ...`)`; режим `--selftest` — отдельная ветка в конце файла (строки 275-285). Достижимость экранов (V-03): сравнить множество `data-screen` с S-01…S-23 из UI-SPEC §2.2.

### `.github/workflows/ci-fast.yml`

Аналог — строки 36-42 (шаг «Root gate selftests»): добавить одну строку по образцу
```yaml
node scripts/check-link-no-channel-words.mjs --selftest && node scripts/check-link-no-channel-words.mjs
```
то есть `node scripts/check-prototype.mjs --selftest && node scripts/check-prototype.mjs --all` (и поправить название шага). Важно: `ui/scripts/check-lint-selftest-wiring.mjs` проверяет подключение только `ui/scripts/check-*.mjs` к `pnpm lint`; корневые гейты держит этот шаг CI, поэтому в `ui/package.json` гейт НЕ добавлять (иначе нарушится разделение «корень vs ui»). Если `--all` ссылается на каталог фазы, который позже заархивируют, гейт должен молча проходить при отсутствии каталога или явно падать — решить при планировании (аналог пропускает отсутствующие каталоги: `walk` возвращает `acc` при `!fs.existsSync`).

### `prototype/index.html` и `prototype/rubezh-1.html` (прототип, event-driven)

**Прямого аналога нет**: в репо нет самодостаточного интерактивного HTML. Ближайшее — `.planning/reference/design-system-v2/*.dc.html` (эскизы ДС Trackly). Брать из них только приёмы оформления, а не носитель: они грузят `./support.js` и обёрнуты в `<x-dc>` (нарушило бы D-01/V-01).

**Токены оболочки Trackly (S-22/S-23)** — копировать значения (не импорт) из `packages/design/src/styles/_tokens.scss`:
- светлая тема, блок `:root, [data-theme='light']` (строки 13-36): `--tr-accent:#2b5fd9`, `--tr-bg:#eef1f6`, `--tr-surface:#ffffff`, `--tr-text-primary:#1b2230`, `--tr-text-secondary:#586074`, `--tr-border:#e1e6ef` …
- тёмная тема, блок `[data-theme='dark']` (с строки ~98): `--tr-accent:#5b8bff`, `--tr-bg:#0e1218`, `--tr-surface:#161b23` …
В комментарии файла зафиксировать хэш коммита, с которого значения скопированы. Компактная форма записи переменных одной строкой — как в `.planning/reference/design-system-v2/Modal.dc.html` (строки 11-23: `:root{...}` и `[data-theme="dark"]{...}` рядом).

**Токены Link:** собственные `--lk-*` на `.lk-root[data-dir][data-theme]` (RESEARCH, Pattern 1), не на `:root`, чтобы остров не протёк в оболочку Trackly. Имена ролей брать по аналогии с `--tr-*` (`bg`, `surface`, `text-primary/secondary/tertiary`, `border`, `accent`, `accent-soft`, `on-accent`, `focus-ring`, 4 статусных пары `*-text`/`*-soft`) — тогда `46-LINK-DESIGN-SYSTEM.md` и перенос в Phase 48 дают 1:1 карту имён.

**Тексты и поведение служебных экранов (S-20)** — дословно из `link-ui/src/components/` (облик новый, строки прежние):
- `PinMismatchScreen.svelte`: заголовок «Сертификат сервера изменился» (стр. 73), кнопки «Скопировать сведения»-подобная secondary, «Проверить снова» (primary, стр. 85), «Подключиться заново» (ghost, стр. 91), «Закрыть Link» (link, стр. 98), строка «Сервер: …» (стр. 87); примечание «Подключение задано администратором. Сменить сервер можно только у него.» (стр. 93).
- `ConnectingScreen.svelte`: «Сервер не отвечает. Link продолжает попытки.» (стр. 31), «Сервер: …», «Закрыть Link».
- `OfflineBanner.svelte`: «Нет связи с сервером · переподключение…» + «Повторить сейчас» (secondary, sm), `role="status" aria-live="polite"`; иконка — inline SVG 16×16, `stroke="currentColor"`, `stroke-width="1.5"`, скруглённые концы (стр. 21-33).
- `StatusLine.svelte`: кнопка «Скопировать диагностику» (secondary, sm) — переезжает в «О программе» (D-32). Паттерн копирования: `navigator.clipboard.writeText` в `try/catch`, при отказе молча (текст остаётся выделяемым); подтверждение «Скопировано» на ~2 с через `setTimeout` (`PinMismatchScreen.svelte`, стр. 24-37).
- Остальное (`LoginScreen`, `SetupScreen`, `AccountMenu`, `ResetEnrollmentModal`) — тексты брать из `44-UI-SPEC.md` §6, сверять с компонентами перед сборкой S-20.

**Иконки:** inline SVG `viewBox`, `fill="none"`, `stroke="currentColor"` — конвенция проекта (см. выше `OfflineBanner`). В прототипе — через `<symbol>/<use>`; одно определение, много использований.

**Старый логотип** (`link-ui/src/components/LinkLogo.svelte`, 22×22, два скруглённых квадрата + точка, `currentColor`, слово «Link»): оформление «знак + слово» и работа на `currentColor` сохранить как структуру варианта логотипа; сами формы заменяются (D-10).

**Безопасная вставка:** пользовательский ввод в моках — только `textContent`, не `innerHTML` (RESEARCH, Security).

### `prototype/README.md`

Содержание: как открыть (`file://`), карта экранов S-01…S-23 и R1-1…R1-4, атрибуция Twemoji (CC-BY 4.0, источник и версия) и Fluent (MIT, текст лицензии), выводы `guide` по артефакту (лимит 16 MiB, `#s-01`-хэши, запрет `#settings`), строка «Пульт прототипа — не часть интерфейса». Никаких реальных данных (грепнуть до коммита).

### `46-LINK-DESIGN-SYSTEM.md`

**Структура аналога:** `_tokens.scss` группирует токены комментариями-заголовками «Brand / Accent», «Surfaces», «Text (5 levels)», «Border», далее тени, spacing, radius, типографика. Повторить порядок разделов; значения давать таблицей «имя | светлая | тёмная». Таблица контраста: пары «foreground / background / порог / результат» в формате `check-contrast.mjs` (пороги 4.5 / 3.0, строка про `--tr-text-tertiary` как документированное исключение — образец оформления исключения). Обязательные разделы — по UI-SPEC §17.3.

### `46-APPROVAL.md`

Аналога нет. Формат берётся из RESEARCH (Pitfalls 1, 2, 5; V-14): дата, раздел «Рубеж 1» (строка «Направление / Логотип / Эмодзи» буквальными словами пользователя), раздел «Рубеж 2» (цитата «утверждаю»), учтённые замечания, ссылка на артефакт, `shasum -a 256` обоих файлов прототипа, коммит прототипа. Коммит прототипа и APPROVAL — разные коммиты. В `<action>` плана: «если в диалоге нет явного «утверждаю» — остановиться».

## Общие паттерны (для нескольких файлов)

### Приватность
**Источник:** `scripts/check-privacy.mjs`, `.githooks/pre-commit` (строка 31: `node "${REPO_ROOT}/scripts/check-privacy.mjs" --staged --hashes "${REPO_ROOT}/scripts/privacy-tokens.sha256"`), CI: `ci-fast.yml` строка 31.
**Применять к:** всем файлам фазы. Команда перед каждым коммитом по явным файлам (читает рабочее дерево):
```
node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256 <файлы>
```
Гейт сканирует `.html` и `.planning/`, блокирует `.png/.jpg/.gif/.webp` вне allowlist (скриншоты PNG коммитить нельзя), но не знает новых ФИО — дополняет его белый список V-07 в `check-prototype.mjs`.

### Селфтест-гейт с мутантами
**Источник:** `scripts/check-link-no-channel-words.mjs` (стр. 196-273), `ui/scripts/check-link-frame.mjs` (стр. 49-90: список мутантов `[метка, было, стало]`, проверка единственности якоря, «краснеет (OK)»).
**Применять к:** `check-prototype.mjs`.

### Запрещённые слова UPD-05
**Источник:** `scripts/check-link-no-channel-words.mjs` (стр. 42-49: `канал`, `стабильн`, `тестов`, `beta`, `-test`).
**Применять к:** секциям «О программе» и диагностики в прототипе (не к секции эмодзи: имена символов дают ложные срабатывания).

### Русские тексты и дословность
**Источник:** `46-UI-SPEC.md` §15 (контракт строк) и `44-UI-SPEC.md` §11.
**Применять к:** всем экранам прототипа; проверка присутствия ключевых строк — V-05.

## Аналога нет

| Файл | Роль | Поток данных | Причина |
|---|---|---|---|
| `prototype/index.html` / `rubezh-1.html` как носитель | самодостаточный интерактивный прототип | event-driven | В репо нет ни одного no-build HTML со своим состоянием; брать паттерны из RESEARCH (Pattern 1-5, примеры звука, правого клика, `plural`) |
| `46-APPROVAL.md`, `46-ROUNDS.md` | запись утверждения | — | Ранее фазы не вели файла утверждения; формат из RESEARCH V-14 |
| Спрайт эмодзи (Twemoji/Fluent) | ассеты | — | Эмодзи в репо нет; Pattern 2 в RESEARCH (уникальные `id`, префикс набора) |

## Метаданные

**Область поиска аналогов:** `scripts/`, `ui/scripts/`, `ui/package.json` (строка `lint`), `.github/workflows/ci-fast.yml`, `.githooks/`, `link-ui/src/components/`, `packages/design/src/styles/`, `.planning/reference/design-system-v2/`, `.planning/phases/{23,44,45.1}`
**Просмотрено файлов:** ~15
**Дата:** 2026-12-05
