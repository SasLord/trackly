//! Команды webview Link: единственный путь UI к сети и секретам (ADR 0002).
//!
//! Каждая команда — тонкий адаптер над `Runtime`. Состав команд зафиксирован
//! `tests/fixtures/link_commands.json` и константой [`COMMAND_NAMES`].

use link_proto::InviteCode;
use serde::Serialize;
use tauri::State;

use crate::api_proxy::{proxy_avatar_upload, proxy_call, proxy_upload, ProxyError};
use crate::authflow::{AuthFlow, AuthResult, Platform};
use crate::connection::Command;
use crate::runtime::Runtime;
use crate::secrets::Secret;
use crate::state::{CmdErrorCode, LinkCmdError, LinkEvent};
use crate::update::FormActivity;

/// Все команды, зарегистрированные в `generate_handler!` (порядок не важен).
/// Контрактный тест сверяет список с фикстурой и с исходником `main.rs`.
pub const COMMAND_NAMES: &[&str] = &[
    "link_info",
    "link_get_state",
    "link_submit_invite",
    "link_login",
    "link_retry_sso",
    "link_logout",
    "link_recheck_pin",
    "link_retry_now",
    "link_quit",
    "link_reset_enrollment",
    "link_form_activity",
    "link_get_prefs",
    "link_reveal_path",
    "link_open_url",
    "link_api",
    "link_upload",
    "link_avatar_upload",
    "link_save_file",
    "link_notify_state",
    "link_notify_resize",
    "link_notify_action",
    "link_notify_hide",
    "link_notify_ready",
    "link_set_unread",
    "link_play_sound",
    "link_set_look",
    "link_system_notify",
    "link_announce_ready",
    "link_announce_close",
];

/// Прокси к серверу доступен только главному окну (T-51-09-01): окно уведомления
/// показывает чужой текст и вызывать `link_api`/`link_upload` не вправе.
pub fn is_main_window(label: &str) -> bool {
    label == crate::runtime::MAIN_WINDOW
}

/// Команды окна уведомления (R-WR-01): только они доступны окну `notify`.
/// Окно показывает чужой текст, поэтому выход, сброс регистрации, показ путей,
/// прокси к серверу и прочие команды главного окна ему недоступны.
pub const NOTIFY_WINDOW_COMMANDS: &[&str] = &[
    "link_notify_ready",
    "link_notify_resize",
    "link_notify_action",
    "link_notify_hide",
];

/// Команды окон спайка `announce-*` (фаза 53): только они доступны этим окнам.
pub const ANNOUNCE_WINDOW_COMMANDS: &[&str] = &["link_announce_ready", "link_announce_close"];

/// Может ли окно `label` вызвать команду `command` (R-WR-01).
/// `announce-*` — только [`ANNOUNCE_WINDOW_COMMANDS`]; `notify` — только
/// [`NOTIFY_WINDOW_COMMANDS`]; `main` — остальные команды из [`COMMAND_NAMES`];
/// любое другое окно — ничего.
pub fn window_may_invoke(label: &str, command: &str) -> bool {
    let announce_cmd = ANNOUNCE_WINDOW_COMMANDS.contains(&command);
    if crate::overlay::is_overlay_label(label) {
        return announce_cmd;
    }
    let notify_cmd = NOTIFY_WINDOW_COMMANDS.contains(&command);
    if label == crate::notify::LABEL {
        return notify_cmd;
    }
    is_main_window(label) && !notify_cmd && !announce_cmd && COMMAND_NAMES.contains(&command)
}

/// Обёртка над `generate_handler!` (R-WR-01): команда из чужого окна отклоняется до
/// разбора аргументов. Capability-файлы команд приложения не ограничивают (нет AppManifest),
/// поэтому проверка метки окна — единственный общий барьер.
pub fn guard_invoke<F>(
    handler: F,
) -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static
where
    F: Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static,
{
    move |invoke| {
        let allowed = window_may_invoke(
            invoke.message.webview_ref().label(),
            invoke.message.command(),
        );
        if !allowed {
            invoke
                .resolver
                .reject(LinkCmdError::new(CmdErrorCode::Internal));
            return true;
        }
        handler(invoke)
    }
}

