# Фаза 52: сборки для живой проверки

Дата: 2026-12-23. План 52-33. Теги не создавались, релиз не опубликован (черновик).

## Предполётная проверка

| Проверка | Результат |
|---|---|
| Строка решения D-20 в `52-D20-REVIEW.md` | ровно одна, «ОДОБРЕНО пользователем» |
| Коммит сборки (HEAD = origin/main) | `fedbea2f896ca5bae711512b679471f7d28a5d76` |
| Рабочее дерево | чистое |
| Теги `*phase52*`, `link-v0.0.8/9/10` (локально и на origin) | нет |
| `check-privacy` на HEAD | PASS |
| ci-fast на HEAD (run 51343688115) | cancelled по `timeout-minutes: 45`, см. отклонение ниже |
| ci-full на HEAD (run 51343688074) | Windows и Ubuntu success; macOS: раннер не выдан, задача перезапущена |

### Отклонение: ci-fast не зелёный

Условие плана «ci-fast на HEAD зелёный» не выполнено: прогон отменён по лимиту 45 минут.

- Ни один шаг не завершился ошибкой. Шаги до `pnpm lint` (включая приватность и `cargo test`) прошли.
- `pnpm lint` прерван отменой; `link-ui lint`, `Build link-ui`, `link-ui svelte-check` не запускались.
- В первой попытке ci-full macOS получил ошибку «The job was not acquired by Runner of type hosted» (инфраструктура).
- Локальный рубеж 52-51 (все гейты и сплошной cargo, passed 4402, failed 0) пройден на `44d36e2e`;
  после него в HEAD менялись только файлы `.planning/`.

Сборки запущены на этом основании: они нужны пользователю для проверки на следующий день.

## Версии к сборке

Все из одного коммита `fedbea2f`, ref `main`, workflow_dispatch.

| Продукт | Версия | Запуск | Итог |
|---|---|---|---|
| Trackly | 1.5.0-phase52 | [51353171221](https://github.com/SasLord/trackly/actions/runs/51353171221) | success; черновик релиза (6 файлов) |
| Link | **0.0.12** | [51384448311](https://github.com/SasLord/trackly/actions/runs/51384448311) | success с 5-й попытки: macOS трижды снимался, раннер arm64 не выдавался («not acquired by Runner»); Windows и Linux — с первой |
| Link | 0.0.8 / 0.0.9 / 0.0.10 | 51353179694 / 51353214529 / 51353247768 | success, но **отменены пользователем**: номера ниже уже выпущенной 0.0.11 (2026-12-19), клиент с 0.0.11 на них не обновится |

### Решение пользователя 2026-12-23

«Собери финальную версию 0.0.12, не надо 3 разные. Я в предыдущих фазах уже проверял - хорошо работает обновление Линка.»

- Для живой проверки есть одна сборка Link — 0.0.12. Скачанные 0.0.8–0.0.10 удалены из локальной папки,
  а их артефакты на GitHub не используются.
- В `52-UAT-CHECKLIST.md` сняты A-14…A-18 и A-23: они требуют нескольких версий. П-7 и П-8 переписаны на 0.0.12.
- Следующий номер Link — не ниже **0.0.13**.

## Где лежит

- Черновик релиза Trackly: https://github.com/SasLord/trackly/releases (draft «Trackly 1.5.0-phase52», тега нет).
- Локально: `~/trackly-uat-builds/1.5.0-phase52/` — `trackly/` и `link-0.0.12/` (артефакты Link на GitHub хранятся 7 дней).

## Что ставить

1. Сервер (Windows): `trackly-v1.5.0-phase52-windows-x64-portable.zip` в новую папку (П-2…П-5).
2. «Link → Сборки → Загрузить сборку»: из `link-0.0.12/trackly-link-0.0.12-windows/` выбрать три файла —
   `Trackly Link_0.0.12_x64-setup.exe`, `link-release.json`, `link-release.json.sig`; стабильный = 0.0.12.
3. Клиенты с 0.0.11 обновятся сами; на чистый ПК — тот же `setup.exe`.

## SHA-256

```
1585dbeb54135b0c4f035b95192b1314b85c47340eeabbfc9d3a977117a1d11b  Trackly Link_0.0.12_x64-setup.exe
201670645d9c48eb2c35562c9b7f84253a720a3935e9b467b30389149c9397a3  link-release.json (0.0.12)
8db7c39f308a9b764fd29c428c783b35b74035f2284b0d22c029ec9d253245d9  link-release.json.sig (0.0.12)
9abfd66ea8084d137c57e45338979c4d2ba18871a1338aaaf585c698aadf3963  Trackly Link_0.0.12_aarch64.dmg
b720d8896056a978b2d4386921458a343c620202c3b1cdd96495ecb9e28f9733  Trackly Link_0.0.12_amd64.AppImage
137ac0064e42b1f9c21fca799b6520bdf38b8c7918b76433a19058946fc66664  trackly-v1.5.0-phase52-windows-x64-portable.zip
49bbc38dfb33037eb61d1cef19225f76dc2cc325e7ddc8d13baea64a618f51c2  Trackly_1.5.0-phase52_x64-setup.exe
02063391bfd9788b67fec32d7560c33ee8249614c6e78df0d7bf1ebe55e7430f  Trackly_1.5.0-phase52_aarch64.dmg
850d9d362b1bc1e9fb053fb27dc66ae73b3d0fd3b3b08445fbee5eea8460796b  Trackly_1.5.0-phase52_amd64.AppImage
07f0a211cf4027991093b6e7fbf5565c2a8ae54e1a0e1dcb187358f0564eef82  Trackly_1.5.0-phase52_amd64.deb
```
