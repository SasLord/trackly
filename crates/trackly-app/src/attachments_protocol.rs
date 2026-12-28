//! `trackly-att` URI scheme — desktop file/thumbnail serving (Phase 41.3 Plan 10).
//!
//! URL shape: `trackly-att://localhost/<id>/file` or `/<id>/thumb`
//! (Windows webview: `http://trackly-att.localhost/...`; only the path is used).
//! Avatars (Phase 55.3): `/avatar/<user_id>/<key>/<small|large|source>`.
//!
//! The handler calls `AttachmentService::open_for_read` with the identity from
//! `resolve_tauri_identity` — the same single access check the HTTP route uses
//! (D-04). The disk path is never taken from the URI: the URI yields only an
//! integer id and a whitelisted kind; the path is derived from the DB hash.

use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use tauri::http::{header, Response, StatusCode};

use crate::context::AppCtx;
use crate::services::attachment_service::{OpenedAttachment, ReadKind};
use crate::services::avatar_store::{valid_key, AvatarKind};
use crate::services::im_moderation_service::{ModKey, Touch};
use crate::tauri_cmds::users::resolve_tauri_identity;
use trackly_core::auth::{Identity, Role};
use trackly_core::error::AppError;

/// Upper bound of a file served whole through the scheme.
const MAX_SERVE_BYTES: u64 = trackly_core::domain::attachments::VIDEO_MAX_BYTES_CEILING;

/// One `Range` answer never holds more than this in memory (55.4 D-06): the
/// player asks for the next part itself.
const MAX_RANGE_BYTES: u64 = 4 * 1024 * 1024;

/// Part of a file requested by a `Range` header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeAsk {
    /// No usable header: the whole file.
    Whole,
    /// Inclusive bounds, at most `MAX_RANGE_BYTES` long.
    Part(u64, u64),
    Unsatisfiable,
}

/// Single-range `bytes=` parser. Several ranges or a malformed header mean the
/// whole file, as RFC 9110 allows.
pub fn parse_range(header: Option<&str>, size: u64) -> RangeAsk {
    let Some(spec) = header.and_then(|h| h.trim().strip_prefix("bytes=")) else {
        return RangeAsk::Whole;
    };
    let Some((from, to)) = spec.split_once('-') else {
        return RangeAsk::Whole;
    };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !digits(from) || !digits(to) || (from.is_empty() && to.is_empty()) {
        return RangeAsk::Whole;
    }
    // Overflowing numbers are simply past the end.
    let num = |s: &str| s.parse::<u64>().unwrap_or(u64::MAX);
    let (start, end) = if from.is_empty() {
        let tail = num(to);
        if tail == 0 {
            return RangeAsk::Unsatisfiable;
        }
        (size.saturating_sub(tail), size.saturating_sub(1))
    } else {
        let end = if to.is_empty() { u64::MAX } else { num(to) };
        if end < num(from) {
            return RangeAsk::Whole;
        }
        (num(from), end)
    };
    if start >= size {
        return RangeAsk::Unsatisfiable;
    }
    RangeAsk::Part(
        start,
        end.min(size - 1)
            .min(start.saturating_add(MAX_RANGE_BYTES - 1)),
    )
}

const FILENAME_STAR: &AsciiSet = &NON_ALPHANUMERIC.remove(b'.').remove(b'-').remove(b'_');

/// Strict parser: `/<digits>/file` or `/<digits>/thumb` and nothing else.
#[allow(clippy::result_unit_err)] // any malformed path is simply "not found"
pub fn parse_uri(path: &str) -> Result<(i64, ReadKind), ()> {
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
        "file" => ReadKind::File,
        "thumb" => ReadKind::Thumb,
        _ => return Err(()),
    };
    Ok((id, kind))
}

/// Три сегмента адреса аватарки, общие для HTTP и `trackly-att`: id только из
/// цифр (до 18), ключ из 32 строчных hex, вид из трёх. Всё прочее — «не найдено».
pub fn parse_avatar_segments(id: &str, key: &str, kind: &str) -> Option<(i64, AvatarKind)> {
    if id.is_empty() || id.len() > 18 || !id.bytes().all(|b| b.is_ascii_digit()) || !valid_key(key)
    {
        return None;
    }
    Some((id.parse().ok()?, AvatarKind::from_url(kind)?))
}

