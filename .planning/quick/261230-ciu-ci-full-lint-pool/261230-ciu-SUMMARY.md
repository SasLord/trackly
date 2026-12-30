---
phase: quick-261230-ciu
plan: 01
status: complete
completed: 2026-12-30
---

# 261230-ciu: проверки интерфейса пулом и отдельной job

ci-full снимался по таймауту 75 минут во время `pnpm lint` (292 шага по одному, 42 минуты),
а `procmon` из-за этого пропускался.

- `ui/scripts/_lint-pool.mjs` (`pnpm lint:pool`): шаги из `scripts.lint` по 4 сразу; три гейта,
  пишущие временные каталоги в дерево, после пула по одному. `scripts.lint` не менялся.
- ci-full: job `ui` (ubuntu, macos). Имена `matrix (...)` и `procmon (windows-latest)` прежние,
  `procmon` ждёт только `matrix`. ci-fast: такая же job `ui`.
- Новые job читают кеш cargo job `matrix` / `fast` и свой не пишут (лимит 10 ГБ почти выбран).

## Проверено

- Шагов до 292, после 292; списки выполненного и `scripts.lint` совпали построчно.
- Сломанный шаг (`check-about-attribution`, код 7) на отдельной ветке: выполнено 292 из 292,
  красных 2, job красная (прогон 52654417762). Ветка удалена.
- Lint в CI на ubuntu: 17,5 минуты вместо 42; job `ui` целиком 23 минуты.
- Итог ci-full на ветке: https://github.com/SasLord/trackly/pull/2

## Замечено

- macOS-раннер GitHub может не выдать («job was not acquired», 15 минут): job снимается, не
  начавшись, и `procmon` пропускается. Помогает `gh run rerun <id> --failed`.
