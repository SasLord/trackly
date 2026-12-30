---
phase: 57-link-requests
plan: 07
subsystem: link
tags: [link, proxy, requests, tray, access]
requires: ["57-05"]
provides:
  - "REQUESTS_ALLOWED (19 маршрутов) и REQUESTS_CLOSED (20) в прокси Link со сверкой с сервером"
  - "attachments_purge доступен через link_api, право проверяет сервер"
  - "Подсказка трея «Trackly Link — непрочитанное: N»"
affects: [57-30]
tech-stack:
  added: []
  patterns:
    - "Маршрут сервера либо открыт, либо закрыт осознанно: объединение двух списков равно серверному множеству"
key-files:
  created: []
  modified:
    - crates/link-app/src/api_proxy.rs
    - crates/link-app/tests/api_proxy.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/link-app/src/tray.rs
key-decisions:
  - "Маршруты заявок пропускаются только по точному имени, префиксов request и repair нет"
requirements-completed: []
duration: 7min
completed: 2026-12-31
---

# Phase 57 Plan 07: Прокси заявок и подсказка трея Summary

**Прокси Link пропускает ровно 19 маршрутов заявок, ещё 20 закрыты явным списком; подсказка трея показывает общее число непрочитанного.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `c2a53f4d` | два списка маршрутов, сверка с тремя файлами сервера, открыт `attachments_purge` |
| 2 | `d1a01510` | `attachments_purge` для вложения заявки по трём ролям |
| 3 | `83215d1a` | новая подсказка, `plural_conversations` удалена |

## Результаты проверок

- `cargo test -p link-app` целиком - 349 тестов, 0 отказов; из них `--lib api_proxy` - 10, `--test api_proxy` - 18, `--lib tray` - 14.
- `app_auth role_endpoint_matrix::` - 63 из 63.
- `clippy -p link-app --all-targets -D warnings` и `cargo fmt --all --check` - без замечаний.
- Гейты, читающие исходники Link: `check-link-state`, `check-link-notify`, `check-link-no-channel-words`, `check-link-proxy-errors` - зелёные.
- `rg 'starts_with\("(request|repair)'` по прокси и `rg plural_conversations` по `crates/link-app` пусты.

## Мутации

Порча каждый раз откачена, после неё прогон зелёный.

| Мутация | Красный тест |
|---|---|
| имя убрано из `REQUESTS_CLOSED` | `requests_lists_match_server_routes` |
| лишнее имя в `REQUESTS_ALLOWED` | `requests_lists_match_server_routes` |
| `requests_transition` сразу в обоих списках | оба теста списков |
| префикс вместо точного списка | `api_name_follows_requests_lists_exactly` |
| новый маршрут в `http/requests.rs` | `requests_lists_match_server_routes` |
| `purge` на сервере разрешён загрузившему | `attachments_role_matrix_http` (Сотрудник, 200 вместо 403) |
| другое слово в подсказке | `tooltip_shows_total_unread` |

## Матрица ролей

Раньше для вложения заявки в матрице был только отказ Менеджеру. Добавлены все три роли на заявке самого Сотрудника: Сотрудник и Менеджер получают 403 и строка вложения остаётся, Администратор получает 200 и строка исчезает. Серверный код не менялся.

## Deviations from Plan

- `tooltip_counts_conversations_with_declension` заменён тестом `tooltip_shows_total_unread`: склонения больше нет.
- Сверх плана тест прокси проверяет отказ `request_ad_restore` (маршрут из `http/mod.rs`). В `REQUESTS_CLOSED` его нет: сверка по плану читает только три файла заявок.

## Не проверено

- Живая подсказка трея на Windows и вызовы заявок из запущенного Link: экранов ещё нет.
- `pnpm lint` и `svelte-check` целиком не запускались: файлы интерфейса не менялись.

## Для следующих планов

- Новый маршрут в `http/requests.rs`, `http/repairs.rs` или `http/request_chat.rs` нужно внести в один из двух списков, иначе тест link-app красный. Маршруты заявок в других файлах сервера сверка не видит, но прокси их не пропустит.
- Webview пока шлёт в трей только число бесед. Заявки прибавит план 57-30; тогда же обновить комментарии о «числе бесед» в `commands.rs` (`MAX_UNREAD`, `link_set_unread`), `linkApi.ts` и `chatBoot.svelte.ts`.
- `requests_cancel` на сервере пускает Менеджера и Администратора и к чужой открытой заявке (T-57-07-03, принято): кнопку в Link показывать только автору.
- LRQ-05, LRQ-06 и RCH-07 остаются Pending: экранов и счётчиков ещё нет.

## Self-Check: PASSED

Файлы и три коммита из этого документа на месте.