/// `/avatar/<user_id>/<key>/<kind>` и ничего другого.
pub fn parse_avatar_uri(path: &str) -> Option<(i64, &str, AvatarKind)> {
    let mut parts = path.strip_prefix("/avatar/")?.split('/');
    let (id, key, kind) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let (id, kind) = parse_avatar_segments(id, key, kind)?;
    Some((id, key, kind))
}

/// Заголовки картинки в обоих транспортах. Ключ в адресе меняется с каждым фото,
/// поэтому копии кэшируются навсегда; исходник виден не всем и не кэшируется.
pub fn avatar_headers(kind: AvatarKind) -> [(header::HeaderName, &'static str); 4] {
    let cache = match kind {
        AvatarKind::Small | AvatarKind::Large => "private, max-age=31536000, immutable",
        AvatarKind::Source => "private, no-store",
    };
    [
        (header::CONTENT_TYPE, "image/jpeg"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::CONTENT_DISPOSITION, "inline"),
        (header::CACHE_CONTROL, cache),
    ]
}

/// Байты картинки для обоих транспортов; право и ключ проверяет сервис. Фото
/// могли заменить между проверкой и чтением — это тоже `NotFound`.
pub async fn read_avatar(
    ctx: &AppCtx,
    who: &Identity,
    user_id: i64,
    key: &str,
    kind: AvatarKind,
) -> Result<Vec<u8>, AppError> {
    let path = ctx.avatars.open_for_read(who, user_id, key, kind).await?;
    tokio::fs::read(path).await.map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => AppError::NotFound {
            entity: "avatar",
            id: user_id,
        },
        kind => AppError::Internal {
            source_chain: format!("avatar read: {kind}"),
        },
    })
}

/// `Content-Disposition` with a header-injection-safe ASCII fallback and an
/// RFC 5987 `filename*`.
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

/// Safe header value: the DB mime is validated against a conservative charset.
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

/// Response for an opened attachment (`thumb` = true -> thumbnail, cacheable).
pub fn build_response(opened: &OpenedAttachment, bytes: Vec<u8>, thumb: bool) -> Response<Vec<u8>> {
    let disposition = if thumb {
        "inline".to_string()
    } else {
        content_disposition(&opened.original_name, opened.inline)
    };
    let cache = if thumb {
        "private, max-age=3600"
    } else {
        "private, no-store"
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, safe_mime(&opened.mime))
        .header("X-Content-Type-Options", "nosniff")
        .header("Access-Control-Allow-Origin", "*")
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, cache)
        .header(header::ACCEPT_RANGES, "bytes")
        .body(bytes)
        .unwrap_or_else(|_| status_response(StatusCode::INTERNAL_SERVER_ERROR))
}

/// Empty-body response (no stack text leaks to the webview).
pub fn status_response(status: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header("X-Content-Type-Options", "nosniff")
        .header("Access-Control-Allow-Origin", "*")
        .body(Vec::new())
        .expect("static response")
}

