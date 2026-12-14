# Фаза 50: Операции над сообщениями — Исследование

**Исследовано:** 2026-12-15
**Домен:** серверная модель мессенджера `im_*` (Rust, rusqlite, единственный писатель) + клиент `packages/chat` (Svelte 5)
**Уверенность:** HIGH по серверным точкам расширения (прочитан код), MEDIUM по UI-деталям (живая проверка нужна)

<user_constraints>
## User Constraints (из 50-CONTEXT.md, дословно по существу)

### Locked Decisions
- **D-01** Правка без ограничения по времени; прежние версии — снимки в `im_message_revisions`; участникам — только текущая версия с пометкой «изменено».
- **D-02** При правке вложения меняются свободно (те же лимиты D-01/D-02 Фазы 49: размер на файл, ≤10 файлов); документ правки проходит ту же серверную валидацию, что `im_send` (схема, WR-03 привязка `attachmentId` к беседе и автору, лимиты, GWR-03/04).
- **D-03** ↑ в пустом поле — правка моего последнего сообщения в беседе; Esc — отмена; самолётик заменяется галочкой «Сохранить».
- **D-04** Цитата в ответе показывает текущую версию оригинала (`reply_to_id`, не снимок); после удаления — «Сообщение удалено», переход не работает.
- **D-05** Удаление своего без ограничения по времени, через модалку-подтверждение (UI-SPEC §13); отмены нет.
- **D-06** Удалённое у всех — «Сообщение удалено»; текст не отдаётся клиенту ни в одном DTO (лента, `im_sync`, цитата, превью сайдбара, плашка закрепа, «Информация», поиск, события доставки). Признак — **явное поле DTO** (WR-06 Фазы 47), не кодирование в `body_json`; формат описать в ADR 0003, учесть в схеме, JS-зеркале, golden-фикстуре.
- **D-07** Любой путь, меняющий/удаляющий `body_text`, обязан обновлять/удалять строку `im_messages_fts` в той же транзакции писателя; гейт `im_changed_gate` расширяется.
- **D-08** Файлы удалённого сообщения скрываются, но остаются на сервере; недоступны ни в ленте, ни по прямому адресу (проверка в маршруте выдачи); стираются только purge администратора (Фаза 52).
- **D-09** Удаление закреплённого снимает закреп.
- **D-10** `left_effective_on` и окно исключённого (ADR 0003 §8) учитывают `deleted` снимка ревизии; удаление после выхода не открывает ему текст и не оставляет прежнюю версию сверх правил D-13 Фазы 47.
- **D-11** В архивной комнате, в диалоге с отключённым, в комнате где я не участник (вышел/исключён): запрещены правка, удаление, реакции, закрепление (сервер — отказ, в меню пунктов нет). Остаются «Копировать текст», «Переслать», «Информация».
- **D-12** Облачко — 6 эмодзи из общего «Часто используемые» (D-18 Фазы 49); поставленная реакция увеличивает счётчик; пока пусто — 👍 ❤️ 😂 😮 😢 🙏; плюс «+» — полный выбор.
- **D-13** Кнопка «☺+» при наведении рядом с «Ответить»; щелчок по чужому чипу — присоединиться, по своему — снять. Облик по UI-SPEC §7.9, показать пользователю на живой проверке.
- **D-14** ≤3 своих реакций на сообщение; при четвёртой самая старая моя снимается молча; решение атомарно в писателе.
- **D-15** В беседе одно закреплённое сообщение; новое заменяет прежнее.
- **D-16** В комнате закрепляют/открепляют только Автор комнаты и администратор; в диалоге 1:1 — оба.
- **D-17** Закрепление порождает системную строку («Закреплено сообщение: Иванов И.И.»); открепление строки не порождает; плашка показывает текущую версию.
- **D-18** Пересылка — в несколько бесед сразу, до 10 (чекбоксы); отклонение от UI-SPEC §7.11; только беседы, куда я могу писать.
- **D-19** Без комментария.
- **D-20** Пересланное — независимая копия (снимок на момент пересылки), принадлежит переславшему; подпись хранит исходного автора первого сообщения; вложенных «переслано из пересланного» нет.
- **D-21** Вложения копируются в целевую беседу (права — по целевой); дедупликация по хэшу — на усмотрение исследователя.
- **D-22** @упоминания и «@все» в пересланном не срабатывают заново (чипы видны, уведомлений/пробивания заглушения/проверки права на @все нет).
- **D-23** Переслать можно из беседы «только чтение», но не удалённое и не неотправленное.
- **D-24** Время прочтения — момент, когда курсор прочтения участника прошёл сообщение (правило D-05 Фазы 48); нужна новая запись времени продвижения курсора; схема — на усмотрение исследователя.
- **D-25** В комнате «Прочитали» — текущие участники плюс вышедшие/исключённые, успевшие прочитать до выхода; «Ещё не прочитали» — только текущие; автор не показывается; видят все участники.
- **D-26** В 1:1 — «Прочитано: сегодня, 14:35» / «Ещё не прочитано» и ✓/✓✓ на своих сообщениях.
- **D-27** Поиск по всем моим беседам в пределах видимой истории (включая вышедшего — до выхода, окно §8); убранные из списка не ищутся; удалённые — никогда; запрос всегда соединяется с членством в SQL.
- **D-28** Только поиск в сайдбаре (секция «Сообщения»); внутри открытой беседы поиска нет.
- **D-29** Результаты сначала новые; по 20, «Показать ещё» уходит в прошлое; щелчок — открыть беседу, догрузить историю, прокрутить, подсветить на 2 с.

### Claude's Discretion
Схема таблиц реакций, закрепа сообщения (поле беседы или таблица), времени прочтения; меняют ли реакции `rev` сообщения или идут отдельным каналом дельты. Хранение копий вложений при пересылке (копия файла или общее содержимое по хэшу). Путь для запросов <3 символов. Формат поля удалённости в DTO и его отражение в ADR 0003, зеркале и фикстуре. Потолки: максимум строк в «Информации» для больших комнат.

### Deferred Ideas (OUT OF SCOPE)
Поиск внутри открытой беседы; комментарий к пересылке; отмена удаления тостом «Отменить». Не входит также: модерация администратора, история правок для администратора, режим расследования, purge (Фаза 52); уведомления/тосты/заглушение (Фаза 51); пересылка нескольких сообщений разом.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Описание | Опора исследования |
|----|----------|--------------------|
| MOP-01 | Правка своего сообщения, пометка карандашом | `im_edit`: снимок → UPDATE (body_json/body_text/rev/edited_at_utc) → FTS-обновление; поле DTO `editedAtUtc`; редактор в режиме правки |
| MOP-02 | Удаление; текст нигде не виден | `im_delete` + блокировка тела в строке + `deleted` в DTO + слой видимости (14 точек, раздел «Слой видимости») |
| MOP-03 | Облачко частых + полный выбор; ≤3 реакции, снимается старейшая | таблица `im_reactions`, `im_react` (идемпотентный set), реакция бампит rev, учёт в `im_emoji_recent` |
| MOP-04 | Контекстное меню | наполнение `MessageContextMenu.svelte`; чистая политика видимости пунктов (`messageMenuPolicy.ts`) + гейт |
| MOP-05 | «Информация»: кто/когда прочитал, реакции, ✓/✓✓ | таблица `im_read_advances`, `im_message_info`; ✓✓ уже есть через `peerLastReadSeq` |
| MOP-06 | Пересылка с исходным автором | `im_forward`, колонки `fwd_*`, копия вложений по хэшу, ремап `attachmentId` в документе |
| MOP-07 | Закрепление, плашка над лентой | `im_conversations.pinned_message_id`, системная строка, поле в сводке беседы |
| MOP-08 | Поиск по сообщениям во всех беседах | `im_search`: FTS5 trigram + JOIN с членством; <3 символов — путь через `tr_fold` |
</phase_requirements>

