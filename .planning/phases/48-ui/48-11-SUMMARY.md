---
phase: 48-ui
plan: 11
subsystem: link-design
tags: [link, island, isolation, gate]
requires: [48-10]
provides:
  - LkRoot.svelte (остров .lk-root), islandAttrs, prefs (LinkPrefs, normalizePrefs)
  - island.scss (локальный сброс focus-visible и скроллбара внутри острова)
  - гейт check-lk-island.mjs (структура + поведение islandAttrs)
  - правило [B7] в check-workspace-boundaries
  - пакет link-design подключён к ui и link-ui, токены глобально через main.ts
key-files:
  created:
    - packages/link-design/src/LkRoot.svelte
    - packages/link-design/src/islandAttrs.ts
    - packages/link-design/src/prefs.ts
    - packages/link-design/src/styles/island.scss
    - ui/scripts/check-lk-island.mjs
  modified:
    - packages/link-design/src/styles/global.scss
    - ui/scripts/check-workspace-boundaries.mjs
    - ui/package.json
    - link-ui/package.json
    - ui/src/main.ts
    - link-ui/src/main.ts
    - pnpm-lock.yaml
metrics:
  completed: 2026-12-08
---

# Phase 48 Plan 11: остров .lk-root Summary

Остров ДС Link изолирован от ДС Trackly: чистая функция атрибутов, структурный гейт и правило границ [B7] с мутантами.

## Commits
- af31b600: LkRoot, islandAttrs, prefs, island.scss, гейт check-lk-island
- 75391ceb: [B7], зависимости, глобальные импорты токенов, lock

## Что сделано
- `islandAttrs({trackly, linkWindow?, dir?})`: `data-theme` берётся только из `trackly`, `linkWindow` принимается и не читается (ДС §12 п.3); `dir` вне A|B|V приводится к A.
- `LkRoot.svelte` принимает пропсы `theme` (тема Trackly) и `dir`, сам темы не читает.
- `check-lk-island.mjs`: правила [A] [B] [C] [D] [E] (структура) и [I1]-[I5] (поведение через `_rune-harness`). Selftest: 9 структурных мутантов + 2 контроля и 4 поведенческих мутанта, все краснеют. Подключён в `ui` lint.
- [B7]: `var(--tr-` и `@trackly/kit/components/` в `packages/chat/src` и `packages/link-design/src`; 2 мутанта в selftest (20 случаев).
- `@trackly/link-design/global.scss` импортируется в `ui/src/main.ts` и `link-ui/src/main.ts`.

## Deviations from Plan
- `@trackly/chat` в зависимости `ui` не добавлен (пакета нет; по плану добавляется в Плане 13).
- Структурный selftest гейта работает на временной копии пакетов с дописыванием текста (а не с заменой по якорю): якорь не нужен, контроль без мутации зелёный.
- Поведенческие мутанты используют якоря строго в одном вхождении (стенд падает иначе).

## Verification
- Node 24: `check-lk-island --selftest` и простой прогон, `check-workspace-boundaries --selftest` и простой прогон, `pnpm --dir ui lint`, `pnpm --dir ui svelte-check` (0 ошибок, 0 предупреждений), `pnpm --dir link-ui lint`, `pnpm --dir ui build`, `pnpm --dir link-ui build`: зелёные.
- Node 20.11.0: `check-lk-island` (selftest + простой) и полный `pnpm --dir ui lint`: зелёные.
- `pnpm install --frozen-lockfile` проходит; в собранном CSS `ui` и `link-ui` нет объявлений `--lk-*` вне `.lk-root`.
- `check-privacy`: 0 нарушений; `{@html}` в пакете нет.
- UNVERIFIED: реальный рендер острова в WKWebView/WebView2 (jsdom/браузерного стенда нет; гейт структурный).
- Не запускалось: cargo (Rust не затронут).

## Для следующего плана
- Подключить `@trackly/chat` в `ui/package.json` в Плане 13; B7 и check-lk-island уже сканируют `packages/chat/src`.
- Внутри острова фокус-кольцо 2px `--lk-focus`; глобальные `*:focus-visible` и скроллбар Trackly перекрыты в island.scss.
- Модалки чата строить внутри `.lk-root` (append в document.body запрещён гейтом [E]).

## Known Stubs
Нет.

## Self-Check: PASSED
