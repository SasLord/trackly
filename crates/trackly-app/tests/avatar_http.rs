//! Маршруты аватарок целиком (Phase 55.3): сессия, право до приёма тела, коды
//! отказа, раздача картинок и её заголовки. Имена вымышленные.
//!
//! Неизвестный путь в приложении мог бы вернуть страницу SPA, поэтому каждый
//! ответ проверяется по типу содержимого, а не только по коду.

use axum::body::{Body, Bytes};
use axum::http::{header, Request, Response, StatusCode};
use futures_util::stream;
use image::RgbImage;
use serde_json::{json, Value};
use time::{Duration, OffsetDateTime};
use tower::ServiceExt;
use tower_sessions::session::{Id, Record};
use tower_sessions::SessionStore;

use trackly_app::attachments_protocol::serve;
use trackly_app::context::AppCtx;
use trackly_app::dto::avatar::AvatarUploadParams;
use trackly_app::http::auth::SessionIdentity;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::avatar_media::{CropParams, AVATAR_MAX_BYTES};
use trackly_app::services::avatar_service::UPLOAD_SLOTS;
use trackly_app::tauri_cmds::avatars::{build_avatar_heic_tauri, build_avatar_upload_tauri};
use trackly_core::auth::Role;
use trackly_core::error::AppError;

mod avatar_support;
use avatar_support::{
    bottom_right, files, files_of, ident, images, make_test_ctx, photo, row, seed_user, set_policy,
    top_left,
};

const BOUNDARY: &str = "----trackly-avatar-boundary";
const NO_KEY: &str = "00000000000000000000000000000000";

struct Person {
    id: i64,
    cookie: String,
}

struct Env {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    admin: Person,
    manager: Person,
    owner: Person,
    other: Person,
}

async fn person(ctx: &AppCtx, login: &str, full: &str, role: Role) -> Person {
    let id = seed_user(ctx, login, full, role.clone()).await;
    let store = RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone());
    let mut record = Record {
        id: Id::default(),
        data: Default::default(),
        expiry_date: OffsetDateTime::now_utc() + Duration::days(1),
    };
    let identity = SessionIdentity {
        user_id: Some(id),
        role: role.as_str().to_string(),
    };
    record.data.insert(
        "identity".to_string(),
        serde_json::to_value(&identity).unwrap(),
    );
    store.create(&mut record).await.expect("session");
    Person {
        id,
        cookie: format!("id={}", record.id),
    }
}

async fn env() -> Env {
    let (ctx, dir) = make_test_ctx().await;
    Env {
        admin: person(&ctx, "av_admin", "Иванов И.И.", Role::Admin).await,
        manager: person(&ctx, "av_manager", "Петров П.П.", Role::Manager).await,
        owner: person(&ctx, "av_owner", "Сидоров С.С.", Role::Employee).await,
        other: person(&ctx, "av_other", "Орлов О.О.", Role::Employee).await,
        ctx,
        _dir: dir,
    }
}

async fn send(env: &Env, req: Request<Body>) -> Response<Body> {
    build_router(
        &env.ctx,
        RusqliteSessionStore::new(env.ctx.writer.clone(), env.ctx.readers.clone()),
    )
    .oneshot(req)
    .await
    .unwrap()
}

fn request(method: &str, uri: &str, who: Option<&Person>) -> axum::http::request::Builder {
    let b = Request::builder().method(method).uri(uri);
    match who {
        Some(p) => b.header("cookie", &p.cookie),
        None => b,
    }
}

fn hdr(res: &Response<Body>, name: impl header::AsHeaderName) -> String {
    res.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string()
}

async fn bytes(res: Response<Body>) -> Vec<u8> {
    axum::body::to_bytes(res.into_body(), 64 * 1024 * 1024)
        .await
        .unwrap()
        .to_vec()
}

/// Код и разобранный JSON; ответ другого типа — провал теста.
async fn json_of(res: Response<Body>) -> (StatusCode, Value) {
    let status = res.status();
    let ct = hdr(&res, header::CONTENT_TYPE);
    let body = bytes(res).await;
    assert!(ct.contains("application/json"), "{status}, тип {ct:?}");
    (status, serde_json::from_slice(&body).expect("JSON"))
}

