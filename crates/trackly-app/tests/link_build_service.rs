//! Сервис сборок Link (Phase 45-07): загрузка с подписью, каналы, резолвер,
//! откат, закрепление компьютера (D-24). Имена и данные вымышленные.
//! Фикстуры подписей — одноразовые открытые ключи из `link-proto`.

mod im_support;
use im_support::{build_ctx, seed_user};
use trackly_app::context::AppCtx;
use trackly_app::services::link_build_service::{
    BuildError, Channel, LinkBuildService, SubjectKind,
};
use trackly_infra::error_conversions::map_rusqlite;

const PUB_A: &str = include_str!("../../link-proto/tests/fixtures/update/pub-a.txt");
const PUB_C: &str = include_str!("../../link-proto/tests/fixtures/update/pub-c.txt");
/// Пересборка 0.0.2 под тем же номером: другое содержимое, подпись ключом C.
const D2R: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.2.rebuild.json");
const SIG2R: &str = include_str!("../../link-proto/tests/fixtures/update/v0.0.2.rebuild.json.sig");
const EXE2R: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.2.rebuild.exe");
const D1: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.1.json");
const D2: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.2.json");
const SIG1: &str = include_str!("../../link-proto/tests/fixtures/update/v0.0.1.json.sig");
const SIG2: &str = include_str!("../../link-proto/tests/fixtures/update/v0.0.2.json.sig");
const SIG2_FOREIGN: &str =
    include_str!("../../link-proto/tests/fixtures/update/v0.0.2.foreign.json.sig");
const EXE1: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.1.exe");
const EXE2: &[u8] = include_bytes!("../../link-proto/tests/fixtures/update/v0.0.2.exe");

const PC1: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa1";
const PC2: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa2";

struct Fx {
    ctx: AppCtx,
    dir: tempfile::TempDir,
    svc: LinkBuildService,
}

async fn fx() -> Fx {
    let (ctx, dir) = build_ctx().await;
    let svc = LinkBuildService::for_dir(
        ctx.writer.clone(),
        ctx.readers.clone(),
        ctx.clock.clone(),
        dir.path().join("lb-test"),
    )
    .with_keys(vec![PUB_A.trim().to_string(), PUB_C.trim().to_string()]);
    Fx { ctx, dir, svc }
}

async fn add_device(ctx: &AppCtx, id: &str, host: &str, last_user: Option<i64>) {
    let (id, host) = (id.to_string(), host.to_string());
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO link_devices (device_id, secret_hash, hostname, first_seen_utc, \
                    last_user_id) VALUES (?1, x'01', ?2, 1700000000, ?3)",
                rusqlite::params![id, host, last_user],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
}

async fn count(ctx: &AppCtx, sql: &'static str) -> i64 {
    ctx.writer
        .execute(move |conn| conn.query_row(sql, [], |r| r.get(0)).map_err(map_rusqlite))
        .await
        .unwrap()
}

fn meta(descriptor: &[u8]) -> (u64, String) {
    let d = link_proto::update::parse_descriptor(descriptor).unwrap();
    (d.size, d.sha256)
}

async fn upload(
    svc: &LinkBuildService,
    desc: &[u8],
    sig: &str,
    exe: &[u8],
) -> Result<trackly_app::services::link_build_service::AddBuildOutcome, BuildError> {
    let (size, sha) = meta(desc);
    upload_with(svc, desc, sig, exe, size, sha).await
}

async fn upload_with(
    svc: &LinkBuildService,
    desc: &[u8],
    sig: &str,
    exe: &[u8],
    size: u64,
    sha: String,
) -> Result<trackly_app::services::link_build_service::AddBuildOutcome, BuildError> {
    use std::io::Write;
    let mut tmp = svc.begin_staging().unwrap();
    tmp.write_all(exe).unwrap();
    svc.add_build(
        tmp,
        size,
        sha,
        desc.to_vec(),
        sig.to_string(),
        "x.exe".into(),
        None,
    )
    .await
}

