# Phase 49: Редактор, эмодзи и вложения - Pattern Map

**Mapped:** 2026-12-10
**Files analyzed:** 34 (новые/изменяемые)
**Analogs found:** 31 / 34

Все имена и тексты в примерах вымышленные. Реальных данных организации в артефакте нет.

## File Classification

### Сервер (Rust) и миграция

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|
| `migrations/V066__im_emoji_recent.sql` | migration | CRUD | `migrations/V065__im_client_state.sql` | exact |
| `crates/trackly-infra/tests/im_migration.rs` (расширить) | test | batch | он же, `migration_files_end_with_user_version` / `v065_client_state_schema` | exact |
| `crates/trackly-core/src/domain/attachments.rs` (`ParentKind::ImDraft/ImMessage`, `RejectCode::TooMany`) | model | CRUD | он же, вариант `MessageDraft` | exact |
| `crates/trackly-app/src/services/attachment_service.rs` (все `match` по `ParentKind`) | service | file-I/O | он же, ветки `MessageDraft` (строки 164-168, 244, 951-1014) | exact |
| `crates/trackly-app/src/services/im_service.rs` `send_request` (WR-03, `MAX_MEDIA`, перенос вложений, `replyTo`/`attachments[]` в DTO) | service | request-response (писатель) | он же, транзакция `writer.execute` (строки 318-560) | exact |
| `im_service.rs` `draft_put` (формат `doc`, очистка файлов) | service | CRUD | он же (строки 969-1050) | exact |
| `im_service.rs` + `http/im.rs` + `dto/im.rs`: `im_emoji_recent_list` / `im_emoji_use` | service + route | CRUD (по пользователю) | `link_prefs_get` / `link_prefs_set` (`im_service.rs` 867-915, `http/im.rs` 186-233) | exact |
| `crates/trackly-infra/src/repos/im_ops.rs` (`emoji_recent_*_on`) | repo | CRUD | он же, `prefs_get_on` / `prefs_set_on` (632-677) | exact |
| `crates/trackly-core/src/domain/im_doc.rs` (`MAX_MEDIA`, GWR-04 в `is_spoofing_char`) | model/validator | transform | он же (128-141) | exact |
| `scripts/fixtures/chat-doc/cases.json` (расширить) | test fixture | transform | он же | exact |
| `crates/trackly-app/tests/im_attachments.rs` (новый) | test | request-response | `attachments_draft.rs` + `im_drafts.rs` | role-match |
| `crates/trackly-app/tests/im_reply.rs`, `im_emoji_recent.rs` (новые) | test | request-response | `im_drafts.rs` | exact |
| `http_route_parity.rs`, `role_endpoint_matrix.rs` (новые маршруты) | test | batch | записи `im_draft_put` / `im_draft_list` | exact |

### Клиент: гейты и перенос зеркала

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|
| `packages/chat/src/doc/docSchema.ts` (перенос из `ui/src/lib/chat/docSchema.ts` кодмодом) | utility | transform | `ui/src/lib/chat/docSchema.ts` | exact |
| `ui/scripts/check-chat-doc-parity.mjs` (обновить `DEFAULT_IMPL`, мутанты, `MIN_*`) | gate | transform | он же | exact |
| `ui/scripts/check-chat-editor-schema.mjs` (новый) | gate | transform | `check-chat-doc-parity.mjs` (`--impl`, `--selftest`, мутанты) | role-match |
| `ui/scripts/check-chat-emoji.mjs`, `check-chat-render-safety.mjs` (новые) | gate | transform | `check-chat-doc-parity.mjs`, `check-chat-linkify.mjs` | role-match |
| `ui/package.json` (`lint`), `ui/scripts/fixtures/gate-coverage.baseline.json` | config | batch | существующие пары `X --selftest && X` в `lint` | exact |

