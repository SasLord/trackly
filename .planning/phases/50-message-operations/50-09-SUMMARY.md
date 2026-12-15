---
phase: 50-message-operations
plan: 09
subsystem: chat-ui
tags: [edit, composer, editor, policy, gate]
requires: [50-04, 50-05, 50-07]
provides:
  - "editPolicy.ts: lastEditable, canSave, saveBlockReason, editActionForKey, shouldDropEdit"
  - "edit.svelte.ts: startEdit, saveEdit (im_edit), cancelEdit, чипы файлов правки"
  - "composerKeyAction: действия editLast (↑ в пустом поле) и cancelEdit (Esc в правке)"
  - "EditBar, режим правки в Composer, пункт меню «Изменить»"
affects: [50-19]
key-files:
  created:
    - packages/chat/src/policies/editPolicy.ts
    - packages/chat/src/stores/edit.svelte.ts
    - packages/chat/src/stores/editReserve.ts
    - packages/chat/src/components/EditBar.svelte
    - ui/scripts/check-chat-edit.mjs
    - ui/scripts/fixtures/chat-edit/cases.json
  modified:
    - packages/chat/src/components/Composer.svelte
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/editor/Editor.svelte
    - packages/chat/src/editor/AttachmentChips.svelte
    - packages/chat/src/editor/DropOverlay.svelte
    - packages/chat/src/policies/composerKeys.ts
    - packages/chat/src/stores/draftFiles.svelte.ts
    - packages/chat/src/stores/messages.svelte.ts
    - ui/package.json
key-decisions:
  - "Файлы, загруженные для правки, лежат в im_draft, но скрыты от чипов черновика через реестр editReserve; при отмене удаляются на сервере, вложения самого сообщения не трогаются"
  - "Стор правки грузит @trackly/attachments/api лениво (import()): лента сообщений импортирует edit.svelte статически, иначе пять гейтов без заглушки сетевого слоя падали на импорте svelte"
  - "Сброс правки при удалении сообщения стоит в dropDeletedReply (общий путь ingestLocal, дельты и reload), а не только в mergeAccepted"
  - "Кнопка «Сохранить изменения» нажимаема и при пустом тексте: клик показывает подсказку §9.8, а не молчит"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 09: Клиентская правка сообщения Summary

Автор правит своё сообщение в том же редакторе: ↑ в пустом поле или пункт «Изменить» открывает правку, Esc отменяет, самолётик заменяется галочкой «Сохранить изменения»; файлы правки ведутся отдельно от черновика беседы.

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. Политика, стор правки, гейт check-chat-edit | 15112c3f |
| 2. Composer в режиме правки, EditBar, пункт «Изменить» | de19daf2 |

## Что сделано

- **Политика** (`editPolicy.ts`): `lastEditable` пропускает чужие, удалённые, системные и неотправленные; `saveBlockReason` различает пустую правку (подсказка UI-SPEC §9.8) и недопустимую; `shouldDropEdit` для приходящего `deleted=true`.
- **Клавиши** (`composerKeys.ts`): ветки `editLast` и `cancelEdit` стоят после списка подсказок и не затрагивают прежние кейсы check-chat-send (Enter, IME, Shift+Enter).
- **Стор** (`edit.svelte.ts`): `saveEdit` собирает документ через `buildSendWire` (как при отправке), зовёт `im_edit`, вливает результат через `ingestLocal`; цитаты кэшированных ответов обновляет `requoteReplies` плана 05 (D-04). Ошибка: тост, режим остаётся. Выход пользователя сбрасывает правку.
- **Composer**: при входе в правку редактор получает тело сообщения, при выходе возвращается черновик беседы (в стор черновика во время правки ничего не пишется). Закрытие беседы отменяет правку и удаляет брошенные файлы.
- **Гейт** `check-chat-edit` (в `pnpm lint`): 15 мутантов, все обнаружены; сценарии E1..E7 исполняют настоящие политику, стор правки, draftFiles и messages.

## Проверки

- `node ui/scripts/check-chat-edit.mjs --selftest` и без аргумента: зелёные (15 мутантов красные).
- Смежные гейты check-chat-send, -messages, -pending, -realtime, -read-tracker, -draft-files, -drafts: зелёные.
- `pnpm --dir ui exec svelte-check`: 0 ошибок, 0 предупреждений (отдельно).
- `pnpm --dir ui lint`: зелёный целиком (115 гейтов, check-lint-selftest-wiring подтверждает подключение).
- Rust не менялся.

## Deviations from Plan

**1. [Rule 3 - Blocking] Ленивая загрузка сетевого слоя вложений.** После подключения `edit.svelte.ts` к `messages.svelte.ts` гейт check-chat-realtime упал (`Cannot find package 'svelte'` из transport): статический импорт `@trackly/attachments/api` тянул транспорт в гейты без его заглушки. Реестр резервирования вынесен в лёгкий `editReserve.ts`, API вложений грузится через `import()` внутри функций. `addEditFiles` стала асинхронной.

**2. Точка сброса при удалении.** Вместо `mergeAccepted` сброс вызывается из `dropDeletedReply`: этот путь общий для `ingestLocal`, дельты и reload окна. `grep cancelEdit` в messages.svelte.ts находит вызов.

**3. Подпись полосы.** Видимый текст EditBar «Изменение сообщения» (UI-SPEC §9.8), `aria-label` группы «Редактирование сообщения» (критерий плана). Кнопка сохранения: `title`/`aria-label` «Сохранить изменения» (UI-SPEC), в Composer есть подстрока «Сохранить».

**4. Критерий `grep -c "check-chat-edit.mjs" ui/package.json` >= 2.** Скрипт lint — одна строка, `grep -c` считает строки и даёт 1; в строке оба вызова (selftest и основной) есть, подключение подтверждает check-lint-selftest-wiring.

## Known Stubs

Нет. Пункты «Переслать», «Закрепить», «Информация» по-прежнему ждут обработчиков своих планов.

## Pending human verification

Живая проверка в приложении (UAT плана 19), svelte-check/eslint/build не ловят рантайм-ошибки рун:
- ↑ в пустом поле открывает правку последнего своего сообщения; в непустом поле стрелка работает как раньше; при открытом списке @/эмодзи стрелка выбирает пункт.
- Esc отменяет правку без вопросов; черновик нового сообщения при этом возвращается в поле.
- Пункт «Изменить» есть только у своего сообщения, запускает ту же правку.
- Галочка «Сохранить изменения»: пустой текст без файлов показывает подсказку «Сообщение не может быть пустым...» и не сохраняет.
- Убрать вложение и добавить новый файл (до 10), сохранить; при отмене добавленный файл не остаётся в черновике беседы.
- Цитата в ответах на это сообщение показывает новый текст у обоих участников; метка «изменено» появляется.
- Удаление сообщения с другой вкладки во время правки сбрасывает режим.
- Проверить в десктопе и в LAN-браузере (после `pnpm --dir ui build`).

## Threat Flags

Нет новой поверхности сверх threat_model (T-50-28 закрыт кодом и гейтом E6, T-50-29 принят).

## Self-Check: PASSED