/// Service error -> status. NotFound -> 404, Forbidden -> 403, rest -> 500.
pub fn error_response(e: &AppError) -> Response<Vec<u8>> {
    let status = match e {
        AppError::NotFound { .. } => StatusCode::NOT_FOUND,
        AppError::Forbidden | AppError::Unauthorized => StatusCode::FORBIDDEN,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    status_response(status)
}

/// Единый путь выдачи файла для LAN и `trackly-att`: сначала обычная проверка
/// (`open_for_read`, членство не ослаблено); только при её отказе администратору с
/// включённым режимом расследования файл отдаёт `open_for_moderation` (Фаза 52, ADM-04).
/// Без режима, для Manager и Employee возвращается прежняя ошибка. Просмотр продлевает
/// срок режима.
pub async fn open_for_read_or_moderation(
    ctx: &AppCtx,
    who: &Identity,
    key: ModKey,
    id: i64,
    kind: ReadKind,
) -> Result<OpenedAttachment, AppError> {
    match ctx.attachments.open_for_read(id, who, kind).await {
        Err(e @ (AppError::Forbidden | AppError::NotFound { .. })) if who.role == Role::Admin => {
            let Ok(mode) = ctx.chatmod.require_mode(who, &key, Touch::No) else {
                return Err(e);
            };
            let opened = ctx
                .attachments
                .open_for_moderation(who, &mode, id, kind)
                .await?;
            ctx.chatmod.touch_mode(&key)?;
            Ok(opened)
        }
        other => other,
    }
}

fn avatar_response(kind: AvatarKind, read: Result<Vec<u8>, AppError>) -> Response<Vec<u8>> {
    match read {
        Ok(bytes) => {
            let mut res = status_response(StatusCode::OK);
            for (name, value) in avatar_headers(kind) {
                res.headers_mut()
                    .insert(name, header::HeaderValue::from_static(value));
            }
            *res.body_mut() = bytes;
            res
        }
        Err(e) => {
            let mut res = error_response(&e);
            res.headers_mut().insert(
                header::CACHE_CONTROL,
                header::HeaderValue::from_static("no-store"),
            );
            res
        }
    }
}

/// Ответ на путь схемы; отдельно от [`handle`], чтобы проверять без webview.
pub async fn serve(ctx: &AppCtx, path: &str) -> Response<Vec<u8>> {
    serve_range(ctx, path, None).await
}

/// То же с заголовком `Range` (55.4 D-06): права проверяются на каждый кусок.
pub async fn serve_range(ctx: &AppCtx, path: &str, range: Option<&str>) -> Response<Vec<u8>> {
    let avatar = parse_avatar_uri(path);
    let attachment = parse_uri(path);
    if avatar.is_none() && attachment.is_err() {
        return status_response(StatusCode::NOT_FOUND);
    }
    let identity = match resolve_tauri_identity(ctx).await {
        Ok(i) => i,
        Err(e) => return error_response(&e),
    };
    if let Some((user_id, key, kind)) = avatar {
        let read = read_avatar(ctx, &identity, user_id, key, kind).await;
        return avatar_response(kind, read);
    }
    let Ok((id, kind)) = attachment else {
        return status_response(StatusCode::NOT_FOUND);
    };
    let opened = match open_for_read_or_moderation(ctx, &identity, ModKey::Desktop, id, kind).await
    {
        Ok(o) => o,
        Err(e) => return error_response(&e),
    };
    let path = opened.path.clone();
    let range = range.map(str::to_owned);
    let read = tokio::task::spawn_blocking(move || read_part(&path, range.as_deref())).await;
    match read {
        Ok(Ok(FilePart::Whole(bytes))) => {
            build_response(&opened, bytes, matches!(kind, ReadKind::Thumb))
        }
        Ok(Ok(FilePart::Part { bytes, start, size })) => {
            let last = start + (bytes.len() as u64).saturating_sub(1);
            let mut res = build_response(&opened, bytes, matches!(kind, ReadKind::Thumb));
            *res.status_mut() = StatusCode::PARTIAL_CONTENT;
            set_content_range(&mut res, format!("bytes {start}-{last}/{size}"));
            res
        }
        Ok(Ok(FilePart::Unsatisfiable(size))) => {
            let mut res = status_response(StatusCode::RANGE_NOT_SATISFIABLE);
            set_content_range(&mut res, format!("bytes */{size}"));
            res
        }
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {
            status_response(StatusCode::NOT_FOUND)
        }
        _ => status_response(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

enum FilePart {
    Whole(Vec<u8>),
    Part {
        bytes: Vec<u8>,
        start: u64,
        size: u64,
    },
    Unsatisfiable(u64),
}

fn read_part(path: &std::path::Path, range: Option<&str>) -> std::io::Result<FilePart> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    match parse_range(range, size) {
        RangeAsk::Unsatisfiable => Ok(FilePart::Unsatisfiable(size)),
        RangeAsk::Part(start, end) => {
            file.seek(SeekFrom::Start(start))?;
            let mut bytes = vec![0u8; (end - start + 1) as usize];
            file.read_exact(&mut bytes)?;
            Ok(FilePart::Part { bytes, start, size })
        }
        RangeAsk::Whole if size > MAX_SERVE_BYTES => Err(std::io::Error::other("too large")),
        RangeAsk::Whole => {
            let mut bytes = Vec::with_capacity(size as usize);
            file.read_to_end(&mut bytes)?;
            Ok(FilePart::Whole(bytes))
        }
    }
}

fn set_content_range(res: &mut Response<Vec<u8>>, value: String) {
    if let Ok(v) = header::HeaderValue::from_str(&value) {
        res.headers_mut().insert(header::CONTENT_RANGE, v);
    }
}

/// Entry point registered in `main.rs`.
pub fn handle(
    ctx: AppCtx,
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
        responder.respond(serve_range(&ctx, &path, range.as_deref()).await);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_is_parsed_and_capped() {
        use RangeAsk::{Part, Unsatisfiable, Whole};
        let cap = MAX_RANGE_BYTES;
        let big = 10 * cap;
        assert_eq!(parse_range(None, 10), Whole);
        assert_eq!(parse_range(Some("bytes=0-0"), 10), Part(0, 0));
        assert_eq!(parse_range(Some("bytes=2-5"), 10), Part(2, 5));
        assert_eq!(parse_range(Some("bytes=2-500"), 10), Part(2, 9));
        assert_eq!(parse_range(Some("bytes=-3"), 10), Part(7, 9));
        assert_eq!(parse_range(Some("bytes=-30"), 10), Part(0, 9));
        assert_eq!(parse_range(Some("bytes=0-"), big), Part(0, cap - 1));
        assert_eq!(parse_range(Some("bytes=5-"), big), Part(5, cap + 4));
        for past in ["bytes=10-", "bytes=99999999999999999999999-", "bytes=-0"] {
            assert_eq!(parse_range(Some(past), 10), Unsatisfiable, "{past}");
        }
        assert_eq!(parse_range(Some("bytes=0-"), 0), Unsatisfiable);
        for odd in [
            "bytes=5-2",
            "bytes=-",
            "bytes=a-b",
            "items=0-1",
            "bytes=0-1,3-4",
            "bytes=1",
        ] {
            assert_eq!(parse_range(Some(odd), 10), Whole, "{odd}");
        }
    }
    use std::path::PathBuf;

    fn opened(mime: &str, name: &str, inline: bool) -> OpenedAttachment {
        OpenedAttachment {
            path: PathBuf::from("/nonexistent"),
            mime: mime.to_string(),
            original_name: name.to_string(),
            size: 3,
            inline,
        }
    }

    #[test]
    fn parse_uri_accepts_only_id_and_kind() {
        assert!(matches!(parse_uri("/12/thumb"), Ok((12, ReadKind::Thumb))));
        assert!(matches!(parse_uri("/12/file"), Ok((12, ReadKind::File))));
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
        for (kind_s, kind) in [
            ("small", AvatarKind::Small),
            ("large", AvatarKind::Large),
            ("source", AvatarKind::Source),
        ] {
            let path = format!("/avatar/12/{KEY}/{kind_s}");
            assert_eq!(parse_avatar_uri(&path), Some((12, KEY, kind)));
            // Разбор вложений аватарку не принимает.
            assert!(parse_uri(&path).is_err());
        }
        assert_eq!(parse_avatar_uri("/12/thumb"), None);
        for bad in [
            "/avatar/1/../x/small".to_string(),
            format!("/avatar/-1/{KEY}/small"),
            format!("/avatar/+1/{KEY}/small"),
            format!("/avatar//{KEY}/small"),
            format!("/avatar/1234567890123456789/{KEY}/small"),
            format!("/avatar/1/{}/small", &KEY[1..]),
            format!("/avatar/1/{KEY}0/small"),
            format!("/avatar/1/{}/small", KEY.to_uppercase()),
            format!("/avatar/1/{KEY}/small/"),
            format!("/avatar/1/{KEY}/small/x"),
            format!("/avatar/1/{KEY}"),
            format!("/avatar/1/{KEY}/file"),
            format!("/avatar/1/{KEY}/Small"),
            format!("/avatar/1/{KEY}%2Fsmall"),
            format!("avatar/1/{KEY}/small"),
            format!("/x/avatar/1/{KEY}/small"),
            "/avatar".to_string(),
        ] {
            assert_eq!(parse_avatar_uri(&bad), None, "must reject {bad:?}");
            assert!(parse_uri(&bad).is_err(), "must reject {bad:?}");
        }
    }

    #[test]
    fn avatar_responses_cache_only_the_public_copies() {
        for (kind, cache) in [
            (AvatarKind::Small, "private, max-age=31536000, immutable"),
            (AvatarKind::Large, "private, max-age=31536000, immutable"),
            (AvatarKind::Source, "private, no-store"),
        ] {
            let r = avatar_response(kind, Ok(vec![1, 2]));
            assert_eq!(r.status(), StatusCode::OK);
            assert_eq!(r.headers()[header::CONTENT_TYPE], "image/jpeg");
            assert_eq!(r.headers()["X-Content-Type-Options"], "nosniff");
            assert_eq!(r.headers()[header::CONTENT_DISPOSITION], "inline");
            assert_eq!(r.headers()[header::CACHE_CONTROL], cache);
            assert_eq!(r.headers()["Access-Control-Allow-Origin"], "*");
            assert_eq!(r.body(), &vec![1, 2]);
        }
        let r = avatar_response(AvatarKind::Small, Err(AppError::Forbidden));
        assert_eq!(r.status(), StatusCode::FORBIDDEN);
        assert_eq!(r.headers()[header::CACHE_CONTROL], "no-store");
        assert!(r.body().is_empty());
    }

    #[test]
    fn response_headers_are_safe() {
        let o = opened("image/png", "Фото.png", true);
        let r = build_response(&o, vec![1, 2, 3], false);
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()[header::CONTENT_TYPE], "image/png");
        assert_eq!(r.headers()["X-Content-Type-Options"], "nosniff");
        assert_eq!(r.headers()["Access-Control-Allow-Origin"], "*");
        assert_eq!(r.headers()[header::CACHE_CONTROL], "private, no-store");
        let cd = r.headers()[header::CONTENT_DISPOSITION].to_str().unwrap();
        assert!(cd.starts_with("inline;"), "{cd}");
        assert!(cd.contains("filename*=UTF-8''"), "{cd}");
        assert_eq!(r.body(), &vec![1, 2, 3]);
    }

    #[test]
    fn non_inline_is_attachment_and_thumb_is_cacheable() {
        let o = opened("application/zip", "a.zip", false);
        let r = build_response(&o, vec![], false);
        let cd = r.headers()[header::CONTENT_DISPOSITION].to_str().unwrap();
        assert!(cd.starts_with("attachment;"), "{cd}");
        let t = build_response(&opened("image/jpeg", "a.jpg", false), vec![], true);
        assert!(t.headers()[header::CACHE_CONTROL]
            .to_str()
            .unwrap()
            .contains("max-age"));
    }

    #[test]
    fn hostile_mime_falls_back() {
        let o = opened("text/html\r\nSet-Cookie: x=1", "a", false);
        let r = build_response(&o, vec![], false);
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
    fn service_errors_map_to_empty_statuses() {
        let nf = error_response(&AppError::NotFound {
            entity: "attachment",
            id: 1,
        });
        assert_eq!(nf.status(), StatusCode::NOT_FOUND);
        assert!(nf.body().is_empty());
        let fb = error_response(&AppError::Forbidden);
        assert_eq!(fb.status(), StatusCode::FORBIDDEN);
        assert!(fb.body().is_empty());
        let ie = error_response(&AppError::Internal {
            source_chain: "secret stack".into(),
        });
        assert_eq!(ie.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert!(ie.body().is_empty());
    }
}
