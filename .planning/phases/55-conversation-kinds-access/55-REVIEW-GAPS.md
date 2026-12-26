---
phase: 55-conversation-kinds-access
reviewed: 2026-12-27T00:00:00Z
depth: standard
diff_base: d4c4fec2
scope: gap closure 55-11..55-13 (access_changed / request_removed, обновление личности WS, реакция клиента)
files_reviewed: 28
files_reviewed_list:
  - crates/trackly-app/src/dto/printer.rs
  - crates/trackly-app/src/http/requests.rs
  - crates/trackly-app/src/http/ws.rs
  - crates/trackly-app/src/services/access_broadcast.rs
  - crates/trackly-app/src/services/auth.rs
  - crates/trackly-app/src/services/mod.rs
  - crates/trackly-app/src/services/request_service.rs
  - crates/trackly-app/tests/chat_audit_signal_inventory.rs
  - crates/trackly-app/tests/chat_desktop_bridge.rs
  - crates/trackly-app/tests/request_access_signal_gate.rs
  - crates/trackly-app/tests/request_access_ws.rs
  - crates/trackly-app/tests/stand_chat_access.rs
  - crates/trackly-app/tests/suites/gates.rs
  - crates/trackly-app/tests/suites/server.rs
  - packages/transport/src/ws.ts
  - ui/package.json
  - ui/scripts/check-request-access.mjs
  - ui/scripts/check-request-flow.mjs
  - ui/scripts/check-ws-resync-registry.mjs
  - ui/src/App.svelte
  - ui/src/bindings-phase6.ts
  - ui/src/features/employee/EmployeeDevicesPage.svelte
  - ui/src/features/requests/RequestDetail.svelte
  - ui/src/features/requests/RequestsPage.svelte
  - ui/src/features/requests/chat/unreadStore.svelte.ts
  - ui/src/features/requests/requestsAccess.ts
  - ui/src/lib/stores/sessionAccess.ts
  - ui/src/main.ts
findings:
  critical: 1
  warning: 7
  info: 5
  total: 13
status: issues_found
fixed: [CR-01, WR-01]  # quick 261227-1st, 2026-12-27
---

# Фаза 55 (закрытие пробелов 55-11..55-13): отчёт ревью кода

**Проверено:** 2026-12-27
**Глубина:** standard (по диффу `d4c4fec2..HEAD`, с заходом в вызываемый код `RequestService::get`, `AuthService::session_state`, `routes.ts`, `sidebar-config.ts`)
**Файлов:** 28
**Статус:** issues_found

## Narrative Findings (AI reviewer)

## Сводка

Серверная часть в целом сделана аккуратно. Адресаты `request_removed` читаются той же транзакцией, что и мягкое удаление, а отправка идёт после коммита. `AccessCheck::refresh` закрывает сокет при смене поколения, при удалении или отключении пользователя и при нераспознанной роли. Код 4401 для Link теперь уходит на всех путях отзыва.

Главная проблема в другом. Клиент закрывает карточку `ad_register` после понижения администратора сам, потому что сервер (`RequestService::get`) отдаёт такую заявку менеджеру по id. Это существующая дыра в авторизации (REQ-06). План 55-13 её не исправил, а записал как допущение в `requestsAccess.ts`. Скрыть карточку на клиенте не значит защитить данные.

Остальные находки:
- `request_removed` по заявке `ad_register` получают менеджеры, то есть узнают id заявки, которую им не показывают.
- После коммита есть окно, в котором события фильтруются по старой роли.
- Гейт реестра не проверяет, что сигнал отправлен после коммита.
- UI-гейт проверяет логику страницы только по наличию строк.

## Critical Issues

### CR-01: менеджер читает заявку `ad_register` по id; клиентское закрытие карточки выдаётся за контроль доступа

**Файл:** `crates/trackly-app/src/services/request_service.rs:150-174`; `ui/src/features/requests/requestsAccess.ts:55-57`
**Суть:** `RequestService::get` отказывает только сотруднику, который не автор и не участник. Менеджер получает любую заявку `ad_register`, хотя `list` и `counts` прячут их от всех, кроме администратора (`excludes_ad_register`, REQ-06 / T-09-11). Внутри такой заявки учётные данные AD-пользователя. Об этом прямо сказано в комментарии нового кода:

