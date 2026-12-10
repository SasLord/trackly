# Phase 49: Редактор, эмодзи и вложения - Research

**Researched:** 2026-12-10
**Domain:** rich-text редактор (ProseMirror/TipTap 3) в Svelte 5 SPA, Twemoji, вложения im-сообщений, безопасность документа сообщения
**Confidence:** MEDIUM-HIGH (стек и серверные стыки проверены по коду и пакетам; поведение IME, раскладок и буфера в WKWebView/WebView2 проверяется только вживую — см. «Что проверяет только человек»)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

**Вложения (RTE-08, RTE-04)**
- **D-01:** Лимит размера — на каждый файл, число из общих настроек вложений Trackly (`SETTING_MAX_BYTES`, как в Заявках). Ошибка — в чипе файла по UI-SPEC §9.7 («Больше N МБ — такой файл не отправить»). Суммарного лимита на сообщение нет.
- **D-02:** Не больше 10 файлов в одном сообщении; 11-й отклоняется понятным текстом («Не больше 10 файлов в сообщении»), остальные остаются.
- **D-03:** Файлы, загруженные в черновик, едут вместе с черновиком: хранятся на сервере по паре (пользователь, беседа), видны в браузере, Link и на другом ПК (продолжение D-01 Фазы 48).
- **D-04:** Неотправленный файл черновика живёт, пока жив черновик: удаляется крестиком в чипе, при очистке черновика или вместе с ним (отправка переносит файлы в сообщение). Срока автоочистки нет.
- **D-05:** Картинка, приложенная скрепкой, перетаскиванием или вставкой из буфера, по умолчанию идёт превью под текстом (сетка, файлы — плитками §7.7); в чипе картинки есть действие «Вставить в текст» — тогда она становится узлом image в позиции курсора (RTE-04). Внешний адрес картинки не принимается (UI-SPEC §9.7).
- **D-06:** Превью сообщения без текста (сайдбар, цитата ответа): одна картинка — «Изображение», один файл — «Файл: имя», несколько — «N файлов» (склонение по-русски).

**Вставка и автоформат (RTE-01…03)**
- **D-07:** Вставка из Word/Outlook/сайта сохраняет разрешённое форматирование (заголовки, жирный/курсив/…, списки, цитата, ссылки безопасных схем); всё вне схемы (шрифты, цвета, таблицы, внешние картинки, стили) отбрасывается, таблица превращается в текст строками. Ctrl+Shift+V — вставка без форматирования. Результат вставки всегда проходит ту же валидацию, что и сервер (документ, отклоняемый сервером, редактор не производит).
- **D-08:** Markdown-сокращения включены: `**жирный**`, `*курсив*`, `` `код` ``, `~~зачёркнутый~~`, «- »/«* » → маркированный список, «1. » → нумерованный, «# »…«###### » → заголовок, «> » → цитата, ``` → блок кода. Ctrl+Z сразу после превращения отменяет его.
- **D-09:** Автоссылки: набранный или вставленный адрес http/https/mailto и сетевые папки UNC/file://сервер становятся ссылкой (по пробелу/Enter и при вставке). Локальные пути и запрещённые схемы остаются текстом.
- **D-10:** Блок кода — без подсветки синтаксиса: моноширинный, кнопка «Скопировать код» (§7.7). Атрибут языка в схеме остаётся на будущее, в UI его не выбирают.
- **D-11:** Сочетания (Ctrl+B/I/U/K, Ctrl+Enter, Ctrl+Shift+V) работают на любой раскладке по физической клавише — на русской раскладке так же, как на латинице; проверяется в WebView2 и WKWebView.
- **D-12:** Щелчок по ссылке http/https открывается сразу (браузер — новая вкладка с `noopener`; Link — внешний браузер через Rust, Фаза 51), полный адрес — в `title`. Подтверждение с полным адресом показывается, если видимый текст ссылки не совпадает с адресом, и всегда для UNC/file:// (IN-01).
- **D-13:** Лимит длины (~20 000 знаков, D-21 Фазы 47): счётчик только у предела — после ~90 % в подсказке под полем «18 400 / 20 000»; сверх лимита самолётик неактивен и текст ошибки.

**Эмодзи (RTE-07)**
- **D-14:** Встраивается отобранный набор Twemoji ~400–600 (без флагов и редких символов) — «встроенный лёгкий набор» RTE-07; русские названия и ключевые слова для поиска — под контролем проекта (файл данных в репозитории). Лицензии Twemoji (графика CC-BY 4.0, код MIT) проверяет исследователь; атрибуция — в «О программе»/лицензиях.
- **D-15:** Оттенков кожи нет — только базовые жёлтые; в окне переключателя нет.
- **D-16:** Быстрый ввод без окна, все три способа: (а) «:» + 2 буквы открывает список вариантов как у @ (поиск по-русски и по-английски); (б) автозамена текстовых смайликов `:)` `:(` `:D` `;)` и т.п. → эмодзи, Ctrl+Z отменяет; (в) эмодзи, введённые системно (клавиатура, Win+., вставка), сами становятся узлами Twemoji, если есть в наборе — иначе «одинаково на всех ОС» не выполнится.
- **D-17:** Эмодзи вне набора (флаг, редкий символ, с оттенком кожи) остаётся символом текста и рисуется системным шрифтом — ничего не теряется и не подменяется.
- **D-18:** «Часто используемые» хранятся на сервере по пользователю (как черновики и оформление): одинаково в браузере и Link, на общем ПК не остаются. Этот же список Фаза 50 использует для облачка реакций.

**@упоминания и ответы (RTE-05, RTE-06)**
- **D-19:** «Ответить» вызывается кнопкой при наведении на сообщение и пунктом контекстного меню (правый клик). В Фазе 49 появляется каркас контекстного меню с одним пунктом «Ответить», Фаза 50 наполняет его остальными (MOP-04). Кнопка при наведении — новый элемент относительно прототипа: облик согласовать с UI-SPEC §7.9 (иконка 32×32 в токенах ДС Link) и показать пользователю на живой проверке.
- **D-20:** @упоминание — только в комнатах; в диалоге 1:1 кнопки «@» нет, «@» печатается как обычный символ. Кнопка «@» в компактном виде (§9.1) в диалоге скрыта.
- **D-21:** «@все» отправляется без подтверждения (право и так только у Автора и администратора, пункт подписан «уведомить всех участников»).
- **D-22:** Упоминание человека, который потом вышел, исключён или отключён, — тот же чип с актуальным ФИО (сервер уже переподписывает упоминания — `relabel_mentions`). Новых состояний чипа нет. В списке выбора @ — только текущие участники комнаты.