## Резюме

Фаза целиком опирается на уже существующие точки расширения: единственного писателя (`im_service.rs` -> `im_ops.rs`/`im_sqlite.rs`), снимки ревизий (`snapshot_message_revision_on` + гейт D в `im_changed_gate.rs`, который уже краснит любой `UPDATE im_messages` по телу/удалению без снимка), FTS5-таблицу `im_messages_fts` (rowid = id сообщения, индексируется только `kind='text'`), колонки `edited_at_utc`/`deleted_at_utc`/`deleted_by_user_id` в `im_messages` и контекстное меню-каркас из Фазы 49. Новых зависимостей (crates/npm) фаза не требует.

Главный риск фазы — **слой видимости**: сегодня `MSG_COLS` и `ImMessageRow` не знают о `deleted_at_utc`, поэтому ни один из запросов (`messages_after_rev_on`, `history_range_on`, `left_view_rows_on`, `unread_count_on`, `preview_last_on`, `build_dtos_on` для цитат, `attachments_of_messages_on`, `authorize_im` для файлов) удалённое не фильтрует. Единственный надёжный приём — **многослойная защита**: (1) при удалении тело в строке `im_messages` затирается нейтральным пустым документом, оригинал остаётся только в `im_message_revisions` (читать может только Фаза 52); (2) `to_dto` — единая точка, где при `deleted` обнуляются тело, вложения, реакции; (3) SQL-фильтры там, где удалённое не должно участвовать вовсе (поиск, непрочитанное, ответ на удалённое, выдача файла, пересылка). Каждая точка закрывается гейтом/тестом-мутацией.

Второй риск — **семантика `rev` для реакций и закрепа**. Рекомендация: реакции и закреп бампят `rev` сообщения (одним `bump_last_seq_on`), чтобы существующий механизм дельты `im_sync` по курсору доставлял их без нового канала; при этом **снимок ревизии делается на каждый бамп rev** (правка, удаление, реакция), иначе окно исключённого (`left_effective_on`) для сообщения, изменённого после выхода, ошибочно отдаст надгробие. Побочный эффект — в `seq` беседы появятся «дыры» (номер без строки сообщения); все потребители уже считают по строкам, но это надо покрыть тестами (раздел «Подводные камни»).

**Основная рекомендация:** одна аддитивная миграция `V067__im_message_ops.sql` (реакции, прочтения по времени, закреп в беседе, колонки пересылки, колонка `edited_at_utc` в ревизиях); семь новых маршрутов `im_edit`, `im_delete`, `im_react`, `im_message_pin`, `im_forward`, `im_message_info`, `im_search`; в DTO — явные поля `deleted`, `editedAtUtc`, `reactions`, `forwardedFrom`; расширить гейты (FTS+снимок рядом с каждой записью тела, реестр новых мутаторов, реестр точек слоя видимости).

## Карта архитектурной ответственности

| Возможность | Основной уровень | Вторичный | Обоснование |
|-------------|------------------|-----------|-------------|
| Правка/удаление/реакции/закреп/пересылка (решение и запись) | API / Backend (писатель) | — | TOCTOU: права, лимит 3 реакций, can_post решаются в транзакции писателя |
| Слой видимости удалённого | API / Backend (DTO-сборка, SQL) | Клиент (рендер по `deleted`) | Клиенту текст не отдаётся вовсе; клиент не фильтрует, а только рисует |
| FTS-индекс | БД (`im_messages_fts`) | Backend (норм. `norm_fts`) | Обновляется в той же транзакции, что и тело |
| Время прочтения | БД (`im_read_advances`) | Backend (`advance_read_on`) | Фиксируется там, где двигается курсор |
| Меню, облачко, модалки, режим правки | Клиент (`packages/chat`) | — | Чистая политика пунктов — отдельный модуль (для гейта) |
| Поиск | Backend (FTS + членство) | Клиент (секция сайдбара, переход) | Членство обязательно в SQL |
| Доставка | Backend `im_changed` + `im_sync` | Клиент (дельта по курсору rev) | Новых сигналов не нужно (ADR 0003 §7) |
| Файлы удалённого | Backend (`authorize_im`) | БД (строки сохраняются) | D-08 |

## Стандартный стек

Новых библиотек нет — только то, что уже в репозитории. Версии смотреть в `Cargo.toml` (CLAUDE.md расходится): `rusqlite 0.41` (bundled, features `functions`, `serde_json`, `backup`), `refinery 0.10`, SQLite 3.54.1 [VERIFIED: `Cargo.toml`, python sqlite3 в этой сессии]. Фронтенд — Svelte 5 + `@trackly/link-design` (`LkMenu`, модалки), без новых пакетов.

**Package Legitimacy Audit:** новых внешних пакетов фаза не устанавливает — slopcheck не требуется. Удалено/помечено подозрительным: нет.

### Don't Hand-Roll

| Проблема | Не писать | Использовать | Почему |
|----------|-----------|--------------|--------|
| Валидация документа правки | свой разбор JSON | `validate_doc` + `relabel_mentions` (`im_doc.rs`) | схема, лимиты, GWR-03/04, подпись упоминаний — уже есть |
| Привязка файлов правки | свой UPDATE | `claim_draft_attachment_on` | WR-03: беседа+автор+черновик |
| Проверка emoji | своя | вынести из `emoji_use` в общий `validate_emoji(&str)` | один набор правил (спуфинг, ZWJ) |
| Окно видимости | свои сравнения seq | `member_window` + `message_in_window_on` + `left_effective_on` | единая реализация окна |
| Права записи | копия условий | `can_post_in` через общий `require_can_write_on` | D-11 = те же условия, что у `im_send` |
| Поиск подстроки | LIKE по `body_text` | FTS5 trigram (≥3) + `tr_fold`-путь (<3) | LIKE регистрозависим для кириллицы (проверено) |
| Содержимое файла при пересылке | копирование блоба | новая строка `attachments` с тем же `content_hash` | блобы адресуются хэшем, `count_by_hash_on` ведёт счёт ссылок |
| Заморозка/редактирование времени | `Date` на клиенте для «прочитано» | `readAtUtc` с сервера, форматирование `policies/dates.ts` | уже есть форматтер дат чата |

## Архитектурные паттерны

### Схема потока

