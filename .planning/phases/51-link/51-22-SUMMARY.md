---
phase: 51-link
plan: 22
subsystem: phase-gate
tags: [gates, uat, windows, link, notifications, privacy]
requires: [51-16, 51-17, 51-20, 51-21, 51-24, 51-25]
provides:
  - батарея автоматических гейтов фазы (Task 1) и заполненная 51-VALIDATION.md
  - сплошной прогон cargo test --workspace (команда ci-full) — 4160 passed / 0 failed
  - 51-HUMAN-UAT.md H1–H17, закрыта пользователем на Windows за 3 раунда
affects: [phase-51-close]
key-files:
  created:
    - .planning/phases/51-link/51-HUMAN-UAT.md
    - .planning/phases/51-link/51-REVIEW.md
    - .planning/phases/51-link/51-VERIFICATION.md
  modified:
    - .planning/phases/51-link/51-VALIDATION.md
    - .planning/ROADMAP.md
    - .planning/REQUIREMENTS.md
    - link-ui/src/components/ChatView.svelte
    - link-ui/src/notify/NotifyApp.svelte
    - link-ui/scripts/check-link-state.mjs
    - link-ui/scripts/check-link-notify.mjs
    - crates/link-app/src/notify.rs
    - crates/link-app/src/commands.rs
    - crates/link-app/src/main.rs
    - crates/link-app/tests/commands_contract.rs
    - packages/attachments/src/host.ts
    - packages/chat/src/components/ConversationRow.svelte
key-decisions:
  - "Сплошной прогон оркестратор запускал сам (одним процессом, ~6 мин), исполнитель плана — только Task 1 и подготовку HUMAN-UAT"
  - "Перед живой проверкой — стенд оркестратора: браузерный чат (stand_ui_move + HTTP) и Link на macOS (.app + computer-use); найдено 4 дефекта до Windows"
  - "Команда Tauri, создающая окно, обязана быть async: синхронная команда на Windows идёт в главном потоке и WebviewWindowBuilder::build() взаимоблокируется (macOS этого не ловит)"
  - "«Скачать» в Link — через хук AttachmentsHost.saveFile и команду link_save_file (нативный диалог в Rust), без плагинов dialog/fs в webview"
  - "Пункты HUMAN-UAT закрыты только прямыми ответами пользователя (раунды 1–3); H15 — известное ограничение U-WR-09, принято"
requirements-completed: [ALR-01, ALR-02, ALR-03, ALR-04, ALR-05, ALR-06, ALR-07, ALR-08, ALR-09, ALR-10, ALR-11, LNK-01, LNK-09, LNK-12]
duration: 2 дня (17–18.12.2026, с живой проверкой)
completed: 2026-12-18
---

# 51-22: рубеж фазы — гейты, стенд, живая проверка на Windows

## Автоматика

- Task 1 (исполнитель): fmt, clippy (link-app, trackly-app, trackly-infra), точечные цели, `pnpm lint` и svelte-check обоих фронтендов, build, check-privacy, rune-гейты под Node 20 — зелёные; 51-VALIDATION.md заполнена.
- Task 2 (оркестратор): `cargo test --workspace --no-fail-fast -- --test-threads=1` — 4160 passed, 0 failed (до правок ревью); CI ci-fast/ci-full на итоговых коммитах зелёные (macOS-задачи CI отменялись из-за нехватки раннеров GitHub, не из-за кода).
- Код-ревью 51-REVIEW.md: 5 CR + 17 WR, 20 исправлено; R-WR-04 и U-WR-09 отложены и записаны.

## Стенд до Windows

| Где | Дефект | Исправление |
|---|---|---|
| браузер | серый счётчик заглушённой беседы оставался цветным | 77d76061 |
| Link (macOS) | после входа чат не открывался — ChatHost ставился после onMount ChatShell | 8315a0b1, гейт [S13] |
| Link (macOS) | окно уведомления глотало первый щелчок | 8315a0b1, `accept_first_mouse(true)` |

## Живая проверка на Windows (Task 3)

| Раунд | Ответ пользователя | Исправление |
|---|---|---|
| 1 | «Остальное вроде всё хорошо» + 2 дефекта: «Скачать» не работает; своё окно уведомления не появляется, Link зависает | f601600e: `link_notify_state` async; `link_save_file` |
| 2 | «Всё хорошо, только кастомные уведомления отображаются прямоугольником» | e5c42621: прозрачный фон острова, гейт [N11] |
| 3 | «Теперь всё замечательно!» | — |

Сборки для проверки: Trackly 1.5.0-phase51 и Link 0.0.8, пересобирались под теми же номерами. Попутно отдельной задачей (quick 261218-0y3) Trackly научился заменять загруженную сборку Link той же версии.

## Долг

- R-WR-04: упоминание, добавленное правкой уже прочитанного сообщения, не считается в непрочитанных упоминаниях.
- U-WR-09: системное уведомление ОС не снимается при прочтении/удалении (H15, принято).
- Установленный клиент Link не обновляется на сборку того же номера (протокол сравнивает только версию).

## Self-Check: PASSED