fn blob_count(dir: &std::path::Path) -> usize {
    fn walk(p: &std::path::Path, n: &mut usize) {
        let Ok(rd) = std::fs::read_dir(p) else { return };
        for e in rd.flatten() {
            let path = e.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n == ".tmp") {
                    continue;
                }
                walk(&path, n);
            } else {
                *n += 1;
            }
        }
    }
    let mut n = 0;
    walk(&dir.join("lb-test"), &mut n);
    n
}

async fn two_builds(f: &Fx) -> (i64, i64) {
    let b1 = upload(&f.svc, D1, SIG1, EXE1).await.unwrap().build.id;
    let b2 = upload(&f.svc, D2, SIG2, EXE2).await.unwrap().build.id;
    (b1, b2)
}

#[tokio::test]
async fn add_build_stores_blob_and_is_idempotent() {
    let f = fx().await;
    let first = upload(&f.svc, D2, SIG2, EXE2).await.unwrap();
    assert!(first.created);
    assert_eq!(first.build.version, "0.0.2");
    let (_, sha) = meta(D2);
    assert!(f
        .dir
        .path()
        .join("lb-test")
        .join(&sha[..2])
        .join(&sha)
        .is_file());
    let again = upload(&f.svc, D2, SIG2, EXE2).await.unwrap();
    assert!(!again.created);
    assert_eq!(again.build.id, first.build.id);
    assert_eq!(count(&f.ctx, "SELECT COUNT(*) FROM link_builds").await, 1);
    assert_eq!(blob_count(f.dir.path()), 1);
}

#[tokio::test]
async fn foreign_or_tampered_signature_is_rejected_and_nothing_stored() {
    let f = fx().await;
    let r = upload(&f.svc, D2, SIG2_FOREIGN, EXE2).await;
    assert!(matches!(r, Err(BuildError::BadSignature)), "{r:?}");
    let mut tampered = D2.to_vec();
    tampered[12] ^= 0x01;
    let (size, sha) = meta(D2);
    let r = upload_with(&f.svc, &tampered, SIG2, EXE2, size, sha).await;
    assert!(matches!(r, Err(BuildError::BadSignature)), "{r:?}");
    assert_eq!(count(&f.ctx, "SELECT COUNT(*) FROM link_builds").await, 0);
    assert_eq!(blob_count(f.dir.path()), 0);
}

#[tokio::test]
async fn hash_and_size_mismatch_are_rejected() {
    let f = fx().await;
    // подписанный дескриптор 0.0.2, но файл от 0.0.1 с его собственным хэшем
    let (size1, sha1) = meta(D1);
    let r = upload_with(&f.svc, D2, SIG2, EXE1, size1, sha1).await;
    assert!(matches!(r, Err(BuildError::HashMismatch)), "{r:?}");
    // искажённый размер в аргументе
    let (size, sha) = meta(D2);
    let r = upload_with(&f.svc, D2, SIG2, EXE2, size + 1, sha).await;
    assert!(matches!(r, Err(BuildError::HashMismatch)), "{r:?}");
    assert_eq!(count(&f.ctx, "SELECT COUNT(*) FROM link_builds").await, 0);
    assert_eq!(blob_count(f.dir.path()), 0);
}

#[tokio::test]
async fn non_pe_file_is_rejected() {
    let f = fx().await;
    let mut bad = EXE2.to_vec();
    bad[0] = b'P';
    bad[1] = b'K';
    let r = upload(&f.svc, D2, SIG2, &bad).await;
    assert!(matches!(r, Err(BuildError::NotPe)), "{r:?}");
    assert_eq!(count(&f.ctx, "SELECT COUNT(*) FROM link_builds").await, 0);
}

