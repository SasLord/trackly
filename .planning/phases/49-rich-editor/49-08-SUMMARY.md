---
phase: 49-rich-editor
plan: 08
subsystem: chat-emoji
tags: [emoji, twemoji, search, convert, gate, rte-07]
requires: [49-05]
provides:
  - "набор из 509 эмодзи Twemoji (packages/chat/src/emoji/svg, data/emoji-ru.json) с русскими названиями, тегами, категориями и текстовыми смайликами"
  - "emojiData.ts (чистые данные: EMOJI, byChar, byHex, CATEGORIES, synonymsByHex), emojiSet.ts (то же + svgUrl через import.meta.glob ?url&no-inline)"
  - "searchEmoji(query, limit): префикс слов name+tags+синонимы, ё=е, регистронезависимо"
  - "policies/emojiConvert.ts: convertSystemEmoji, emoticonAt, shouldOpenColonSuggest, normalizeEmojiChar"
  - "гейт check-chat-emoji (11 мутантов) в pnpm lint; атрибуция Twemoji CC-BY 4.0 в «О программе» Link"
affects: [49-10, 49-11, 49-13, 49-14]
tech-stack:
  added: ["emojibase-data 18.0.0 (devDependency ui, точная фиксация; в рантайм пакета чата не входит)"]
  patterns:
    - "чистые данные отдельно от import.meta.glob, чтобы Node-гейт грузил настоящие модули через _rune-harness со stub-подстановкой JSON"
    - "мутанты набора на копии каталога (удалён svg, флаг, скрипт в svg, нет лицензии) + мутанты настоящих исходников"
key-files:
  created:
    - ui/scripts/_gen-emoji.mjs
    - ui/scripts/check-chat-emoji.mjs
    - packages/chat/src/emoji/data/emoji-ru.json
    - packages/chat/src/emoji/data/emoji-synonyms-ru.json
    - packages/chat/src/emoji/svg
    - packages/chat/src/emoji/LICENSE-TWEMOJI-GRAPHICS.txt
    - packages/chat/src/emoji/emojiData.ts
    - packages/chat/src/emoji/emojiSet.ts
    - packages/chat/src/emoji/search.ts
    - packages/chat/src/policies/emojiConvert.ts
  modified:
    - ui/package.json
    - pnpm-lock.yaml
    - link-ui/src/components/AboutModal.svelte
decisions:
  - "Графика берётся из тега v17.0.3 репозитория jdecked/twemoji (клон вне репозитория); npm-пакет @twemoji/svg не ставился (T-49-08-SC)"
  - "Автозамена смайликов: белый список (`:)`, `:-)`, `:(`, `:D`, `;)`, `:P`, `:p`, `:*`, `:|`, `:O`, `xD`, `<3`, `</3`); буквенные `:x`, `:l`, `:s` и `8)`, `1)`, `:/` исключены"
  - "Теги в наборе ограничены (ru <= 5, en: название + 2 тега), чтобы данные в бандле не раздували JS"
metrics:
  tasks: 3
  commits: [506c233f, 3ecf1022, d0ae970e]
completed: 2026-12-10
---

# Phase 49 Plan 08: набор эмодзи, поиск, конверсия Summary

Набор из 509 эмодзи Twemoji (без флагов, оттенков кожи и ZWJ) с русским поиском по префиксам слов, чистой политикой замены системных эмодзи и смайликов, гейтом и атрибуцией CC-BY 4.0.

## Что сделано

- Генератор `ui/scripts/_gen-emoji.mjs` (одноразовый, не гейт): отбор по подгруппам emojibase с лимитами, принудительные добавления (🔥, 💙, 💚, 🎉, 📎 и др.), копирование только отобранных svg. Распределение: смайлики и люди 138, жесты 44, природа 78, еда 56, предметы 123, символы 70.
- Синонимы вручную: 28 записей («ок», «спасибо», «смех», «огонь», «сердце», «привет» и др.), все указывают на эмодзи набора (проверяет гейт).
- Поиск: префиксное совпадение по словам, точное слово выше префикса. «ок» не находит «широко».
- Конверсия: только символ из набора становится `emoji`; флаг, оттенок кожи, ZWJ-цепочка (в том числе из двух символов набора) и «©» остаются текстом (D-17). `emoticonAt` срабатывает только после начала строки или пробела.
- Гейт `check-chat-emoji` подключён в `pnpm lint` после `check-chat-editor-schema`: проверки A1-A4 (набор<->svg, нет флагов/оттенков/ZWJ, svg без скриптов, лицензия), S1 (поиск), C1-C3 (конверсия, смайлики, окно «:»); selftest — 5 мутантов копии набора и 11 мутантов исходников (в сумме с перестановкой «смайлик до проверки границы»). Зелёный под Node 24 и 20.11.0.
- Атрибуция: строка в `AboutModal.svelte` Link («Эмодзи: Twemoji (CC-BY 4.0, jdecked/twemoji)» и адрес лицензии текстом), файл лицензии рядом с svg.

## Размер бандла (D: A3 исследования)

Временная проба: импорт `emojiSet` в `ui/src/main.ts` (откатана), `pnpm --dir ui build`.

| | сумма dist/assets/*.js |
|---|---|
| до | 2 331 541 Б |
| после (первая версия, 114 КБ данных) | 2 501 503 Б (+170 КБ) |
| после (теги ограничены, 86 КБ данных) | 2 467 178 Б (+135 КБ) |

509 svg лежат в `dist/assets` отдельными файлами, новых `data:image/svg` в JS нет (`?url&no-inline` работает). Рост JS состоит из данных набора (86 КБ минифицированного JSON, около 25 КБ в gzip) и адресов файлов.

## Deviations from Plan

**1. [Rule 3 - Blocking] emojiData.ts вынесен из emojiSet.ts**
- Причина: `import.meta.glob` не исполняется в Node-гейте; search.ts и emojiConvert.ts импортируют чистый emojiData.ts, emojiSet.ts реэкспортирует его и добавляет `svgUrl`. JSON-импорты подменяются в гейте stub-модулями через `_rune-harness`.
- Файлы: packages/chat/src/emoji/emojiData.ts (в плане не перечислен).

**2. [Допуск] Рост JS-бандла +135 КБ вместо «не более 100 КБ»**
- Критерий плана рассчитан на встраивание svg (+1 МБ). Svg не встроены; остаток роста даёт сам файл данных (86 КБ после ограничения тегов с 114 КБ). Дальнейшее сокращение отняло бы английский и русский поиск по тегам; решение отложено владельцу плана 11/14 (ленивая загрузка набора в окне эмодзи — вариант).

**3. [Rule 1 - Bug] Вывод гейта обрезался в Node 20**
- Мутант «подстрока вместо префикса» давал большой JSON, который `process.exit` обрезал в Node 20 (дочерний процесс «без результата»). Число сообщений об этом нарушении ограничено 5.

## Known Stubs

Нет. Узлы и окно эмодзи подключаются планами 10, 11, 13, 14.

## Self-Check: PASSED

- Файлы: emoji-ru.json, emoji-synonyms-ru.json, svg (509), LICENSE-TWEMOJI-GRAPHICS.txt, emojiData.ts, emojiSet.ts, search.ts, emojiConvert.ts, check-chat-emoji.mjs — найдены.
- Коммиты 506c233f, 3ecf1022, d0ae970e — в истории; `pnpm --dir ui lint` зелёный, `svelte-check` 0 ошибок, prettier и eslint чистые, privacy-гейт пройден в pre-commit.
