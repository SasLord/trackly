//! NEW-1 (аудит v1.4 раунд 6): перенос БД обязан забирать вложения с собой.
//!
//! Пустой `attachments_path` означает «рядом с БД», поэтому каталог вложений копируется
//! в `<новая папка>/attachments` ДО переписывания `db_path`. Данные вымышленные.
//!
//! Phase 55.3: каталог `avatars` переезжает с БД при любом `attachments_path`.

use std::path::{Path, PathBuf};

use trackly_app::context::AppCtx;
use trackly_app::tauri_cmds::settings_org::build_settings_move_db;
use trackly_core::auth::Identity;

const SHARD: &str = "ab";

fn blob_name() -> String {
    "c".repeat(64)
}

/// Строит `AppCtx` во временной папке; `explicit` — значение `attachments_path`.
async fn make_ctx(dir: &Path, explicit: &str) -> anyhow::Result<AppCtx> {
    let paths = trackly_infra::Paths::resolve_for_exe_dir(dir.to_path_buf())?;
    let mut config = trackly_infra::AppConfig::default();
    config.paths.attachments_path = explicit.to_string();
    std::fs::write(
        paths.config_file(),
        format!("[paths]\nattachments_path = {explicit:?}\n"),
    )?;
    let log_guard = trackly_app::logging::init(&paths, &config)?;
    AppCtx::build(paths, config, log_guard).await
}

fn seed_blob(att_dir: &Path) -> PathBuf {
    let shard = att_dir.join(SHARD);
    std::fs::create_dir_all(&shard).unwrap();
    let f = shard.join(blob_name());
    std::fs::write(&f, b"fictional attachment bytes").unwrap();
    f
}