#[tokio::test]
async fn resolver_priorities_and_fallbacks() {
    let f = fx().await;
    let u = seed_user(&f.ctx, "ivanov", "Иванов И.И.", "employee").await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", Some(u)).await;
    add_device(&f.ctx, PC2, "RDS-EXAMPLE-01", None).await;
    // стабильная сборка не назначена
    assert!(f.svc.resolve_target(PC1).await.unwrap().is_none());
    let (b1, b2) = two_builds(&f).await;
    f.svc
        .assign_channel(Channel::Stable, Some(b1), None)
        .await
        .unwrap();
    // никого нет в тесте: стабильная
    let t = f.svc.resolve_target(PC1).await.unwrap().unwrap();
    assert_eq!(t.build.version, "0.0.1");
    // тестовый канал пуст, участник получает стабильную (D-15)
    f.svc
        .member_add(SubjectKind::Device, PC2, None)
        .await
        .unwrap();
    assert_eq!(
        f.svc
            .resolve_target(PC2)
            .await
            .unwrap()
            .unwrap()
            .build
            .version,
        "0.0.1"
    );
    f.svc
        .assign_channel(Channel::Test, Some(b2), None)
        .await
        .unwrap();
    // устройство в тесте -> test; пользователь в тесте -> test
    assert_eq!(
        f.svc
            .resolve_target(PC2)
            .await
            .unwrap()
            .unwrap()
            .build
            .version,
        "0.0.2"
    );
    f.svc
        .member_add(SubjectKind::User, &u.to_string(), None)
        .await
        .unwrap();
    assert_eq!(
        f.svc
            .resolve_target(PC1)
            .await
            .unwrap()
            .unwrap()
            .build
            .version,
        "0.0.2"
    );
    // компьютер явно stable бьёт пользователя test (D-14/D-24)
    f.svc.device_pin_stable(PC1, None).await.unwrap();
    assert_eq!(
        f.svc
            .resolve_target(PC1)
            .await
            .unwrap()
            .unwrap()
            .build
            .version,
        "0.0.1"
    );
}

#[tokio::test]
async fn rollback_assigns_older_build() {
    let f = fx().await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", None).await;
    let (b1, b2) = two_builds(&f).await;
    f.svc
        .assign_channel(Channel::Stable, Some(b2), None)
        .await
        .unwrap();
    assert_eq!(
        f.svc
            .resolve_target(PC1)
            .await
            .unwrap()
            .unwrap()
            .build
            .version,
        "0.0.2"
    );
    f.svc
        .assign_channel(Channel::Stable, Some(b1), None)
        .await
        .unwrap();
    assert_eq!(
        f.svc
            .resolve_target(PC1)
            .await
            .unwrap()
            .unwrap()
            .build
            .version,
        "0.0.1"
    );
    let missing = f
        .svc
        .assign_channel(Channel::Stable, Some(9999), None)
        .await;
    assert!(missing.is_err());
}

#[tokio::test]
async fn fixtures_diverge_between_test_member_and_plain_device() {
    let f = fx().await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", None).await;
    add_device(&f.ctx, PC2, "RDS-EXAMPLE-01", None).await;
    let (b1, b2) = two_builds(&f).await;
    f.svc
        .assign_channel(Channel::Stable, Some(b1), None)
        .await
        .unwrap();
    f.svc
        .assign_channel(Channel::Test, Some(b2), None)
        .await
        .unwrap();
    f.svc
        .member_add(SubjectKind::Device, PC1, None)
        .await
        .unwrap();
    let member = f.svc.resolve_target(PC1).await.unwrap().unwrap();
    let plain = f.svc.resolve_target(PC2).await.unwrap().unwrap();
    assert_eq!(member.build.version, "0.0.2");
    assert_eq!(plain.build.version, "0.0.1");
    assert_ne!(member.build.version, plain.build.version);
    // resolve_many согласован с resolve_target
    let many = f
        .svc
        .resolve_many(&[PC1.to_string(), PC2.to_string()])
        .await
        .unwrap();
    assert_eq!(many[PC1], (Channel::Test, Some(b2)));
    assert_eq!(many[PC2], (Channel::Stable, Some(b1)));
}

#[tokio::test]
async fn record_check_updates_valid_and_ignores_garbage() {
    let f = fx().await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", None).await;
    f.svc.record_check(PC1, "1.2.3").await.unwrap();
    f.svc.record_check(PC1, "мусор-1.2").await.unwrap();
    f.svc.record_check(PC1, "1.2.3-beta").await.unwrap();
    let v: String = f
        .ctx
        .writer
        .execute(|conn| {
            conn.query_row("SELECT client_version FROM link_devices", [], |r| r.get(0))
                .map_err(map_rusqlite)
        })
        .await
        .unwrap();
    assert_eq!(v, "1.2.3");
}

