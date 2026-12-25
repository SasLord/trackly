# Stack Research

**Domain:** v1.6 «Объявления и Заявки в Link» — только новое поверх стека v1.5
**Researched:** 2026-12-25
**Confidence:** HIGH для таблиц и Windows-оверлея по коду библиотек; LOW для перекрытия полноэкранных приложений на macOS и для Wayland

## Итог

- **Новая npm-зависимость одна:** `@tiptap/extension-table@3.35.0`.
- **Новых Rust-крейтов для Windows и сервера не нужно.** Оверлей делается штатным Tauri 2.12.7.
- **Для macOS** нужна прямая зависимость `objc2-app-kit 0.3` (уже есть в `Cargo.lock`, 0.3.2), чтобы поднять уровень окна.
- **Для «Редактора», аудитории, комментариев, «Ознакомлен», тостов, вкладки «Заявки», миграции чата и долга** библиотек не добавлять.

## Recommended Stack

### Core Technologies (уже есть, версии из репозитория)

| Technology | Version | Роль в новых функциях | Примечание |
|------------|---------|-----------------------|------------|
| Tauri (`tauri` / `tao` / `wry`) | 2.12.7 / 0.37.3 / 0.57.3 (`Cargo.lock`) | Окна настойчивого объявления | Версию не поднимать ради этой вехи |
| TipTap (`@tiptap/core`, `pm` и расширения) | 3.35.0, точные пины | Таблицы в редакторе | `packages/chat/package.json` |
| `trackly-core::domain::im_doc` | свой код | Валидация таблиц | Расширяется, без крейтов JSON Schema |

### Supporting Libraries (добавить)

| Library | Version | Purpose | Почему |
|---------|---------|---------|--------|
| `@tiptap/extension-table` | **3.35.0** (точно) | `Table`, `TableRow`, `TableCell`, `TableHeader` | Peer-зависимости на `core` и `pm` точные (`3.35.0`). Latest на сегодня 3.35.3, но тогда пришлось бы поднимать весь набор TipTap и перепроверять гейты редактора. Отдельные `extension-table-row/cell/header` не нужны, всё экспортируется из одного пакета. |
| `prosemirror-tables` | 1.8.5 (транзитивно через `@tiptap/pm/tables`) | Команды и `CellSelection` | Напрямую не устанавливать |
| `objc2-app-kit` | 0.3 (macOS target в `link-app`) | `NSWindow.level`, `collectionBehavior` | `always_on_top` в tao даёт только `NSFloatingWindowLevel`, он **ниже Dock и строки меню** |

## Installation

```bash
pnpm --filter @trackly/chat add @tiptap/extension-table@3.35.0 --save-exact
```

```toml
# crates/link-app/Cargo.toml
[target.'cfg(target_os = "macos")'.dependencies]
objc2-app-kit = { version = "0.3", features = ["NSWindow"] }
```

---

## 1. Настойчивое объявление: окно поверх всех окон

### Схема

- **Одно окно на монитор**, метки `announce-0..N`, третья страница Vite `link-ui/announce.html`.
- Окно получает содержимое событием от главного окна и отправляет действия обратно. Это тот же паттерн, что у `notify.rs` (`Gate`, ready, затем show). `link_api` из этих окон не открывать.
- Затемнение рисует CSS: прозрачное окно с фоном `rgba(0,0,0,.6)` и карточкой по центру. Карточка на основном мониторе, на остальных только фон.
- Картинки грузятся по существующей схеме `trackly-att:`: обработчик не проверяет метку окна, CSP общий.

### API Tauri 2

```rust
WebviewWindowBuilder::new(app, label, WebviewUrl::App("announce.html".into()))
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .visible_on_all_workspaces(true)
    .skip_taskbar(true)
    .resizable(false)
    .minimizable(false)
    .maximizable(false)
    .closable(false)
    .visible(false)
    .additional_browser_args(crate::notify::BROWSER_ARGS) // обязательно те же аргументы
    .build()?;
// затем: set_position(PhysicalPosition = monitor.position())
//        set_size(PhysicalSize = monitor.size())   // size, не work_area: накрыть панель задач
//        show(); set_focus() (только на основном мониторе)
```

