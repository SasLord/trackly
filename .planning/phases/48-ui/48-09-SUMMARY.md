---
phase: 48-ui
plan: 09
subsystem: design-gate
tags: [link, prototype, rename]
requires: [48-08]
provides:
  - роль «Автор» в утверждённом дизайне Link (UI-SPEC, прототип, гейт)
affects: [48 UI plans using role texts]
key-files:
  modified:
    - .planning/phases/46-link-design-gate/46-UI-SPEC.md
    - .planning/phases/46-link-design-gate/prototype/index.html
    - .planning/phases/46-link-design-gate/prototype/README.md
    - .planning/phases/46-link-design-gate/46-APPROVAL.md
    - .planning/phases/46-link-design-gate/46-LINK-DESIGN-SYSTEM.md
    - scripts/check-prototype.mjs
decisions:
  - "Пункт «Сделать Автором» описан в UI-SPEC §6.4.2 как отступление от прототипа (D-14), в прототипе не рисуется"
metrics:
  completed: 2026-12-08
---

# Phase 48 Plan 09: переименование «Создатель» -> «Автор» Summary

Роль называется «Автор» во всём утверждённом дизайне; заморозка прототипа сохранена двухкоммитным порядком (H1 = 04979dd0, затем APPROVAL).

## Commits
- 04979dd0: правки текстов прототипа, README, UI-SPEC, KEY_STRINGS_INDEX
- второй коммит: APPROVAL (новый sha256 index.html 0bb95fad..., «Коммит прототипа: 04979dd0», «Поправка 1»), шапка 46-LINK-DESIGN-SYSTEM.md

## Verification
Все режимы check-prototype (selftest, --final, --contrast, --approval, --privacy) и check-privacy зелёные. rubezh-1.html не менялся.

## Deviations
Для согласования падежей добавлена замена прочих форм основы «Создател-»; в UI-SPEC добавлен перечень серверных системных строк. Внутренние идентификаторы прототипа (`creator`, `askCreator`) не менялись.

## Self-Check: PASSED
