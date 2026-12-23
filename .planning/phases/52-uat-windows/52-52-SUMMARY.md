---
phase: 52-uat-windows
plan: 52
subsystem: chat-moderation
tags: [trackly-link, chat, notifications, gates, d-25]
requires:
  - phase: 52-uat-windows (план 52-46)
    provides: "экран «Модерация», скрытый ChatView, openOwnConversation"
provides:
  - "ChatShell: необязательные externalToasts, chatHidden, onreveal (ui/ их не передаёт)"
  - "setReadHidden(hidden) в readTracker: скрытый чат равен окну в фоне"
  - "Feed: замеры скрытой ленты игнорируются, после показа позиция восстанавливается"
  - "moderationScreenOpen() в moderation.svelte.ts"
  - "гейты LM16, LM17, LM19, LM20 и кейс T16"
affects: ["52-47", "52-48", "52-49", "52-35"]
key-files:
  modified:
    - packages/chat/src/components/ChatShell.svelte
    - packages/chat/src/components/Feed.svelte
    - packages/chat/src/stores/readTracker.svelte.ts
    - link-ui/src/App.svelte
    - link-ui/src/components/ChatView.svelte
    - link-ui/src/lib/moderation.svelte.ts
    - link-ui/src/lib/notifyBridge.svelte.ts
    - link-ui/scripts/check-link-moderation.mjs
    - ui/scripts/check-chat-read-tracker.mjs
key-decisions:
  - "Обе стопки (ChatToastHost и NotifyToastHost) монтирует App после </main>: ChatView целиком внутри скрытого узла"
  - "Прочтение при скрытом чате выключается флагом в readTracker, а не остановкой отслеживания: события фокуса окна его не перебивают, разделитель ведёт себя как после фона"
  - "Позицию ленты держит сам Feed по нулевой высоте, без нового пропа"
requirements-completed: []
metrics:
  tasks: 2
  completed: 2026-12-23
---

# Phase 52 Plan 52: скрытый чат и «Модерация» (D-25) Summary

Пока открыт экран «Модерация», тосты и уведомления Link видны, скрытая беседа не считается
открытой и не отмечается прочитанной, а нажатие на уведомление возвращает в чат.

Статусы ADM-03..06 не меняются: их ставит план 52-36. Приложение не запускалось, живой проверки
не было (B-36 плана 52-35).

## Коммиты

| Задача | Коммит | Содержимое |
|--------|--------|------------|
| 1 | c9e9a22e | стопки тостов в App, свойства ChatShell, прочтение и позиция ленты при скрытом чате |
| 2 | 9dfdd005 | правила LM16, LM17, LM19, LM20 и поведенческий кейс T16 |

## Проверки

| Команда | Результат |
|---------|-----------|
| `pnpm --dir ui lint` | код 0 (до правки двух файлов гейтов во второй задаче) |
| eslint и prettier по изменённым скриптам гейтов | без ошибок (eslint ui не смотрит link-ui/scripts) |
| `pnpm --dir link-ui lint` | код 0 |
| svelte-check ui и link-ui (`--fail-on-warnings`) | 0 ошибок, 0 предупреждений |
| сборки ui и link-ui | код 0 |
| `check-link-moderation --selftest` | 29 мутантов пойманы |
| `check-chat-read-tracker --selftest` | 23 мутанта красные, включая два новых (T16) |
| Node 20.11.0: read-tracker, mode-sync-effect, chat-shell, chat-feed, mention-seen (`--selftest`) | код 0 |
| корневые гейты: приватность, изоляция релиза, слова канала, selftest прототипа | код 0 |

cargo не запускался: Rust не менялся.

## Отклонения от плана

**1. [Rule 1] NotifyToastHost был внутри скрытого узла**
План считал его соседом `.chat-view`, но весь `ChatView` лежит в `.chat-pane[hidden]`. Стопка
перенесена в App вместе с `ChatToastHost`. Коммит c9e9a22e.

**2. [Rule 2] Прочтение выключается в `readTracker`**
Одного `syncOpenId` мало: отметки шлёт `readTracker` по видимости и фокусу окна. Добавлен
`setReadHidden`; файл вне `files_modified`. Коммит c9e9a22e.

**3. [Rule 1] Позиция ленты: правка `Feed.svelte` (вне `files_modified`)**
Замер скрытой ленты давал «у низа», и после возврата прокрученная вверх лента уезжала бы вниз.
Коммит c9e9a22e.

**4. [Rule 2] Третье свойство `onreveal`**
Тост «переслано» с кнопкой «Открыть» теперь виден и на «Модерации»; без свойства кнопка открывала
бы беседу в скрытом чате. Коммит c9e9a22e.

**5. Карточка без одной беседы** (сводка по нескольким) по нажатию тоже возвращает в чат:
`startNotifyBridge` передаёт `null`.

## Замечания для следующих планов

- **52-47…52-49:** `showChatToast` на экране «Модерация» теперь виден, отдельная стопка не нужна.
- **Esc:** скрытый чат слушателей на window/document не имеет; это держит LM20.
- **Живая проверка (52-35, B-36):** на WebView2 и WKWebView проверить, что после «К чату» лента
  стоит на прежнем месте (прокрученная вверх и у низа), а новое сообщение в скрытую беседу даёт
  уведомление и остаётся непрочитанным. Поведение `ResizeObserver` при `display: none` здесь не
  исполнялось: LM19 - только текстовый гейт.

## Self-Check: PASSED

- Коммиты c9e9a22e и 9dfdd005 есть в истории; изменённые файлы на месте.
