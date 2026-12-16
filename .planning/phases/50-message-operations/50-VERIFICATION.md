---
phase: 50-message-operations
verified: 2026-12-16T00:00:00Z
status: passed
score: 5/5 success criteria verified (8/8 requirements MOP-01..MOP-08 satisfied)
overrides_applied: 0
deferred:
  - truth: "MOP-02: текст удалённого не виден в уведомлениях"
    addressed_in: "Phase 51"
    evidence: "ROADMAP Phase 51 «Link — чат и уведомления»: «о новых сообщениях сотрудник узнаёт вовремя и без шквала»; 50-CONTEXT §Out of scope: «уведомления о новых сообщениях, тосты, заглушение (Фаза 51)». В Фазе 50 кода уведомлений чата нет (grep по crates/link-app, link-ui, packages/chat пуст), протекать нечему; серверный DTO уже отдаёт deleted=true с пустым телом, и Фаза 51 обязана строить уведомление из него."
accepted_debt:
  - id: S-WR-02
    status: partial
    note: "Участник, добавленный позже, показан читателем более старых сообщений с пометкой «время неизвестно»; полное исправление требует миграции."
  - id: S-WR-04
    status: accepted
    note: "Повтор пересылки распознаётся эвристикой: подпись автора + текст + число файлов (im_ops::forward_copy_on)."
  - id: INFO-12
    status: accepted
    note: "12 информационных находок 50-REVIEW.md (S-IN-01..05, C-IN-01..07) — долг фазы по решению пользователя."
  - id: INFO-DEPARTED
    status: accepted
    note: "«Информация о сообщении» для вышедшего участника показывает «Все прочитали» (пустой список «Ещё не прочитали» у замороженного ответа)."
  - id: SEARCH-STALE
    status: accepted
    note: "Результат поиска из другой беседы остаётся на экране до следующего ввода."
---

# Phase 50: Операции над сообщениями — Verification Report

**Phase Goal:** Пользователь управляет сообщениями после отправки, а удалённое действительно нигде не видно.
**Verified:** 2026-12-16
**Status:** passed
**Re-verification:** No — initial verification

Уже установленные факты (не перезапускались): сплошной `cargo test --workspace` после ревью — 4081 passed / 0 failed / 8 ignored (код eed1fe58, дальше только docs); `pnpm --dir ui lint` exit 0, svelte-check 0 ошибок (901 файл), `check-chat-*` зелёные на Node 24 и Node 20; живая UAT на Windows — 12 пунктов раунда 3 и R4-1..R4-7 раунда 4 приняты пользователем 2026-12-16. Верификатор сам прогнал только `node ui/scripts/check-chat-menu.mjs` (OK).

## Goal Achievement

