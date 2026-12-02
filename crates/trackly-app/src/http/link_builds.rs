//! Админ-маршруты загрузки и выдачи установщика Link (Phase 45-12, D-11/D-18).
//!
//! JSON-маршруты управления сборками живут в `http/link.rs::admin_router`; здесь
//! два бинарных:
//! - `POST /api/v1/link_builds_upload` — тело `application/octet-stream` в кадре
//!   `services/link_build_frame`. Авторизация (сессия + admin) идёт ДО чтения
//!   первого байта тела; отсечка по `Content-Length`; `DefaultBodyLimit` только на
//!   этот маршрут; установщик пишется потоком в staged-файл.
//! - `POST /api/v1/link_builds_download` — тело `{"buildId": n?}` (нет = текущая
//!   стабильная), ответ — байты установщика через `ServeFile` (Range поддержан).

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{header, HeaderValue};
use axum::response::Response;
use axum::routing::post;
use axum::{Json, Router};
use futures_util::StreamExt;
use tower::ServiceExt;
use tower_http::services::ServeFile;
use tower_sessions::Session;
use trackly_core::error::AppError;

use crate::attachments_protocol::content_disposition;
use crate::context::AppCtx;
use crate::dto::link::LinkBuildUploadDto;
use crate::error_axum::AppErrorResponse;
use crate::http::auth::session_identity;
use crate::services::link_build_frame::{FrameParser, FRAME_OVERHEAD};
use crate::tauri_cmds::link::{
    build_link_builds_download, build_link_builds_upload_parsed, frame_error_to_app, require_admin,
};

const TOO_LARGE: &str = "Файл слишком большой. Установщик Link должен быть меньше 150 МБ.";

async fn handler_upload(
    State(ctx): State<AppCtx>,
    session: Session,
    req: Request,
) -> Result<Json<LinkBuildUploadDto>, AppErrorResponse> {
    // Авторизация до первого байта тела.
    let caller = session_identity(&session).await?;
    require_admin(&caller)?;
    let limit = link_proto::update::MAX_INSTALLER_BYTES + FRAME_OVERHEAD;
    let declared = req
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|n| n > limit) {
        return Err(AppError::Validation {
            field: "size".into(),
            message: TOO_LARGE.into(),
        }
        .into());
    }
    let staged = ctx
        .link_builds
        .begin_staging()
        .map_err(|e| AppError::Internal {
            source_chain: format!("staging: {e}"),
        })?;
    let mut parser = FrameParser::new(staged, link_proto::update::MAX_INSTALLER_BYTES);
    let mut stream = req.into_body().into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| AppError::Validation {
            field: "body".into(),
            message: "Обрыв загрузки файла".into(),
        })?;
        parser.push(&chunk).map_err(frame_error_to_app)?;
    }
    let frame = parser.finish().map_err(frame_error_to_app)?;
    Ok(Json(
        build_link_builds_upload_parsed(&ctx, &caller, frame).await?,
    ))
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct DownloadPayload {
    build_id: Option<i64>,
}

async fn handler_download(
    State(ctx): State<AppCtx>,
    session: Session,
    req: Request,
) -> Result<Response, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    require_admin(&caller)?;
    let (parts, body) = req.into_parts();
    let bytes = axum::body::to_bytes(body, 4096)
        .await
        .map_err(|_| AppError::Validation {
            field: "body".into(),
            message: "Некорректное тело запроса".into(),
        })?;
    let payload: DownloadPayload = if bytes.iter().all(u8::is_ascii_whitespace) {
        DownloadPayload::default()
    } else {
        serde_json::from_slice(&bytes).map_err(|_| AppError::Validation {
            field: "body".into(),
            message: "Некорректное тело запроса".into(),
        })?
    };
    let (row, path) = build_link_builds_download(&ctx, &caller, payload.build_id).await?;

    // ServeFile сохраняет Range/If-Range; передаём ему заголовки исходного запроса.
    let mut inner = Request::new(Body::empty());
    *inner.headers_mut() = parts.headers;
    let served = ServeFile::new(&path).oneshot(inner).await;
    let mut res = match served {
        Ok(r) => r.map(Body::new),
        Err(never) => match never {},
    };
    let name = std::path::Path::new(&row.file_name)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "link-setup.exe".to_string());
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    if let Ok(v) = HeaderValue::from_str(&content_disposition(&name, false)) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    Ok(res)
}

pub fn router() -> Router<AppCtx> {
    let upload = Router::new()
        .route("/api/v1/link_builds_upload", post(handler_upload))
        .route_layer(DefaultBodyLimit::max(
            (link_proto::update::MAX_INSTALLER_BYTES + FRAME_OVERHEAD) as usize,
        ));
    Router::new()
        .route("/api/v1/link_builds_download", post(handler_download))
        .merge(upload)
}
