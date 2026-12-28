//! Маршруты аватарок (Phase 55.3). Каждый обработчик передаёт личность из сессии
//! в `build_avatar_*` из `tauri_cmds/avatars.rs`; право проверяет `AvatarService`.
//! Событие `avatar_changed` рассылает тоже сервис.

use std::time::Duration;

use axum::extract::multipart::MultipartError;
use axum::extract::{DefaultBodyLimit, FromRequest, Multipart, Path, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use tokio::time::timeout;
use tower_sessions::Session;

use crate::attachments_protocol::{avatar_headers, parse_avatar_segments, read_avatar};
use crate::context::AppCtx;
use crate::dto::avatar::{
    AvatarCropDto, AvatarHeicDto, AvatarNoticeDto, AvatarSaveDto, AvatarSnapshotDto,
    AvatarUploadParams,
};
use crate::error_axum::AppErrorResponse;
use crate::http::attachments::multipart_validation;
use crate::http::auth::session_identity;
use crate::services::avatar_media::{AvatarReject, CropParams, AVATAR_MAX_BYTES};
use crate::services::avatar_service::UploadBody;
use crate::tauri_cmds::avatars::{
    build_avatar_crop_get, build_avatar_crop_set, build_avatar_delete, build_avatar_heic_begin,
    build_avatar_heic_finish, build_avatar_notice_take, build_avatar_snapshot,
    build_avatar_upload_begin, build_avatar_upload_finish, heic_rejected, save_rejected,
};
use trackly_core::auth::Identity;
use trackly_core::error::AppError;

/// Запас на границы и заголовки multipart сверх предела файла.
const MULTIPART_OVERHEAD: u64 = 64 * 1024;

/// Сколько ждать тело загрузки. Медленный клиент занимает место в пределе
/// `UPLOAD_SLOTS`, и без срока несколько таких остановили бы остальных.
#[derive(Clone, Copy)]
struct BodyDeadlines {
    /// Всё тело: 20 МиБ проходят и при 1,5 Мбит/с.
    total: Duration,
    /// Пауза без единой порции: клиент пропал.
    idle: Duration,
}

const BODY_DEADLINES: BodyDeadlines = BodyDeadlines {
    total: Duration::from_secs(120),
    idle: Duration::from_secs(15),
};

/// Без `userId` речь о своём фото.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetPayload {
    pub user_id: Option<i64>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CropSetPayload {
    pub user_id: Option<i64>,
    pub version: String,
    pub cx: f64,
    pub cy: f64,
    pub size: f64,
    pub rotation: u16,
}

pub async fn handler_snapshot(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<AvatarSnapshotDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(build_avatar_snapshot(&ctx, &who).await?))
}

pub async fn handler_crop_get(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<TargetPayload>,
) -> Result<Json<AvatarCropDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(build_avatar_crop_get(&ctx, &who, p.user_id).await?))
}

pub async fn handler_crop_set(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<CropSetPayload>,
) -> Result<Json<AvatarSaveDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let crop = CropParams {
        cx: p.cx,
        cy: p.cy,
        size: p.size,
        rotation: p.rotation,
    };
    Ok(Json(
        build_avatar_crop_set(&ctx, &who, p.user_id, p.version, crop).await?,
    ))
}

pub async fn handler_delete(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<TargetPayload>,
) -> Result<Json<AvatarSaveDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(build_avatar_delete(&ctx, &who, p.user_id).await?))
}

pub async fn handler_notice_take(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<AvatarNoticeDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(build_avatar_notice_take(&ctx, &who).await?))
}

// ---------------------------------------------------------------------------
// Загрузка
// ---------------------------------------------------------------------------

/// `Ok(None)` — тело больше предела; прочие сбои — ошибка запроса.
fn body_error<T>(e: MultipartError, message: &str) -> Result<Option<T>, AppError> {
    if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
        Ok(None)
    } else {
        Err(multipart_validation(message))
    }
}

