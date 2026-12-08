---
phase: 47-chat-server-model
plan: 15
subsystem: chat-send-path
tags: [gap-closure, crlf, mention-label, validation-messages]
requirements: [CHT-02, RTE-09]
key-files:
  modified:
    - crates/trackly-core/src/domain/im_doc.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/im_doc_xss.rs
metrics:
  completed: 2026-12-08
---

# Phase 47 Plan 15: CRLF, поле ошибки, серверная подпись упоминания (WR-02, IN-05, WR-04)

## Что сделано

- WR-02: в ветке `text` `\r\n` и одиночный `\r` заменяются на `\n` до trim, проверки длины и валидации. Путь `doc` строгий, как был (CR в text-узле отклоняется).
- IN-05: поле ошибки `text` для текстовой ветки, `doc` для документа; пользователю уходит `DocError.message` без машинного кода, код пишется в `tracing::debug!` (без содержимого). Сообщение `bad_json` было англоязычным текстом serde, теперь русское; коды не менялись.
- WR-04 (вторая половина): `im_doc::relabel_mentions` (чистая функция): для user подпись из справочника (очистка от управляющих и spoofing-символов, до 100 знаков, пусто -> «пользователь»), для all -> «все», неизвестный пользователь -> код `mention_user_unknown`; результат заново проходит `validate_doc`. В `send_request` вызывается в писателе после проверки участников, имена читаются одним запросом `users WHERE id IN (...)`; упоминаний нет -- ветка пропускается.

## Коммиты

- f0a41a8d: WR-02 + IN-05
- e349b3f7: WR-04 (relabel_mentions, писатель, тесты)

## Проверки (запущено)

- Красная фаза зафиксирована: CRLF-тест падал на прежнем коде (400 `control_char` с field `doc`); тест подписи упоминания падал при отключённой подстановке (временная правка, снята).
- `cargo test -p trackly-core --lib domain::im_doc`: 8 passed (3 новых unit).
- `cargo test -p trackly-app --test app_server im_`: 106 passed (2 новых теста в im_http).
- `cargo test -p trackly-app --test app_gates im_`: 35 passed.
- `node ui/scripts/check-chat-doc-parity.mjs`: PASS, 173/111, 0 расхождений. cases.json не менялась.
- `cargo fmt --check`, `cargo clippy -p trackly-core -p trackly-app --all-targets -- -D warnings`: зелёные.
- `pnpm --dir ui lint` и svelte-check: не запускались (ui/ не менялась).

## Отклонения

- [Rule 1] `im_doc_xss::fixture_corpus_through_im_send` сверял `bodyText`/длину с фикстурой, а у документов с упоминаниями проекция теперь содержит подпись сервера. Сравнение plainText/plainLength пропускается для документов с упоминаниями (фикстура описывает чистую валидацию и не менялась). Остальные проверки кейса (канонична ли строка, число сообщений) сохранены.
- Существующие ассерты на текст с кодом `control_char` отсутствовали, править их не потребовалось.

## Открытые вопросы

Нет новых. Мутационная проверка не требовалась планом. Требования не отмечены Complete, STATE.md не менялся.

## Self-Check: PASSED
