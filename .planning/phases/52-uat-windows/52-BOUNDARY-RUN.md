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