#[tokio::test]
async fn affected_devices_follow_resolver_changes() {
    let f = fx().await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", None).await;
    add_device(&f.ctx, PC2, "RDS-EXAMPLE-01", None).await;
    let (b1, b2) = two_builds(&f).await;
    f.svc
        .assign_channel(Channel::Test, Some(b2), None)
        .await
        .unwrap();
    f.svc
        .member_add(SubjectKind::Device, PC1, None)
        .await
        .unwrap();
    // смена stable затрагивает только стабильный ПК, участник теста держит test-сборку
    let out = f
        .svc
        .assign_channel(Channel::Stable, Some(b1), None)
        .await
        .unwrap();
    assert_eq!(out.affected_device_ids, vec![PC2.to_string()]);
    // смена test затрагивает участника
    let out = f
        .svc
        .assign_channel(Channel::Test, Some(b1), None)
        .await
        .unwrap();
    assert_eq!(out.affected_device_ids, vec![PC1.to_string()]);
}

#[tokio::test]
async fn pin_stable_beats_user_test_and_is_exclusive_with_membership() {
    let f = fx().await;
    let u = seed_user(&f.ctx, "petrov", "Петров П.П.", "employee").await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", Some(u)).await;
    add_device(&f.ctx, PC2, "RDS-EXAMPLE-01", Some(u)).await;
    let (b1, b2) = two_builds(&f).await;
    f.svc
        .assign_channel(Channel::Stable, Some(b1), None)
        .await
        .unwrap();
    f.svc
        .assign_channel(Channel::Test, Some(b2), None)
        .await
        .unwrap();
    f.svc
        .member_add(SubjectKind::User, &u.to_string(), None)
        .await
        .unwrap();
    let ver = |id: &'static str| {
        let svc = &f.svc;
        async move { svc.resolve_target(id).await.unwrap().unwrap().build.version }
    };
    assert_eq!(ver(PC1).await, "0.0.2");
    let out = f.svc.device_pin_stable(PC1, None).await.unwrap();
    assert_eq!(out.affected_device_ids, vec![PC1.to_string()]);
    assert_eq!(ver(PC1).await, "0.0.1");
    // у другого ПК того же пользователя результат тестовый
    assert_eq!(ver(PC2).await, "0.0.2");
    // повтор идемпотентен
    let again = f.svc.device_pin_stable(PC1, None).await.unwrap();
    assert!(again.affected_device_ids.is_empty());
    // снять закрепление: снова тестовая сборка; повтор безвреден
    f.svc.device_unpin_stable(PC1).await.unwrap();
    assert_eq!(ver(PC1).await, "0.0.2");
    let again = f.svc.device_unpin_stable(PC1).await.unwrap();
    assert!(again.affected_device_ids.is_empty());
    // member_add(device) после pin снимает закрепление: одна строка, канал test
    f.svc.device_pin_stable(PC1, None).await.unwrap();
    f.svc
        .member_add(SubjectKind::Device, PC1, None)
        .await
        .unwrap();
    assert_eq!(
        count(
            &f.ctx,
            "SELECT COUNT(*) FROM link_channel_assignments WHERE kind='device' AND channel='test'"
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &f.ctx,
            "SELECT COUNT(*) FROM link_channel_assignments WHERE kind='device' AND channel='stable'"
        )
        .await,
        0
    );
    // закреплённые в составе теста не показываются
    f.svc.device_pin_stable(PC2, None).await.unwrap();
    let members = f.svc.members_list().await.unwrap();
    assert!(members.iter().all(|m| m.subject_id != PC2));
    assert!(members.iter().any(|m| m.subject_id == PC1));
    // несуществующий компьютер
    assert!(f.svc.device_pin_stable("нет-такого", None).await.is_err());
}

