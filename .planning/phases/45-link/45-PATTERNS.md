# Phase 45: Дистрибуция и автообновление Link - Pattern Map

**Mapped:** 2026-12-02
**Files analyzed:** 27 (новые и изменяемые)
**Analogs found:** 25 / 27 (2 без аналога: минимальный набор в разделе «No Analog Found»)

Все имена в примерах вымышленные (`PC-EXAMPLE-01`, `ivanov`, версии `0.0.1`/`0.0.2`). Реальные данные
организации в документ не попадают.

## File Classification

| Новый / изменяемый файл | Роль | Поток данных | Ближайший аналог | Качество |
|-------------------------|------|--------------|------------------|----------|
| `migrations/V061__link_builds.sql` | migration | CRUD | `migrations/V060__link_devices.sql` | exact |
| `crates/link-proto/src/update.rs` (+ `lib.rs`) | model (DTO/константы) | request-response | `crates/link-proto/src/dto.rs` | exact |
| `crates/trackly-app/src/dto/link.rs` (расширение) | model (specta DTO) | request-response | сам файл (`LinkDeviceRowDto`, `InviteRowDto`) | exact |
| `crates/trackly-app/src/services/link_build_service.rs` | service | CRUD + file-I/O | `services/link_service.rs` + `services/attachment_store.rs` | exact (композиция) |
| `crates/trackly-app/src/services/link_service.rs` (правка: `client_version`, DTO канал/цель) | service | CRUD | сам файл (`list_device_dtos`, `ban_device`) | exact |
| `crates/trackly-app/src/server/link_hub.rs` (+ адресный `update_hint`) | service (реестр соединений) | pub-sub | сам файл (`register`/`revoke_device`) | role-match |
| `crates/trackly-app/src/http/ws.rs` (доставка hint) | controller (WS) | event-driven | сам файл (`handle_ws_socket`, `link_cancel`) | role-match |
| `crates/trackly-app/src/http/link.rs` (+ device-маршруты `update_check`/`update_download`, admin `builds_*`) | controller | request-response | сам файл (`handler_device_status`, `admin_*`, `router`) | exact |
| `crates/trackly-app/src/http/link_builds.rs` или секция в `link.rs` (multipart-загрузка сборки, потоковая выдача) | controller | file-I/O streaming | `http/attachments.rs` (`build_attachments_upload_http`, `serve`) | exact |
| `crates/trackly-app/src/tauri_cmds/link.rs` (+ `build_link_builds_*`) | controller (адаптер) | request-response | сам файл (`build_link_devices_all`) | exact |
| `crates/link-app/src/update/{checker,download,verify,install,idle}.rs` | service | request-response + file-I/O + event-driven | `link-app/src/http_client.rs`, `connection.rs`, `backoff.rs`, `runtime.rs` | role-match |
| `crates/link-app/src/http_client.rs` (стриминг-загрузка) | utility | streaming | сам файл (`send_raw`, `classify`) | exact |
| `crates/link-app/src/ws_client.rs` / `connection.rs` (кадр `update_hint`) | service | event-driven | сам файл (`parse_text`, `WsFrame`) | exact |
| `crates/link-app/src/config.rs` (+ `PolicyConfigSource`, HKLM) | config | file-I/O (реестр) | сам файл (`FileConfigSource`, `resolve`) | exact |
| `crates/link-app/tauri.conf.json` (`allowDowngrades`, `signCommand`) | config | — | сам файл (`bundle.windows.nsis`) | exact |
| `crates/link-app/src/autostart.rs` (`--minimized` для релонча) | utility | — | сам файл (`MINIMIZED_ARG`) | exact |
| `crates/link-app/tests/update_flow.rs` + `update::verify` unit | test | request-response | `crates/link-app/tests/enroll_flow.rs` + `tests/common/mod.rs` | exact |
| `crates/trackly-app/tests/link_builds.rs`, `link_update_isolation.rs` (+ строки в `tests/suites/server.rs`) | test | request-response | `tests/link_device_status.rs`, `tests/suites/server.rs` | exact |
| `ui/src/features/link/BuildsTab.svelte` | component | CRUD | `ComputersTab.svelte` (+ `InvitesTab.svelte`) | role-match |
| `ui/src/features/link/UploadBuildModal.svelte`, `AssignBuildModal.svelte` | component (Modal) | request-response + file-I/O | `InviteModal.svelte`; файлы — `AttachmentsBlock` (`CartridgeDetail.svelte`) | role-match |
| `ui/src/features/link/LinkPage.svelte` (вкладка, загрузка, модалки) | component | CRUD | сам файл | exact |
| `ui/src/features/link/ComputersTab.svelte` (столбцы «Канал», «Версия») | component | CRUD | сам файл | exact |
| `ui/src/features/link/linkApi.ts` | utility | request-response | сам файл | exact |
| `.github/workflows/release-link.yml` | config (CI) | batch | сам файл + `release.yml` (AppImage/retries) | exact |
| `scripts/check-release-isolation.mjs` (+ selftest) | utility (гейт) | transform | сам файл | exact |
| `scripts/link-sign.ps1`, `scripts/link-release-descriptor.mjs` | utility (CI) | transform | `docs/pilot/install-silent.ps1` (BOM-гейт `check-ps1-bom`) | partial |
| `docs/LINK-DEPLOY.md`; правки `docs/adr/0004-…`, `.planning/REQUIREMENTS.md` (DST-03) | docs | — | `docs/pilot/WINDOWS-NETWORK-GUIDE.md`, `docs/pilot/sign-notes.md` | role-match |