async fn post(env: &Env, name: &str, who: Option<&Person>, body: Value) -> (StatusCode, Value) {
    let req = request("POST", &format!("/api/v1/{name}"), who)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    json_of(send(env, req).await).await
}

fn multipart(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, data) in parts {
        out.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; \
                 filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        out.extend_from_slice(data);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(format!("--{BOUNDARY}--\r\n").as_bytes());
    out
}

async fn post_multipart(
    env: &Env,
    uri: &str,
    who: Option<&Person>,
    body: impl Into<Body>,
) -> (StatusCode, Value) {
    let req = request("POST", uri, who)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .body(body.into())
        .unwrap();
    json_of(send(env, req).await).await
}

fn upload_uri(target: Option<&Person>, crop: CropParams) -> String {
    let CropParams {
        cx,
        cy,
        size,
        rotation,
    } = crop;
    let mut uri = format!("/api/v1/avatar_upload?cx={cx}&cy={cy}&size={size}&rotation={rotation}");
    if let Some(p) = target {
        uri += &format!("&user_id={}", p.id);
    }
    uri
}

async fn upload(
    env: &Env,
    who: &Person,
    target: Option<&Person>,
    crop: CropParams,
    file: (&str, &[u8]),
) -> (StatusCode, Value) {
    post_multipart(
        env,
        &upload_uri(target, crop),
        Some(who),
        multipart(&[file]),
    )
    .await
}

/// Версия удачного сохранения.
fn version((status, body): (StatusCode, Value)) -> String {
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["rejectCode"], Value::Null, "{body}");
    body["version"].as_str().expect("version").to_string()
}

/// Владелец ставит фото с кадром в левой верхней четверти.
async fn put_photo(env: &Env) -> String {
    let file = ("photo.jpg", &photo()[..]);
    version(upload(env, &env.owner, None, top_left(), file).await)
}

async fn get(env: &Env, who: Option<&Person>, user: i64, key: &str, kind: &str) -> Response<Body> {
    let uri = format!("/api/v1/avatars/{user}/{key}/{kind}");
    send(env, request("GET", &uri, who).body(Body::empty()).unwrap()).await
}

/// Успешная картинка: код, тип и сами байты JPEG.
async fn jpeg(env: &Env, who: &Person, user: i64, key: &str, kind: &str) -> Vec<u8> {
    let res = get(env, Some(who), user, key, kind).await;
    assert_eq!(res.status(), StatusCode::OK, "{kind}");
    assert_eq!(hdr(&res, header::CONTENT_TYPE), "image/jpeg", "{kind}");
    let body = bytes(res).await;
    assert!(body.starts_with(&[0xFF, 0xD8, 0xFF]), "{kind}: не JPEG");
    body
}

/// Отказ раздачи: JSON приложения, который нельзя запомнить.
async fn refused(res: Response<Body>, status: StatusCode, code: &str) {
    assert_eq!(hdr(&res, header::CACHE_CONTROL), "no-store");
    let (got, body) = json_of(res).await;
    assert_eq!(got, status, "{body}");
    assert_eq!(body["code"], code);
}

fn decode(jpeg: &[u8]) -> RgbImage {
    image::load_from_memory(jpeg).expect("decode").to_rgb8()
}

/// Все точки картинки близки к цвету `(x, y)` исходного фото.
fn assert_colour_of(img: &RgbImage, x: u32, y: u32) {
    let want = *decode(&photo()).get_pixel(x, y);
    let (w, h) = img.dimensions();
    for (px, py) in [(4, 4), (w / 2, h / 2), (w - 5, h - 5)] {
        let got = img.get_pixel(px, py);
        let near = got.0.iter().zip(want.0).all(|(a, b)| a.abs_diff(b) < 12);
        assert!(near, "точка {px},{py}: {got:?}, ожидался цвет {want:?}");
    }
}

// ---------------------------------------------------------------------------

