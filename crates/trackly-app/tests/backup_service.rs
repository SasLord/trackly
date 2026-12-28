// audit_log.action for cartridge install = 'custom:install' (verified in CartridgeTransitionOp::audit_action)
//
//! Backup service integration tests — Phase 7 Plan 02 (GREEN).
//!
//! Covers SET-05 (manual backup) and SET-05 auto-backup:
//!   - Manual backup copies DB file to configured backup_folder
//!   - SQLite integrity_check is run on the copy before declaring success
//!   - UNC paths (\\server\share) are rejected with a validation error
//!   - Retention policy prunes oldest copies when count exceeds retention limit

mod avatar_support;

use std::sync::Arc;
use std::time::Duration;

use trackly_app::context::AppCtx;
use trackly_app::dto::reports::BackupConfigPatch;
use trackly_app::services::avatar_store::AvatarStore;
use trackly_app::services::supervisor::{run_supervisor, seed_supervisor_tasks};
use trackly_app::services::BackupService;
use trackly_core::auth::{Identity, Role};
use trackly_core::primitives::clock::Clock;
use trackly_infra::clock_impl::SystemClock;
use trackly_infra::test_support::test_writer_and_readers;

fn make_backup_service() -> (BackupService, tempfile::TempDir) {
    let (writer, readers, dir) = test_writer_and_readers();
    let clock: Arc<dyn Clock + Send + Sync> = Arc::new(SystemClock);
    let db_path = dir.path().join("test.db");
    let svc = BackupService::new(writer, readers, clock, db_path);
    (svc, dir)
}

fn admin_caller() -> Identity {
    Identity::trusted_admin()
}

/// Verify that a manual backup creates a file in backup_folder and passes integrity_check.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn backup_manual_creates_file_and_passes_integrity_check() {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (svc, dir) = make_backup_service();

        // Создаём папку для бэкапов внутри tempdir
        let backup_dir = dir.path().join("backups");
        std::fs::create_dir_all(&backup_dir).expect("create backup dir");

        let result = svc
            .run_backup(backup_dir.to_str().expect("backup_dir utf8"))
            .await
            .expect("run_backup should succeed");

        // Файл должен существовать
        let backup_file = std::path::Path::new(&result.file_path);
        assert!(
            backup_file.exists(),
            "backup file must exist at {}",
            result.file_path
        );

        // timestamp должен быть разумным
        assert!(result.timestamp_utc > 0, "timestamp_utc must be positive");

        // Имя файла должно содержать trackly-backup
        let filename = backup_file
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        assert!(
            filename.starts_with("trackly-backup-") && filename.ends_with(".db"),
            "backup filename must match pattern: {filename}"
        );
    })
    .await
    .expect("backup_manual_creates_file_and_passes_integrity_check budget")
}

/// Verify that UNC backup_folder paths are rejected.
///
/// Per PATTERNS.md: UNC path = starts with r"\\" (two backslashes).
/// Decision recorded: Plan 01-02 — "UNC rejection via simple starts_with(r"\\\\") prefix check".
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn backup_unc_path_rejected() {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (svc, _dir) = make_backup_service();

        // UNC с двойным обратным слешем
        let result_backslash = svc.run_backup("\\\\server\\share\\backups").await;
        assert!(
            result_backslash.is_err(),
            "UNC path with \\\\ should be rejected"
        );
        match result_backslash {
            Err(trackly_core::error::AppError::Validation { field, .. }) => {
                assert_eq!(field, "path", "field должен быть 'path'");
            }
            other => panic!("ожидали Validation для UNC-пути, получили: {other:?}"),
        }

        // UNC с двойным прямым слешем
        let result_slash = svc.run_backup("//server/share/backups").await;
        assert!(result_slash.is_err(), "UNC path with // should be rejected");
        match result_slash {
            Err(trackly_core::error::AppError::Validation { field, .. }) => {
                assert_eq!(field, "path", "field должен быть 'path'");
            }
            other => panic!("ожидали Validation для //-пути, получили: {other:?}"),
        }
    })
    .await
    .expect("backup_unc_path_rejected budget")
}

