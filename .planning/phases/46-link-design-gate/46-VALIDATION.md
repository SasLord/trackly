---
phase: 46
slug: link-design-gate
status: approved
nyquist_compliant: true
wave_0_complete: true
created: 2026-12-05
---

# Phase 46 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Фаза без кода продукта: автоматикой проверяются структура, автономность и приватность прототипа;
> облик и «проходит без пояснений» — только человеком (рубежи 1 и 2). Источник — `46-RESEARCH.md`
> §«Validation Architecture» (V-01…V-14) и Addendum (ограничения артефакта).

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Node-скрипт без зависимостей `scripts/check-prototype.mjs` (Wave 0) + существующий `scripts/check-privacy.mjs` |
| **Config file** | none — Wave 0 installs |
| **Quick run command** | `node scripts/check-prototype.mjs .planning/phases/46-link-design-gate/prototype/index.html` |
| **Full suite command** | `node scripts/check-prototype.mjs --all && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` |
| **Estimated runtime** | ~5 seconds (без необязательного Playwright-прогона V-12) |

---

## Sampling Rate

- **After every task commit:** Run quick run command на изменённом файле прототипа (V-01…V-05, V-10)
- **Before every commit:** V-06 + V-07 (приватность — жёстко, до коммита)
- **After every plan wave / before every рубеж:** Full suite + V-09 (контраст) + V-12, если харнесс есть
- **Before `/gsd-verify-work`:** Full suite green + V-13 (ответы пользователя) + V-14 (`46-APPROVAL.md`)
- **Max feedback latency:** 10 seconds

---

## Per-Task Verification Map

Требований v1.5 фаза не закрывает; проверки привязаны к решениям D-NN и поверхностям UI-SPEC.
Task ID: V-01…V-05, V-07…V-11, V-14, V-15 реализованы в плане 46-01, selftest с мутантами - в плане 46-02 (задача 1); V-12/V-13 - рубежи в планах 46-13/46-14.

| Check | Decision | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|-------|----------|------------|-----------------|-----------|-------------------|-------------|--------|
| V-01 нет внешних ссылок/загрузок | D-01 | T-46-03/04 | ничего не грузится извне | static | `check-prototype.mjs` | ❌ W0 | ⬜ pending |
| V-02 валидность HTML/JS, нет дублей id | D-01, D-02 | — | N/A | static | `check-prototype.mjs` | ❌ W0 | ⬜ pending |
| V-03 карта экранов S-01…S-23 / R1-1…R1-4 достижима | D-02, D-30, D-31 | — | N/A | static | `check-prototype.mjs` | ❌ W0 | ⬜ pending |
| V-04 обе темы на каждом экране | D-08 | — | N/A | static | `check-prototype.mjs` | ❌ W0 | ⬜ pending |
| V-05 обязательные строки поверхностей | D-30, D-31, D-32 | — | N/A | static | `check-prototype.mjs` | ❌ W0 | ⬜ pending |
| V-06 приватность (чёрный список проекта) | D-03 | T-46-01 | нет реальных данных | static | `check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ⬜ pending |
| V-07 приватность (белый список имён, нет e-mail/IP/UNC/ИНН) | D-03 | T-46-01/02 | только вымышленные данные | static | `check-prototype.mjs --privacy` | ❌ W0 | ⬜ pending |
| V-08 запрещённые слова UPD-05 в «О программе» | D-32 | — | N/A | static | `check-prototype.mjs` | ❌ W0 | ⬜ pending |
| V-09 контраст токенов обеих тем | D-04, D-08, D-09 | — | N/A | computed | `check-prototype.mjs --contrast` | ❌ W0 | ⬜ pending |
| V-10 эмодзи как `<symbol>` + атрибуция | D-29 | — | N/A | static | `check-prototype.mjs` | ❌ W0 | ⬜ pending |
| V-11 нет бинарей, размер ≤ 16 MiB | D-01 | — | N/A | static | `check-prototype.mjs` | ❌ W0 | ⬜ pending |
| V-12 дымовой прогон file:// (опционально) | D-02 | — | нет сетевых запросов | dynamic | Playwright (если уже есть) | ❌ W0 opt | ⬜ pending |
| V-13 рубеж 1 и рубеж 2 — ответы пользователя | D-07, D-10, D-29, D-33 | — | N/A | manual | blocking checkpoint | n/a | ⬜ pending |
| V-14 `46-APPROVAL.md` с цитатой «утверждаю», хэшем и коммитом | D-34 | — | N/A | static | grep по разделам | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] `scripts/check-prototype.mjs` — V-01…V-05, V-07…V-11, V-14 (zero-dep, Node 20-совместим)
- [x] selftest-фикстуры с ожидаемо красными примерами (по образцу `scripts/check-privacy.selftest.mjs`) — гейт не должен быть вакуумным
- [x] белый список вымышленных имён/комнат/хостов из UI-SPEC — внутри скрипта, без реальных данных
- [ ] (опционально) Playwright-харнесс V-12 — только если Playwright уже есть в репо; новых зависимостей в продуктовые `package.json` не добавлять

---

## Manual-Only Verifications

| Behavior | Decision | Why Manual | Test Instructions |
|----------|----------|------------|-------------------|
| Рубеж 1: выбор направления ДС, логотипа, набора эмодзи | D-07, D-10, D-29, D-33 | вкусовой выбор пользователя | открыть `rubezh-1.html` (файл + артефакт), получить ответ «Направление / Логотип / Эмодзи» буквально от пользователя |
| Рубеж 2: «проходит без пояснений», замечания, «утверждаю» | D-02, D-33, D-34 | понятность и облик автоматикой не проверяются | пользователь проходит все экраны карты в обеих темах, на 1000×700 и 720×500; раунды правок до явного «утверждаю» |
| Отсутствие реальных данных глазами | D-03 | гейт ловит только известные токены | перед каждым коммитом и публикацией прочитать тексты моков |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 10s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** approved 2026-12-05 (Wave 0: гейт + selftest, 27 мутантов)
