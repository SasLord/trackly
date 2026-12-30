//! Прокси webview Link к `/api/v1/*` (CRIT-2): единственный путь UI к серверу.
//!
//! Закреплённый отпечаток (ADR 0002) проверяется только в Rust, поэтому fetch из webview
//! не используется. Модуль ничего не пишет в журнал: тела, пути и имена файлов не логируются.
//!
//! Прокси — только транспорт: права (администратор, режим расследования) решает сервер.
//! Модерация, аватарки и заявки открыты точными списками [`CHATMOD_ALLOWED`] (D-25),
//! [`AVATAR_ALLOWED`] и [`REQUESTS_ALLOWED`], а не префиксом. Маршруты заявок, которых в
//! Link нет, перечислены в [`REQUESTS_CLOSED`]: новый маршрут сервера красит тест, пока о
//! нём не решат.

use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::http_client::{HttpError, LinkHttp, RawApiError};

/// Лимит времени загрузки файла (обычный запрос — 10 с): видео до 500 МБ по Wi-Fi.
pub const UPLOAD_TIMEOUT: Duration = Duration::from_secs(900);

/// Админские маршруты вложений, закрытые для Link. `attachments_purge` («Удалить навсегда»)
/// открыт: стирать вложение разрешает сервер, и только Администратору.
pub const ADMIN_ATTACHMENTS: &[&str] = &[
    "attachments_set_limit",
    "attachments_set_video_limit",
    "attachments_report",
];

/// Маршруты модерации чата, открытые для Link (D-25). Список заявок сюда не входит:
/// расследование заявок есть только в Trackly (DSN-15).
pub const CHATMOD_ALLOWED: &[&str] = &[
    "chatmod_mode_get",
    "chatmod_mode_set",
    "chatmod_log_list",
    "chatmod_deleted_list",
    "chatmod_deleted_show",
    "chatmod_message_purge",
    "chatmod_message_delete",
    "chatmod_conversations_list",
    "chatmod_conversation_open",
    "chatmod_history",
    "chatmod_message_info",
    "chatmod_revisions",
    "chatmod_file_download_log",
    "chatmod_rooms_list",
    "chatmod_people_search",
    "chatmod_author_assign",
    "chatmod_room_archive",
    "chatmod_room_open_to_all",
    "chatmod_room_unarchive",
];

/// Операции с фото через `link_api`. Байты идут только через [`proxy_avatar_upload`],
/// настройка запрета (`settings_*`) из Link недоступна (D-05).
pub const AVATAR_ALLOWED: &[&str] = &[
    "avatar_snapshot",
    "avatar_crop_get",
    "avatar_crop_set",
    "avatar_delete",
    "avatar_notice_take",
];

/// Маршруты заявок, открытые для Link: подача, просмотр, поиск, переписка и отмена.
pub const REQUESTS_ALLOWED: &[&str] = &[
    "requests_feed",
    "requests_search",
    "requests_get",
    "requests_get_history",
    "requests_create",
    "requests_cancel",
    "requests_list_categories",
    "request_printer_options",
    "repairs_device_options",
    "repairs_get_state",
    "repairs_create",
    "repairs_cancel_by_author",
    "request_chat_open",
    "request_chat_events",
    "request_chat_events_read",
    "request_chat_unread",
    "request_chat_search",
    "request_chat_people",
    "request_chat_mute",
];

/// Маршруты заявок, намеренно закрытые для Link до Фазы 58: обработка заявки, акты и
/// `ad_register` (D-26). `requests_list` закрыт, потому что отдаёт Администратору `ad_register`.
pub const REQUESTS_CLOSED: &[&str] = &[
    "requests_list",
    "requests_counts",
    "requests_transition",
    "requests_delete",
    "requests_approve_ad_register",
    "repairs_last_places",
    "repairs_open_for_devices",
    "repairs_accept",
    "repairs_move_to_storage",
    "repairs_send",
    "repairs_receive",
    "repairs_complete",
    "repairs_cancel_repair",
    "repairs_reject",
    "repairs_assign_device",
    "repairs_merge_into_open",
    "repairs_device_history",
    "repairs_link_scans",
    "repairs_render_act",
    "repairs_render_device_report",
];

const AVATAR_UPLOAD_PATH: &str = "/api/v1/avatar_upload";
const AVATAR_HEIC_PATH: &str = "/api/v1/avatar_heic_convert";