```
Клиент (packages/chat)                    Сервер (axum/Tauri-прокси → ImService)           БД (SQLite, WAL)
 меню/облачко/редактор ──POST /api/v1/im_*──► проверка вызывающего (require_active_caller_on)
                                              writer.execute( tx ):
                                               ├ членство + can_post (D-11) + права (автор / Автор комнаты / админ)
                                               ├ snapshot_message_revision_on  (каждый бамп rev)
                                               ├ bump_last_seq_on → новый rev
                                               ├ UPDATE im_messages / INSERT im_reactions / UPDATE im_conversations.pinned_*
                                               ├ FTS: UPDATE/DELETE im_messages_fts (правка, удаление)
                                               └ commit
                                              после commit: hub.publish(recipients, im_changed{conv, rev})
 WS im_changed ─► im_sync(cursor rev) ─────► messages_after_rev_on / left_view_* ─► to_dto (единая точка слоя видимости)
 поиск ──im_search──► FTS MATCH ⨝ im_members (окно, hidden, deleted IS NULL) ─► сниппет (текст оригинала)
 «Информация» ──im_message_info──► членство+окно ─► last_read_seq/im_read_advances/im_reactions
```

### Рекомендуемая структура изменений
```
migrations/V067__im_message_ops.sql          # аддитивно, user_version = 67 последней строкой
crates/trackly-core/src/domain/im.rs         # ImSystemEvent::MessagePinned, константы (REACTIONS_PER_USER_MAX=3, FORWARD_MAX_TARGETS=10, SEARCH_PAGE=20), права закрепа
crates/trackly-core/src/domain/im_doc.rs     # remap_attachment_ids (для пересылки), используется validate_doc после
crates/trackly-infra/src/repos/im_sqlite.rs  # MSG_COLS + deleted/edited/fwd_*, left_effective_on(deleted), search_*, reactions_*
crates/trackly-infra/src/repos/im_ops.rs     # *_on мутаторы: edit/delete/react/pin/forward, advance_read_on + запись im_read_advances
crates/trackly-app/src/services/im_service.rs# 7 новых методов; to_dto/build_dtos_on/preview_last_on/unread — слой видимости
crates/trackly-app/src/http/im.rs            # 7 маршрутов
crates/trackly-app/src/dto/im.rs             # поля DTO + запросы/ответы
docs/adr/0003-chat-model-fts-delivery.md     # «Дополнения Фазы 50»
packages/chat/src/{types.ts, components/*, policies/messageMenu.ts, stores/*}
ui/scripts/check-chat-*.mjs + fixtures/      # гейты и golden-фикстура
```

### Паттерн 1: мутатор писателя (единый шаблон для edit/delete/react/pin)
Порядок внутри `writer.execute`: `require_active_caller_on` → `member_row_on` (NotFound для нечлена) → `conversation_row_on` → общий `require_can_write_on` (D-11, `can_post_in`, как в `send_request`) → права на сообщение → `snapshot_message_revision_on` → `bump_last_seq_on` → запись → FTS (если менялось тело) → `commit`; публикация `ImSignal::Changed` строго ПОСЛЕ `.await` писателя (гейты A/B `im_changed_gate`). Регистрировать каждый новый метод в `VERDICTS` гейта и в `im_caller_active_gate` [CITED: `crates/trackly-app/tests/im_changed_gate.rs`].

### Паттерн 2: слой видимости через единый `to_dto`
Одна функция формирует DTO для history, sync, ответа на мутацию и пересылки. Для `deleted`: `body_json` = пустой документ-обёртка, `body_text` = "", `attachments = []`, `reactions = []`, `reply_to` по правилам цитаты, `deleted = true`. Прочие потребители строки (`preview_last_on`, `ImLastMessageDto`, закреп, поиск) обязаны получать то же через общую функцию `visible_text(row)`.

### Антипаттерны
- Кодировать удалённость в `body_json` (`{"tombstone":true}` как сейчас в `left_effective_on`) — WR-06 это запрещает; заменить явным полем.
- Реакции отдельным каналом дельты («reactions_rev» + `OR` в `rev > ?`): ломает индекс `(conversation_id, rev)` и `count_after_rev_on`; не использовать.
- Пересылка «через `send_request`» с перевалидацией упоминаний: проверит право на @все и право упомянутого быть участником — D-22 запрещает; нужен отдельный путь без проверок упоминаний.
- Закреп через существующую `im_pins`/`im_pin`: это личное закрепление БЕСЕД (V063, ≤10) — не путать; новое имя маршрута `im_message_pin`, поле `pinned_message_id` в `im_conversations`.

## Проектные решения для планировщика (Claude's Discretion — рекомендации)

### 1. Схема V067 (аддитивная; никаких DROP/перестроек — урок V042; `PRAGMA user_version = 67;` ПОСЛЕДНЕЙ строкой — урок V050)
```sql
-- реакции (MOP-03): id AUTOINCREMENT задаёт «самую старую»
CREATE TABLE im_reactions (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  message_id INTEGER NOT NULL, user_id INTEGER NOT NULL, emoji TEXT NOT NULL,
  rev INTEGER NOT NULL,            -- rev беседы на момент установки (для окна исключённого)
  created_at_utc INTEGER NOT NULL,
  UNIQUE (message_id, user_id, emoji));
CREATE INDEX idx_im_reactions_msg ON im_reactions (message_id);
-- прочтения по времени (MOP-05, D-24)
CREATE TABLE im_read_advances (
  conversation_id INTEGER NOT NULL, user_id INTEGER NOT NULL,
  up_to_seq INTEGER NOT NULL, at_utc INTEGER NOT NULL);
CREATE INDEX idx_im_read_adv ON im_read_advances (conversation_id, up_to_seq, user_id);
INSERT INTO im_read_advances SELECT conversation_id, user_id, last_read_seq, last_read_at_utc
  FROM im_members WHERE last_read_seq > 0 AND last_read_at_utc IS NOT NULL;   -- бэкфилл (приближение)
-- закреп сообщения (MOP-07)
ALTER TABLE im_conversations ADD COLUMN pinned_message_id INTEGER NULL;
ALTER TABLE im_conversations ADD COLUMN pinned_by_user_id INTEGER NULL;
ALTER TABLE im_conversations ADD COLUMN pinned_at_utc INTEGER NULL;
-- пересылка (MOP-06)
ALTER TABLE im_messages ADD COLUMN fwd_author_user_id INTEGER NULL;
ALTER TABLE im_messages ADD COLUMN fwd_author_name TEXT NULL;   -- ФИО заморожено на момент пересылки
-- снимок хранит «изменено» (для окна исключённого)
ALTER TABLE im_message_revisions ADD COLUMN edited_at_utc INTEGER NULL;
PRAGMA user_version = 67;
```
`ADD COLUMN` не требует перестройки; refinery встраивает миграции через `build.rs` (после 2026-11-17 новый `.sql` пересобирает крейт) [CITED: память `embed_migrations_stale_build`]. Проверка: тест `im_migration.rs` на `user_version == 67` и на бэкфилл.