## Pattern Assignments

### `migrations/V061__link_builds.sql` (migration, CRUD)

**Analog:** `migrations/V060__link_devices.sql`

Правила (V060, строки 1-10, 56): только `CREATE TABLE`/`CREATE INDEX`, никаких DROP/перестроек (урок V042),
без FK на `users` (записи переживают удаление учётки), секреты — только хэшами, **последняя строка
обязательно `PRAGMA user_version = 61;`** (иначе 10 красных в ci-full).

```sql
-- V060 (строки 12-25): стиль таблицы с TEXT/INTEGER и *_utc
CREATE TABLE link_devices (
  device_id              TEXT PRIMARY KEY,
  ...
  first_seen_utc         INTEGER NOT NULL,
  last_seen_utc          INTEGER NULL,
  last_user_id           INTEGER NULL,
  revoked_at_utc         INTEGER NULL,
  revoked_by_user_id     INTEGER NULL
);
CREATE INDEX idx_link_logins_user ON link_logins (user_id, revoked_at_utc);
PRAGMA user_version = 60;   -- для V061 -> 61
```

Применить: `link_builds` (version UNIQUE `X.Y.Z`, sha256, size, file_name, uploaded_at_utc, uploaded_by_user_id,
descriptor, signature), `link_channel_state` (channel ∈ stable/test -> build_id NULL), `link_channel_assignments`
(kind ∈ device/user, subject_id, channel; UNIQUE по (kind, subject_id)); `CHECK (... IN (...))` как у
`link_logins.method`. Не править V060. Миграция подхватывается `build.rs` (embed) — новый `.sql` обязан пересобрать крейт.

---

### `crates/link-proto/src/update.rs` (model, request-response)

**Analog:** `crates/link-proto/src/dto.rs`

Общий протокол клиента и сервера: константы, camelCase DTO, `Debug` без секретов.

```rust
// dto.rs 1-28, 51-56
use serde::{Deserialize, Serialize};
pub const HEADER_DEVICE: &str = "x-link-device";
pub const LINK_DEVICE_BANNED: &str = "LINK_DEVICE_BANNED";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStatusResponse { pub banned: bool }
```

Применить: `UpdateCheckRequest{currentVersion}`, `UpdateTarget{version,sha256,size,descriptor,signature}`
**без поля канала** (UPD-05), список вшитых ключей `UPDATE_PUBLIC_KEYS: [&str; N]` (общий для клиента и сервера,
D-05). Регистрация в `lib.rs`: `pub mod update;` + `pub use update::*;` по образцу `pub mod dto; pub use dto::*;`.

---

### `crates/trackly-app/src/services/link_build_service.rs` (service, CRUD + file-I/O)

**Аналоги:** `services/link_service.rs` (writer/readers/clock/hub, `broadcast_link_changed`) и
`services/attachment_store.rs` (blob-store по хэшу).

**Каркас сервиса** (`link_service.rs` 246-313):

```rust
#[derive(Clone)]
pub struct LinkService {
    writer: Arc<WriterHandle>,
    readers: Arc<ReaderPool>,
    clock: Arc<dyn Clock + Send + Sync>,
    hub: Arc<LinkHub>,
    ws_tx: Option<Arc<tokio::sync::broadcast::Sender<WsEvent>>>,
}
fn broadcast_link_changed(&self, op: &'static str) {
    let Some(tx) = &self.ws_tx else { return; };
    tracing::debug!(op, "link_changed");
    let _ = tx.send(WsEvent::LinkChanged {});
}
```

**Мутация через единый writer + транзакция** (`ban_device`, 796-833): `writer.execute(move |conn| { let tx = db(conn.transaction())?; ... db(tx.commit())?; Ok(..) }).await?;` затем
`self.hub...; self.broadcast_link_changed("op");` — вызывать ТОЛЬКО после успешного `.await?` и вне замыкания писателя.
`AppError::NotFound { entity: "link_device", id: 0 }` для отсутствующей строки.

**Блоб-хранилище** (`attachment_store.rs` 20-30, 52-59, 87-92, 105-148): создать **второй экземпляр**
`AttachmentStore::new(<каталог БД>/link-builds)` (не зависеть от `attachments_path`, см. Open Question 2); путь строится только из
валидного sha256, имя файла пользователя на диск не попадает.

```rust
fn valid_hash(h: &str) -> bool { h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) }
pub fn begin_staging(&self) -> io::Result<NamedTempFile>
pub fn commit_staged(&self, temp: NamedTempFile, hash: &str) -> Result<CommitOutcome, AppError>
```

