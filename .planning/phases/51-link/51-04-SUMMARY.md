---
phase: 51-link
plan: 04
subsystem: chat-notifications
tags: [policy, gate, notifications]
requires: []
provides: [decideNotify, nextSound, unreadConvCount, rowBadges, cardModel, stackView, foldBurst, summarize, systemText]
affects: [51 notification UI plans]
key-files:
  created:
    - packages/chat/src/policies/notifyPolicy.ts
    - packages/chat/src/policies/notifyBadge.ts
    - packages/chat/src/policies/notifyCards.ts
    - ui/scripts/check-chat-notify-policy.mjs
    - ui/scripts/fixtures/chat-notify/cases.json
  modified:
    - ui/package.json
requirements-completed: []
completed: 2026-12-17
---

# Phase 51 Plan 04: Политика уведомлений Summary

Чистая (без DOM и рун) политика уведомлений: решение show/канал/липкость/звук, звук с интервалом 3 с, счёт бесед и значки строки, модель карточек, стопка, свёртка, сводка и тексты системного уведомления; поведенческий гейт с 15 мутантами (удаление и перестановка).

## Commits
- Политика решения, звука, счёта бесед (notifyPolicy.ts, notifyBadge.ts)
- Модель карточек и тексты (notifyCards.ts)
- Гейт check-chat-notify-policy + фикстура + строка в lint

## Verification
- `--selftest` и боевой запуск зелёные на Node 24 и Node 20.11.0; check-lint-selftest-wiring и check-gate-coverage зелёные; svelte-check 0 ошибок; prettier и eslint-workspaces чистые.
- Мутация перестановки: R-ENABLED перенесён после ветки реакции, гейт краснеет (P2).
- Якоря мутаций проверяются на уникальность (ровно одно вхождение).

## Deviations
- Добавлены маркеры R-REACT-CATCHUP (реакция в догонке молчит) и B-OPEN; в бейдже реакций заглушённой беседы rowBadges отдаёт reactionMuted.
- Полный `pnpm lint` не запускался (только затронутые гейты).

## Self-Check: PASSED
