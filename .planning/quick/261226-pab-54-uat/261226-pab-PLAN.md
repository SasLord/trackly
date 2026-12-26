---
phase: quick-261226-pab
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - packages/chat/src/policies/placeholder.ts
  - packages/chat/src/editor/Editor.svelte
  - ui/scripts/check-chat-table.mjs
  - packages/chat/src/render/TableView.svelte
  - .planning/phases/54-editor-tables/54-UI-SPEC.md
autonomous: true
requirements: [RTE-10, RTE-15]

must_haves:
  truths:
    - "В пустом поле после выбора маркированного или нумерованного списка, цитаты, блока кода или вставки таблицы плейсхолдер «Написать в …» исчезает"
    - "Плейсхолдер виден только тогда, когда документ состоит из одного пустого абзаца"
    - "Отправка и клавиши (Enter, стрелка вверх, Esc) работают как раньше: они смотрят на ed.isEmpty"
    - "Таблица в сообщении занимает до всей ширины ленты; прокрутка вбок появляется только когда таблица шире ленты"
    - "Слово или IP-адрес, помещающийся в максимальную ширину ячейки, не разрывается посередине ни в сообщении, ни в поле ввода"
  artifacts:
    - path: "packages/chat/src/policies/placeholder.ts"
      provides: "Чистая функция showPlaceholder(doc)"
      exports: ["showPlaceholder"]
    - path: "ui/scripts/check-chat-table.mjs"
      provides: "Проверка правила плейсхолдера и его подключения, с мутантами"
      contains: "placeholder-impl"
    - path: "packages/chat/src/render/TableView.svelte"
      provides: "Обёртка на ширину ленты, перенос break-word"
      contains: "overflow-wrap: break-word"
  key_links:
    - from: "packages/chat/src/editor/Editor.svelte"
      to: "packages/chat/src/policies/placeholder.ts"
      via: "присваивание empty в publish()"
      pattern: "empty = showPlaceholder\\("
---

<objective>
Исправить два дефекта живой UAT Фазы 54 (Windows, Link 0.0.15):
1. Плейсхолдер редактора остаётся поверх пустого списка, цитаты, блока кода или таблицы: `empty` берётся из `ed.isEmpty`, а TipTap считает пустым любой документ без текста.
2. Таблица из Excel в сообщении остаётся узкой в развёрнутом окне (потолок 760px), столбцы сжимаются, IP-адреса рвутся посередине (`overflow-wrap: anywhere`).

Output: новый `policies/placeholder.ts`, правки `Editor.svelte` и `TableView.svelte`, расширенный гейт `check-chat-table.mjs`, уточнение 54-UI-SPEC.
</objective>

<context>
@./CLAUDE.md
@packages/chat/src/editor/Editor.svelte
@packages/chat/src/render/TableView.svelte
@ui/scripts/check-chat-table.mjs

Приватность: репозиторий публичный. Из скриншота пользователя ничего не переносить; в фикстурах только вымышленные значения («Иванов И.И.», 10.0.0.1).
</context>

<tasks>

<task type="auto" tdd="true">
  <name>Task 1: Плейсхолдер только в пустом абзаце, с гейтом</name>
  <files>packages/chat/src/policies/placeholder.ts, packages/chat/src/editor/Editor.svelte, ui/scripts/check-chat-table.mjs</files>
  <behavior>
    - документ из одного пустого абзаца: true
    - пустой bulletList, orderedList, blockquote, codeBlock: false (получать настоящими командами редактора из пустого абзаца)
    - пустая таблица, вставленная insertChatTable: false
    - абзац с текстом: false
    - два пустых абзаца: false
  </behavior>
  <action>
Сначала в check-chat-table.mjs (там уже поднимается настоящий редактор со всей схемой) добавить падающую проверку checkPlaceholder, затем реализацию.

placeholder.ts: чистая функция showPlaceholder(doc), без импортов; параметр типизировать структурно (childCount, firstChild с type.name и content.size). Возвращает true только когда childCount равен 1, первый ребёнок — paragraph и его content.size равен 0. Короткий комментарий по-русски: почему не isEmpty.

Editor.svelte: импортировать showPlaceholder и заменить в publish() только присваивание переменной empty на вызов от ed.state.doc. Имя переменной empty и блок шаблона с `{#if empty}` не менять ни на символ (на этот текст опирается якорь мутанта в check-chat-markup.mjs). Поля empty в onState и fieldEmpty в handleKeyDown оставить на ed.isEmpty.

