//! Прокси webview Link к `/api/v1/*` (CRIT-2): единственный путь UI к серверу.
//!
//! Закреплённый отпечаток (ADR 0002) проверяется только в Rust, поэтому fetch из webview
//! не используется. Модуль ничего не пишет в журнал: тела, пути и имена файлов не логируются.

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

impl From<RawApiError> for ProxyError {
    fn from(e: RawApiError) -> Self {
        match e {
            RawApiError::Transport(HttpError::PinMismatch { .. }) => {
                Self::new("PIN_MISMATCH", "Отпечаток сервера не совпал с закреплённым")
            }
            RawApiError::Transport(HttpError::Decode) => {
                Self::new("DECODE", "Не удалось разобрать ответ сервера")
            }
            RawApiError::Transport(_) => Self::new("NETWORK", "Нет связи с сервером"),
            RawApiError::Status { status, body } => {
                let field = |k: &str| {
                    body.as_ref()
                        .and_then(|b| b.get(k))
                        .and_then(|v| v.as_str())
                        .map(str::to_owned)
                };
                let details = body.as_ref().and_then(|b| b.get("details")).cloned();
                let (code, msg) = match status {
                    401 => ("UNAUTHORIZED", "Требуется вход"),
                    403 => ("FORBIDDEN", "Недостаточно прав"),
                    _ => ("SERVER_ERROR", "Ошибка сервера"),
                };
                let code = if status == 401 || status == 403 {
                    code.to_string()
                } else {
                    field("code").unwrap_or_else(|| code.to_string())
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