### 2. Реакции бампят `rev` сообщения
`UPDATE im_messages SET rev = <новый seq беседы>` + снимок до этого. Тело не меняется. Плюсы: дельта `im_sync` и счётчики порога reload работают как есть; ресинк/`resync_required` покрыты. Минусы: «дыры» в `seq` беседы (бамп без строки сообщения) — проверить потребителей: `unread_count_on` (считает строки, ок), `advance_read_on` (`MIN(up_to, last_seq)` — курсор может уйти в дыру, безвредно), `Around/Before/After` в истории (по строкам), клиентская «NewDivider»/джампы по seq. [ASSUMED: клиент нигде не вычисляет `lastSeq - lastReadSeq` как число непрочитанных — `unreadCount` приходит с сервера, но JS-код надо прогрепать (`rg "lastSeq" packages/chat`)].
Снимок на каждый бамп: 1 строка ≈ размер тела (≤20 000 знаков); для шторма реакций допустимо. Если планировщик захочет экономию — «снимок только если с последнего снимка тело изменилось» нельзя: `revision_as_of_on` ищет по `rev`, пропуск снимка создаёт ложное надгробие у исключённых (разобрано выше).

### 3. Реакции — идемпотентный `set`, не toggle
`im_react {conversationId?, messageId, emoji, present}` (повтор при ретрае безопасен). `present=true`: INSERT OR IGNORE; если строка уже есть — ничего не меняется и `rev` не растёт (нет шума). Лимит: после вставки `SELECT COUNT(*)` своих реакций на сообщение; если >3 — `DELETE` строки с минимальным `id` этого пользователя (в той же транзакции; новая реакция не удаляется, т.к. имеет максимальный `id`). Внутри той же транзакции `emoji_use_on` (D-12). Реакция на удалённое/системное/не своё окно — отказ. В окне исключённого реакции видны только с `rev <= left_seq`; снятые после выхода реакции исчезают (приемлемо, фиксируется в ADR).

### 4. Закреп
Поля в `im_conversations` (одно закреплённое — D-15). `im_message_pin {conversationId, messageId|null}`: права D-16 (комната: `member.role == 'creator'` или `caller.role == Admin` и при этом участник; диалог: любой участник; шаблон проверки `@все` в `send_request`). Закреп: `bump_last_seq_on` + системная строка `ImSystemEvent::MessagePinned` (`"Закреплено сообщение: {ФИО закрепившего}"`, `code = "message_pinned"`; путь `push_system_on` уже ставит seq/rev); открепление: только бамп `last_seq` без строки (чтобы курсор отстал и `im_sync` отдал сводку; комнатный `continue` при `c >= last_seq` иначе проглотит изменение) [VERIFIED: `im_service.rs::sync`]. Удаление закреплённого — в той же транзакции, что и удаление (D-09). Сводка беседы получает `pinnedMessage: {id, seq, authorFullName, preview} | null`, собираемый через ту же `visible_text`; для вышедшего/до `visible_from_seq` — `null` (рекомендация, [ASSUMED]).

### 5. Время прочтения
Запись в `im_read_advances` внутри `advance_read_on` при `after > before` (значение `after`, `now`). Время прочтения сообщения `seq=s` пользователем `u`: `MIN(at_utc)` по `up_to_seq >= s`; нет строки при `last_read_seq >= s` (старые данные без бэкфилл-времени) — «прочитано, время неизвестно». Рост таблицы — одна строка на продвижение курсора; потолок не вводить, но индекс обязателен. `advance_read_on` уже вызывается только для не вышедших участников, поэтому у вышедших остаётся замороженный `last_read_seq` (D-25 «успевшие прочитать до выхода» получается сам собой).

### 6. Пересылка и вложения
Колонки `fwd_author_user_id`/`fwd_author_name` в копии. Исходник читается через **эффективное для вызывающего содержимое** (для вышедшего — `left_effective_on`, а не текущая строка: иначе пересылка из «только чтения» утечёт текст, изменённый после выхода). Для каждого живого вложения исходника — новая строка `attachments` (`parent_kind='im_message'`, `parent_id = id копии`, тот же `content_hash`, `original_name`, `mime`, `size_bytes`, `uploaded_by_user_id = переславший`); блоб не копируется, миниатюры общие, учёт ссылок ведёт `count_by_hash_on` — удаление оригинала копию не ломает [VERIFIED: схема V050, `attachment_service.rs:866`]. В документе нужен ремап `attachmentId` старый→новый (новая функция в `im_doc.rs` рядом с `relabel_mentions`), затем обязательно `validate_doc` на результате. Идемпотентность: запрос `{messageId, targets:[{conversationId, clientMsgId}]}` ≤10 уникальных целей; ключ `(беседа, автор, clientMsgId)` даёт replay как у `im_send`; ответ — по каждой цели `{conversationId, ok, replay, message?|error}`; публикация `im_changed` по каждой успешной цели после коммита. Атомарность: одна транзакция писателя, но цель, не прошедшая проверку (`can_post_in`, не участник), возвращает ошибку в элементе ответа и не откатывает остальные (SAVEPOINT на цель). `kind='text'`, `author_user_id = переславший`, FTS индексируется как обычно. Упоминания: `validate_doc` вызывается, но проверки `MentionKind::All`/«упомянут не участник» (из `send_request`) пропускаются; в ADR записать «упоминания инертны, если `fwd_author_user_id IS NOT NULL`» — Фаза 51 обязана читать это поле [ASSUMED: Фаза 51 ещё не реализована, пробивания заглушения пока нет].

### 7. Формат удалённости в DTO (WR-06)
Поле `deleted: bool` в `ImMessageDto` (и в `ImLastMessageDto`, `ImReplyToDto`, результатах поиска не нужно — удалённые не возвращаются). Для `deleted=true`: `bodyJson` = каноническая пустая обёртка `{"v":1,"doc":{"type":"doc","content":[]}}` (проверить, что JS-зеркало парсит её без ошибки; `render/` не использует innerHTML), `bodyText = ""`, `attachments = []`, `reactions = []`. `editedAtUtc: number|null`. `forwardedFrom: {authorUserId, authorName}|null`. Снять прежнее кодирование `{"v":1,"tombstone":true}` в `left_effective_on` → `deleted=true` (колонку-признак добавить в `ImMessageRow`). Отразить: ADR 0003 «Дополнения Фазы 50», `types.ts`, golden-фикстура (`ui/scripts/fixtures/chat-*`) + проверка в `check-chat-messages.mjs`/`check-chat-doc-parity.mjs`.