fn forbidden() -> ProxyError {
    ProxyError::new("FORBIDDEN", "Команда недоступна из этого окна")
}

/// Проверка кода до любого обращения к сети.
pub fn precheck_invite(code: &str) -> Result<(), LinkCmdError> {
    if code.trim().is_empty() {
        return Err(LinkCmdError::new(CmdErrorCode::EmptyCode));
    }
    InviteCode::decode(code)
        .map(|_| ())
        .map_err(|_| LinkCmdError::new(CmdErrorCode::InvalidCode))
}

/// Данные формы входа. Пароль живёт только в `Secret` (Debug скрывает значение, zeroize).
pub struct LoginInput {
    pub login: String,
    pub password: Secret,
}

impl std::fmt::Debug for LoginInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginInput")
            .field("login", &self.login)
            .field("password", &self.password)
            .finish()
    }
}

impl LoginInput {
    pub fn new(login: String, password: String) -> Self {
        Self {
            login,
            password: Secret::new(password),
        }
    }

    /// Пустые поля — отказ без сетевого вызова.
    pub fn precheck(&self) -> Result<(), LinkCmdError> {
        if self.login.trim().is_empty() || self.password.expose().is_empty() {
            return Err(LinkCmdError::new(CmdErrorCode::BadCredentials));
        }
        Ok(())
    }
}

#[tauri::command]
pub async fn link_get_state(rt: State<'_, Runtime>) -> Result<LinkEvent, LinkCmdError> {
    Ok(rt.sink.current())
}

#[tauri::command]
pub async fn link_submit_invite(rt: State<'_, Runtime>, code: String) -> Result<(), LinkCmdError> {
    precheck_invite(&code)?;
    rt.enroll(&code).await
}

#[tauri::command]
pub async fn link_login(
    rt: State<'_, Runtime>,
    login: String,
    password: String,
) -> Result<(), LinkCmdError> {
    let input = LoginInput::new(login, password);
    input.precheck()?;
    let session = rt
        .session()
        .await
        .ok_or_else(|| LinkCmdError::new(CmdErrorCode::Internal))?;
    let res = {
        let mut local = rt.local.lock().await;
        let mut flow = AuthFlow {
            http: &session.http,
            sso: &*rt.sso,
            tokens: &rt.tokens,
            local: &mut local,
            cfg: &session.cfg,
            platform: Platform::current(),
        };
        flow.password_login(&input.login, input.password).await
    };
    match res {
        Ok(result) => {
            session.handle.command(Command::External(result)).await;
            Ok(())
        }
        Err(e) => {
            // Запрет устройства уже отмечен в `AuthFlow` (токен стёрт): автомату нужно перейти в Revoked.
            if e.code == CmdErrorCode::DeviceBanned {
                session
                    .handle
                    .command(Command::External(AuthResult::Revoked))
                    .await;
            }
            Err(e)
        }
    }
}

#[tauri::command]
pub async fn link_retry_sso(rt: State<'_, Runtime>) -> Result<(), LinkCmdError> {
    let session = rt
        .session()
        .await
        .ok_or_else(|| LinkCmdError::new(CmdErrorCode::Internal))?;
    let result = {
        let mut local = rt.local.lock().await;
        let mut flow = AuthFlow {
            http: &session.http,
            sso: &*rt.sso,
            tokens: &rt.tokens,
            local: &mut local,
            cfg: &session.cfg,
            platform: Platform::current(),
        };
        flow.retry_sso().await
    };
    session.handle.command(Command::External(result)).await;
    Ok(())
}

/// Настройка оформления Link (D-09): направление A|B|V и значок 1..3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkPrefs {
    pub direction: String,
    pub icon: u8,
}

