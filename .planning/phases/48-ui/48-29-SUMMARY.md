---
phase: 48-ui
plan: 29
requirements: [LNK-13]
key-files:
  created:
    - link-ui/src/components/ServiceCard.svelte
    - link-ui/src/components/Field.svelte
    - link-ui/scripts/fixtures/screen-texts.json
  modified:
    - link-ui/src/components/ConnectingScreen.svelte
    - link-ui/src/components/SetupScreen.svelte
    - link-ui/src/components/PinMismatchScreen.svelte
    - link-ui/src/components/ResetEnrollmentModal.svelte
    - link-ui/src/components/LoginScreen.svelte
    - link-ui/src/components/AdminPinBlock.svelte
    - link-ui/scripts/check-link-layout.mjs
---

# Фаза 48 План 29: служебные экраны Link на ДС Link — Summary

Все шесть служебных компонентов Link перенесены с kit и `--tr-*` на примитивы `link-design` и `--lk-*`; правило «нет --tr-* и kit» теперь охраняет весь `link-ui/src`.

## Что сделано

- `ServiceCard` (карточка 400px по центру, `--lk-surface`, `--lk-radius-lg`, знак Link 40px) заменил `AuthShell`; `Field` (видимая подпись, подсказка, ошибка под полем на `LkInput`) заменил `FormField`/`Input`.
- Connecting, Setup, PinMismatch, Login, AdminPinBlock перерисованы; `ResetEnrollmentModal` на `LkModal` 480px с кнопкой `danger`, фокус на «Отмена» возвращается после автофокуса модалки. Логика, вызовы `linkApi`, состояния и тексты не менялись.
- `screen-texts.json`: 56 ключевых строк, снятые до правки (проверено на старых исходниках).
- `check-link-layout.mjs`: новое [L8] — во всех .svelte нет `var(--tr-`, компонентов kit, hex/rgba в `<style>`; строки фикстуры на месте (сравнение с нормализацией пробелов); 10 новых мутантов, все пойманы.

## Отклонения

- [Rule 3] Добавлены `ServiceCard.svelte` и `Field.svelte`, которых нет в files_modified: без них пришлось бы дублировать карточку и поле в пяти экранах.
- Подсказка поля подключается через `aria-describedby`; при наличии ошибки `LkInput` подставляет собственный id ошибки, подсказка в этот момент не озвучивается.
- Показа пароля в старом экране не было, не добавлялся (поведение сохранено).
- `kit/stores/theme` в App/main остаётся: правило запрещает только компоненты kit.

## Проверки

link-ui `pnpm lint` (в т.ч. Node v20.11.0, TZ=UTC), svelte-check, build; check-workspace-boundaries, check-gate-coverage, check-lint-selftest-wiring, check-privacy зелёные; `Доверять`, `{@html`, `fetch(`, `WebSocket` в src отсутствуют. Вид экранов, фокус, поведение модалки в WebView2: UNVERIFIED (План 33).

## Для следующих планов

- Новые экраны Link: `ServiceCard`/`Field`; любой новый .svelte автоматически попадает под [L8].

## Self-Check: PASSED