/// [1] Фото видит другой сотрудник, вырезан именно выбранный угол.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn photo_is_cropped_and_visible_to_others() {
    let env = env().await;
    let key = put_photo(&env).await;
    for (kind, side) in [("small", 128), ("large", 512)] {
        let img = decode(&jpeg(&env, &env.other, env.owner.id, &key, kind).await);
        assert_eq!(img.dimensions(), (side, side), "{kind}");
        assert_colour_of(&img, 20, 20);
    }
    let (status, snapshot) = post(&env, "avatar_snapshot", Some(&env.other), json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        snapshot["items"],
        json!([{ "userId": env.owner.id, "rev": 1, "version": key }])
    );
    env.ctx.shutdown.cancel();
}

/// [2] Правка кадра меняет адрес: старый больше не отвечает.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn new_crop_moves_the_picture_to_a_new_address() {
    let env = env().await;
    let old = put_photo(&env).await;
    let CropParams {
        cx,
        cy,
        size,
        rotation,
    } = bottom_right();
    let body = json!({ "version": old, "cx": cx, "cy": cy, "size": size, "rotation": rotation });
    let new = version(post(&env, "avatar_crop_set", Some(&env.owner), body.clone()).await);
    assert_ne!(old, new);
    for kind in ["small", "large", "source"] {
        let res = get(&env, Some(&env.owner), env.owner.id, &old, kind).await;
        refused(res, StatusCode::NOT_FOUND, "NOT_FOUND").await;
    }
    let img = decode(&jpeg(&env, &env.other, env.owner.id, &new, "small").await);
    assert_colour_of(
        &img,
        avatar_support::PHOTO_W - 20,
        avatar_support::PHOTO_H - 20,
    );

    let (_, crop) = post(&env, "avatar_crop_get", Some(&env.owner), json!({})).await;
    assert_eq!(crop["version"], json!(new));
    assert_eq!(crop["cx"], json!(cx));
    // Правка по прежней версии опоздала.
    let (status, late) = post(&env, "avatar_crop_set", Some(&env.owner), body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(late["rejectCode"], "source_missing");
    env.ctx.shutdown.cancel();
}

/// Удаление: адрес пропадает, снимок хранит пустую версию, владелец узнаёт об
/// удалении Администратором ровно один раз.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn delete_erases_the_photo_and_leaves_one_notice() {
    let env = env().await;
    let key = put_photo(&env).await;
    let target = json!({ "userId": env.owner.id });
    let (status, body) = post(&env, "avatar_delete", Some(&env.admin), target).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "rejectCode": null, "rev": 2, "version": null })
    );
    let res = get(&env, Some(&env.other), env.owner.id, &key, "small").await;
    refused(res, StatusCode::NOT_FOUND, "NOT_FOUND").await;
    assert!(files(&env.ctx).is_empty());
    for kind in [json!("deleted"), Value::Null] {
        let (_, notice) = post(&env, "avatar_notice_take", Some(&env.owner), json!({})).await;
        assert_eq!(notice, json!({ "kind": kind }));
    }
    env.ctx.shutdown.cancel();
}

/// [3] Исходник: владелец и Администратор.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn source_is_only_for_owner_and_admin() {
    let env = env().await;
    let key = put_photo(&env).await;
    for who in [&env.owner, &env.admin] {
        let img = decode(&jpeg(&env, who, env.owner.id, &key, "source").await);
        assert_eq!(
            img.dimensions(),
            (avatar_support::PHOTO_W, avatar_support::PHOTO_H)
        );
    }
    for who in [&env.other, &env.manager] {
        let res = get(&env, Some(who), env.owner.id, &key, "source").await;
        refused(res, StatusCode::FORBIDDEN, "FORBIDDEN").await;
    }
    env.ctx.shutdown.cancel();
}