impl Default for LinkPrefs {
    fn default() -> Self {
        Self {
            direction: "A".to_string(),
            icon: 3,
        }
    }
}

/// Белый список значений (T-48-30-01): всё прочее заменяется умолчаниями A и 3.
pub fn normalize_prefs(direction: &serde_json::Value, icon: &serde_json::Value) -> LinkPrefs {
    let direction = match direction.as_str() {
        Some(d @ ("A" | "B" | "V")) => d.to_string(),
        _ => "A".to_string(),
    };
    let icon = match icon.as_u64() {
        Some(i @ 1..=3) => i as u8,
        _ => 3,
    };
    LinkPrefs { direction, icon }
}

/// Чтение настройки с сервера. Любая ошибка (сеть, 401, разбор) -> умолчания, без показа и записи в журнал.
pub async fn fetch_prefs(http: &crate::http_client::LinkHttp) -> LinkPrefs {
    match http
        .post_json::<_, serde_json::Value>(link_proto::PATH_PREFS_GET, &serde_json::json!({}))
        .await
    {
        Ok(v) => normalize_prefs(&v["direction"], &v["icon"]),
        Err(_) => LinkPrefs::default(),
    }
}

/// D-09: направление и значок после входа. Webview сети не имеет (ADR 0002), настройку не меняет.
#[tauri::command]
pub async fn link_get_prefs(rt: State<'_, Runtime>) -> Result<LinkPrefs, ()> {
    Ok(match rt.session().await {
        Some(s) => fetch_prefs(&s.http).await,
        None => LinkPrefs::default(),
    })
}

/// Проверка сетевого пути до запуска процессов: локальные и loopback-пути отсекаются.
/// Текст ошибки адреса не содержит.
pub fn reveal_precheck(path: &str) -> Result<(), LinkCmdError> {
    trackly_reveal::parse_share_path(path)
        .map(|_| ())
        .map_err(|_| LinkCmdError::new(CmdErrorCode::Internal))
}

/// G-11: показать сетевую папку/файл в Проводнике, ничего не запуская.
/// Webview сети не имеет (ADR 0002); ни ошибка, ни журнал адреса не содержат.
#[tauri::command]
pub async fn link_reveal_path(path: String) -> Result<(), LinkCmdError> {
    reveal_precheck(&path)?;
    // Журнала нет намеренно: гейт commands_do_not_return_secrets запрещает tracing в commands.rs.
    match tokio::task::spawn_blocking(move || trackly_reveal::reveal_share_path(&path)).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(LinkCmdError::new(CmdErrorCode::Internal)),
    }
}

/// Предел длины адреса: тот же, что у ссылки в сообщении (`HREF_MAX_CHARS` сервера).
const OPEN_URL_MAX_CHARS: usize = 2048;

/// Проверка адреса до запуска браузера: только http/https с хостом и mailto с получателем.
/// Возвращает нормализованный адрес: в систему уходит он, а не исходная строка.
/// Текст ошибки адреса не содержит.
pub fn open_url_precheck(url: &str) -> Result<String, LinkCmdError> {
    let bad = || LinkCmdError::new(CmdErrorCode::Internal);
    if url.chars().count() > OPEN_URL_MAX_CHARS || url.chars().any(char::is_control) {
        return Err(bad());
    }
    let parsed = tauri::Url::parse(url).map_err(|_| bad())?;
    let ok = match parsed.scheme() {
        "http" | "https" => parsed.host_str().is_some_and(|h| !h.is_empty()),
        "mailto" => !parsed.path().is_empty(),
        _ => false,
    };
    if ok {
        Ok(parsed.into())
    } else {
        Err(bad())
    }
}

/// Ссылка из чата - во внешнем браузере или почтовой программе. Своё окно webview новых вкладок
/// не открывает (wry молча гасит `target=_blank` и `window.open`).
#[tauri::command]
pub async fn link_open_url(url: String) -> Result<(), LinkCmdError> {
    let url = open_url_precheck(&url)?;
    match tokio::task::spawn_blocking(move || open::that_detached(url)).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(LinkCmdError::new(CmdErrorCode::Internal)),
    }
}