/// Verify that backup config can be read and written via app_settings.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn backup_config_set_and_get() {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (svc, dir) = make_backup_service();
        let caller = admin_caller();

        // Дефолтная конфигурация
        let initial_config = svc.get_config().await.expect("get_config initial");
        assert_eq!(initial_config.schedule, "disabled");
        assert_eq!(initial_config.retention, 7);
        assert!(initial_config.backup_folder.is_none());

        // Сохраняем конфигурацию
        let backup_dir = dir.path().join("auto_backups");
        let patch = BackupConfigPatch {
            backup_folder: Some(backup_dir.to_str().expect("utf8").to_string()),
            schedule: Some("daily".to_string()),
            retention: Some(14),
        };
        svc.set_config(&caller, patch).await.expect("set_config");

        // Проверяем сохранённую конфигурацию
        let updated_config = svc.get_config().await.expect("get_config updated");
        assert!(updated_config.backup_folder.is_some());
        assert_eq!(updated_config.schedule, "daily");
        assert_eq!(updated_config.retention, 14);
    })
    .await
    .expect("backup_config_set_and_get budget")
}

/// Verify that retention policy prunes oldest copies when count exceeds retention limit.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn backup_retention_prunes_oldest() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let (svc, dir) = make_backup_service();
        let caller = admin_caller();

        let backup_dir = dir.path().join("retention_test");
        std::fs::create_dir_all(&backup_dir).expect("create backup dir");

        // Устанавливаем retention = 2
        svc.set_config(
            &caller,
            BackupConfigPatch {
                backup_folder: Some(backup_dir.to_str().expect("utf8").to_string()),
                schedule: None,
                retention: Some(2),
            },
        )
        .await
        .expect("set_config retention=2");

        // Создаём 3 бэкапа — 3-й должен вытолкнуть первый
        // Нужно немного подождать между бэкапами чтобы mtime различались
        for i in 0..3 {
            // Создаём fake-бэкап напрямую (разные mtime через sleep)
            let fake_path = backup_dir.join(format!("trackly-backup-{}.db", 1_000_000 + i));
            #[allow(clippy::disallowed_methods)]
            // OK in tests: just fabricating fixture files, not a real DB backup
            std::fs::copy(dir.path().join("test.db"), &fake_path).expect("copy fake backup");
            // Убеждаемся в разнице mtime через небольшую задержку
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        // Запускаем реальный бэкап — он тоже должен применить retention
        let result = svc
            .run_backup(backup_dir.to_str().expect("utf8"))
            .await
            .expect("run_backup");
        assert!(!result.file_path.is_empty());

        // В директории должно быть не более retention (2) файлов
        let count = std::fs::read_dir(&backup_dir)
            .expect("read_dir")
            .filter_map(|e| e.ok())
            .filter(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                name.starts_with("trackly-backup-") && name.ends_with(".db")
            })
            .count();
        assert!(
            count <= 2,
            "retention должен оставить не более 2 файлов, осталось: {count}"
        );
    })
    .await
    .expect("backup_retention_prunes_oldest budget")
}

fn h(c: char) -> String {
    std::iter::repeat_n(c, 64).collect()
}

fn put_blob(root: &std::path::Path, hash: &str, bytes: &[u8]) {
    let d = root.join(&hash[..2]);
    std::fs::create_dir_all(&d).expect("shard dir");
    std::fs::write(d.join(hash), bytes).expect("blob");
}