/// [4] Заголовки трёх видов.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn picture_headers() {
    let env = env().await;
    let key = put_photo(&env).await;
    for (kind, cache) in [
        ("small", "private, max-age=31536000, immutable"),
        ("large", "private, max-age=31536000, immutable"),
        ("source", "private, no-store"),
    ] {
        let res = get(&env, Some(&env.owner), env.owner.id, &key, kind).await;
        assert_eq!(res.status(), StatusCode::OK, "{kind}");
        assert_eq!(hdr(&res, header::CONTENT_TYPE), "image/jpeg", "{kind}");
        assert_eq!(hdr(&res, header::CACHE_CONTROL), cache, "{kind}");
        assert_eq!(hdr(&res, "x-content-type-options"), "nosniff", "{kind}");
        assert_eq!(hdr(&res, header::CONTENT_DISPOSITION), "inline", "{kind}");
        assert_eq!(hdr(&res, "access-control-allow-origin"), "", "{kind}");
    }
    env.ctx.shutdown.cancel();
}

/// Адреса вне трёх строгих сегментов — 404 JSON, даже когда фото стоит.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hostile_picture_paths_are_not_found() {
    let env = env().await;
    let key = put_photo(&env).await;
    let id = env.owner.id;
    for path in [
        format!("{id}/{NO_KEY}/small"),
        format!("{}/{key}/small", env.other.id),
        format!("-{id}/{key}/small"),
        format!("+{id}/{key}/small"),
        format!("{id}/{}/small", &key[1..]),
        format!("{id}/{}/small", "A".repeat(32)),
        format!("{id}/{key}/file"),
        format!("{id}/{key}/small/x"),
        format!("{id}/{key}"),
        format!("{id}/..%2F{key}/small"),
        format!("{id}/{key}/..%2Fsmall"),
        format!("{id}/%FF/small"),
    ] {
        let req = request("GET", &format!("/api/v1/avatars/{path}"), Some(&env.owner))
            .body(Body::empty())
            .unwrap();
        let res = send(&env, req).await;
        let status = res.status();
        let ct = hdr(&res, header::CONTENT_TYPE);
        assert!(
            !ct.contains("html") && !ct.contains("image"),
            "{path}: {ct}"
        );
        // `%FF` не UTF-8: отказ даёт сам разбор пути.
        let want = if path.contains("%FF") {
            StatusCode::BAD_REQUEST
        } else {
            StatusCode::NOT_FOUND
        };
        assert_eq!(status, want, "{path}");
    }
    env.ctx.shutdown.cancel();
}

/// [5] Негодный файл: код причины при HTTP 200, в каталоге пусто.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn bad_files_are_refused_with_a_reason() {
    let env = env().await;
    let mut broken = photo();
    broken.truncate(300);
    let cases: [(&str, Vec<u8>, &str); 7] = [
        ("photo.gif", images::tiny_gif(), "gif"),
        ("photo.jpg", images::tiny_pdf(), "type_not_allowed"),
        (
            "bomb.png",
            images::png_claiming_with_data(15_000, 15_000),
            "too_many_pixels",
        ),
        ("broken.jpg", broken, "broken"),
        ("small.png", images::png_sized(95, 200), "too_small"),
        ("empty.jpg", Vec::new(), "empty"),
        (
            "big.jpg",
            vec![0xFF; AVATAR_MAX_BYTES as usize + 1],
            "too_large",
        ),
    ];
    for (name, data, code) in cases {
        let (status, body) = upload(&env, &env.owner, None, top_left(), (name, &data)).await;
        assert_eq!(status, StatusCode::OK, "{name}: {body}");
        assert_eq!(
            body,
            json!({ "rejectCode": code, "rev": null, "version": null }),
            "{name}"
        );
        assert!(files(&env.ctx).is_empty(), "{name} оставил файлы");
    }
    assert_eq!(row(&env.ctx, env.owner.id).await, None);
    env.ctx.shutdown.cancel();
}