Конструирование экземпляра — по образцу `context.rs` ~331-334
(`resolve_attachments_dir(&db_path, ...)` -> `Arc::new(AttachmentStore::new(dir))`). Все операции синхронные — вызывать в `spawn_blocking`.
Резолвер канала (Pattern 3 из RESEARCH): устройство > `last_user_id` > stable; пустой тест -> stable (D-15) — чистая функция с юнит-тестами.

---

### `crates/trackly-app/src/services/link_service.rs` (правка)

**Analog:** сам файл, `list_device_dtos` (837-869)

Расширить SELECT/DTO: канал, источник назначения (компьютер/пользователь), целевая версия — серверный резолвер.
Row-маппинг через `r.get::<_, Option<String>>(n)?.unwrap_or_default()`. `client_version` сейчас пишется только при enroll
(522-523): обновлять при каждом `update_check` через writer сервиса, не из хендлера. Сортировка запрещённых вниз сохраняется.

---

### `crates/trackly-app/src/server/link_hub.rs` (service, pub-sub)

**Analog:** сам файл (1-67)

Хаб хранит `Entry{device_id,user_id,token}` и умеет только отменять токены. Для адресного `update_hint` нужен
канал доставки в WS-цикл: добавить в `Entry` `mpsc::UnboundedSender<LinkSignal>` (или `Notify`), метод `hint_devices(&[String]) -> usize`,
возвращаемый из `register` вместе с `CancellationToken`. Сохранить: poisoned-mutex-устойчивость (`unwrap_or_else(|e| e.into_inner())`),
`retain(|e| !e.token.is_cancelled())`, юнит-тесты в том же файле (стиль `revoke_device_cancels_only_that_device`).
Широковещательный `ws_broadcast` НЕ использовать (UPD-05: клиент stable не должен видеть сигнал чужого канала).

---

### `crates/trackly-app/src/http/ws.rs` (event-driven)

**Analog:** сам файл, 160-195

```rust
let link_cancel = match session.get::<String>(crate::http::link::SESSION_DEVICE_KEY).await {
    Ok(Some(device_id)) => identity.user_id.map(|uid| ctx.link_hub.register(&device_id, uid)),
    _ => None,
};
```

`link_cancel` уходит в `handle_ws_socket` (6 веток `select!`). Добавить ветку приёма адресного сигнала и отправки
кадра `{"type":"update_hint"}` (без слова «канал»). Клиентская сторона: `ws_client.rs::parse_text` (126-146) сейчас отдаёт неизвестный
`type` как `WsFrame::Event(v)` — добавить `Some("update_hint") => Some(WsFrame::UpdateHint)` рядом с `resync_required`.
WS у Link есть только после входа (Pitfall 2): hint — ускоритель, не единственный канал.

---

### `crates/trackly-app/src/http/link.rs` (controller, request-response) — device-маршруты

**Analog:** `handler_device_status` (424-453) и `verify_device_headers` (145-165)

**Device-эндпоинты (без сессии, заголовки устройства):**

```rust
pub async fn handler_device_status(
    State(ctx): State<AppCtx>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
) -> Response {
    let get = |name: &str| headers.get(name).and_then(|v| v.to_str().ok()).map(str::trim).filter(|v| !v.is_empty());
    let (Some(device_id), Some(secret)) = (get(HEADER_DEVICE), get(HEADER_SECRET)) else {
        return device_err(DeviceError::Unknown);
    };
    let ip = peer_ip(&connect_info);
    match ctx.link.verify_device_from(device_id, secret, ip.as_deref()).await {
        Ok(()) => ..., Err(DeviceError::Banned) => ..., Err(e) => device_err(e),
    }
}
```

Для `update_check` / `update_download` взять готовый `verify_device_headers(&ctx, &headers, ip)` (возвращает `device_id` или готовый `Response`),
тело — `parse_body::<T>(&body)` (`Bytes`, ошибка -> `LINK_BAD_REQUEST`). Запрещённое устройство обновлений не получает (`DeviceError::Banned` -> 403).
Скачивание: только resolved-сборка устройства, иначе 404 (Pitfall 8).

**Регистрация и rate limit** (`router`, 729-762): отдельная корзина `own_governor!()` для `update_check`, чтобы не делить с enroll/login:

```rust
let status = Router::new()
    .route("/api/v1/link_device_status", post(handler_device_status))
    .route_layer(own_governor!());
Router::new().merge(admin_router()).merge(enroll).merge(login).merge(status)...
```

Учесть: `own_governor!` = 1 запрос/с, burst 5 по IP; на RDS/NAT это общий IP — для `update_check` подобрать burst отдельно.

**Админ-маршруты** (`admin_*`, 596-723): шаблон «сессия -> identity -> `link_cmds::build_*` -> Json»:

```rust
async fn admin_devices_ban(State(ctx): State<AppCtx>, session: Session, Json(p): Json<DeviceIdPayload>)
    -> Result<Json<()>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    link_cmds::build_link_devices_ban(&ctx, &caller, p.device_id).await?;
    Ok(Json(()))
}
// payload-структуры: #[derive(Debug, serde::Deserialize)] #[serde(rename_all = "camelCase")]
// admin_router(): .route("/api/v1/link_devices_ban", post(admin_devices_ban))  — POST для всего
```