### 8. Поиск
- ≥3 символов: `f MATCH '"<norm_fts(q)>"'` — запрос ВСЕГДА оборачивается в кавычки-фразу с удвоением `"` (иначе операторы FTS5 `AND/OR/NEAR/*` и синтаксические ошибки идут от пользователя). Регистр сворачивает токенайзер, `ё→е` — `norm_fts` с обеих сторон [VERIFIED: эксперимент в сессии, `"ТОНЕР"` находит «тонер»; ADR 0003].
- 2 символа (UI-SPEC §6.2.3 «от 2 символов») — **trigram не работает** (0 строк), а `LIKE` на FTS-таблице регистрозависим для кириллицы (проверено: `'%МИ%'` не нашёл «Мир»). Рекомендация: зарегистрировать query-only функцию `tr_fold(text)` (`to_lowercase` + `ё→е`) рядом с `tr_norm` в `pragmas.rs::register_sql_functions` (никаких индексов/триггеров на ней — правило файла) и искать `tr_fold(m.body_text) LIKE '%' || ?q || '%' ESCAPE '\'` внутри того же JOIN с членством, с потолком просмотра (например, последние 5000 сообщений доступных бесед) [ASSUMED: потолок и производительность на реальном объёме].
- Общий запрос: `FROM im_messages m JOIN im_members mem ON mem.conversation_id = m.conversation_id AND mem.user_id = :me WHERE m.deleted_at_utc IS NULL AND m.kind = 'text' AND m.seq >= mem.visible_from_seq AND (mem.left_seq IS NULL OR (m.seq <= mem.left_seq AND m.rev <= mem.left_seq)) AND mem.hidden_at_utc IS NULL`. Условие `m.rev <= left_seq` у вышедшего гарантирует, что FTS (индексирует ТЕКУЩИЙ текст) не покажет изменённое после выхода. Вышедший без `left_seq` — исключить.
- Пагинация keyset по `m.id < :before_id ORDER BY m.id DESC LIMIT 21` (флаг `hasMore`); новые сначала = id убывает (id монотонен по времени создания).
- Сниппет — из оригинального `body_text` на сервере (около первого совпадения, ~120 знаков) + `matchStart/matchLen` в знаках; не `snippet()` FTS5 (он вернёт нормализованный текст).
- Переход: клиент уже умеет `jumpToMessage(conversationId, seq)` (`messages.svelte.ts`) — результат несёт `seq`.

### 9. «Информация о сообщении»
`im_message_info {conversationId, messageId}` → `{readers:[{userId, fullName, readAtUtc|null}], unread:[{userId, fullName}], reactions:[{emoji, users:[{userId, fullName}]}], dialog:{peerReadAtUtc|null}}`. Условия: вызывающий — участник, сообщение в его окне и не удалено; автор в списках отсутствует; `readers` = участники с `last_read_seq >= s` и `visible_from_seq <= s` (включая вышедших), `unread` = действующие участники иначе. Потолок: возвращать до 200 строк на секцию + `total`/`more` (UI-SPEC не задаёт; [ASSUMED]). Для 1:1 ✓/✓✓ уже работают от `peerLastReadSeq` в сводке беседы — проверить, что для удалённого и для чужих сообщений метка не рисуется.

### 10. Правка (MOP-01)
`im_edit {conversationId, messageId, doc|text, replyToId не меняется}`; пустой результат — отказ (подсказка из UI-SPEC §9.8). Только автор (`author_user_id == caller`), `kind='text'`, не удалено, `can_post`. Алгоритм: те же `strip_spoofing`/`normalize_text`/`validate_doc`/`relabel_mentions`, что в `send_request` (вынести общую функцию подготовки документа, чтобы edit и send не расходились — иначе дрейф GWR-03/04); проверка упоминаний — как у send (упомянутый действующий участник; «@все» только Автор/админ); вложения: id из документа делятся на «уже мои у этого сообщения» (проверка `parent_kind='im_message' AND parent_id=msg AND deleted_at_utc IS NULL`) и «новые» (`claim_draft_attachment_on`); живые вложения, исчезнувшие из документа, получают `deleted_at_utc` (мягко). Затем снимок → `bump_last_seq_on` → `UPDATE ... SET body_json, body_text, rev, edited_at_utc` → FTS. Идемпотентность не нужна (повтор той же правки даёт ещё один rev; допустимо; если тело совпало побитно — no-op без бампа).

### 11. Удаление (MOP-02)
`im_delete`: только автор; снимок → бамп → `UPDATE im_messages SET deleted_at_utc, deleted_by_user_id, rev, body_json = <пустая обёртка>, body_text = ''` → `DELETE FROM im_messages_fts WHERE rowid = ?` → если `pinned_message_id = id` — снять закреп → строки `im_reactions` сообщения удалить (в окне исключённого они бы показали реакции удалённого). Вложения не трогать (D-08). Затирание тела — защитный слой: оригинал живёт только в `im_message_revisions` [ASSUMED: решение, не зафиксированное в CONTEXT; согласуется с D-06/D-08 и нужно Фазе 52 только через ревизии].

## Слой видимости удалённого — инвентарь точек (обязательный чек-лист планировщика)

| # | Точка | Что сегодня | Что сделать |
|---|-------|-------------|-------------|
| 1 | `to_dto` / `build_dtos_on` (`im_service.rs`) | отдаёт `body_json/body_text` как есть | единая точка: `deleted` → пустое тело, без вложений/реакций |
| 2 | `messages_after_rev_on`, `messages_window_on`, `messages_last_page_on`, `history_range_on`, `left_view_rows_on` (`MSG_COLS`) | колонок удаления нет | добавить `deleted_at_utc IS NOT NULL AS deleted` и `edited_at_utc` в `MSG_COLS`/`map_msg`; строки НЕ фильтровать (клиенту нужно надгробие) |
| 3 | `left_effective_on` | подставляет снимок, надгробие JSON-ом | D-10: `deleted` снимка → `deleted=true`; текущая строка удалена (после выхода) → `deleted=true`, текст не отдавать (**см. Open Question 1**) |
| 4 | Цитата (`build_dtos_on`, `originals`) | `preview` из `o.body_text` | `ImReplyToDto.deleted`; `available=false`, без автора/превью |
| 5 | Ответ на удалённое (`send_request`, `message_in_window_on`) | разрешает | отказ «сообщение не найдено» для `deleted_at_utc IS NOT NULL` |
| 6 | Превью сайдбара (`preview_last_on`, `ImLastMessageDto`) | `body_text` | поле `deleted`, текст пуст; клиент рисует «Сообщение удалено» курсивом (§6.2) |
| 7 | Плашка закрепа | — | собирается через `visible_text`; удалённое снимает закреп |
| 8 | `unread_count_on` | считает все `text` | `AND deleted_at_utc IS NULL` |
| 9 | Поиск | — | `deleted_at_utc IS NULL` + удаление строки FTS |
| 10 | Выдача файла (`authorize_im`, ветка `ImMessage`) | только окно | сообщение не удалено; отдельным условием (НЕ менять `message_in_window_on`, он нужен и для цитат) |
| 11 | `attachments_of_messages_on` / `attachments_map_on` | живые вложения | вызывать только для неудалённых id |
| 12 | «Информация», реакции, пересылка | — | отказ для удалённого |
| 13 | Событие доставки `im_changed` | без тела | ничего (проверить тестом, что кадр не несёт текста) |
| 14 | Клиентское состояние: ReplyBar, редактор правки, pending, кэш `messages.svelte.ts` | держит копию объекта | при приходе `deleted=true` для сообщения в ReplyBar/режиме правки — сбросить, показать «Сообщение удалено» |

Уведомления (Фаза 51) сюда не входят, но сегодняшние потребители текста в клиенте — `policies/preview.ts`, `policies/replyPolicy.ts`, `MessageGroup.svelte` — должны получить ветку `deleted` (проверено грепом: больше `bodyText` нигде не используется).

## Подводные камни