/// Тело без конца: приём обязан оборваться сам, а объявленная длина сверх
/// предела — отказать, не прочитав ни куска.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn oversized_body_is_cut_off() {
    let env = env().await;
    let head = multipart(&[("big.jpg", b"")]);
    let head = head[..head.len() - format!("\r\n--{BOUNDARY}--\r\n").len()].to_vec();
    let endless = stream::iter(
        std::iter::once(Bytes::from(head))
            .chain(std::iter::repeat_with(|| Bytes::from(vec![7u8; 1 << 20])))
            .map(Ok::<_, std::io::Error>),
    );
    let uri = upload_uri(None, top_left());
    let sent = post_multipart(&env, &uri, Some(&env.owner), Body::from_stream(endless));
    let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(30), sent)
        .await
        .expect("тело читается без предела");
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["rejectCode"], "too_large");

    for uri in [uri.as_str(), "/api/v1/avatar_heic_convert"] {
        let req = request("POST", uri, Some(&env.owner))
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={BOUNDARY}"),
            )
            .header(header::CONTENT_LENGTH, 100 * 1024 * 1024)
            .body(unread_body())
            .unwrap();
        let (status, body) = json_of(send(&env, req).await).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        assert_eq!(body["rejectCode"], "too_large", "{uri}");
    }
    env.ctx.shutdown.cancel();
}

/// Тело, чтение которого роняет тест.
fn unread_body() -> Body {
    Body::from_stream(stream::poll_fn(
        |_| -> std::task::Poll<Option<Result<Bytes, std::io::Error>>> {
            panic!("тело прочитано до проверки");
        },
    ))
}

/// [6] Чужое фото: Менеджеру отказ до чтения тела, Администратору можно.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn foreign_upload_is_refused_before_the_body() {
    let env = env().await;
    for who in [&env.manager, &env.other] {
        let uri = upload_uri(Some(&env.owner), top_left());
        let (status, body) = post_multipart(&env, &uri, Some(who), unread_body()).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body["code"], "FORBIDDEN");
    }
    assert!(files(&env.ctx).is_empty());

    let file = ("photo.jpg", &photo()[..]);
    let key = version(upload(&env, &env.admin, Some(&env.owner), top_left(), file).await);
    jpeg(&env, &env.owner, env.owner.id, &key, "small").await;
    assert_eq!(row(&env.ctx, env.admin.id).await, None);
    env.ctx.shutdown.cancel();
}

/// B-WR-04: места под тела кончились. Тело лишней загрузки не читается, отказ по
/// праву места не ждёт, с освободившимся местом загрузка проходит.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn bodies_wait_for_a_free_slot() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    let env = env().await;
    let uri = upload_uri(None, top_left());
    for uri in [uri.as_str(), "/api/v1/avatar_heic_convert"] {
        let mut slots = Vec::new();
        for _ in 0..UPLOAD_SLOTS {
            slots.push(env.ctx.avatars.upload_slot().await.unwrap());
        }
        let read = Arc::new(AtomicBool::new(false));
        let seen = read.clone();
        let whole = multipart(&[("photo.jpg", &photo())]);
        let body = Body::from_stream(stream::once(async move {
            seen.store(true, Ordering::SeqCst);
            Ok::<_, std::convert::Infallible>(Bytes::from(whole))
        }));
        let upload = post_multipart(&env, uri, Some(&env.owner), body);
        tokio::pin!(upload);
        let wait = std::time::Duration::from_millis(300);
        assert!(tokio::time::timeout(wait, &mut upload).await.is_err());
        assert!(!read.load(Ordering::SeqCst), "{uri}: тело прочитано");

        let foreign = upload_uri(Some(&env.other), top_left());
        let refused = post_multipart(&env, &foreign, Some(&env.owner), Vec::new());
        let limit = std::time::Duration::from_secs(10);
        let (status, _) = tokio::time::timeout(limit, refused).await.expect("отказ");
        assert_eq!(status, StatusCode::FORBIDDEN);

        slots.pop();
        let (status, body) = upload.await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["rejectCode"], Value::Null, "{uri}: {body}");
        // Место вернулось.
        slots.push(env.ctx.avatars.upload_slot().await.unwrap());
    }
    env.ctx.shutdown.cancel();
}

