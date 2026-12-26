//! Прокси webview Link к `/api/v1/*` (CRIT-2): единственный путь UI к серверу.
//!
//! Закреплённый отпечаток (ADR 0002) проверяется только в Rust, поэтому fetch из webview
//! не используется. Модуль ничего не пишет в журнал: тела, пути и имена файлов не логируются.
//!
//! Прокси — только транспорт: права (администратор, режим расследования) решает сервер.
//! Модерация открыта точным списком [`CHATMOD_ALLOWED`], а не префиксом (D-25).

use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::http_client::{HttpError, LinkHttp, RawApiError};

/// Лимит времени загрузки файла (обычный запрос — 10 с).
pub const UPLOAD_TIMEOUT: Duration = Duration::from_secs(120);

/// Админские маршруты вложений, закрытые для Link.
pub const ADMIN_ATTACHMENTS: &[&str] = &[
    "attachments_set_limit",
    "attachments_report",
    "attachments_purge",
];

/// Маршруты модерации чата, открытые для Link (D-25).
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

/// Допустимо ли имя маршрута: `^[a-z0-9_]+$` и разрешённый префикс.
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
    if name.starts_with("attachments_") {
        return !ADMIN_ATTACHMENTS.contains(&name);
    }
    false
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

    /// Набор прокси совпадает с серверным поимённо (множествами, не числом).
    #[test]
    fn chatmod_allowed_matches_server_routes() {
        let server = server_chatmod_routes();
        assert!(!server.is_empty(), "разбор серверного файла вернул пусто");
        let server_set: BTreeSet<&str> = server.iter().copied().collect();
        let ours: BTreeSet<&str> = CHATMOD_ALLOWED.iter().copied().collect();
        assert_eq!(server_set.len(), server.len(), "дубли на сервере");
        assert_eq!(ours.len(), CHATMOD_ALLOWED.len(), "дубли в прокси");
        assert_eq!(ours, server_set);
    }

    #[test]
    fn api_name_allows_every_server_chatmod_route() {
        let server = server_chatmod_routes();
        assert!(!server.is_empty());
        for n in server {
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