- **Геометрию задавать физическими пикселями после `build()`.** Логические координаты билдера ошибаются при разном DPI мониторов. После переноса на монитор с другим DPI перепроверить размер.
- **`set_fullscreen` не использовать на Windows, macOS и X11.** На macOS он уводит окно в отдельный Space. Исключение: Wayland (ниже).
- **Мониторы:** `available_monitors()`. Пока попап открыт, опрашивать набор раз в 1–2 с и пересоздавать окна (подключили монитор, пристыковали ноутбук, переподключились по RDP).
- **Аргументы WebView2** у всех окон одного профиля должны совпадать, иначе окно не создастся.
- Команда, создающая окно, должна быть `async` (урок Фазы 51).

### Запрет закрытия

| Что | Как |
|-----|-----|
| Alt+F4, Cmd+W, системное закрытие | `closable(false)` плюс `CloseRequested` → `api.prevent_close()` для меток `announce-*` |
| Закрытие по кнопке | Команда приложения → `window.destroy()` на всех `announce-*` (минует `CloseRequested`) |
| Esc | Не вешать обработчик. `Modal` из kit не использовать: он закрывается по Esc |
| F5, Ctrl+R, Ctrl+P, контекстное меню | `preventDefault` в JS страницы оверлея |
| «Закрыть» в трее, установщик обновления | Не блокировать: `app.exit(0)` должен проходить |

### Точки интеграции (обязательные правки существующего кода)

1. **`main.rs::on_window_event`** сейчас применяет `apply_close_policy` к **любому** окну. Без ветки для `announce-*` перед ней Alt+F4 спрячет оверлей в трей.
2. **`commands.rs::window_may_invoke`**: добавить белый список команд оверлея, иначе всё будет отклонено.
3. **`capabilities/announce.json`**: `"windows": ["announce-*"]`, `core:default`.
4. **`tauri-plugin-window-state`** (2.5.0): исключить метки через `with_filter`, иначе плагин восстановит старую геометрию поверх выставленной.
5. **`link-ui/vite.config.ts`**: третий `input`.

### Платформы

**Windows (основная)**
- `set_focus()` в tao вызывает `SetForegroundWindow`, при отказе эмулирует нажатие Alt и повторяет. Дополнительный код на `windows` crate не нужен. Фокус всё равно не гарантирован.
- Повторный `set_always_on_top(true)` ничего не делает: tao применяет только изменившиеся флаги. Чтобы вернуть окно наверх, нужно `false`, затем `true`. Делать это по `Focused(false)` с ограничением частоты, не в тугом цикле.
- Win+D и Alt+Tab не блокируются. После них восстанавливать окно.
- **Не перекрываются:** экран блокировки, UAC (secure desktop), полноэкранный эксклюзивный Direct3D. Это пределы ОС, записать их в требования. Хуки клавиатуры и режим киоска не делать.

**macOS**
- Выставить уровень выше строки меню (например, `NSStatusWindowLevel + 1`) и `FullScreenAuxiliary | CanJoinAllSpaces` через `ns_window()` на главном потоке.
- Перекрытие **чужих полноэкранных приложений** обычным `NSWindow` ненадёжно (LOW). Обычное решение: превратить окно в неактивирующий `NSPanel` (`tauri-nspanel 2.1.1`, MIT/Apache-2.0). Сначала сделать без плагина и проверить вживую. Плагин добавлять только если требование это подтвердит: он включает `macos-private-api`.
- Прозрачность: в коде Tauri 2.12.7 флаг `transparent` передаётся в webview без условия по feature, хотя документация Tauri требует `macos-private-api` (источники расходятся). Проверить вживую; если фон непрозрачный, включить feature.
- Cmd+Q и Cmd+H проверить вживую.

**Linux (вторичная)**
- X11: `always_on_top` (`keep_above`) и позиционирование работают как подсказки оконному менеджеру.
- Wayland: приложение не может само позиционировать окно, `keep_above` не действует. Фолбэк: `set_fullscreen(true)` по мониторам плюс `set_focus`, без гарантии «поверх всех». Прозрачность зависит от композитора.
- `gtk-layer-shell` не добавлять: GNOME не поддерживает wlr-layer-shell.

### Поведенческий риск

Окно крадёт фокус во время набора текста, и Enter или пробел сразу нажмут кнопку. Не давать кнопке автофокус и включать её с задержкой около 1 с.

Факт закрытия и ознакомления хранить на сервере: после перезапуска Link незакрытое объявление показывается снова. Это заменяет попытки сделать окно «неубиваемым».

---

## 2. Таблицы TipTap

### Форма JSON (проверено по исходникам 3.35.0)

