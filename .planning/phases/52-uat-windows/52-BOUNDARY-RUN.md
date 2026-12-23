# Протокол рубежа фазы 52 (план 52-28)

Дата: 2026-12-22. Только команды, счётчики и вердикты.

## Не-cargo гейты

| Команда | Результат | Заметка |
|---------|-----------|---------|
| pnpm --dir ui build | код 0 | реальный ui/dist для тестов trackly-app |
| pnpm --dir ui lint (Node 24.21) | код 0 | все check-*.mjs: selftest и основной прогон |
| pnpm --dir ui lint (Node 20.11, CI-паритет) | код 0 | через nvm |
| pnpm --dir ui exec svelte-check | 0 ошибок, 0 предупреждений | 1112 файлов, отдельная строка |
| pnpm --dir link-ui lint | код 0 | |
| pnpm --dir link-ui exec svelte-check | 0 ошибок, 0 предупреждений | 368 файлов, отдельная строка |
| pnpm --dir link-ui build | код 0 | |
| node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256 | PASS, 0 нарушений | |
| node scripts/audit-artifacts-privacy.mjs --scope phase52 | сначала 6 находок, после правки 0 (98 файлов) | см. таблицу правок |
| node scripts/audit-artifacts-privacy.mjs --report | не блокирует, 4472 файла | FIO 621, IPV4 168, FQDN 777, HEX40 6, SPN 3, HOST 411 |

## Rust

| Команда | Результат |
|---------|-----------|
| cargo fmt --all -- --check | код 0 |
| cargo clippy --workspace --all-targets -- -D warnings | код 0 |
| TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test --workspace --no-fail-fast -- --test-threads=1 | код 0, 53 набора: passed 4380, failed 0, ignored 9; около 470 с |

Строк с chatmod_ в выводе: 97 (требование не менее 30); тестов im_purge / im_rooms_admin в выводе: 21.

## Красное и исправления

| Что было красным | Причина | Исправление | Повторный результат |
|------------------|---------|-------------|---------------------|
| аудит --scope phase52: 3 FIO в chatmod_attachments.rs, 2 в chatmod_author_assign.rs | вымышленные ФИО не из белого списка | замена на имена из белого списка; для проверки ё=е в chatmod_author_assign использовано имя без инициалов | 0 находок; тесты в сплошном прогоне зелёные |
| аудит --scope phase52: 1 FQDN в chatmod_purge_delivery.rs | ложное срабатывание на вызове local_addr | вызов через путь типа | 0 находок |

Белый список аудита не расширялся. Освобождения в гейтах не добавлялись, файлы гейтов и матриц не менялись. Правки только в трёх тестовых файлах (коммит 124da9f7); общий код не затронут, сплошной прогон выполнен уже с ними.

## Вердикт

Зелёный. Последний сплошной прогон: passed 4380, failed 0, ignored 9.

## Рубеж после D-25

Дата: 2026-12-23. План 52-51. Проверенный код: HEAD 44d36e2e, рабочее дерево чистое. Только команды, счётчики и вердикты.

### Не-cargo гейты

| Команда | Node 24.21 | Node 20.11 | Заметка |
|---------|------------|------------|---------|
| pnpm install --frozen-lockfile | код 0 | — | |
| pnpm --dir ui exec vite build | код 0 | — | реальный ui/dist для тестов trackly-app |
| pnpm --dir ui lint | код 0 (773 с) | код 0 (806 с) | все check-*.mjs: selftest и основной прогон |
| pnpm --dir ui exec svelte-check --fail-on-warnings | 0 ошибок, 0 предупреждений (1445 файлов) | 0 / 0 (1445) | на 20.11 только с --experimental-detect-module, см. ниже |
| pnpm --dir link-ui lint | код 0 | код 0 | включая check-link-moderation |
| pnpm --dir link-ui svelte-check | 0 / 0 (509 файлов) | 0 / 0 (509) | |
| pnpm --dir link-ui build | код 0 | код 0 | |
| check-privacy.selftest, check-write-site-gate-untouched --selftest | код 0 | код 0 | |
| check-release-isolation (selftest и прогон), check-link-no-channel-words (selftest и прогон) | код 0 | код 0 | |
| check-prototype: --selftest, --final, --contrast, --approval, --ds-coverage, --privacy | код 0 | код 0 | LINK_PHASE_DIR=.planning/phases/46-link-design-gate |
| check-privacy --hashes scripts/privacy-tokens.sha256 | PASS, 0 нарушений | — | |
| audit-artifacts-privacy --scope phase52 | 133 файла, находок нет | — | |
| audit-artifacts-privacy --report | не блокирует, код 0 | — | |

### Rust

| Команда | Результат |
|---------|-----------|
| cargo fmt --all -- --check | код 0 |
| cargo clippy --workspace --all-targets -- -D warnings | код 0 |
| TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test --workspace --no-fail-fast -- --test-threads=1 | код 0, 54 набора: passed 4402, failed 0, ignored 10; 349 с вместе с компиляцией |

Префикс DEVELOPER_DIR=/Library/Developer/CommandLineTools. Против прогона 52-28: passed +22, наборов +1, ignored +1 (стенд stand_moderation, запускается вручную). Строк с chatmod_ в выводе: 105; тестов im_purge / im_rooms_admin: 21.

### Сбои окружения (не код, исправлений не потребовали)

| Что было красным | Причина | Что сделано |
|------------------|---------|-------------|
| первый запуск clippy и cargo test: сборка aws-lc-sys и линковка | конвейер запущен Intel-версией bash из /usr/local/bin (Rosetta), cc не загрузил arm64-инструменты Xcode | повтор через arch -arm64 /bin/bash, код 0 |
| svelte-check ui на Node 20.11.0: 102 ошибки «Unexpected token 'export'» | packages/svelte.config.js — ESM вне пакета с type: module; 20.11 не распознаёт такой файл сам. CI берёт Node 20.20.2, где тот же шаг ci-full на origin/main зелёный (0 / 0) | повтор с --experimental-detect-module: 0 / 0; код не менялся |

Изменений в коде, гейтах и белых списках нет.

### Не проверено

UNVERIFIED: «Модерация» в запущенном Trackly Link глазами не проверялась; стенд stand_moderation и Link на macOS не запускались. Живая проверка — B-27…B-36, план 52-35.

cargo build --release -p trackly-app (шаг ci-full) этим планом не выполнялся. 44 коммита после origin/main в CI не проверялись (не запушены).

### Вердикт

Зелёный. Последний сплошной прогон: passed 4402, failed 0, ignored 10.