#[tokio::test]
async fn members_require_existing_subjects_and_add_is_idempotent() {
    let f = fx().await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", None).await;
    assert!(f
        .svc
        .member_add(SubjectKind::User, "9999", None)
        .await
        .is_err());
    assert!(f
        .svc
        .member_add(SubjectKind::Device, "нет-такого", None)
        .await
        .is_err());
    f.svc
        .member_add(SubjectKind::Device, PC1, None)
        .await
        .unwrap();
    f.svc
        .member_add(SubjectKind::Device, PC1, None)
        .await
        .unwrap();
    assert_eq!(f.svc.members_list().await.unwrap().len(), 1);
    f.svc.member_remove(SubjectKind::Device, PC1).await.unwrap();
    assert!(f.svc.members_list().await.unwrap().is_empty());
}

/// Пересборка под тем же номером версии заменяет установщик на месте: id прежний
/// (назначения каналов и закрепления живы), метаданные новые, старый блоб удалён.
#[tokio::test]
async fn same_version_new_content_replaces_build_in_place() {
    let f = fx().await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", None).await;
    add_device(&f.ctx, PC2, "PC-EXAMPLE-02", None).await;
    let (b1, b2) = two_builds(&f).await;
    f.svc
        .assign_channel(Channel::Stable, Some(b1), None)
        .await
        .unwrap();
    f.svc
        .assign_channel(Channel::Test, Some(b2), None)
        .await
        .unwrap();
    f.svc
        .member_add(SubjectKind::Device, PC1, None)
        .await
        .unwrap();
    f.svc.device_pin_stable(PC2, None).await.unwrap();
    let root = f.dir.path().join("lb-test");
    let (_, old_sha) = meta(D2);
    let (new_size, new_sha) = meta(D2R);
    assert_ne!(old_sha, new_sha);
    let old_blob = root.join(&old_sha[..2]).join(&old_sha);
    assert!(old_blob.is_file());

    let out = upload(&f.svc, D2R, SIG2R, EXE2R).await.unwrap();
    assert!(!out.created);
    assert!(out.replaced);
    assert_eq!(out.build.id, b2, "id сборки сохраняется");
    assert_eq!(out.build.version, "0.0.2");
    assert_eq!(out.build.sha256, new_sha);
    assert_eq!(out.affected_device_ids, vec![PC1.to_string()]);

    // старый файл удалён, новый на месте; сборка 0.0.1 не тронута
    assert!(!old_blob.exists(), "прежний установщик не хранится");
    assert!(root.join(&new_sha[..2]).join(&new_sha).is_file());
    assert_eq!(blob_count(f.dir.path()), 2);
    assert_eq!(count(&f.ctx, "SELECT COUNT(*) FROM link_builds").await, 2);

    // метаданные строки обновлены целиком
    let row = f.svc.resolve_target(PC1).await.unwrap().unwrap().build;
    assert_eq!(row.id, b2);
    assert_eq!(row.sha256, new_sha);
    assert_eq!(row.size as u64, new_size);
    assert_eq!(row.descriptor.as_bytes(), D2R);
    assert_eq!(row.signature, SIG2R.trim());

    // назначения каналов, состав теста и закрепление не изменились
    assert_eq!(
        count(
            &f.ctx,
            "SELECT build_id FROM link_channel_state WHERE channel = 'test'"
        )
        .await,
        b2
    );
    assert_eq!(
        count(
            &f.ctx,
            "SELECT build_id FROM link_channel_state WHERE channel = 'stable'"
        )
        .await,
        b1
    );
    assert_eq!(
        f.svc.resolve_target(PC2).await.unwrap().unwrap().build.id,
        b1,
        "закреплённый в стабильном остаётся на своей сборке"
    );
    assert_eq!(f.svc.members_list().await.unwrap().len(), 1);

    // повтор той же пересборки — идемпотентен
    let again = upload(&f.svc, D2R, SIG2R, EXE2R).await.unwrap();
    assert!(!again.created && !again.replaced);
    assert_eq!(again.build.id, b2);
    assert_eq!(blob_count(f.dir.path()), 2);
}

