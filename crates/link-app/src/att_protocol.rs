//! Схема `trackly-att` в Link (LNK-01, CRIT-2): файл и миниатюра вложения берутся у сервера
//! по закреплённому каналу `LinkHttp` (GET /api/v1/attachments/{id}/file|thumb).
//!
//! URL: `trackly-att://localhost/<id>/file|thumb` (Windows: `http://trackly-att.localhost/...`);
//! используется только путь. Аватарки (фаза 55.3): `/avatar/<user_id>/<key>/<вид>`. Путь на диске из URI не берётся: из него извлекается лишь целый
//! id и разрешённый вид. Журнала с путями и именами файлов нет намеренно.

use std::path::Path;
use std::time::Duration;

use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use tauri::http::{header, Response, StatusCode};
use tauri::Manager;
use tokio::io::AsyncWriteExt;

use crate::http_client::{HttpError, LinkHttp};
use crate::runtime::Runtime;

/// Потолок файла, который сохраняется на диск: равен потолку видео на сервере
/// (`VIDEO_MAX_BYTES_CEILING`).
const MAX_FILE_BYTES: u64 = 500 * 1024 * 1024;
/// Потолок ответа без `Range`: он целиком лежит в памяти. Равен потолку обычных файлов на
/// сервере (`MAX_BYTES_CEILING`); видео проигрыватель берёт частями, а «Скачать» пишет сразу
/// на диск ([`save_to`]).
const MAX_WHOLE_BYTES: u64 = 100 * 1024 * 1024;
const TOTAL_TIMEOUT: Duration = Duration::from_secs(600);

/// Кусок по `Range` не больше этого (55.4 D-06): ответ схемы целиком лежит в памяти, а
/// проигрыватель просит `bytes=N-`, то есть всё до конца файла.
const MAX_RANGE_BYTES: u64 = 4 * 1024 * 1024;

/// Ограничить запрошенный диапазон, в том числе хвост `-N`. Несколько частей и кривые формы
/// идут как есть: сервер ответит отказом, а тело всё равно обрежет предел в [`fetch`].
pub fn clamp_range(range: &str) -> String {
    let parsed = range.trim().strip_prefix("bytes=").and_then(|spec| {
        let (from, to) = spec.split_once('-')?;
        if from.is_empty() {
            let tail = to.parse::<u64>().ok()?.min(MAX_RANGE_BYTES);
            return Some(format!("bytes=-{tail}"));
        }
        let from: u64 = from.parse().ok()?;
        let last = from.saturating_add(MAX_RANGE_BYTES - 1);
        let to = match to {
            "" => last,
            to => to.parse::<u64>().ok()?.min(last),
        };
        (to >= from).then(|| format!("bytes={from}-{to}"))
    });
    parsed.unwrap_or_else(|| range.to_string())
}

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

/// Потолок картинки аватарки.
const MAX_AVATAR_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarKind {
    Small,
    Large,
    Source,
}

impl AvatarKind {
    fn segment(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Large => "large",
            Self::Source => "source",
        }
    }
}

/// `/avatar/<user_id>/<key>/<small|large|source>` и ничего другого; правила те же, что на
/// сервере: id из цифр (до 18), ключ из 32 строчных hex.
pub fn parse_avatar_uri(path: &str) -> Option<(i64, &str, AvatarKind)> {
    let mut parts = path.strip_prefix("/avatar/")?.split('/');
    let (id, key, kind) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    if id.is_empty() || id.len() > 18 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if key.len() != 32 || !key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let kind = [AvatarKind::Small, AvatarKind::Large, AvatarKind::Source]
        .into_iter()
        .find(|k| k.segment() == kind)?;
    Some((id.parse().ok()?, key, kind))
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

/// Типы, которые схема отдаёт как есть (R-WR-02): то же, что сервер показывает inline
/// (фото и PDF). Всё прочее уходит как `application/octet-stream` вложением, поэтому
/// активное содержимое (HTML/SVG/скрипт) в webview не исполняется, даже если сервер
/// когда-то принял такой файл до появления проверки сигнатур.
pub const INLINE_MIMES: &[&str] = &[
    "image/jpeg",
    "image/png",
    "image/webp",
    "image/gif",
    "application/pdf",
    "video/mp4",
    "video/quicktime",
    "video/webm",
    "audio/mpeg",
    "audio/mp4",
    "audio/aac",
    "audio/wav",
    "audio/ogg",
    "audio/flac",
    "audio/webm",
];

/// Тип ответа: из белого списка или `application/octet-stream`. Параметры (`; charset=…`)
/// отбрасываются, сравнение без учёта регистра.
pub fn served_mime(mime: &str) -> &'static str {
    let base = mime.split(';').next().unwrap_or("").trim();
    INLINE_MIMES
        .iter()
        .find(|m| m.eq_ignore_ascii_case(base))
        .copied()
        .unwrap_or("application/octet-stream")
}