### Клиент: `packages/chat`

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|
| `packages/chat/src/editor/Editor.svelte` (заменяет textarea в `Composer.svelte`) | component | event-driven | `packages/chat/src/components/Composer.svelte` | role-match |
| `packages/chat/src/doc/wireDoc.ts`, `textToDoc.ts`, `plainProjection.ts` | utility | transform | `docSchema.ts` (самодостаточный, без импортов) | role-match |
| `packages/chat/src/policies/composerKeys.ts` (расширить: Ctrl+Enter, физические клавиши) | utility | event-driven | он же | exact |
| `packages/chat/src/policies/{linkPolicy,attachmentLimits,plural,emojiConvert}.ts` | utility | transform | `policies/*.ts` (чистые, без рун и DOM) | exact |
| `packages/chat/src/stores/drafts.svelte.ts` (draft как документ + чипы файлов) | store | CRUD / event-driven | он же | exact |
| `packages/chat/src/stores/emojiRecent.svelte.ts` (новый) | store | CRUD | `drafts.svelte.ts` + `link_prefs_*` клиент | role-match |
| `packages/chat/src/editor/AttachmentChips.svelte` | component | file-I/O | `ui/src/features/requests/chat/ChatComposer.svelte` | role-match |
| `packages/chat/src/render/DocView.svelte` + подкомпоненты | component | transform | `MessageGroup.svelte` (текстовый узел) + `requests/chat/linkify.ts` | partial |
| `packages/chat/src/emoji/{data,svg,search.ts}` | data/utility | transform | нет | no analog |
| `packages/chat/src/editor/extensions/*` (TipTap-расширения) | plugin | event-driven | нет | no analog |
| `packages/chat/package.json` (`exports`) | config | - | он же | exact |

## Pattern Assignments

### `migrations/V066__im_emoji_recent.sql` (migration, CRUD)

**Analog:** `migrations/V065__im_client_state.sql`

Правила: только аддитивные изменения, без FK (как `im_drafts`), метки unix-секунды, **последняя строка = `PRAGMA user_version = 66;`** (без неё ci-full краснеет).

```sql
-- V065 (образец оформления)
CREATE TABLE im_drafts (
  user_id          INTEGER NOT NULL,
  conversation_id  INTEGER NOT NULL,
  body             TEXT    NOT NULL,
  format           TEXT    NOT NULL DEFAULT 'text' CHECK (format IN ('text', 'doc')),
  updated_at_utc   INTEGER NOT NULL,
  PRIMARY KEY (user_id, conversation_id)
);
...
PRAGMA user_version = 65;
```

Тест: расширить `crates/trackly-infra/tests/im_migration.rs` (строки 160-186):

```rust
assert_eq!(
    last_line("V065__im_client_state.sql"),
    "PRAGMA user_version = 65;"
);
```
Добавить `V066` в `migration_files_end_with_user_version` и тест схемы по образцу `v065_client_state_schema` (`assert!(v >= 66)`, `cols(&conn, ...)`). Крейт пересобирается `build.rs` (память: embed_migrations).

---

### `ParentKind::ImDraft` / `ImMessage` (model + service, file-I/O)

**Analog:** `crates/trackly-core/src/domain/attachments.rs` строки 16-45 и `attachment_service.rs`.

```rust
pub enum ParentKind { Request, Device, Cartridge,
    /// Черновик сообщения чата (41.5): файл до отправки сообщения.
    MessageDraft }
// as_str / parse: "message_draft" <-> MessageDraft
```

Новые варианты (`"im_draft"`, `"im_message"`) добавить в `as_str`, `parse` и все `match`; компилятор укажет:
- `audit_entity` (164-168): для im-вложений в историю заявки не писать (как `is_draft`, строка 508).
- `load_parent` (941-980): сейчас `Request | MessageDraft` читают `requests`; для `ImDraft` — проверка `im_members` (active, не left) по паре `(conversation_id, caller)`, а не таблица `requests`.
- `decide` (985-1030): правило `MessageDraft` копируется для `ImDraft`:

```rust
// MessageDraft: only upload (Attach) is allowed; every other intent is
// Forbidden for everyone, Admin included (drafts are invisible to public paths).
if parent.kind == ParentKind::MessageDraft && intent != Intent::Attach {
    return Err(AppError::Forbidden);
}
```
Для `ImDraft` дополнительно: читать/удалять может только автор (`DeleteOwn{uploaded_by}`, Admin не читает чужие). Для `ImMessage`: чтение по членству с учётом `visible_from_seq` / `left_seq` (A5 из RESEARCH, сверить с `im_ops` истории).
- `authorize` (244): аналог `draft_attach` для проверки «беседа открыта для отправки» (`can_post_in`).
- Лимит ≤10 файлов на черновик — в `ingest`/`authorize` для `ImDraft`; `RejectCode::TooMany` добавить рядом с `TooLarge/Empty/...` и в `packages/attachments/src/rejectText.ts` (`case 'too_many'`, текст «Не больше 10 файлов в сообщении»).

