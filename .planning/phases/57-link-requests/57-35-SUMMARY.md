---
phase: 57-link-requests
plan: 35
subsystem: testing
tags: [validation, ci, cargo-test, lint, node20, mutation]
requires: ["57-34"]
provides:
  - "полный прогон проверок CI на macOS на коммите 3f7b76b2"
  - "57-VALIDATION.md: строка на каждую из 87 задач планов 01-34"
  - "порча каждого из 38 изменённых гейтов"
  - "список живой проверки без повторов для плана 36"
affects: [57-36]
tech-stack:
  added: []
  patterns:
    - "Порча исходников делается в копии репозитория вне дерева: рабочее дерево не меняется"
key-files:
  created: []
  modified:
    - .planning/phases/57-link-requests/57-VALIDATION.md
key-decisions:
  - "LRQ-* и RCH-07 остаются Pending до живой проверки (план 36)"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 35: Полный прогон Summary

**Проверки CI, которые можно выполнить на macOS, зелёные на одном коммите `3f7b76b2`: 5197 тестов без падений, 318 шагов `ui lint` из 318 под Node 24 и под Node 20. Код не менялся.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | нет | статические проверки и порча гейтов, файлы не менялись |
| 2 | `0a771de6` | карта `57-VALIDATION.md` |

## Проверки

| Проверка | Итог |
|---|---|
| `pnpm install --frozen-lockfile` | код 0 |
| `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets -- -D warnings` | код 0, предупреждений нет |
| Сборки `ui` и `link-ui` | код 0, изменений в `git status` нет |
| `svelte-check` | `ui` 1698 файлов, `link-ui` 669: 0 ошибок, 0 предупреждений |
| 13 запусков корневых гейтов из ci-fast, в том числе приватность с хэшами | код 0 |
| Самопроверка `_lint-pool` | код 0 |
| `ui lint:pool`, Node 24.21 | 318 из 318, красных 0, 605 с (до фазы 300 шагов) |
| `link-ui lint`, Node 24.21 | 14 шагов, код 0, 181 с |
| `ui lint:pool`, Node 20.11 | 318 из 318, красных 0, 640 с |
| `link-ui lint`, Node 20.11 | 14 шагов, код 0, 195 с |
| Тесты workspace | 51 бинарник, 52 процесса: 5197 прошли, 0 упали, 11 ignored |
| Doc-тесты | код 0; их три, все ignored |
| `feed_and_search_speed`, `--release` | прошёл; самый долгий вызов - счётчики Администратора, 179 мс при пороге 300 |
| `v081_on_copy_of_v80`, `--release` | прошёл, V081 за 7 мс |
| `load_20k`, `--release` | прошёл, перенос 20 000 сообщений за 2,04 с |
| `cargo build --release -p trackly-app` | собрано |

В каждом процессе число выполненных тестов сверено со списком `--list`. Повторов не понадобилось.

**Число тестов.** До фазы 5138, стало 5208: добавлено 72, убрано 2. «До фазы» посчитано сравнением исходников, базовый коммит не собирался. Убраны `api_name_rejects_every_request_chat_route` (Link теперь ходит на эти маршруты) и `tooltip_counts_conversations_with_declension` (подсказка трея считает и заявки), их заменили новые. Ignored стало 11 вместо 9: добавились две ручные проверки стенда, обе запущены отдельно, см. таблицу.

**Внешние пакеты.** `Cargo.lock` не изменился. В `pnpm-lock.yaml` добавлен только пакет репозитория `@trackly/requests`.

## Node 20

Под 20.11.0 пройдены все шаги обоих `lint`, то есть все новые и изменённые гейты вместе с самопроверками.

- **Новые (12):** `check-link-request-notify`, `check-lk-controls`, `check-lk-icons`, `check-new-request-toast`, `check-request-form-rules`, `check-request-search-store`, `check-requests-api`, `check-requests-feed-store`, `check-trackly-request-search`; в `link-ui`: `check-link-requests`, `check-link-requests-lifecycle`, `check-link-two-threads`.
- **Изменённые (38):** перечислены в таблице порчи.

## Таблица порчи

Изменённые гейты взяты из `git diff` от `10e0cbba` по `ui/scripts` и `link-ui/scripts`. Каждый запускался без `--selftest` на испорченном файле.

**Сделано этим планом:** 33 порчи, 25 гейтов, все красные. До порчи каждый гейт был зелёным. Порча шла в копии репозитория.