Новые `link_builds_list / _assign / _unassign / _test_members_* / _download` встают в `admin_router()` тем же способом.

---

### Загрузка сборки и выдача (controller, file-I/O streaming)

**Analog:** `crates/trackly-app/src/http/attachments.rs`

**Multipart-стриминг в staging** (181-232) — копировать каркас: авторизация до первого байта тела, отсечка по `Content-Length`,
`begin_staging()`, цикл `field.chunk()`, обработка `PAYLOAD_TOO_LARGE`; `Multipart` — ПОСЛЕДНИЙ экстрактор.

```rust
let mut staged = ctx.attachments.begin_staging()?;
let Some(mut field) = multipart.next_field().await.map_err(|_| multipart_validation("Некорректное тело multipart"))? else { ... };
loop {
    match field.chunk().await {
        Ok(Some(chunk)) => match staged.write_chunk(&chunk, limit) { ... },
        Ok(None) => break,
        Err(e) if e.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE => return Ok(reject(RejectCode::TooLarge)),
        Err(_) => return Err(multipart_validation("Обрыв загрузки файла")),
    }
}
```

Отличие: у сборки **три поля** (`installer`, `descriptor`, `signature`), а аналог принимает ровно один файл; перебирать `next_field()` по имени поля.
Порядок проверок (RESEARCH «Приём загрузки»): подпись дескриптора -> 422; sha256/size установщика == дескриптор; версия `^\d+\.\d+\.\d+$`; `MZ`-заголовок;
идемпотентность повторной загрузки; commit -> INSERT -> `broadcast_link_changed("build_upload")`. Коды ошибок под тексты UI-SPEC §14 (подпись / хэш / версия / конфликт / размер).

**Лимит тела только на маршрут** (338-343):

```rust
let upload = Router::new()
    .route("/api/v1/attachments_upload", post(handler_upload))
    .route_layer(DefaultBodyLimit::max((MAX_BYTES_CEILING + MULTIPART_OVERHEAD) as usize));
```

Для сборки — `DefaultBodyLimit::max(150 МиБ + overhead)`.

**Выдача файла** (`serve`, 265-314): `ServeFile::new(&path).oneshot(req)` (Range/If-Range), затем заголовки `nosniff`, `Content-Disposition`,
`Cache-Control: private, no-store`. Для клиента Link — тот же приём, имя блоба = sha256, **без канала в именах**. Админское скачивание
установщика (D-18) отдаёт с исходным именем файла из `link_builds.file_name`. Семафор параллельных загрузок (503 + `Retry-After`) — нового
кода, аналога нет (см. No Analog Found).

---

### `crates/trackly-app/src/tauri_cmds/link.rs` (controller-адаптер)

**Analog:** сам файл, `require_admin` + `build_link_devices_all` + Tauri-обёртка (13-27, 117-123, 226-233)

```rust
fn require_admin(caller: &Identity) -> Result<i64, AppError> {
    authorize(caller, &Action::ManageUsers)?;
    Ok(caller.user_id.unwrap_or(0))   // системный администратор десктопа без user_id
}
pub async fn build_link_devices_all(ctx: &AppCtx, caller: &Identity) -> Result<Vec<LinkDeviceRowDto>, AppError> {
    require_admin(caller)?;
    ctx.link.list_device_dtos().await
}
#[tauri::command]
#[specta::specta]
pub async fn link_devices_all(state: tauri::State<'_, AppCtx>) -> Result<Vec<LinkDeviceRowDto>, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_devices_all(state.inner(), &caller).await
}
```

Новые `build_link_builds_*` обязаны вызывать `require_admin` в КАЖДОМ хелпере (UI-скрытие не граница безопасности).
Новые команды регистрировать в списке specta/tauri и перегенерировать `bindings.ts` (`export_bindings`). Multipart-загрузка в Tauri-транспорте —
по образцу `build_attachments_upload_tauri` (пара к `_http`), если загрузка нужна из десктопа.

---

### `crates/link-app/src/update/*` (service: клиент обновления)

**Аналоги:** `http_client.rs` (пин, заголовки устройства), `backoff.rs`, `runtime.rs` (`AppControl`), `autostart.rs` (`MINIMIZED_ARG`).

**HTTP с пином и заголовками устройства** (`http_client.rs` 163-190): единственная точка сети. `LinkHttp::send_raw` сам добавляет
`x-link-device`/`x-link-secret` (секрет `set_sensitive(true)`), делает `probe.clear()` и маппит TLS-ошибки пина в `HttpError::PinMismatch`:

```rust
pub async fn send_raw(&self, method: Method, path: &str, json: Option<serde_json::Value>, extra: &[(HeaderName, String)])
    -> Result<Response, HttpError> { ... self.probe.clear(); req.send().await.map_err(|e| self.map_transport(e)) }
pub async fn classify(resp: Response) -> Result<Response, HttpError>   // 2xx / 5xx -> Server / 4xx -> Api{code,message}
```