```ts
// requests_get не отказывает менеджеру в ad_register, а список их ему не
// показывает (REQ-06): карточку закрываем сами.
if (deps.selectedType() === 'ad_register' && role !== 'admin') deps.close();
```

Последствия для закрываемого пробела:
1. Понижение админа до менеджера на сервере не отзывает чтение `ad_register`. Тот же `requests_get` по `#/requests?id=N` или прямым вызовом API продолжает отдавать заявку.
2. Клиентская защита дырявая. Если `auth_status` не ответил (`readOnce` проглатывает ошибку), `role()` остаётся `admin`, и вызывается `reloadSelected`. Если карточка ещё грузится, `selectedType()` возвращает `null`, и тоже вызывается `reloadSelected`. В обоих случаях сервер отдаёт заявку, и карточка снова на экране.
3. `requests_get_history` и чтение вложений и чата по этой заявке, скорее всего, наследуют то же правило; это надо проверить.

**Исправление:** закрыть на сервере, а клиентскую ветку `ad_register` удалить: FORBIDDEN закроет карточку штатно.
```rust
// RequestService::get, после чтения строки
if dto.request_type == "ad_register"
    && trackly_core::auth::excludes_ad_register(&caller.role)
{
    return Err(AppError::Forbidden);
}
```
Нужен тест на `requests_get` и `requests_get_history`: менеджер по id `ad_register` получает 403. Тест в `request_access_ws.rs` «понижение админа при открытой `ad_register`» должен ждать 403, а не закрытия на клиенте.

## Warnings

### WR-01: `request_removed` по `ad_register` раскрывает менеджерам id заявки, которой у них нет

**Файл:** `crates/trackly-app/src/dto/printer.rs:565-575`
**Суть:** ветка `RequestRemoved` пропускает `Admin | Manager` без учёта типа заявки. Удалить `ad_register` может только администратор (`request_service.rs:822`), но кадр `{"type":"request_removed","requestId":N,...}` получат все менеджеры. Это та самая утечка «существования заявки» тем, у кого доступа не было. Та же схема уже есть у `RequestStatusChanged` и `NewRequest` при approve/reject, и новое событие её повторяет.
**Исправление:** добавить в `RequestRemoved` поле `admin_only: bool` (`request_type == "ad_register"`, его можно прочитать в той же транзакции удаления) и фильтровать по нему:
```rust
WsEvent::RequestRemoved { admin_only, .. } if *admin_only => matches!(identity.role, Role::Admin),
```
`RequestStatusChanged` и `NewRequest` для `ad_register` поправить так же.

### WR-02: окно «коммит → обработка access_changed»: чужие события проходят фильтр по старой роли

**Файл:** `crates/trackly-app/src/http/ws.rs:461-474`; `crates/trackly-app/src/services/auth.rs:2158-2160`
**Суть:** роль в личности сокета обновляется только после того, как сокет вычитал и отправил кадр `AccessChanged`. Всё, что другие мутации успели разослать между коммитом понижения и этим моментом, проходит `is_visible_to` с прежней ролью `Manager`. Сюда же попадают события, которые ещё стоят в буфере `broadcast` впереди `AccessChanged`. В итоге понижённый пользователь может получить `NewRequest` с `requesterName`, `RequestStatusChanged` или `ChatMessage` по чужой заявке. Если чтение БД в `refresh` упало (`Err(_) => true`), роль не обновляется до следующего `ping_tick`, и окно растягивается на весь интервал пинга.
**Исправление:** держать в `AppCtx` счётчик доступа в памяти, например `DashMap<i64, u64>` или `AtomicU64` на пользователя. Увеличивать его сразу после коммита, до любых `send`. В `ws_loop` сравнивать сохранённое значение перед каждым `is_visible_to` и при расхождении сначала вызывать `refresh`. Тогда фильтр по новой роли не будет зависеть от очереди кадров.