```json
{ "type": "table", "content": [
  { "type": "tableRow", "content": [
    { "type": "tableHeader",
      "attrs": { "colspan": 2, "rowspan": 1, "colwidth": null, "align": null },
      "content": [ { "type": "paragraph" } ] } ] },
  { "type": "tableRow" }
] }
```

| Узел | Атрибуты | Содержимое в библиотеке |
|------|----------|--------------------------|
| `table` | нет | `tableRow+` |
| `tableRow` | нет | `(tableCell \| tableHeader)*` |
| `tableCell`, `tableHeader` | `colspan` (1), `rowspan` (1), `colwidth` (`null` или `number[]`), `align` (`null`, `left`, `center`, `right`) | `block+` |

Особенности, на которых ломается строгий валидатор:

1. **`attrs_of` проверяет имя ключа раньше, чем `null`.** `colwidth: null` и `align: null` из `getJSON()` дадут `unknown_attr`, и сообщение отклонится целиком. `toWireDoc` должен их убирать.
2. **Пустая строка законна.** После объединения ячеек по вертикали на всю ширину `tableRow` остаётся без `content`. Правило `empty_content` на строку не распространять.
3. **`colwidth` может содержать `0`** (ширина не задана): prosemirror-tables вставляет нули при добавлении колонки в объединённую ячейку.
4. **`table` входит в группу `block`**, то есть библиотека разрешает вложенные таблицы и таблицы в списках и цитатах.

### Решения для схемы (сервер, зеркало `docSchema.ts`, `wireDoc.ts`)

- `table` только прямым ребёнком `doc`. Вложенности нет.
- В ячейке: `paragraph`, `bulletList`, `orderedList`, `image`. Минимум один блок.
- Атрибуты на проводе: только `colspan`, `rowspan` (целые ≥ 1).
- Изменение ширины колонок не включать (`resizable: false`), `colwidth` и `align` не принимать. В требованиях их нет. Если ширины понадобятся: `colwidth` это `null` или массив длиной ровно `colspan` из целых `0..=2000`.
- **Проверка сетки в Rust** (своя, около 60 строк): разложить ячейки в матрицу с учётом `rowspan` сверху; отклонять наложение, выход `rowspan` за последнюю строку, дырки и непрямоугольную таблицу.
- Лимиты от DoS (предложение): колонок ≤ 20, строк ≤ 100, ячеек ≤ 500. `colspan` и `rowspan` ограничить **до** выделения матрицы.
- `MAX_DEPTH = 12` поднимать не нужно: `doc > table > tableRow > tableCell > paragraph > text` это 6 уровней.
- `plain_text`: ячейки через пробел или таб, строки через `\n`.
- Расширить общую фикстуру `scripts/fixtures/chat-doc/cases.json` реальным выводом команд merge и split, а не только рукописным JSON.

### Интеграция в редактор и рендер

| Место | Что сделать |
|-------|-------------|
| `editor/extensions/schema.ts` | Добавить 4 узла; сузить `content` ячеек через `.extend` |
| `editor/extensions/limits.ts` | `filterTransaction`: отклонять таблицу не на верхнем уровне и сверх лимитов |
| `editor/extensions/indent.ts` | Сейчас перехватывает Tab вне списков. Внутри таблицы возвращать `false`, иначе не будет перехода по ячейкам |
| `policies/pasteClean.ts` | Сейчас `tablesToRows` разворачивает таблицы в строки. Решить, сохранять ли вставку из Word и Excel |
| `render/DocView.svelte` | Ветки для таблицы. **Ветки «неизвестный узел» нет:** старый клиент молча не покажет таблицу. Добавить фолбэк и учесть, что macOS и Linux обновляются вручную |
| Стили | `.selectedCell`, горизонтальная прокрутка широкой таблицы в узком пузыре |
| Команды | `insertTable`, `addRow*`, `addColumn*`, `deleteRow/Column/Table`, `mergeCells`, `splitCell` уже есть |

Таблицы появятся во всех местах с общим редактором (чат, заявки, объявления). Отдельного профиля схемы для объявлений не заводить.

---

## 3. Остальное: без новых библиотек

- **Тосты** новых объявлений: существующее окно `notify`. `tauri-plugin-notification` в Link не добавлять: на доменных ПК уведомления Windows отключены.
- **Картинки в объявлениях:** узел `image` и механизм вложений чата. Лимит `MAX_MEDIA = 10` действует и здесь.
- **WARNING-1:** сейчас `WS_PROTOCOL_VERSION` (`trackly-app/src/http/ws.rs`) и `SUPPORTED_WS_PROTOCOL` (`link-proto/src/update.rs`). Оставить одну константу в `link-proto` и переэкспортировать на сервере: `trackly-app` уже зависит от крейта.
- **Linux без трея:** код уже есть (`detect_tray`, `zbus 5`). Долг это живая проверка, а не стек.