1. **Ложное надгробие у исключённого.** Бамп `rev` без снимка (реакция, закреп) → `left_effective_on` не находит ревизию `<= left_seq` и отдаёт надгробие для живого сообщения. Лечение: снимок на каждый бамп + тест «реакция после выхода».
2. **Сравнение `rev` и `seq` после реакций.** `rev` сообщения уже не равен `seq`; `left_effective_on` при `row.rev <= hi` возвращает строку как есть — корректно; но любой код, считающий `rev == seq` признаком «не менялось», сломается (прогрепать `rev == seq`/`rev = seq`).
3. **«Изменено» из `rev`.** Нельзя выводить из `rev > seq` — реакции тоже бампят. Источник — `edited_at_utc` (и копия в снимке ревизии для окна исключённого).
4. **FTS-индекс текущего текста.** Правка после выхода автора из окна читателя: индекс содержит новый текст. Закрывается условием `m.rev <= left_seq` в SQL поиска (разобрано выше) + тест.
5. **Неэкранированный MATCH.** Пользовательская строка в `MATCH` без фразы-кавычек → ошибка синтаксиса FTS5/инъекция операторов. Всегда фраза + удвоение кавычек; тест с `"`, `*`, `AND`, `NEAR(`.
6. **Короткие запросы.** 2 символа trigram → 0 строк; LIKE регистрозависим — без `tr_fold` поиск «мир» не найдёт «Мир» (проверено).
7. **Гейт D считает только `UPDATE im_messages`.** Новая запись реакции/закрепа не трогает тело, но бампит `rev` — гейт этого не поймает. Расширить гейт: любой `SET rev` вне `insert_message_on` лежит в функции со снимком РАНЬШЕ записи (мутационные доказательства по образцу файла). Якоря мутаций — только уникальные в исходнике (память `mutation_test_anchor_must_be_unique`).
8. **Счётный гейт слеп к порядку.** Правило «FTS-вызов + снимок в той же функции» проверять позиционно (снимок ДО записи; FTS-вызов ПОСЛЕ записи тела), не подсчётом.
9. **Файлы правки в корзине черновика.** Загрузка файла в режиме правки кладёт его в `im_draft` беседы — он появится чипом в черновике НОВОГО сообщения. Клиент должен вести режим правки со своим набором чипов и при отмене удалять загруженные только для правки (`DeleteOwn`); тест в `check-chat-draft-files.mjs`.
10. **Дубль логики can_post.** Правка/реакция/закреп с отдельной копией условий разойдутся с `send_request`. Один `require_can_write_on(conn, conv, user)`; инвариант «не зависит от X» проверять отдельной пробой (память `invariant_needs_its_own_probe`).
11. **Маршрут без теста невидим для аудита** (INT-26). Каждый из 7 маршрутов — запись в `http_route_parity.rs`, `role_endpoint_matrix.rs`, `ui/scripts/fixtures/employee-allowed-commands.json` (employee ходит через те же `im_*`), `im_caller_active_gate.rs`, `im_changed_gate.rs::VERDICTS`.
12. **`spa_fallback` маскирует отсутствующие `/api/` маршруты** (200 + index.html). Тест на каждый маршрут обязан проверять JSON-ответ, а не только статус.
13. **Копия вложений и квоты.** Пересылка ≤10 целей × ≤10 файлов = до 100 строк `attachments` на операцию; лимиты размера не затрагиваются (блоб общий). Проверить, что счётчик «≤10 файлов на сообщение» не считает чужие строки.
14. **Реакция от отключённого пользователя / системного.** `require_active_caller_on` обязателен (эшелон 2 CR-01).
15. **Сборка:** после правок в `migrations/` — `cargo` пересобирает крейт благодаря `build.rs`; при линковке exit 69 использовать `DEVELOPER_DIR=/Library/Developer/CommandLineTools` (память `xcode_license_linker_workaround`). Один `cargo test` одновременно; полный прогон — один раз на границе волны, в фоне.

## Примеры кода

### FTS-синхронизация рядом с записью тела (шаблон для `im_ops.rs`)
```rust
// Источник: схема V063 (rowid = im_messages.id), norm_fts из domain/im.rs
fn fts_update_on(conn: &Connection, id: i64, body_text: &str) -> Result<(), AppError> {
    conn.execute(
        "UPDATE im_messages_fts SET body_norm = ?2 WHERE rowid = ?1",
        params![id, trackly_core::domain::im::norm_fts(body_text)],
    ).map_err(map_rusqlite)?;
    Ok(())
}
fn fts_delete_on(conn: &Connection, id: i64) -> Result<(), AppError> {
    conn.execute("DELETE FROM im_messages_fts WHERE rowid = ?1", [id]).map_err(map_rusqlite)?;
    Ok(())
}
```

### Лимит 3 реакций (в писателе, атомарно)
```rust
// после INSERT OR IGNORE новой реакции (id максимален)
conn.execute(
    "DELETE FROM im_reactions WHERE id = (SELECT MIN(id) FROM im_reactions \
     WHERE message_id = ?1 AND user_id = ?2) \
     AND (SELECT COUNT(*) FROM im_reactions WHERE message_id = ?1 AND user_id = ?2) > ?3",
    params![message_id, user_id, REACTIONS_PER_USER_MAX],
)?; // ?3 = 3
```

### Безопасный MATCH
```rust
fn fts_phrase(q: &str) -> String {
    format!("\"{}\"", norm_fts(q.trim()).replace('"', "\"\""))
}
```

### Поиск с членством (скелет)
```sql
SELECT m.id, m.conversation_id, m.seq, m.created_at_utc, m.author_user_id, m.body_text
FROM im_messages_fts f
JOIN im_messages m ON m.id = f.rowid
JOIN im_members mem ON mem.conversation_id = m.conversation_id AND mem.user_id = :me
WHERE im_messages_fts MATCH :phrase
  AND m.kind = 'text' AND m.deleted_at_utc IS NULL
  AND mem.hidden_at_utc IS NULL
  AND m.seq >= mem.visible_from_seq
  AND (mem.left_at_utc IS NULL OR (mem.left_seq IS NOT NULL AND m.seq <= mem.left_seq AND m.rev <= mem.left_seq))
  AND (:before IS NULL OR m.id < :before)
ORDER BY m.id DESC LIMIT 21;
```

## Состояние предметной области

| Было | Стало | Эффект |
|------|-------|--------|
| Надгробие = `{"tombstone":true}` в `body_json` (Фаза 47) | явное поле `deleted` в DTO (WR-06) | клиент и ADR перестают разбирать JSON ради признака |
| `last_read_at_utc` — одна метка на участника | `im_read_advances` | время прочтения конкретного сообщения |
| `im_pins` — закреп беседы личный | `pinned_message_id` — закреп сообщения общий | разные сущности, разные маршруты |

## Журнал допущений

