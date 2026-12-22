---
phase: 52-uat-windows
plan: 29
subsystem: debt-disposition
tags: [debt, d-18, d-19, nyquist, paperwork]
requires: ["52-20", "52-22", "52-23", "52-24", "52-26", "52-28"]
provides:
  - "52-DEBT-DISPOSITION.md: итоговая участь каждой позиции долга вехи v1.5"
  - "CHT-03 и CHT-06 заявлены в requirements-completed SUMMARY плана 47-05 и 47-09"
  - "44-VALIDATION и 49-VALIDATION приведены к фактическим прогонам (status validated)"
affects: ["52-36"]
key-files:
  created:
    - .planning/phases/52-uat-windows/52-DEBT-DISPOSITION.md
  modified:
    - .planning/phases/47-chat-server-model/47-05-SUMMARY.md
    - .planning/phases/47-chat-server-model/47-09-SUMMARY.md
    - .planning/phases/44-link/44-VALIDATION.md
    - .planning/phases/49-rich-editor/49-VALIDATION.md
requirements-completed: []
metrics:
  tasks: 2
  completed: 2026-12-22
---

# Phase 52 Plan 29: итоговая участь долга вехи Summary

Составлен единый артефакт 52-DEBT-DISPOSITION.md: каждая позиция `tech_debt` аудита v1.5 и незакрытые находки ревью 43-51 имеют итог (fixed in 52, fixed earlier, deferred, excluded) с доказательством по SUMMARY и коммиту. Требований план не закрывает (`requirements-completed` пуст намеренно).

## Коммиты

- 548950f0: 52-DEBT-DISPOSITION.md.
- 5ecaad13: requirements-completed в 47-05 и 47-09, VALIDATION 44 и 49.

## Что сделано

- **Таблица долга.** Все id из плана присутствуют. «fixed in 52» подтверждены коммитами планов 52-20 (7655053b, 0a053eb3, fe229a98), 52-22 (f6f2594e, 93786205, d9c056b7), 52-23 (db77bbc4, d56cf7e7, ce082745), 52-24 (226d5780, 66bc4d2b, 3215ed9e), 52-25 (682e4a82, 9a9016f2), 52-26 (7719c6cc, 8abf0a3b), 52-38 (0cf106bd). GWR-01..04 и S-WR-04 отнесены к «fixed earlier» с коммитами (00a4243a, 2d161363, 7d5522cc, d383164e, 2b5e3469). Исключены по D-19: U-WR-09, атрибуция Twemoji, WR-02 фазы 41.7, бандл эмодзи; по D-23: LNK-11.
- **CHT-03/06.** Реализовавшие планы фазы 47: 47-05 (операции состава и ролей) и 47-09 (окно исключённого). В их frontmatter добавлено `requirements-completed: [CHT-03, CHT-06]`; отдельной заметки нет.
- **44-VALIDATION.** Команды карты: link-proto, link-app, link_migration/im_migration перезапущены (зелёные); остальные строки покрыты сплошным прогоном рубежа 52-28 (workspace passed 4380, failed 0). `status: draft` -> `validated`; `approved` отложен до живой проверки (план 52-34); добавлен раздел «Что не покрыто».
- **49-VALIDATION.** Все команды карты выполнены: 5 node-гейтов (selftest и основной прогон), `im_attachments` 16, `im_http im_reply im_emoji_recent` 29, `domain::im_doc` 12, `im_migration` 20 (V066). `status: validated`, `nyquist_compliant: true`, `wave_0_complete: true`, чекбоксы подписи отмечены, раздел «Что не покрыто» перечисляет ручные пункты.

## Честные оговорки

- Позиции «deferred», у которых в фазе 52 не было плана (43 IN-04..08, 48 IN-03/IN-04, прочие S-IN/C-IN, R-IN, U-IN), записаны как отложенные; их содержимое не перепроверялось по коду, итог опирается на отсутствие плана в фазе 52.
- Висящий результат поиска (50): не воспроизведено в плане 52-24, строка deferred, не fixed.
- S-WR-04: эвристика сужена коммитом 2b5e3469, но явной ссылки на источник нет; строка «fixed earlier» это оговаривает.
- Гейты 49 под Node 20 в этом плане отдельно не гонялись; опора на рубеж 52-28 (lint на Node 20.11 код 0).

## Отклонения от плана

Нет: план выполнен как написан. Статус обеих VALIDATION выставлен `validated`; выбор слова из соседних фаз (validated/complete/ready).

## Проверки

- `node scripts/audit-artifacts-privacy.mjs --scope phase52` (с изменёнными файлами): 105 файлов, находок нет.
- `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256`: PASS, 0 нарушений.
- grep по id (WR-01, W-1, W-4, GWR-01, GIN-01, S-WR-02, S-IN-04, C-IN-02, R-WR-04, U-WR-09, LNK-11): каждый не менее 1; «TBD» нет.

## Checkpoints

Не было.

## Known Stubs

Нет.

## Self-Check: PASSED

- 52-DEBT-DISPOSITION.md существует; коммиты 548950f0 и 5ecaad13 найдены в git log.