/// CSP документа из схемы (R-WR-02). `sandbox` лишает документ origin-а и скриптов.
/// PDF — исключение: WebView2/Chrome не рендерят PDF в песочнице (замер 41.3, гейт G15
/// check-attachments-block); для него защита — строгий тип и `nosniff`.
pub const SANDBOX_CSP: &str =
    "sandbox; default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'";

/// Origin-ы окна Link, которым разрешено читать ответы схемы через `fetch` (R-WR-02):
/// macOS/Linux (`tauri://localhost`), Windows (`http(s)://tauri.localhost`), dev-сервер.
pub const APP_ORIGINS: &[&str] = &[
    "tauri://localhost",
    "http://tauri.localhost",
    "https://tauri.localhost",
    "http://localhost:1421",
];

/// `Access-Control-Allow-Origin` только для origin-а приложения, иначе заголовка нет.
pub fn allowed_origin(origin: Option<&str>) -> Option<&'static str> {
    let o = origin?;
    APP_ORIGINS.iter().find(|a| **a == o).copied()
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

pub fn build_response(f: Fetched, thumb: bool, origin: Option<&str>) -> Response<Vec<u8>> {
    let mime = served_mime(safe_mime(&f.mime));
    let opaque = mime == "application/octet-stream";
    let disposition = if thumb && !opaque {
        "inline".to_string()
    } else {
        // Неизвестный тип никогда не показывается inline.
        content_disposition(f.name.as_deref().unwrap_or(""), f.inline && !opaque)
    };
    let cache = if thumb {
        "private, max-age=3600"
    } else {
        "private, no-store"
    };
    let status = StatusCode::from_u16(f.status).unwrap_or(StatusCode::OK);
    let mut b = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        .header("X-Content-Type-Options", "nosniff")
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, cache)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::VARY, "Origin");
    if mime != "application/pdf" {
        b = b.header(header::CONTENT_SECURITY_POLICY, SANDBOX_CSP);
    }
    if let Some(o) = allowed_origin(origin) {
        b = b.header(header::ACCESS_CONTROL_ALLOW_ORIGIN, o);
    }
    if let Some(cr) = &f.content_range {
        if cr.bytes().all(|c| {
            c.is_ascii_digit() || matches!(c, b' ' | b'-' | b'/' | b'*') || c.is_ascii_alphabetic()
        }) {
            b = b.header(header::CONTENT_RANGE, cr.as_str());
        }
    }
    b.body(f.bytes)
        .unwrap_or_else(|_| status_response(StatusCode::INTERNAL_SERVER_ERROR, origin))
}

/// Пустой ответ (текст ошибки в webview не попадает). ACAO — только origin-у приложения,
/// чтобы `fetch` из окна Link различал 404 и сетевой сбой.
pub fn status_response(status: StatusCode, origin: Option<&str>) -> Response<Vec<u8>> {
    let mut b = Response::builder()
        .status(status)
        .header("X-Content-Type-Options", "nosniff")
        .header(header::CONTENT_SECURITY_POLICY, SANDBOX_CSP)
        .header(header::VARY, "Origin");
    if let Some(o) = allowed_origin(origin) {
        b = b.header(header::ACCESS_CONTROL_ALLOW_ORIGIN, o);
    }
    b.body(Vec::new()).expect("static response")
}