| # | Утверждение | Раздел | Риск, если неверно |
|---|-------------|--------|--------------------|
| A1 | Затирать тело строки при удалении (оригинал только в ревизиях) | §11 | если Фаза 52 хочет читать оригинал из строки — читать ревизию; низкий |
| A2 | Клиентский код нигде не считает непрочитанное через `lastSeq - lastReadSeq` | §2 | «дыры» seq исказят счётчик; нужен греп до плана |
| A3 | Фаза 51 прочтёт `fwd_author_user_id` и не будет рассылать упоминания пересланного | §6 | двойные уведомления при Фазе 51 |
| A4 | Плашка закрепа не показывается вышедшему/до `visible_from_seq` | §4 | у вышедшего нет плашки, возможно ожидаемо иное |
| A5 | Потолок просмотра короткого поиска 5000 строк и потолок 200 строк в «Информации» | §8, §9 | неполные результаты на больших объёмах |
| A6 | Закрепление удалённым/вышедшим автором, replay и т. п. — отказ без новых ошибок кодов | §4 | различие кодов 403/404 в UI |

## Открытые вопросы

1. **Сообщение удалено ПОСЛЕ выхода участника.** D-10 говорит «не оставляет прежнюю версию сверх правил D-13», D-06 — «текст удалённого не отдаётся ни в одном DTO». Снимок на `left_seq` содержит неудалённый текст.
   - Что известно: `ImRevisionRow.deleted` описывает состояние в момент снимка.
   - Неясно: читать ли D-10 как «вышедший продолжает видеть текст, каким он был при выходе» или «удалённое пропадает и у вышедшего».
   - Рекомендация: **надгробие для любого сообщения, удалённого сейчас** (приоритет D-06 и критерия 1 «у всех»); зафиксировать в ADR; подтвердить у пользователя до планирования (одним вопросом).
2. **Закреп и вышедшие/«до вступления» участники** (A4) — подтвердить на живой проверке.
3. **Приблизительный бэкфилл времени прочтения** — для сообщений, прочитанных до V067, время = момент последнего продвижения. Принять или показывать «время неизвестно»?
4. **Облик «☺+» и мультивыбор «Переслать»** — расширения/отклонения от замороженного макета; план живой проверки должен их назвать (память `human_verify_checklist`): пункт чек-листа называет компонент и готовит условие воспроизведения.

## Environment Availability

| Зависимость | Нужна для | Доступна | Версия | Запасной вариант |
|-------------|-----------|----------|--------|------------------|
| cargo/rustc | сборка, тесты | ✓ | cargo 1.92.0 | — |
| Node | JS-гейты, рун-харнесс | ✓ (локально 24) | v24.21.0 | CI на Node 20 — ленивый `import()` в харнессе проверять через nvm 20.11.0 (память `ci_node20_vs_local_node24_harness`) |
| SQLite FTS5 trigram | поиск | ✓ | 3.54.1 (python), bundled в rusqlite | — |
| Windows/AD/Link | живая UAT | ✗ на dev-macOS | — | человеческая проверка на Windows в конце фазы (human_verify_mode: end-of-phase) |

## Validation Architecture

### Тестовая инфраструктура
| Свойство | Значение |
|----------|----------|
| Rust | `cargo test`, suite-бинарники `app_server`, `app_gates`, `app_chat` (trackly-app), `infra_tests` (trackly-infra); новый файл `tests/*.rs` обязан быть подключён строкой `#[path]` в `tests/suites/*.rs`, иначе красен `suite_wiring` |
| Фронтенд | Node-скрипты `ui/scripts/check-chat-*.mjs` (+ `--selftest`), входят в `pnpm lint`; `svelte-check`, `clippy`, `fmt` — ОТДЕЛЬНЫЕ команды |
| Быстрый прогон | `cargo test -p trackly-app --test app_server -- im_` (один cargo за раз) |
| Полный прогон | команда `ci-full` один раз на границе волны, в фоне |

### Карта требований -> тесты (новые файлы указаны; ❌ = Wave 0)

| Req | Поведение | Тип | Команда | Файл |
|-----|-----------|-----|---------|------|
| MOP-01 | автор правит, чужой — 403, снимок создан, `editedAtUtc`, FTS обновлён, вложения заменяются, правка в окне исключённого — снимок | интеграционный | `cargo test -p trackly-app --test app_server -- im_edit` | ❌ `tests/im_edit.rs` |
| MOP-01 | клиент: ↑ в пустом поле, Esc, «Сохранить», пустая правка, чипы файлов правки отдельно | JS-гейт | `node ui/scripts/check-chat-edit.mjs --selftest && node ui/scripts/check-chat-edit.mjs` | ❌ |
| MOP-02 | удаление: тело затёрто, `deleted=true` в history/sync/цитате/превью/закрепе, FTS-строка удалена, закреп снят, файл по прямому адресу — 403/404 | интеграционный | `cargo test -p trackly-app --test app_server -- im_delete` | ❌ `tests/im_delete.rs` |
| MOP-02 | слой видимости: утечка текста в любой DTO (поиск текста-маркера по всем JSON-ответам после удаления) | интеграционный | `cargo test -p trackly-app --test app_server -- im_visibility` | ❌ `tests/im_visibility.rs` |
| MOP-02/D-10 | окно исключённого: снимок/надгробие, `deleted` снимка, реакция после выхода не даёт надгробия | репозиторий | `cargo test -p trackly-infra --test infra_tests -- im_history im_message_ops` | расширить `im_history.rs`, ❌ `im_message_ops.rs` |
| MOP-02 (гейт) | позиционный гейт: снимок -> запись -> FTS в одной функции; мутации (удаление, перестановка, вынос) | гейт | `cargo test -p trackly-app --test app_gates -- im_changed_gate` | расширить `im_changed_gate.rs` |
| MOP-03 | лимит 3, снятие старейшей, идемпотентность `present`, реакция на удалённое/в «только чтение» — отказ, `emoji_use` растёт, rev бампится, снимок есть | интеграционный | `cargo test -p trackly-app --test app_server -- im_react` | ❌ `tests/im_react.rs` |
| MOP-03 | клиент: облачко (6 из recent + стартовый набор), чипы, присоединиться/снять | JS-гейт | `node ui/scripts/check-chat-reactions.mjs --selftest && node ui/scripts/check-chat-reactions.mjs` | ❌ |
| MOP-04 | политика пунктов меню по состоянию (свой/чужой/удалённое/системное/pending/read-only/роль закрепа) — чистая функция + golden-таблица | JS-гейт | `node ui/scripts/check-chat-menu.mjs --selftest && node ui/scripts/check-chat-menu.mjs` | расширить существующий |
| MOP-05 | `im_message_info`: время прочтения, вышедшие в «Прочитали», автор исключён, 1:1; запись `im_read_advances` при `mark_read`; бэкфилл миграции | интеграционный + миграция | `cargo test -p trackly-app --test app_server -- im_message_info im_read` ; `cargo test -p trackly-infra --test infra_tests -- im_migration` | ❌ `tests/im_message_info.rs`; расширить `im_read.rs`, `im_migration.rs` |
| MOP-06 | пересылка: автор сохраняется при повторной пересылке, до 10 целей, цели без права — ошибка в элементе, вложения-копии (одна `content_hash`, оригинал удалён — копия жива), упоминания инертны, replay по `clientMsgId`, источник для вышедшего = эффективное содержимое, удалённое — отказ | интеграционный | `cargo test -p trackly-app --test app_server -- im_forward` | ❌ `tests/im_forward.rs` |
| MOP-06 | `remap_attachment_ids` + повторная `validate_doc` | юнит | `cargo test -p trackly-core -- im_doc` | расширить `im_doc.rs` |
| MOP-07 | закреп: права комнаты/диалога, замена прежнего, системная строка, открепление без строки, rev растёт (комнатная дельта доставляет сводку), удаление снимает | интеграционный | `cargo test -p trackly-app --test app_server -- im_message_pin` | ❌ `tests/im_message_pin.rs` |
| MOP-08 | поиск: членство, окно, вышедший (rev<=left_seq), hidden, удалённое, `ё/Ё`, регистр, 2 символа, спецсимволы MATCH, keyset-пагинация 20+ | интеграционный + репо | `cargo test -p trackly-app --test app_server -- im_search` ; `cargo test -p trackly-infra --test infra_tests -- im_search` | ❌ |
| MOP-08 | клиент: секция «Сообщения», «Показать ещё», переход+подсветка | JS-гейт | `node ui/scripts/check-chat-search.mjs --selftest && node ui/scripts/check-chat-search.mjs` | расширить |
| Сквозное | реестр маршрутов/ролей/активного вызывающего | гейты | `cargo test -p trackly-app --test app_server -- http_route_parity role_endpoint_matrix` ; `cargo test -p trackly-app --test app_gates -- im_caller_active_gate` | расширить |
| Сквозное | DTO-схема/зеркало/фикстура (`deleted`, `editedAtUtc`, `reactions`, `forwardedFrom`) | JS-гейт | `node ui/scripts/check-chat-messages.mjs --selftest && node ui/scripts/check-chat-messages.mjs` ; `check-chat-doc-parity.mjs` | расширить + общая golden-фикстура (память `js_rust_mirror_needs_fixture_gate`) |
| Сквозное | рендер удалённого без innerHTML | JS-гейт | `node ui/scripts/check-chat-render-safety.mjs` | расширить |

