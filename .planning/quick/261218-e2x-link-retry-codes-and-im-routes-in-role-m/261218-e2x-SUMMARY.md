---
phase: quick-261218-e2x
plan: 01
subsystem: link-app / link-ui / role-matrix
tags: [link, retry, proxy, role-matrix, gate]
requirements: [DLV-03, CHT-09, ALR-02]
key-files:
  created:
    - link-ui/src/lib/proxyError.ts
    - link-ui/scripts/fixtures/proxy-error-codes.json
    - ui/scripts/check-link-proxy-errors.mjs
  modified:
    - crates/link-app/src/api_proxy.rs
    - link-ui/src/lib/linkApi.ts
    - ui/package.json
    - crates/trackly-app/tests/role_endpoint_matrix.rs
commits:
  - 2f3724cc fix(quick-261218-e2x): коды ошибок прокси Link совпадают с браузерным транспортом
  - 9dc28aa8 fix(quick-261218-e2x): im.rs, history.rs, link_device_ws.rs вернулись в инвентарь роль-матрицы
---

# Quick 261218-e2x: автоповтор в Link и инвентарь роль-матрицы

Закрыты два WARNING аудита v1.5: Link теперь повторяет отправку при сетевом сбое и 502/503/504, а админские im_* больше не выпадают из инвентаря роль-матрицы.

## Что сделано

**Задача 1: коды прокси Link.**
- Rust-прокси отдаёт `NETWORK_ERROR` вместо `NETWORK`. Статус без `code` в теле даёт `HTTP_{status}` вместо `SERVER_ERROR`. 401 и 403 не менялись, `code` из тела по-прежнему приоритетнее. Коды теперь совпадают с браузерным `apiCall`, и общий `isNetworkFailure` повторяет их так же.
- `toProxyError` вынесен в чистый модуль `link-ui/src/lib/proxyError.ts` (без импорта tauri). Резервный код стал `NETWORK_ERROR`. `linkApi.ts` реэкспортирует `toProxyError` и тип `ProxyError`.
- Добавлена golden-таблица `proxy-error-codes.json` (12 случаев), общая для Rust-юнит-теста `api_proxy::tests::proxy_codes_match_golden_fixture` и нового mjs-гейта.
- Гейт `ui/scripts/check-link-proxy-errors.mjs` подключён в `pnpm lint` в ui. Он исполняет настоящие `isNetworkFailure` и `toProxyError`. Правила P1-P5: повтор по таблице, резервный код, соответствие литералам `api_proxy.rs`, отсутствие файла как нарушение, обязательный набор случаев. Его `--selftest` проверяет три мутации реальных исходников.

**Задача 2: инвентарь роль-матрицы.**
- В `sources` теста `http_routes_covered_by_role_matrix` добавлены `history.rs`, `im.rs`, `link_device_ws.rs`. По фактическому прогону непокрытым оказался только `link_prefs_set`.
- Добавлена `link_prefs_set_role_matrix`: без сессии 401; Employee, Manager и Admin получают 200 и `icon == 2`; пустой патч даёт 4xx с JSON-полем `code`; Tauri-путь без `user_id` даёт `Forbidden`. В `employee_ui_commands` и `ROUTE_MATRIX_EXEMPT` ничего не добавлялось.

## Результаты проверок

| Проверка | Результат |
|---|---|
| `cargo test -p link-app --lib api_proxy` | 1 passed |
| `cargo test -p trackly-app --test app_auth role_endpoint_matrix` | 36 passed, 0 failed |
| `cargo clippy -p link-app --all-targets -D warnings` | зелёный |
| `cargo clippy -p trackly-app --tests -D warnings` | зелёный |
| `cargo fmt --check` (link-app, trackly-app) | зелёный |
| `pnpm --dir ui lint` | зелёный (цепочка дошла до последнего гейта check-ps1-bom, FAIL нет) |
| `pnpm --dir link-ui lint` | зелёный |
| `svelte-check` link-ui | 0 ошибок, 0 предупреждений |
| `svelte-check` ui | 0 ошибок, 0 предупреждений |
| privacy-гейт pre-commit | PASS, 0 нарушений |

Мутации на реальных исходниках, все откачены (`git status` чист от них):
- `Transport(_)` возвращён на `"NETWORK"`: красны Rust-тест (`left: "NETWORK"`, `right: "NETWORK_ERROR"`) и гейт (P3).
- Selftest гейта: три мутанта (резервный код, литерал в Rust, снятый случай 503) обнаружены по P2, P3, P5.
- Роль-матрица: удалён кейс `link_prefs_set_role_matrix`, тест краснеет «маршруты роутера вне роль-матрицы: ["link_prefs_set"]». Снят `im.rs` из sources и добавлена запись EXEMPT, тест краснеет «нет в роутере, запись устарела». Это доказывает, что `im.rs` действительно читается.

`grep` по `'NETWORK'`, `"NETWORK"`, `SERVER_ERROR` в `crates/link-app/src` и `link-ui/src` пуст.

## Отклонения от плана

- Фикстура кроме `case`, `code`, `retryable` содержит поле `input` (вид входа и статус), чтобы Rust-тест мог собрать `RawApiError`.
- Тест `http_routes_covered_by_role_matrix` лежит в suite-бинарнике `app_auth`, а не в отдельной цели `role_endpoint_matrix`. Команды плана `--test role_endpoint_matrix` отдают «no test target», поэтому использован `--test app_auth role_endpoint_matrix`.
- Мутация (а) из плана («переименовать один литерал») недостаточна: литерал `"link_prefs_set"` встречается в функции несколько раз. Вместо этого целиком удалялся кейс.
- Для надёжного RED по Rust сначала была сделана правка, затем мутация возврата `"NETWORK"` показала красный. Отдельного красного прогона до правки не было.

## UNVERIFIED

Живая проверка обрыва связи в Link на Windows (остановка сервера на несколько секунд во время отправки и отметки прочтения) не выполнялась. Остаётся на следующую UAT Link. Проверено только на уровне кодов (Rust-тест, поведенческий гейт общего `isNetworkFailure`).

## Known Stubs

Нет.

## Self-Check: PASSED