Тест-образец: `crates/trackly-app/tests/attachments_draft.rs` (шапка 1-80: `seed_user`, `ident`, `build_router`, `attachments_support`).

---

### `im_service.rs` `send_request` — WR-03, `MAX_MEDIA`, перенос (service, request-response)

**Analog:** сам `send_request` (318-560). Вся проверка и перенос — **внутри `self.writer.execute(move |conn| { let tx = conn.transaction()...`** после `member`/`can_post_in` и до `tx.commit()`.

Точки встраивания:
1. Валидация `validate_doc(&raw_doc)` вне писателя (уже есть, строки ~352-362) вернёт, помимо `mentions`, список `attachment_ids` (расширить `ValidDoc`); там же `MAX_MEDIA`.
2. Внутри писателя, рядом с блоком проверки `reply_to_id`/`mentions` (420-460):

```rust
if let Some(rid) = reply_to_id {
    let w = member_window(member.visible_from_seq, None);
    if !repo.message_in_window_on(&tx, conversation_id, rid, &w)? {
        return Err(validation("replyToId", "сообщение не найдено в беседе"));
    }
}
```
По этому образцу: для каждого `attachmentId` — `SELECT ... WHERE id=? AND parent_kind='im_draft' AND parent_id=conv AND uploaded_by_user_id=user AND deleted_at_utc IS NULL`; нет — `validation("doc", ...)`; затем `UPDATE attachments SET parent_kind='im_message', message_id=?` после `insert_message_on`.
3. Replay (строки 372-379): `find_by_client_id_on` возвращается ДО `can_post_in`; повтор идемпотентен — не проверять и не переносить вложения повторно.
4. Очистка черновика уже в той же транзакции: `im_ops::delete_draft_on(&tx, user_id, conversation_id)` (строка ~520) — файлы черновика переносятся, а не удаляются.
5. Ветка `text` (GWR-03) уже чистит `is_spoofing_char` (строки 335-350):

```rust
let cleaned: String = unified.chars()
    .filter(|c| !trackly_core::domain::im_doc::is_spoofing_char(*c))
    .collect();
```
Для `doc` отказ остаётся (D-17 Фазы 47); чистка делается на клиенте в `toWireDoc`.

Ошибки: `validation(field, &msg)`, `AppError::Forbidden`, `AppError::NotFound{entity,id}`; код причины — только в `tracing::debug!`, без содержимого сообщения.

---

### `im_service.rs` `draft_put` (service, CRUD)

**Analog:** он же, строки 969-1050. Сейчас:

```rust
let format = req.format.as_deref().unwrap_or("text");
if format != "text" {
    return Err(validation("format", "Недопустимый формат черновика"));
}
...
let updated = if body.is_empty() {
    im_ops::delete_draft_on(&tx, user_id, conversation_id)?;
    now
} else {
    im_ops::upsert_draft_on(&tx, user_id, conversation_id, &body, "text", now)?;
    ...
```
Разрешить `"doc"` (в `upsert_draft_on` передавать фактический формат; тело `doc` валидировать `validate_doc` мягче, но лимиты те же), сигнал `hub.publish(&[user_id], ImSignal::StateChanged{scope:"draft"})` остаётся. Пустой документ без файлов — как `body.is_empty()` (удаляет строку и осиротевшие `im_draft`-файлы, A9).

Тест-образец: `crates/trackly-app/tests/im_drafts.rs` (`world()`, `put()`, `list()` через `im_support::http::post`).

---

### Частые эмодзи: `im_emoji_recent_list` / `im_emoji_use` (service + route + repo, CRUD по пользователю)

**Analog:** `link_prefs_get` / `link_prefs_set`.