#[tauri::command]
pub async fn link_logout(rt: State<'_, Runtime>) -> Result<(), LinkCmdError> {
    rt.command(Command::Logout).await
}

#[tauri::command]
pub async fn link_recheck_pin(rt: State<'_, Runtime>) -> Result<(), LinkCmdError> {
    rt.command(Command::RecheckPin).await
}

#[tauri::command]
pub async fn link_retry_now(rt: State<'_, Runtime>) -> Result<(), LinkCmdError> {
    rt.command(Command::RetryNow).await
}

/// D-03: webview сообщает, вводит ли сотрудник данные в форму входа. Только булево, без значений полей.
#[tauri::command]
pub fn link_form_activity(
    active: bool,
    activity: State<'_, FormActivity>,
) -> Result<(), LinkCmdError> {
    activity.report(active, std::time::Instant::now());
    Ok(())
}

#[tauri::command]
pub async fn link_quit(rt: State<'_, Runtime>) -> Result<(), LinkCmdError> {
    rt.quit();
    Ok(())
}

#[tauri::command]
pub async fn link_reset_enrollment(rt: State<'_, Runtime>) -> Result<(), LinkCmdError> {
    rt.reset_enrollment().await
}

/// CRIT-2: единственный путь webview к `/api/v1/*`. Имя проверяется allowlist-ом в Rust,
/// запрос идёт поверх `LinkHttp` с закреплённым отпечатком. Журнала нет намеренно.
#[tauri::command]
pub async fn link_api(
    window: tauri::WebviewWindow,
    rt: State<'_, Runtime>,
    name: String,
    args: Option<serde_json::Value>,
) -> Result<serde_json::Value, ProxyError> {
    if !is_main_window(window.label()) {
        return Err(forbidden());
    }
    let Some(s) = rt.session().await else {
        return Err(ProxyError::unauthorized());
    };
    proxy_call(&s.http, &name, args.unwrap_or(serde_json::Value::Null)).await
}

/// Загрузка вложения: тело запроса — байты файла, метаданные в заголовках
/// `x-att-parent-kind`, `x-att-parent-id`, `x-att-name` (имя URL-кодировано).
/// Путь к файлу из webview не принимается.
#[tauri::command]
pub async fn link_upload(
    window: tauri::WebviewWindow,
    rt: State<'_, Runtime>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, ProxyError> {
    if !is_main_window(window.label()) {
        return Err(forbidden());
    }
    let Some(s) = rt.session().await else {
        return Err(ProxyError::unauthorized());
    };
    let bad = || ProxyError::new("VALIDATION", "Некорректный запрос загрузки");
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(bad());
    };
    let header = |k: &str| {
        request
            .headers()
            .get(k)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    let kind = header("x-att-parent-kind").ok_or_else(bad)?;
    let id = header("x-att-parent-id").ok_or_else(bad)?;
    let name = header("x-att-name").ok_or_else(bad)?;
    let name = percent_decode(&name).ok_or_else(bad)?;
    proxy_upload(&s.http, &kind, &id, &name, bytes.clone()).await
}

/// Отправка фото: тело запроса — байты файла, `x-avatar-op` = `save` | `heic`,
/// `x-avatar-params` — строка запроса с кадром (для `heic` пустая).
#[tauri::command]
pub async fn link_avatar_upload(
    window: tauri::WebviewWindow,
    rt: State<'_, Runtime>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, ProxyError> {
    if !is_main_window(window.label()) {
        return Err(forbidden());
    }
    let Some(s) = rt.session().await else {
        return Err(ProxyError::unauthorized());
    };
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(ProxyError::new(
            "VALIDATION",
            "Некорректный запрос загрузки фото",
        ));
    };
    // Нечитаемый или пропущенный заголовок равен пустому: `save` без параметров отклоняется.
    let header = |k: &str| {
        request
            .headers()
            .get(k)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    };
    let (op, params) = (header("x-avatar-op"), header("x-avatar-params"));
    proxy_avatar_upload(&s.http, op, params, bytes).await
}

