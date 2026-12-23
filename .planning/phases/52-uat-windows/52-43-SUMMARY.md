---
phase: 52-uat-windows
plan: 43
subsystem: link-client
tags: [trackly-link, moderation, tauri, proxy, d-25]
requires:
  - phase: 52-uat-windows (план 52-42)
    provides: "HEADER_INSTANCE, LinkUser.can_moderate, серверный канал Link"
provides:
  - "api_proxy::CHATMOD_ALLOWED: 18 имён chatmod_* по точному совпадению"
  - "отметка запуска x-trackly-link-instance на всех запросах LinkHttp"
  - "LinkUserView.can_moderate (Rust и linkState.ts, snake_case)"
  - "событие Tauri link-window-hidden без полезной нагрузки в окно main"
affects: ["52-44..52-52", "52-35", "52-36"]
key-files:
  modified:
    - crates/link-app/src/api_proxy.rs
    - crates/link-app/src/http_client.rs
    - crates/link-app/src/state.rs
    - crates/link-app/src/authflow.rs
    - crates/link-app/src/window_policy.rs
    - crates/link-app/src/tray.rs
    - crates/link-app/tests/auth_flow.rs
    - crates/link-app/tests/fixtures/link_state.json
    - link-ui/src/lib/linkState.ts
    - link-ui/scripts/check-link-state.mjs
    - crates/trackly-app/src/dto/chat_moderation.rs
key-decisions:
  - "Прокси пропускает модерацию только по точному списку; права решает сервер"
  - "Отметка запуска ставится на все запросы LinkHttp (вместе с заголовками устройства), а не только на входные"
  - "link-window-hidden эмитится и при крестике, и при скрытии левым кликом по значку трея"
requirements-completed: []
metrics:
  tasks: 2
  completed: 2026-12-23
---

# Phase 52 Plan 43: Rust-сторона Link для «Модерации» (D-25) Summary

Клиент Link получил транспорт модерации (18 имён `chatmod_*`), отметку запуска, признак администратора в
состоянии `connected` и событие об уходе окна в трей. Экрана модерации в Link ещё нет.

Статусы ADM-03..06 этот план не меняет: их ставит только план 52-36 по живой проверке.
Живая проверка не выполнялась, приложение Link не запускалось.

## Коммиты

| Шаг | Коммит | Содержимое |
|-----|--------|------------|
| 1 RED | e733bc18 | тесты точного списка `chatmod_*` |
| 1 GREEN | 9562cdba | `CHATMOD_ALLOWED`, комментарии модуля и серверного DTO |
| 2 RED | d4f9c87a | тесты отметки запуска, `can_moderate`, события; гейт `[S14]` |
| 2 GREEN | 6b6063de | реализация и зеркало TS |

## Что сделано

- **Прокси:** префикс `chatmod_` проверяется по точному имени. Тест читает `CHATMOD_ROUTES` из серверного
  файла через `include_str!` и сверяет множества.
- **Отметка запуска:** UUID v4 в статической переменной процесса, на диск и в журнал не пишется.
  Тест проверяет одно значение на входе паролем, возобновлении, SSO и у двух клиентов процесса.
- **Cookie:** менять не пришлось, jar клиента живёт только в памяти.
- **`can_moderate`:** берётся из ответа входа в `view()`; тест проверяет оба значения на трёх путях.
- **Гейт `[S14]`:** поля `connected.user` в фикстуре и `LinkUserView` в TS совпадают в обе стороны;
  три мутанта в selftest.
- **`link-window-hidden`:** `emit_window_hidden` в `apply_close_policy` (до ветвления Hide/Minimize) и в
  `toggle_main_window`. Режим расследования в Rust не трогается (L-13).

## Проверки

| Команда | Результат |
|---------|-----------|
| `cargo test -p link-app` | 290 passed, 0 failed |
| `cargo clippy -p link-app --all-targets -- -D warnings` | без предупреждений |
| `cargo fmt --all -- --check` | чисто |
| `check-link-state.mjs --selftest` и обычный прогон | все мутанты пойманы, PASS |
| `pnpm --dir link-ui lint` / `build` / `svelte-check` | зелёные, 0 ошибок и предупреждений |
| `pnpm --dir ui lint` (eslint, prettier по `link-ui`, гейты) | код 0 |
| гейт приватности (pre-commit) | PASS на каждом коммите |

Сплошной прогон рабочего пространства, `clippy --workspace` и `ui svelte-check` не запускались: в
`trackly-app` изменён только комментарий, в `ui/` код не менялся.

### Мутационная проверка паритета

Из `CHATMOD_ALLOWED` удалено имя `chatmod_revisions`: покраснели
`chatmod_allowed_matches_server_routes` и `api_name_allows_every_server_chatmod_route`. Имя возвращено,
4 теста `api_proxy` зелёные.

Событие проверяется тестом по исходнику (`include_str!`): окно Tauri в тесте не создать. Фактическая
доставка в webview не проверена.

## Deviations from Plan

**1. [Rule 2 - недостающая функциональность] Скрытие левым кликом по значку трея.**
План называл `window_policy.rs`, но окно уходит в трей и через `toggle_main_window` в `tray.rs`. Без
события на этом пути чужие тексты остались бы загруженными, вопреки D-25. Коммит 6b6063de.

**2. [Rule 1 - устаревший комментарий] `trackly-app/src/dto/chat_moderation.rs`** утверждал, что прокси
отклоняет всё с префиксом `chatmod_`. Исправлено, коммит 9562cdba.

**3. [Rule 3 - блокирующее] Литералы `LinkUserView`** в тестах `runtime.rs`, `tray.rs`, `update/idle.rs`,
`state_contract.rs`, `connection_loop.rs`, `auth_flow.rs` дополнены новым полем.

Выполнение прерывалось сетевой ошибкой API между задачами; продолжено с чистого дерева после 9562cdba.

## Замечания для следующих планов

- Поле в webview называется `st.user.can_moderate` (snake_case). Оно отражает ответ последнего входа или
  возобновления: смена роли на сервере до этого не видна. Отказ сервера (403) экран должен обработать.
- Событие `link-window-hidden` приходит при крестике и клике по значку трея. Системная кнопка
  «Свернуть» и Win+D его не шлют (план их не называл).
- Событие уходит и тогда, когда режим выключен и чужих текстов нет: обработчик должен быть безопасен
  при повторе.
- Комментарий в `ui/src/features/link/moderation/modApi.ts` про `via` (замечание 52-41) не менялся.

## Self-Check: PASSED

- Изменённые файлы на месте; коммиты e733bc18, 9562cdba, d4f9c87a, 6b6063de есть в истории.