/// Блоб, на который ссылается другая сборка, при замене не удаляется.
#[tokio::test]
async fn replace_keeps_blob_still_referenced_by_another_build() {
    let f = fx().await;
    let (b1, b2) = two_builds(&f).await;
    let (_, old_sha) = meta(D2);
    // искусственно: 0.0.1 указывает на тот же блоб, что и 0.0.2
    let sha = old_sha.clone();
    f.ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE link_builds SET sha256 = ?1 WHERE id = ?2",
                rusqlite::params![sha, b1],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
    let out = upload(&f.svc, D2R, SIG2R, EXE2R).await.unwrap();
    assert!(out.replaced);
    assert_eq!(out.build.id, b2);
    let root = f.dir.path().join("lb-test");
    assert!(root.join(&old_sha[..2]).join(&old_sha).is_file());
}

#[tokio::test]
async fn download_semaphore_limits_concurrency() {
    let f = fx().await;
    let permits: Vec<_> = (0..8)
        .filter_map(|_| f.svc.try_acquire_download())
        .collect();
    assert_eq!(permits.len(), 8);
    assert!(f.svc.try_acquire_download().is_none());
    drop(permits);
    assert!(f.svc.try_acquire_download().is_some());
}

/// WR-04: id пользователя нормализуется — "007" / " 7 " дают то же назначение,
/// что и "7"; резолвер срабатывает, дублей нет, удаление тоже каноническое.
#[tokio::test]
async fn member_subject_ids_are_canonicalized() {
    let f = fx().await;
    let u = seed_user(&f.ctx, "ivanov", "Иванов И.И.", "employee").await;
    add_device(&f.ctx, PC1, "PC-EXAMPLE-01", Some(u)).await;
    let (b1, b2) = two_builds(&f).await;
    f.svc
        .assign_channel(Channel::Stable, Some(b1), None)
        .await
        .unwrap();
    f.svc
        .assign_channel(Channel::Test, Some(b2), None)
        .await
        .unwrap();
    let noisy = format!(" 00{u} ");
    f.svc
        .member_add(SubjectKind::User, &noisy, None)
        .await
        .unwrap();
    f.svc
        .member_add(SubjectKind::User, &format!("+{u}"), None)
        .await
        .unwrap();
    assert_eq!(
        f.svc
            .resolve_target(PC1)
            .await
            .unwrap()
            .unwrap()
            .build
            .version,
        "0.0.2",
        "назначение должно реально срабатывать"
    );
    assert_eq!(
        count(
            &f.ctx,
            "SELECT COUNT(*) FROM link_channel_assignments WHERE kind = 'user'"
        )
        .await,
        1,
        "один пользователь — одна запись"
    );
    let members = f.svc.members_list().await.unwrap();
    assert_eq!(members[0].subject_id, u.to_string());
    assert_eq!(members[0].display_name, "Иванов И.И.");
    // удаление по «грязной» форме убирает каноническую запись
    f.svc
        .member_remove(SubjectKind::User, &noisy)
        .await
        .unwrap();
    assert!(f.svc.members_list().await.unwrap().is_empty());
    // компьютер: пробелы по краям не создают отдельную запись
    add_device(&f.ctx, PC2, "PC-EXAMPLE-02", None).await;
    f.svc
        .member_add(SubjectKind::Device, &format!(" {PC2} "), None)
        .await
        .unwrap();
    let m = f.svc.members_list().await.unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].subject_id, PC2);
}

/// WR-05: повторная загрузка той же версии восстанавливает пропавший блоб.
#[tokio::test]
async fn reupload_same_build_restores_missing_blob() {
    let f = fx().await;
    let first = upload(&f.svc, D2, SIG2, EXE2).await.unwrap();
    assert!(first.created);
    let (_, sha) = meta(D2);
    let blob = f.dir.path().join("lb-test").join(&sha[..2]).join(&sha);
    std::fs::remove_file(&blob).unwrap();
    assert_eq!(blob_count(f.dir.path()), 0);
    let again = upload(&f.svc, D2, SIG2, EXE2).await.unwrap();
    assert!(!again.created);
    assert_eq!(again.build.id, first.build.id);
    assert_eq!(std::fs::read(&blob).unwrap(), EXE2);
    assert_eq!(count(&f.ctx, "SELECT COUNT(*) FROM link_builds").await, 1);
}