## Alternatives Considered

| Recommended | Alternative | When to Use Alternative |
|-------------|-------------|-------------------------|
| Окно на каждый монитор | Одно окно на весь виртуальный рабочий стол | Не брать: ломается при разном DPI и несмежных мониторах, не работает на Wayland |
| `objc2-app-kit`, уровень окна | `tauri-nspanel 2.1.1` | Если нужно перекрывать полноэкранные приложения на macOS и простой вариант это не даёт |
| `@tiptap/extension-table` | Свои узлы на `prosemirror-tables` | Нет причин: расширение тонкое и даёт готовые команды |
| Своя проверка сетки | Крейт `jsonschema` | Не подходит: прямоугольность сетки схемой не выражается, а валидатор уже написан вручную |

## What NOT to Use

| Avoid | Why | Use Instead |
|-------|-----|-------------|
| `set_fullscreen` / `simple_fullscreen` для оверлея (кроме Wayland) | Отдельный Space на macOS, один монитор | Окно по границам монитора |
| Глобальные хуки клавиатуры, блокировка ввода, kiosk mode | Антивирусы принимают за вредонос, на RDS мешает другим задачам | `prevent_close` и серверное состояние «не закрыто» |
| `webview2-com` ради отключения accelerator keys | Лишняя unsafe-обвязка | `preventDefault` в странице |
| `dialog`-попап внутри главного окна | Не перекрывает другие приложения, главное окно обычно в трее | Отдельные окна |
| `@tiptap/extension-table@latest` при ядре 3.35.0 | Конфликт точных peer-зависимостей | Точный пин 3.35.0 |
| `TableKit` с настройками по умолчанию | `content: 'block+'` шире серверной схемы | Четыре расширения с сужением |

## Version Compatibility

| Package A | Compatible With | Notes |
|-----------|-----------------|-------|
| `@tiptap/extension-table@3.35.0` | `@tiptap/core@3.35.0`, `@tiptap/pm@3.35.0` | Точные peer-зависимости |
| `@tiptap/pm@3.35.0` | `prosemirror-tables ^1.8.5` | 1.8.5 — текущая |
| `tauri-nspanel 2.1.1` (если понадобится) | `tauri ^2.8.5` + `macos-private-api` | Совместим с 2.12.7 по semver, не проверено сборкой |

## Открытые вопросы (проверить спайком в фазе оверлея)

1. macOS: перекрытие полноэкранного приложения и строки меню на двух мониторах; прозрачность.
2. Windows: захват фокуса, когда Link в трее и пользователь печатает в другом приложении; смешанный DPI; RDS и переподключение.
3. Wayland: что реально даёт фолбэк. Согласовать, что на Linux гарантия «поверх всех» не обещается.

## Sources

- Код репозитория: `Cargo.lock`, `crates/link-app/src/{main,notify,commands,window_policy}.rs`, `crates/trackly-core/src/domain/im_doc.rs`, `packages/chat/src/*` — HIGH
- Исходники `tao 0.37.3`, `tauri 2.12.7`, `tauri-runtime-wry 2.12.5`, `wry 0.57.3` из cargo registry — HIGH (что делает код; поведение ОС вживую не проверялось)
- npm: `@tiptap/extension-table@3.35.0`, `prosemirror-tables@1.8.5`, распакованные исходники — HIGH
- [tauri#9557](https://github.com/tauri-apps/tauri/issues/9557) (открыт), [Apple forums 826308](https://developer.apple.com/forums/thread/826308), [tauri-nspanel](https://github.com/ahkohd/tauri-nspanel) — LOW/MEDIUM для fullscreen на macOS
- [Wayland #183: позиционирование окон](https://gitlab.freedesktop.org/wayland/wayland/-/issues/183), [Mozilla: keep_above на Wayland](https://bugzilla.mozilla.org/show_bug.cgi?id=1921683) — MEDIUM
- Уровни окон macOS относительно Dock и строки меню, пределы Windows (UAC, блокировка, exclusive fullscreen) — из знаний о платформах, проверить вживую

---
*Stack research for: Trackly v1.6*
*Researched: 2026-12-25*