/// Ошибка канала -> статус: 404 -> 404, 403/401 -> 403, прочее -> 500.
pub fn error_response(e: &HttpError, origin: Option<&str>) -> Response<Vec<u8>> {
    let status = match e {
        HttpError::Api { status: 404, .. } => StatusCode::NOT_FOUND,
        HttpError::Api {
            status: 401 | 403, ..
        } => StatusCode::FORBIDDEN,
        HttpError::Api { status: 416, .. } => StatusCode::RANGE_NOT_SATISFIABLE,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    status_response(status, origin)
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
    let range = range.map(clamp_range);
    let mut resp = http
        .get_stream_range(&path, TOTAL_TIMEOUT, range.as_deref())
        .await?;
    let h = resp.headers();
    let text = |n: header::HeaderName| h.get(n).and_then(|v| v.to_str().ok()).map(str::to_owned);
    let mime = text(header::CONTENT_TYPE).unwrap_or_default();
    let content_range = text(header::CONTENT_RANGE);
    let (name, inline) = text(header::CONTENT_DISPOSITION)
        .map(|v| parse_server_disposition(&v))
        .unwrap_or((None, false));
    let status = resp.status().as_u16();
    let bytes = match status {
        // Тело отказа не нужно; размер файла проигрыватель берёт из `Content-Range`.
        416 => Vec::new(),
        206 => read_capped(&mut resp, MAX_RANGE_BYTES).await?,
        _ => read_capped(&mut resp, MAX_WHOLE_BYTES).await?,
    };
    Ok(Fetched {
        status,
        mime,
        content_range,
        name,
        inline,
        bytes,
    })
}

/// Тело по частям с обрывом на пределе: заявленной длине сервера не верим.
async fn read_capped(resp: &mut reqwest::Response, max: u64) -> Result<Vec<u8>, HttpError> {
    let declared = resp.content_length().unwrap_or(0);
    if declared > max {
        return Err(HttpError::Decode);
    }
    let mut bytes = Vec::with_capacity(declared as usize);
    while let Some(chunk) = resp.chunk().await.map_err(|_| HttpError::Network)? {
        if (bytes.len() + chunk.len()) as u64 > max {
            return Err(HttpError::Decode);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// Файл вложения сразу на диск, мимо памяти: сначала во временный файл рядом, затем
/// переименование. При сбое временный файл убирается, а прежний файл с этим именем цел.
pub async fn save_to(http: &LinkHttp, id: i64, dest: &Path) -> Result<(), HttpError> {
    let path = format!("/api/v1/attachments/{id}/file");
    let mut resp = http.get_stream_range(&path, TOTAL_TIMEOUT, None).await?;
    // Имя своё и короткое: к длинному имени файла суффикс уже не поместился бы.
    let part = dest.with_file_name(format!("trackly-{}.part", uuid::Uuid::new_v4().simple()));
    let disk = |_: std::io::Error| HttpError::Decode;
    let written = async {
        let mut file = tokio::fs::File::create_new(&part).await.map_err(disk)?;
        let mut total = 0u64;
        while let Some(chunk) = resp.chunk().await.map_err(|_| HttpError::Network)? {
            total += chunk.len() as u64;
            if total > MAX_FILE_BYTES {
                return Err(HttpError::Decode);
            }
            file.write_all(&chunk).await.map_err(disk)?;
        }
        // Запись tokio идёт в фоне, и ошибку последней («нет места») отдаёт только flush: без него
        // обрезанный файл заменил бы прежний, а человек увидел бы успех.
        file.flush().await.map_err(disk)?;
        file.sync_all().await.map_err(disk)?;
        drop(file);
        tokio::fs::rename(&part, dest).await.map_err(disk)
    }
    .await;
    if written.is_err() {
        let _ = tokio::fs::remove_file(&part).await;
    }
    written
}

/// Картинка аватарки у сервера. Тело читается по частям и обрывается на пределе;
/// всё, кроме `200 image/jpeg`, — сбой: чужое содержимое в webview не попадает.
async fn fetch_avatar(
    http: &LinkHttp,
    user_id: i64,
    key: &str,
    kind: AvatarKind,
) -> Result<Vec<u8>, HttpError> {
    let path = format!("/api/v1/avatars/{user_id}/{key}/{}", kind.segment());
    let mut resp = http.get_stream_range(&path, TOTAL_TIMEOUT, None).await?;
    let mime = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let jpeg = mime
        .split(';')
        .next()
        .is_some_and(|m| m.trim().eq_ignore_ascii_case("image/jpeg"));
    if resp.status().as_u16() != 200 || !jpeg {
        return Err(HttpError::Decode);
    }
    read_capped(&mut resp, MAX_AVATAR_BYTES).await
}

/// Ответ webview. Ключ в адресе меняется с каждым фото, поэтому копии кэшируются навсегда;
/// исходник и отказы не кэшируются.
fn build_avatar_response(
    kind: AvatarKind,
    fetched: Result<Vec<u8>, HttpError>,
    origin: Option<&str>,
) -> Response<Vec<u8>> {
    let bytes = match fetched {
        Ok(bytes) => bytes,
        Err(e) => return no_store(error_response(&e, origin)),
    };
    let cache = match kind {
        AvatarKind::Small | AvatarKind::Large => "private, max-age=31536000, immutable",
        AvatarKind::Source => "private, no-store",
    };
    // nosniff, CSP, Vary и ACAO общие с пустым ответом.
    let mut res = status_response(StatusCode::OK, origin);
    for (name, value) in [
        (header::CONTENT_TYPE, "image/jpeg"),
        (header::CONTENT_DISPOSITION, "inline"),
        (header::CACHE_CONTROL, cache),
    ] {
        res.headers_mut()
            .insert(name, header::HeaderValue::from_static(value));
    }
    *res.body_mut() = bytes;
    res
}

/// Запрос аватарки целиком: сервер, проверка, ответ. Отдельно от [`serve`], чтобы проверять
/// без webview.
pub async fn serve_avatar(
    http: &LinkHttp,
    (user_id, key, kind): (i64, &str, AvatarKind),
    origin: Option<&str>,
) -> Response<Vec<u8>> {
    build_avatar_response(kind, fetch_avatar(http, user_id, key, kind).await, origin)
}

fn no_store(mut res: Response<Vec<u8>>) -> Response<Vec<u8>> {
    res.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    res
}

async fn serve(
    app: &tauri::AppHandle,
    path: &str,
    range: Option<String>,
    origin: Option<String>,
) -> Response<Vec<u8>> {
    let origin = origin.as_deref();
    if let Some(avatar) = parse_avatar_uri(path) {
        let Some(session) = app.state::<Runtime>().session().await else {
            return no_store(status_response(StatusCode::FORBIDDEN, origin));
        };
        return serve_avatar(&session.http, avatar, origin).await;
    }
    let Ok((id, kind)) = parse_uri(path) else {
        return no_store(status_response(StatusCode::NOT_FOUND, origin));
    };
    let rt = app.state::<Runtime>();
    let Some(session) = rt.session().await else {
        return status_response(StatusCode::FORBIDDEN, origin);
    };
    match fetch(&session.http, id, kind, range.as_deref()).await {
        Ok(f) => build_response(f, kind == Kind::Thumb, origin),
        Err(e) => error_response(&e, origin),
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
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    tauri::async_runtime::spawn(async move {
        responder.respond(serve(&app, &path, range, origin).await);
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
    fn range_is_capped() {
        let cap = MAX_RANGE_BYTES;
        assert_eq!(clamp_range("bytes=0-"), format!("bytes=0-{}", cap - 1));
        assert_eq!(clamp_range("bytes=7-"), format!("bytes=7-{}", cap + 6));
        assert_eq!(clamp_range("bytes=0-0"), "bytes=0-0");
        assert_eq!(
            clamp_range("bytes=0-999999999"),
            format!("bytes=0-{}", cap - 1)
        );
        for same in ["bytes=-500", "bytes=0-1,5-6", "bytes=9-3", "мусор"] {
            assert_eq!(clamp_range(same), same);
        }
    }

    #[test]
    fn media_is_served_with_its_own_type() {
        for m in [
            "video/mp4",
            "video/quicktime",
            "video/webm",
            "audio/mpeg",
            "audio/ogg",
        ] {
            let r = build_response(fetched(m, "запись", true), false, None);
            assert_eq!(r.headers()[header::CONTENT_TYPE], m);
            assert_eq!(r.headers()[header::ACCEPT_RANGES], "bytes");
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

    const KEY: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn parse_avatar_uri_is_strict() {
        for kind in [AvatarKind::Small, AvatarKind::Large, AvatarKind::Source] {
            let path = format!("/avatar/12/{KEY}/{}", kind.segment());
            assert_eq!(parse_avatar_uri(&path), Some((12, KEY, kind)));
            assert!(parse_uri(&path).is_err(), "вложения аватарку не разбирают");
        }
        // Вложения идут прежним путём.
        assert_eq!(parse_avatar_uri("/12/thumb"), None);
        assert_eq!(parse_uri("/12/thumb"), Ok((12, Kind::Thumb)));
        for bad in [
            "/avatar/1/../x/small".to_string(),
            format!("/avatar/../{KEY}/small"),
            format!("/avatar/-1/{KEY}/small"),
            format!("/avatar//{KEY}/small"),
            format!("/avatar/1234567890123456789/{KEY}/small"),
            format!("/avatar/1/{}/small", &KEY[1..]),
            format!("/avatar/1/{KEY}0/small"),
            format!("/avatar/1/{}/small", KEY.to_uppercase()),
            format!("/avatar/1/{}g/small", &KEY[1..]),
            format!("/avatar/1/{KEY}/small/"),
            format!("/avatar/1/{KEY}/small/x"),
            format!("/avatar/1/{KEY}"),
            format!("/avatar/1/{KEY}/file"),
            format!("/avatar/1/{KEY}/Small"),
            format!("/avatar/1/{KEY}%2Fsmall"),
            format!("/avatar/1%2F{KEY}/small"),
            format!("/x/avatar/1/{KEY}/small"),
            "/avatar".to_string(),
        ] {
            assert_eq!(parse_avatar_uri(&bad), None, "must reject {bad:?}");
            assert!(parse_uri(&bad).is_err(), "must reject {bad:?}");
        }
    }

    #[test]
    fn avatar_headers_by_kind() {
        let app = APP_ORIGINS[0];
        for (kind, cache) in [
            (AvatarKind::Small, "private, max-age=31536000, immutable"),
            (AvatarKind::Large, "private, max-age=31536000, immutable"),
            (AvatarKind::Source, "private, no-store"),
        ] {
            let r = build_avatar_response(kind, Ok(vec![1, 2]), Some(app));
            assert_eq!(r.status(), StatusCode::OK);
            let h = r.headers();
            assert_eq!(h[header::CONTENT_TYPE], "image/jpeg");
            assert_eq!(h["X-Content-Type-Options"], "nosniff");
            assert_eq!(h[header::CONTENT_SECURITY_POLICY], SANDBOX_CSP);
            assert_eq!(h[header::VARY], "Origin");
            assert_eq!(h[header::CACHE_CONTROL], cache);
            assert_eq!(h[header::ACCESS_CONTROL_ALLOW_ORIGIN], app);
            assert!(h.get(header::ACCEPT_RANGES).is_none());
            assert_eq!(r.body(), &vec![1, 2]);
            for o in [None, Some("null"), Some("http://evil.example")] {
                let r = build_avatar_response(kind, Ok(vec![1]), o);
                assert!(r
                    .headers()
                    .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                    .is_none());
            }
        }
    }

    #[test]
    fn avatar_errors_are_empty_and_not_cached() {
        let api = |status| HttpError::Api {
            status,
            code: None,
            message: None,
        };
        for (e, status) in [
            (api(403), StatusCode::FORBIDDEN),
            (api(404), StatusCode::NOT_FOUND),
            (HttpError::Decode, StatusCode::INTERNAL_SERVER_ERROR),
            (HttpError::Network, StatusCode::INTERNAL_SERVER_ERROR),
        ] {
            let r = build_avatar_response(AvatarKind::Small, Err(e), None);
            assert_eq!(r.status(), status);
            assert_eq!(r.headers()[header::CACHE_CONTROL], "no-store");
            assert!(r.body().is_empty());
        }
    }

    #[test]
    fn response_headers_are_safe() {
        let r = build_response(fetched("image/png", "Фото.png", true), false, None);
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
        let r = build_response(fetched("application/zip", "a.zip", false), false, None);
        let cd = r.headers()[header::CONTENT_DISPOSITION].to_str().unwrap();
        assert!(cd.starts_with("attachment;"), "{cd}");
        let t = build_response(fetched("image/jpeg", "a.jpg", false), true, None);
        assert!(t.headers()[header::CACHE_CONTROL]
            .to_str()
            .unwrap()
            .contains("max-age=3600"));
    }

    #[test]
    fn hostile_mime_falls_back() {
        let r = build_response(
            fetched("text/html\r\nSet-Cookie: x=1", "a", false),
            false,
            None,
        );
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
        let mut f = fetched("application/pdf", "v.pdf", true);
        f.status = 206;
        f.content_range = Some("bytes 0-2/10".into());
        let r = build_response(f, false, None);
        assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(r.headers()[header::CONTENT_RANGE], "bytes 0-2/10");
    }

    #[test]
    fn channel_errors_map_to_empty_statuses() {
        let nf = error_response(
            &HttpError::Api {
                status: 404,
                code: None,
                message: None,
            },
            None,
        );
        assert_eq!(nf.status(), StatusCode::NOT_FOUND);
        assert!(nf.body().is_empty());
        let fb = error_response(
            &HttpError::Api {
                status: 403,
                code: None,
                message: None,
            },
            None,
        );
        assert_eq!(fb.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            error_response(&HttpError::Server(500), None).status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            error_response(&HttpError::Network, None).status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[test]
    fn active_content_is_never_served_inline() {
        for mime in [
            "text/html",
            "image/svg+xml",
            "application/xhtml+xml",
            "text/javascript",
            "text/plain",
            "application/zip",
            "",
        ] {
            let r = build_response(fetched(mime, "a.html", true), false, None);
            assert_eq!(
                r.headers()[header::CONTENT_TYPE],
                "application/octet-stream",
                "{mime}"
            );
            let cd = r.headers()[header::CONTENT_DISPOSITION].to_str().unwrap();
            assert!(cd.starts_with("attachment;"), "{mime}: {cd}");
            assert_eq!(r.headers()[header::CONTENT_SECURITY_POLICY], SANDBOX_CSP);
            // миниатюра неизвестного типа тоже не inline
            let t = build_response(fetched(mime, "a", true), true, None);
            let cd = t.headers()[header::CONTENT_DISPOSITION].to_str().unwrap();
            assert!(cd.starts_with("attachment;"), "thumb {mime}: {cd}");
        }
        assert_eq!(served_mime("IMAGE/PNG; charset=x"), "image/png");
    }

    #[test]
    fn sandbox_csp_everywhere_except_pdf() {
        let img = build_response(fetched("image/png", "a.png", true), false, None);
        assert!(img.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .starts_with("sandbox"));
        let pdf = build_response(fetched("application/pdf", "a.pdf", true), false, None);
        assert_eq!(pdf.headers()[header::CONTENT_TYPE], "application/pdf");
        assert!(pdf.headers().get(header::CONTENT_SECURITY_POLICY).is_none());
        let st = status_response(StatusCode::NOT_FOUND, None);
        assert_eq!(st.headers()[header::CONTENT_SECURITY_POLICY], SANDBOX_CSP);
    }

    #[test]
    fn cors_only_for_app_origin() {
        let f = || fetched("image/png", "a.png", true);
        for o in APP_ORIGINS {
            let r = build_response(f(), false, Some(o));
            assert_eq!(r.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN], *o);
            let e = status_response(StatusCode::NOT_FOUND, Some(o));
            assert_eq!(e.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN], *o);
        }
        for o in [None, Some("null"), Some("http://evil.example"), Some("*")] {
            let r = build_response(f(), false, o);
            assert!(
                r.headers()
                    .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                    .is_none(),
                "{o:?}"
            );
            let e = status_response(StatusCode::NOT_FOUND, o);
            assert!(e
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .is_none());
        }
    }
}