Для скачивания нужен **стриминг** (`resp.bytes_stream()` в файл): `LinkHttp` задаёт `REQUEST_TIMEOUT = 10s` на весь запрос (строка 18, `.timeout(...)`) —
для загрузки установщика добавить метод с большим/отдельным таймаутом (`RequestBuilder::timeout`) или отдельный клиент на том же `tls`
(`tls_config()` отдаёт тот же пин-конфиг). Второй TLS-стек не заводить (ADR 0002).

**Выход приложения** (`runtime.rs` 43-55, 347): завершение только через `AppControl::exit` / `quit_via`, не `process::exit`.

**Релонч скрытым** (`autostart.rs` 12, 85): `pub const MINIMIZED_ARG: &str = "--minimized";` — передавать в `/ARGS --minimized` NSIS.

**Проверка подписи**: код целиком из RESEARCH Pattern 1 (`verify_descriptor`, список ключей, `minisign_verify`); `minisign-verify` — новая зависимость,
`checkpoint:human-verify` на добавление. Запуск установщика — Pattern 2 (`/S /UPDATE /R /ARGS --minimized`, `CREATE_NO_WINDOW | DETACHED_PROCESS`, `cfg(windows)`).
Установщик хранить в `app_local_data_dir()/updates` (`config::user_config_dir`, 232-240), проверка sha256 непосредственно перед запуском.
Автообновление — только `cfg(windows)` (D-09); на macOS/Linux модуль не запускается.

**Антипаттерн:** слова «канал/стабильный/тестовый/beta/test» в строках и логах `link-app` и `link-ui` (UPD-05) — гейт-греп по `crates/link-app/src` и `link-ui/src`.

---

### `crates/link-app/src/config.rs` (+ `PolicyConfigSource`)

**Analog:** сам файл

**Трейт и файловый источник** (19-25, 46-82):

```rust
pub enum SourceKind { Machine, User }               // добавить Policy
pub trait ConfigSource {
    fn load(&self) -> Result<Option<RawConfig>, ConfigError>;  // Ok(None) — источника нет, не ошибка
    fn kind(&self) -> SourceKind;
}
```

`PolicyConfigSource` (cfg(windows)): читатель реестра за трейтом, инъектируемым в тесты на macOS; читает `HKLM\SOFTWARE\Policies\Trackly\Link`
значения `Server`, `PinSha256`, `Spn` в `RawConfig`. Невалидное значение — `ConfigError::Invalid`, не молчаливая подмена.

**Приоритет** (`resolve`, 188-211): первый найденный источник решает всё; `Invalid` не проваливается к следующему. Достаточно вызвать
`resolve(&[&policy, &machine, &user])` и расширить `standard_sources` (246-251) возвращаемым набором. Порядок «политика > машинный файл > пользовательский».

**Тесты** (`mod tests`, 355+): временные файлы + `resolve(&[&m, &u])`, фиксированные пины `[0xAB; 32]`; добавить тест «политика побеждает целиком» и «битая политика = Invalid».

---

### `crates/link-app/tauri.conf.json`

**Analog:** сам файл, `bundle.windows.nsis` (36-42)

```jsonc
"windows": {
  "nsis": { "installMode": "currentUser", "languages": ["Russian"], "displayLanguageSelector": false }
}
```

Добавить рядом: `"allowDowngrades": true`, `"signCommand": {"cmd":"pwsh","args":["-NoProfile","-File","scripts/link-sign.ps1","-File","%1"]}`
(объектная форма, Pitfall 6; путь скрипта проверить в спайке, A2). `version` — литеральная строка, правится workflow (не `version.workspace`).

---

### Тесты клиента: `crates/link-app/tests/update_flow.rs`

**Analog:** `crates/link-app/tests/enroll_flow.rs` + `tests/common/mod.rs`

Мок-сервер TLS с реальным пином (`spawn(&id, handler)`), обработчик по `r.path`, JSON-ответы:

```rust
mod common;
use common::{api_err, ident, json, pin_of, spawn, Handler, Ident, MockSrv};

fn ok_handler() -> Handler {
    Arc::new(|r| {
        if r.path == "/api/v1/link_enroll" { json(200, r#"{"deviceSecret":"issued-device-secret"}"#) }
        else { json(404, "{}") }
    })
}
```

Применить: `link_update_check` -> 204 / JSON цели; тест «неверный пин -> отказ», «подпись чужая -> отказ», «sha256 не совпал -> отказ».
Фикстура подписи `tauri signer sign` — тестовая пара minisign без реальных ключей (`crates/link-app/tests/fixtures/`, рядом с `link_state.json`).
Юнит-тесты `update::verify` — `#[cfg(test)] mod tests` внутри модуля.

---

### Тесты сервера: `crates/trackly-app/tests/link_builds.rs`, `link_update_isolation.rs`

**Analog:** `crates/trackly-app/tests/link_device_status.rs` и `tests/suites/server.rs`

