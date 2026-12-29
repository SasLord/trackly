---
phase: 56-request-chat-im
plan: 34
subsystem: ui
tags: [chat, requests, moderation, link, gate]
requires:
  - phase: 56-17
    provides: "requestId и requestDeleted в строках «Удалённых» и журнала"
  - phase: 56-33
    provides: "REQUEST_DELETED_BADGE в общих текстах"
provides:
  - "conversationLabel, isDeletedRequest, purgeText в packages/chatmod/src/deletedView.ts"
  - "подпись «Заявка №N», метка «Заявка удалена» и свой текст стирания в Trackly и Link"
  - "правила LM22 и LM23 в check-link-moderation: подписи заявок есть, списка заявок нет"
affects: [56-35, 56-36, 56-37]
tech-stack:
  added: []
  patterns:
    - "Подпись беседы для обеих вкладок и обоих приложений берётся из одной функции"
key-files:
  created: []
  modified:
    - packages/chatmod/src/modApi.ts
    - packages/chatmod/src/deletedView.ts
    - packages/chatmod/src/journalView.ts
    - packages/chatmod/src/texts.ts
    - ui/src/packages-compat.ts
    - ui/src/features/link/moderation/DeletedTab.svelte
    - ui/src/features/link/moderation/JournalTab.svelte
    - link-ui/src/components/moderation/DeletedTab.svelte
    - link-ui/src/components/moderation/JournalTab.svelte
    - link-ui/src/components/moderation/ModBadge.svelte
    - ui/scripts/check-chat-moderation.mjs
    - link-ui/scripts/check-link-moderation.mjs
key-decisions:
  - "«Заявка №N» в обеих вкладках - обычный текст и в Trackly: беседы оттуда тоже никуда не ведут"
  - "Метка «Заявка удалена» в Link красная, как в ленте расследования"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 34: заявки в «Удалённых» и «Журнале» Summary

**«Удалённые сообщения» и «Журнал» в Trackly и Link подписывают заявку «Заявка №N», помечают удалённую и перед стиранием предупреждают, что файлы уйдут и из «Вложений» заявки.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `9a23d24b` | поля заявки в типах, общие подписи и тексты, сверка типов с bindings |
| 2 | `7be55a1d` | четыре вкладки, вид `danger` у метки Link, случаи и мутанты обоих гейтов |

## Проверки

| Проверка | Итог |
|---|---|
| `lint` в `ui`: 292 шага, пул из 4, три пишущих в дерево - по одному | все с кодом 0, 575 секунд |
| `link-ui lint` | код 0 |
| `svelte-check` в `ui` и `link-ui` | 0 ошибок и предупреждений |
| сборки `ui` и `link-ui` | код 0 |
| `check-chat-moderation --selftest` | 104 мутанта пойманы (было 94) |
| `check-link-moderation --selftest` | 67 мутантов пойманы, около 10 секунд |
| Node 20.11.0: оба гейта модерации и `check-request-investigation` | проходят (без `--selftest`) |
| Разовый стенд: настоящие вкладки обоих приложений с подставным сервером | подпись, метка, «Показать», журнал и оба текста стирания верны |

Мутант «общий текст стирания для заявки» пойман в обоих гейтах: и во вкладке, и в общей функции.
Стенд в репозиторий не добавлен. Cargo не запускался: Rust не менялся.

Угрозы: T-56-34-01 - текст подтверждения закреплён гейтами, запись в журнал делает сервер (не менялся);
T-56-34-02 - LM22 не допускает в ячейке кнопок и ссылок, LM23 - списка и ленты заявок в Link.

## Deviations from Plan

1. **[Rule 2] Изменён `ui/src/packages-compat.ts`:** строки «Удалённых» и журнала теперь сверяются с bindings.
2. **Изменён `ModBadge.svelte` в Link:** добавлен вид `danger`. Иначе одна и та же метка была бы серой в таблице и
   красной в ленте расследования.
3. **`deletedView` и `journalView` получили по одному рантайм-импорту** (`./texts` и `./deletedView`). Гейт
   `check-chat-moderation` разрешает их явно.

## Как работает со старыми версиями

- Старый Link с новым сервером показывает «Заявка №N» (название приходит готовым), но без метки, с общим текстом
  стирания и с «Открыта чужая беседа» в журнале.
- Новый Link с прежним сервером: полей заявки нет, подписи прежние.

## Ограничения

- «Показать» не отмечает файл, удалённый из «Вложений» ещё до удаления сообщения: по плану правила раскрытия
  прежние. Признак `fileDeleted` в ответе есть, подпись «Файл удалён» показывает только «История правок».
- Другие действия журнала у заявки подписаны как у бесед, например «Скачан файл из чужой беседы».
- `grep chatmod_requests_list` находит строку в `link-ui/dist`: общий `modApi` попадает в сборку целиком. В исходниках
  Link её нет, прокси маршрут отклоняет, `dist` в git не хранится.

## Для следующих планов

- 35, 37: нужна новая сборка Link (последний выпущенный тег `link-v0.0.22`, номер сверить перед сборкой) и сборка Trackly.
- 35, 37: в обоих приложениях посмотреть подпись, метку, перенос в узком окне, оба текста стирания; после стирания
  сообщения заявки проверить, что файл исчез из её «Вложений».

## Не проверено

- Живое приложение, браузер, Windows и вид на экране.
- Настоящее стирание через интерфейс: в стенде сервер подставной и подтверждение не нажималось.
- RCH-06 не отмечено Complete: им заняты планы 35-37.

## Self-Check: PASSED

Все 12 изменённых файлов и оба коммита на месте.