### Observable Truths (ROADMAP Success Criteria)

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | Автор правит своё сообщение (карандаш) и удаляет его: у всех «Сообщение удалено», текст не виден в поиске, цитатах, превью | ✓ VERIFIED | `im_ops::edit_message_on`: только автор и kind=text, снимок ревизии → `bump_last_seq` → UPDATE тела + `edited_at_utc` → `fts_update_on`; пересланную копию править нельзя (D-33, Forbidden). `delete_message_on`: снимок → затирание тела в `EMPTY_DOC_JSON`/'' → `fts_delete_on` → удаление реакций → снятие закрепа. Слой видимости: единая точка `to_dto` (пустое тело, без вложений/реакций, `deleted`), цитата `ImReplyToDto{deleted:true, preview:None}`, превью сайдбара `ImLastMessageDto` без текста и автора, плашка `pinned_message_on` отбрасывает удалённое, поиск `search_indexed_on` фильтрует `deleted_at_utc IS NULL` + строка удалена из FTS, файл — `authorize_im` (D-08/D-30). Клиент: `MessageGroup.svelte` рисует «Сообщение удалено» по `m.deleted`, карандаш «изменено» по `editedAtUtc`; `ReplyQuote.svelte` и `policies/preview.ts` — по явному `deleted`. |
| 2 | Облачко частых реакций плюс полный выбор; больше трёх от одного пользователя снимают самую старую | ✓ VERIFIED | `ReactionPopover.svelte`: `popoverEmojis(chatEmojiRecent.items)` + `EmojiPicker`; кнопка «☺+» и меню в `MessageGroup`/`MessageContextMenu`. Сервер `react_on`: INSERT, затем `DELETE … ORDER BY id DESC LIMIT -1 OFFSET REACTIONS_PER_USER_MAX` (=3, `trackly-core/domain/im.rs:92`) в той же транзакции писателя; `canonical_emoji` против дублей. |
| 3 | Контекстное меню: ответить, копировать, переслать, закрепить, изменить, удалить, информация; пересылка показывает исходного автора; закреплённое — плашкой над лентой | ✓ VERIFIED | `policies/messageMenu.ts::messageMenuItems` даёт все 7 пунктов по правам (гейт `check-chat-menu` OK). Пересылка: `im_service::forward` (до 10 целей, SAVEPOINT на цель, исходное содержимое — эффективное окно вызывающего), `forward_copy_on` пишет `fwd_author_user_id/name` (V067), копирует вложения; клиент рисует «Переслано · автор: {authorName}». Закреп: `pin_message_on` + системная строка, права D-16 в `message_pin`; `ChatShell` → `PinnedBar` с `conversation.pinnedMessage` (сервер `pinned_message_on`, D-32), щелчок → `jumpToMessage`, крестик «Открепить». |
| 4 | «Информация о сообщении» всем участникам: кто и когда прочитал, кто какую реакцию; в 1:1 галочки ✓/✓✓ | ✓ VERIFIED | `im_service::message_info` доступна любому участнику с сообщением в окне (не только автору); время прочтения из `im_read_advances` (V067, бэкфилл `at_utc NULL` → «время неизвестно», D-31); вышедшему — заморожено на `left_at_utc`. Клиент `MessageInfoModal.svelte`: «Прочитали», «Ещё не прочитали», вкладки реакций (`reactionTabs/tabPeople`). Галочки: `tickFor` → `ownTick` только `conv.kind === 'dialog'`, свои, неудалённые; `seq <= peerLastReadSeq` → ✓✓. |
| 5 | Поиск по сообщениям охватывает все свои беседы и переходит к найденному | ✓ VERIFIED | Маршрут `/api/v1/im_search` → `search`; `search_indexed_on` JOIN `im_members` по `:me` (все мои беседы, окно `visible_from_seq`/`left_seq`, скрытые исключены), FTS5-фраза для ≥3 знаков, `tr_fold` LIKE для 2; пагинация `before_id`. Клиент: `SidebarPanel` → `MessageSearchResults` → `onjump(conversationId)` + `jumpToMessage(conversationId, seq)`. |

**Score:** 5/5 truths verified

### Deferred Items

