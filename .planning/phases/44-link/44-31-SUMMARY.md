---
phase: 44-link
plan: 31
subsystem: link-docs-gates
tags: [gap-closure, docs, gates, human-verify]
requires: [44-21, 44-22, 44-23, 44-24, 44-25, 44-26, 44-27, 44-28, 44-29, 44-30]
key-files:
  modified:
    - docs/LINK-CLIENT.md
    - .planning/phases/44-link/44-VALIDATION.md
metrics:
  tasks_done: 2
  tasks_total: 4
  completed: pending-human
---

# Phase 44 Plan 31: документация G-2..G-5, сплошные гейты, живая проверка (статус: ожидает человека)

Документация и сплошной прогон ci-full зелёные; живая проверка G-1..G-6 на Windows ожидает пользователя.

## Tasks

1. Документация администратора — commit 2cc02504. В docs/LINK-CLIENT.md: вкладка «Компьютеры», запрет в любой момент, автоснятие красного экрана (опрос 30-60 с, «Проверить сейчас»), раздел «Как переподключить компьютер» (что стирается, машинный link.toml, старая запись остаётся и запрет не переносится, ручной способ), адрес кода из SAN, сервер выключен при отсутствующем сертификате.
2. Сплошные гейты — commit 814ce3a9 (итог в 44-VALIDATION.md, блок «Закрытие пробелов G-1..G-6»). Всё зелёное: privacy/write-site/release-isolation, ui svelte-check/build/lint (в т.ч. Node 20.11.0), link-ui lint/svelte-check/build, fmt, clippy -D warnings, cargo test link-proto/trackly-core/trackly-infra/link-app и trackly-app (lib 466 + все сюиты), 0 failed.
3. Живая проверка G-1..G-6 на Windows — **passed** по собственному сообщению пользователя (2026-12-01, «Всё хорошо»). Попутные находки G-7..G-10 исправлены коммитом 753ed97a и подтверждены пользователем на macOS (2026-12-02).
4. Запись результатов в 44-HUMAN-UAT.md — выполнена оркестратором (2026-12-02). Пункты 12, 17, 18, 19 не проверены → LNK-03, LNK-05, LNK-11 остаются Pending.

## Deviations from Plan

- В плане указаны `pnpm build` в корне и `pnpm --dir ui check`; таких скриптов нет, использованы `pnpm --dir ui build` и `pnpm --dir ui svelte-check` [Rule 3, без изменения гейтов].
- ROADMAP.md не обновлялся: план не завершён до человеческой проверки.

## Self-Check: PASSED (задачи 1-2); план в целом открыт
