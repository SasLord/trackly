//! Вложения чата (Фаза 49-02): черновик `im_draft` и сообщение `im_message`.
//! Права по членству (D-03), лимит 10 файлов (D-02), лимит размера (D-01).
//! Имена вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use rusqlite::params;
use serde_json::json;

use trackly_app::context::AppCtx;
use trackly_app::dto::attachment::AttachmentUploadDto;
use trackly_app::services::attachment_service::{Admission, ParentRef, ReadKind, StageError};
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::ParentKind;
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::attachments_sqlite::{AttachmentNew, SqliteAttachmentRepository};
use trackly_infra::repos::im_sqlite::ImMessageNew;
use trackly_infra::repos::SqliteImRepository;

mod attachments_support;
mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, ident, seed_room, seed_user};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    ivanov: i64,
    petrov: i64,
    sidorov: i64,
    admin: i64,
    conv: i64,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let ivanov = seed_user(&ctx, "ia_ivanov", "Иванов И.И.", "employee").await;
    let petrov = seed_user(&ctx, "ia_petrov", "Петров П.П.", "employee").await;
    let sidorov = seed_user(&ctx, "ia_sidorov", "Сидоров С.С.", "employee").await;
    let admin = seed_user(&ctx, "ia_admin", "Админов А.А.", "admin").await;
    let conv = seed_room(&ctx, ivanov, "Общая", &[petrov]).await;
    World {
        ctx,
        _dir: dir,
        ivanov,
        petrov,
        sidorov,
        admin,
        conv,
    }
}

fn draft(conv: i64) -> ParentRef {
    ParentRef {
        kind: ParentKind::ImDraft,
        id: conv,
    }
}

fn message(id: i64) -> ParentRef {
    ParentRef {
        kind: ParentKind::ImMessage,
        id,
    }
}

async fn upload(
    ctx: &AppCtx,
    who: &Identity,
    parent: ParentRef,
    name: &str,
    bytes: &[u8],
) -> Result<AttachmentUploadDto, AppError> {
    let svc = &ctx.attachments;
    svc.authorize_attach(who, parent).await?;
    let limit = svc.effective_limit().await?;
    let mut staged = svc.begin_staging()?;
    if let Err(e) = staged.write_chunk(bytes, limit) {
        return match e {
            StageError::Reject(c) => Ok(AttachmentUploadDto {
                attachment: None,
                reject_code: Some(c.as_code().to_string()),
            }),
            StageError::Internal(e) => Err(e),
        };
    }
    svc.ingest(who, parent, name, staged).await
}

async fn put_png(ctx: &AppCtx, who: &Identity, conv: i64, n: u32) -> AttachmentUploadDto {
    let bytes = attachments_support::png_sized(8 + n, 9);
    upload(ctx, who, draft(conv), "фото.png", &bytes)
        .await
        .expect("upload")
}