Гейт: подключить модуль так же, как tableMenu (override и флаг --placeholder-impl=, постановка в очередь loadModules, импорт в возвращаемый объект), добавить --editor-src= (по умолчанию Editor.svelte) с проверкой по исходнику, что empty присваивается из showPlaceholder(ed.state.doc). Вызвать checkPlaceholder из main, дописать пункт в шапку-комментарий и список флагов, поправить строку PASS. В MUTANTS и targets selftest добавить мутантов: (а) в placeholder.ts снято условие на тип paragraph; (б) снято условие на content.size; (в) снято условие на childCount; (г) в копии Editor.svelte присваивание возвращено к ed.isEmpty. Каждый якорь обязан встречаться в исходнике ровно один раз (selftest это проверяет); выбирать многосимвольные уникальные фрагменты и убедиться, что каждый мутант краснит именно свою проверку.
  </action>
  <verify>
    <automated>cd /Users/madsas/Projects/trackly && node ui/scripts/check-chat-table.mjs --selftest && node ui/scripts/check-chat-table.mjs && node ui/scripts/check-chat-markup.mjs --selftest && node ui/scripts/check-chat-markup.mjs && source ~/.nvm/nvm.sh && nvm exec 20.11.0 node ui/scripts/check-chat-table.mjs --selftest && nvm exec 20.11.0 node ui/scripts/check-chat-table.mjs</automated>
  </verify>
  <done>Гейт и его selftest зелёные на текущем Node и на 20.11; все четыре новых мутанта краснят гейт; check-chat-markup зелёный без правок.</done>
</task>

<task type="auto">
  <name>Task 2: Таблица на ширину ленты и перенос по словам</name>
  <files>packages/chat/src/render/TableView.svelte, packages/chat/src/editor/Editor.svelte, .planning/phases/54-editor-tables/54-UI-SPEC.md</files>
  <action>
TableView.svelte: у .wrap заменить max-width на 100% (ширина ленты); у th/td заменить overflow-wrap anywhere на break-word (слова не рвутся, пока помещаются в .cell 304px; более длинный токен по-прежнему переносится). Минимум 80 / максимум 320 у ячеек и правила .cell не трогать; overflow-x: auto и логику фокуса прокручиваемой обёртки не трогать (D-14 сохраняется). Обновить CSS-комментарий над .wrap: прокрутка вбок только когда таблица шире ленты.

Editor.svelte, только стили th/td таблицы в поле (паритет «ровно как в поле», UI-SPEC §5.1): overflow-wrap break-word и word-break normal. Второе нужно, потому что ячейки наследуют word-break: break-word от .ProseMirror, а он сжимает минимальную ширину столбца так же, как anywhere. Правило самого .ProseMirror для обычного текста не менять.

54-UI-SPEC.md: в §2.1 (строка «Ячейка») перенос `overflow-wrap: break-word`; в §5.1 (пункт про обёртку) убрать потолок 760px для таблицы — ширина не больше ленты, прокрутка вбок только когда таблица шире неё. Рядом пометить: уточнение формулировки D-14 по живой UAT 2026-12-26 (quick 261226-pab), само решение D-14 (прокрутка внутри обёртки) не меняется. Потолок 760px для обычного текста в других документах не менять.
  </action>
  <verify>
    <automated>cd /Users/madsas/Projects/trackly && pnpm --dir ui lint && pnpm --dir ui exec svelte-check --tsconfig ./tsconfig.json --threshold error && pnpm --dir link-ui lint && pnpm --dir link-ui svelte-check && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256</automated>
    <human-check>В развёрнутом окне Link вставить из Excel таблицу с несколькими столбцами и IP-адресами (вымышленные, например 10.0.0.1): в поле и в сообщении адреса не разорваны, таблица в сообщении использует ширину ленты, прокрутка вбок только у таблицы шире ленты. В пустом поле выбрать список, цитату, код, таблицу: плейсхолдера нет.</human-check>
  </verify>
  <done>Все команды зелёные, оба svelte-check дают 0 ошибок и 0 предупреждений; в TableView нет 760px и anywhere; UI-SPEC соответствует коду.</done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| документ сообщения → DOM | содержимое ячеек от другого пользователя; разметка не меняется, только CSS |

## STRIDE Threat Register

| Threat ID | Category | Component | Disposition | Mitigation Plan |
|-----------|----------|-----------|-------------|-----------------|
| T-261226-01 | Denial of Service (вёрстка) | TableView.svelte | mitigate | сохранить overflow-x: auto у .wrap, .cell max-width 304px и break-word для длинных токенов: сообщение не растягивает ленту |
| T-261226-02 | Information Disclosure | фикстуры и .planning | mitigate | только вымышленные значения; check-privacy.mjs в verify |
</threat_model>

<verification>
Команды из verify обеих задач, каждая отдельно: ui lint, ui svelte-check, link-ui lint, link-ui svelte-check, check-chat-table (и selftest, также на Node 20.11), check-privacy. Изменений cargo нет.
</verification>

<success_criteria>
Плейсхолдер виден только в пустом абзаце; таблица в сообщении занимает ширину ленты и не рвёт слова, помещающиеся в ячейку; все гейты зелёные.
</success_criteria>

<output>
Создать `.planning/quick/261226-pab-54-uat/261226-pab-SUMMARY.md` по завершении. В SUMMARY отметить, что визуальная проверка на Windows (human-check) не проводилась исполнителем.
</output>
