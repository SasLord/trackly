---
phase: 54-editor-tables
fixed_at: 2026-12-26T07:16:13Z
review_path: .planning/phases/54-editor-tables/54-REVIEW.md
iteration: 1
findings_in_scope: 4
fixed: 4
skipped: 0
status: all_fixed
---

# Фаза 54: отчёт об исправлениях по ревью кода

**Исправлено:** 2026-12-26
**Источник:** `.planning/phases/54-editor-tables/54-REVIEW.md`
**Итерация:** 1

**Сводка:** в объёме 4 замечания (WR-01..WR-04), исправлены все 4, пропущенных нет.
Замечания IN-01..IN-06 не трогались.

## Исправлено

### WR-01: старый Link молча стирает таблицу при правке сообщения

**Коммит:** 2b21d2f6
**Статус:** fixed: requires human verification (старый Link вживую не проверялся)
**Файлы:** `crates/trackly-core/src/domain/im_doc.rs`, `crates/trackly-infra/src/repos/im_ops.rs`,
`crates/trackly-app/src/services/im_service.rs`, `crates/trackly-app/src/dto/im.rs`,
`packages/chat/src/stores/edit.svelte.ts`, `ui/scripts/check-chat-edit.mjs`,
`crates/trackly-app/tests/{im_doc_xss,im_mentions,im_mentions_edit}.rs`,
`.github/workflows/release.yml`, `.github/workflows/release-link.yml`, `54-HUMAN-UAT.md` (п. 8.5)

Поле тела запроса `tablesSupported`; его шлёт общий пакет чата, поэтому оно есть и в браузере, и в
Link (прокси `link_api` передаёт аргументы как есть). Если в прежней ревизии была таблица, в новой
нет ни одной и поля нет, сервер отвечает ошибкой «Сообщение с таблицей нельзя изменить в этой
версии Link — обновите приложение». Тест `edit_without_table_support_cannot_drop_table`.

Ограничение: старый Link не показывает текст сервера. Пользователь увидит его общий тост «Не удалось
сохранить изменения. Попробуйте ещё раз.», таблица при этом остаётся цела. Объяснение даёт только
фраза в заметках выпуска.

### WR-02: текст про таблицы вшит в заметки каждого выпуска

**Коммит:** 691be204
**Файлы:** `.github/workflows/release.yml`, `.github/workflows/release-link.yml`, `54-HUMAN-UAT.md` (п. 10.3)

- Trackly: абзац только для версии `1.6.0` и `1.6.0-*`.
- Link: версия не ниже `0.0.15` **и** ещё нет опубликованного (не черновика) релиза `link-v*` не
  ниже `0.0.15`. Простое «не ниже 0.0.15» не истекало бы никогда.

Проверить перед тегом: если выпуск с таблицами получит версию не 1.6.0 (например 1.5.0), абзац в
заметках сервера не появится. Условие Link прогнано локально с подменным `gh`; сами workflow на
GitHub не запускались.

### WR-03: «Информация о сообщении» показывает только текст до таблицы

**Коммит:** 4a12ca80
**Статус:** fixed: requires human verification
**Файлы:** `packages/chat/src/components/MessageInfoModal.svelte`, `54-HUMAN-UAT.md` (п. 7.3, Q1 закрыт)

Выводится `m.bodyText`. Отличие от вида до фазы 54: тогда блок обрезался в две строки, и текст после
таблицы всё равно не был бы виден. Обрезка заменена на `max-height: 160px` с прокруткой.

### WR-04: второй шаг вставки идёт по неперепроверенным позициям

**Коммит:** 518d74c7
**Статус:** fixed: requires human verification
**Файлы:** `packages/chat/src/editor/extensions/tablePaste.ts`, `ui/scripts/check-chat-table.mjs`,
`54-HUMAN-UAT.md` (п. 5.20)

**Отступление от предложенной защиты.** Условие `view.state.doc.eq(plan.first.doc)` ломает вставку:
`linkify` после первого шага вешает ссылки, документ перестаёт совпадать, и таблица с адресом
остаётся строками с табуляцией (это поймал и имеющийся кейс гейта). Вместо него:

- второй шаг отправляется, только если первый не отклонён (`view.state.doc !== before`);
- строки ищутся на актуальном документе: `findRows` по узлам, затем по типу и тексту с выбором
  ближайших к прежнему месту; не нашлись — документ не меняется.

В гейт добавлены три кейса (отклонённый первый шаг, сдвиг позиций плагином, ссылка в таблице) и три
мутанта.

## Гейты

| Проверка | Результат |
|----------|-----------|
| `cargo fmt --all --check` | пройдено |
| `cargo clippy --workspace --all-targets -- -D warnings` | пройдено |
| `cargo test -p trackly-app --test app_server -- im_` | 326 passed, 0 failed |
| `cargo test -p trackly-app --test app_gates -- im_changed_gate::` | 47 passed, 0 failed |
| `pnpm --dir ui lint` | пройдено |
| `pnpm --dir ui exec svelte-check --threshold error` | 0 ошибок, 0 предупреждений |
| `pnpm --dir link-ui lint`, `svelte-check` | пройдено, 0/0 |
| `check-chat-table.mjs`, `check-chat-edit.mjs` с selftest, Node 20.11.0 | пройдено |
| Корневые проверки из `ci-fast.yml` (приватность, изоляция релизов и их selftest) | пройдено |

Полный прогон `cargo test --workspace` не делался. Гейты шли в отдельном worktree на тех же
коммитах, что затем перенесены в `main` через fast-forward.

---

_Исправил: Claude (gsd-code-fixer)_
_Итерация: 1_