fn make_with_attachments() -> (BackupService, tempfile::TempDir, std::path::PathBuf) {
    let (svc, dir) = make_backup_service();
    let src = dir.path().join("att_src");
    std::fs::create_dir_all(&src).expect("src");
    let svc = svc.with_attachments_dir(src.clone());
    (svc, dir, src)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn backup_copies_attachments_incrementally() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let (svc, dir, src) = make_with_attachments();
        put_blob(&src, &h('a'), b"one");
        put_blob(&src, &h('c'), b"two!");
        std::fs::create_dir_all(src.join("thumbs")).expect("thumbs");
        std::fs::write(src.join("thumbs/x.jpg"), b"t").expect("thumb");
        std::fs::create_dir_all(src.join(".tmp")).expect("tmp");
        std::fs::write(src.join(".tmp/y"), b"t").expect("tmpf");
        let bdir = dir.path().join("bk");
        let b = bdir.to_str().expect("utf8");

        svc.run_backup(b).await.expect("backup 1");
        let dest = bdir.join("attachments");
        assert!(dest.join("aa").join(h('a')).is_file());
        assert!(dest.join("cc").join(h('c')).is_file());
        assert!(!dest.join("thumbs").exists());
        assert!(!dest.join(".tmp").exists());
        let m1 = std::fs::metadata(dest.join("aa").join(h('a')))
            .expect("meta")
            .modified()
            .expect("mtime");

        tokio::time::sleep(Duration::from_millis(1100)).await;
        put_blob(&src, &h('e'), b"three");
        svc.run_backup(b).await.expect("backup 2");
        let m2 = std::fs::metadata(dest.join("aa").join(h('a')))
            .expect("meta")
            .modified()
            .expect("mtime");
        assert_eq!(m1, m2, "existing blob must not be re-copied");
        assert!(dest.join("ee").join(h('e')).is_file());

        // same name, different size -> recopied
        std::fs::write(dest.join("aa").join(h('a')), b"x").expect("corrupt");
        svc.run_backup(b).await.expect("backup 3");
        assert_eq!(
            std::fs::read(dest.join("aa").join(h('a'))).expect("read"),
            b"one"
        );
    })
    .await
    .expect("budget")
}

/// 41.3-SECURITY набл. 8 (quick 261121-hjw): копирование вложений (бэкап и
/// «Переместить БД») пропускает симлинк-шард и симлинк-файл с валидным
/// хеш-именем — содержимое вне хранилища не утекает в приёмник; обычный блоб
/// копируется, функция не падает.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn attachment_copy_skips_symlinked_shard_and_file() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let (svc, dir, src) = make_with_attachments();
        put_blob(&src, &h('a'), b"one");
        // Цель симлинков — ВНЕ хранилища.
        let outside = dir.path().join("outside");
        std::fs::create_dir_all(&outside).expect("outside");
        std::fs::write(outside.join(h('b')), b"secret-b").expect("outside blob");
        std::fs::write(outside.join("plain"), b"secret-f").expect("outside file");
        // Симлинк-шард «bb» -> каталог вне хранилища (внутри — файл с валидным именем).
        std::os::unix::fs::symlink(&outside, src.join("bb")).expect("symlink shard");
        // Симлинк-файл с валидным 64-hex именем в настоящем шарде.
        std::os::unix::fs::symlink(outside.join("plain"), src.join("aa").join(h('d')))
            .expect("symlink file");

        let check = |dest: &std::path::Path| {
            assert!(
                dest.join("aa").join(h('a')).is_file(),
                "обычный блоб не скопирован"
            );
            assert!(
                !dest.join("bb").exists(),
                "симлинк-шард скопирован в приёмник"
            );
            assert!(
                std::fs::symlink_metadata(dest.join("aa").join(h('d'))).is_err(),
                "симлинк-файл скопирован в приёмник"
            );
        };

        let bdir = dir.path().join("bk");
        svc.run_backup(bdir.to_str().expect("utf8"))
            .await
            .expect("backup");
        check(&bdir.join("attachments"));

        let moved = dir.path().join("moved_attachments");
        let n = svc
            .copy_attachments_to(&moved)
            .await
            .expect("copy_attachments_to");
        assert_eq!(n, 1, "скопирован ровно один настоящий блоб");
        check(&moved);
    })
    .await
    .expect("budget")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn backup_retention_keeps_attachments() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let (svc, dir, src) = make_with_attachments();
        put_blob(&src, &h('a'), b"one");
        let bdir = dir.path().join("bk");
        std::fs::create_dir_all(&bdir).expect("bk");
        svc.set_config(
            &admin_caller(),
            BackupConfigPatch {
                backup_folder: Some(bdir.to_str().expect("utf8").to_string()),
                schedule: None,
                retention: Some(1),
            },
        )
        .await
        .expect("cfg");
        for i in 0..3 {
            std::fs::write(bdir.join(format!("trackly-backup-{}.db", 1_000 + i)), b"x")
                .expect("fake");
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        svc.run_backup(bdir.to_str().expect("utf8"))
            .await
            .expect("bk");
        assert!(bdir.join("attachments").join("aa").join(h('a')).is_file());
    })
    .await
    .expect("budget")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn backup_without_attachments_dir_creates_none() {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (svc, dir) = make_backup_service();
        let bdir = dir.path().join("bk");
        svc.run_backup(bdir.to_str().expect("utf8"))
            .await
            .expect("bk");
        assert!(!bdir.join("attachments").exists());
    })
    .await
    .expect("budget")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn backup_missing_attachments_source_still_succeeds() {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (svc, dir) = make_backup_service();
        let svc = svc.with_attachments_dir(dir.path().join("nope"));
        let bdir = dir.path().join("bk");
        let r = svc.run_backup(bdir.to_str().expect("utf8")).await;
        assert!(r.is_ok(), "DB backup must succeed: {r:?}");
    })
    .await
    .expect("budget")
}