| # | Item | Addressed In | Evidence |
|---|------|-------------|----------|
| 1 | MOP-02 «ни в уведомлениях» | Phase 51 | Уведомления чата целиком — Фаза 51 (ROADMAP, 50-CONTEXT Out of scope). Кода уведомлений чата в репозитории нет; серверный контракт `deleted` готов. |

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `migrations/V067__im_message_ops.sql` | реакции, прочтения со временем, закреп, автор пересылки, время правки | ✓ VERIFIED | Аддитивно; бэкфилл `im_read_advances` с `at_utc NULL`; последняя строка `PRAGMA user_version = 67`. |
| `crates/trackly-infra/src/repos/im_ops.rs` | edit/delete/react/pin/forward в транзакции писателя | ✓ VERIFIED | Порядок снимок → rev → запись → FTS соблюдён во всех мутаторах тела. |
| `crates/trackly-infra/src/repos/im_sqlite.rs` | поиск с окном и FTS | ✓ VERIFIED | `search_indexed_on`, вставка в `im_messages_fts` при `insert_message_on` (копии пересылки индексируются). |
| `crates/trackly-app/src/services/im_service.rs` | сервисы + слой видимости | ✓ VERIFIED | `to_dto`, `build_dtos_on`, `pinned_message_on`, `message_info`, `search`, `forward`; сигналы только после коммита и при изменении. |
| `crates/trackly-app/src/http/im.rs` | 7 новых маршрутов | ✓ WIRED | `im_edit`, `im_delete`, `im_react`, `im_message_pin`, `im_forward`, `im_message_info`, `im_search` (строки 311–317); вердикты в `http_route_parity.rs`, матрица ролей в `role_endpoint_matrix.rs`. Только HTTP по проекту (в десктопе чат скрыт). |
| `crates/trackly-app/src/services/attachment_service.rs` | файл удалённого не выдаётся | ✓ VERIFIED | `authorize_im`: D-08/D-30 через `left_effective_on(...).deleted`. |
| `packages/chat/src/components/*` (EditBar, DeleteMessageModal, MessageContextMenu, ReactionPopover, ReactionChips, ForwardModal, PinnedBar, MessageInfoModal, MessageSearchResults) | клиент операций | ✓ WIRED | Все импортированы в `ChatShell`/`MessageGroup`/`Composer`/`SidebarPanel`; сторы вызывают `getChatHost().call('im_*')`. |
| `docs/adr/0003-chat-model-fts-delivery.md` | формат удалённости (вход. условие WR-06) | ✓ VERIFIED | Раздел про `deleted`, `EMPTY_DOC_JSON`, D-30. |
| `crates/trackly-app/tests/im_changed_gate.rs` | правило FTS (вход. условие IN-03 / D-07) | ✓ VERIFIED | Проверяет `fts_update_on`/`fts_delete_on` рядом с записью тела. |

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| stores (edit/messageActions/reactions/pins/forward/messageInfo/messageSearch) | `/api/v1/im_*` | `getChatHost().call` → `apiCall` → `fetch('/api/v1/${name}')` | ✓ WIRED |
| `im_service` мутаторы | `im_ops::*_on` | `writer.execute` + `tx.commit` → `publish_effect` | ✓ WIRED |
| правка/удаление | `im_messages_fts` | `fts_update_on` / `fts_delete_on` в той же транзакции | ✓ WIRED |
| удаление | закреп | `UPDATE im_conversations SET pinned_message_id = NULL … AND pinned_message_id = ?2` | ✓ WIRED |
| сводка беседы | `PinnedBar` | `pinned_message_on` → `conversation.pinnedMessage` | ✓ WIRED |
| `MessageSearchResults` | лента | `jumpToMessage(conversationId, seq)` | ✓ WIRED |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Real data | Status |
|----------|------|--------|-----------|--------|
| PinnedBar | `conversation.pinnedMessage` | `pinned_message_on` (SQL `im_conversations.pinned_message_id` + строка сообщения) | да | ✓ FLOWING |
| MessageInfoModal | `info.readers`, `info.reactions` | `im_message_info` (`im_read_advances`, `im_reactions`) | да | ✓ FLOWING |
| ReactionChips | `m.reactions` | `reactions_of_messages_on` в `build_dtos_on` | да | ✓ FLOWING |
| MessageSearchResults | результаты | `im_search` → FTS5 / `tr_fold` | да | ✓ FLOWING |
| ForwardModal результат | `results[]` | `im_service::forward` | да | ✓ FLOWING |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Политика пунктов меню (golden) | `node ui/scripts/check-chat-menu.mjs` | `[check-chat-menu] OK` | ✓ PASS |
| Полный Rust-набор и UI-гейты | установлено ранее (см. шапку) | 4081/0/8; lint 0; svelte-check 0 | ✓ PASS (cited) |

### Probe Execution

