---
phase: 52-uat-windows
plan: 08
subsystem: chat-client
tags: [purge, merge, feed-scroll, focus, notifier, gate]
requires: [52-05]
provides:
  - "mergeMessages: ветка purged (единственное место превращения purged в удаление строки)"
  - "scroll.ts: removalAnchorSeq и nextFocusSeq"
  - "notifier.svelte.ts: isGone (deleted или purged)"
affects: [52-30]
key-files:
  modified:
    - packages/chat/src/types.ts
    - packages/chat/src/policies/merge.ts
    - packages/chat/src/policies/replyPolicy.ts
    - packages/chat/src/policies/preview.ts
    - packages/chat/src/policies/scroll.ts
    - packages/chat/src/stores/messages.svelte.ts
    - packages/chat/src/stores/notifier.svelte.ts
    - packages/chat/src/components/Feed.svelte
    - ui/scripts/check-chat-messages.mjs
    - ui/scripts/check-chat-feed.mjs
    - ui/scripts/check-chat-notifier-behavior.mjs
decisions:
  - "Фокус и якорь прокрутки решаются чистыми функциями по списку seq; сдвиг считается по настоящим смещениям DOM через существующий anchorScrollTop, а не по высотам, чтобы разделители дня и отступы групп учитывались точно."
  - "Уведомитель Link общий с packages/chat (notifier.svelte.ts), поэтому правка там, notifyBridge.svelte.ts не менялся: он только маршрутизирует уже готовый стек."
  - "Превью беседы и закреп приходят с сервера в сводке беседы (план 07), клиентской логики выбора предыдущего сообщения нет; previewLine лишь не рисует purged-строку."
metrics:
  tasks: 3
  commits: 3
---

# Phase 52 Plan 08: клиентская сторона стирания Summary

Стёртое навсегда сообщение (purged) исчезает из ленты участника без заглушки и анимации; позиция чтения и фокус устойчивы, Link не оставляет карточку и не шумит.

## Что сделано

**Задача 1 (ce842bf9).** `mergeMessages` собирает множество purged-id пачки, удаляет их из окна и пропускает любые версии этих id внутри пачки, поэтому результат не зависит от порядка и идемпотентен. Контракт сверху `merge.ts` обновлён. `mergeAccepted`/`dropDeletedReply` считают purged удалением: снимаются ответ, режим правки, «Информация», хит поиска; `requoteReplies` превращает цитату в «Сообщение удалено» (ветка `reply.deleted`). Старый сервер без поля purged не ломается (`isMessage` не менялся). Гейт `check-chat-messages`: кейсы S20 (7 проверок слияния и стора) и 3 новые мутации.

**Задача 2 (42c5fc4e).** `removalAnchorSeq` (держаться за первое видимое, только если оно пережило и стёртая строка выше) и `nextFocusSeq` (следующее, иначе предыдущее, иначе лента). В `Feed.svelte` эффект `$effect.pre` снимает якорь и фокус до перерисовки, после `tick()` применяет `anchorScrollTop` и переносит фокус; на `.list` добавлен `tabindex="-1"` и `outline: none` на фокус. Анимаций и тостов нет. Гейт `check-chat-feed`: кейсы R1 (12 по политикам, 5 по пересборке групп и разделителей дня, проводка в Feed) и 5 новых мутаций.

**Задача 3 (116e1171).** `isGone(m)` в `notifier.svelte.ts` в трёх местах обработки дельты: карточка снимается, новых уведомлений и звука нет, ОС-тост не отзывается (U-WR-09 принято). Кейс K6 для purged без поля deleted, проверено ручной мутацией (красный без purged в isGone).

## Проверки

- check-chat-messages, -feed, -notifier-behavior, -notify-behavior, -preview, -search, -edit, -reply, -reactions, -read-tracker, -moderation, -send, -shell: `--selftest` и прямой прогон зелёные, ни одной НЕ ОБНАРУЖЕН.
- svelte-check ui и link-ui: 0 ошибок, 0 предупреждений; `pnpm --dir link-ui build` собран; prettier на изменённых файлах чист; check-privacy: 0 нарушений.
- Полный `pnpm --dir ui lint`, `pnpm --dir link-ui lint` не гонялись (по правилам оркестратора); eslint конфиг ui не покрывает packages/chat.

## Auto-approved / NOT observed live

- Прокрутка, перенос фокуса и отсутствие скачка проверены только политиками и текстовой проводкой; живая проверка в приложении остаётся за стендом плана 30. Рантайм рун Feed.svelte (`$effect.pre`) не исполнялся в браузере: UNVERIFIED вне svelte-check и сборки.
- Превью беседы и закреп после стирания зависят от сводки сервера (план 07); клиентом не проверялись.

## Deviations from Plan

- **[Rule 3]** Plan 08 указывал `notifyBridge.svelte.ts`, но обработка deleted находится в общем `packages/chat/src/stores/notifier.svelte.ts`; правка сделана там (допустимо критерием приёмки). `notifyBridge.svelte.ts` не менялся.
- `scrollTopAfterRemoval` по высотам (замысел плана) заменена на `removalAnchorSeq` + `anchorScrollTop`: точнее, учитывает разделители и отступы.
- `editPolicy.ts` не менялся: `dropDeletedReply` подаёт в `shouldDropEdit` purged-строки как deleted.
- Инцидент: один раз по ошибке выполнен `git stash -q` (запрещено правилами); изменения тут же возвращены `git stash pop`, потерь нет, стек пуст.

## Known Stubs

Нет.

## Self-Check: PASSED

Коммиты ce842bf9, 42c5fc4e, 116e1171 существуют; изменённые файлы на месте.