fn names(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .expect("dir")
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

async fn save_photo(ctx: &AppCtx, who: &Identity) -> String {
    let (photo, crop) = (avatar_support::photo(), avatar_support::top_left());
    let dto = ctx.avatars.save(who, None, photo, None, crop).await;
    avatar_support::saved(dto.unwrap()).0
}

/// D-18: стёртое фото уходит и из копии, посторонний файл в ней остаётся.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn backup_mirrors_avatars_and_drops_erased_ones() {
    let (ctx, dir) = avatar_support::make_test_ctx().await;
    let user = avatar_support::seed_user(&ctx, "bk_owner", "Петров П.П.", Role::Employee).await;
    let who = avatar_support::ident(user, Role::Employee);
    let key = save_photo(&ctx, &who).await;
    let bdir = dir.path().join("bk");
    let copy = bdir.join("avatars");

    ctx.backup.run_backup(bdir.to_str().unwrap()).await.unwrap();
    assert_eq!(names(&copy), avatar_support::files_of(&key));

    std::fs::write(copy.join("notes.txt"), b"x").unwrap();
    ctx.avatars.delete(&who, None).await.unwrap();
    ctx.backup.run_backup(bdir.to_str().unwrap()).await.unwrap();
    assert_eq!(names(&copy), ["notes.txt"]);
}

/// S-01: две базы делают копии в одну папку. Каждая стирает только свои фото.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_databases_share_a_backup_folder() {
    let shared = tempfile::tempdir().unwrap();
    let copy = shared.path().join("avatars");
    let mut bases = Vec::new();
    for _ in 0..2 {
        let (ctx, dir) = avatar_support::make_test_ctx().await;
        let user = avatar_support::seed_user(&ctx, "owner", "Иванов И.И.", Role::Employee).await;
        let who = avatar_support::ident(user, Role::Employee);
        let key = save_photo(&ctx, &who).await;
        bases.push((ctx, dir, who, key));
    }
    let backup_all = || async {
        for (ctx, ..) in &bases {
            let folder = shared.path().to_str().unwrap();
            ctx.backup.run_backup(folder).await.unwrap();
        }
    };
    let expect = |keys: &[&String]| {
        let mut files: Vec<_> = keys
            .iter()
            .flat_map(|k| avatar_support::files_of(k))
            .collect();
        files.sort();
        assert_eq!(names(&copy), files);
    };
    backup_all().await;
    backup_all().await;
    expect(&[&bases[0].3, &bases[1].3]);

    bases[0].0.avatars.delete(&bases[0].2, None).await.unwrap();
    backup_all().await;
    expect(&[&bases[1].3]);
}