**Перенесено из прежних фаз (не переспрашивалось)**
- Облик всего редактора, панели, меню, окна эмодзи, чипов вложений, ответа, просмотра — UI-SPEC Фазы 46 §7.7, §9 (заморожен). Набор — только Twemoji (46-APPROVAL, Рубеж 1).
- Enter — отправить, Shift+Enter — новая строка; в списке и блоке кода Enter продолжает блок, отправка — Ctrl+Enter (D-19 Фазы 46). Компактное поле + «Aa» с запоминанием, плавающее меню по выделению (D-18 Фазы 46).
- Схема документа, отклонение целиком, разрешённые ссылки (http, https, mailto, UNC, file://хост), картинка только из вложения, лимиты JSON/глубины (D-17…D-21 Фазы 47).
- @все — только Автор и администратор (решение вехи v1.5); ответ хранится полем `reply_to_id` сообщения (Фаза 47), не узлом документа.
- В браузере щелчок по UNC/file:// — «Скопировать путь»; Link открывает Проводник, ничего не запуская (D-19 Фазы 47).
- Черновик — на сервере, «последний писавший», сохранение ~500 мс (D-01…D-04 Фазы 48); неотправленные после перезагрузки возвращаются в черновик (D-12 Фазы 48).
- Просмотр вложения — поведение `@trackly/attachments`, облик — ДС Link (§7.7 «Просмотр»).

### Claude's Discretion
- Движок редактора (TipTap 3 / ProseMirror) и способ встраивания в Svelte 5 — по исследованию (ROADMAP: spike TipTap 3 + Svelte 5, IME и русская раскладка в WKWebView/WebView2, `dragDropEnabled` в Link).
- Хранение файлов черновика (новый `ParentKind` для im-черновика или иное) и перенос файлов в сообщение при отправке; формат черновика как документа вместо текста Фазы 48.
- Точный состав ~400–600 эмодзи, ключевые слова, порог «:» (2 символа), список автозамен смайликов.
- Схема хранения «Часто используемых» (счётчики, сколько хранить) и маршрут.
- Точный порог счётчика длины (≈90 %).

### Deferred Ideas (OUT OF SCOPE)
- Подсветка синтаксиса в блоке кода — не берём сейчас (схема держит атрибут языка).
- Оттенки кожи эмодзи и полный набор Unicode (флаги) — не берём.
- Подтверждение «@все» с числом получателей — не берём.
- Приглушённый чип упоминания ушедшего участника — не берём.

Вне фазы (из CONTEXT «Не входит»): правка, удаление, реакции, полное контекстное меню, информация, пересылка, закрепление, поиск по сообщениям (Фаза 50); чат в окне Link и уведомления о @ (Фаза 51); таблицы.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| RTE-01 | Заголовки 1–6, жирный, курсив, подчёркнутый, зачёркнутый, sup/sub | StarterKit 3 (heading, bold, italic, underline, strike) + `extension-subscript`/`-superscript`; таблица соответствия схеме ниже |
| RTE-02 | Списки, цитата, отступы, выравнивание | StarterKit (bulletList/orderedList/blockquote) + `extension-text-align` (только left/center/right) + собственный глобальный атрибут `indent` 0..4 |
| RTE-03 | Ссылки безопасных схем, код строкой и блоком | `Link` с подменой `isAllowedUri` на зеркало `isAllowedHref`, урезанные attrs; `code` mark, `codeBlock` без языка в UI |
| RTE-04 | Картинка в тексте только из вложения | собственный inline-узел `image{attachmentId}` без `parseHTML`; серверная привязка WR-03 |
| RTE-05 | @упоминание, @все (Автор/админ) | собственный узел `mention{kind,userId,label}` + `@tiptap/suggestion`; права уже проверяет `im_service` |
| RTE-06 | Ответ с цитатой и переходом | `reply_to_id` уже есть; нужен серверный `replyTo`-снимок (автор, превью, удалён, seq) и догрузка вокруг seq |
| RTE-07 | Эмодзи одинаковы на всех ОС; поиск по-русски | узел `emoji{char}` + ~500 SVG Twemoji в репозитории + файл данных ru (генерируется из emojibase-data/CLDR, правится вручную) |
| RTE-08 | Файлы скрепкой/drag&drop/буфером, просмотр как в Заявках, лимит | новые `ParentKind` для im-черновика и im-сообщения, `attachments_upload`, `@trackly/attachments` |
</phase_requirements>

## Summary

Редактор строится на **TipTap 3 (ядро ProseMirror), создаваемом напрямую через `new Editor()`** внутри Svelte 5 компонента (официальной обёртки под Svelte 5 нет, и она не нужна). Ключевой факт, проверенный запуском `getSchema()` на реальной сборке: «из коробки» StarterKit 3 производит документы, которые серверный `validate_doc` **отклонит целиком**. Причины: узел `horizontalRule` (нет в серверной схеме), у `orderedList` атрибут `type`, у `link` атрибуты `target`/`rel`/`class`/`title`, а сервер отвергает любой неизвестный ключ `attrs` даже со значением `null` (`attrs_of` проверяет ключ раньше null), и `link` обязан иметь ровно один ключ `href`. Кроме того, штатный `isAllowedUri` TipTap Link пропускает `ftp`, `tel`, `sms` и любые относительные адреса. Поэтому нужны три слоя защиты: (1) урезанная схема расширений, (2) сериализатор `toWireDoc()` (отбрасывает неизвестные attrs, чистит невидимые символы, нормализует), (3) JS-зеркало `validateDoc` как последний рубеж перед отправкой (и в `filterTransaction` для дешёвых лимитов глубины/узлов).

Серверная часть: вложения привязаны к таблице `attachments` (`parent_kind` + `parent_id`, без FK). Для чата нужны два новых значения `ParentKind`: `ImDraft` (файл в черновике: `parent_id = conversation_id`, `uploaded_by_user_id = автор`) и `ImMessage` (после отправки; `message_id` проставляется). Привязка WR-03 делается в писателе `send_request`: каждый `attachmentId` из документа обязан быть живым вложением `im_draft` этой беседы и этого автора (или уже принадлежать этому сообщению при повторе `clientMsgId`); иначе отказ, а не молчаливый пропуск. Серверное ограничение «не больше 10 медиа в сообщении» тоже нужно (D-02): клиентскому лимиту доверять нельзя, значит новый предел входит в Rust, JS-зеркало и golden-фикстуру. Новая миграция нужна только для «Часто используемых» эмодзи (V066, с `PRAGMA user_version = 66`); черновик-документ в `im_drafts` уже предусмотрен (`format IN ('text','doc')` в V065), нужно лишь разрешить `doc` в `draft_put`.

Twemoji: графика CC-BY 4.0 (обязательна атрибуция), код MIT. Живой форк — `jdecked/twemoji` (v17.0.3, 2026-06-01); npm-репак `@twemoji/svg@15.0.0` содержит SVG. Рекомендация: одноразово сгенерировать в репозиторий ~500 SVG (~1 МБ сырых, средний файл ~2 КБ) и JSON данных; сами пакеты в рантайм-зависимости не входят. Русские названия и теги — из `emojibase-data` (CLDR, ru): базовый набор есть, но поиск по голым подстрокам даёт ложные совпадения («ок» находит «широко»), поэтому поиск — по префиксам слов плюс ручной файл синонимов.

**Primary recommendation:** TipTap 3.35.0 (точная фиксация, опубликован 2026-11-20 — старше двух недель) в `packages/chat`; зеркало схемы (`docSchema.ts`) перенести из `ui/src/lib/chat` в `packages/chat/src/doc/` кодемодом; серверный контур (ParentKind ImDraft/ImMessage, WR-03, лимит 10 медиа, GWR-03/04, doc-черновик, replyTo, attachments в DTO, частые эмодзи) делать ДО UI, чтобы редактор строился на проверенных границах.

## Project Constraints (from CLAUDE.md)

- **Приватность (жёсткое, репозиторий публичный):** в фикстурах, тестах, данных эмодзи, скриншотах и этом артефакте — только вымышленные имена («Иванов И.И.», «Петров П.П.»), хосты вымышленные (`\\server01\share` вида example). Никаких реальных реквизитов, ФИО, адресов. Грепать ДО коммита.
- **Стек фиксирован:** Rust, Tauri 2, Svelte 5 (vanilla SPA, без SvelteKit), SCSS, SQLite. Версии брать из `Cargo.toml`/`package.json`, а не из CLAUDE.md (rusqlite 0.38, refinery 0.9 фактически).
- **Portable:** файлы вложений и данные — рядом с БД; никакого `%APPDATA%`.
- **Один писатель SQLite:** все записи (черновик, перенос вложений при отправке, частые эмодзи) через `writer.execute`.
- **Миграция обязана ставить `PRAGMA user_version`** (последняя строка SQL); только аддитивные изменения, без перестроек таблиц.
- **Русский UI**; выпадающие списки — свой `Dropdown`, не нативный `<select>` (панель «Aa»: «Обычный текст ▾», «Выравнивание ▾»).
- **GSD-workflow:** правки через GSD-команды; JS-зеркало Rust-логики — только с общей golden-фикстурой и `check-*.mjs` в `pnpm lint`; UI-гейты (`pnpm lint`, `svelte-check`, clippy, fmt) — отдельные команды.
- **Runes:** `.svelte.ts` для стора с рунами; `registerUserScopedReset` для сброса при смене пользователя.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Редактирование документа, markdown-правила, автоссылки, вставка | Browser / Client (`@trackly/chat`) | — | ProseMirror живёт в webview/браузере; Link (Фаза 51) монтирует тот же пакет |
| Окончательная валидация документа | API / Backend (`im_doc.rs`) | Client (зеркало) | Граница доверия — сервер; зеркало лишь не даёт отправить заведомо отклоняемое |
| Привязка `attachmentId` к вложению беседы и автору (WR-03) | API / Backend (писатель) | — | Клиент недоверен; проверка внутри транзакции отправки |
| Хранение файлов черновика и перенос в сообщение | Database / Storage + API | Client (чипы) | `attachments` + `AttachmentStore`; перенос атомарно с вставкой сообщения |
| Лимит размера файла, лимит 10 файлов | API / Backend | Client (подсказка до загрузки) | Лимит из `app_settings`; клиент показывает текст, но не решает |
| Отрисовка сообщения без innerHTML, ссылки | Browser / Client | — | Svelte-компоненты; ссылки file/UNC без `href` |
| Открытие http(s)/mailto, подтверждение UNC/file | Browser / Client | Rust (Link, Фаза 51) | Браузер: `window.open(..., 'noopener')`; Link: команда Rust |
| Права @все и участники упоминаний | API / Backend | Client (скрыть пункт) | Уже в `im_service`; UI только отражает |
| Набор эмодзи, поиск по-русски | Browser / Client (данные в репозитории) | — | Статические SVG и JSON в бандле |
| «Часто используемые» эмодзи | API / Backend (таблица) | Client (кеш) | Серверное хранение по пользователю (D-18) |
| Цитата ответа (автор, превью, удалён) | API / Backend | Client | Только сервер знает `visible_from_seq` читателя — иначе утечка текста до вступления |
| Превью последнего сообщения без текста | API / Backend (сайдбар) | Client (цитата) | `preview_last_on` на сервере; склонение «N файлов» общее |

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `@tiptap/core` | 3.35.0 | Движок расширений поверх ProseMirror | `[VERIFIED: npm registry]` latest 3.35.2; 3.35.0 опубликован 2026-11-20 (≥2 недель); MIT |
| `@tiptap/pm` | 3.35.0 | Единая сборка ProseMirror (state/view/model/keymap/history…) | `[VERIFIED: npm registry]`; не ставить `prosemirror-*` отдельно (дубли версий) |
| `@tiptap/starter-kit` | 3.35.0 | document, paragraph, text, heading, blockquote, lists, codeBlock, code, bold, italic, strike, underline, link, hardBreak, undo/redo, dropcursor, gapcursor, listKeymap | `[VERIFIED: npm registry]`; в v3 уже включает Link и Underline `[VERIFIED: запуск getSchema]` |
| `@tiptap/extension-subscript`, `@tiptap/extension-superscript` | 3.35.0 | marks sub/sup | `[VERIFIED: npm registry]` |
| `@tiptap/extension-text-align` | 3.35.0 | атрибут `textAlign` для paragraph/heading | `[VERIFIED: npm registry]`; настроить `alignments: ['left','center','right']` |
| `@tiptap/suggestion` | 3.35.0 | Всплывающий список по триггеру (`@`, `:`) | `[VERIFIED: npm registry]`; учитывает `view.composing` (IME) `[VERIFIED: код dist]` |

Placeholder берётся из `@tiptap/extensions` (транзитивная зависимость StarterKit), отдельный пакет не нужен; допустима и чистая CSS-реализация плейсхолдера.

### Supporting (dev-time, в рантайм и бандл не входят)
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| `emojibase-data` | 18.0.0 | Источник русских названий/тегов CLDR (`ru/data.json`), поле `emoticon` для автозамены | Одноразовый скрипт генерации `emoji-ru.json`; результат вручную правится и коммитится `[VERIFIED: npm registry]` MIT |
| Twemoji SVG | jdecked/twemoji v17.0.3 (тег) либо `@twemoji/svg` 15.0.0 | Источник графики | Одноразовый скрипт копирования отобранных SVG; `[ASSUMED]` провенанс npm-репака (см. аудит) |
| `jsdom` | 31.0.1 | DOM для гейта вставки/сериализации в Node | Только если планировщик берёт гейт вставки на Node (см. Validation); MIT `[VERIFIED: npm registry]` |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| TipTap 3 | чистый ProseMirror | Меньше слоёв, но input rules, link, list-keymap, suggestion пришлось бы писать самим; TipTap 3 — тонкий слой над теми же `prosemirror-*`, схему всё равно задаём вручную |
| Мой `emoji`-узел с `<img>` | рисовать системный эмодзи шрифтом | Нарушает «одинаково на всех ОС» (RTE-07) |
| `@tiptap/extension-mention` | собственный узел на `@tiptap/suggestion` | Штатный Mention хранит `id/label/mentionSuggestionChar`, схеме нужны `kind/userId/label`; проще собственный узел (подтверждено: схема сервера принимает только эти 3 ключа) |
| `svelte-tiptap` (community) | прямой `new Editor` | `svelte-tiptap` — для v2 и Svelte 4 `[CITED: npmjs.com/package/svelte-tiptap]`; не брать |

**Installation:**
```bash
pnpm --dir packages/chat add -E @tiptap/core@3.35.0 @tiptap/pm@3.35.0 @tiptap/starter-kit@3.35.0 \
  @tiptap/extension-subscript@3.35.0 @tiptap/extension-superscript@3.35.0 \
  @tiptap/extension-text-align@3.35.0 @tiptap/suggestion@3.35.0
# dev-time генерация (по необходимости, не в зависимости пакета):
pnpm --dir ui add -D -E emojibase-data@18.0.0
```
`-E` обязателен: точная фиксация (свежие патчи TipTap выходят каждую неделю, 3.35.2 опубликован 3 дня назад).

**Version verification:** `npm view @tiptap/core time` — 3.35.0 (2026-11-20), 3.35.1 (2026-11-27), 3.35.2 (2026-12-07) `[VERIFIED: npm registry]`. `postinstall`-скриптов у `@tiptap/starter-kit` нет `[VERIFIED: npm view scripts.postinstall пусто]`.

## Package Legitimacy Audit

| Package | Registry | Age | Downloads | Source Repo | slopcheck | Disposition |
|---------|----------|-----|-----------|-------------|-----------|-------------|
| @tiptap/core | npm | годы (3.x с 2025) | высокие | github.com/ueberdosis/tiptap | [OK] | Approved |
| @tiptap/pm | npm | годы | высокие | ueberdosis/tiptap | [OK] | Approved |
| @tiptap/starter-kit | npm | годы | высокие | ueberdosis/tiptap | [OK] | Approved |
| @tiptap/extension-subscript / -superscript / -text-align / @tiptap/suggestion | npm | годы | средние/высокие | ueberdosis/tiptap | [OK] | Approved |
| @twemoji/svg | npm | 2023-12 (15.0.0) | n/a | github.com/boywithkeyboard/twemoji_svg (репак; мейнтейнер jdecked в списке) | [OK] | Approved только как dev-источник, `[ASSUMED]` провенанс: найден по знанию, не по официальной документации; первичный источник — `jdecked/twemoji` |
| emojibase-data | npm | годы | высокие | github.com/milesj/emojibase | [OK] (`slopcheck scan`) | Approved как dev-источник данных |
| jsdom | npm | годы | очень высокие | github.com/jsdom/jsdom | не прогонялся отдельно | Опционально (dev) |

**Packages removed due to slopcheck [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none (slopcheck 0.6.1: 9 OK на устанавливаемом наборе; `jsdom`/`emojibase-data`/`linkifyjs` проверены `npm view`, не slopcheck-ом — для `jsdom` планировщик может поставить `checkpoint:human-verify`).

## Architecture Patterns

### System Architecture Diagram

```
 набор текста / вставка / drop / скрепка / Ctrl+V картинки
        │
        ▼
 ┌──────────────── @trackly/chat · Editor.svelte ─────────────────┐
 │ TipTap Editor (урезанная схема)                                 │
 │  ├ input rules (D-08) ─ autolink (D-09, isAllowedHref)          │
 │  ├ suggestion «@» (только комната) / «:»+2 буквы                │
 │  ├ paste pipeline: transformPastedHTML → PM parse → cleanText   │
 │  │      (Ctrl+Shift+V = text/plain)                             │
 │  ├ emoji: системный эмодзи → узел emoji (если в наборе)         │
 │  └ filterTransaction: глубина/узлы/длина                        │
 │        │ debounce 500 мс            │ send                      │
 │        ▼                            ▼                           │
 │  doc-черновик ─────►  toWireDoc() → validateDoc(зеркало) ──┐    │
 └────────┬───────────────────────────┬───────────────────────┼────┘
          │ im_draft_put(format=doc)  │ upload                 │ im_send{doc, replyToId}
          ▼                           ▼                        ▼
   ┌─ Transport (Tauri invoke │ /api/v1) ──────────────────────────┐
   │ im_service.draft_put   attachment_service.ingest   im_service.send_request
   │  (валидация doc)        ParentKind::ImDraft         validate_doc (Rust)
   │                         (conv_id, user)             + WR-03 привязка id в писателе
   │                         лимит из app_settings       + ≤10 медиа, relabel_mentions
   │                         ≤10 файлов                  + UPDATE attachments → ImMessage
   └──────────────────────────────┬──────────────────────────────┘
                                  ▼
            im_messages.body_json  ──► история / WS ──► Renderer
                                                         (Svelte-компоненты, без {@html},
                                                          http(s)/mailto href, UNC/file — span+confirm,
                                                          emoji → <img> локальный SVG,
                                                          image/attachment → meta из DTO → AttachmentViewer)
```

### Recommended Project Structure
```
packages/chat/src/
├── doc/
│   ├── docSchema.ts        # ПЕРЕНОС из ui/src/lib/chat (зеркало validateDoc/isAllowedHref)
│   ├── wireDoc.ts          # toWireDoc(): чистая функция (attrs-whitelist, чистка невидимых, нормализация)
│   ├── textToDoc.ts        # черновик Фазы 48 (text) → документ
│   └── plainProjection.ts  # те же правила, что plain_text на сервере (счётчик, превью)
├── editor/
│   ├── Editor.svelte       # new Editor + onMount/destroy, $state.raw
│   ├── extensions/         # schema.ts, indent.ts, mention.ts, emoji.ts, image.ts, attachment.ts,
│   │                       # linkify.ts (UNC/file), physicalKeys.ts, emojiPaste.ts, paste.ts
│   ├── Toolbar*.svelte, FloatingMenu.svelte, LinkPopover.svelte, MentionList.svelte
│   └── EmojiPicker.svelte, EmojiSuggest.svelte, AttachmentChips.svelte, ReplyBar.svelte
├── render/
│   ├── DocView.svelte      # рекурсивный рендер (<svelte:self>/snippet), без {@html}
│   ├── LinkMark.svelte, CodeBlockView.svelte, MentionChip.svelte, EmojiImg.svelte, MessageMedia.svelte
│   └── reply.ts / jump.ts
├── emoji/
│   ├── data/emoji-ru.json  # char, hex, nameRu, tagsRu[], category, emoticons[]
│   ├── svg/*.svg           # ~500 файлов Twemoji (+ LICENSE-GRAPHICS рядом)
│   └── search.ts           # префиксный поиск по словам ru/en + синонимы
└── policies/               # чистая логика под гейты (без tiptap): composerKeys (расширить), linkPolicy,
                            # attachmentLimits, plural.ts («N файлов»), emojiConvert.ts
```
`exports` в `packages/chat/package.json` потребуют новых записей (`./doc/*`, `./editor/*`, `./render/*`, `./emoji/*`) — правило «новый подкаталог = запись в exports» из `packages/README.md`.

### Pattern 1: Урезанная схема и соответствие серверной (карта узлов/меток)

Проверено запуском `getSchema` на 3.35.0 (атрибуты по умолчанию):

| Серверный элемент | Расширение | Что обязательно сделать |
|---|---|---|
| `doc`, `paragraph`, `text` | StarterKit | attrs paragraph: `textAlign` (из TextAlign), `indent` (свой глобальный атрибут) |
| `heading` level 1..6 | StarterKit `heading.levels=[1..6]` | attrs `level`, `textAlign`, `indent`; других нет |
| `blockquote` | StarterKit | — |
| `bulletList`, `listItem` | StarterKit | у listItem TipTap строже сервера (`paragraph block*`), это допустимо |
| `orderedList` `{start}` | StarterKit | **убрать атрибут `type`** (по умолчанию `null`, но сервер отвергает неизвестный ключ даже `null`) — `OrderedList.extend({addAttributes(){return {start:{default:1}}}})` |
| `codeBlock` `{language}` | StarterKit | в UI язык не выбирать; `marks:''` уже запрещает метки внутри |
| `hardBreak` | StarterKit | — |
| **`horizontalRule`** | StarterKit | `horizontalRule: false` — в серверной схеме нет |
| `bold/italic/underline/strike/code` | StarterKit | `strike`, `underline` — в StarterKit v3 (не ставить отдельно) |
| `subscript/superscript` | отдельные расширения | взаимоисключающие (сервер: `mark_conflict`); добавить `excludes` или команду-переключатель, снимающую парный |
| `link` `{href}` | StarterKit `link` | **переопределить attrs до одного `href`** (по умолчанию `target:'_blank'`, `rel:'noopener noreferrer nofollow'`, `class`, `title` — сервер даст `link_attrs`); `openOnClick:false`; `isAllowedUri: (u)=>isAllowedHref(u)`; `protocols` не добавлять |
| `mention` `{kind,userId,label}` | свой inline atom | `kind:'user'|'all'`; у `all` нет `userId` |
| `emoji` `{char}` | свой inline atom | `char` ≤ 16 знаков, без `<>&"'`, без управляющих и spoofing; `renderText` → `char` |
| `image` `{attachmentId}` | свой inline atom | **без `parseHTML` для `<img>`** (внешний адрес не принимается; pre-pass превращает `<img src>` в текст-ссылку по §9.7); клиентский id — только из чипов черновика |
| `attachment` `{attachmentId}` | свой block (atom) | в UI не рисуется внутри поля; добавляется `toWireDoc` в конец документа для файлов-чипов (см. Pattern 3) |
| не должно быть | `dropcursor/gapcursor/undoRedo/listKeymap` | оставить; к документу отношения не имеют. `trailingNode` в v3 в StarterKit не входит `[ASSUMED]` — проверить `getSchema` не покажет лишних узлов (проверено: лишних нет) |

**TextAlign:** `defaultAlignment` по умолчанию `null`, сервер принимает `null`/отсутствие и `left|center|right`; `justify` исключён настройкой `alignments`. Горячая клавиша `Mod-Shift-j` в расширении остаётся, но `setTextAlign('justify')` при исключённом значении не срабатывает `[ASSUMED]` — проверить тестом.

**Indent:** официального расширения нет. Глобальный атрибут `indent` (число 0..4, по умолчанию `0`), команды `indent/outdent` (Tab/Shift+Tab вне списков, кнопки «Увеличить/Уменьшить отступ»). Для `0` не сериализовать (`toWireDoc` убирает дефолтное). В списках Tab/Shift+Tab — вложенность (ListKeymap), а не indent.

### Pattern 2: `toWireDoc()` — единственный путь из редактора на сервер

Чистая функция (без tiptap-импортов, тестируется в Node), вход — `editor.getJSON()`:
1. Рекурсивно оставить только разрешённые ключи узла и attrs по whitelist (то, что в таблице выше); `null`-атрибуты неизвестных ключей **удалять**, не оставлять.
2. Для `link`: `{type:'link',attrs:{href}}` — единственный ключ.
3. Текст: удалить символы `is_spoofing_char` и управляющие (кроме `\t`,`\n`) — это GWR-03 («чистить, а не отклонять»); `\r\n`/`\r` → `\n`; пустые text-узлы после чистки удалить; соседние text-узлы с равными метками слить.
4. `indent:0`, `textAlign:null|'left'` не писать.
5. Обернуть `{"v":1,"doc":…}`; прогнать `validateDoc` зеркала. Отказ зеркала = ошибка редактора (баг), пользователю показывается нейтральный текст, документ **не уходит**.
6. Файлы-чипы, не вставленные в текст, добавляются блоками `attachment` в конец (в порядке загрузки); вставленные картинки — inline `image` внутри абзаца.

Идемпотентность: тот же `clientMsgId` для повтора (Фаза 48) — состав медиа не меняется.

### Pattern 3: Вложения — модель данных

- `ParentKind::ImDraft` (`"im_draft"`, `parent_id = conversation_id`, `uploaded_by_user_id = user`): допускается только `Intent::Attach` (как `MessageDraft`) + чтение/удаление **своим автором**; видимость — только владельцу. Админ не читает чужие черновики.
- `ParentKind::ImMessage` (`"im_message"`, `parent_id = conversation_id`, `message_id = im_messages.id`): чтение — активный участник беседы с учётом `visible_from_seq` и вышедшие до `left_seq`; повторяет правила `im_history` `[ASSUMED]` — планировщик сверяет с `im_ops`.
- Добавление вариантов затрагивает все `match` по `ParentKind` (`as_str`, `parse`, `audit_entity`, `load_parent`, `decide`, `authorize`): компилятор укажет. Не пропускать `audit` — для im-вложений в историю заявки не пишем (как `is_draft`).
- Перенос при отправке — в той же транзакции писателя, что и вставка `im_messages` (после `validate_doc`, до `COMMIT`): для каждого `attachmentId`: `SELECT … WHERE id=? AND parent_kind='im_draft' AND parent_id=conv AND uploaded_by_user_id=user AND deleted_at_utc IS NULL`; если не найден — проверить повтор (`parent_kind='im_message' AND message_id=<существующее сообщение того же client_msg_id>`); иначе `AppError::Validation{field:"doc"}`. Затем `UPDATE attachments SET parent_kind='im_message', message_id=?`. Дубликат одного `attachmentId` в документе — отказ.
- Лимиты: размер файла — `effective_limit()` (уже есть); ≤10 файлов на черновик — проверка в `ingest`/`authorize` для `ImDraft` (новый `RejectCode::TooMany` + текст в `rejectText.ts`); ≤10 `image`+`attachment` в документе — константа `MAX_MEDIA` в `im_doc.rs`, JS-зеркале и фикстуре.
- Очистка черновика (D-04): `draft_put` с пустым документом без файлов удаляет строку; удаление файла крестиком — существующий путь удаления вложения для `ImDraft`; `im_draft_clear` (вместе с файлами) — отдельная операция. Осиротевшие файлы (черновик удалён, а запись вложения нет) — страховка: чистка при `draft_put` пустого и при выходе/исключении пользователя `[ASSUMED]`.
- Миниатюры: `ReadKind::Thumb` уже есть для фото — использовать для превью; MIME-ограничения и `INLINE_MIMES` те же.
- Загрузка: `uploadAttachment(parentKind, parentId, file)` из `@trackly/attachments` принимает произвольную строку вида — потребуется лишь разрешить `im_draft` на сервере.

### Pattern 4: Рендер документа (без innerHTML)

- Рекурсивный Svelte-компонент по `type`; `{@html}` и `innerHTML` запрещены гейтом (греп по `packages/chat/src`).
- Ссылка http/https/mailto: `<a>` с `href` (значение прошло `isAllowedHref`), `target="_blank" rel="noopener noreferrer"`, `title=` полный адрес; перехват клика для подтверждения при расхождении текста и адреса (D-12).
- **UNC и `file://`: `href` НЕ ставить вовсе** (`<span role="link" tabindex="0" data-href>`): тогда ни средний клик, ни «Открыть в новой вкладке», ни перетаскивание не отправят NTLM-хэш без нашего диалога (IN-01). Диалог показывает полный адрес; в браузере — «Скопировать путь», в Link (Фаза 51) — Проводник через Rust.
- Эмодзи: `<img src={url} alt={char} draggable="false">`; размер 20px или 32px при 1–3 эмодзи без текста (§7.7); копирование даёт `alt`.
- `image`: `<button>`-превью ≤360×240 → `AttachmentViewer`; `attachment`: плитка 280×56 (`AttachmentTile`); метаданные (имя, MIME, размер, id миниатюры) приходят в **DTO сообщения** (`attachments[]`), id из документа без записи в DTO — плейсхолдер «Файл недоступен», не запрос по id.
- Блок кода: `<pre><code>` + кнопка копирования (`navigator.clipboard.writeText`; в WebView2/WKWebView в секурном контексте работает; fallback — выделение и `execCommand` `[ASSUMED]`).

### Pattern 5: Интеграция в Svelte 5

```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import { Editor } from '@tiptap/core';
  // Source: tiptap.dev/docs/editor/getting-started/install/svelte (адаптировано; Svelte 5)
  let host: HTMLDivElement;
  let editor = $state.raw<Editor | null>(null); // НЕ $state(): глубокий прокси ломает ProseMirror
  let active = $state({ bold: false });          // реактивность для тулбара — отдельные примитивы

  onMount(() => {
    const e = new Editor({
      element: host,
      extensions: buildExtensions({ isRoom }),
      content: initialDoc,
      onTransaction: ({ editor }) => { active.bold = editor.isActive('bold'); },
      onUpdate: ({ editor }) => scheduleDraftSave(toWireDoc(editor.getJSON())),
    });
    editor = e;
    return () => e.destroy();
  });
</script>
<div bind:this={host}></div>
```
Не писать в сторы из `$effect` (правило проекта); сигнал в стор — из `onUpdate`. Смена беседы: `editor.commands.setContent(doc, {emitUpdate:false})` либо пересоздание по `{#key conversationId}` — второе проще и надёжнее для истории undo.

### Pattern 6: Горячие клавиши по физической клавише (D-11)

`prosemirror-keymap` уже делает откат на `event.keyCode` при активном Ctrl/Alt/Meta, если символ не совпал с таблицей `[VERIFIED: node_modules/prosemirror-keymap/dist/index.js:107-118]`. На Windows `keyCode` для кириллицы совпадает с латинской клавишей; на macOS (WKWebView) поведение `keyCode` для не-латинских раскладок не гарантировано `[ASSUMED]`. Поэтому добавить своё расширение: `handleKeyDown` — если `ctrlKey||metaKey`, `event.key` не ASCII (кириллица) и `event.code ∈ {KeyB,KeyI,KeyU,KeyK,KeyZ,KeyY}` — вызвать соответствующую команду и `preventDefault`. `Ctrl+Enter`/`Enter` от раскладки не зависят (`event.key`). Порядок: сначала `isComposing`/`keyCode===229` → ничего не делать (как в `composerKeyAction`).

### Pattern 7: Эмодзи

- Данные: `emoji-ru.json` — `{char, hex, name, tags[], category, emoticons[]}`; ключ SVG — `hex` нижнего регистра без `fe0f`, пары через `-` (имена файлов `@twemoji/svg`: `1f600.svg`, `2764.svg`).
- Картинки: `import.meta.glob('./svg/*.svg', {query:'?url', import:'default', eager:true})` с `?no-inline` (Vite иначе вставит малые SVG data-URL в JS, +~1 МБ в бандл) `[ASSUMED]` — Wave 0: проверить выход `vite build`. CSP Link допускает `img-src 'self' data:`, так что `<img>` с локальным URL работает; `<use href="sprite.svg#id">` под CSP не проверялся — не использовать без живой проверки.
- Системный эмодзи → узел (D-16в): плагин `appendTransaction`/`handleTextInput`+`transformPasted`: regex `\p{Extended_Pictographic}(?:\\uFE0F)?(?:\\u200D\p{Extended_Pictographic}\\uFE0F?)*` → нормализовать (убрать FE0F) → искать в `Map` набора; нашлось → узел `emoji{char}`, нет (флаги, оттенки, редкие) → остаётся текстом (D-17). Конверсия не должна ломать IME-композицию: выполнять после `compositionend`.
- Поиск: токенизация запроса, префиксное совпадение по словам `name`+`tags`+`synonyms` (русский и английский), регистронезависимо, `ё=е`. Файл синонимов вручную: «ок»→👌👍, «спасибо»→🙏, «смех»→😂🤣, «огонь»→🔥 (`emojibase` по «ок» даёт ложное «широко» — подстроки не использовать) `[VERIFIED: запуск по ru/data.json]`.
- Автозамена смайликов: `emoticon` из emojibase (`:)`, `:(`, `:D`, `;)`, `:P` …) → InputRule, срабатывающий только если перед смайликом начало строки/пробел и после ввода последнего символа; **исключить `8)`, `1)`, `:/` рядом с `http`** (цифра со скобкой — нумерация; «:/» — часть URL). Ctrl+Z откатывает (штатное для InputRule).
- Триггер «:»: `@tiptap/suggestion` с `char:':'`, `items` пуст при длине запроса < 2; `allowedPrefixes:[' ']` (чтобы «12:30», `http:` не открывали список).
- «Часто используемые»: серверная таблица (см. Pattern 8); окно эмодзи показывает её первой вкладкой; клиент оптимистично поднимает счётчик.

### Pattern 8: Сервер — новые и изменяемые точки

| Что | Где | Замечание |
|---|---|---|
| `ParentKind::ImDraft/ImMessage` | `trackly-core::domain::attachments`, `attachment_service.rs` | все `match`; тесты `attachments_draft.rs`-образца |
| WR-03 + `MAX_MEDIA` + перенос | `im_service.send_request` (писатель) | отказ `Validation{field:"doc"}`; повтор `clientMsgId` идемпотентен |
| GWR-03 | ветка `text` в `send_request` и (новое) очистка при вставке на клиенте | сервер: удалять spoofing-символы в ветке `text` до проверки пустоты/длины; для `doc` отказ остаётся (D-17 Фазы 47) |
| GWR-04 | `is_spoofing_char`, `docSchema.ts`, `cases.json`; `normalize_room_title` | добавить U+00AD, U+115F, U+1160, U+180E, U+206A..U+206F, U+3164, U+FFA0 (перечень из 47-REVIEW-GAPS) и правило для одиночного U+200D |
| `draft_put` формат `doc` | `im_service.draft_put` | сейчас `format != "text"` → ошибка; разрешить `doc` (валидировать мягче: пустой абзац допустим → «очистка»; но схема и лимиты те же) |
| «Часто используемые» | миграция `V066__im_emoji_recent.sql`: `(user_id, emoji TEXT, uses INTEGER, last_used_at_utc, PRIMARY KEY(user_id, emoji))`, **последняя строка `PRAGMA user_version = 66;`**; маршруты `im_emoji_recent_list` / `im_emoji_use`; хранить ≤ 24 записей, чистить старшие | валидировать `emoji` по набору/длине; новые маршруты — в паритетные гейты (`http_route_parity`, `role_endpoint_matrix`) |
| `replyTo` в DTO | `ImMessageDto` | `{id, seq, authorFullName, preview, deleted}`; **превью — только если `seq` оригинала ≥ `visible_from_seq` читателя**, иначе без текста; ts-rs bindings (`export_bindings`) |
| `attachments[]` в DTO | `ImMessageDto` | `{id, name, mime, size, hasThumb}` по `message_id`; клиент не ходит за метаданными по id из документа |
| Превью последнего сообщения (D-06) | `preview_last_on` + `policies/preview.ts` | image/attachment-only → «Изображение»/«Файл: имя»/«N файлов»; ждать гейт `check-chat-preview` |

### Anti-Patterns to Avoid
- **`editor.getJSON()` прямо в `im_send`:** вернёт `attrs:{type:null}`, link с `target/rel`, `horizontalRule` — сервер отклонит. Только через `toWireDoc` + зеркало.
- **Доверять `isAllowedUri` TipTap:** по умолчанию пропускает `ftp`, `tel`, `sms`, относительные адреса и любое «не-буква» начало `[VERIFIED: код extension-link]`.
- **Ставить `Editor` в `$state`:** глубокий прокси ProseMirror → зависания/нарушения идентичности. `$state.raw`.
- **`href` у UNC/file ссылок** и построение `<a>` строкой.
- **Подстрочный поиск эмодзи** («ок» ↔ «широко»).
- **Клиентский `body_text`/плейн из DOM** для счётчика длины: использовать проекцию зеркала (та же, что `plain_text` сервера).
- **Закрывать «зелёным» компиляторные гейты:** `svelte-check`/`eslint`/`build` не видят ошибок рун и поведения редактора (память проекта).

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Модель документа, undo, ввод, IME | свой contenteditable | ProseMirror через TipTap | composition, выделение, историю не повторить |
| Markdown-сокращения | свой парсер на keydown | InputRule (StarterKit) | штатный откат Ctrl+Z (D-08) |
| Всплывающий список @/: | свой позиционер по Range | `@tiptap/suggestion` | учёт IME, выделения, Esc |
| Разбор HTML буфера | регулярки по HTML | PM `DOMParser` по схеме (отбрасывает всё вне схемы) + pre-pass | схема = whitelist; вручную неизбежны XSS-дыры |
| Просмотр вложения, плитки, отказы | свой viewer | `@trackly/attachments` (`AttachmentViewer`, `AttachmentTile`, `rejectText`) | требование «как в Заявках» |
| Загрузка файла | свой XHR | `uploadAttachment` (Tauri raw-invoke / `FormData`) | уже обрабатывает отказы и 401/403 |
| Русские названия эмодзи | писать вручную 500 строк | emojibase-data (CLDR) → правка вручную | однократная генерация, затем файл проекта |
| Валидация ссылок | свой regexp в UI | `isAllowedHref` зеркала | единая грамматика (D-19 Фазы 47) |
| Валидатор документа | второй вариант в редакторе | зеркало `validateDoc` + фикстура | одна граница доверия |
| Склонение «N файлов» | `n+' файлов'` | `plural(n, ['файл','файла','файлов'])` (`Intl.PluralRules('ru')`) | правило 1/2-4/5+ |

**Key insight:** редактор здесь — «производитель документа под чужую схему». Вся надёжность в том, что схема TipTap **уже** (и во всём), а на выходе стоит две независимых проверки; доверие к TipTap-вывозу без `toWireDoc` — источник незаметных отказов сервера.

## Runtime State Inventory

Не применимо: фаза не переименование и не миграция. Одно замечание: **черновики Фазы 48 лежат в `im_drafts.format='text'`** (и в `localStorage` как строка) — при открытии клиент обязан читать оба формата (`text` → `textToDoc`, `doc` → как есть) и всегда писать `doc`; старые строки не переписываются миграцией. Данные в БД dev-пользователя (если они есть) не теряются.

## Common Pitfalls

### Pitfall 1: Сервер отклоняет документ редактора
**What goes wrong:** сообщение «не уходит», повтор падает всегда.
**Why it happens:** `attrs:{type:null}` у orderedList, `target/rel` у link, `horizontalRule`, `\r` в тексте, невидимый символ из Windows (U+202A), пустой text-узел.
**How to avoid:** `toWireDoc` + зеркало + гейт «все конфигурации расширений дают валидные документы» (см. Validation).
**Warning signs:** 400 `unknown_attr`, `link_attrs`, `control_char`, `unknown_node`.

### Pitfall 2: Глубина/число узлов
**What goes wrong:** вложенные цитаты/списки дают >12 уровней (`too_deep`); `doc`=1, список→элемент→абзац→текст = 4 уровня на одно вложение.
**How to avoid:** `filterTransaction` отсекает транзакцию, дающую глубину >12 (дёшево: `doc.descendants` с учётом `$pos.depth`) или >5000 узлов; кнопки отступа/цитаты неактивны при пределе, подсказка «Слишком много вложенности».

### Pitfall 3: Вставка из Word/Outlook
**What goes wrong:** фальшивые списки (`MsoListParagraph` + символ «·» + `mso-list`), таблицы превращаются в слипшийся текст, условные комментарии `<![if !supportLists]>`, `<o:p>`, `<img src="file:///...">`.
**How to avoid:** pre-pass `transformPastedHTML`: убрать `<!--…-->` и `<o:p>`, `<img>` → текстовая ссылка (только если `isAllowedHref(src)`), `<table>/<tr>/<td>` → `<p>` по строкам (ячейки через « — » либо таб), `MsoListParagraph*` → `<li>` (best effort). Остальное отфильтрует схема. Проверка — **только на реальных фрагментах из Word/Outlook (вымышленный текст)**, т.к. DOM-эмуляция не воспроизводит буфер ОС `[ASSUMED]`.

### Pitfall 4: Автоссылки UNC/file
**What goes wrong:** `linkifyjs` (внутри Link) не знает UNC, а `protocols:['file']` включит ссылки, которых грамматика не принимает.
**How to avoid:** отключить штатный `autolink` для не-http(s)/mailto, свой плагин: кандидат (токен до пробела/Enter) → `isAllowedHref(candidate)` → `addMark`. Путь с пробелами не ловится автоматически — ссылка задаётся через Ctrl+K (в подсказке/документации). Нормализовать `file:///` (три слэша) — как требует грамматика `fileAllowed` (сверить с `cases.json`).

### Pitfall 5: «@» на русской раскладке
`@` на русской раскладке Windows вводится не как Shift+2 (там `"`) `[ASSUMED]`; триггер по символу «@» сработает только на латинице. Поэтому кнопка «@» (§9.1) — основной путь, а не дублёр; вставка по кнопке дописывает `@` и открывает тот же список.

### Pitfall 6: IME и конверсии
InputRule/автозамена эмодзи/suggestion во время композиции ломают ввод (Safari/WKWebView шлёт `keydown` с `keyCode===229` уже после `compositionend` — для этого уже есть `composerKeyAction`). Все свои обработчики: `if (view.composing || event.isComposing || event.keyCode === 229) return`. `@tiptap/suggestion` композицию учитывает сам.

### Pitfall 7: Enter в списке/блоке кода (D-19 Ф.46)
Штатно Enter в блоке кода вставляет перевод строки, в списке — новый пункт; отправка должна уходить только по Ctrl+Enter, и подсказка под полем меняется по контексту (§9.1). Handler «Enter = send» ставить с приоритетом ниже list/code-keymap и проверять `editor.isActive('bulletList'|'orderedList'|'codeBlock')`.

### Pitfall 8: Счётчик и лимит
Счётчик по `plain_text`-проекции (сервер считает `chars().count()` проекции с `@метка`, `\n` между блоками), не по `textContent`. Для эмодзи-узла считается `char`. Расхождение даёт «клиент разрешил — сервер отклонил».

### Pitfall 9: Утечка превью ответа
Если `replyTo.preview` собирать без учёта `visible_from_seq` читателя, новый участник комнаты прочитает текст до своего вступления. Делать на сервере.

### Pitfall 10: Фокус и ленты (Svelte-рантайм)
Харнесс/сборка не видят ошибок рун. Редактор смонтирован в `ChatShell`, который уже управляет `scroll`/`readTracker`; проверить вживую рост поля до 40 % высоты и прокрутку ленты при росте.

## Code Examples

### Отбор attrs в `toWireDoc` (идея, тип без tiptap)
```ts
// Источник: схема im_doc.rs (allowed_attrs) — whitelist зеркалит серверный список
const NODE_ATTRS: Record<string, readonly string[]> = {
  paragraph: ['textAlign', 'indent'],
  heading: ['level', 'textAlign', 'indent'],
  orderedList: ['start'],
  codeBlock: ['language'],
  mention: ['kind', 'userId', 'label'],
  emoji: ['char'],
  image: ['attachmentId'],
  attachment: ['attachmentId'],
};
function pickAttrs(type: string, attrs: Record<string, unknown> | undefined) {
  const allow = NODE_ATTRS[type] ?? [];
  const out: Record<string, unknown> = {};
  for (const k of allow) {
    const v = attrs?.[k];
    if (v === null || v === undefined) continue;
    if ((k === 'indent' && v === 0) || (k === 'textAlign' && v === 'left')) continue;
    out[k] = v;
  }
  return Object.keys(out).length ? out : undefined;
}
```

### Link с серверной грамматикой
```ts
// Источник: проверено на @tiptap/extension-link 3.35.0 (attrs по умолчанию, isAllowedUri)
import Link from '@tiptap/extension-link'; // в v3 входит в StarterKit: StarterKit.configure({ link: false }) и подключить свой
import { isAllowedHref } from '../doc/docSchema';
export const SafeLink = Link.extend({
  addAttributes() { return { href: { default: null } }; }, // единственный ключ
}).configure({
  openOnClick: false,
  autolink: false,            // свой linkify.ts (UNC/file) + http(s)/mailto через isAllowedHref
  linkOnPaste: false,
  isAllowedUri: (url) => isAllowedHref(url),
});
```

### Отказ от `href` у небезопасных ссылок в рендере
```svelte
{#if isWebHref(href)}
  <a {href} target="_blank" rel="noopener noreferrer" title={href}>{text}</a>
{:else}
  <!-- UNC/file: href не ставим (IN-01); клик → диалог с полным адресом -->
  <span role="link" tabindex="0" data-href={href} title={href} onclick={confirmOpen}>{text}</span>
{/if}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| TipTap 2: Link/Underline отдельными пакетами | TipTap 3: оба входят в StarterKit; Placeholder — в `@tiptap/extensions` | v3 | не ставить `extension-underline`, `extension-link` повторно (иначе дубли имён расширений) |
| Twitter `twemoji` (twitter/twemoji, 14.0.2, 2022) | `jdecked/twemoji` (v17.0.3, 2026-06) | форк после архивации | брать графику оттуда; npm-имя `twemoji` устарело |
| `svelte-tiptap` (Svelte 4/TipTap 2) | прямой `new Editor` + `$state.raw` | Svelte 5 | обёртка не нужна |

**Deprecated/outdated:** `twemoji` (npm 14.0.2) — не использовать; `@tiptap/extension-mention` — не подходит под схему сервера.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | На macOS (WKWebView) `keyCode` для кириллической раскладки не всегда равен латинскому коду клавиши; `event.code`-обработчик нужен | Pattern 6 | Если `keyCode` надёжен — лишний слой, вреда нет; если не надёжен и слоя нет — D-11 не выполнен на macOS |
| A2 | `@` на русской раскладке Windows нельзя ввести как Shift+2 | Pitfall 5 | Если можно — триггер работает, но кнопка «@» всё равно нужна |
| A3 | `?no-inline` для SVG-ассетов в Vite 6 предотвращает встраивание в JS | Pattern 7 | Бандл вырастет на ~1 МБ; проверяется `vite build` в Wave 0 |
| A4 | `setTextAlign('justify')` при исключённом значении ничего не делает | Pattern 1 | Появится `textAlign:'justify'` → отказ сервера (поймает `toWireDoc` whitelist значений) |
| A5 | Правило чтения `ImMessage`-вложений = правило истории (`visible_from_seq`, `left_seq`) | Pattern 3 | Утечка файлов до вступления/после выхода; сверять с `im_ops` |
| A6 | `navigator.clipboard.writeText` доступен в WebView2/WKWebView (secure context) для кнопки «Скопировать код» | Pattern 4 | Нужен fallback `execCommand('copy')`; в LAN-браузере по http (не https) API отсутствует — fallback обязателен |
| A7 | Копирование файлов из Проводника через Ctrl+V даёт `clipboardData.files` в WebView2 (но не в WKWebView) | Pitfall / Open Q | «Вставка из буфера» работает только для картинок-скриншотов |
| A8 | Пакет `@twemoji/svg` (репак) совпадает по содержимому с jdecked/twemoji | Package Audit | Графика другой версии; сверить хэши/внешний вид при генерации, либо брать из тега jdecked |
| A9 | Осиротевшие файлы `im_draft` стоит чистить при пустом черновике и выходе пользователя | Pattern 3 | Накопление файлов; не блокирует |

## Open Questions

1. **Где в документе хранить «файлы под текстом» (D-05)?**
   - Знаем: схема допускает `attachment` и как блок, и как inline; сервер считает его медиа.
   - Неясно: в какой момент `attachment`-узлы появляются (в черновике-документе или только при отправке).
   - Рекомендация: в черновике-документе узлов `attachment` нет — чипы хранятся как вложения `im_draft` и ссылки на них идут в `toWireDoc` при отправке; черновик-документ содержит только вставленные `image`. Так «крестик» не требует правки документа.

2. **Нужен ли отдельный `RejectCode::TooMany` или переиспользовать существующий?**
   - Рекомендация: новый код + текст в `rejectText.ts` «Не больше 10 файлов в сообщении» (D-02), общий для Tauri и LAN.

3. **Откуда берётся `userId`/список участников для «@» в Link?**
   - Знаем: `membership.svelte.ts` держит участников; `peopleSearch` — для новых.
   - Рекомендация: список — из membership открытой комнаты; «@все» показывать по роли `creator` либо админ (клиент скрывает, сервер проверяет).

4. **Файлы из Проводника через Ctrl+V:** поведение разное по движкам; зафиксировать результат живой проверки (WebView2 vs WKWebView), при отсутствии — скрепка/drag-drop покрывают RTE-08.

5. **Правило U+200D (GWR-04):** «только между символами эмодзи» требует общей для Rust/JS/фикстуры таблицы диапазонов пиктограмм (Rust std не знает `Extended_Pictographic`). Рекомендация: явные диапазоны (U+1F000–1FAFF, U+2190–2BFF, U+2600–27BF, U+FE0F-соседство) в одном месте и кейсы в `cases.json`; решение за планировщиком вместе с владельцем безопасности.

6. **`dragDropEnabled`:** в `crates/trackly-app/tauri.conf.json` и `crates/link-app/tauri.conf.json` уже `false` `[VERIFIED: чтение конфигов]` — HTML5 drag&drop в Windows работает; пути файлов при этом недоступны, но и не нужны (читаем `File`). Если когда-либо включить — события пойдут через Tauri-слушатель, а HTML5 `drop` на Windows перестанет срабатывать `[CITED: react-dropzone.js.org/guide/tauri]`. Фаза 51 — просто не менять.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Node | гейты, генерация эмодзи | ✓ | v24.21.0 (CI: Node 20) | гейты проверять и под Node 20 (nvm v20.11.0, память проекта) |
| pnpm | установка | ✓ | 10.17.1 | — |
| npm registry | установка TipTap | ✓ | — | — |
| slopcheck | аудит пакетов | ✓ | 0.6.1 | — |
| Живой Windows (WebView2) | проверка IME, раскладок, буфера Word/Outlook, drag&drop | отдельная машина | — | без неё RTE-01..08 «human_needed» |
| Рабочий macOS (WKWebView) | то же | ✓ (dev) | — | — |
| Word/Outlook | вставка D-07 | только на Windows-машине | — | подготовить файлы HTML-фрагментов (вымышленный текст) для автоматической части |

**Missing dependencies with no fallback:** живая проверка на Windows — обязательный шаг фазы (человеческий).

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust `cargo test` (интеграционные `crates/trackly-app/tests/*`, `trackly-core --lib`); фронтенд — Node-скрипты `ui/scripts/check-*.mjs` с `--selftest` (Vitest/Playwright в проекте нет) |
| Config file | `ui/package.json` (`lint` цепочка), `scripts/fixtures/chat-doc/cases.json` |
| Quick run command | `node ui/scripts/check-chat-doc-parity.mjs && cargo test -p trackly-core --lib domain::im_` |
| Full suite command | `pnpm --dir ui lint && pnpm --dir ui svelte-check && cargo clippy` и сплошной cargo-прогон по команде CI (`ci-full`), не параллельно |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| RTE-01/02/03 | Все комбинации расширений дают документ, проходящий зеркало; whitelist attrs; `toWireDoc` не пропускает `type:null`, `target/rel`, `horizontalRule` | gate (Node, `getSchema` без DOM + чистые функции) | `node ui/scripts/check-chat-editor-schema.mjs` | ❌ Wave 0 |
| RTE-01..03 | markdown-правила, Ctrl+Z, автоссылки | live (UAT) + частично jsdom-гейт | — | ❌ человеческая проверка |
| RTE-03 | UNC/file/mailto/http автоссылка = `isAllowedHref` | gate по `hrefCases` + кейсы автоссылки | `node ui/scripts/check-chat-linkify-editor.mjs` | ❌ Wave 0 |
| RTE-04 | WR-03: чужой/несуществующий/удалённый `attachmentId` → отказ; повтор идемпотентен | Rust integration | `cargo test -p trackly-app --test im_attachments` | ❌ Wave 0 |
| RTE-05 | `@все` только Автор/админ; диалог — без упоминаний; ушедший участник — релейбл | Rust integration + live | `cargo test -p trackly-app --test im_http` (расширить) | ✅ частично |
| RTE-06 | `replyTo` не раскрывает текст до `visible_from_seq`; удалён → «Сообщение удалено» | Rust integration | `cargo test -p trackly-app --test im_reply` | ❌ Wave 0 |
| RTE-07 | набор: каждому `hex` из `emoji-ru.json` есть SVG и наоборот; поиск «сердце/огонь/ок/спасибо/смех» находит ожидаемое; конверсия системного эмодзи | gate (Node) | `node ui/scripts/check-chat-emoji.mjs` | ❌ Wave 0 |
| RTE-08 | лимит файла, ≤10 файлов (клиент+сервер), перенос на отправке, права чтения `ImMessage` | Rust integration | `cargo test -p trackly-app --test im_attachments` | ❌ Wave 0 |
| GWR-03/04 | невидимые символы: чистка в `text`, отказ в `doc`, U+3164/U+115F/одиночный U+200D | фикстура Rust+JS | `cargo test -p trackly-core --lib domain::im_doc` + parity | ✅ расширить `cases.json` |
| Паритет | `docSchema.ts` ↔ Rust (в т. ч. `MAX_MEDIA`, новые spoofing-точки) | parity gate | `node ui/scripts/check-chat-doc-parity.mjs --selftest && …` | ✅ |
| Рендер | нет `{@html}`/`innerHTML`; UNC/file без `href`; ссылки только через атрибуты | grep-gate | `node ui/scripts/check-chat-render-safety.mjs` | ❌ Wave 0 |

### Sampling Rate
- **Per task commit:** релевантный `check-*.mjs --selftest` + `cargo test` по затронутой цели (по одной цели, не параллельно).
- **Per wave merge:** `pnpm --dir ui lint`, `svelte-check`, clippy, fmt; сплошной cargo — один раз на границе волны, в фоне.
- **Phase gate:** сплошной `ci-full` зелёный + живая UAT на Windows и macOS до `/gsd-verify-work`.

### Wave 0 Gaps
- [ ] `ui/scripts/check-chat-editor-schema.mjs` — выводимая из расширений схема ⊆ серверной; `toWireDoc` на перечне враждебных входов; мутационный `--selftest` (убрать whitelist → гейт краснеет). Эмулировать мутацией реального исходника, а не искусственным кейсом.
- [ ] `ui/scripts/check-chat-emoji.mjs` — набор ↔ SVG ↔ данные; поиск; конверсия.
- [ ] `ui/scripts/check-chat-render-safety.mjs` — греп-гейт + мутационная проверка (память: счётный/греп-гейт слеп к порядку и неуникальному якорю — делать мутацию-перестановку).
- [ ] Перенос `docSchema.ts` в `packages/chat/src/doc/` кодемодом `_move-codemod.mjs`; обновить `DEFAULT_IMPL` в `check-chat-doc-parity.mjs` и `gate-coverage.baseline.json` (`pinned`).
- [ ] Расширить `cases.json` (GWR-03/04, `MAX_MEDIA`, дубликат id, новые spoofing-точки) и счётчики `MIN_OK/MIN_REJECT/MIN_HREF` в гейте.
- [ ] Rust-тесты: `im_attachments`, `im_reply`, `im_emoji_recent` (+ паритет маршрутов, матрица ролей).
- [ ] Миграция `V066` и тест «последняя строка = `PRAGMA user_version = 66`» (по образцу прежних; без этого ci-full краснеет).
- [ ] Рассмотреть `jsdom` только для гейта вставки (Word-фрагменты → PM `DOMParser`) — **осознанное решение планировщика**, не обязательное; результат вставки в реальном буфере всё равно проверяется вживую.
- [ ] Гейты не под Node 20 не должны ломаться: ленивый `import()` в гейтах рун-харнесса красный в CI (память) — проверять под `nvm use 20.11.0`.

### Что проверяет только человек (UAT на живом приложении, не харнесс)
Харнесс Playwright/Chromium ≠ WKWebView/WebView2 (память проекта). Явно в UAT-пунктах плана: IME русская и английская раскладки (ввод, `Ctrl+Б/И/Г/Л…`), переключение раскладки посреди слова; Enter/Shift+Enter/Ctrl+Enter в списке и блоке кода; вставка из Word/Outlook с реальным списком, таблицей и картинкой (вымышленный текст); Ctrl+Shift+V; drag&drop файла и картинки; Ctrl+V скриншота; смена беседы с черновиком и файлами; рост поля до 40 %; кнопка «Скопировать код»; подтверждение UNC; кнопка «Ответить» при наведении (§7.9, D-19 — показать пользователю); отображение SVG эмодзи в браузере по LAN. Условие воспроизводимости дефекта готовит план (не «убедитесь, что работает»).

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | нет (вне фазы) | существующие сессии/роли |
| V3 Session Management | нет | — |
| V4 Access Control | да | IDOR по `attachmentId` (WR-03); чтение `ImMessage` по членству и `visible_from_seq`; `@все` по роли; `replyTo` по `visible_from_seq`; черновик и его файлы — только владелец |
| V5 Input Validation | да | `validate_doc` + зеркало; whitelist схемы редактора; `isAllowedHref`; чистка невидимых символов; MIME/размер вложений существующим `ingest` |
| V6 Cryptography | нет | — |
| V8/V12 Files | да | `ingest` (размер, MIME, содержимое по хэшу), лимит 10 файлов, отдача `Content-Disposition`/`INLINE_MIMES` существующим путём |
| V13 API | да | новые маршруты (`im_emoji_*`, `im_draft_*`) — в `http_route_parity` и `role_endpoint_matrix` |

### Known Threat Patterns for TipTap/Svelte/im-вложения

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| XSS через вставку HTML | Tampering | PM `DOMParser` по схеме (whitelist) + сервер `validate_doc`; рендер без `{@html}` |
| Ссылки `javascript:`/`data:` | Tampering | `isAllowedUri` ← `isAllowedHref` (штатный TipTap пропускает лишнее) |
| NTLM-утечка при клике на UNC/`file://` на внешний хост (IN-01) | Information Disclosure | нет `href` у UNC/file, диалог с полным адресом, в браузере «Скопировать путь»; остаточный риск принят (грамматика его не закрывает) |
| Подмена имени в упоминании (bidi/невидимые) | Spoofing | `relabel_mentions` (сервер), GWR-04 расширенный набор |
| IDOR: чужой `attachmentId` в `image/attachment` (WR-03) | Information Disclosure | проверка в писателе: `im_draft` + беседа + автор; плейсхолдер вместо запроса по неизвестному id |
| Лавина вложений / DoS | Denial of Service | ≤10 файлов на сообщение (сервер), `MAX_BYTES_CEILING`, `MAX_NODES`, `MAX_DEPTH`, `MAX_RAW_BYTES` |
| Пустое на вид сообщение/название (U+3164, U+115F, одиночный U+200D) | Spoofing | GWR-04: набор в Rust/JS/фикстуре синхронно |
| Утечка превью ответа до вступления | Information Disclosure | `replyTo` с учётом `visible_from_seq` на сервере |
| Внешняя картинка (трекинг-пиксель, SSRF клиента) | Information Disclosure | узел `image` только `attachmentId`; `<img src>` из HTML буфера — в текст-ссылку |
| Вредоносное имя файла в чипе/плитке | Tampering | вывод только текстом Svelte (экранирование); `title` без интерполяции HTML |

## Sources

### Primary (HIGH confidence)
- Код репозитория: `crates/trackly-core/src/domain/im_doc.rs`, `im_link.rs`; `ui/src/lib/chat/docSchema.ts`; `scripts/fixtures/chat-doc/cases.json`; `crates/trackly-app/src/services/im_service.rs`, `attachment_service.rs`; `migrations/V050,V058,V065`; `packages/chat`, `packages/attachments`; `crates/*/tauri.conf.json` (`dragDropEnabled:false`).
- Запуск `getSchema()` на `@tiptap/starter-kit@3.35.0` (+subscript/superscript/text-align): перечень узлов/меток/атрибутов по умолчанию.
- Исходники `@tiptap/extension-link@3.35.0` (`isAllowedUri`), `@tiptap/suggestion` (`view.composing`), `prosemirror-keymap` (откат на `keyCode`), `prosemirror-view` (нормализация `\r\n` при вставке).
- npm registry: версии/даты `@tiptap/*`, `@twemoji/svg`, `@twemoji/api`, `emojibase-data`, `jsdom`; slopcheck 0.6.1.
- `.planning/phases/46-link-design-gate/46-UI-SPEC.md` §7.7, §7.9, §9; `47-REVIEW.md` (WR-03, IN-01), `47-REVIEW-GAPS.md` (GWR-03, GWR-04).
- jdecked/twemoji README (раздел Attribution Requirements, лицензии: код MIT, графика CC-BY 4.0), релиз v17.0.3 2026-06-01 (через `gh api`).

### Secondary (MEDIUM confidence)
- [Tiptap — установка с Svelte](https://tiptap.dev/docs/editor/getting-started/install/svelte.md) — отдельной обёртки нет, `new Editor` напрямую.
- [react-dropzone: Using with Tauri](https://react-dropzone.js.org/guide/tauri/) — `dragDropEnabled:false` нужен для HTML5 DnD в Tauri 2 на Windows.
- [Tauri: drag/drop issues on Windows (2026-01)](https://wyhinton.github.io/2026/01/14/Tauri-DragAndDrop-Issues) — одиночный источник; конфиг в `tauri.conf.json`, а не в Rust-builder (неподтверждено).
- [svelte-tiptap (npm)](https://npmjs.com/package/svelte-tiptap) — для TipTap v2.

### Tertiary (LOW confidence)
- Поведение `keyCode` на WKWebView для кириллицы, клавиша `@` на русской раскладке, содержимое буфера Word/Outlook — проверяются вживую (A1, A2, A7).

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — версии, лицензии, слепок схемы проверены запуском.
- Architecture (схема, WR-03, сервер): HIGH — по коду репозитория; детали правил чтения `ImMessage` (A5) требуют сверки.
- Pitfalls: MEDIUM — часть про IME/раскладки/буфер ОС не проверяема без живых WebView.
- Twemoji/эмодзи: MEDIUM-HIGH — лицензии и объём проверены; финальный состав ~500 — работа куратора.

**Research date:** 2026-12-10
**Valid until:** 2026-12-24 (TipTap выпускает патчи еженедельно; версии перепроверить `npm view` перед установкой)
