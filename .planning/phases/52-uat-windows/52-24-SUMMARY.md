---
phase: 52-uat-windows
plan: 24
subsystem: chat-client-debt
tags: [svelte, chat, d-18, c-in-02, c-in-03, s-in-04, cht-11]
requires: [52-10, 52-22]
provides:
  - "MessageGroup копирует через render/copyText (запасной execCommand для http в LAN)"
  - "forwardFailReason: русская причина отказа пересылки, неизвестный код - общий текст"
  - "unreadEmptyText: у вышедшего «Нет данных: вы больше не участник комнаты.»"
  - "Поиск: пустая страница с hasMore=true не объявляется «Ничего не найдено»"
  - "Гейты I6, MS9, MS10, M5, F8, S6 с мутантами"
affects: [52-29, 52-36]
key-files:
  modified:
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/components/ForwardModal.svelte
    - packages/chat/src/components/MessageInfoModal.svelte
    - packages/chat/src/components/MessageSearchResults.svelte
    - packages/chat/src/components/SidebarPanel.svelte
    - packages/chat/src/policies/forwardPolicy.ts
    - packages/chat/src/policies/infoPolicy.ts
    - ui/src/routes.ts
    - ui/scripts/check-chat-menu.mjs
    - ui/scripts/check-chat-forward.mjs
    - ui/scripts/check-chat-info.mjs
    - ui/scripts/check-chat-search.mjs
    - ui/scripts/check-chat-section.mjs
requirements-completed: []
metrics:
  tasks: 3
  completed: 2026-12-22
---

# Phase 52 Plan 24: клиентский долг чата Summary

Клиентская часть D-18: копирование по http, русские причины отказа пересылки, текст для вышедшего в «Информации», поиск при упоре сервера в потолок скана, гард '/chat'. Требований план не закрывает (requirements-completed пуст).

## Коммиты

- 226d5780: C-IN-02, C-IN-03 (Task 1)
- 66bc4d2b: «Все прочитали» у вышедшего, S-IN-04 клиент, висящий результат (Task 2)
- 3215ed9e: гард '/chat' (Task 3)

## Что сделано

- **C-IN-02.** `MessageGroup` вызывает `copyText` из `render/copyText.ts`; хост запасного textarea - элемент меню либо `.lk-root`. Тост «Не удалось скопировать текст» только если не вышло и запасной путь. Гейт M5 (мутант: прямой navigator.clipboard).
- **C-IN-03.** `forwardFailReason` в `forwardPolicy.ts`: известные причины сервера и коды переводятся, всё прочее - «Не удалось переслать. Повторите.». `ForwardModal` берёт текст только из политики. Гейт F8 (два мутанта).
- **«Все прочитали» у вышедшего.** `unreadEmptyText(info)` в `infoPolicy.ts`; модалка показывает 14px `--lk-text-2` текст при `frozen`. Гейт I6 (два мутанта).
- **S-IN-04 клиент.** Стор принимал `hasMore` как есть, но при пустой странице с `hasMore=true` компонент и сайдбар писали «Ничего не найдено». Теперь `empty`/`nothing` исключают `hasMore`, а `MessageSearchResults` показывает пояснение «Совпадений в недавней переписке нет... Введите три знака и больше». Гейт MS9.
- **Висящий результат поиска: НЕ ВОСПРОИЗВЕДЕНО.** Кейс MS10 (после `jumpToMessage` открывается другая беседа) зелёный до любой правки: `closeConversation` -> `clear()` обнуляет `focusReq`. Кейс оставлен как защита, мутант (снятие `focusReq = null`) красный. Сброс самого списка результатов при смене беседы сознательно НЕ добавлен: после клика по результату беседа открывается, и список исчез бы вместе с запросом в поле ввода.
- **CHT-11 остаток.** Набор персонала (`routes`, его получает десктоп) уже имел `isTauri ? NotFound : ChatScreen`; гейт S6 теперь закрепляет отсутствие безусловной регистрации (мутант красный). `employeeRoutes['/chat']` оставлен без гарда: набор выбирается по роли employee в браузере, десктоп действует от системного администратора; гейт `check-employee-routes` требует вид `'ключ': Идентификатор`, комментарий о недостижимости добавлен в `routes.ts`.

## Отклонения от плана

- **[Rule 3]** План предлагал гард в `routes.ts` для сотрудника; он ломает `check-employee-routes` (R1), вне списка файлов плана. Выбран вариант «подтверждён недостижимым с комментарием».
- **Пустая страница + hasMore: кнопки «Показать ещё» нет.** У пустой страницы нет курсора `beforeId`: повторный запрос дал бы тот же скан. Вместо мёртвой кнопки - пояснение. Для непустой страницы «Показать ещё» при `hasMore` доступна и покрыта MS9. Решение по серверному курсору - за отдельным планом, если понадобится.

## Проверки

- `check-chat-menu`, `-forward`, `-info`, `-search`, `-section`, `check-employee-routes`, `check-employee-api`: selftest + прогон зелёные.
- Полный цикл `ui/scripts/check-*.mjs` (selftest + прогон): ни одного падения.
- `svelte-check`: 0 ошибок, 0 предупреждений; eslint (ui, `_eslint-workspaces`, scripts, routes.ts) и prettier по изменённым файлам чисто; privacy PASS при каждом коммите.
- Полный `pnpm --dir ui lint` и `link-ui` не гонялись (правила фазы: >10 минут, прогоняет оркестратор).

## Не проверено вживую

Вид модалки «Информация», пояснения поиска и копирование по http в LAN-браузере наблюдать в приложении не удалось (UNVERIFIED, отдаётся живой проверке 52-36). Чекпоинтов не было.

## Known Stubs

Нет.

## Self-Check: PASSED

Коммиты 226d5780, 66bc4d2b, 3215ed9e присутствуют; изменённые файлы на месте.