**Каркас** (`link_device_status.rs` 1-60): `mod im_support; use im_support::{build_ctx, seed_user};`, `tower::ServiceExt::oneshot`, заголовки
`x-link-device`/`x-link-secret`, вставка `ConnectInfo`, `axum::body::to_bytes(res.into_body(), 1 << 20)`, вымышленные имена («Смирнов С.С.»).
Админ-сценарии — сессия через `RusqliteSessionStore` как в соседних `link_admin.rs`.

**Wiring suite** (`suites/server.rs`, алфавитный порядок, новый файл добавлять сюда; иначе гейт `suite_wiring`):

```rust
#[path = "../link_admin.rs"]
mod link_admin;
#[path = "../link_auth.rs"]
mod link_auth;
```

Добавить `link_builds` (после `link_auth`) и `link_update_isolation` (после `link_service`... строго по алфавиту). Обязательные тесты (RESEARCH, раздел
Validation): резолвер (устройство > пользователь > stable; пустой тест -> stable), ответ без «channel/канал/test», чужой sha -> 404, откат,
повторная загрузка идемпотентна, подпись снята -> тест красный (мутационная проверка, уникальный якорь).

---

### `ui/src/features/link/BuildsTab.svelte` (component, CRUD)

**Analog:** `ui/src/features/link/ComputersTab.svelte` (структура props/snippet/`Table`/`TableRow`/стили) и `InvitesTab.svelte`

**Импорты и props** (ComputersTab 1-22):

```svelte
<script lang="ts">
  import Badge from '@trackly/kit/components/Badge.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Spinner from '@trackly/kit/components/Spinner.svelte';
  import TableRow from '@trackly/kit/components/TableRow.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import Table from '$lib/components/Table.svelte';
  interface Props { computers: LinkDeviceRowDto[]; loading: boolean; error: boolean; ... }
  const { computers, loading, error, ... }: Props = $props();
```

**Состояния и таблица** (43-100): `{#snippet head()}<th>..</th>{/snippet}`, ветки `loading -> <Spinner/>`, `error -> <p class="error-text" role="alert">`,
пусто -> `.empty-title`/`.empty-text`, иначе `<Table columns={N} {head}>{#each ... (key)}<TableRow>...`. Стили — только токены
(`var(--tr-space-2xl)`, `var(--tr-font-size-caption)`, `var(--tr-text-secondary)`, `var(--tr-danger-text)`).
Тексты — из UI-SPEC §14 дословно. Модалки НЕ внутри `<td>` — на уровне `LinkPage` (колбэки в props, как `onBan`/`onAllow`).
Меню строки — `ActionMenu variant="ghost-sm"`; выбор в попапе — кастомный `Dropdown` (не нативный `<select>`, не обёртка `Select`; см. память проекта).

---

### `ui/src/features/link/UploadBuildModal.svelte`, `AssignBuildModal.svelte`

**Analog:** `ui/src/features/link/InviteModal.svelte` (Modal size/футер/loading) и `AttachmentsBlock` из `ui/src/features/cartridges/CartridgeDetail.svelte`
(скрытый `<input type="file" multiple>`, `tabindex="-1"`, `aria-hidden`). Скачивание — `@trackly/kit/utils/saveFile`. Закрытие заблокировано на время запроса
(Esc/оверлей/крестик `disabled`). Ошибки сервера -> callout `role="alert"` с текстами §14.

Перед написанием прочитать `InviteModal.svelte` целиком (в этом проходе не разбирался) и точку использования `AttachmentsBlock` для точного перетаскивания файлов.

---

### `ui/src/features/link/LinkPage.svelte` (вкладка «Сборки»)

**Analog:** сам файл

**Вкладки и hash** (14-60):

```ts
type TabKey = 'logins' | 'computers' | 'codes';   // -> + 'builds'
function tabFromHash(): TabKey {
  const h = window.location.hash;
  if (/[?&]tab=codes\b/.test(h)) return 'codes';
  return /[?&]tab=computers\b/.test(h) ? 'computers' : 'logins';
}
const tabs = $derived([
  { key: 'logins', label: 'Входы', count: logins.length },
  { key: 'computers', label: 'Компьютеры', count: computers.length },
  { key: 'codes', label: 'Коды приглашения' },     // «Сборки» — между computers и codes, без count
]);
```

**Обновление на лету** (168): `if (e.type === 'link_changed') void loadAll(false);` — мутации сборок/каналов/участников обязаны слать `broadcast_link_changed`
(иначе вкладка не обновится, а реестровые гейты поймают пропуск). Данные грузятся в `loadAll` через `Promise.allSettled` вместе с остальными; шапка:
ровно одна primary-кнопка («Загрузить сборку» на вкладке «Сборки»).

---

### `ui/src/features/link/ComputersTab.svelte` (правка)

**Analog:** сам файл

`<Table columns={8} {head}>` -> `10`; новые `<th>Канал</th><th>Версия</th>` **после «Система»** (`<th>Система</th>` в `head`, строка 42) и соответствующие `<td>` после `{row.os} {row.arch}` (строка 78).
Фильтр «Только ожидающие обновления ({N})» — `Checkbox` из kit над таблицей, локальное состояние. Типы `LinkDeviceRowDto` расширяются на сервере -> `bindings.ts` через `export_bindings`.
Версию «→ целевая» окрашивать `--tr-warning-text`, не цветом одним (текст + стрелка).