| Гейт | Файл | Порча | Красное |
|---|---|---|---|
| `check-request-investigation` | `requests/labels.ts` | другая подпись типа | R4 |
| то же | `requests/chat/threadTexts.ts` | другой заголовок «не перенесена» | R3 |
| `check-request-prefill` | `RequestFormModal.svelte` | тост без проверки `prefill` | P4 |
| `check-group-vocabulary` | `requests/form/requestForm.ts` | «группа» вне разрешённого оборота | да |
| то же | `RequestFormModal.svelte` | разрешённый оборот на прежнем месте | да |
| `check-request-statebar` | `requests/labels.ts` | «В ремонте» названо «В сервисе» | B1, B4, B6 |
| `check-device-status-labels` | `requests/chat/stateBar.ts` | подпись статуса по номеру | A |
| `check-request-flow` | `requests/form/requestForm.ts` | нет текста «Нет доступных принтеров» | F |
| то же | `RequestFormModal.svelte` | текст не показан | F |
| `check-request-create-idempotency` | `requests/form/submitRequest.ts` | новый id на каждую попытку | I4, I5 |
| то же | `RequestFormModal.svelte` | отправка мимо `createSubmitter` | I6 |
| `check-request-search` | `chat/MessageSearchResults.svelte` | о сбое не сказано | Q3 |
| то же | `chat/SidebarPanel.svelte` | поиск с одного знака | Q4 |
| `check-request-notify` | `chat/policies/notifyPolicy.ts` | повод не проверяется | N5 |
| то же | `requests/notify/messages.ts` | уведомляет о своём | N1 |
| `check-request-access` | `sessionAccess.ts` | поздний ответ о прежнем пользователе принят | S |
| `check-avatar-notice` | `link-ui/notifyBridge` | щелчок не открывает профиль | N7 |
| `check-chat-browser-notify` | `notifyPrefs.ts`; `chatNotify` | общий выключатель не читается; щелчок прежнего пользователя | B8, B14; B14 |
| `check-chat-notifier-behavior` | `chat/notifier` | выключенное упоминание показано упоминанием | K18 |
| `check-chat-notify-policy` | `notifyPolicy.ts` | заявка берёт группу «Чат» | P19 |
| `check-chat-open-context` | `chat/notifier` | кадр заявки принят чатом | O14 |
| `check-chat-read-tracker` | `chat/readTracker` | владелец ленты не учитывается | T16 |
| `check-chat-search` | `chat/ComposeButton.svelte` | нет `aria-label` | C1 |
| `check-chat-shell` | `chat/ChatShell.svelte` | беседа закрыта мимо сессии | L7 |
| `check-mode-sync-effect` | `chatmod/modeStore` | режим прежнего пользователя не забыт | S10 |
| `check-link-prefs-mirror` | V081 | выбор реакций не перенесён | M3 |
| `check-workspace-boundaries` | `requests/labels.ts`; `chat/host.ts` | kit-тост; импорт заявок из чата | B7; B7 |
| `check-link-layout` | `link-ui/App.svelte` | данные прежнего пользователя не сброшены | L9 |
| `check-link-moderation` | `link-ui/App.svelte` | вкладка монтируется по условию | LM2 |
| `check-link-notify` | `link-ui/notifyBridge` | другая цель системного щелчка | N13 |
| `check-link-state` | `link-ui/App.svelte` | настройка не сброшена при отзыве | S6 |

**Сделано раньше, остальные 13 гейтов:** таблицы в SUMMARY названных планов.

| Гейт | План | Красное |
|---|---|---|
| `check-history-labels` | 11 | H1, H7 |
| `check-request-chat-frames` | 11, 13, 14 | F1, S1; S3; S1, S2, S6 |
| `check-request-chat-tab` | 11, 13, 14 | падение; L1, J1; падение |
| `check-chat-ui` | 11, 13, 14 | C7; C11; C6 |
| `check-employee-api` | 11, 13, 14, 21 | найден закрытый или неизвестный вызов |
| `check-chat-moderation` | 13, 14 | M29 |
| `check-unread-store-behavior` | 14 | U16 |
| `check-user-scoped-reset` | 14 | A |
| `check-attachments-block` | 21 | G2, G4, G5 |
| `check-chat-media` | 21 | K3 |
| `check-avatar-ui`, `check-employee-status-toast`, `check-my-requests-compact` | 13, 14 | падение |

У последних трёх порча показывает только, что заглушка стоит на нужном пути: переехавший код они не исполняют. У `check-employee-status-toast` и `check-my-requests-compact` есть ещё мутанты в самопроверке.

`check-gate-coverage` тоже краснеет на пропавшие файлы пакета (планы 11, 13, 14); его скрипт не менялся, изменён только эталон.

