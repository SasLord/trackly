---
phase: 56-request-chat-im
plan: 04
subsystem: database
tags: [sqlite, backfill, chat, requests, invariants]
requires:
  - phase: 56-03
    provides: "run_on и старая база legacy_chat_support"
provides:
  - "repos::request_chat_verify: snapshot_before, verify_after (INV-1..INV-8)"
  - "run_on сверяет итог до признака переноса"
affects: [56-30]
tech-stack:
  added: []
  patterns:
    - "Снимок до первой записи, сверка в той же транзакции, порча одной строки в тесте на каждый инвариант"
key-files:
  created:
    - crates/trackly-infra/src/repos/request_chat_verify.rs
    - crates/trackly-infra/tests/request_chat_backfill_verify.rs
  modified:
    - crates/trackly-infra/src/repos/request_chat_backfill.rs
    - crates/trackly-infra/src/repos/mod.rs
    - crates/trackly-infra/tests/request_chat_backfill.rs
    - crates/trackly-infra/tests/legacy_chat_support/mod.rs
    - crates/trackly-infra/tests/suites/infra.rs
key-decisions:
  - "Счётчик «после» считает боевая unread_summary_on, своего SQL в сверке нет"
  - "В ошибке только код INV-N, число расхождений и до пяти id"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 04: Сверка переноса Summary

**`run_on` снимает состояние до первой записи и перед признаком переноса проверяет восемь инвариантов; любое расхождение возвращает ошибку, и вызывающий откатывает всё.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `bd195779` | Снимок, восемь инвариантов, вызов из `run_on` |
| 2 | `07b1756f` | Порча, откат, независимый подсчёт непрочитанного, объём |

## Проверки

| Проверка | Итог |
|---|---|
| `infra_tests`: `request_chat_backfill::` и `request_chat_backfill_verify::` | 37 прошли (25 и 12), 0 упали |
| `load_20k` в `--release`, вручную | **1,98 с** при пороге 30 с: 20 000 сообщений, 2 000 заявок, 20 000 отметок прочтения |
| `app_gates`, 11 гейтов из плана | 183 прошли, 0 упали; у каждого гейта есть `ok` |
| `cargo fmt --check`, clippy `trackly-infra --all-targets -D warnings` | чисто |

Проверка порчей кода: `COUNT(DISTINCT …)` в боевом счётчике заменён на `COUNT(*)` - упали
`split_message_counts_once` и сам перенос с кодом `INV-5`. Замена возвращена.

Каждый из восьми тестов порчи портит по одной строке за раз (по 1-7 случаев) и ждёт свой код;
до порчи та же сверка проходит.

## Deviations from Plan

1. **Не вся порча в `im_*`.** INV-8 касается только старых таблиц, поэтому портится строка `chat_*`;
   в INV-4 три случая из четырёх портят `attachments`.
2. **INV-2 строже плана:** документ разбирается заново и сверяется с `body_text`, потому что в ленте
   виден документ. Проверяются ещё вид сообщения и его заявка.
3. **Второй тест отката** (`mismatch_rolls_everything_back`): ошибки SQL нет, расхождение находит
   сверка внутри `run_on`. Без него потерянный вызов сверки никто бы не заметил.
4. **Тест повтора не дублировался:** `second_run_changes_nothing` из плана 03 уже сравнивает полный дамп.
5. Помощники чтения и дампа перенесены в `legacy_chat_support/mod.rs`: файла не было в списке плана.

## Для следующих планов

- План 30: `run_on` может вернуть `AppError::Internal` с кодом `INV-N`. Текст можно писать в журнал:
  имён и текстов сообщений в нём нет. Транзакцию при ошибке бросает вызывающий.
- `transfer_unverified_on` открыта только тестам (`#[doc(hidden)]`); боевой код зовёт `run_on`.
- INV-8 сверяет число строк и наибольший номер (у `chat_reads` и `chat_mutes` это `rowid`), а не содержимое.

## Не проверено

- Перенос настоящей рабочей базы: проверены только вымышленные данные.
- Время измерено на машине разработки (Apple Silicon); на Windows с обычным диском может быть дольше.
- В `load_20k` нет сообщений с числом файлов больше 10 и нет заглушений: их проверяет обычная фикстура.
- Запуск из приложения: его подключает план 30. Весь workspace не гонялся.
- RCH-03 не отмечено Complete: его ещё закрывают следующие планы.

## Self-Check: PASSED

Файлы и оба коммита на месте.
