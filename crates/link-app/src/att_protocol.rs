//! Схема `trackly-att` в Link (LNK-01, CRIT-2): файл и миниатюра вложения берутся у сервера
//! по закреплённому каналу `LinkHttp` (GET /api/v1/attachments/{id}/file|thumb).
//!
//! URL: `trackly-att://localhost/<id>/file|thumb` (Windows: `http://trackly-att.localhost/...`);
//! используется только путь. Путь на диске из URI не берётся: из него извлекается лишь целый
//! id и разрешённый вид. Журнала с путями и именами файлов нет намеренно.

use std::time::Duration;

use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use tauri::http::{header, Response, StatusCode};
use tauri::Manager;

use crate::http_client::{HttpError, LinkHttp};
use crate::runtime::Runtime;

/// Потолок размера ответа, отдаваемого через схему.
const MAX_SERVE_BYTES: u64 = 100 * 1024 * 1024;
const TOTAL_TIMEOUT: Duration = Duration::from_secs(120);

const FILENAME_STAR: &AsciiSet = &NON_ALPHANUMERIC.remove(b'.').remove(b'-').remove(b'_');

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Thumb,
}

/// Строгий разбор: `/<цифры>/file` или `/<цифры>/thumb` и ничего больше.
#[allow(clippy::result_unit_err)] // любой кривой путь — просто «не найдено»
pub fn parse_uri(path: &str) -> Result<(i64, Kind), ()> {
    let rest = path.strip_prefix('/').ok_or(())?;
    let mut parts = rest.split('/');
    let id_s = parts.next().ok_or(())?;
    let kind_s = parts.next().ok_or(())?;
    if parts.next().is_some() {
        return Err(());
    }
    if id_s.is_empty() || id_s.len() > 18 || !id_s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(());
    }
    let id: i64 = id_s.parse().map_err(|_| ())?;
    let kind = match kind_s {
        "file" => Kind::File,
        "thumb" => Kind::Thumb,
        _ => return Err(()),
    };
    Ok((id, kind))
}

/// `Content-Disposition`, безопасный к инъекции заголовка, с `filename*` по RFC 5987.
pub fn content_disposition(name: &str, inline: bool) -> String {
    let fallback: String = name
        .chars()
        .filter(|c| !matches!(c, '\r' | '\n' | '"' | '\\' | ';'))
        .map(|c| {
            if c.is_ascii() && !c.is_control() {
                c
            } else {
                '_'
            }
        })
        .collect();
    let fallback = if fallback.is_empty() {
        "file".to_string()
    } else {
        fallback
    };
    let star: String = utf8_percent_encode(name, FILENAME_STAR).to_string();
    format!(
        "{}; filename=\"{}\"; filename*=UTF-8''{}",
        if inline { "inline" } else { "attachment" },
        fallback,
        star
    )
}

/// Безопасное значение Content-Type: консервативный набор символов.
pub fn safe_mime(mime: &str) -> &str {
    if !mime.is_empty()
        && mime
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'+' | b'-'))
    {
        mime
    } else {
        "application/octet-stream"
    }
}

/// Данные, снятые с ответа сервера.
pub struct Fetched {
    pub status: u16,
    pub mime: String,
    pub content_range: Option<String>,
    /// Имя файла из серверного Content-Disposition (разобранное), если есть.
    pub name: Option<String>,
    pub inline: bool,
    pub bytes: Vec<u8>,
}

/// Выделить имя и inline/attachment из серверного Content-Disposition.
fn parse_server_disposition(v: &str) -> (Option<String>, bool) {
    let inline = v.trim_start().to_ascii_lowercase().starts_with("inline");
    let name = v.split("filename*=UTF-8''").nth(1).map(|s| {
        let enc = s.split(';').next().unwrap_or("").trim();
        percent_encoding::percent_decode_str(enc)
            .decode_utf8_lossy()
            .into_owned()
    });
    (name, inline)
}

