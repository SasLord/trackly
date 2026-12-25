---
phase: 53-debt-overlay-spike
plan: 10
subsystem: link-app
tags: [spike, overlay, macos, windows, objc2, quns, logging]

requires:
  - phase: 53-debt-overlay-spike
    provides: "Планы 53-08 и 53-09: окна announce-*, пункты трея, страница announce.html"
provides:
  - "Модуль link_app::os_state: выборка состояния ОС раз в секунду 120 с в spike-overlay.log"
  - "Пятый пункт трея «Тест: только записывать состояние (2 мин)»"
  - "macOS: окна announce-* на уровне NSStatusWindowLevel+1 без плагинов и приватных API"
affects: [53-11, 53-12, 61]

tech-stack:
  added:
    - "objc2 0.6 и objc2-app-kit 0.3.2 (только macOS; обе версии уже были в Cargo.lock)"
    - "time (workspace) как прямая зависимость link-app"
  patterns:
    - "Строка лога с фиксированным набором полей, формат закреплён тестом на точное равенство"

key-files:
  created:
    - crates/link-app/src/os_state.rs
  modified:
    - crates/link-app/src/overlay.rs
    - crates/link-app/src/tray.rs
    - crates/link-app/src/lib.rs
    - crates/link-app/Cargo.toml
    - Cargo.lock

key-decisions:
  - "Новая сессия выборки вытесняет прежнюю, поэтому строки в логе не дублируются"
  - "Время в логе в UTC"
  - "Из словаря сеанса CoreGraphics читается только CGSSessionScreenIsLocked"

requirements-completed: []

completed: 2026-12-25
---

# Phase 53 Plan 10: Состояние ОС и уровень окна на macOS Summary

**Link раз в секунду пишет состояние ОС в `spike-overlay.log`, а на macOS окно спайка поднимается на уровень 26 и занимает весь монитор вместе со строкой меню.**

## Что определяется

| ОС | Поля `state=[...]` |
|----|--------------------|
| Windows | `quns=ИМЯ(N)`, `input_desktop=ok` или `denied` |
| macOS | `screen_locked=yes/no/unknown`, `presentation=0x…`, `fullscreen=yes/no/unknown` |
| прочие | `not_detected` |

Демонстрация экрана не определяется нигде. Кроме состояния в строке только время, мониторы, фокус окна спайка и число окон `announce-*`.

## Запуск для чек-листа (macOS)

```
pnpm --dir link-ui tauri build --no-bundle
TRACKLY_LINK_SPIKE_OVERLAY=1 ./target/release/trackly-link
```

Дальше пункты «Тест: …» в меню трея. Лог: `~/Library/Application Support/org.trackly.link/spike-overlay.log`. На Windows это тот же каталог пользовательских данных Link (`%LOCALAPPDATA%\org.trackly.link`): Link не portable (ADR 0005), план требует `user_config_dir`.

## Коммиты

| Задача | Коммит | Описание |
|--------|--------|----------|
| 1 | 4806f4c3 | Состояние ОС, лог, пятый пункт меню |
| 2 | ec1fa062 | Уровень окна на macOS |

## Гейты

- `cargo test -p link-app`, `cargo clippy -p link-app --all-targets -- -D warnings`, `cargo fmt --all -- --check` — код 0
- `pnpm --dir link-ui tauri build --no-bundle`, `pnpm --dir link-ui lint` — код 0 (lint на задаче 1; link-ui не менялся)
- `check-privacy`, `check-release-isolation`, `check-link-no-channel-words` — код 0
- `cargo deny check` — advisories, bans, licenses, sources ok
- `macos-private-api` и `tauri-nspanel` в `Cargo.toml` отсутствуют

## Проверено на запущенной release-сборке (dev-Mac)

Dev-сервер на 1421 не слушал. Для показа без клика по трею в `main.rs` временно добавлялся вызов `overlay::run(..., ShowNow)`; правка откачена, в коммиты не вошла, бинарник пересобран без неё.

- Список окон системы: `layer=26`, границы 2056x1329 от 0,0 (физически 4112x2658, scale 2), alpha 1.
- Окно показывается только после `link_announce_ready`, значит страница загрузилась из `link-ui/dist`.
- Строки лога пишутся раз в секунду: `screen_locked=no presentation=0x0 fullscreen=no monitors=1`.
- LaunchAgent автозапуска не изменился. Созданный прогонами лог удалён.

## Наблюдения для 53-12

- **Фокус.** Во втором прогоне `focus=yes` появился через 1 с после показа, хотя окно создаётся с `focused(false)`: похоже, `show()` на macOS забирает фокус. В первом прогоне `focus=no` держался около 15 с. Проверить сценарий «фокус при наборе».
- **Закрытие в первом прогоне.** Окно исчезло примерно через 16 с после показа, раньше автозакрытия 60 с и не по моей команде. Перед этим появился `focus=yes`; вероятно, кто-то за машиной нажал «Закрыть тест», но это не подтверждено.

## Deviations from Plan

**1. [Rule 3] Прямая зависимость `objc2`.** Чтобы прочитать `currentSystemPresentationOptions`, нужен `MainThreadMarker`. Пакет уже в `Cargo.lock`, новых загрузок нет. По той же причине в `link-app` добавлен `time` из workspace.

**2. [Rule 2] После смены уровня окно повторно ставится на место** вызовом `place`, уже существовавшим после `show`.

**3. TDD:** отдельного красного коммита нет, тесты и реализация в одном коммите, чтобы каждый коммит был зелёным.

## Не проверено

- `link-app` под Windows не компилировался. Отдельно проверен только Windows-блок `os_state.rs` с `quns_name` в пробном крейте (`cargo check --target x86_64-pc-windows-msvc`, windows 0.62.2) — код 0. Цель rustup после этого удалена.
- Значения на Windows и RDS, в том числе `input_desktop` при блокировке и UAC.
- macOS: `screen_locked=yes` при заблокированном экране и отражает ли `presentation` чужой полноэкранный режим.
- Перекрытие строки меню и Dock глазами, чужой fullscreen, несколько мониторов, прозрачность.
- Пункты меню трея в запущенном приложении не нажимались (модель меню покрыта тестом). Главное окно не открывалось.
- CI на эти коммиты не запускался.

## Self-Check: PASSED

`os_state.rs` на месте, коммиты 4806f4c3 и ec1fa062 есть в истории.