---

### `ui/src/features/link/linkApi.ts`

**Analog:** сам файл (1-29)

```ts
import { apiCall } from '@trackly/transport/client';
export const linkApi = {
  devicesAll: () => apiCall<LinkDeviceRowDto[]>('link_devices_all', {}),
  devicesBan: (deviceId: string) => apiCall<null>('link_devices_ban', { deviceId }),
};
```

Добавить `buildsList`, `buildsAssign`, `testMembers*`, `buildsDownload` в том же стиле: типы из `'../../bindings'` — **только типы**, не рантайм-импорт `bindings.ts`;
имена команд = имена маршрутов `/api/v1/<имя>`. Загрузка файла (multipart) идёт не через `apiCall` — смотреть клиент вложений для транспорта в двух режимах.

---

### `.github/workflows/release-link.yml` (CI)

**Analog:** сам файл и `release.yml` (AppImage-пре-фетч с повторами 168-190, retryAttempts 300-312, публикация `gh release upload` 361-376)

Сохранить: триггер `link-v*.*.*`, guard `if: startsWith(github.ref_name, 'link-v') || ...`, версия через `env`+`perl`/`jq` (CR-01: никакого inline-выражения в `run`),
pre-fetch NSIS с повторами (SHA1 следует версии CLI из lockfile), `node ${{ github.workspace }}/link-ui/node_modules/@tauri-apps/cli/tauri.js` как `tauriScript`.

Добавить: шаг `signCommand`-окружения (секреты PFX/ключа только в `env` шага), `Verify Authenticode` (`Get-AuthenticodeSignature`), генерацию `link-release.json` по подписанному установщику +
`tauri signer sign`, матрицу macOS (DMG, `retryAttempts: 1`) и ubuntu (AppImage + «Pre-fetch AppImage tools with retries» + apt-зависимости из `release.yml`),
job публикации с `permissions: contents: write` **только в нём**, релиз `link-vX.Y.Z`. Текущая сводка (`Summarize installer`) и `upload-artifact` остаются.

---

### `scripts/check-release-isolation.mjs` (гейт)

**Analog:** сам файл (правила [I0]-[I6], `stripComments`, `parseTags`, `globMatches`, selftest-мутанты)

Правило [I4] (строки 120-138) сейчас **запрещает** `releaseId`, `releaseDraft`, `createRelease`, `gh release`, `softprops`, `tagName`, `contents: write` — публикация D-11 красным уронит ci-fast.
Переписать: разрешить публикацию ТОЛЬКО под тегом `link-v*` (`gh release create "$GITHUB_REF_NAME"` / `tagName: link-v${{ env.VERSION }}`), `contents: write` только в job публикации;
сохранить [I1]-[I3], [I5] (нет heic/vcpkg), [I6] (в `release.yml` нет `link-app`/`link-v`). Обновить selftest-мутантов: мутатор требует РОВНО одно вхождение якоря
(иначе мутация «зелёная при снятом гейте» — вакуум). Прогон: `node scripts/check-release-isolation.mjs --selftest && node scripts/check-release-isolation.mjs` (ci-fast, строка 41).

---

### `scripts/link-sign.ps1`, `scripts/link-release-descriptor.mjs`

**Analog (частичный):** `docs/pilot/install-silent.ps1` — для PowerShell-скриптов: UTF-8 **с BOM** (гейт `check-ps1-bom`), русские комментарии допустимы.
`link-sign.ps1`: читает PFX/пароль из env, при их отсутствии завершается успешно без подписи (локальные сборки не ломаются); таймстемп RFC3161 (`/tr`, `/td sha256`).
`link-release-descriptor.mjs`: zero-dependency node (стиль `check-release-isolation.mjs`: `node:fs`, `node:path`), вывод JSON `{version,file,sha256,size}` в stdout.

---

### Документация

**Analogs:** `docs/pilot/WINDOWS-NETWORK-GUIDE.md` (база GPO), `docs/pilot/sign-notes.md` (варианты подписи, AppLocker по издателю), `docs/pilot/install-silent.ps1`.
`docs/LINK-DEPLOY.md`: шара и скрипт входа (имя сервера без точек + `Unblock-File`), ключ политики HKLM, доверие к `.cer` проекта, AppLocker по издателю, хранение и ротация ключей
(схема ротации из RESEARCH), Gatekeeper/ручное обновление macOS/Linux. Только placeholder'ы (`server.example.local`, `PC-EXAMPLE-01`).
Правки: `docs/adr/0004-updates-distribution-rds.md` (откат/даунгрейд по D-12) и `.planning/REQUIREMENTS.md` DST-03 (по D-02).

---

## Shared Patterns

### Admin-граница роли
**Source:** `crates/trackly-app/src/tauri_cmds/link.rs` 13-27 (`require_admin`)
**Apply to:** все `build_link_builds_*` и всё, что вызывается из `admin_router()`.
Роль проверяется в КАЖДОМ `build_*`, сессия (401) — в axum-обработчике через `session_identity(&session)`.

