---
phase: 47-chat-server-model
plan: 14
subsystem: chat-doc-validation
tags: [gap-closure, spoofing, bidi, parity]
requirements: [RTE-09, CHT-02]
key-files:
  modified:
    - crates/trackly-core/src/domain/im_doc.rs
    - crates/trackly-core/src/domain/im.rs
    - ui/src/lib/chat/docSchema.ts
    - scripts/fixtures/chat-doc/cases.json
    - ui/scripts/check-chat-doc-parity.mjs
metrics:
  completed: 2026-12-08
---

# Phase 47 Plan 14: bidi и невидимые символы (WR-04, IN-02)

Валидатор документа и название комнаты отклоняют bidi-управляющие и невидимые символы. ZWJ (U+200D) разрешён ради составных эмодзи.

## Что сделано

- `pub fn is_spoofing_char` в im_doc.rs: U+061C, U+200B, U+200C, U+200E, U+200F, U+202A..202E, U+2060..2064, U+2066..2069, U+FEFF. Используется в `check_text` (text и label, код `control_char` прежний), в проверке `char` эмодзи (`bad_emoji`) и в `normalize_room_title` (сообщение «В названии недопустимые символы» прежнее).
- JS-зеркало `isSpoofingCp` с тем же перечнем в docSchema.ts.
- Фикстура: +9 кейсов (8 reject: text rlo/zwsp/bom/isolate/word-joiner/lrm, подпись упоминания, эмодзи; 1 ok: составное эмодзи через ZWJ). Невидимые символы только экранами `\uXXXX`.
- Гейт паритета: MIN_OK 25 -> 41, MIN_REJECT 60 -> 132 (фактические числа); +2 мутанта (проверка снята; ZWJ добавлен в набор), всего 9.
- IN-02: комментарий V063 не правился (контрольная сумма refinery). Верное утверждение записано в doc-комментарии `norm_fts`.

## Входное условие Фазы 50 (IN-02)

Регистр при поиске сворачивает токенайзер FTS5 trigram (`case_sensitive 0` по умолчанию); `ё=е` делает Rust-функция `norm_fts`. Комментарий в V063 в части «norm_fts сворачивает регистр» неточен.

## Коммиты

- 9a6e0545: Rust (предикат, check_text, эмодзи, название комнаты, комментарий norm_fts) и фикстура. Красная фаза TDD зафиксирована: падал `rj-text-bidi-rlo`.
- Коммит JS-зеркала, гейта и этого SUMMARY: следует отдельным коммитом.

## Проверки

- `cargo test -p trackly-core --lib domain::im`: до правки 21 passed / 1 failed (golden_chat_doc_fixture), после 23 passed (включая новый `room_title_rejects_spoofing_chars_allows_zwj`).
- `node ui/scripts/check-chat-doc-parity.mjs`: PASS, 173 кейса документа и 111 ссылок; `--selftest`: 9 мутантов красные. На Node 24 и на nvm v20.11.0.
- `pnpm --dir ui lint`: зелёный. `pnpm --dir ui exec svelte-check`: 0 ошибок, 0 предупреждений (скрипта `pnpm check` нет).
- `cargo fmt --check`, `cargo clippy -p trackly-core --all-targets -- -D warnings`: зелёные.
- V063 не изменялась; литеральных невидимых символов в cases.json нет (grep пуст).

## Отклонения

Нет. Мутант для ветки эмодзи в зеркале не добавлялся (план требовал два мутанта); эмодзи-ветка покрыта кейсом `rj-emoji-rlo`, но снятие проверки именно в эмодзи гейт мутантом не доказано.

## Открытые вопросы

Гомоглифы и ZWJ приняты (T-47-14-04, T-47-14-05). Подмена подписи на ФИО из users — план 47-15. Требования не отмечены Complete, STATE.md не менялся.

## Self-Check: PASSED
