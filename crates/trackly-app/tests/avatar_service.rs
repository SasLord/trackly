//! Сервис аватарок (55.3-06): файлы, событие, стирание, аудит, сбои.

mod avatar_support;

use std::time::{Duration, SystemTime};

use avatar_support as fx;
use rusqlite::params;
use trackly_app::context::AppCtx;
use trackly_app::dto::auth::{UserNew, UserPatch};
use trackly_app::services::avatar_media::CropParams;
use trackly_app::services::avatar_store::AvatarKind;
use trackly_app::services::supervisor::run_supervisor;
use trackly_core::auth::{Identity, Role};
use trackly_core::error::AppError;

async fn env() -> (AppCtx, tempfile::TempDir, i64, Identity) {
    let (ctx, dir) = fx::make_test_ctx().await;
    let id = fx::seed_user(&ctx, "ava_owner", "Петров П.П.", Role::Employee).await;
    (ctx, dir, id, fx::ident(id, Role::Employee))
}

async fn put(ctx: &AppCtx, who: &Identity, target: Option<i64>) -> (String, i64) {
    fx::saved(
        ctx.avatars
            .save(who, target, fx::photo(), None, fx::top_left())
            .await
            .expect("save"),
    )
}

/// Цвет середины копии `Large`.
async fn large_color(ctx: &AppCtx, who: &Identity, user: i64, key: &str) -> [u8; 3] {
    let path = ctx
        .avatars
        .open_for_read(who, user, key, AvatarKind::Large)
        .await
        .expect("large");
    let img = image::open(path).expect("decode").to_rgb8();
    assert_eq!(img.dimensions(), (512, 512));
    img.get_pixel(256, 256).0
}

fn assert_color(got: [u8; 3], want: [u8; 3]) {
    assert!(
        got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 12),
        "{got:?} вместо {want:?}"
    );
}

