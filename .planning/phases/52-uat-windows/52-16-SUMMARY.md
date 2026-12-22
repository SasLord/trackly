---
phase: 52-uat-windows
plan: 16
subsystem: chat-moderation-ui
tags: [foreign-feed, isolated-store, island, delete-confirm, gate]
requires: [52-10, 52-13, 52-14, 52-37]
provides:
  - "ForeignFeed: полоса Trackly 40px и остров LkRoot с шапкой, лентой, панелью участников, «Информацией» и подтверждением удаления"
  - "foreignFeedStore: изолированный стор (items, догрузка вверх, «Обновить», удаление, «Информация»), clear() через registerClear"
  - "foreignFeedView: чистое отображение ChatModMessageDto в ImMessage, слияние страниц, markDeleted, удержание позиции"
  - "InvestigationTab монтирует ForeignFeed вместо заглушки плана 14"
  - "foreignFeedUi.open: скрытие вкладок Link и подвкладок Модерации; PageBody flush"
  - "check-chat-moderation: M15-M18 (46 мутантов в сумме)"
affects: [52-39]
key-files:
  created:
    - ui/src/features/link/moderation/ForeignFeed.svelte
    - ui/src/features/link/moderation/foreignFeedStore.svelte.ts
    - ui/src/features/link/moderation/foreignFeedView.ts
  modified:
    - ui/src/features/link/moderation/InvestigationTab.svelte
    - ui/src/features/link/moderation/ModerationTab.svelte
    - ui/src/features/link/LinkPage.svelte
    - ui/src/lib/components/PageBody.svelte
    - ui/scripts/check-chat-moderation.mjs
decisions:
  - "Удалённое сообщение (разрыв плана 10 и плана 13): поле deletedBody на сервере не появляется. Клиент кладёт bodyJson/bodyText как есть (там последний живой снимок), deleted/deletedAtUtc/deletedByAdmin переносит, deletedBody остаётся null. MessageGroup в foreign уже берёт тело из deletedBody, а при его отсутствии из bodyJson (план 10), поэтому содержимое показывается без правок сервера и общих компонентов. Закреплено в foreignFeedView и golden-фикстуре (M17: «Удалено автором», «Удалено администратором» читаются содержимым)."
  - "Метка «Чужая беседа» стоит в правом слоте шапки (actions) рядом с «Участники», а не сразу за названием: ConversationHeader общего пакета слота у названия не имеет, менять его ради метки не стали; положение сверить на стенде плана 30"
  - "Вкладки скрываются флагом foreignFeedUi.open, который ставит и снимает сама лента (mount/destroy): ModerationTab не перемонтируется, поэтому открытая беседа не теряется. PageBody получил необязательный flush (padding 0)"
  - "Тосты чужой ленты идут через pushToast Trackly (не через тост пакета чата): ни одного обращения к общим сторам и слоям чата"
  - "«Уже удалено» распознаётся по ошибке VALIDATION с полем message_id (так отвечает delete_message_as_admin_on): модалка закрывается без ошибки, лента перечитывается"
  - "Обработчик «История правок» (handlers.history) не передаётся: пункт в меню не показывается (запасной заслон), окно и chatmod_revisions добавит план 52-39"
metrics:
  tasks: 2
  completed: 2026-12-22
---

# Phase 52 Plan 16: открытая чужая лента Summary

Администратор в режиме расследования открывает чужую беседу из промежуточного экрана, читает её в острове ДС Link (изолированный стор, без общих сторов чата), обновляет без записи в журнал и удаляет чужое сообщение с подтверждением: оно остаётся на месте как «Удалено …».

## Commits

- 31f6e9c7: изолированный стор и чистое отображение (Task 1)
- 3ae36ff0: ForeignFeed, стыки, скрытие вкладок, гейт M15-M18 (Task 2)

## Что сделано