/// Предел файла на сервере и запас: файл чуть больше предела отклонит сам сервер.
const AVATAR_MAX_BYTES: usize = 20 * 1024 * 1024;
const AVATAR_MARGIN: usize = 64 * 1024;

/// Все параметры `avatar_upload`; обязательность и диапазоны проверяет сервер.
const AVATAR_PARAMS: [&str; 7] = [
    "user_id", "cx", "cy", "size", "rotation", "view_w", "view_h",
];

/// Допустимо ли имя маршрута: `^[a-z0-9_]+$` и разрешённый префикс или точное имя.
pub fn api_name_allowed(name: &str) -> bool {
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return false;
    }
    if name.starts_with("im_") {
        return true;
    }
    if name.starts_with("link_prefs_") {
        return name == "link_prefs_get" || name == "link_prefs_set";
    }
    if name.starts_with("chatmod_") {
        return CHATMOD_ALLOWED.contains(&name);
    }
    if name.starts_with("avatar_") {
        return AVATAR_ALLOWED.contains(&name);
    }
    if name.starts_with("attachments_") {
        return !ADMIN_ATTACHMENTS.contains(&name);
    }
    REQUESTS_ALLOWED.contains(&name)
}

/// Ошибка для webview: форма `{code, message, details}`, понятная `parseAppError`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProxyError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

impl ProxyError {
    pub fn new(code: &str, message: &str) -> Self {
        Self {
            code: code.to_string(),
            message: message.to_string(),
            details: None,
        }
    }

    pub fn unauthorized() -> Self {
        Self::new("UNAUTHORIZED", "Требуется вход")
    }
}

/// Коды совпадают с браузерным `apiCall` (packages/transport/src/client.ts): сетевой сбой —
/// `NETWORK_ERROR`, статус без кода в теле — `HTTP_{status}`. Иначе общий `sendWithRetry` /
/// `isNetworkFailure` не повторял бы отправку в Link.
impl From<RawApiError> for ProxyError {
    fn from(e: RawApiError) -> Self {
        match e {
            RawApiError::Transport(HttpError::PinMismatch { .. }) => {
                Self::new("PIN_MISMATCH", "Отпечаток сервера не совпал с закреплённым")
            }
            RawApiError::Transport(HttpError::Decode) => {
                Self::new("DECODE", "Не удалось разобрать ответ сервера")
            }
            RawApiError::Transport(_) => Self::new("NETWORK_ERROR", "Нет связи с сервером"),
            RawApiError::Status { status, body } => {
                let field = |k: &str| {
                    body.as_ref()
                        .and_then(|b| b.get(k))
                        .and_then(|v| v.as_str())
                        .map(str::to_owned)
                };
                let details = body.as_ref().and_then(|b| b.get("details")).cloned();
                let (code, msg) = match status {
                    401 => ("UNAUTHORIZED".to_string(), "Требуется вход"),
                    403 => ("FORBIDDEN".to_string(), "Недостаточно прав"),
                    _ => (
                        field("code").unwrap_or_else(|| format!("HTTP_{status}")),
                        "Ошибка сервера",
                    ),
                };
                Self {
                    code,
                    message: field("message").unwrap_or_else(|| msg.to_string()),
                    details,
                }
            }
        }
    }
}

/// Вызов `POST /api/v1/{name}` с JSON-аргументами. Имя проверяется до сети.
pub async fn proxy_call(http: &LinkHttp, name: &str, args: Value) -> Result<Value, ProxyError> {
    if !api_name_allowed(name) {
        return Err(ProxyError::new("FORBIDDEN", "Маршрут недоступен"));
    }
    let body = if args.is_null() {
        Value::Object(Default::default())
    } else {
        args
    };
    http.post_json_raw(&format!("/api/v1/{name}"), body, None)
        .await
        .map_err(ProxyError::from)
}

/// Загрузка вложения: multipart `POST /api/v1/attachments_upload?parent_kind=..&parent_id=..`.
pub async fn proxy_upload(
    http: &LinkHttp,
    parent_kind: &str,
    parent_id: &str,
    file_name: &str,
    bytes: Vec<u8>,
) -> Result<Value, ProxyError> {
    http.post_file_raw(
        "/api/v1/attachments_upload",
        &[
            ("parent_kind", parent_kind.to_string()),
            ("parent_id", parent_id.to_string()),
        ],
        file_name.to_string(),
        bytes,
        UPLOAD_TIMEOUT,
    )
    .await
    .map_err(ProxyError::from)
}