pub fn build_response(f: &Fetched, thumb: bool) -> Response<Vec<u8>> {
    let disposition = if thumb {
        "inline".to_string()
    } else {
        content_disposition(f.name.as_deref().unwrap_or(""), f.inline)
    };
    let cache = if thumb {
        "private, max-age=3600"
    } else {
        "private, no-store"
    };
    let status = StatusCode::from_u16(f.status).unwrap_or(StatusCode::OK);
    let mut b = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, safe_mime(&f.mime))
        .header("X-Content-Type-Options", "nosniff")
        .header("Access-Control-Allow-Origin", "*")
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, cache)
        .header(header::ACCEPT_RANGES, "bytes");
    if let Some(cr) = &f.content_range {
        if cr.bytes().all(|c| {
            c.is_ascii_digit() || matches!(c, b' ' | b'-' | b'/' | b'*') || c.is_ascii_alphabetic()
        }) {
            b = b.header(header::CONTENT_RANGE, cr.as_str());
        }
    }
    b.body(f.bytes.clone())
        .unwrap_or_else(|_| status_response(StatusCode::INTERNAL_SERVER_ERROR))
}

/// Пустой ответ (текст ошибки в webview не попадает).
pub fn status_response(status: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header("X-Content-Type-Options", "nosniff")
        .header("Access-Control-Allow-Origin", "*")
        .body(Vec::new())
        .expect("static response")
}