/// Сообщение беседы и прикреплённый к нему файл; возвращает (message_id, attachment_id).
async fn seed_message_with_file(ctx: &AppCtx, conv: i64, author: i64) -> (i64, i64) {
    let now = ctx.clock.unix_seconds();
    ctx.writer
        .execute(move |conn| {
            let tx = conn.transaction().map_err(map_rusqlite)?;
            let repo = SqliteImRepository;
            let seq = repo.bump_last_seq_on(&tx, conv)?;
            let mid = repo.insert_message_on(
                &tx,
                &ImMessageNew {
                    conversation_id: conv,
                    seq,
                    rev: seq,
                    kind: "user",
                    author_user_id: Some(author),
                    client_msg_id: None,
                    body_json: "{}",
                    body_text: "x",
                    created_at_utc: now,
                    fwd_author_user_id: None,
                    fwd_author_name: None,
                },
            )?;
            let hash = "a1".repeat(32);
            let aid = SqliteAttachmentRepository.insert_on(
                &tx,
                &AttachmentNew {
                    parent_kind: "im_message",
                    parent_id: mid,
                    original_name: "файл.png",
                    mime: "image/png",
                    size_bytes: 10,
                    content_hash: &hash,
                    uploaded_by_user_id: Some(author),
                    created_at_utc: now,
                    message_id: None,
                },
            )?;
            tx.commit().map_err(map_rusqlite)?;
            Ok((mid, aid))
        })
        .await
        .expect("seed message")
}

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_draft_member_uploads_and_nonmember_forbidden() {
    timed!(async {
        let w = world().await;
        let out = put_png(&w.ctx, &ident(w.petrov, Role::Employee), w.conv, 0).await;
        assert!(out.attachment.is_some(), "{:?}", out.reject_code);
        let err = upload(
            &w.ctx,
            &ident(w.sidorov, Role::Employee),
            draft(w.conv),
            "фото.png",
            &attachments_support::tiny_png(),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, AppError::Forbidden));
        // Администратор без членства тоже не загружает.
        let err = upload(
            &w.ctx,
            &ident(w.admin, Role::Admin),
            draft(w.conv),
            "фото.png",
            &attachments_support::tiny_png(),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, AppError::Forbidden));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_draft_eleventh_file_rejected_too_many() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let mut first_id = None;
        for n in 0..10 {
            let out = put_png(&w.ctx, &who, w.conv, n).await;
            let a = out.attachment.expect("first ten pass");
            first_id.get_or_insert(a.id);
        }
        let out = put_png(&w.ctx, &who, w.conv, 10).await;
        assert!(out.attachment.is_none());
        assert_eq!(out.reject_code.as_deref(), Some("too_many"));
        let list = w.ctx.attachments.list(draft(w.conv), &who).await.unwrap();
        assert_eq!(list.items.len(), 10, "прежние файлы на месте");
        // Чужой черновик в той же беседе лимит не делит.
        let other = put_png(&w.ctx, &ident(w.petrov, Role::Employee), w.conv, 11).await;
        assert!(other.attachment.is_some());
        // Удалённый файл освобождает место.
        w.ctx
            .attachments
            .delete(&who, first_id.unwrap())
            .await
            .unwrap();
        let out = put_png(&w.ctx, &who, w.conv, 12).await;
        assert!(out.attachment.is_some(), "{:?}", out.reject_code);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_draft_files_private_to_author_even_for_admin() {
    timed!(async {
        let w = world().await;
        let iv = ident(w.ivanov, Role::Employee);
        let pe = ident(w.petrov, Role::Employee);
        let ad = ident(w.admin, Role::Admin);
        let out = put_png(&w.ctx, &iv, w.conv, 0).await;
        let id = out.attachment.unwrap().id;

        // Петров (участник) не читает и не удаляет файл Иванова.
        let err = w
            .ctx
            .attachments
            .open_for_read(id, &pe, ReadKind::File)
            .await
            .map(|_| ())
            .unwrap_err();
        assert!(matches!(err, AppError::NotFound { .. }), "{err:?}");
        let err = w.ctx.attachments.delete(&pe, id).await.unwrap_err();
        assert!(matches!(err, AppError::Forbidden), "{err:?}");
        // Админ без членства — отказ и на чтение, и на удаление.
        let err = w
            .ctx
            .attachments
            .open_for_read(id, &ad, ReadKind::File)
            .await
            .map(|_| ())
            .unwrap_err();
        assert!(matches!(err, AppError::Forbidden), "{err:?}");
        let err = w.ctx.attachments.delete(&ad, id).await.unwrap_err();
        assert!(matches!(err, AppError::Forbidden), "{err:?}");
        // Автор читает.
        w.ctx
            .attachments
            .open_for_read(id, &iv, ReadKind::File)
            .await
            .expect("author reads");

        // Через HTTP: чужой список пуст, у автора один файл.
        let ck_pe = cookie(&w.ctx, w.petrov, Role::Employee).await;
        let ck_iv = cookie(&w.ctx, w.ivanov, Role::Employee).await;
        let ck_ad = cookie(&w.ctx, w.admin, Role::Admin).await;
        let body = json!({ "parentKind": "im_draft", "parentId": w.conv });
        let (st, v) = post(&w.ctx, "attachments_list", &ck_pe, body.clone()).await;
        assert_eq!(st, StatusCode::OK, "{v}");
        assert_eq!(v["items"].as_array().unwrap().len(), 0, "{v}");
        let (st, v) = post(&w.ctx, "attachments_list", &ck_iv, body.clone()).await;
        assert_eq!(st, StatusCode::OK, "{v}");
        assert_eq!(v["items"].as_array().unwrap().len(), 1, "{v}");
        let (st, _) = post(&w.ctx, "attachments_list", &ck_ad, body).await;
        assert_eq!(st, StatusCode::FORBIDDEN);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_draft_list_returns_only_own_files() {
    timed!(async {
        let w = world().await;
        let iv = ident(w.ivanov, Role::Employee);
        let pe = ident(w.petrov, Role::Employee);
        put_png(&w.ctx, &iv, w.conv, 0).await;
        put_png(&w.ctx, &iv, w.conv, 1).await;
        put_png(&w.ctx, &pe, w.conv, 2).await;
        let l_iv = w.ctx.attachments.list(draft(w.conv), &iv).await.unwrap();
        let l_pe = w.ctx.attachments.list(draft(w.conv), &pe).await.unwrap();
        assert_eq!(l_iv.items.len(), 2);
        assert!(l_iv
            .items
            .iter()
            .all(|a| a.uploaded_by_id == Some(w.ivanov)));
        assert_eq!(l_pe.items.len(), 1);
        assert!(!l_pe.can_delete_any && !l_pe.can_manage_deleted);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_draft_left_member_cannot_upload() {
    timed!(async {
        let w = world().await;
        im_support::remove_member(&w.ctx, w.conv, w.petrov)
            .await
            .unwrap();
        let err = upload(
            &w.ctx,
            &ident(w.petrov, Role::Employee),
            draft(w.conv),
            "фото.png",
            &attachments_support::tiny_png(),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, AppError::Forbidden));
    })
}

/// IN-06: в диалог с отключённым собеседником отправить нельзя — загрузить в черновик тоже.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_draft_upload_forbidden_when_dialog_peer_disabled() {
    timed!(async {
        let w = world().await;
        let dialog =
            im_support::create_conversation(&w.ctx, w.ivanov, "dialog", None, &[w.sidorov])
                .await
                .unwrap();
        let iv = ident(w.ivanov, Role::Employee);
        upload(
            &w.ctx,
            &iv,
            draft(dialog),
            "фото.png",
            &attachments_support::tiny_png(),
        )
        .await
        .expect("собеседник активен: загрузка разрешена");
        let sid = w.sidorov;
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute("UPDATE users SET is_active = 0 WHERE id = ?1", [sid])
                    .map_err(map_rusqlite)?;
                Ok(())
            })
            .await
            .unwrap();
        let err = upload(
            &w.ctx,
            &iv,
            draft(dialog),
            "фото.png",
            &attachments_support::tiny_png(),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, AppError::Forbidden), "{err:?}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_draft_respects_size_limit_setting() {
    timed!(async {
        let w = world().await;
        w.ctx
            .writer
            .execute(|conn| {
                conn.execute(
                    "INSERT INTO app_settings (key, value, created_at_utc, updated_at_utc) \
                     VALUES ('attachment_max_bytes', '100', 1700000000, 1700000000) \
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![],
                )
                .map_err(map_rusqlite)?;
                Ok(())
            })
            .await
            .unwrap();
        let out = upload(
            &w.ctx,
            &ident(w.ivanov, Role::Employee),
            draft(w.conv),
            "большой.png",
            &attachments_support::png_sized(200, 200),
        )
        .await
        .unwrap();
        assert!(out.attachment.is_none());
        assert_eq!(out.reject_code.as_deref(), Some("too_large"));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_direct_upload_is_forbidden() {
    timed!(async {
        let w = world().await;
        let (mid, _) = seed_message_with_file(&w.ctx, w.conv, w.ivanov).await;
        for who in [ident(w.ivanov, Role::Employee), ident(w.admin, Role::Admin)] {
            let err = upload(
                &w.ctx,
                &who,
                message(mid),
                "фото.png",
                &attachments_support::tiny_png(),
            )
            .await
            .unwrap_err();
            assert!(matches!(err, AppError::Forbidden), "{err:?}");
        }
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_message_read_follows_visibility_window() {
    timed!(async {
        let w = world().await;
        let (mid, aid) = seed_message_with_file(&w.ctx, w.conv, w.ivanov).await;
        let iv = ident(w.ivanov, Role::Employee);
        let pe = ident(w.petrov, Role::Employee);
        let si = ident(w.sidorov, Role::Employee);
        let ad = ident(w.admin, Role::Admin);

        // Участники читают список; сторонний и админ без членства — нет.
        let l = w.ctx.attachments.list(message(mid), &pe).await.unwrap();
        assert_eq!(l.items.len(), 1);
        assert!(l.readonly);
        for who in [&si, &ad] {
            let err = w.ctx.attachments.list(message(mid), who).await.unwrap_err();
            assert!(matches!(err, AppError::Forbidden), "{err:?}");
        }

        // Новичок: visible_from_seq выше seq сообщения — окно закрыто.
        im_support::add_member(&w.ctx, w.conv, w.sidorov)
            .await
            .unwrap();
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE im_members SET visible_from_seq = 1000 \
                     WHERE conversation_id = ?1 AND user_id = ?2",
                    params![w.conv, w.sidorov],
                )
                .map_err(map_rusqlite)?;
                Ok(())
            })
            .await
            .unwrap();
        let err = w.ctx.attachments.list(message(mid), &si).await.unwrap_err();
        assert!(matches!(err, AppError::Forbidden), "{err:?}");

        // Вышедший ДО сообщения (left_seq < seq) — окно закрыто.
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE im_members SET visible_from_seq = 0, left_at_utc = 1, left_seq = 0 \
                     WHERE conversation_id = ?1 AND user_id = ?2",
                    params![w.conv, w.sidorov],
                )
                .map_err(map_rusqlite)?;
                Ok(())
            })
            .await
            .unwrap();
        let err = w.ctx.attachments.list(message(mid), &si).await.unwrap_err();
        assert!(matches!(err, AppError::Forbidden), "{err:?}");

        // Чтение файла участником в окне: авторизация проходит (blob в тесте
        // не создаётся, поэтому допустим NotFound на файл, но не Forbidden).
        let res = w
            .ctx
            .attachments
            .open_for_read(aid, &iv, ReadKind::File)
            .await;
        assert!(
            !matches!(res, Err(AppError::Forbidden)),
            "участник в окне не должен получать Forbidden"
        );
        let err = w
            .ctx
            .attachments
            .open_for_read(aid, &ad, ReadKind::File)
            .await
            .map(|_| ())
            .unwrap_err();
        assert!(matches!(err, AppError::Forbidden), "{err:?}");
    })
}

// ---------------------------------------------------------------- 55.4: аудио и видео

const MIB: usize = 1024 * 1024;

fn mp4(len: usize) -> Vec<u8> {
    let mut v = b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00mp42isom".to_vec();
    v.resize(len.max(v.len()), 0);
    v
}

fn mp3(len: usize) -> Vec<u8> {
    let mut v = b"ID3\x04\x00\x00\x00\x00\x00\x00".to_vec();
    v.resize(len.max(v.len()), 0);
    v
}

async fn upload_media(
    w: &World,
    who: &Identity,
    parent: ParentRef,
    name: &str,
    bytes: &[u8],
) -> AttachmentUploadDto {
    let svc = &w.ctx.attachments;
    svc.authorize_attach(who, parent).await.expect("authorize");
    let limit = svc.receive_limit(parent.kind).await.expect("limit");
    let mut staged = svc.begin_staging().expect("staging");
    if let Err(StageError::Reject(c)) = staged.write_chunk(bytes, limit) {
        return AttachmentUploadDto {
            attachment: None,
            reject_code: Some(c.as_code().to_string()),
        };
    }
    svc.ingest(who, parent, name, staged).await.expect("ingest")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_draft_accepts_media_and_marks_it_viewable() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        for (name, bytes, mime) in [
            ("запись.mp4", mp4(64), "video/mp4"),
            ("голос.mp3", mp3(64), "audio/mpeg"),
            // Имя тип не решает (D-01).
            ("фото.png", mp4(65), "video/mp4"),
        ] {
            let out = upload_media(&w, &who, draft(w.conv), name, &bytes).await;
            let a = out.attachment.unwrap_or_else(|| panic!("{name}"));
            assert_eq!(a.mime, mime, "{name}");
            assert!(a.viewable && !a.has_thumbnail, "{name}");
            let o = w
                .ctx
                .attachments
                .open_for_read(a.id, &who, ReadKind::File)
                .await
                .unwrap();
            assert!(o.inline, "{name}");
        }
        let mut avi = b"RIFF\x00\x00\x00\x00AVI LIST".to_vec();
        avi.resize(300, 0);
        let out = upload_media(&w, &who, draft(w.conv), "старое.mp4", &avi).await;
        assert_eq!(out.reject_code.as_deref(), Some("type_not_allowed"));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn media_is_refused_outside_chat() {
    timed!(async {
        let w = world().await;
        let author = w.ivanov;
        let request = w
            .ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO requests (request_type, status, requested_by_user_id, \
                        created_at_utc, updated_at_utc) VALUES ('free_form', 'open', ?1, 1, 1)",
                    params![author],
                )
                .map_err(map_rusqlite)?;
                Ok(conn.last_insert_rowid())
            })
            .await
            .expect("request");
        let parent = ParentRef {
            kind: ParentKind::Request,
            id: request,
        };
        let who = ident(w.admin, Role::Admin);
        for bytes in [mp4(64), mp3(64)] {
            let out = upload_media(&w, &who, parent, "запись.mp4", &bytes).await;
            assert_eq!(out.reject_code.as_deref(), Some("type_not_allowed"));
        }
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn video_and_general_limits_are_separate() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let ck_ad = cookie(&w.ctx, w.admin, Role::Admin).await;
        let ck_iv = cookie(&w.ctx, w.ivanov, Role::Employee).await;
        let set = |route: &'static str, mib: usize, ck: String| {
            let ctx = w.ctx.clone();
            async move {
                post(&ctx, route, &ck, json!({ "bytes": mib * MIB }))
                    .await
                    .0
            }
        };
        const VIDEO: &str = "attachments_set_video_limit";
        const GENERAL: &str = "attachments_set_limit";
        assert_eq!(set(VIDEO, 3, ck_iv.clone()).await, StatusCode::FORBIDDEN);
        assert_eq!(set(VIDEO, 0, ck_ad.clone()).await, StatusCode::BAD_REQUEST);
        assert_eq!(
            set(VIDEO, 501, ck_ad.clone()).await,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(set(VIDEO, 500, ck_ad.clone()).await, StatusCode::OK);

        // Видео можно больше, чем прочее.
        assert_eq!(set(GENERAL, 1, ck_ad.clone()).await, StatusCode::OK);
        assert_eq!(set(VIDEO, 3, ck_ad.clone()).await, StatusCode::OK);
        let d = draft(w.conv);
        let ok = upload_media(&w, &who, d, "в.mp4", &mp4(2 * MIB)).await;
        assert!(ok.attachment.is_some(), "{:?}", ok.reject_code);
        let big = upload_media(&w, &who, d, "в.mp4", &mp4(3 * MIB + 1)).await;
        assert_eq!(big.reject_code.as_deref(), Some("too_large"));
        // Аудио идёт по общему пределу, хотя приём разрешил больше.
        let audio = upload_media(&w, &who, d, "з.mp3", &mp3(2 * MIB)).await;
        assert_eq!(audio.reject_code.as_deref(), Some("too_large"));

        // Видео можно меньше, чем прочее.
        assert_eq!(set(GENERAL, 3, ck_ad.clone()).await, StatusCode::OK);
        assert_eq!(set(VIDEO, 1, ck_ad.clone()).await, StatusCode::OK);
        let small = upload_media(&w, &who, d, "в.mp4", &mp4(2 * MIB)).await;
        assert_eq!(small.reject_code.as_deref(), Some("too_large"));
        let audio = upload_media(&w, &who, d, "з.mp3", &mp3(2 * MIB)).await;
        assert!(audio.attachment.is_some(), "{:?}", audio.reject_code);

        let body = json!({ "parentKind": "im_draft", "parentId": w.conv });
        let (_, v) = post(&w.ctx, "attachments_list", &ck_iv, body).await;
        assert_eq!(v["maxSizeBytes"], 3 * MIB, "{v}");
        assert_eq!(v["maxVideoBytes"], MIB, "{v}");
        let (_, v) = post(&w.ctx, "attachments_get_limit", &ck_ad, json!({})).await;
        assert_eq!(v["maxVideoBytes"], MIB, "{v}");
        assert_eq!(v["ceilingVideoBytes"], 500 * MIB, "{v}");
    })
}

// ------------------------------------------------------ 55.4: место на диске и имена

fn blob_files(ctx: &AppCtx) -> usize {
    let conn = ctx.readers.acquire();
    let root = ctx.attachments.store().root().to_path_buf();
    let mut st = conn
        .prepare("SELECT DISTINCT content_hash FROM attachments")
        .unwrap();
    let known: Vec<String> = st
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let on_disk: Vec<String> = walk(&root);
    assert!(
        known.iter().all(|h| on_disk.contains(h)),
        "строка без файла"
    );
    on_disk.len()
}

/// Имена блобов: файлы в каталогах из двух символов.
fn walk(root: &std::path::Path) -> Vec<String> {
    std::fs::read_dir(root)
        .unwrap()
        .flatten()
        .filter(|d| d.file_name().len() == 2)
        .flat_map(|d| std::fs::read_dir(d.path()).unwrap().flatten())
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn removed_draft_file_leaves_the_disk_at_once() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let svc = &w.ctx.attachments;
        // Одно содержимое у двух авторов: файл живёт, пока на него ссылается хоть один.
        let mine = put_png(&w.ctx, &who, w.conv, 1).await.attachment.unwrap();
        let other = ident(w.petrov, Role::Employee);
        let his = put_png(&w.ctx, &other, w.conv, 1).await.attachment.unwrap();
        assert_eq!(blob_files(&w.ctx), 1);
        svc.delete(&who, mine.id).await.unwrap();
        assert_eq!(blob_files(&w.ctx), 1);
        svc.delete(&other, his.id).await.unwrap();
        assert_eq!(blob_files(&w.ctx), 0);
        // Добавление и удаление по кругу места не занимает.
        for n in 0..12 {
            let a = put_png(&w.ctx, &who, w.conv, n).await.attachment.unwrap();
            svc.delete(&who, a.id).await.unwrap();
        }
        assert_eq!(blob_files(&w.ctx), 0);
        let rows: i64 = w
            .ctx
            .readers
            .acquire()
            .query_row("SELECT COUNT(*) FROM attachments", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 0);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn admission_refuses_before_the_body_and_caps_parallel_uploads() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let other = ident(w.petrov, Role::Employee);
        let svc = &w.ctx.attachments;
        let d = draft(w.conv);
        let ticket = |a: Admission| match a {
            Admission::Accepted(t) => t,
            Admission::Rejected(c) => panic!("{}", c.as_code()),
        };
        let mut held = Vec::new();
        for _ in 0..3 {
            held.push(ticket(svc.admit_upload(&who, d, Some(1)).await.unwrap()));
        }
        let short = Duration::from_millis(200);
        let fourth = tokio::time::timeout(short, svc.admit_upload(&who, d, Some(1))).await;
        assert!(fourth.is_err(), "четвёртая ждёт места");
        // Чужие места не заняты.
        drop(ticket(svc.admit_upload(&other, d, Some(1)).await.unwrap()));
        held.pop();
        held.push(ticket(svc.admit_upload(&who, d, Some(1)).await.unwrap()));
        held.clear();

        let code = |a: Admission| match a {
            Admission::Accepted(_) => "accepted",
            Admission::Rejected(c) => c.as_code(),
        };
        // Слишком большой файл назван большим и при полном диске.
        let huge = svc.admit_upload(&who, d, Some(u64::MAX)).await.unwrap();
        assert_eq!(code(huge), "too_large");
        for n in 0..10 {
            assert!(put_png(&w.ctx, &who, w.conv, n).await.attachment.is_some());
        }
        let full = svc.admit_upload(&who, d, Some(1)).await.unwrap();
        assert_eq!(code(full), "too_many");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn name_and_type_agree_and_office_keeps_the_general_limit() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let d = draft(w.conv);
        for (name, stored) in [
            ("запись.hta", "запись.hta.mp3"),
            ("запись.bat", "запись.bat.mp3"),
            ("запись.js", "запись.js.mp3"),
            ("запись.MP3", "запись.MP3"),
        ] {
            let a = upload_media(&w, &who, d, name, &mp3(64)).await.attachment;
            assert_eq!(a.unwrap().original_name, stored);
        }
        // Звук без картинки в MP4 с общей маркой: аудио и общий предел.
        let ck = cookie(&w.ctx, w.admin, Role::Admin).await;
        for (route, mib) in [
            ("attachments_set_limit", 1),
            ("attachments_set_video_limit", 5),
        ] {
            let (st, _) = post(&w.ctx, route, &ck, json!({ "bytes": mib * MIB })).await;
            assert_eq!(st, StatusCode::OK);
        }
        let voice = |len: usize| {
            let bx = |name: &[u8; 4], body: &[u8]| {
                let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
                v.extend_from_slice(name);
                v.extend_from_slice(body);
                v
            };
            let hdlr = bx(b"hdlr", b"\0\0\0\0\0\0\0\0soun\0\0\0\0");
            let moov = bx(b"moov", &bx(b"trak", &bx(b"mdia", &hdlr)));
            [
                bx(b"ftyp", b"mp42\0\0\0\0mp42isom"),
                bx(b"mdat", &vec![0; len]),
                moov,
            ]
            .concat()
        };
        let a = upload_media(&w, &who, d, "голос.m4a", &voice(1000)).await;
        let a = a.attachment.unwrap();
        assert_eq!(
            (a.mime.as_str(), a.original_name.as_str()),
            ("audio/mp4", "голос.m4a")
        );
        let big = upload_media(&w, &who, d, "голос.m4a", &voice(2 * MIB)).await;
        assert_eq!(big.reject_code.as_deref(), Some("too_large"));

        // Файл Office целиком читается в память: предел общий, а не для видео.
        let ole = |len: usize| {
            let mut v = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
            v.resize(len, 0);
            v
        };
        let over = upload_media(&w, &who, d, "отчёт.doc", &ole(2 * MIB)).await;
        assert_eq!(over.reject_code.as_deref(), Some("too_large"));
        let under = upload_media(&w, &who, d, "отчёт.doc", &ole(1000)).await;
        assert_eq!(under.reject_code.as_deref(), Some("type_not_allowed"));

        // T-55.4-23: прежнее и новое значение предела и кто его сменил.
        let log = |key: &str| -> Vec<(Option<i64>, Option<String>, String)> {
            let conn = w.ctx.readers.acquire();
            let mut st = conn
                .prepare(
                    "SELECT user_id, json_extract(before_json, '$.' || ?1), \
                            json_extract(after_json, '$.' || ?1) FROM audit_log \
                     WHERE entity_type = 'app_setting' \
                       AND json_extract(after_json, '$.' || ?1) IS NOT NULL ORDER BY id",
                )
                .unwrap();
            let rows = st
                .query_map([key], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .unwrap();
            rows.map(Result::unwrap).collect()
        };
        let set = json!({ "bytes": 2 * MIB });
        for _ in 0..2 {
            post(&w.ctx, "attachments_set_video_limit", &ck, set.clone()).await;
        }
        let (one, two, five) = (MIB, 2 * MIB, 5 * MIB);
        assert_eq!(
            log("attachment_video_max_bytes"),
            [
                (Some(w.admin), None, five.to_string()),
                (Some(w.admin), Some(five.to_string()), two.to_string()),
            ]
        );
        assert_eq!(
            log("attachment_max_bytes"),
            [(Some(w.admin), None, one.to_string())]
        );
    })
}

/// Клиент замолчал посреди файла или шлёт по байту: приём кончается сам и освобождает место в очереди.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn silent_upload_is_dropped_and_frees_the_slot() {
    use axum::extract::{FromRequest, Multipart};
    use futures_util::StreamExt;
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let head =
            "--x\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.mp4\"\r\n\r\nabc";
        let hung = |n: usize| {
            let (ctx, who, conv) = (w.ctx.clone(), who.clone(), w.conv);
            async move {
                let rest = futures_util::stream::unfold((), move |()| async move {
                    if n.is_multiple_of(2) {
                        std::future::pending::<()>().await;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                    Some((Ok("z"), ()))
                });
                let body = futures_util::stream::iter([Ok::<_, std::io::Error>(head)]).chain(rest);
                let req = axum::http::Request::post("/")
                    .header("content-type", "multipart/form-data; boundary=x")
                    .body(axum::body::Body::from_stream(body))
                    .unwrap();
                let form = Multipart::from_request(req, &()).await.unwrap();
                trackly_app::http::attachments::receive_upload(
                    &ctx,
                    &who,
                    "im_draft".into(),
                    conv,
                    None,
                    form,
                    Duration::from_millis(200),
                )
                .await
            }
        };
        // Больше, чем мест: последние дождались, пока зависшие уйдут.
        let all = futures_util::future::join_all((0..5).map(hung)).await;
        assert!(all.iter().all(|r| r.is_err()));
        assert!(put_png(&w.ctx, &who, w.conv, 1).await.attachment.is_some());
    })
}

/// Миниатюру убрали между подготовкой файла и его строкой: после приёма она есть снова.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn photo_gets_its_thumbnail_back() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        // Содержимое одно, поэтому второй приём идёт поверх удаления первого.
        for _ in 0..15 {
            let a = put_png(&w.ctx, &who, w.conv, 1).await.attachment.unwrap();
            let (gone, b) = tokio::join!(
                w.ctx.attachments.delete(&who, a.id),
                put_png(&w.ctx, &who, w.conv, 1)
            );
            gone.unwrap();
            let b = b.attachment.unwrap();
            let thumb = w
                .ctx
                .attachments
                .open_for_read(b.id, &who, ReadKind::Thumb)
                .await
                .expect("миниатюра");
            assert!(thumb.path.is_file());
            w.ctx.attachments.delete(&who, b.id).await.unwrap();
        }
    })
}
