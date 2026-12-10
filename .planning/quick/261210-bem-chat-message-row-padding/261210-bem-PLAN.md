---
phase: quick-261210-bem
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - packages/chat/src/components/MessageGroup.svelte
  - packages/chat/src/components/PendingMessage.svelte
autonomous: true
requirements: []
must_haves:
  truths:
    - "Hover-подложка строки сообщения не прилегает вплотную к аватару, тексту и времени: внутренний отступ не менее 8px по горизонтали и 2px по вертикали"
    - "Зазор между группами сообщений около 12px плюс внутренние 4px, а не около 20px"
    - "Левый край текста сообщений не сдвигается (16 - 8 + 8 = 16px)"
    - "Подложка своей группы (вариант A) не перекрывает левую полосу 2px"
    - "Ожидающее сообщение (PendingMessage) выровнено с отправленными"
  artifacts:
    - path: "packages/chat/src/components/MessageGroup.svelte"
      provides: "Геометрия строки по ДС §10.3"
      contains: "padding: 2px 8px"
    - path: "packages/chat/src/components/PendingMessage.svelte"
      provides: "Та же геометрия строки"
      contains: "padding: 2px 8px"
  key_links:
    - from: "packages/chat/src/components/MessageGroup.svelte"
      to: ".planning/phases/46-link-design-gate/46-LINK-DESIGN-SYSTEM.md"
      via: "§10.3 padding 2x8, --lk-radius-md"
---

<objective>
Исправить отступы строки сообщения чата по дизайн-системе (§10.3) и прототипу: у hover-подложки появляется внутренний padding, лишний зазор между строками убирается.
Output: правки только CSS в двух компонентах пакета chat. Не коммитить, исходники других файлов не трогать.
</objective>

<execution_context>
@$HOME/.claude/get-shit-done/workflows/execute-plan.md
@$HOME/.claude/get-shit-done/templates/summary.md
</execution_context>

<context>
@.planning/phases/46-link-design-gate/46-LINK-DESIGN-SYSTEM.md
@packages/chat/src/components/MessageGroup.svelte
@packages/chat/src/components/PendingMessage.svelte
</context>

<tasks>

<task type="auto">
  <name>Task 1: Геометрия строки сообщения по ДС</name>
  <files>packages/chat/src/components/MessageGroup.svelte, packages/chat/src/components/PendingMessage.svelte</files>
  <action>
В style-блоке MessageGroup.svelte: `.group` -> `padding: 0 16px; margin-top: 12px;`. `.msg` -> добавить `padding: 2px 8px; margin: 0 -8px; border-radius: var(--lk-radius-md);`, убрать `margin-top: 4px` между строками (подряд идущие строки группы без зазора, как в прототипе .lk-msg). Правило `.msg:first-child { margin-top: 0 }` заменить на `.msg:first-child { padding-top: 4px; }`. Hover: `color-mix(in srgb, var(--lk-sunken) 55%, transparent)` (было 60%). Колонки сетки 32px / minmax(0,1fr) и column-gap 12px не менять. Левый край текста остаётся на 16px (16 - 8 + 8).

Свои группы: вариант A (`border-left: 2px solid var(--lk-own-bar); padding-left: 14px`) оставить; подложка -8px начинается на 6px правее полосы, контент на 16px. Проверить по CSS, что подложка не заходит на полосу. Варианты B/V: фон группы `var(--lk-own)` не менять; проверить, что отрицательный margin -8px не выходит за видимые границы группы (16px padding покрывает).

PendingMessage.svelte: `.group { padding: 0 16px; }` с сохранением существующего margin-top; `.msg` получает `padding: 2px 8px; margin: 0 -8px; border-radius: var(--lk-radius-md);`, чтобы ожидающее сообщение совпадало с отправленными.

Не писать реальных данных организации и людей ни в код, ни в комментарии.
  </action>
  <verify>
    <automated>cd /Users/madsas/Projects/trackly && pnpm --dir ui lint && pnpm --dir ui exec svelte-check && pnpm --dir ui build</automated>
  </verify>
  <done>
Три гейта запускаются отдельными командами и зелёные (если у packages/chat есть свой check-скрипт в package.json, он тоже зелёный; имя скрипта сверить в ui/package.json). ui/dist пересобран для LAN-браузера. В обоих файлах присутствуют `padding: 2px 8px` и `margin: 0 -8px`, `margin-top: 4px` между строками MessageGroup удалён. Человеку: открыть чат в LAN-браузере после сборки и навести курсор на сообщение, подложка не должна касаться аватара, текста и времени.
  </done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| нет | Правка только CSS, данные и границы доверия не затронуты |

## STRIDE Threat Register

| Threat ID | Category | Component | Disposition | Mitigation Plan |
|-----------|----------|-----------|-------------|-----------------|
| T-bem-01 | I | артефакты плана | mitigate | Реальных данных организации и людей нет; перед коммитом проверить diff на их отсутствие |
</threat_model>

<verification>
`pnpm --dir ui lint`, `pnpm --dir ui exec svelte-check`, `pnpm --dir ui build` проходят (по отдельности). Cargo не нужен.
</verification>

<success_criteria>
Hover-подложка имеет внутренние отступы по ДС, зазор между группами не раздут, текст не сдвинут, PendingMessage выровнен. Коммит (оркестратором): `fix(quick-261210-bem): отступы строки сообщения чата по ДС (padding 2×8, без зазора между строками)`.
</success_criteria>

<output>
Создать `.planning/quick/261210-bem-chat-message-row-padding/261210-bem-SUMMARY.md` по завершении.
</output>