/// Сохранение вложения на диск (живой UAT 51: «Скачать» в Link молчал — плагинов dialog/fs
/// у webview Link нет). Webview передаёт только номер вложения и имя для диалога; путь
/// выбирает пользователь в нативном диалоге Rust, путь из webview не принимается. Файл идёт с
/// сервера сразу на диск (55.4, T-55.4-16): видео в памяти не собирается.
/// Ответ: `"saved"` или `"cancelled"`. Только главное окно.
#[tauri::command]
pub async fn link_save_file(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    rt: State<'_, Runtime>,
    id: i64,
    name: String,
) -> Result<String, LinkCmdError> {
    use tauri_plugin_dialog::DialogExt;
    let bad = || LinkCmdError::new(CmdErrorCode::Internal);
    if !is_main_window(window.label()) || id < 0 {
        return Err(bad());
    }
    let Some(s) = rt.session().await else {
        return Err(bad());
    };
    let dialog = app
        .dialog()
        .file()
        .set_parent(&window)
        .set_file_name(safe_file_name(&name));
    // Блокирующий диалог — вне главного потока и вне async-исполнителя.
    let picked = tokio::task::spawn_blocking(move || dialog.blocking_save_file())
        .await
        .map_err(|_| bad())?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok("cancelled".into());
    };
    crate::att_protocol::save_to(&s.http, id, &path)
        .await
        .map_err(|_| bad())?;
    Ok("saved".into())
}

/// Имя файла для диалога: без разделителей пути и управляющих символов.
pub fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').to_string();
    if trimmed.is_empty() {
        "файл".into()
    } else {
        trimmed
    }
}

/// Разбор `encodeURIComponent`: `%XX` -> байты, результат обязан быть UTF-8.
fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Состояние стопки уведомлений: показать окно (count > 0) или спрятать.
/// Содержимое только пересылается окну, в журнал не пишется.
///
/// ОБЯЗАТЕЛЬНО `async`: при первом показе команда создаёт окно уведомления, а синхронная
/// команда Tauri на Windows выполняется в главном потоке, и `WebviewWindowBuilder::build()`
/// из неё взаимоблокируется — Link зависал целиком (живой UAT 51 на Windows).
#[tauri::command]
pub async fn link_notify_state(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    payload: serde_json::Value,
    count: u32,
) -> Result<(), LinkCmdError> {
    if !is_main_window(window.label()) {
        return Err(LinkCmdError::new(CmdErrorCode::Internal));
    }
    crate::notify::apply_state(&app, payload, count);
    Ok(())
}

/// Окно уведомления сообщает высоту (логические пиксели); низ закреплён.
#[tauri::command]
pub fn link_notify_resize(app: tauri::AppHandle, height: f64) -> Result<(), LinkCmdError> {
    crate::notify::resize(&app, height);
    Ok(())
}

/// Действие карточки: вид из белого списка, ключ пересылается главному окну как строка.
#[tauri::command]
pub fn link_notify_action(
    app: tauri::AppHandle,
    kind: String,
    key: String,
) -> Result<(), LinkCmdError> {
    if crate::notify::forward_action(&app, &kind, &key) {
        Ok(())
    } else {
        Err(LinkCmdError::new(CmdErrorCode::Internal))
    }
}

/// Страница окна уведомления подписалась на `link-notify-state` (R-CR-01): ответ —
/// последнее состояние стопки. Только окно `notify`. Содержимое в журнал не пишется.
#[tauri::command]
pub fn link_notify_ready(window: tauri::WebviewWindow) -> Result<serde_json::Value, LinkCmdError> {
    if window.label() != crate::notify::LABEL {
        return Err(LinkCmdError::new(CmdErrorCode::Internal));
    }
    Ok(crate::notify::ready())
}