### Аутентификация устройства
**Source:** `crates/trackly-app/src/http/link.rs` 109-124 (`device_err`), 145-165 (`verify_device_headers`)
**Apply to:** `update_check`, `update_download`.
Неизвестное устройство и неверный секрет неразличимы (401 `LINK_DEVICE_UNKNOWN`); запрещённое — 403 `LINK_DEVICE_BANNED`.

### Ошибки Link
**Source:** `http/link.rs` 70-107 (`link_err`, `app_err_to_link`), `link-proto/src/dto.rs` (`LINK_*` коды, `LinkError{code,message}`)
**Apply to:** новые device-маршруты. Для админ-маршрутов — `Result<Json<T>, AppErrorResponse>` + `AppError::Validation { field, message }` на русском.

### Единый writer и уведомление админов
**Source:** `services/link_service.rs` 299-313 (`broadcast_link_changed`), 796-833 (`ban_device`)
**Apply to:** загрузка сборки, назначение/снятие канала, добавление/удаление участников теста, обновление `client_version`.
Все записи через `writer.execute`; рассылка — после коммита; реестровые гейты (`entities_changed_gate`, write-site/INV-7) ловят пропуск только в CI —
прогнать `cargo test -p trackly-app --test app_gates` и `--test export_bindings` до коммита.

### Блоб по хэшу, имя файла не на диск
**Source:** `services/attachment_store.rs` 20-30, 87-92, 105-148
**Apply to:** хранилище сборок; путь строится только из валидного sha256, запись через `.tmp` + атомарный `persist_noclobber`.

### Пин-клиент и вся сеть Link в Rust
**Source:** `crates/link-app/src/http_client.rs` 80-125, 163-190; ADR 0002
**Apply to:** `update/*`. Webview сети не видит; новых HTTP-клиентов без пина не заводить; секреты не логировать (`set_sensitive`, `Debug` «<скрыт>»).

### Миграция и версия схемы
**Source:** `migrations/V060__link_devices.sql` 1-10, 56
**Apply to:** `V061`. Последняя строка `PRAGMA user_version = 61;`; прежние миграции не править (в dev-БД V042-V044 правились на месте — не повторять).

### Приватность в тестах/фикстурах
**Apply to:** все тесты, документы, фикстуры подписи. Только вымышленные данные: «Иванов И.И.», `ivanov`, `PC-EXAMPLE-01`, `RDS-EXAMPLE-01`, `server.example.local`, sha256-заглушки.
Тестовая пара minisign — одноразовая, не боевая. Прогон `node scripts/check-privacy.mjs` до коммита; он не ловит ФИО — проверять глазами.

### UI-стили и компоненты
**Source:** `ui/src/features/link/ComputersTab.svelte` 99-148; UI-SPEC §3-§5
**Apply to:** все новые `.svelte`. Только токены (`--tr-space-*`, `--tr-font-size-*`), ни одного литерала px/font-size; акцент строго по списку §5.1; Modal на уровне страницы;
каркас `PageHeader` + `PageBody scroll="self"`; кастомный `Dropdown`, не нативный `<select>`.

### Гейты UI — отдельные команды
**Apply to:** проверка перед коммитом: `pnpm --dir ui lint` **и** `pnpm --dir ui check` (svelte-check) — `lint` его не включает; плюс `pnpm --dir link-ui lint`, clippy и fmt отдельно.

---

## No Analog Found

| Файл / механизм | Роль | Поток | Причина | Чем пользоваться |
|-----------------|------|-------|---------|------------------|
| `link-app/src/update/install.rs` (запуск NSIS `/S /UPDATE /R /ARGS`, выход через `AppControl`) | service | file-I/O + process | В Link нет запуска внешних процессов/самообновления | RESEARCH Pattern 2; поведение (A3, A4) подтверждает спайк на Windows первой волной |
| Семафор параллельных загрузок сборок (503 + `Retry-After`) и jitter у клиента | middleware/service | request-response | В сервере нет ограничителя параллелизма скачиваний; есть только `own_governor!` по IP | RESEARCH Pitfall 9; `tokio::sync::Semaphore` + `backoff.rs` на клиенте |
| `PolicyConfigSource` чтение реестра (`winreg`) | config | file-I/O | Реестр нигде не читается, `winreg` только транзитивно в Cargo.lock | RESEARCH Pattern 4; читатель за трейтом для тестов на macOS |

Частичные аналоги (брать структуру, но не логику): `scripts/link-sign.ps1` (только стиль/BOM), `update_hint` в `link_hub.rs` (хаб сегодня только отменяет токены, канала сигналов нет).

## Metadata

**Analog search scope:** `crates/link-app`, `crates/link-proto`, `crates/trackly-app/{src,tests}`, `migrations`, `ui/src/features/link`, `.github/workflows`, `scripts`, `docs`
**Files scanned:** ~30 (файлы читались целиком или нужными диапазонами; `InviteModal.svelte`, `InvitesTab.svelte`, `AttachmentsBlock` не разбирались построчно — планировщику прочитать при написании модалок)
**Pattern extraction date:** 2026-12-02