/// Ошибка канала -> статус: 404 -> 404, 403/401 -> 403, прочее -> 500.
pub fn error_response(e: &HttpError) -> Response<Vec<u8>> {
    let status = match e {
        HttpError::Api { status: 404, .. } => StatusCode::NOT_FOUND,
        HttpError::Api {
            status: 401 | 403, ..
        } => StatusCode::FORBIDDEN,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    status_response(status)
}

/// Получить файл или миниатюру у сервера; `range` пробрасывается как есть.
pub async fn fetch(
    http: &LinkHttp,
    id: i64,
    kind: Kind,
    range: Option<&str>,
) -> Result<Fetched, HttpError> {
    let k = match kind {
        Kind::File => "file",
        Kind::Thumb => "thumb",
    };
    let path = format!("/api/v1/attachments/{id}/{k}");
    let resp = http.get_stream_range(&path, TOTAL_TIMEOUT, range).await?;
    if resp.content_length().is_some_and(|n| n > MAX_SERVE_BYTES) {
        return Err(HttpError::Decode);
    }
    let h = resp.headers();
    let text = |n: header::HeaderName| h.get(n).and_then(|v| v.to_str().ok()).map(str::to_owned);
    let mime = text(header::CONTENT_TYPE).unwrap_or_default();
    let content_range = text(header::CONTENT_RANGE);
    let (name, inline) = text(header::CONTENT_DISPOSITION)
        .map(|v| parse_server_disposition(&v))
        .unwrap_or((None, false));
    let status = resp.status().as_u16();
    let bytes = resp.bytes().await.map_err(|_| HttpError::Network)?;
    if bytes.len() as u64 > MAX_SERVE_BYTES {
        return Err(HttpError::Decode);
    }
    Ok(Fetched {
        status,
        mime,
        content_range,
        name,
        inline,
        bytes: bytes.to_vec(),
    })
}

async fn serve(app: &tauri::AppHandle, path: &str, range: Option<String>) -> Response<Vec<u8>> {
    let Ok((id, kind)) = parse_uri(path) else {
        return status_response(StatusCode::NOT_FOUND);
    };
    let rt = app.state::<Runtime>();
    let Some(session) = rt.session().await else {
        return status_response(StatusCode::FORBIDDEN);
    };
    match fetch(&session.http, id, kind, range.as_deref()).await {
        Ok(f) => build_response(&f, kind == Kind::Thumb),
        Err(e) => error_response(&e),
    }
}

/// Точка входа, регистрируется в `main.rs`.
pub fn handle(
    app: tauri::AppHandle,
    request: tauri::http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    let path = request.uri().path().to_string();
    let range = request
        .headers()
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    tauri::async_runtime::spawn(async move {
        responder.respond(serve(&app, &path, range).await);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fetched(mime: &str, name: &str, inline: bool) -> Fetched {
        Fetched {
            status: 200,
            mime: mime.to_string(),
            content_range: None,
            name: Some(name.to_string()),
            inline,
            bytes: vec![1, 2, 3],
        }
    }

    #[test]
    fn parse_uri_accepts_only_id_and_kind() {
        assert!(matches!(parse_uri("/12/thumb"), Ok((12, Kind::Thumb))));
        assert!(matches!(parse_uri("/12/file"), Ok((12, Kind::File))));
        for bad in [
            "/x/file",
            "/12/other",
            "/12",
            "/../12/file",
            "",
            "/12/file/",
            "/12/file/x",
            "//file",
            "/-1/file",
            "/12%2F../file",
            "/99999999999999999999/file",
        ] {
            assert!(parse_uri(bad).is_err(), "must reject {bad:?}");
        }
    }

    #[test]
    fn response_headers_are_safe() {
        let r = build_response(&fetched("image/png", "Фото.png", true), false);
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()[header::CONTENT_TYPE], "image/png");
        assert_eq!(r.headers()["X-Content-Type-Options"], "nosniff");
        assert_eq!(r.headers()[header::CACHE_CONTROL], "private, no-store");
        let cd = r.headers()[header::CONTENT_DISPOSITION].to_str().unwrap();
        assert!(cd.starts_with("inline;"), "{cd}");
        assert!(cd.contains("filename*=UTF-8''"), "{cd}");
        assert_eq!(r.body(), &vec![1, 2, 3]);
    }

    #[test]
    fn non_inline_is_attachment_and_thumb_is_cacheable() {
        let r = build_response(&fetched("application/zip", "a.zip", false), false);
        let cd = r.headers()[header::CONTENT_DISPOSITION].to_str().unwrap();
        assert!(cd.starts_with("attachment;"), "{cd}");
        let t = build_response(&fetched("image/jpeg", "a.jpg", false), true);
        assert!(t.headers()[header::CACHE_CONTROL]
            .to_str()
            .unwrap()
            .contains("max-age=3600"));
    }

    #[test]
    fn hostile_mime_falls_back() {
        let r = build_response(&fetched("text/html\r\nSet-Cookie: x=1", "a", false), false);
        assert_eq!(
            r.headers()[header::CONTENT_TYPE],
            "application/octet-stream"
        );
    }

    #[test]
    fn content_disposition_strips_injection_chars() {
        let cd = content_disposition("a\r\nX: y\"\\b;.pdf", false);
        assert!(!cd.contains('\r') && !cd.contains('\n'), "{cd:?}");
        let fallback = cd
            .split("filename=\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        assert!(!fallback.contains('\\') && !fallback.contains(';'), "{cd}");
        assert!(cd.contains("filename*=UTF-8''"));
        assert!(content_disposition("", true).contains("filename=\"file\""));
    }

    #[test]
    fn range_status_is_passed_through() {
        let mut f = fetched("video/mp4", "v.mp4", true);
        f.status = 206;
        f.content_range = Some("bytes 0-2/10".into());
        let r = build_response(&f, false);
        assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(r.headers()[header::CONTENT_RANGE], "bytes 0-2/10");
    }

    #[test]
    fn channel_errors_map_to_empty_statuses() {
        let nf = error_response(&HttpError::Api {
            status: 404,
            code: None,
            message: None,
        });
        assert_eq!(nf.status(), StatusCode::NOT_FOUND);
        assert!(nf.body().is_empty());
        let fb = error_response(&HttpError::Api {
            status: 403,
            code: None,
            message: None,
        });
        assert_eq!(fb.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            error_response(&HttpError::Server(500)).status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            error_response(&HttpError::Network).status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }
}