### Частота выборки
- После каждого коммита задачи: точечный `cargo test ... -- <имя>` + нужный `node ui/scripts/check-*.mjs`.
- После волны: `cargo clippy` и `cargo fmt --check` (отдельно), `pnpm --dir ui lint`, `pnpm --dir ui exec svelte-check` (отдельно).
- Рубеж фазы: полный `ci-full` один раз, в фоне, до `/gsd-verify-work`. Зелёным по своим файлам не считать (память `executor_file_scope_vs_package_gate`).

### Wave 0 — пробелы
- [ ] `V067__im_message_ops.sql` и тест миграции (`user_version == 67`, бэкфилл).
- [ ] Новые тестовые файлы (список в таблице) + подключение в `tests/suites/server.rs`.
- [ ] Расширение `im_changed_gate.rs`: вердикты новых функций, правило «FTS + снимок рядом с записью тела», правило «любой `SET rev` вне вставки — после снимка», мутационные доказательства с уникальными якорями.
- [ ] Общая golden-фикстура DTO для JS-зеркала и Rust (поля слоя видимости).
- [ ] Вынос общей подготовки документа (send/edit) и `validate_emoji`, `require_can_write_on` — до написания мутаторов.

## Security Domain

### ASVS
| Категория | Применимо | Контроль |
|-----------|-----------|----------|
| V2 Аутентификация | да | `require_active_caller_on` в каждом новом методе (эшелон 2 CR-01) |
| V3 Сессии | нет (без изменений) | — |
| V4 Контроль доступа | **да, главное** | членство + окно + автор/Автор комнаты/админ в писателе; `authorize_im` для файлов; поиск и «Информация» — только через членство |
| V5 Валидация ввода | да | `validate_doc`, `strip_spoofing`, `validate_emoji`, фраза-кавычки в FTS MATCH, лимиты целей пересылки (≤10, дедуп) |
| V6 Криптография | нет | — |
| V8 Защита данных | да | слой видимости: удалённый текст не уходит в DTO; приватность репозитория — фикстуры только с вымышленными ФИО («Иванов И.И.», «Петров П.П.»), греп перед коммитом |

### Угрозы
| Паттерн | STRIDE | Митигация |
|---------|--------|-----------|
| Утечка текста удалённого (поиск, цитата, превью, плашка, файл, снимок исключённого) | Information Disclosure | инвентарь из 14 точек, затирание тела, тест-сканер маркера по всем ответам |
| IDOR: правка/удаление/реакция на чужое сообщение или в чужой беседе | Elevation | `author_user_id == caller`, членство в писателе; NotFound для нечлена |
| Подмена `conversationId` относительно `messageId` | Tampering | сообщение берётся по id и сверяется с беседой запроса |
| Инъекция FTS5-операторов | Tampering | фраза в кавычках |
| Пересылка закрытого содержимого (вышедший, вне окна) | Information Disclosure | источник — эффективное для вызывающего содержимое; сообщение в окне |
| Привязка чужого файла при правке/пересылке | Tampering | `claim_draft_attachment_on`; в пересылке копируются только живые вложения исходника, видимого вызывающему |
| Обход лимита реакций гонкой | Tampering | решение в писателе, одна транзакция |
| Спуфинг упоминаний/эмодзи в правке | Spoofing | `strip_spoofing`, `contains_spoofing`, `relabel_mentions` |
| Массовая пересылка (DoS) | DoS | ≤10 целей, дедуп, потолок размера запроса |

## Источники

### Primary (HIGH — прочитан код репозитория в этой сессии)
- `migrations/V058__im_core.sql`, `V063__im_rooms.sql`, `V065`, `V066`, `V050`
- `crates/trackly-infra/src/repos/im_sqlite.rs`, `im_ops.rs`; `crates/trackly-app/src/services/im_service.rs`, `attachment_service.rs` (`authorize_im`); `src/dto/im.rs`; `src/http/im.rs`; `crates/trackly-core/src/domain/im.rs`, `im_doc.rs`; `crates/trackly-app/tests/im_changed_gate.rs`
- `docs/adr/0003-chat-model-fts-delivery.md` (§7, §8, эксперимент FTS5)
- `.planning/phases/46-link-design-gate/46-UI-SPEC.md` §6.2.3, §7.1, §7.5–7.12, §9.8, §13
- Эксперимент SQLite 3.54.1 (python): trigram MATCH регистронезависим; `LIKE` на trigram-таблице регистрозависим для кириллицы; <3 символов MATCH — 0 строк; `highlight()` возвращает нормализованный текст.

### Secondary / Tertiary
- Нет (внешние источники не использовались; новых библиотек нет).

## Метаданные

**Уверенность:**
- Стек: HIGH — ничего нового, всё прочитано в коде.
- Архитектура: HIGH для сервера; MEDIUM для клиентских деталей (стор сообщений, режим правки) — `packages/chat` прочитан выборочно.
- Подводные камни: HIGH (выведены из кода и существующих гейтов); A2 требует прогрепа клиента.

**Дата исследования:** 2026-12-15
**Годно до:** ~2027-01-14 (код меняется фазами 51–52; перепроверить `MSG_COLS` и гейты перед планированием)