Service (`im_service.rs` 867-915):
```rust
pub async fn link_prefs_get(&self, caller: &Identity) -> Result<LinkPrefsDto, AppError> {
    let Some(user_id) = caller.user_id else { return Err(AppError::Forbidden); };
    let readers = self.readers.clone();
    tokio::task::spawn_blocking(move || {
        let conn = readers.acquire();
        im_ops::require_active_caller_on(&conn, user_id)?;
        ...
    }).await.map_err(internal)?
}
// set: self.writer.execute(move |conn| { let tx = conn.transaction()...; im_ops::...; tx.commit() })
//      затем hub.publish(&[user_id], ImSignal::StateChanged{ conversation_id: None, scope: "prefs".into() })
```
Repo (`im_ops.rs` 632-677): `INSERT ... ON CONFLICT (user_id[, emoji]) DO UPDATE SET uses = uses + 1, last_used_at_utc = excluded...`; после — обрезка до ≤24 строк. Валидировать `emoji` (длина ≤16, `is_spoofing_char` и набор).

Route (`http/im.rs` 186-233):
```rust
pub async fn handler_link_prefs_set(State(ctx): State<AppCtx>, session: Session,
    Json(p): Json<LinkPrefsSetRequestDto>) -> Result<Json<LinkPrefsDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.link_prefs_set(&who, &p).await?))
}
.route("/api/v1/link_prefs_set", post(handler_link_prefs_set))
```
Новые маршруты обязаны попасть в:
- `crates/trackly-app/tests/http_route_parity.rs` (запись `Verdict { name: "im_draft_put", reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 48): ... чат скрыт, команды Tauri нет; ..." }`, строки 295-320);
- `crates/trackly-app/tests/role_endpoint_matrix.rs` (кортежи `("im_draft_put", json!({...}))`, около 6576);
- ts-rs биндинги `export_bindings` для новых DTO (`dto/im.rs`).

---

### `im_doc.rs` `MAX_MEDIA` + GWR-04; `docSchema.ts`; `cases.json` (validator, transform)

**Analog:** `is_spoofing_char` (`im_doc.rs` 128-141) и JS-зеркало с теми же константами (`docSchema.ts` 15-35).

```rust
pub fn is_spoofing_char(c: char) -> bool {
    matches!(c as u32, 0x061C | 0x200B | 0x200C | 0x200E | 0x200F
        | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x2069 | 0xFEFF)
}
```
Расширить синхронно в Rust, JS (функция `isSpoofingCp`, мутант в гейте её уже держит) и `cases.json`: U+00AD, U+115F, U+1160, U+180E, U+206A..206F, U+3164, U+FFA0 и одиночный U+200D. Внимание: в `check-chat-doc-parity.mjs` есть мутант «ZWJ U+200D добавлен в набор невидимых» с якорем `'    u === 0x200b ||\n'` — при правке набора якорь и сам мутант придётся пересмотреть (иначе selftest упадёт «якорь встречается N раз»). `MAX_MEDIA` — константа рядом с `MAX_MENTIONS` в обоих языках.

---

### `ui/scripts/check-chat-doc-parity.mjs` и новые гейты (gate, transform)

**Analog:** `check-chat-doc-parity.mjs` — эталон структуры для `check-chat-editor-schema.mjs`, `check-chat-emoji.mjs`, `check-chat-render-safety.mjs`.

Каркас (строки 1-60, 220-300):
```js
const DEFAULT_IMPL = path.join(UI_ROOT, 'src/lib/chat/docSchema.ts');   // сменить на packages/chat/src/doc/docSchema.ts
const FIXTURE = path.join(REPO_ROOT, 'scripts/fixtures/chat-doc/cases.json');
const MIN_OK = 41; const MIN_REJECT = 132; const MIN_HREF = 111;       // поднять после расширения cases.json
// TS снимается typescript.transpileModule, модуль грузится data:-URL (Node 20-совместимо)
const MUTANTS = [{ name: '...', anchor: '    case \'mailto\':\n', to: '...' }, ...];
// selftest: якорь обязан встречаться РОВНО один раз; немутированная копия зелёная; мутант краснит
```
Правила для новых гейтов (память проекта):
- Мутировать РЕАЛЬНЫЙ исходник с уникальным якорем (проверка `count === 1`), а не искусственный кейс; грепающему гейту нужна мутация-перестановка, не только удаление.
- Гейты грузятся без рантайма Svelte; под Node 20 (CI) проверять `nvm use 20.11.0`; ленивый `import()` в рун-гейтах красный в CI.
- Для `check-chat-editor-schema.mjs`: `getSchema()` без DOM + `toWireDoc` на перечне враждебных входов (`orderedList.type:null`, `link.target/rel`, `horizontalRule`, `\r`, U+202A, пустой text) + прогон через `validateDoc` зеркала.

