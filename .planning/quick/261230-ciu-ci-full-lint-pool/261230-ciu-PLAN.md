---
phase: quick-261230-ciu
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - .github/workflows/ci-full.yml
  - .github/workflows/ci-fast.yml
  - ui/scripts/_lint-pool.mjs
  - ui/package.json
autonomous: true
requirements: []
must_haves:
  truths:
    - "ci-full завершается зелёным целиком, включая procmon"
    - "Число шагов lint до и после одинаково (292), список берётся из scripts.lint"
    - "Любой красный шаг роняет запуск"
    - "procmon не зависит от проверок интерфейса"
---

<objective>
ci-full снимался по таймауту 75 минут: `pnpm lint` (292 шага по одному) занимает 42 минуты
после 25 минут `cargo test`. Ни одну проверку не убирать и не ослаблять.
</objective>

<tasks>
1. `ui/scripts/_lint-pool.mjs`: пул из 4, список из `scripts.lint`, три гейта, пишущие в дерево,
   по одному после пула; `--selftest`; скрипт `lint:pool`. `scripts.lint` не меняется.
2. ci-full: job `ui` (ubuntu, macos) со svelte-check, lint, link-ui lint; имена `matrix (...)`
   и `procmon (windows-latest)` прежние, `procmon` ждёт только `matrix`.
3. ci-fast: те же проверки и сборка Link в отдельной job `ui`.
</tasks>

<verification>
Selftest раннера, подсчёт шагов, запуск со сломанным шагом, зелёный ci-full на ветке.
</verification>