#[tauri::command]
pub fn link_notify_hide(app: tauri::AppHandle) -> Result<(), LinkCmdError> {
    crate::notify::hide(&app);
    Ok(())
}

/// Страница окна спайка отрисована: показать окно. Без флага и из чужого окна — отказ.
#[tauri::command]
pub fn link_announce_ready(window: tauri::WebviewWindow) -> Result<(), LinkCmdError> {
    if !crate::overlay::caller_allowed(crate::overlay::spike_enabled(), window.label()) {
        return Err(LinkCmdError::new(CmdErrorCode::Internal));
    }
    crate::overlay::ready(&window);
    Ok(())
}

/// Кнопка «Закрыть тест»: уничтожить все окна спайка.
#[tauri::command]
pub fn link_announce_close(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
) -> Result<(), LinkCmdError> {
    if !crate::overlay::caller_allowed(crate::overlay::spike_enabled(), window.label()) {
        return Err(LinkCmdError::new(CmdErrorCode::Internal));
    }
    crate::overlay::close_all(&app);
    Ok(())
}

/// Потолок числа бесед и заявок с непрочитанным (T-51-11-02).
pub const MAX_UNREAD: u32 = 9999;

/// Ограничить число бесед и заявок потолком.
pub fn clamp_unread(count: u32) -> u32 {
    count.min(MAX_UNREAD)
}

/// Белый список оформления трея: направление A|B|V (иначе A), значок 1..=3 (иначе 3).
pub fn normalize_look(direction: &str, icon: i64) -> (char, u8) {
    let p = normalize_prefs(
        &serde_json::Value::String(direction.to_string()),
        &serde_json::Value::from(icon),
    );
    (p.direction.chars().next().unwrap_or('A'), p.icon)
}

/// Число бесед и заявок с непрочитанным для значка и подсказки трея. Только окно `main`.
#[tauri::command]
pub fn link_set_unread(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    count: u32,
) -> Result<(), LinkCmdError> {
    if !is_main_window(window.label()) {
        return Err(LinkCmdError::new(CmdErrorCode::Internal));
    }
    crate::tray::set_look(
        &app,
        crate::tray::LookPatch {
            unread: Some(clamp_unread(count)),
            ..Default::default()
        },
    )
    .map_err(|_| LinkCmdError::new(CmdErrorCode::Internal))
}

/// Запасной нативный звук (PlaySoundW), когда webview отверг автовоспроизведение.
/// Только окно `main`; `kind` и `set` — белые списки. Ошибок наружу не бросает.
#[tauri::command]
pub fn link_play_sound(window: tauri::WebviewWindow, kind: String, set: String) -> bool {
    if !is_main_window(window.label()) {
        return false;
    }
    match (
        crate::sound::parse_kind(&kind),
        crate::sound::parse_set(&set),
    ) {
        (Some(k), Some(s)) => crate::sound::play_native(k, s),
        _ => false,
    }
}

/// Направление и значок трея, окна, ярлыков и Dock сразу после смены в «Настройках». Только окно `main`.
#[tauri::command]
pub fn link_set_look(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    direction: String,
    icon: i64,
) -> Result<(), LinkCmdError> {
    if !is_main_window(window.label()) {
        return Err(LinkCmdError::new(CmdErrorCode::Internal));
    }
    let (direction, icon) = normalize_look(&direction, icon);
    // Сбой трея не мешает ярлыкам и Dock.
    crate::app_icon::sync(&app, direction, icon);
    crate::tray::set_look(
        &app,
        crate::tray::LookPatch {
            direction: Some(direction),
            icon: Some(icon),
            ..Default::default()
        },
    )
    .map_err(|_| LinkCmdError::new(CmdErrorCode::Internal))
}