Подключение: в `ui/package.json` -> `lint` пара `node scripts/X.mjs --selftest && node scripts/X.mjs` (см. цепочку `check-chat-doc-parity.mjs --selftest && ...`); обязательно также проверяют `check-lint-selftest-wiring.mjs` и `check-gate-coverage.mjs` + `ui/scripts/fixtures/gate-coverage.baseline.json` (поле `files`, `pinned`; сверить, как перечислен `docSchema.ts` после переноса — grep по `docSchema` в baseline вернул пусто, значит запись создаётся/закрепляется явно).

Перенос зеркала: `node ui/scripts/_move-codemod.mjs --apply ui/src/lib/chat/docSchema.ts=packages/chat/src/doc/docSchema.ts` (`git mv` + переписывание спецификаторов + `ui/scripts/fixtures/move-map.json`); код гейтов в `ui/scripts` кодмод **не трогает** — путь `DEFAULT_IMPL` править вручную. Режим `--classify <from>` — сначала проверить, что файл переносим.

---

### `packages/chat/src/editor/Editor.svelte` (component, event-driven)

**Analog:** `packages/chat/src/components/Composer.svelte` (граница ввода целиком там; остальной экран не меняется).

Сохранить контракт:
```svelte
let { conversationId, disabled = false, roomTitle = null }: {...} = $props();
const MAX_HEIGHT_RATIO = 0.4;                         // рост до 40% [data-chat-area]
const COUNTER_FROM = Math.floor(COMPOSER_MAX_CHARS * 0.9);   // счётчик у предела (D-13)
function submit(): void { if (!sendable) return; send(conversationId); el?.focus(); }
function onkeydown(e: KeyboardEvent) { if (composerKeyAction(e) !== 'send') return; e.preventDefault(); submit(); }
// значение: chatDrafts.conversationId === conversationId ? chatDrafts.editorValue : ''
// запись в стор — setText(conversationId, ...) из обработчика, НЕ из $effect
```
Новое: `let editor = $state.raw<Editor | null>(null)` (не `$state`), создание в `onMount` + `destroy` в cleanup, `{#key conversationId}` для смены беседы, сигнал в стор из `onUpdate`. Подсказка под полем сейчас «Enter — отправить, Shift+Enter — новая строка» — в списке/блоке кода меняется на Ctrl+Enter. Кнопка «@» скрыта в диалоге (D-20): `roomTitle !== null`.

Стили: токены `--lk-*` (`--lk-border-strong`, `--lk-accent`, `--lk-focus`, `--lk-radius-lg`), иконки `@trackly/link-design/Icon.svelte`. Выпадающие списки панели «Aa» — свой `Dropdown`, не `<select>`.

---

### `packages/chat/src/policies/composerKeys.ts` (utility, event-driven)

**Analog:** он же, целиком (чистая функция, без рун/DOM; проверяется `check-chat-send.mjs`).

```ts
export function composerKeyAction(e: ComposerKeyEvent): ComposerKeyAction {
  if (e.key !== 'Enter') return 'none';
  if (e.isComposing || e.keyCode === 229) return 'none';
  return e.shiftKey ? 'newline' : 'send';
}
export function canSend(text: string): boolean {...}   // заменить на проекцию plainProjection + наличие медиа
```
Расширить: `ctrlKey`/`metaKey` + контекст (`inList`/`inCodeBlock`) -> Enter = перевод блока, Ctrl+Enter = отправка; физические клавиши `event.code ∈ {KeyB,KeyI,KeyU,KeyK}` при кириллице (D-11). Любой свой обработчик начинается с `if (view.composing || e.isComposing || e.keyCode === 229) return`. Поднять `--selftest` гейта `check-chat-send.mjs` (мутанты IME-проверки).