/// `(действие, исполнитель, есть ли полезная нагрузка)`.
async fn audit(ctx: &AppCtx, user: i64) -> Vec<(String, Option<i64>, bool)> {
    let readers = ctx.readers.clone();
    tokio::task::spawn_blocking(move || {
        let conn = readers.acquire();
        let mut st = conn
            .prepare(
                "SELECT action, user_id, COALESCE(before_json, after_json, payload_json) \
                 IS NOT NULL FROM audit_log WHERE entity_type = 'user' AND entity_id = ?1 \
                 AND action LIKE 'custom:avatar%' ORDER BY id",
            )
            .unwrap();
        let rows = st
            .query_map(params![user], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        rows
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn set_replace_and_delete_keep_only_current_files() {
    let (ctx, _dir, id, who) = env().await;
    let mut rx = ctx.ws_broadcast.subscribe();

    let (first, rev1) = put(&ctx, &who, None).await;
    assert_eq!(fx::files(&ctx), fx::files_of(&first));
    assert_eq!(fx::changes(&mut rx), [(id, rev1, Some(first.clone()))]);

    let (second, rev2) = put(&ctx, &who, None).await;
    assert_ne!(first, second);
    assert!(rev2 > rev1);
    assert_eq!(fx::files(&ctx), fx::files_of(&second), "прежние стёрты");
    assert_eq!(fx::changes(&mut rx), [(id, rev2, Some(second.clone()))]);
    // Адрес прежнего фото больше не работает.
    let old = ctx
        .avatars
        .open_for_read(&who, id, &first, AvatarKind::Small)
        .await;
    assert!(matches!(old, Err(AppError::NotFound { .. })), "{old:?}");

    let gone = ctx.avatars.delete(&who, None).await.unwrap();
    assert_eq!((gone.reject_code, gone.version), (None, None));
    let rev3 = gone.rev.unwrap();
    assert!(rev3 > rev2);
    assert!(fx::files(&ctx).is_empty());
    assert_eq!(fx::changes(&mut rx), [(id, rev3, None)]);
    let snap = ctx.avatars.snapshot(&who).await.unwrap();
    assert_eq!(snap.items.len(), 1, "строка стёртого фото остаётся");
    assert_eq!((snap.items[0].rev, &snap.items[0].version), (rev3, &None));

    // Повторное удаление ничего не меняет.
    let again = ctx.avatars.delete(&who, None).await.unwrap();
    assert_eq!((again.reject_code, again.rev), (None, Some(rev3)));
    assert!(fx::changes(&mut rx).is_empty());
    assert_eq!(audit(&ctx, id).await.len(), 3);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn deleting_a_photo_never_set_is_a_quiet_success() {
    let (ctx, _dir, id, who) = env().await;
    let mut rx = ctx.ws_broadcast.subscribe();
    let dto = ctx
        .avatars
        .delete(&Identity::trusted_admin(), Some(id))
        .await
        .unwrap();
    assert_eq!((dto.reject_code, dto.rev, dto.version), (None, None, None));
    assert!(fx::changes(&mut rx).is_empty());
    assert_eq!(fx::row(&ctx, id).await, None, "ни rev, ни уведомления");
    assert!(ctx.avatars.snapshot(&who).await.unwrap().items.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn crop_set_shows_another_corner_and_keeps_the_source() {
    let (ctx, _dir, id, who) = env().await;
    let (first, rev1) = put(&ctx, &who, None).await;
    assert_color(
        large_color(&ctx, &who, id, &first).await,
        fx::images::CORNERS[0],
    );
    let source = |key: String| {
        let (ctx, who) = (ctx.clone(), who.clone());
        async move {
            let path = ctx
                .avatars
                .open_for_read(&who, id, &key, AvatarKind::Source)
                .await
                .expect("source");
            std::fs::read(path).unwrap()
        }
    };
    let before = source(first.clone()).await;
    let mut rx = ctx.ws_broadcast.subscribe();

    // Стороны после поворота 320x480, поэтому доли переставлены.
    let turned = CropParams {
        cx: 0.75,
        cy: 0.85,
        size: 0.4,
        rotation: 90,
    };
    let (second, rev2) = fx::saved(
        ctx.avatars
            .crop_set(&who, None, first.clone(), turned)
            .await
            .unwrap(),
    );
    assert_ne!(first, second);
    assert_eq!(rev2, rev1 + 1);
    // После поворота на 90 по часовой справа внизу правый верхний угол фото.
    assert_color(
        large_color(&ctx, &who, id, &second).await,
        fx::images::CORNERS[1],
    );
    assert_eq!(source(second.clone()).await, before);
    assert_eq!(fx::files(&ctx), fx::files_of(&second));
    assert_eq!(fx::changes(&mut rx), [(id, rev2, Some(second.clone()))]);

    let got = ctx.avatars.crop_get(&who, None).await.unwrap();
    assert_eq!(got.version.as_deref(), Some(second.as_str()));
    assert_eq!(
        (got.cx, got.cy, got.size, got.rotation),
        (turned.cx, turned.cy, turned.size, turned.rotation)
    );

    // Правка по старой версии: фото уже другое.
    let stale = ctx
        .avatars
        .crop_set(&who, None, first, fx::top_left())
        .await
        .unwrap();
    assert_eq!(stale.reject_code.as_deref(), Some("source_missing"));
    // Неверный кадр — ошибка ввода, фото прежнее.
    let bad = CropParams {
        cx: 0.0,
        ..fx::top_left()
    };
    let err = ctx.avatars.crop_set(&who, None, second.clone(), bad).await;
    assert!(
        matches!(&err, Err(AppError::Validation { field, .. }) if field == "crop"),
        "{err:?}"
    );
    assert_eq!(fx::files(&ctx), fx::files_of(&second));

    // Файл исходника пропал с диска.
    let path = ctx.avatars.store().path(&second, AvatarKind::Source);
    std::fs::remove_file(path.unwrap()).unwrap();
    let lost = ctx
        .avatars
        .crop_set(&who, None, second, fx::top_left())
        .await
        .unwrap();
    assert_eq!(lost.reject_code.as_deref(), Some("source_missing"));
    assert!(fx::changes(&mut rx).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unsuitable_file_and_missing_photo_give_codes() {
    let (ctx, _dir, _id, who) = env().await;
    for (bytes, code) in [
        (fx::images::tiny_gif(), "gif"),
        (fx::images::tiny_png(), "too_small"),
        (Vec::new(), "empty"),
    ] {
        let dto = ctx
            .avatars
            .save(&who, None, bytes, None, fx::top_left())
            .await
            .unwrap();
        assert_eq!(dto.reject_code.as_deref(), Some(code));
    }
    let crop = ctx.avatars.crop_get(&who, None).await.unwrap();
    assert_eq!(crop.reject_code.as_deref(), Some("source_missing"));
    assert!(fx::files(&ctx).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failed_transaction_leaves_the_previous_photo() {
    let (ctx, _dir, id, who) = env().await;
    let (key, rev) = put(&ctx, &who, None).await;
    let mut rx = ctx.ws_broadcast.subscribe();
    // Сбой на последнем шаге транзакции, после смены строки.
    fx::sql(
        &ctx,
        "CREATE TRIGGER test_avatar_fail BEFORE INSERT ON audit_log \
         WHEN NEW.action LIKE 'custom:avatar%' \
         BEGIN SELECT RAISE(ABORT, 'test'); END;",
    )
    .await;
    let save = ctx
        .avatars
        .save(&who, None, fx::photo(), None, fx::top_left())
        .await;
    assert!(save.is_err(), "{save:?}");
    let delete = ctx.avatars.delete(&who, None).await;
    assert!(delete.is_err(), "{delete:?}");
    assert_eq!(fx::files(&ctx), fx::files_of(&key));
    assert_eq!(fx::row(&ctx, id).await, Some((rev, Some(key), None)));
    assert!(fx::changes(&mut rx).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unusable_directory_gives_storage_code() {
    let (ctx, _dir, id, who) = env().await;
    let root = ctx.avatars.store().root().to_path_buf();
    // Уборка при старте идёт в фоне: читает каталог (на Windows его имя тогда занято)
    // или создаёт его заново. Поэтому замена файлом повторяется.
    let mut tries = 0;
    loop {
        let _ = std::fs::remove_dir(&root);
        match std::fs::write(&root, b"file instead of a directory") {
            Ok(()) => break,
            Err(e) => assert!(tries < 100, "{e}"),
        }
        tries += 1;
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let mut rx = ctx.ws_broadcast.subscribe();
    let dto = ctx
        .avatars
        .save(&who, None, fx::photo(), None, fx::top_left())
        .await
        .unwrap();
    assert_eq!(dto.reject_code.as_deref(), Some("storage"));
    assert_eq!(fx::row(&ctx, id).await, None);
    assert!(fx::changes(&mut rx).is_empty());
}

/// Занимает писателя до сигнала, затем выполняет `then`.
async fn hold_writer(
    ctx: &AppCtx,
    then: &'static str,
) -> (std::sync::mpsc::Sender<()>, tokio::task::JoinHandle<()>) {
    let (release, gate) = std::sync::mpsc::channel::<()>();
    let (started, is_held) = tokio::sync::oneshot::channel::<()>();
    let writer = ctx.writer.clone();
    let held = tokio::spawn(async move {
        writer
            .execute(move |conn| {
                let _ = started.send(());
                gate.recv_timeout(Duration::from_secs(30)).expect("release");
                conn.execute_batch(then).expect("then");
                Ok(())
            })
            .await
            .expect("held job");
    });
    is_held.await.expect("writer is held");
    (release, held)
}

/// Ждёт шести файлов: прежнее фото и новое, ждущее транзакции.
async fn wait_for_new_files(ctx: &AppCtx) {
    let ready = || {
        fx::files(ctx)
            .iter()
            .filter(|n| n.ends_with(".jpg"))
            .count()
            >= 6
    };
    tokio::time::timeout(Duration::from_secs(20), async {
        while !ready() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("новые файлы записаны до транзакции");
}

/// Фото удалили, пока готовился новый кадр: правка его не воскрешает.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn crop_set_does_not_revive_a_photo_deleted_meanwhile() {
    let (ctx, _dir, id, who) = env().await;
    let (key, rev) = put(&ctx, &who, None).await;
    let mut rx = ctx.ws_broadcast.subscribe();
    let (release, held) = hold_writer(
        &ctx,
        "UPDATE user_avatars SET file_key = NULL, rev = rev + 1",
    )
    .await;
    let request = {
        let (ctx, who, key) = (ctx.clone(), who.clone(), key.clone());
        tokio::spawn(async move {
            ctx.avatars
                .crop_set(&who, None, key, fx::bottom_right())
                .await
        })
    };
    wait_for_new_files(&ctx).await;
    release.send(()).unwrap();
    held.await.unwrap();
    let dto = request.await.unwrap().unwrap();
    assert_eq!(dto.reject_code.as_deref(), Some("source_missing"));
    assert_eq!(fx::row(&ctx, id).await, Some((rev + 1, None, None)));
    assert_eq!(fx::files(&ctx), fx::files_of(&key), "новых файлов нет");
    assert!(fx::changes(&mut rx).is_empty());
}

/// Клиент отключился, пока сервер ждёт писателя: замена доходит до конца.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancelled_request_still_finishes_the_replacement() {
    let (ctx, _dir, id, who) = env().await;
    let (old, _) = put(&ctx, &who, None).await;
    let mut rx = ctx.ws_broadcast.subscribe();

    let (release, held) = hold_writer(&ctx, "").await;
    let request = {
        let (ctx, who) = (ctx.clone(), who.clone());
        tokio::spawn(async move {
            ctx.avatars
                .save(&who, None, fx::photo(), None, fx::top_left())
                .await
        })
    };
    wait_for_new_files(&ctx).await;
    request.abort();
    assert!(request.await.unwrap_err().is_cancelled());
    release.send(()).unwrap();
    held.await.unwrap();

    let new = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let Some((user, _, version)) = fx::changes(&mut rx).pop() {
                assert_eq!(user, id);
                break version.unwrap();
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("событие");
    assert_ne!(new, old);
    assert_eq!(fx::files(&ctx), fx::files_of(&new));
}

/// D-17: блокировка, удаление и восстановление аватарку не трогают.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn blocked_deleted_and_restored_user_keeps_the_photo() {
    let (ctx, _dir) = fx::make_test_ctx().await;
    let admin = Identity::trusted_admin();
    let new_user = || UserNew {
        login: "ava_restored".to_string(),
        full_name: "Сидоров С.С.".to_string(),
        password: "password123".to_string(),
        role: "employee".to_string(),
        email: None,
    };
    let user = ctx.auth.create_user(new_user(), &admin).await.unwrap();
    let id = user.id;
    let (key, rev) = put(&ctx, &fx::ident(id, Role::Employee), None).await;

    let check = |stage: &'static str| {
        let (ctx, admin, key) = (ctx.clone(), admin.clone(), key.clone());
        async move {
            let snap = ctx.avatars.snapshot(&admin).await.unwrap();
            let item = snap.items.iter().find(|i| i.user_id == id).expect(stage);
            assert_eq!((item.rev, item.version.as_ref()), (rev, Some(&key)));
            ctx.avatars
                .open_for_read(&admin, id, &key, AvatarKind::Small)
                .await
                .expect(stage);
        }
    };
    let patch = UserPatch {
        full_name: None,
        role: None,
        email: None,
        is_active: Some(false),
        password: None,
    };
    let blocked = ctx
        .auth
        .update_user(id, user.version, patch, &admin)
        .await
        .unwrap();
    check("заблокирован").await;
    ctx.auth
        .delete_user(id, blocked.version, &admin)
        .await
        .unwrap();
    check("удалён").await;
    let restored = ctx.auth.create_user(new_user(), &admin).await.unwrap();
    assert_eq!(restored.id, id, "восстановлена та же строка");
    check("восстановлен").await;
}

/// Аудит с исполнителем и D-20: уведомление только о чужом действии.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn audit_names_the_actor_and_notice_is_for_foreign_actions_only() {
    let (ctx, _dir, id, who) = env().await;
    let admin_id = fx::seed_user(&ctx, "ava_admin", "Иванов И.И.", Role::Admin).await;
    let admin = fx::ident(admin_id, Role::Admin);
    let notice = || async { fx::row(&ctx, id).await.unwrap().2 };

    put(&ctx, &admin, Some(id)).await;
    assert_eq!(notice().await.as_deref(), Some("changed"));
    let (key, _) = put(&ctx, &who, None).await;
    assert_eq!(notice().await, None, "своё действие снимает уведомление");
    fx::saved(
        ctx.avatars
            .crop_set(&admin, Some(id), key, fx::bottom_right())
            .await
            .unwrap(),
    );
    assert_eq!(notice().await.as_deref(), Some("changed"));
    ctx.avatars.delete(&admin, Some(id)).await.unwrap();
    assert_eq!(notice().await.as_deref(), Some("deleted"));
    // Администратор меняет собственное фото.
    put(&ctx, &admin, None).await;
    assert_eq!(fx::row(&ctx, admin_id).await.unwrap().2, None);

    let changed = |by: i64| ("custom:avatar_changed".to_string(), Some(by), false);
    assert_eq!(
        audit(&ctx, id).await,
        [
            changed(admin_id),
            changed(id),
            changed(admin_id),
            ("custom:avatar_deleted".to_string(), Some(admin_id), false),
        ]
    );
}

/// Состаривает все файлы каталога аватарок.
fn age_files(ctx: &AppCtx, by: Duration) {
    let root = ctx.avatars.store().root();
    for name in fx::files(ctx) {
        std::fs::File::options()
            .write(true)
            .open(root.join(name))
            .unwrap()
            .set_modified(SystemTime::now() - by)
            .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn startup_sweeps_old_orphans_and_keeps_live_photos() {
    let (ctx, dir, _, who) = env().await;
    let (live, _) = put(&ctx, &who, None).await;
    let store = ctx.avatars.store().clone();
    let (old, young) = ("a".repeat(32), "b".repeat(32));
    store.write(&old, b"1", b"2", b"3").unwrap();
    age_files(&ctx, Duration::from_secs(2 * 3600));
    store.write(&young, b"1", b"2", b"3").unwrap();
    drop(ctx);

    let paths = trackly_infra::Paths::resolve_for_exe_dir(dir.path().to_path_buf()).unwrap();
    let (_, guard) = tracing_appender::non_blocking(std::io::sink());
    let ctx = AppCtx::build(paths, trackly_infra::AppConfig::default(), guard)
        .await
        .unwrap();
    let mut expected = [fx::files_of(&live), fx::files_of(&young)].concat();
    expected.sort();
    tokio::time::timeout(Duration::from_secs(10), async {
        while fx::files(&ctx) != expected {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("после старта: {:?}", fx::files(&ctx)));
    // Повторная уборка живое фото тоже не трогает.
    assert_eq!(ctx.avatars.sweep_orphans().await.unwrap(), 0);
    assert_eq!(fx::files(&ctx), expected);
}

/// Фото, которое не удалось стереть, убирает работающий планировщик, без перезапуска.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn supervisor_sweeps_leftovers_and_spares_live_and_fresh_files() {
    let (ctx, _dir, _, who) = env().await;
    let (live, _) = put(&ctx, &who, None).await;
    let store = ctx.avatars.store().clone();
    let (old, young) = ("a".repeat(32), "b".repeat(32));
    store.write(&old, b"1", b"2", b"3").unwrap();
    // Уборка при старте за это время прошла: свежие файлы она пропустила.
    tokio::time::sleep(Duration::from_millis(500)).await;
    age_files(&ctx, Duration::from_secs(2 * 3600));
    store.write(&young, b"1", b"2", b"3").unwrap();

    let supervisor = tokio::spawn(run_supervisor(ctx.clone()));
    let mut expected = [fx::files_of(&live), fx::files_of(&young)].concat();
    expected.sort();
    tokio::time::timeout(Duration::from_secs(10), async {
        while fx::files(&ctx) != expected {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("после уборки: {:?}", fx::files(&ctx)));
    ctx.shutdown.cancel();
    let _ = supervisor.await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sweep_deletes_nothing_when_live_keys_are_unreadable() {
    let (ctx, _dir, _, who) = env().await;
    put(&ctx, &who, None).await;
    ctx.avatars
        .store()
        .write(&"a".repeat(32), b"1", b"2", b"3")
        .unwrap();
    age_files(&ctx, Duration::from_secs(2 * 3600));
    let before = fx::files(&ctx);
    fx::sql(&ctx, "ALTER TABLE user_avatars RENAME TO hidden_avatars").await;
    assert!(ctx.avatars.sweep_orphans().await.is_err());
    assert_eq!(fx::files(&ctx), before);
}

fn sorted(keys: &[&str]) -> Vec<String> {
    let mut v: Vec<_> = keys.iter().flat_map(|k| fx::files_of(k)).collect();
    v.sort();
    v
}

/// S-02: другая база делает копии в папку этой. Уборка не стирает её фото, а своё
/// стёртое убирает (D-18). Копий не стало — чужие файлы снова сироты.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sweep_spares_photos_backed_up_by_another_database() {
    let old = Duration::from_secs(2 * 3600);
    let (ctx, dir, _, who) = env().await;
    let (erased, _) = put(&ctx, &who, None).await;
    let (live, _) = put(&ctx, &who, None).await;
    ctx.avatars
        .store()
        .write(&erased, b"1", b"2", b"3")
        .unwrap();

    let (other, _other_dir, _, other_who) = env().await;
    let (foreign, _) = put(&other, &other_who, None).await;
    let copy = other
        .backup
        .run_backup(dir.path().to_str().unwrap())
        .await
        .unwrap()
        .file_path;
    age_files(&ctx, old);
    assert_eq!(fx::files(&ctx), sorted(&[&erased, &live, &foreign]));

    assert_eq!(ctx.avatars.sweep_orphans().await.unwrap(), 3);
    assert_eq!(fx::files(&ctx), sorted(&[&live, &foreign]));

    std::fs::remove_file(copy).unwrap();
    assert_eq!(ctx.avatars.sweep_orphans().await.unwrap(), 3);
    assert_eq!(fx::files(&ctx), sorted(&[&live]));
}

/// S-02: рядом лежит сама другая база, под любым именем.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sweep_spares_photos_next_to_another_database() {
    let (ctx, dir, _, who) = env().await;
    let (live, _) = put(&ctx, &who, None).await;
    let foreign = "a".repeat(32);
    ctx.avatars
        .store()
        .write(&foreign, b"1", b"2", b"3")
        .unwrap();
    age_files(&ctx, Duration::from_secs(2 * 3600));

    let (other, _other_dir, _, _) = env().await;
    let neighbour = dir.path().join("second.db");
    other.backup.backup_to_path(&neighbour).await.unwrap();
    assert_eq!(ctx.avatars.sweep_orphans().await.unwrap(), 0);
    assert_eq!(fx::files(&ctx), sorted(&[&live, &foreign]));

    std::fs::remove_file(neighbour).unwrap();
    assert_eq!(ctx.avatars.sweep_orphans().await.unwrap(), 3);
}
