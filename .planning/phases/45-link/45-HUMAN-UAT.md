---
phase: 45-link
status: partial
created: 2026-12-03
---

# Фаза 45 — живая проверка (план 45-17)

Протокол обезличен: ни имён хостов, пользователей, адресов, отпечатков. Отмечать «проверено» только то, что прогнано руками на реальной платформе. Совмещённая проверка отложенных пунктов фазы 44 (LNK-03, LNK-05, LNK-11): см. [44-HUMAN-UAT.md](../44-link/44-HUMAN-UAT.md).

## Автоматические гейты

Выполнены локально, по одному, на коммите a08a363e; все завершились кодом 0.

| Гейт | Результат |
|------|-----------|
| check-privacy | PASS |
| check-release-isolation (selftest + основной) | PASS |
| check-link-no-channel-words (selftest, 7 мутантов, + основной) | PASS |
| pnpm --dir ui lint (86 гейтов) | PASS |
| pnpm --dir ui svelte-check (скрипта `check` в ui/package.json нет) | 535 файлов, 0 ошибок / 0 предупреждений |
| pnpm --dir link-ui lint | PASS |
| pnpm --dir link-ui svelte-check | 121 файл, 0 / 0 |
| cargo fmt --check | PASS |
| cargo clippy --workspace --all-targets -D warnings | PASS |

**Отклонение от плана:** сплошной ci-full локально не запускался (4–6 часов). Засчитывается GitHub ci-full.
Статус для HEAD main (d93f124e): в процессе, run 47046695270 (jobs ubuntu/windows/macos in_progress на момент записи). Дописывает оркестратор.
Предыдущие запуски на a08a363e и 16f616c9 отменены (job macos-latest не получил раннер из-за нехватки мощностей GitHub — инфраструктура, не код). Последний завершённый зелёный запуск: run 47027091947 (коммит cb929bea; ubuntu, windows, macos, procmon — success).

## Дефект, найденный и исправленный в ходе подготовки

Первые выпуски (runs 47044097805, 47044113120) падали на шаге Verify Authenticode: `target\release\trackly-link.exe` = NotSigned. Диагностика (коммит 16f616c9: вывод signtool и проверка сразу после подписи) показала: signtool подписывает успешно, файл сразу после подписи подписан (UnknownError = недоверенный корень, Subject CN=Trackly Link). Tauri после бандлинга возвращает `target\release\trackly-link.exe` к неподписанному виду, а подписанная копия уходит внутрь установщика. Исправление (коммит d93f124e): Verify проверяет установщик и `trackly-link.exe`, извлечённый из установщика 7-Zip.

## Подготовленные артефакты

Подписанные тестовые выпуски: workflow_dispatch, без тега, publish пропущен.

| Версия | Run | Jobs | Артефакты | Установщик | sha256 | Размер, байт |
|--------|-----|------|-----------|------------|--------|--------------|
| 0.0.1 | 47046696683 | build-windows/linux/macos success | trackly-link-0.0.1-windows / -linux / -macos | Trackly Link_0.0.1_x64-setup.exe | 3ba7a47ab240155bb887f44f0a8467971f52571be13ea8e44aea2347f5595586 | 4245696 |
| 0.0.2 | 47046712256 | build-windows/linux/macos success | trackly-link-0.0.2-windows / -linux / -macos | Trackly Link_0.0.2_x64-setup.exe | 45cc4765b28e0cd2aac796f0b9ea28c810fa723d2e9b1c6c8803e14e21819893 | 4245488 |

sha256 взяты из link-release.json и совпадают с файлами.

Verify Authenticode (0.0.2): установщик — status=UnknownError, subject=CN=Trackly Link; `trackly-link.exe` из установщика — status=UnknownError, subject=CN=Trackly Link. Подпись присутствует, корень не доверен — ожидаемо до раздачи .cer по GPO (допущение A1). `link-release.json.sig` создан («Your file was signed successfully»).

Проверка ключа подписи: дескрипторы обоих выпусков из CI проходят verify_descriptor с вшитыми UPDATE_PUBLIC_KEYS и не проходят только со вторым (резервным) ключом. Значит секрет TAURI_SIGNING_PRIVATE_KEY в CI — основной ключ, совпадающий со вшитым (закрывает «не проверено» из 45-08). Проба одноразовая, не закоммичена.

## Task 2 — UI «Сборки» в Trackly (ADM-01, ADM-02, UPD-02)

Статус: пройдено (2026-12-03). Ответ пользователя дословно: «По всем 8 пунктам - approved». Проверено в десктопе и LAN-браузере на наборах файлов 0.0.1/0.0.2 из CI и двух отрицательных (чужая подпись; установщик 0.0.1 с описанием 0.0.2). Подробности по отдельным пунктам пользователь не приводил.

## Task 3 — обновление 0.0.1 → 0.0.2 и откат на Windows (UPD-01, UPD-05, UPD-06, UPD-07, DST-03)

Статус: ожидает.

## Task 4 — раскатка GPO и ручная установка (DST-01, DST-02, DST-05; LNK-03/05/11 из фазы 44)

Статус: ожидает.

## Task 5 — артефакты macOS и Linux (DST-04)

Статус: ожидает.