---

### `packages/chat/src/stores/drafts.svelte.ts` (store, CRUD/event-driven)

**Analog:** он же. Сохранить: `registerUserScopedReset(() => { resetState(); releaseUser(getChatHost().userId()); })`, монотонные `stamp`, цепочки `tails` на беседу, `clearedAt`, debounce `DRAFT_DEBOUNCE_MS = 500`, локальная копия в `storage` по `draftKey(userId)`, «последний писавший».

Изменения: `editorValue: string` -> документ (`unknown` JSON) + `chips[]`; `readStored`/`restoreText` читают оба формата (`format 'text'` -> `textToDoc`, `'doc'` как есть), пишут всегда `doc`. Любой новый стор с рунами — `.svelte.ts` + `registerUserScopedReset` (гейт `check-user-scoped-reset.mjs`).

`emojiRecent.svelte.ts` строить по тому же шаблону (reset при смене пользователя, подписка `subscribeResync` из `realtime.svelte`, сервер — источник истины).

---

### `packages/chat/src/editor/AttachmentChips.svelte` (component, file-I/O)

**Analog:** `ui/src/features/requests/chat/ChatComposer.svelte` (черновик с чипами) + `packages/attachments`.

Импорты (строки 1-30 аналога):
```ts
import AttachmentTypeIcon, { iconKindForMime } from '@trackly/attachments/AttachmentTypeIcon.svelte';
import { rejectLine } from '@trackly/attachments/rejectText';
import { formatFileSize } from '@trackly/kit/utils/formatFileSize';
import { parseAppError } from '@trackly/transport/errors';
const ACCEPT = '.jpg,.jpeg,.png,.webp,.gif,.heic,.heif,.pdf,.doc,.docx,.xls,.xlsx,.odt,.ods,.txt,.csv,.log,.zip,.7z';
```
Загрузка: `uploadAttachment(parentKind, parentId, file)` (`packages/attachments/src/api.ts` 90-130; Tauri raw-invoke либо `FormData` на `/api/v1/attachments_upload`; не бросает, отказ в `rejectCode`). Для im: `uploadAttachment('im_draft', conversationId, file)`. Имя скриншота из буфера — `screenshotName(ext)` аналога. Отказ показывать в чипе через `rejectLine(name, code, size, maxBytes)`; `limitMb` для текста лимита. В пакете `@trackly/chat` не импортировать `ui/`-код (`check-workspace-boundaries.mjs`): `ChatComposer` — образец, не зависимость; общие куски (`draftStore`) переносить в пакет, а не импортировать.

Просмотр — `@trackly/attachments/AttachmentViewer.svelte`, плитки — `AttachmentTile.svelte`.

---

### `packages/chat/src/render/DocView.svelte` (component, transform)

**Analog:** `packages/chat/src/components/MessageGroup.svelte` (сейчас `<span class="body">{m.bodyText}</span>` — текстовый узел с `white-space: pre-wrap`; мета и `data-seq` на каждом сообщении сохранить, на них держится прочтение) и `ui/src/features/requests/chat/linkify.ts` + `check-chat-linkify.mjs` (кусочное разбиение без `{@html}`).

Правила: рекурсивный компонент, без `{@html}`/`innerHTML`; `<a href>` только для http/https/mailto (`isAllowedHref`), UNC/file — `<span role="link" tabindex="0" data-href>` без `href` (IN-01); `href` ставить через атрибут, не интерполяцией строки. Эмодзи — `<img alt={char} draggable="false">`. Метаданные вложений — из DTO `attachments[]`; нет записи — плейсхолдер «Файл недоступен».

Совместимость превью: `policies/preview.ts` (гейт `check-chat-preview.mjs`) расширить правилами D-06 («Изображение», «Файл: имя», «N файлов» через `Intl.PluralRules('ru')`).

---

### `packages/chat/package.json` (config)

