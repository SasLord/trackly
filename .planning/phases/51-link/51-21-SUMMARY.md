---
phase: 51-link
plan: 21
subsystem: ui-chat
tags: [notifications, browser, notification-api, svelte, tab-title]
requires: [51-07, 51-14, 51-15, 51-18, 51-19]
provides:
  - notifyBrowser.ts: tabTitle, browserNotifyAllowed, browserEnv (чистые решения заголовка и допуска к Notification API)
  - chatNotify.svelte.ts: браузерный мост уведомителя (тост острова, заголовок вкладки, Notification API, звук)
  - гейт check-chat-browser-notify (B1-B10, 10 мутантов) в pnpm lint
affects: [51-22]
key-files:
  created:
    - packages/chat/src/policies/notifyBrowser.ts
    - ui/src/features/chat/chatNotify.svelte.ts
    - ui/scripts/check-chat-browser-notify.mjs
  modified:
    - ui/src/features/chat/chatBadge.svelte.ts
    - ui/src/features/chat/ChatScreen.svelte
    - ui/src/main.ts
    - ui/package.json
    - ui/scripts/check-chat-realtime.mjs
key-decisions:
  - "Мост передаёт уведомителю enabled=true и kind='system' принудительно: решение «показывать ли» принимают приёмники по актуальной prefs.notifEnabled (звук догонки играет позже решения); без этого перестановка проверки была бы недостижимой для гейта"
  - "Фокус = appHasFocus() (document.hasFocus()), не document.hidden; уведомление браузера только при isSecureContext, разрешении granted и вкладке без фокуса"
  - "Клик по уведомлению: requestOpenConversation + registerOpenHandler — отложенная просьба забирается ChatScreen при монтировании, затем shell.openById (из плана 51-20)"
  - "Заголовок вкладки считает число бесед (unreadTotal), потолок 99+, база берётся из document.title при запуске, не хардкодится"
requirements-completed: []
duration: ~1h
completed: 2026-12-17
---

# Phase 51 Plan 21: Браузерные уведомления чата Trackly Summary

Браузерный Trackly уведомляет теми же правилами, что и Link: тосты острова, число бесед «(3) Trackly» в заголовке вкладки, Notification API только по HTTPS/localhost при выданном разрешении, звук по серверной настройке.

## Коммиты

- 191b7278 notifyBrowser (Task 1)
- c363e8c4 мост, запуск из chatBadge, тосты в ChatScreen, звуки в main.ts (Task 2)
- 4a08c593 гейт check-chat-browser-notify + подключение в lint (Task 3)
- c7970f49 фикс стенда check-chat-realtime (см. отклонения)

## Что сделано

- `startChatBadge` запускает `startBrowserNotify` (тот же refcount, те же условия: не Tauri, пользователь авторизован), `stopChatBadge` останавливает.
- `ChatScreen` монтирует `NotifyToastHost` с состоянием моста и регистрирует открытие беседы (`openById`).
- `main.ts`: `setSoundUrls` с message.wav / mention.wav через `?url`; отказ воспроизведения без жеста глотается плеером.

## Гейт check-chat-browser-notify

Исполняет настоящие модули через _rune-harness. B3 доказывает hasFocus вместо hidden; B6 - ни одного Notification по HTTP; B8 - отключённые уведомления. Мутации: hidden вместо hasFocus, снятие secure/permission/focus, снятие допуска в мосте, перестановка проверки notifEnabled после вызова звука, снятие проверок у системного уведомления и тоста, потеря возврата заголовка. Все 10 красные. Результаты: Node 24 и Node 20.11.0 (nvm) - `--selftest` и боевой прогон зелёные; check-lint-selftest-wiring (124 гейта) и check-gate-coverage зелёные.

## Проверки

- svelte-check: 0 ошибок, 0 предупреждений; `pnpm --dir ui build` зелёный.
- Полный `pnpm --dir ui lint`: exit 0.

## Deviations from Plan

**1. [Rule 3 - Blocking] Стенд check-chat-realtime падал с ERR_MODULE_NOT_FOUND**
- **Найдено:** при полном lint после Task 2.
- **Причина:** гейт импортирует настоящий chatBadge.svelte.ts, который теперь тянет chatNotify (apiCall, systemNotify) и далее настоящий transport.svelte.ts.
- **Исправление:** добавлены заглушки `@trackly/transport/client` и `$lib/platform/systemNotify` в STUBS гейта; selftest 14/14 красных мутантов, check-chat-section и check-employee-tabs зелёные.
- **Коммит:** c7970f49

**2. [Решение] notifier получает enabled=true** (см. key-decisions): поведение для пользователя то же (при выключенных уведомлениях тишина, число в заголовке остаётся).

## Known Stubs

Нет.

## Не проверено

Живое поведение в браузере (запрос разрешения по первому щелчку, реальное уведомление ОС, звук в WKWebView/Chrome) не проверялось: харнесс не заменяет живую проверку. Для плана 51-22/UAT: открыть Trackly по HTTPS/localhost, дать разрешение, переключиться в другое приложение, прислать сообщение с другого пользователя.

## Threat Flags

Новых поверхностей нет: Notification API закрыт гейтом isSecureContext + granted (T-51-21-01), тексты тоста рисует NotifyCard интерполяцией (T-51-21-02).

## Self-Check: PASSED