/// Системное уведомление ОС (ALR-01). Только окно `main`. Исход: shown|suppressed|unsupported|failed.
#[tauri::command]
pub async fn link_system_notify(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    title: String,
    body: String,
    key: String,
) -> Result<String, LinkCmdError> {
    use crate::system_notify::{sanitize_key, show_toast, truncate, MAX_TEXT_CHARS};
    if !is_main_window(window.label()) {
        return Err(LinkCmdError::new(CmdErrorCode::Internal));
    }
    let outcome = show_toast(
        &app,
        truncate(&title, MAX_TEXT_CHARS),
        truncate(&body, MAX_TEXT_CHARS),
        sanitize_key(&key),
    )
    .await;
    Ok(outcome.as_str().to_string())
}

#[cfg(test)]
mod look_tests {
    use super::{clamp_unread, normalize_look, MAX_UNREAD};

    #[test]
    fn look_whitelist() {
        assert_eq!(normalize_look("B", 1), ('B', 1));
        assert_eq!(normalize_look("V", 2), ('V', 2));
        assert_eq!(normalize_look("Z", 9), ('A', 3));
        assert_eq!(normalize_look("", -4), ('A', 3));
        assert_eq!(normalize_look("a", 0), ('A', 3));
        assert_eq!(normalize_look("<script>", i64::MAX), ('A', 3));
    }

    #[test]
    fn unread_ceiling() {
        assert_eq!(MAX_UNREAD, 9999);
        assert_eq!(clamp_unread(u32::MAX), 9999);
        assert_eq!(clamp_unread(3), 3);
    }
}

#[cfg(test)]
mod notify_guard_tests {
    use super::{
        is_main_window, window_may_invoke, ANNOUNCE_WINDOW_COMMANDS, COMMAND_NAMES,
        NOTIFY_WINDOW_COMMANDS,
    };

    #[test]
    fn notify_window_gets_only_its_commands() {
        for c in NOTIFY_WINDOW_COMMANDS {
            assert!(COMMAND_NAMES.contains(c), "{c} не зарегистрирована");
            assert!(window_may_invoke("notify", c), "{c}");
            assert!(!window_may_invoke("main", c), "{c}");
        }
        for c in COMMAND_NAMES {
            if NOTIFY_WINDOW_COMMANDS.contains(c) || ANNOUNCE_WINDOW_COMMANDS.contains(c) {
                continue;
            }
            assert!(!window_may_invoke("notify", c), "notify -> {c}");
            assert!(window_may_invoke("main", c), "main -> {c}");
        }
        for c in [
            "link_logout",
            "link_reset_enrollment",
            "link_reveal_path",
            "link_open_url",
            "link_notify_state",
            "link_api",
            "link_avatar_upload",
            "link_quit",
        ] {
            assert!(!window_may_invoke("notify", c), "{c}");
        }
        assert!(!window_may_invoke("other", "link_get_state"));
        assert!(!window_may_invoke("", "link_notify_ready"));
        assert!(!window_may_invoke("main", "link_unknown"));
    }

    #[test]
    fn announce_windows_get_only_their_commands() {
        assert_eq!(
            ANNOUNCE_WINDOW_COMMANDS,
            ["link_announce_ready", "link_announce_close"]
        );
        for c in COMMAND_NAMES {
            let own = ANNOUNCE_WINDOW_COMMANDS.contains(c);
            assert_eq!(window_may_invoke("announce-0", c), own, "announce-0 -> {c}");
            assert_eq!(window_may_invoke("announce-7", c), own, "announce-7 -> {c}");
            if own {
                assert!(!window_may_invoke("main", c), "main -> {c}");
                assert!(!window_may_invoke("notify", c), "notify -> {c}");
            }
        }
        for c in ["link_api", "link_quit", "link_upload"] {
            assert!(!window_may_invoke("announce-0", c), "{c}");
        }
    }

    #[test]
    fn only_main_window_passes() {
        assert!(is_main_window("main"));
        assert!(!is_main_window("notify"));
        assert!(!is_main_window(""));
        assert!(!is_main_window("Main"));
    }
}