/// Строка запроса аватарки: только известные ключи без повторов и числа из `[0-9.]{1,24}`.
fn parse_avatar_params(params: &str) -> Option<Vec<(&'static str, String)>> {
    let mut out: Vec<(&'static str, String)> = Vec::new();
    if params.is_empty() {
        return Some(out);
    }
    for pair in params.split('&') {
        let (key, value) = pair.split_once('=')?;
        let key = *AVATAR_PARAMS.iter().find(|k| **k == key)?;
        let numeric = (1..=24).contains(&value.len())
            && value.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        if !numeric || out.iter().any(|(k, _)| *k == key) {
            return None;
        }
        out.push((key, value.to_string()));
    }
    Some(out)
}

/// Отправка фото: `op` = `save` (с кадром в `params`) или `heic` (без параметров).
/// Ответ сервера возвращается как есть; отказ по размеру имеет ту же форму (`rejectCode`).
pub async fn proxy_avatar_upload(
    http: &LinkHttp,
    op: &str,
    params: &str,
    bytes: &[u8],
) -> Result<Value, ProxyError> {
    let bad = || ProxyError::new("VALIDATION", "Некорректный запрос загрузки фото");
    let query = parse_avatar_params(params).ok_or_else(bad)?;
    let path = match (op, query.is_empty()) {
        ("save", false) => AVATAR_UPLOAD_PATH,
        ("heic", true) => AVATAR_HEIC_PATH,
        _ => return Err(bad()),
    };
    if bytes.len() > AVATAR_MAX_BYTES + AVATAR_MARGIN {
        return Ok(serde_json::json!({ "rejectCode": "too_large" }));
    }
    http.post_file_raw(
        path,
        &query,
        "avatar".to_string(),
        bytes.to_vec(),
        UPLOAD_TIMEOUT,
    )
    .await
    .map_err(ProxyError::from)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// Исходник серверного контракта: link-app от trackly-app не зависит, поэтому паритет
    /// сверяется по содержимому файла (D-25).
    const SERVER_DTO: &str = include_str!("../../trackly-app/src/dto/chat_moderation.rs");

    /// Имена из массива `CHATMOD_ROUTES` серверного файла.
    fn server_chatmod_routes() -> Vec<&'static str> {
        let from = SERVER_DTO
            .split_once("pub const CHATMOD_ROUTES")
            .expect("в серверном DTO нет CHATMOD_ROUTES")
            .1;
        let body = from
            .split_once("= [")
            .and_then(|(_, rest)| rest.split_once("];"))
            .expect("не разобран массив CHATMOD_ROUTES")
            .0;
        body.split('"').skip(1).step_by(2).collect()
    }

    /// Серверные маршруты, закрытые для Link намеренно: расследование заявок только в
    /// Trackly (DSN-15).
    const TRACKLY_ONLY: [&str; 1] = ["chatmod_requests_list"];

    /// Набор прокси совпадает с серверным поимённо (множествами, не числом), кроме
    /// явных исключений `TRACKLY_ONLY`.
    #[test]
    fn chatmod_allowed_matches_server_routes() {
        let server = server_chatmod_routes();
        assert!(!server.is_empty(), "разбор серверного файла вернул пусто");
        let server_set: BTreeSet<&str> = server.iter().copied().collect();
        let ours: BTreeSet<&str> = CHATMOD_ALLOWED.iter().copied().collect();
        assert_eq!(server_set.len(), server.len(), "дубли на сервере");
        assert_eq!(ours.len(), CHATMOD_ALLOWED.len(), "дубли в прокси");
        let closed = BTreeSet::from(TRACKLY_ONLY);
        assert!(closed.is_subset(&server_set), "исключения нет на сервере");
        assert!(closed.is_disjoint(&ours), "исключение открыто в прокси");
        let expected: BTreeSet<&str> = server_set.difference(&closed).copied().collect();
        assert_eq!(ours, expected);
    }

    #[test]
    fn api_name_rejects_trackly_only_routes() {
        for n in TRACKLY_ONLY {
            assert!(!api_name_allowed(n), "{n} не должен проходить прокси");
        }
    }

    #[test]
    fn api_name_allows_every_other_server_chatmod_route() {
        let server = server_chatmod_routes();
        assert!(!server.is_empty());
        for n in server.into_iter().filter(|n| !TRACKLY_ONLY.contains(n)) {
            assert!(api_name_allowed(n), "{n} должен проходить прокси");
        }
    }

    /// Пропуск по точному имени, а не по префиксу `chatmod_`.
    #[test]
    fn api_name_rejects_other_chatmod_names() {
        for n in [
            "chatmod_unknown",
            "chatmod_",
            "chatmod_mode_set/..",
            "chatmod_mode_get_x",
            "CHATMOD_MODE_GET",
        ] {
            assert!(!api_name_allowed(n), "{n} не должен проходить прокси");
        }
        assert!(api_name_allowed("im_sync"), "контроль: im_ проходит");
    }

    /// Файлы сервера с маршрутами заявок.
    const SERVER_REQUESTS: [&str; 3] = [
        include_str!("../../trackly-app/src/http/requests.rs"),
        include_str!("../../trackly-app/src/http/repairs.rs"),
        include_str!("../../trackly-app/src/http/request_chat.rs"),
    ];

    /// Имена маршрутов файла без его тестов. Режем по пути, а не по `.route(`: часть
    /// вызовов записана в несколько строк.
    fn request_routes(src: &'static str) -> Vec<&'static str> {
        let code = src.split("#[cfg(test)]").next().unwrap_or(src);
        code.split("\"/api/v1/")
            .skip(1)
            .filter_map(|s| s.split('"').next())
            .collect()
    }

    /// Каждый маршрут заявок на сервере либо открыт, либо закрыт осознанно.
    #[test]
    fn requests_lists_match_server_routes() {
        let mut server: Vec<&str> = Vec::new();
        for src in SERVER_REQUESTS {
            let routes = request_routes(src);
            assert!(!routes.is_empty(), "разбор серверного файла вернул пусто");
            server.extend(routes);
        }
        let server_set: BTreeSet<&str> = server.iter().copied().collect();
        assert_eq!(server_set.len(), server.len(), "дубли на сервере");
        let open: BTreeSet<&str> = REQUESTS_ALLOWED.iter().copied().collect();
        let closed: BTreeSet<&str> = REQUESTS_CLOSED.iter().copied().collect();
        assert_eq!(open.len(), REQUESTS_ALLOWED.len(), "дубли в открытых");
        assert_eq!(closed.len(), REQUESTS_CLOSED.len(), "дубли в закрытых");
        assert!(open.is_disjoint(&closed), "маршрут и открыт, и закрыт");
        let ours: BTreeSet<&str> = open.union(&closed).copied().collect();
        assert_eq!(ours, server_set);
    }

    /// Пропуск по точному имени: ни закрытые, ни похожие имена не проходят.
    #[test]
    fn api_name_follows_requests_lists_exactly() {
        for n in REQUESTS_ALLOWED {
            assert!(api_name_allowed(n), "{n} должен проходить прокси");
            for bad in [
                format!("{n}_x"),
                format!("{n} "),
                format!("{n}/../requests_delete"),
                n.to_uppercase(),
            ] {
                assert!(!api_name_allowed(&bad), "{bad:?} не должен проходить");
            }
        }
        for n in REQUESTS_CLOSED.iter().copied().chain([
            "chatmod_requests_list",
            "request_ad_restore",
            "requests_feed_x",
            "Requests_feed",
            "requests_feed/../requests_delete",
            "request_",
            "requests_",
            "repairs_",
            "request_chat_",
        ]) {
            assert!(!api_name_allowed(n), "{n} не должен проходить прокси");
        }
    }

    const SERVER_AVATARS: &str = include_str!("../../trackly-app/src/http/avatars.rs");
    const SERVER_AVATAR_DTO: &str = include_str!("../../trackly-app/src/dto/avatar.rs");
    const SERVER_AVATAR_MEDIA: &str =
        include_str!("../../trackly-app/src/services/avatar_media.rs");

    /// Маршруты сервера = разрешённые через `link_api` плюс две загрузки.
    #[test]
    fn avatar_allowed_matches_server_routes() {
        let server: Vec<&str> = SERVER_AVATARS
            .split(".route(\"/api/v1/")
            .skip(1)
            .filter_map(|s| s.split('"').next())
            .filter(|n| n.starts_with("avatar_"))
            .collect();
        let server_set: BTreeSet<&str> = server.iter().copied().collect();
        assert_eq!(server_set.len(), server.len(), "дубли на сервере");
        let uploads = [AVATAR_UPLOAD_PATH, AVATAR_HEIC_PATH]
            .map(|p| p.strip_prefix("/api/v1/").expect("путь API"));
        let ours: BTreeSet<&str> = AVATAR_ALLOWED.iter().copied().chain(uploads).collect();
        assert_eq!(ours.len(), AVATAR_ALLOWED.len() + 2, "дубли в прокси");
        assert_eq!(ours, server_set);
        for n in uploads {
            assert!(!api_name_allowed(n), "{n} только через загрузку");
        }
        for n in AVATAR_ALLOWED {
            assert!(api_name_allowed(n), "{n}");
        }
    }

    #[test]
    fn avatar_params_and_limit_match_server() {
        let keys: Vec<&str> = SERVER_AVATAR_DTO
            .split_once("const KEYS: [&str; 7] = [")
            .and_then(|(_, rest)| rest.split_once("];"))
            .expect("не разобран массив KEYS")
            .0
            .split('"')
            .skip(1)
            .step_by(2)
            .collect();
        assert_eq!(keys, AVATAR_PARAMS);
        assert!(SERVER_AVATAR_MEDIA.contains("pub const AVATAR_MAX_BYTES: u64 = 20 * 1024 * 1024;"));
        assert_eq!(AVATAR_MAX_BYTES, 20 * 1024 * 1024);
    }

    #[test]
    fn avatar_params_are_strict() {
        const FULL: &str = "user_id=7&cx=0.5&cy=0.25&size=0.8&rotation=90&view_w=480&view_h=320";
        let ok = parse_avatar_params(FULL).expect("полный набор");
        assert_eq!(ok.len(), 7);
        assert_eq!(ok[0], ("user_id", "7".to_string()));
        assert_eq!(parse_avatar_params(""), Some(vec![]));
        for bad in [
            format!("{FULL}&extra=1"),
            format!("{FULL}&cx=0.5"),
            format!("{FULL}&"),
            format!("&{FULL}"),
            "cx".to_string(),
            "cx=".to_string(),
            "cx=NaN".to_string(),
            "cx=1e5".to_string(),
            "cx=-1".to_string(),
            "cx=+1".to_string(),
            "cx=1%26user_id=2".to_string(),
            "cx=1 ".to_string(),
            "CX=1".to_string(),
            "cx=1=2".to_string(),
            "cx=\u{0661}".to_string(),
            format!("cx={}", "1".repeat(25)),
        ] {
            assert!(parse_avatar_params(&bad).is_none(), "{bad:?}");
        }
        assert!(parse_avatar_params(&format!("cx={}", "1".repeat(24))).is_some());
    }

    const FIXTURE: &str = include_str!("../../../link-ui/scripts/fixtures/proxy-error-codes.json");

    fn raw(input: &Value) -> RawApiError {
        match input["kind"].as_str().unwrap() {
            "network" => RawApiError::Transport(HttpError::Network),
            "decode" => RawApiError::Transport(HttpError::Decode),
            "pin_mismatch" => RawApiError::Transport(HttpError::PinMismatch {
                expected: "a".into(),
                got: "b".into(),
            }),
            "status" => RawApiError::Status {
                status: input["status"].as_u64().unwrap() as u16,
                body: input
                    .get("body_code")
                    .map(|c| serde_json::json!({ "code": c })),
            },
            k => panic!("неизвестный вид входа: {k}"),
        }
    }

    #[test]
    fn proxy_codes_match_golden_fixture() {
        let rows: Vec<Value> = serde_json::from_str(FIXTURE).unwrap();
        for r in &rows {
            let got = ProxyError::from(raw(&r["input"])).code;
            assert_eq!(got, r["code"].as_str().unwrap(), "случай {}", r["case"]);
        }
        // Охрана от вакуумности: таблица обязана покрывать все варианты входа.
        let has = |k: &str| rows.iter().any(|r| r["input"]["kind"] == k);
        assert!(has("network") && has("decode") && has("pin_mismatch") && has("status"));
        for st in [401u64, 403, 500, 502, 503, 504] {
            assert!(
                rows.iter().any(|r| r["input"]["status"] == st),
                "нет статуса {st}"
            );
        }
        assert!(rows.iter().any(|r| r["input"]["body_code"].is_string()));
    }
}
