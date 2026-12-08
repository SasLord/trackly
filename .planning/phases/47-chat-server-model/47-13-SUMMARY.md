---
phase: 47-chat-server-model
plan: 13
subsystem: chat-doc-validation
tags: [gap-closure, links, security, parity]
requirements: [RTE-09]
key-files:
  modified:
    - crates/trackly-core/src/domain/im_link.rs
    - ui/src/lib/chat/docSchema.ts
    - scripts/fixtures/chat-doc/cases.json
    - ui/scripts/check-chat-doc-parity.mjs
metrics:
  completed: 2026-12-08
---

# Phase 47 Plan 13: ужесточение грамматики ссылок (WR-05, IN-01)

Грамматика ссылок отклоняет символы, ломающие HTML-атрибут, и обходы запрета loopback-хостов. Rust, JS-зеркало и golden-фикстура дают один вердикт.

## Что сделано

- http(s): `"`, `'`, `<`, `>`, обратная кавычка и `\` в пути, запросе и фрагменте отклоняются. Закодированные `%22` и подобные допустимы.
- mailto, file://, UNC: запрещены `"`, `<`, `>`, обратная кавычка. Апостроф разрешён (O'Brien), это закреплено кейсами фикстуры.
- Loopback: хвостовые точки срезаются, добавлены `0.0.0.0`, `::`, `[::]`, `*.ipv6-literal.net`. Хост из одних точек отклоняется, пустой хост проверяют вызывающие отдельно.
- Остаточный риск NTLM (UNC и file:// на внешний хост) записан в комментарии модуля вместе с входными условиями Фазы 49: полный адрес, подтверждение перехода, href только через DOM.
- Фикстура: +34 кейса `wr05-*` и `in01-*` (было 77, стало 111). `MIN_HREF` поднят до 111.
- Гейт паритета: +2 мутанта зеркала (http без проверки символов, хвостовая точка не срезается), всего 7.

## Коммиты

- 2aa0afbc: Rust-грамматика и фикстура (красная фаза TDD зафиксирована: падал wr05-quote-break).
- Коммит JS-зеркала, гейта и этого SUMMARY: следует отдельным коммитом.

## Проверки

- `cargo test -p trackly-core --lib domain::im_`: 7 passed (включая golden_href_cases и новый trailing_dot_loopback_normalised).
- `node ui/scripts/check-chat-doc-parity.mjs`: PASS, 164 кейса документа и 111 ссылок. `--selftest`: 7 мутантов красные, на Node 24 и Node 20.11.0.
- `pnpm --dir ui lint`: зелёный. svelte-check (`pnpm --dir ui exec svelte-check`): 0 ошибок, 0 предупреждений. Скрипта `pnpm check` в ui нет.
- `cargo fmt --check`, `cargo clippy -p trackly-core --all-targets -- -D warnings`: зелёные.

## Отклонения

- [Rule 1] После добавления проверки пустого хоста в `isLoopbackHost` мутант «file:/// разрешён» перестал краснить гейт (проверка дублировалась). Условие сужено до «хост непустой, а после среза точек пуст», в Rust и JS одинаково; мутант снова несущий.
- Мутационные проверки выполнены самим selftest скрипта (якоря уникальны, проверяет скрипт), ручных правок исходников для мутаций не делалось.

## Открытые вопросы

Остаточный риск NTLM по UNC/file:// принят (T-47-13-02), закрывается UI Фазы 49. Требования не отмечены Complete, STATE.md не менялся.

## Self-Check: PASSED