**Analog:** он же. Сейчас:
```json
"exports": { "./components/*": "./src/components/*", "./stores/*": "./src/stores/*.ts", "./*": "./src/*.ts" },
"dependencies": { "@trackly/kit": "workspace:*", "@trackly/link-design": "workspace:*", "@trackly/transport": "workspace:*" }
```
Добавить записи для `./doc/*`, `./editor/*`, `./render/*`, `./emoji/*` (правило из `packages/README.md`: новый подкаталог = запись в `exports`) и TipTap-зависимости точной фиксацией `-E` (3.35.0). Проверить `check-workspace-boundaries.mjs`.

---

## Shared Patterns

### Писатель SQLite и права
**Source:** `im_service.rs` (`send_request`, `draft_put`, `link_prefs_set`)
**Apply to:** все новые записи (частые эмодзи, перенос вложений, doc-черновик)
- `caller.user_id` из `Identity`, иначе `AppError::Forbidden`.
- Чтение — `self.readers.acquire()` в `spawn_blocking`; запись — `self.writer.execute(move |conn| { let tx = conn.transaction()...; im_ops::require_active_caller_on(&tx, user_id)?; ...; tx.commit() })`.
- Состояние, от которого зависит решение, читается внутри писателя (TOCTOU).
- WS-сигнал после коммита вне замыкания: `hub.publish(&[user_id], ImSignal::StateChanged{...})`.

### Валидационные ошибки
**Source:** `im_service.rs`
`validation("doc", &e.message)`; машинный код только в `tracing::debug!`; пользователю — русский текст; содержимое сообщений в логи не попадает.

### Транспорт: HTTP-маршрут = тонкий адаптер
**Source:** `crates/trackly-app/src/http/im.rs` — `session_identity(&session).await?` + вызов `ctx.im.*`. Новые маршруты — в `router()` и в паритетные тесты.

### Чистые политики + гейт
**Source:** `packages/chat/src/policies/*.ts` + `ui/scripts/check-chat-*.mjs`
Логика без рун и DOM, чтобы гейт Node мог её исполнить; рантайм-поведение редактора (IME, раскладки, буфер Word) доказывает только живая UAT (память: компиляторные гейты не видят рантайм).

### Сброс при смене пользователя
**Source:** `packages/chat/src/stores/drafts.svelte.ts` (строки 6-8, 75-95)
`registerUserScopedReset(() => { ...сброс состояния...; })` во всех новых `.svelte.ts` (гейт `check-user-scoped-reset.mjs`).

### Приватность
Фикстуры `cases.json`, данные эмодзи, UNC-примеры, тесты: только вымышленные имена («Иванов И.И.», «Петров П.П.») и хосты вида `\\server01\share`; грепать до коммита.

## No Analog Found

| File | Role | Data Flow | Reason |
|---|---|---|---|
| `packages/chat/src/editor/extensions/*` (mention, emoji, image, attachment, indent, linkify UNC/file, physicalKeys, paste) | plugin | event-driven | В репозитории нет редактора ProseMirror/TipTap; брать RESEARCH Pattern 1/6/7 |
| `packages/chat/src/emoji/data/emoji-ru.json`, `svg/*.svg`, `search.ts` | data/utility | transform | Эмодзи-набора в проекте нет; генерация из emojibase-data + Twemoji (CC-BY 4.0, атрибуция) |
| Контекстное меню «Ответить» + кнопка при наведении (§7.9) | component | event-driven | Нет общего контекстного меню в чате; ближайшее — `ConversationMenu.svelte` и `ActionMenu` (`portal`-режим, память: чинить дефолт) — смотреть вручную |
| Скрипт генерации набора эмодзи (dev-time) | utility | batch | Одноразовый; образец оформления скриптов — `ui/scripts/_*.mjs` (с `_`, не гейт) |

## Metadata

**Analog search scope:** `packages/chat`, `packages/attachments`, `ui/scripts`, `ui/src/lib/chat`, `ui/src/features/requests/chat`, `crates/trackly-app/{src,tests}`, `crates/trackly-core/src/domain`, `crates/trackly-infra/{src/repos,tests}`, `migrations`
**Files scanned:** ~30 (читались целиком или целевыми диапазонами)
**Pattern extraction date:** 2026-12-10