### WR-03: гейт `request_access_signal_gate` не видит отправку до коммита

**Файл:** `crates/trackly-app/tests/request_access_signal_gate.rs:348`, `366-392`
**Суть:** гейт требует, чтобы сигнал просто встречался в теле функции (`own.contains(kind.signal())`), и запрещает его только внутри скобок `writer.execute(...)`. Если `send_access_changed(&self.ws_tx, id);` стоит до `self.writer.execute(...)`, гейт будет зелёным. При этом контракт `access_broadcast.rs` («ONLY after the writer closure's `.await?`») нарушен: при откате сигнал уже ушёл, а сокет перечитал роль до коммита. Это тот же класс, что «счётный гейт слеп к порядку». Мутации-перестановки в наборе нет.
**Исправление:** брать позицию сигнала в `own` и требовать, чтобы она была больше конца последнего вызова `writer.execute(...)` в той же функции. Добавить мутант, который переносит `send_access_changed` из `delete_user` на строку перед `self.writer`.

### WR-04: обновление роли на `Lagged` и `ping_tick` не удерживается ни одним тестом

**Файл:** `crates/trackly-app/src/http/ws.rs:413-417`, `482-487`
**Суть:** в 55-12-SUMMARY прямо сказано, что «мутация не проверяла вызовы на `Lagged` и на `ping_tick` для смены роли». Если удалить `still_allowed(...)` из ветки `Lagged`, все тесты останутся зелёными. Между тем это единственная защита на случай, когда `access_changed` потерялся при переполнении буфера. Без неё понижённый пользователь получает чужие события до разрыва.
**Исправление:** тест с маленькой ёмкостью канала (или с прямой рассылкой больше `capacity` событий до чтения). Порядок: понижение, затем `Lagged`, затем `resync_required`. Последующий `new_request` чужой заявки не должен дойти. Мутацией подтвердить, что тест несущий.

### WR-05: смена роли на клиенте не сбрасывает пользовательские сторы и тосты

**Файл:** `ui/src/lib/stores/sessionAccess.ts:45-49`; `ui/src/App.svelte:77-89`
**Суть:** сброс `resetUserScoped()` и `clearToasts()` в `App.svelte` срабатывает только при смене `authStore.user.id`. `readOnce` при понижении меняет только `role`. На экране и в сторах остаются данные, полученные под прежней ролью: тосты `chatNotifications` с текстом сообщений чужих заявок, `pendingStore`, `draftStore` по беседам, к которым доступа больше нет, `repairLocks`. При понижении это показ того, к чему доступа уже нет. Именно это пробел и должен был закрыть.
**Исправление:** при понижении (`roleChanged` и роль стала меньше) вызывать `resetUserScoped()` и `clearToasts()`. Либо завести в `App.svelte` эффект на ключ `${id}:${role}` вместо `id`.

### WR-06: `loadCounts` без поколения: поздний ответ по старой роли перезаписывает счётчики

**Файл:** `ui/src/features/requests/RequestsPage.svelte:179-185`, `216-221`
**Суть:** список и карточка получили поколения, а `loadCounts` нет. Его вызывают из `refresh()` и из `refreshAll()`, так что на одно событие уходит два параллельных запроса. Ответ на запрос, отправленный до понижения (сессия ещё менеджерская), может прийти позже свежего и вернуть счётчики по всем заявкам. Это противоречит тому, что пишет сам план: «поздние ответы отбрасываются». То же касается `loadDashboard`: поколения нет, `dashboardLoading` в пути `refreshAll` не выставляется.
**Исправление:** завести `countsGeneration` по образцу `listGeneration` и убрать двойной вызов: `refreshAll` не должен вызывать `loadCounts`, если его уже вызывает `refresh`.

### WR-07: UI-гейт `check-request-access` по странице и компонентам проходит по наличию строк

**Файл:** `ui/scripts/check-request-access.mjs:72-83`, `91-95`
**Суть:**
- `[G]` засчитывает обработчик, если строковый литерал `'access_changed'` или `'request_removed'` встречается в файле где угодно. Тип в аннотации, мёртвая ветка или ветка `if (false && ev.type === 'request_removed')` дают зелёный результат.
- `CALL_REGISTRY` проверяет только, что `handleAccessEvent(` вызывается. Поколения `listGeneration` и `detailGeneration`, проверка `current()` в `loadSelected`, `disposed`, перечитывание выбранной заявки на ресинке и эффект сброса модальных окон в `RequestDetail` ничем не удерживаются. Это признано в 55-13-SUMMARY («сброс модальных окон не покрыт ничем»).
- Мутант «удалить `if (generation !== listGeneration) return;`» гейт не поймает.

Это гонки, о которых спрашивал запрос ревью, а гейт их не видит.
**Исправление:** вынести логику поколений в `requestsAccess.ts` (например, `makeLatest()` → `{ next(), isCurrent(g) }`) и исполнять её харнессом с мутантами «убрана проверка поколения». Для сброса модальных окон нужен хотя бы проверяемый список `*ModalOpen`, сверяемый с объявлениями `$state(false)` в `RequestDetail.svelte`, чтобы новое окно не выпало из сброса молча.

## Info

### IN-01: ветка `Lagged` IM-канала не обновляет личность

**Файл:** `crates/trackly-app/src/http/ws.rs:431-436`
**Суть:** общий канал при `Lagged` теперь вызывает `still_allowed`, IM-канал нет. Сигналы IM не фильтруются по роли, поэтому утечки нет, но проверки отзыва в двух каналах ведут себя по-разному.
**Исправление:** вызывать `still_allowed` и там или оставить комментарий, почему это не нужно.

### IN-02: проверка `main.ts` в гейте не проверяет уникальность якоря

**Файл:** `ui/scripts/check-request-access.mjs:91-95`
**Суть:** `registry()` бросает ошибку на неуникальный якорь, а для `main.ts` мутации применяются через `mainSrc.replace(from, to)` без счётчика. Сама проверка `includes("name === 'requests_get'")` позеленеет и при перевёрнутой логике, например `if (name === 'requests_get') pushToast(...)`.
**Исправление:** прогнать `main.ts` через тот же `read()` и проверять форму `if (name === 'requests_get') return;`.

### IN-03: роль из `auth_status` приводится без проверки

**Файл:** `ui/src/lib/stores/sessionAccess.ts:41`
**Суть:** `status.user.role as UserRole`. При неизвестном значении `isRouteAllowed` вернёт `false` (`getVisibleItems` фильтрует по `roles`), и `App` отрисует `Layout` администратора, потому что роль `!== 'employee'`. Сервер при этом закроет сокет как «нераспознанная роль».
**Исправление:** проверять значение по `['admin','manager','employee']`, а неизвестное считать выходом из системы.

### IN-04: флаги `*Submitting` не сбрасываются вместе с модальными окнами

**Файл:** `ui/src/features/requests/RequestDetail.svelte:158-176`
**Суть:** при смене заявки во время отправки `rejectSubmitting`, `deleteSubmitting` и т. п. остаются `true` до завершения прежнего запроса. Окно на новой заявке откроется с заблокированной кнопкой.
**Исправление:** сбрасывать их в том же эффекте или привязать к id заявки.

### IN-05: границы сканирования гейта реестра

**Файл:** `crates/trackly-app/tests/request_access_signal_gate.rs:21`, `271-290`, `366-376`
**Суть:** гейт смотрит только `trackly-app/src/{services,http,tauri_cmds}`, а `trackly-infra/src/repos` не трогает, хотя там тоже есть `UPDATE requests SET`. Мутации он ищет по точному регистру `UPDATE users SET`, а получателя `writer` распознаёт только напрямую: `let w = &self.writer; w.execute(..)` мимо. Сейчас таких мест нет, но будущее мягкое удаление в репозитории пройдёт мимо.
**Исправление:** добавить `trackly-infra/src/repos` в сканирование (с переносом требования на вызывающий сервис через `DELEGATED`) и сравнивать без учёта регистра.

---

_Проверено: 2026-12-27_
_Ревьюер: Claude (gsd-code-reviewer)_
_Глубина: standard_
