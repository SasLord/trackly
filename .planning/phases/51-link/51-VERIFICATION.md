---
phase: 51-link
verified: 2026-12-17T00:00:00Z
status: passed
score: 6/6 критериев ROADMAP; живая проверка H1–H17 пройдена пользователем на Windows (3 раунда, 2026-12-18)
overrides_applied: 0
deferred_known:
  - "R-WR-04: упоминание, добавленное правкой уже прочитанного сообщения, не считается (задокументировано в 51-REVIEW)"
  - "U-WR-09: системное уведомление ОС не снимается при прочтении/удалении (задокументировано в 51-CONTEXT и HUMAN-UAT H15)"
human_verification:
  - test: "51-HUMAN-UAT.md, пункты H1–H17 (Windows: окно/трей/панель задач/overlay/системный тост/нативный звук/сон/RDS/первое уведомление после запуска/фокус окна)"
    expected: "Поведение по критериям 1–6 ROADMAP на живом Link"
    why_human: "На macOS недоступно; Notification API браузера в стенде отклонён"
---

# Фаза 51: Link — чат и уведомления — отчёт верификации

**Цель:** чат работает в окне Link, о новых сообщениях узнают вовремя и без шквала.
**Статус:** passed (повторная верификация 2026-12-18 после живой проверки).

## Критерии ROADMAP

| # | Критерий | Статус | Доказательства |
|---|----------|--------|----------------|
| 1 | Тост + собственное окно-уведомление Link, выбор системного, щелчок открывает беседу | VERIFIED кодом / live: H | `crates/link-app/src/notify.rs`, `system_notify.rs`, команды `link_notify_*` в main.rs; `NotifyApp.svelte`; гейт check-link-notify PASS (21 признак, мутанты пойманы) |
| 2 | Счётчики на беседах/вкладке, трей | VERIFIED кодом / live: H | `tray.rs`, `badge_icons.rs`; стенд: «(N) Trackly», счётчик «Чат» |
| 3 | Заглушение беседы и всего приложения | VERIFIED | Стенд: mute из строки и шапки, серый счётчик (CSS-дефект исправлен 77d76061), notifEnabled=false глушит тосты/звуки |
| 4 | @упоминание/ответ/@все пробивают mute, но не notifEnabled | VERIFIED | Стенд; check-chat-notifier-behavior OK |
| 5 | Одно сводное уведомление после переподключения | VERIFIED кодом / live: H | Сводка в уведомителе (U-CR-04, K15); `requestCatchUp` (U-WR-01); сторож сна `SleepWatch` (R-WR-05) — сон только живьём |
| 6 | Настройки Link применяются сразу | VERIFIED кодом | `packages/link-design/src/prefsSync.ts`, check-link-prefs-mirror M4; `link-ui lint` PASS |

## Входные условия (LNK-01/09/12)

- Прокси: `link_api`, `link_upload`, `link_reveal_path` зарегистрированы в `main.rs`; `chatHost.ts` внедряет хост чата с `openPath`/`openPathLabel`; `link-ui` использует `linkApi.ts`. WIRED.
- `im_sync` в `ChatView.svelte`/`App.svelte`, события resync — WIRED.
- `guard_invoke` разграничивает окна `main`/`notify` (R-WR-01).

## Покрытие требований

ALR-01..ALR-11, LNK-01, LNK-09, LNK-12 — все 14 ID заявлены в PLAN и присутствуют в REQUIREMENTS.md; осиротевших нет. Статус в REQUIREMENTS остаётся Pending до живой UAT (план 51-22, SUMMARY отсутствует намеренно) — закрывать после H1–H17.

## Поведенческие проверки (запущены верификатором)

- `pnpm lint` в link-ui: PASS, мутанты пойманы.
- check-chat-notifier-behavior: OK; check-chat-read-tracker: OK.
- cargo не запускался (по условию); оркестратор: 4160/0 до фиксов, перепрогон идёт.

## Известные ограничения (WARNING, не блокеры)

1. R-WR-04: правка-упоминание в уже прочитанном сообщении не даёт счётчика — отложено, задокументировано.
2. U-WR-09: системное уведомление ОС не снимается при прочтении/удалении — задокументировано (CONTEXT, H15).
3. Фиксы с пометкой «requires human verification» (R-CR-01, U-CR-01..04, U-WR-06, R-WR-05) без живой проверки на Windows.
4. Пост-фиксовый полный `cargo test --workspace` ещё не завершён — подтвердить перед закрытием фазы.

## Gaps

Блокирующих пробелов не найдено.

_Verifier: Claude (gsd-verifier)_


## Повторная верификация (2026-12-18)

Живая проверка 51-HUMAN-UAT на Windows закрыта пользователем за 3 раунда; найденные дефекты исправлены и перепроверены:

| Раунд | Дефект | Исправление |
|---|---|---|
| стенд (macOS) | после входа Link не открывал чат (`ChatHost не задан`) | 8315a0b1, гейт [S13] |
| стенд (macOS) | окно уведомления глотало щелчок | 8315a0b1 (`accept_first_mouse`) |
| 1 (Windows) | своё окно уведомления → взаимоблокировка главного потока, Link зависал | f601600e (`link_notify_state` async, тест `window_creating_commands_are_async`) |
| 1 (Windows) | «Скачать» в Link не работал | f601600e (`AttachmentsHost.saveFile` + `link_save_file`) |
| 2 (Windows) | тёмный прямоугольник вокруг карточки | e5c42621 (гейт [N11]) |
| 3 (Windows) | — «Теперь всё замечательно!» | — |

Остаются задокументированный долг R-WR-04 и известное ограничение U-WR-09 (H15, принято пользователем).