/// Принимает файл, заняв место в общем пределе; `None` — файл больше предела.
/// Зовётся только после проверки права: до неё ни место, ни тело не нужны.
async fn receive_file(ctx: &AppCtx, req: Request) -> Result<Option<UploadBody>, AppError> {
    let announced = req
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    if announced.is_some_and(|n| n > AVATAR_MAX_BYTES + MULTIPART_OVERHEAD) {
        return Ok(None);
    }
    let slot = ctx.avatars.upload_slot().await?;
    let bytes = read_file(req, BODY_DEADLINES).await?;
    Ok(bytes.map(|bytes| UploadBody::new(bytes, slot)))
}

async fn read_file(req: Request, deadlines: BodyDeadlines) -> Result<Option<Vec<u8>>, AppError> {
    let late =
        |_| multipart_validation("Загрузка файла прервана: данные приходят слишком медленно");
    timeout(deadlines.total, read_one_file(req, deadlines.idle))
        .await
        .map_err(late)?
}

/// Ровно один файл не больше `AVATAR_MAX_BYTES`; `None` — файл больше.
async fn read_one_file(req: Request, idle: Duration) -> Result<Option<Vec<u8>>, AppError> {
    let stalled = |_| multipart_validation("Загрузка файла прервана: данные не приходят");
    const BROKEN: &str = "Некорректное тело multipart";
    let mut multipart = Multipart::from_request(req, &())
        .await
        .map_err(|_| multipart_validation(BROKEN))?;
    let mut bytes = Vec::new();
    {
        let mut field = match timeout(idle, multipart.next_field())
            .await
            .map_err(stalled)?
        {
            Ok(Some(field)) => field,
            Ok(None) => return Err(multipart_validation("В запросе нет файла")),
            Err(e) => return body_error(e, BROKEN),
        };
        if field.file_name().is_none() {
            return Err(multipart_validation("У поля нет имени файла"));
        }
        loop {
            match timeout(idle, field.chunk()).await.map_err(stalled)? {
                Ok(Some(chunk)) => {
                    if (bytes.len() + chunk.len()) as u64 > AVATAR_MAX_BYTES {
                        return Ok(None);
                    }
                    bytes.extend_from_slice(&chunk);
                }
                Ok(None) => break,
                Err(e) => return body_error(e, "Обрыв загрузки файла"),
            }
        }
    }
    match timeout(idle, multipart.next_field())
        .await
        .map_err(stalled)?
    {
        Ok(None) => Ok(Some(bytes)),
        Ok(Some(_)) => Err(multipart_validation("За один запрос принимается один файл")),
        Err(e) => body_error(e, BROKEN),
    }
}

/// Пара `build_avatar_upload_tauri`: право, приём файла, сохранение.
pub async fn build_avatar_upload_http(
    ctx: &AppCtx,
    caller: &Identity,
    params: AvatarUploadParams,
    req: Request,
) -> Result<AvatarSaveDto, AppError> {
    if let Err(code) = build_avatar_upload_begin(ctx, caller, &params).await? {
        return Ok(save_rejected(code));
    }
    match receive_file(ctx, req).await? {
        Some(body) => build_avatar_upload_finish(ctx, caller, params, body).await,
        None => Ok(save_rejected(AvatarReject::TooLarge.code())),
    }
}

/// Пара `build_avatar_heic_tauri`.
pub async fn build_avatar_heic_http(
    ctx: &AppCtx,
    caller: &Identity,
    req: Request,
) -> Result<AvatarHeicDto, AppError> {
    if let Err(code) = build_avatar_heic_begin(ctx, caller).await? {
        return Ok(heic_rejected(code));
    }
    match receive_file(ctx, req).await? {
        Some(body) => build_avatar_heic_finish(ctx, caller, body).await,
        None => Ok(heic_rejected(AvatarReject::TooLarge.code())),
    }
}

/// `Request` вместо `Multipart` в аргументах: сессия и право проверяются раньше,
/// чем разбирается тело или его заголовки.
pub async fn handler_upload(
    State(ctx): State<AppCtx>,
    session: Session,
    req: Request,
) -> Result<Json<AvatarSaveDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let params = AvatarUploadParams::parse(req.uri().query().unwrap_or_default())?;
    Ok(Json(
        build_avatar_upload_http(&ctx, &who, params, req).await?,
    ))
}