/// Вернули копию БД без папки `avatars`: следующая копия не стирает фото, на
/// которые БД ссылается.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn backup_after_restoring_only_the_database_keeps_photos() {
    let (ctx, dir) = avatar_support::make_test_ctx().await;
    let user = avatar_support::seed_user(&ctx, "bk_owner", "Петров П.П.", Role::Employee).await;
    let who = avatar_support::ident(user, Role::Employee);
    let key = save_photo(&ctx, &who).await;
    let bdir = dir.path().join("bk");
    let copy = bdir.join("avatars");
    ctx.backup.run_backup(bdir.to_str().unwrap()).await.unwrap();
    assert_eq!(names(&copy), avatar_support::files_of(&key));

    ctx.avatars.store().remove(&key).unwrap();
    ctx.backup.run_backup(bdir.to_str().unwrap()).await.unwrap();
    assert_eq!(names(&copy), avatar_support::files_of(&key));

    // Заменённое фото из копии уходит (D-18).
    let new = save_photo(&ctx, &who).await;
    ctx.backup.run_backup(bdir.to_str().unwrap()).await.unwrap();
    assert_eq!(names(&copy), avatar_support::files_of(&new));
}

/// Сбой копирования фото не отменяет копию БД.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn backup_survives_an_avatar_failure() {
    let (svc, dir) = make_backup_service();
    let store = AvatarStore::new(dir.path().join("ava_src"));
    let svc = svc.with_avatars_dir(store.root().to_path_buf());
    store.write(&"a".repeat(32), b"1", b"2", b"3").unwrap();
    let bdir = dir.path().join("bk");
    std::fs::create_dir_all(&bdir).unwrap();
    std::fs::write(bdir.join("avatars"), b"blocker").unwrap();

    let done = svc.run_backup(bdir.to_str().unwrap()).await.unwrap();
    assert!(std::path::Path::new(&done.file_path).is_file());
}