fn config_text(ctx: &AppCtx) -> String {
    std::fs::read_to_string(ctx.paths.config_file()).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn move_db_copies_attachments_when_path_empty() -> anyhow::Result<()> {
    let dir = tempfile::TempDir::new()?;
    let ctx = make_ctx(dir.path(), "").await?;
    seed_blob(&dir.path().join("attachments"));

    let target = dir.path().join("moved");
    std::fs::create_dir_all(&target)?;
    let new_db = target.join("trackly.db");
    build_settings_move_db(
        &ctx,
        &Identity::trusted_admin(),
        new_db.to_string_lossy().to_string(),
    )
    .await?;

    let copied = target.join("attachments").join(SHARD).join(blob_name());
    assert_eq!(std::fs::read(copied)?, b"fictional attachment bytes");
    assert!(config_text(&ctx).contains("moved"), "db_path переписан");
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn move_db_leaves_explicit_attachments_path_alone() -> anyhow::Result<()> {
    let dir = tempfile::TempDir::new()?;
    let explicit = dir.path().join("shared-att");
    std::fs::create_dir_all(&explicit)?;
    let explicit_str = explicit.to_string_lossy().to_string();
    let ctx = make_ctx(dir.path(), &explicit_str).await?;
    seed_blob(&explicit);

    let target = dir.path().join("moved");
    std::fs::create_dir_all(&target)?;
    build_settings_move_db(
        &ctx,
        &Identity::trusted_admin(),
        target.join("trackly.db").to_string_lossy().to_string(),
    )
    .await?;

    assert!(!target.join("attachments").exists());
    let cfg: toml::Value = toml::from_str(&config_text(&ctx))?;
    assert_eq!(
        cfg["paths"]["attachments_path"].as_str(),
        Some(explicit_str.as_str())
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn move_db_copy_failure_keeps_db_path() -> anyhow::Result<()> {
    let dir = tempfile::TempDir::new()?;
    let ctx = make_ctx(dir.path(), "").await?;
    seed_blob(&dir.path().join("attachments"));

    let target = dir.path().join("moved");
    std::fs::create_dir_all(&target)?;
    // На месте целевого каталога вложений — обычный файл: копия обязана упасть.
    std::fs::write(target.join("attachments"), b"blocker")?;
    let before = config_text(&ctx);

    let res = build_settings_move_db(
        &ctx,
        &Identity::trusted_admin(),
        target.join("trackly.db").to_string_lossy().to_string(),
    )
    .await;

    assert!(res.is_err(), "сбой копии вложений должен вернуть ошибку");
    assert_eq!(config_text(&ctx), before, "конфиг не изменён");
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn move_db_without_source_attachments_succeeds() -> anyhow::Result<()> {
    let dir = tempfile::TempDir::new()?;
    let ctx = make_ctx(dir.path(), "").await?;
    // Исходного каталога вложений нет.
    let _ = std::fs::remove_dir_all(dir.path().join("attachments"));

    let target = dir.path().join("moved");
    std::fs::create_dir_all(&target)?;
    build_settings_move_db(
        &ctx,
        &Identity::trusted_admin(),
        target.join("trackly.db").to_string_lossy().to_string(),
    )
    .await?;
    assert!(config_text(&ctx).contains("moved"));
    Ok(())
}

const KEY: &str = "0123456789abcdef0123456789abcdef";

fn avatar_files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .expect("avatars dir")
        .map(|e| {
            let e = e.unwrap();
            let name = e.file_name().into_string().unwrap();
            (name, std::fs::read(e.path()).unwrap())
        })
        .collect();
    v.sort();
    v
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn move_db_copies_avatars_for_any_attachments_path() -> anyhow::Result<()> {
    for explicit in [false, true] {
        let dir = tempfile::TempDir::new()?;
        let shared = dir.path().join("shared-att");
        std::fs::create_dir_all(&shared)?;
        let path = if explicit {
            shared.to_string_lossy().to_string()
        } else {
            String::new()
        };
        let ctx = make_ctx(dir.path(), &path).await?;
        ctx.avatars.store().write(KEY, b"src", b"large", b"small")?;

        let target = dir.path().join("moved");
        std::fs::create_dir_all(&target)?;
        build_settings_move_db(
            &ctx,
            &Identity::trusted_admin(),
            target.join("trackly.db").to_string_lossy().to_string(),
        )
        .await?;

        let copied = target.join("avatars");
        assert!(
            copied.is_dir(),
            "explicit = {explicit}: avatars не переехал"
        );
        let expected = [("l", "large"), ("s", "small"), ("src", "src")]
            .map(|(kind, body)| (format!("{KEY}-{kind}.jpg"), body.as_bytes().to_vec()));
        assert_eq!(avatar_files(&copied), expected, "explicit = {explicit}");
        assert!(config_text(&ctx).contains("moved"));
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn move_db_avatar_failure_keeps_db_path() -> anyhow::Result<()> {
    let dir = tempfile::TempDir::new()?;
    let ctx = make_ctx(dir.path(), "").await?;
    ctx.avatars.store().write(KEY, b"src", b"large", b"small")?;
    let target = dir.path().join("moved");
    std::fs::create_dir_all(&target)?;
    std::fs::write(target.join("avatars"), b"blocker")?;
    let before = config_text(&ctx);

    let res = build_settings_move_db(
        &ctx,
        &Identity::trusted_admin(),
        target.join("trackly.db").to_string_lossy().to_string(),
    )
    .await;

    assert!(res.is_err(), "сбой копии фото должен вернуть ошибку");
    assert_eq!(config_text(&ctx), before, "конфиг не изменён");
    Ok(())
}

/// Фото заменили между копией БД и концом переноса: новая БД знает прежний ключ,
/// и его файлы обязаны остаться.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn move_db_keeps_a_photo_replaced_midway() -> anyhow::Result<()> {
    let dir = tempfile::TempDir::new()?;
    let ctx = make_ctx(dir.path(), "").await?;
    let store = ctx.avatars.store().clone();
    let dest = dir.path().join("moved").join("avatars");
    let new = "f".repeat(32);
    store.write(KEY, b"src", b"large", b"small")?;
    ctx.backup.copy_avatars_to(&dest).await?;
    store.write(&new, b"src", b"large", b"small")?;
    store.remove(KEY)?;
    assert_eq!(ctx.backup.copy_avatars_to(&dest).await?, 3);
    let names: Vec<_> = avatar_files(&dest).into_iter().map(|(n, _)| n).collect();
    for key in [KEY, new.as_str()] {
        assert_eq!(names.iter().filter(|n| n.starts_with(key)).count(), 3);
    }
    Ok(())
}

/// Порядок переноса: фото копируются до БД. Копию БД здесь останавливает каталог
/// на месте её файла.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn move_db_copies_avatars_before_the_database() -> anyhow::Result<()> {
    let dir = tempfile::TempDir::new()?;
    let ctx = make_ctx(dir.path(), "").await?;
    ctx.avatars.store().write(KEY, b"src", b"large", b"small")?;
    let target = dir.path().join("moved");
    std::fs::create_dir_all(target.join("trackly.db"))?;
    let admin = Identity::trusted_admin();
    let move_to = |p: std::path::PathBuf| {
        build_settings_move_db(&ctx, &admin, p.to_string_lossy().to_string())
    };
    assert!(move_to(target.join("trackly.db")).await.is_err());
    assert_eq!(avatar_files(&target.join("avatars")).len(), 3);

    // Несуществующую папку перенос по-прежнему не создаёт.
    let missing = dir.path().join("missing");
    assert!(move_to(missing.join("trackly.db")).await.is_err());
    assert!(!missing.exists());
    Ok(())
}

/// S-01: рядом с другой базой `avatars` стала бы общей, поэтому перенос отклоняется
/// до первых изменений. Прежний файл самой базы и её копии переносу не мешают.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn move_db_refuses_a_folder_with_another_database() -> anyhow::Result<()> {
    let dir = tempfile::TempDir::new()?;
    let ctx = make_ctx(dir.path(), "").await?;
    ctx.avatars.store().write(KEY, b"src", b"large", b"small")?;
    let admin = Identity::trusted_admin();
    let move_to =
        |p: PathBuf| build_settings_move_db(&ctx, &admin, p.to_string_lossy().to_string());

    let target = dir.path().join("busy");
    let foreign = "e".repeat(32);
    std::fs::create_dir_all(target.join("avatars"))?;
    std::fs::write(target.join(format!("avatars/{foreign}-src.jpg")), b"x")?;
    ctx.backup.backup_to_path(&target.join("other.db")).await?;
    let before = config_text(&ctx);
    let err = format!(
        "{:?}",
        move_to(target.join("trackly.db")).await.unwrap_err()
    );
    assert!(err.contains("other.db"), "{err}");
    assert_eq!(config_text(&ctx), before, "конфиг не изменён");
    assert!(!target.join("trackly.db").exists());
    assert_eq!(avatar_files(&target.join("avatars")).len(), 1);

    // Копии и посторонние файлы базой не считаются, чужие фото остаются.
    let free = dir.path().join("free");
    std::fs::create_dir_all(free.join("avatars"))?;
    std::fs::write(free.join(format!("avatars/{foreign}-src.jpg")), b"x")?;
    std::fs::write(free.join("notes.db"), b"not a database at all")?;
    rusqlite::Connection::open(free.join("alien.db"))?.execute_batch("CREATE TABLE t (x)")?;
    ctx.backup
        .backup_to_path(&free.join("trackly-backup-1700000000.db"))
        .await?;
    move_to(free.join("trackly.db")).await?;
    assert_eq!(avatar_files(&free.join("avatars")).len(), 4);
    // Тот же файл ещё раз и новое имя рядом с самой базой.
    move_to(free.join("trackly.db")).await?;
    move_to(dir.path().join("renamed.db")).await?;
    Ok(())
}
