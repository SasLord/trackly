---
phase: 48-ui
verified: 2026-12-09T00:00:00Z
status: human_needed
score: 7/7 must-haves verified in code (runtime UI behavior UNVERIFIED)
overrides_applied: 0
gaps: []
human_verification:
  - test: "Чат в браузере по LAN под ролями admin/manager/employee (чек-лист 01-CHAT-47-48.md, пункты 1-14)"
    expected: "Беседы, лента, группировка, разделители дней и «Новые сообщения», переход к непрочитанному, отправка Enter и самолётиком, «отправляется»/«ошибка + Повторить»"
    why_human: "Нужны живой браузер и две сессии; compile-гейты и харнесс не доказывают поведение рун"
  - test: "Черновик беседы переживает перезапуск клиента"
    expected: "Текст возвращается после закрытия вкладки и повторного входа (сервер + localStorage)"
    why_human: "Рантайм-поведение, синхронизация двух мест хранения"
  - test: "Link на Windows в домене: служебные экраны в ДС Link, три направления и значка, окно «О программе» из меню и трея, «Скопировать диагностику»"
    expected: "Экраны перерисованы, пилотной строки нет, диагностика копируется, WebView2 показан"
    why_human: "Нужен Windows, WebView2, трей; пункты 15-17 UAT, UNVERIFIED"
  - test: "Десктопный Trackly не показывает раздел «Чат»"
    expected: "Пункта нет в боковой панели, маршрут /chat даёт NotFound"
    why_human: "Код это обеспечивает, но реальную сборку Tauri не запускали"
---

# Фаза 48: Чат — UI-ядро (браузер) — отчёт верификации

**Цель:** сотрудник общается в браузерной версии Trackly: видит беседы, читает ленту, отправляет сообщения.
**Статус:** human_needed. Живая UAT (48-HUMAN-UAT.md) отложена пользователем 2026-12-09, пункты не отмечены пройденными.
**Повторная верификация:** нет.

## Наблюдаемые истины (ROADMAP)

| # | Истина | Статус | Доказательство в коде |
|---|---|---|---|
| 1 | Чат любой роли в браузере; в десктопе раздела нет | VERIFIED (код) | `ui/src/routes.ts`: `'/chat': isTauri ? NotFound : ChatScreen`; `employeeRoutes['/chat']`; `sidebar-config.ts` скрывает пункт при `isTauri`; EmployeeLayout запускает бейдж чата |
| 2 | Сайдбар: поиск, «Написать», список с превью, временем, счётчиком | VERIFIED (код) | `packages/chat/src/components`: SearchBar, SidebarPanel, ConversationList/Row, NewChatModal, PeoplePicker; `policies/preview.ts`; серверный `unreadCount` в `im_sync` |
| 3 | Группировка, разделители дней, «Новые сообщения», переход к первому непрочитанному | VERIFIED (код) | `policies/feed.ts`, DayDivider, NewDivider, JumpButtons, якорь `lastReadSeq` в messages/readTracker; `im_mark_read` на сервере с тестом `im_read.rs` |
| 4 | Enter / самолётик; «отправляется» и «ошибка» с повтором | VERIFIED (код) | `policies/composerKeys.ts` (Enter, Shift+Enter, IME), Composer, `stores/pending.svelte.ts`, PendingMessage с «Повторить»/«Удалить» |
| 5 | Черновик беседы переживает перезапуск | VERIFIED (код) | `stores/drafts.svelte.ts`: серверный `im_draft_put/list` + локальная копия в localStorage (`storage.ts`), миграция V065 |
| 6 | Служебные экраны Link в ДС Link, токены `--lk-*`, три направления и значка | VERIFIED (код, без рантайма) | `link-ui/src/components/` (SetupScreen, ConnectingScreen, PinMismatchScreen, OfflineBanner, AccountMenu и др.) используют `lk-`; `packages/link-design`; упоминаний «пилот» в `link-ui/src` нет |
| 7 | Окно «О программе» из меню и трея, диагностика; строка пилота убрана | VERIFIED (код) | `AboutModal.svelte` (версия, WebView2, `formatDiagnostics` + clipboard), `AccountMenu` пункт «О программе», `tray.rs` `MenuItemModel::About` + событие `link-open-about`, `link_info` в `main.rs` |

**Счёт:** 7/7 по коду; рантайм не проверялся.

## Охват требований

| ID | Статус | Примечание |
|---|---|---|
| CHT-07 | SATISFIED (код), UAT отложена | истина 2 |
| CHT-08 | SATISFIED (код), UAT отложена | истина 3 |
| CHT-09 | SATISFIED (код), UAT отложена | истина 4 |
| CHT-10 | SATISFIED (код), UAT отложена | истина 5 |
| CHT-11 | SATISFIED (код), UAT отложена | истина 1 |
| LNK-13 | SATISFIED (код), Windows не проверен | истина 7 |

Все 6 ID из ROADMAP учтены в REQUIREMENTS.md; сирот нет. В таблице REQUIREMENTS они остаются «Pending» и чекбоксы не отмечены — обновить после живой проверки.

## Антипаттерны

Маркеры TBD/FIXME/XXX/TODO в `packages/chat/src`, `packages/link-design`, `link-ui/src`, `ui/src/features/chat` не найдены. Заглушек нет: компоненты содержательные, ChatScreen подключает ChatShell с серверными предпочтениями (`link_prefs_get`).

## Проверки

- Ревью: 29/30 исправлено, 1 пропущено (48-REVIEW-FIX.md); сам отчёт оговаривает «UNVERIFIED до Плана 33».
- CI: ci-fast зелёный на `eae7ace8`; ci-full зелёный на Ubuntu и Windows (macOS — нет раннера, инфраструктура).
- Серверные тесты маршрутов чата присутствуют (`im_http`, `im_read`, `im_ws_fanout`, `http_route_parity` и др.). Полный cargo-прогон в этой верификации не запускался. `pnpm --dir ui lint` прошёл с кодом 0 (104 гейта и их selftest-ветки); это проверка кода, не рантайма.

## Итог

Расхождений кода с целью фазы не найдено; пробелов (gaps) нет. Поведение в живом браузере и Link на Windows подтверждено только компиляцией и CI, поэтому статус human_needed. После UAT 01-CHAT-47-48.md записать результат в 48-HUMAN-UAT.md и 48-VALIDATION.md и перепроверить фазу (`/gsd-verify-work 48`).

_Verifier: Claude (gsd-verifier)_