Не применимо: фаза не объявляет `probe-*.sh`.

### Requirements Coverage

| Requirement | Description | Status | Evidence |
|-------------|-------------|--------|----------|
| MOP-01 | Правка своего, пометка карандашом | ✓ SATISFIED | SC1; `edit_message_on`, `editedAtUtc` → иконка `pencil` |
| MOP-02 | Удаление, «Сообщение удалено», текст нигде не виден | ✓ SATISFIED (уведомления → Фаза 51) | SC1; `to_dto`, цитата, превью, плашка, поиск, файл |
| MOP-03 | Облачко частых + полный выбор, лимит 3 | ✓ SATISFIED | SC2 |
| MOP-04 | Контекстное меню из 7 пунктов | ✓ SATISFIED | SC3; `messageMenuItems`, гейт OK. Оговорка C-IN-02 (копирование по LAN через HTTP) — принятый долг |
| MOP-05 | Информация: кто/когда прочитал, реакции; ✓/✓✓ в 1:1 | ✓ SATISFIED | SC4 |
| MOP-06 | Пересылка с исходным автором | ✓ SATISFIED | SC3; `fwd_author_*`, «Переслано · автор: …» |
| MOP-07 | Закреп с плашкой над лентой | ✓ SATISFIED | SC3; `PinnedBar` |
| MOP-08 | Поиск во всех своих беседах с переходом | ✓ SATISFIED | SC5 |

Осиротевших требований нет: REQUIREMENTS.md относит к Фазе 50 ровно MOP-01..08. Отметки `Pending` в таблице REQUIREMENTS.md обновляет оркестратор, не верификатор.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| — | — | `TBD`/`FIXME`/`XXX` в `im_ops.rs`, `im_sqlite.rs`, `im_service.rs`, `http/im.rs`, `V067`, `packages/chat/src/{components,stores,policies}` | — | Не найдено |

### Accepted Debt (по решению пользователя, не блокирует)

- **S-WR-02 (частично):** участник, добавленный позже, числится читателем более старых сообщений с пометкой «время неизвестно»; полное исправление требует миграции.
- **S-WR-04:** повтор пересылки распознаётся эвристикой «подпись автора + текст + число файлов» (`forward_copy_on`), а не явной ссылкой на источник.
- **12 информационных находок 50-REVIEW.md:** S-IN-01..S-IN-05, C-IN-01..C-IN-07 (в т.ч. C-IN-02 — «Копировать текст» молча не работает в LAN-браузере по HTTP без защищённого контекста; S-IN-04 — поиск из 2 знаков теряет старые совпадения).
- «Информация о сообщении» глазами вышедшего участника показывает «Все прочитали» (у замороженного ответа список «Ещё не прочитали» пуст).
- Результат поиска из другой беседы висит до следующего ввода.

Ревью: 7 критических + 11 предупреждений исправлены (`50-REVIEW-FIX-server.md` 9/9, `50-REVIEW-FIX-client.md` 9/9, `status: all_fixed`), D-33 реализован с обеих сторон (`edit_message_on` → Forbidden для копии; `editPolicy.ts:28` и меню без «Изменить»).

### Human Verification Required

Нет открытых пунктов: живая UAT (12 пунктов раунда 3 + R4-1..R4-7) уже принята пользователем 2026-12-16 (`50-HUMAN-UAT.md`).

### Gaps Summary

Блокирующих пробелов нет. Все пять критериев ROADMAP подтверждены кодом: миграция V067, мутаторы в транзакции единственного писателя с FTS и снимком ревизии, единая точка слоя видимости удалённого на сервере и явное поле `deleted` на клиенте, маршруты с реестрами паритета и ролей, клиентские компоненты подключены и получают живые данные. Аспект «уведомления» из MOP-02 перенесён в Фазу 51, где уведомления чата появятся впервые.

---

_Verified: 2026-12-16_
_Verifier: Claude (gsd-verifier)_