/// [7] Запрет D-05 виден до приёма тела; Администратора он не касается.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ban_refuses_own_photo_with_a_code() {
    let env = env().await;
    set_policy(&env.ctx, Some("0")).await;
    let own = upload_uri(None, top_left());
    for who in [&env.owner, &env.manager] {
        for uri in [own.as_str(), "/api/v1/avatar_heic_convert"] {
            let (status, body) = post_multipart(&env, uri, Some(who), unread_body()).await;
            assert_eq!(status, StatusCode::OK, "{uri}");
            assert_eq!(body["rejectCode"], "changes_disabled", "{uri}");
        }
        let (_, snapshot) = post(&env, "avatar_snapshot", Some(who), json!({})).await;
        assert_eq!(snapshot["canChange"], json!(false));
    }
    assert!(files(&env.ctx).is_empty());
    let file = ("photo.jpg", &photo()[..]);
    version(upload(&env, &env.admin, None, top_left(), file).await);
    env.ctx.shutdown.cancel();
}

/// [8] EXIF присланного файла не попадает ни в одну из трёх картинок.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_exif_in_served_pictures() {
    let env = env().await;
    let marker = b"Exif";
    let has = |b: &[u8]| b.windows(marker.len()).any(|w| w == marker);
    let sent = images::corners_jpeg(320, 480, 6);
    assert!(has(&sent), "в присланном файле нет EXIF: проверка пуста");
    let centre = CropParams {
        cx: 0.5,
        cy: 0.5,
        size: 0.8,
        rotation: 0,
    };
    let key = version(upload(&env, &env.owner, None, centre, ("photo.jpg", &sent)).await);
    for kind in ["small", "large", "source"] {
        let served = jpeg(&env, &env.owner, env.owner.id, &key, kind).await;
        assert!(!has(&served), "{kind}");
    }
    env.ctx.shutdown.cancel();
}

/// [9] Без сессии — 401 JSON на каждом маршруте, в том числе без тела.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_route_needs_a_session() {
    let env = env().await;
    let key = put_photo(&env).await;
    for name in [
        "avatar_snapshot",
        "avatar_crop_get",
        "avatar_delete",
        "avatar_notice_take",
        "avatar_upload",
        "avatar_heic_convert",
    ] {
        let (status, body) = post(&env, name, None, json!({})).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{name}");
        assert_eq!(body["code"], "UNAUTHORIZED", "{name}");
    }
    let crop = json!({ "version": key, "cx": 0.5, "cy": 0.5, "size": 0.8, "rotation": 0 });
    let (status, _) = post(&env, "avatar_crop_set", None, crop).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    for kind in ["small", "large", "source"] {
        let res = get(&env, None, env.owner.id, &key, kind).await;
        refused(res, StatusCode::UNAUTHORIZED, "UNAUTHORIZED").await;
    }
    assert_eq!(files(&env.ctx), files_of(&key));
    env.ctx.shutdown.cancel();
}

/// [10] Не один файл и неверный кадр — ошибка запроса, а не код причины.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn malformed_requests_are_validation_errors() {
    let env = env().await;
    let file = photo();
    let one: (&str, &[u8]) = ("photo.jpg", &file);
    let good = upload_uri(None, top_left());
    let outside = upload_uri(
        None,
        CropParams {
            cx: 0.99,
            ..top_left()
        },
    );
    for (what, uri, body) in [
        ("два файла", good.clone(), multipart(&[one, one])),
        ("нет файла", good.clone(), multipart(&[])),
        ("не multipart", good.clone(), file.clone()),
        ("кадр вне фото", outside, multipart(&[one])),
        (
            "поворот 45",
            good.replace("rotation=0", "rotation=45"),
            multipart(&[one]),
        ),
        (
            "нет кадра",
            "/api/v1/avatar_upload".to_string(),
            multipart(&[one]),
        ),
        (
            "HEIC, два файла",
            "/api/v1/avatar_heic_convert".to_string(),
            multipart(&[one, one]),
        ),
    ] {
        let (status, v) = post_multipart(&env, &uri, Some(&env.owner), body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{what}: {v}");
        assert_eq!(v["code"], "VALIDATION", "{what}");
    }
    assert!(files(&env.ctx).is_empty());
    env.ctx.shutdown.cancel();
}