## Отличия от CI

- CI запускает тесты одной командой `cargo test --workspace`, здесь те же бинарники запущены напрямую, `tx_atomicity_gate` своим процессом, doc-тесты отдельно.
- CI берёт последний Node 20, здесь 20.11.0. Сборки и `svelte-check` шли только под Node 24.
- Линковка с `DEVELOPER_DIR=/Library/Developer/CommandLineTools`, как в `docs/TESTING.md`.

## Deviations from Plan

- Порча не ограничена планами 11-15, 21, 22 и 27: проверены все изменённые гейты, в том числе из планов 01, 09, 10, 18, 28-33.
- Три мои первые порчи были неудачны и заменены. Одну `check-device-status-labels` не ловит по замыслу: ему нужна пара «номер - подпись». У `check-chat-open-context` был указан не тот файл. Дочитывание длинной истории в `messages.ts` проверяет не `check-request-notify`, а `check-link-request-notify` [NR21].
- `app_gates` запущен дважды: в пуле двумя процессами и отдельной командой из проверки плана. Оба раза 437 прошли, 1 ignored.
- Первый запуск `load_20k` не собрался (код 101): `bash` из PATH здесь собран под x86_64, и компилятор C запустился через Rosetta. Из родной оболочки собрался и прошёл; код ни при чём, остальные запуски cargo шли через `/bin/bash`.

## Не проверено

- Linux, Windows и шаг `procmon`: покажет CI после push.
- Тест на запасную ветку `reuse_or_create_pending_registration` (план 02) не написан: она срабатывает, только если заявка исчезла между чтением и записью.
- Всё из списка ниже.

## Живая проверка (для 57-36)

Собрано из раздела 4 `57-STAND-CHECK.md` и «Не проверено» всех SUMMARY. В скобках - пункт чекпоинта 57-36.

1. Link на Windows с настоящим сервером: вкладки, список, карточка, чат, поиск, подача, отмена, заглушение (2-8, 10-16, 22).
2. Вложения в Link: окно выбора, перетаскивание из проводника, вставка из буфера, просмотр, видео, сохранение на диск, удаление и восстановление (9).
3. Трей: подсказка, точка и число; окно над треем, системное уведомление, звук (17, 18, 20).
4. Щелчок по уведомлению открывает нужную вкладку и место, фокус в окне правильный (19).
5. Обрыв связи, когда Link в трее: сводка одна. Её срок 5 с система может растянуть (21).
6. Чат одной заявки в Link, браузере и десктопе одновременно (10).
7. Десктоп Trackly: поиск, чат заявки, вложения после выноса логики, уведомление ОС (10, 17, 23; вложения отдельным пунктом не названы).
8. Форма подачи в Trackly, в браузере и десктопе: логика отправки теперь общая с Link (нет в 57-36).
9. Поводы и заглушение: выбор в Link действует в Trackly и наоборот, состав групп у трёх ролей (16, 25).
10. Поиск «Чата» без заявок и вид боковой панели (24).
11. Вход по AD, выход и вход другим в Link и в Trackly: чужих данных на экране нет (нет в 57-36).
12. Прежний Link с новым сервером и новый Link с прежним сервером (нет в 57-36).
13. Сотрудник с закреплённым устройством: список в форме ремонта и присоединение (13).
14. Вид в трёх направлениях и двух темах, малое окно, новые иконки (26).
15. Масштаб 200% и скринридер (нет в 57-36).
16. Ctrl+Enter в форме и поле, потеря фокуса окном при открытом списке, список над полем (нет в 57-36).
17. Переход из поиска к сообщению, которое успели удалить: «Сообщение недоступно» (нет в 57-36).
18. Обновление копии настоящей базы до V081: поводы реакций прежние (1, 25).
19. Много настоящих Link сразу: нагрузку давали HTTP-запросы трёх учётных записей (нет в 57-36, на одном компьютере не проверить).
20. WKWebView: Trackly и Link на macOS (нет в 57-36, там только Windows).

Отложенные 261230-prg и U-1 уже стоят в 57-36 пунктами 27 и 28.

## Следующему плану

- **36:** в чеклисте 28 пунктов, пункты 8, 11, 12, 15-17, 19 и 20 этого списка в него не входят. Добавить их или оставить непроверенными, решать до сборки: проверка плана 36 ждёт ровно 28 строк `pending`.
- LRQ-* и RCH-07 остаются Pending.

## Known Stubs

Нет.

## Self-Check: PASSED

Карта и коммит `0a771de6` на месте, все 34 плана в карте есть, строк в ожидании нет.