- **foreignFeedView.** `toImMessage` (isOwn=false, реакций и цитат нет, hasThumb у доступных картинок), `mergeOlder`, `mergeLatest` («Обновить» заменяет окно от первого сообщения страницы, стёртые навсегда исчезают), `markDeleted`, `keepPosition`, `toConversation` (readOnly, «В архиве», «Пользователь отключён»), `toForeignMembers`, `toMessageInfo`, `isAlreadyDeleted`, тексты §7/§8.
- **foreignFeedStore.** Фабрика `createForeignFeed()`: состояние, `open`, `loadOlder`, `refresh`, `deleteMessage`, `openInfo/closeInfo/retryInfo`, `clear`, `destroy`. Поколение `gen` отбрасывает ответы, пришедшие после очистки. 409 INVESTIGATION_OFF в любом вызове очищает стор.
- **ForeignFeed.** Полоса (К списку бесед, путь «Link · Модерация · Расследование», «Обновить» с loading), остров: ConversationHeader с меткой и кнопкой «Участники», PinnedBar (при наличии закрепа), лента из DayDivider/SystemRow/MessageGroup foreign, JumpButtons (только «↓»), ReadOnlyBar inspect, MembersPanel foreign, MessageInfoModal foreign, LkConfirm danger «Удалить сообщение?». Открывается у последних сообщений, подгрузка вверх с удержанием позиции, при «Обновить» у низа остаётся у низа. Esc не обрабатывается.
- **Стыки.** InvestigationTab передаёт `opened` из карточки (план 14) в ForeignFeed; при выключении режима прежний сброс вида. LinkPage и ModerationTab прячут вкладки, PageBody получил `flush`.
- **Гейт.** M15 (изоляция от общих сторов и оболочки, нет «Удалить навсегда», нет Esc), M16 (clear обнуляет items, registerClear, 409 очищает, один вызов messageDelete), M17 (golden-фикстура foreign-feed.json через настоящий foreignFeedView), M18 (подтверждение, foreign на компонентах, скрытие вкладок, ветка opened). 14 новых мутантов, selftest 46/46.

## Deviations from Plan

**1. [Rule 3 - блокировка] Правки вне перечня файлов.** `LinkPage.svelte`, `ModerationTab.svelte`, `PageBody.svelte`: без них нельзя выполнить «вкладки обоих уровней скрыты, PageBody без полей» (truth плана). Остальные check-*.mjs (с selftest) прогнаны, красных нет.

**2. Заголовок «Удалить сообщение?»** записан литералом в ForeignFeed.svelte (критерий приёмки считает его в этом файле), текст и подпись кнопки лежат в foreignFeedView.

**3. Расположение метки «Чужая беседа»** (см. decisions): правый слот шапки вместо места у названия.

## Known Stubs

Нет заглушек. Данных, которых сервер пока не отдаёт, в ленте нет, а не подменено: `ChatModMessageDto` не содержит цитаты, реакций и закрепа (зафиксировано в плане 11). Поэтому PinnedBar не показывается (`pinnedMessage = null`), цитат-переходов и чипов реакций в чужой ленте пока нет. Обработчики `jump` и ветка PinnedBar уже подключены, заработают, когда DTO расширят.

## Deferred Issues

- Живая проверка не проводилась (авто-режим, стенд плана 30): рантайм рун, облик полосы и острова, позиция метки в шапке, удержание позиции при подгрузке и «Обновить», фокус на «Отмена» в LkConfirm, прокрутка при догрузке картинок, скрытие вкладок при открытии и возврат фокуса на ссылку беседы.
- Не охвачено планом: закрытие ленты, меню и модалок при on→off (в 52-39; пока лента закрывается через сброс вида в InvestigationTab, а стор очищается registerClear).
- `pnpm --dir ui lint` целиком не запускался (правило фазы): eslint и prettier по изменённым файлам, весь цикл `ui/scripts/check-*.mjs` (боевой и selftest) без FAIL, svelte-check 0/0, check-privacy PASS.

## Auto-approved checkpoints

Нет.

## Threat Flags

Нет новой поверхности: T-52-16-01 (registerClear + M16), T-52-16-02 (отдельный стор + M15), T-52-16-03 (чужой текст рисует DocView, `{@html}` в ленте нет, M15 и check-chat-render-safety зелёные).

## Self-Check: PASSED

- ForeignFeed.svelte, foreignFeedStore.svelte.ts, foreignFeedView.ts на месте; коммиты 31f6e9c7 и 3ae36ff0 в истории.
- `chat/stores` в moderation/ - 0 вхождений; «ChatShell»/«Feed.svelte» в ForeignFeed - 0; «Удалить сообщение?» - 1; «Создатель», `{@html}`, `<select` - 0.