/// [11] Перевод HEIC: сборка без feature отвечает кодом, на диск ничего не пишется.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn heic_convert_answers_and_stores_nothing() {
    use base64::Engine as _;
    let env = env().await;
    let uri = "/api/v1/avatar_heic_convert";
    #[cfg(not(feature = "heic"))]
    {
        let body = multipart(&[("photo.heic", &images::heic_stub())]);
        let (status, v) = post_multipart(&env, uri, Some(&env.owner), body).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            v,
            json!({ "rejectCode": "heic_unsupported", "jpegBase64": null })
        );
    }
    let body = multipart(&[("photo.jpg", &photo())]);
    let (status, v) = post_multipart(&env, uri, Some(&env.owner), body).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let jpeg = base64::engine::general_purpose::STANDARD
        .decode(v["jpegBase64"].as_str().expect("jpegBase64"))
        .unwrap();
    assert_eq!(
        decode(&jpeg).dimensions(),
        (avatar_support::PHOTO_W, avatar_support::PHOTO_H)
    );
    assert!(files(&env.ctx).is_empty());
    env.ctx.shutdown.cancel();
}

/// Десктоп: сырое тело проходит те же проверки в том же порядке.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn desktop_upload_follows_the_same_rules() {
    let env = env().await;
    let ctx = &env.ctx;
    let owner = ident(env.owner.id, Role::Employee);
    let admin = ident(env.admin.id, Role::Admin);
    let params = |user_id| AvatarUploadParams {
        user_id,
        crop: top_left(),
        view: None,
    };
    let huge = vec![0xFF; AVATAR_MAX_BYTES as usize + 1];

    // Право раньше размера.
    let foreign = build_avatar_upload_tauri(ctx, &owner, params(Some(env.other.id)), &huge).await;
    assert!(matches!(foreign, Err(AppError::Forbidden)), "{foreign:?}");
    let big = build_avatar_upload_tauri(ctx, &owner, params(None), &huge).await;
    assert_eq!(big.unwrap().reject_code.as_deref(), Some("too_large"));
    let big = build_avatar_heic_tauri(ctx, &owner, &huge).await.unwrap();
    assert_eq!(big.reject_code.as_deref(), Some("too_large"));

    set_policy(ctx, Some("0")).await;
    let banned = build_avatar_upload_tauri(ctx, &owner, params(None), &huge).await;
    assert_eq!(
        banned.unwrap().reject_code.as_deref(),
        Some("changes_disabled")
    );
    let banned = build_avatar_heic_tauri(ctx, &owner, &huge).await.unwrap();
    assert_eq!(banned.reject_code.as_deref(), Some("changes_disabled"));
    assert!(files(ctx).is_empty());

    let saved = build_avatar_upload_tauri(ctx, &admin, params(Some(env.owner.id)), &photo()).await;
    assert_eq!(files(ctx), files_of(&saved.unwrap().version.unwrap()));
    env.ctx.shutdown.cancel();
}

/// Десктоп: `trackly-att` отдаёт ту же картинку, прежний ключ — пустой 404.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn desktop_scheme_serves_the_same_picture() {
    let env = env().await;
    let key = put_photo(&env).await;
    let id = env.owner.id;
    for kind in ["small", "large", "source"] {
        let res = serve(&env.ctx, &format!("/avatar/{id}/{key}/{kind}")).await;
        assert_eq!(res.status(), StatusCode::OK, "{kind}");
        assert_eq!(res.headers()[header::CONTENT_TYPE], "image/jpeg");
        let over_http = jpeg(&env, &env.owner, id, &key, kind).await;
        assert_eq!(res.body(), &over_http, "{kind}");
    }
    for path in [
        format!("/avatar/{id}/{NO_KEY}/small"),
        format!("/avatar/{id}/{key}/file"),
        "/999999/thumb".to_string(),
    ] {
        let res = serve(&env.ctx, &path).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "{path}");
        assert!(res.body().is_empty(), "{path}");
    }
    env.ctx.shutdown.cancel();
}