/// Копия по расписанию забирает фото и вложения так же, как ручная.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn scheduled_backup_copies_avatars_and_attachments() {
    let (mut ctx, dir) = avatar_support::make_test_ctx().await;
    let user = avatar_support::seed_user(&ctx, "bk_owner", "Петров П.П.", Role::Employee).await;
    let key = save_photo(&ctx, &avatar_support::ident(user, Role::Employee)).await;
    put_blob(&dir.path().join("attachments"), &h('a'), b"one");
    let bdir = dir.path().join("bk");
    configure(&ctx, Some(bdir.to_str().unwrap()), Some("daily"), None).await;
    advance_clock(&mut ctx, DAY + 60);

    let supervisor = tokio::spawn(run_supervisor(ctx.clone()));
    // Фото копируются последними: их набор означает, что вложения уже на месте.
    let copy = bdir.join("avatars");
    tokio::time::timeout(Duration::from_secs(30), async {
        while !copy.is_dir() || names(&copy) != avatar_support::files_of(&key) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("фото не попали в копию по расписанию");
    assert!(bdir.join("attachments/aa").join(h('a')).is_file());
    ctx.shutdown.cancel();
    let _ = supervisor.await;
}

const DAY: i64 = 86_400;
const WEEK: i64 = 7 * DAY;
const HOUR: i64 = 3_600;

/// Системные часы со сдвигом вперёд.
struct ShiftedClock(i64);

impl Clock for ShiftedClock {
    fn now(&self) -> time::OffsetDateTime {
        SystemClock.now() + time::Duration::seconds(self.0)
    }
}

/// Сдвигает часы планировщика; настройки сохраняются по обычным.
fn advance_clock(ctx: &mut AppCtx, secs: i64) {
    ctx.clock = Arc::new(ShiftedClock(secs));
}

async fn configure(
    ctx: &AppCtx,
    folder: Option<&str>,
    schedule: Option<&str>,
    retention: Option<i64>,
) {
    ctx.backup
        .set_config(
            &admin_caller(),
            BackupConfigPatch {
                backup_folder: folder.map(str::to_string),
                schedule: schedule.map(str::to_string),
                retention,
            },
        )
        .await
        .expect("set_config");
}

fn backup_task(ctx: &AppCtx) -> (String, Option<i64>) {
    ctx.readers
        .acquire()
        .query_row(
            "SELECT status, next_run_at_utc FROM scheduled_tasks WHERE name = 'db_backup'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("db_backup")
}

/// Следующий запуск назначен через `secs` от `from` (допуск — минута).
fn assert_next(ctx: &AppCtx, from: i64, secs: i64) {
    let next = backup_task(ctx).1.expect("следующий запуск не назначен");
    let delay = next - from;
    assert!((secs..secs + 60).contains(&delay), "{delay} вместо {secs}");
}

/// Запускает планировщик и ждёт, пока `db_backup` получит статус `status`.
async fn supervise_until(ctx: &AppCtx, status: &str) {
    let supervisor = tokio::spawn(run_supervisor(ctx.clone()));
    tokio::time::timeout(Duration::from_secs(30), async {
        while backup_task(ctx).0 != status {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("нет статуса {status}: {:?}", backup_task(ctx)));
    ctx.shutdown.cancel();
    let _ = supervisor.await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn set_config_schedules_the_next_backup() {
    let (ctx, dir) = avatar_support::make_test_ctx().await;
    let bdir = dir.path().join("bk");
    let folder = bdir.to_str().unwrap();
    let now = SystemClock.unix_seconds();

    // Форма сохраняет папку и расписание отдельными запросами, в любом порядке.
    configure(&ctx, None, Some("daily"), Some(7)).await;
    assert_eq!(backup_task(&ctx).1, None, "папки ещё нет");
    configure(&ctx, Some(folder), None, None).await;
    assert_next(&ctx, now, DAY);
    configure(&ctx, None, Some("weekly"), None).await;
    assert_next(&ctx, now, WEEK);

    configure(&ctx, Some("  "), None, None).await;
    assert_eq!(backup_task(&ctx).1, None, "папка пуста");
    configure(&ctx, Some(folder), None, None).await;
    assert_next(&ctx, now, WEEK);
    configure(&ctx, None, Some("disabled"), None).await;
    assert_eq!(backup_task(&ctx).1, None, "расписание выключено");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn saving_the_same_schedule_keeps_the_planned_backup() {
    let (ctx, dir) = avatar_support::make_test_ctx().await;
    let bdir = dir.path().join("bk");
    configure(&ctx, Some(bdir.to_str().unwrap()), Some("daily"), Some(7)).await;
    avatar_support::sql(
        &ctx,
        "UPDATE scheduled_tasks SET next_run_at_utc = 5 WHERE name = 'db_backup'",
    )
    .await;

    configure(&ctx, None, Some("daily"), Some(3)).await;
    assert_eq!(backup_task(&ctx).1, Some(5));
    configure(&ctx, None, Some("weekly"), Some(3)).await;
    assert_next(&ctx, SystemClock.unix_seconds() - 1, WEEK);
}

/// Базы прежних версий: расписание выбрано, время пусто.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn startup_schedules_a_backup_chosen_before_the_fix() {
    let (ctx, dir) = avatar_support::make_test_ctx().await;
    let bdir = dir.path().join("bk");
    configure(&ctx, Some(bdir.to_str().unwrap()), Some("weekly"), None).await;
    avatar_support::sql(&ctx, "UPDATE scheduled_tasks SET next_run_at_utc = NULL").await;

    seed_supervisor_tasks(&ctx.writer, 1_000).await.unwrap();
    assert_eq!(backup_task(&ctx).1, Some(1_000 + WEEK));
    // Следующие запуски приложения назначенное время не отодвигают.
    seed_supervisor_tasks(&ctx.writer, 2_000).await.unwrap();
    assert_eq!(backup_task(&ctx).1, Some(1_000 + WEEK));
}

/// Выход посреди копии: после запуска она выполняется, а не ждёт вечно.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn startup_resumes_a_backup_interrupted_by_exit() {
    let (ctx, dir) = avatar_support::make_test_ctx().await;
    let bdir = dir.path().join("bk");
    configure(&ctx, Some(bdir.to_str().unwrap()), Some("daily"), None).await;
    avatar_support::sql(
        &ctx,
        "UPDATE scheduled_tasks SET status = 'running', next_run_at_utc = 5 \
         WHERE name = 'db_backup'",
    )
    .await;

    let now = SystemClock.unix_seconds();
    seed_supervisor_tasks(&ctx.writer, now).await.unwrap();
    assert_eq!(backup_task(&ctx), ("idle".to_string(), Some(5)));
    supervise_until(&ctx, "succeeded").await;
    assert_next(&ctx, now, DAY);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn failed_backup_is_retried() {
    let (mut ctx, dir) = avatar_support::make_test_ctx().await;
    // На месте папки лежит файл: копия невозможна.
    let bdir = dir.path().join("bk");
    std::fs::write(&bdir, b"x").unwrap();
    configure(&ctx, Some(bdir.to_str().unwrap()), Some("weekly"), None).await;
    advance_clock(&mut ctx, WEEK + 60);
    let now = ctx.clock.unix_seconds();
    supervise_until(&ctx, "failed").await;
    assert_next(&ctx, now, HOUR);

    // Папка снова доступна: повтор проходит, расписание прежнее.
    std::fs::remove_file(&bdir).unwrap();
    ctx.shutdown = Default::default();
    advance_clock(&mut ctx, WEEK + 2 * HOUR);
    let now = ctx.clock.unix_seconds();
    supervise_until(&ctx, "succeeded").await;
    assert_next(&ctx, now, WEEK);
}

/// Срок хранения считает и удаляет только готовые копии самого приложения.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn retention_touches_only_own_copies() {
    let (svc, dir) = make_backup_service();
    let bdir = dir.path().join("bk");
    std::fs::create_dir_all(bdir.join("trackly-backup-7.db")).unwrap();
    let foreign = [
        "trackly-backup-.db",
        "trackly-backup-before-update.db",
        "trackly-backup-5.db.bak",
        "trackly.db",
    ];
    for name in foreign {
        std::fs::write(bdir.join(name), b"x").unwrap();
    }
    std::fs::write(bdir.join("trackly-backup-1.db"), b"x").unwrap();
    // Остаток копии, оборванной выходом.
    std::fs::write(bdir.join("trackly-backup-2.db.tmp"), b"x").unwrap();
    std::fs::write(bdir.join("trackly-backup-2.db.tmp-journal"), b"x").unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    svc.set_config(
        &admin_caller(),
        BackupConfigPatch {
            backup_folder: None,
            schedule: None,
            retention: Some(1),
        },
    )
    .await
    .unwrap();

    let done = svc.run_backup(bdir.to_str().unwrap()).await.unwrap();
    let made = std::path::Path::new(&done.file_path).file_name().unwrap();
    let mut expected: Vec<String> = foreign.iter().map(|n| n.to_string()).collect();
    expected.push("trackly-backup-7.db".to_string());
    expected.push(made.to_str().unwrap().to_string());
    expected.sort();
    assert_eq!(names(&bdir), expected);
}