pub async fn handler_heic_convert(
    State(ctx): State<AppCtx>,
    session: Session,
    req: Request,
) -> Result<Json<AvatarHeicDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(build_avatar_heic_http(&ctx, &who, req).await?))
}

// ---------------------------------------------------------------------------
// Картинки
// ---------------------------------------------------------------------------

async fn image(
    ctx: &AppCtx,
    session: &Session,
    (id, key, kind): &(String, String, String),
) -> Result<Response, AppError> {
    let who = session_identity(session).await?;
    let (user_id, kind) = parse_avatar_segments(id, key, kind).ok_or(AppError::NotFound {
        entity: "avatar",
        id: 0,
    })?;
    let bytes = read_avatar(ctx, &who, user_id, key, kind).await?;
    Ok((avatar_headers(kind), bytes).into_response())
}

/// Отказ не кэшируется: по умолчанию браузер вправе запомнить 404.
pub async fn handler_image(
    State(ctx): State<AppCtx>,
    session: Session,
    Path(segments): Path<(String, String, String)>,
) -> Response {
    image(&ctx, &session, &segments).await.unwrap_or_else(|e| {
        let mut res = AppErrorResponse(e).into_response();
        res.headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        res
    })
}

pub fn router() -> Router<AppCtx> {
    // Предел тела увеличен только здесь; у прочих маршрутов он обычный.
    let upload = Router::new()
        .route("/api/v1/avatar_upload", post(handler_upload))
        .route("/api/v1/avatar_heic_convert", post(handler_heic_convert))
        .route_layer(DefaultBodyLimit::max(
            (AVATAR_MAX_BYTES + MULTIPART_OVERHEAD) as usize,
        ));
    Router::new()
        .route("/api/v1/avatar_snapshot", post(handler_snapshot))
        .route("/api/v1/avatar_crop_get", post(handler_crop_get))
        .route("/api/v1/avatar_crop_set", post(handler_crop_set))
        .route("/api/v1/avatar_delete", post(handler_delete))
        .route("/api/v1/avatar_notice_take", post(handler_notice_take))
        .route("/api/v1/avatars/{user_id}/{key}/{kind}", get(handler_image))
        .merge(upload)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use axum::body::{Body, Bytes};
    use futures_util::{stream, StreamExt};
    use std::convert::Infallible;

    const HEAD: &str = "--b\r\nContent-Disposition: form-data; name=\"file\"; \
                        filename=\"a.jpg\"\r\n\r\n";

    fn request(body: Body) -> Request {
        Request::builder()
            .method("POST")
            .header(header::CONTENT_TYPE, "multipart/form-data; boundary=b")
            .body(body)
            .unwrap()
    }

    async fn refused(body: Body, total: u64, idle: u64) -> String {
        let deadlines = BodyDeadlines {
            total: Duration::from_millis(total),
            idle: Duration::from_millis(idle),
        };
        let read = read_file(request(body), deadlines);
        // Без срока чтение не закончилось бы никогда.
        match timeout(Duration::from_secs(10), read).await.expect("срок") {
            Err(AppError::Validation { message, .. }) => message,
            other => panic!("ожидался отказ: {other:?}"),
        }
    }

    #[tokio::test]
    async fn silent_client_is_cut_off() {
        let head = stream::iter([Ok::<_, Infallible>(Bytes::from(HEAD))]);
        let body = Body::from_stream(head.chain(stream::pending()));
        assert!(refused(body, 60_000, 100).await.contains("не приходят"));
    }

    #[tokio::test]
    async fn trickling_client_is_cut_off() {
        let head = stream::iter([Ok::<_, Infallible>(Bytes::from(HEAD))]);
        let drip = stream::unfold((), |()| async {
            tokio::time::sleep(Duration::from_millis(20)).await;
            Some((Ok(Bytes::from_static(b"x")), ()))
        });
        let body = Body::from_stream(head.chain(drip));
        assert!(refused(body, 400, 60_000).await.contains("медленно"));
    }
}
