//! Юнит-тесты реестра и операций режима модерации (Phase 52 Plan 03).
//! Вынесены в отдельный файл: гейты читают im_moderation_service.rs целиком.

use std::sync::atomic::{AtomicI64, Ordering};

use time::OffsetDateTime;

use super::*;

struct TestClock(AtomicI64);

impl Clock for TestClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(self.0.load(Ordering::SeqCst)).unwrap()
    }
}

fn admin(id: i64) -> Identity {
    Identity {
        user_id: Some(id),
        role: Role::Admin,
    }
}

fn state(actor: i64, last_seen: i64) -> ModState {
    ModState {
        actor_user_id: actor,
        via: Via::Browser,
        mode_id: "m-1".into(),
        since: last_seen,
        last_seen,
    }
}

#[test]
fn registry_check_touch_expired_on_substituted_clock() {
    let r = ModerationRegistry::new();
    let k = ModKey::Session("s1".into());
    assert!(matches!(r.check(&k, 0), Err(AppError::InvestigationOff)));
    r.insert(k.clone(), state(1, 1000));
    assert!(r.check(&k, 1000 + MODE_IDLE_SECS - 1).is_ok());
    assert!(r.expired(1000 + MODE_IDLE_SECS - 1).is_empty());
    // продление сдвигает срок
    r.touch(&k, 1000 + MODE_IDLE_SECS - 1).unwrap();
    assert!(r.check(&k, 1000 + MODE_IDLE_SECS + 10).is_ok());
    // граница: ровно срок бездействия - уже просрочен
    let edge = 1000 + MODE_IDLE_SECS - 1 + MODE_IDLE_SECS;
    assert!(matches!(r.check(&k, edge), Err(AppError::InvestigationOff)));
    assert_eq!(r.expired(edge).len(), 1);
    // просроченный ключ не оживает продлением
    assert!(r.touch(&k, edge).is_err());
}

#[test]
fn require_mode_touch_no_does_not_extend_and_checks_role_and_actor() {
    let r = ModerationRegistry::with_idle_secs(100);
    let k = ModKey::Desktop;
    r.insert(k.clone(), state(7, 0));
    r.require_mode(&admin(7), &k, Touch::No, 50).unwrap();
    assert_eq!(r.get(&k).unwrap().last_seen, 0);
    r.require_mode(&admin(7), &k, Touch::Yes, 50).unwrap();
    assert_eq!(r.get(&k).unwrap().last_seen, 50);
    // чужой пользователь, не админ, аварийный админ без user_id
    assert!(r.require_mode(&admin(8), &k, Touch::Yes, 60).is_err());
    let manager = Identity {
        user_id: Some(7),
        role: Role::Manager,
    };
    assert!(r.require_mode(&manager, &k, Touch::Yes, 60).is_err());
    assert!(r
        .require_mode(&Identity::trusted_admin(), &k, Touch::Yes, 60)
        .is_err());
}

async fn setup(
    idle: i64,
) -> (
    ImModerationService,
    Arc<TestClock>,
    Arc<WriterHandle>,
    Arc<ReaderPool>,
    tempfile::TempDir,
) {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("mod.db");
    let mut conn = rusqlite::Connection::open(&db).unwrap();
    trackly_infra::db::pragmas::apply_writer_pragmas(&conn).unwrap();
    trackly_infra::db::migrations::run(&mut conn).unwrap();
    conn.execute(
        "INSERT INTO users (login, full_name, role, created_at_utc, updated_at_utc) \
         VALUES ('mod_admin', 'Иванов И.И.', 'admin', 1700000000, 1700000000)",
        [],
    )
    .unwrap();
    let writer = Arc::new(WriterHandle::spawn(conn));
    let readers = Arc::new(ReaderPool::new(&db, 2).unwrap());
    let clock = Arc::new(TestClock(AtomicI64::new(10_000)));
    let store = Arc::new(AttachmentStore::new(dir.path().join("att")));
    let svc = ImModerationService::new_with_clock(
        writer.clone(),
        readers.clone(),
        store,
        clock.clone(),
        idle,
    );
    (svc, clock, writer, readers, dir)
}

async fn log(w: &WriterHandle) -> Vec<(String, String, Option<String>, i64)> {
    w.execute(|c| {
        let mut st = c
            .prepare(
                "SELECT action, mode_id, detail_json, at_utc FROM im_moderation_log ORDER BY id",
            )
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    r.get(2)?,
                    r.get(3)?,
                ))
            })
            .map_err(map_rusqlite)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_rusqlite)?;
        Ok(rows)
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn enable_is_idempotent_and_disable_pairs_with_button_reason() {
    let (svc, _clock, writer, _r, _d) = setup(100).await;
    let a = admin(1);
    let k = ModKey::Session("s".into());
    let s1 = svc.mode_enable(&a, k.clone()).await.unwrap();
    let s2 = svc.mode_enable(&a, k.clone()).await.unwrap();
    assert_eq!(s1.mode_id, s2.mode_id);
    assert_eq!(log(&writer).await.len(), 1);
    assert!(svc
        .mode_disable(&a, k.clone(), ModeOffReason::Button)
        .await
        .unwrap());
    // повторное выключение ничего не пишет
    assert!(!svc
        .mode_disable(&a, k.clone(), ModeOffReason::Button)
        .await
        .unwrap());
    let l = log(&writer).await;
    assert_eq!(l.len(), 2);
    assert_eq!((l[0].0.as_str(), l[1].0.as_str()), ("mode_on", "mode_off"));
    assert_eq!(l[0].1, l[1].1);
    assert_eq!(l[1].2.as_deref(), Some(r#"{"reason":"button"}"#));
    assert!(svc.registry.get(&k).is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn enable_rejects_non_admin_and_missing_user() {
    let (svc, _c, _w, _r, _d) = setup(100).await;
    let mgr = Identity {
        user_id: Some(1),
        role: Role::Manager,
    };
    assert!(svc.mode_enable(&mgr, ModKey::Desktop).await.is_err());
    assert!(matches!(
        svc.mode_enable(&Identity::trusted_admin(), ModKey::Desktop)
            .await,
        Err(AppError::Forbidden)
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sweep_closes_expired_with_timeout_at_last_seen_plus_idle() {
    let (svc, clock, writer, _r, _d) = setup(100).await;
    let a = admin(1);
    let k = ModKey::Session("s".into());
    svc.mode_enable(&a, k.clone()).await.unwrap();
    clock.0.store(10_050, Ordering::SeqCst);
    svc.require_mode(&a, &k, Touch::Yes).unwrap();
    assert_eq!(svc.sweep(10_100).await.unwrap(), 0);
    assert_eq!(svc.sweep(10_150).await.unwrap(), 1);
    let l = log(&writer).await;
    assert_eq!(l[1].0, "mode_off");
    assert_eq!(l[1].2.as_deref(), Some(r#"{"reason":"timeout"}"#));
    assert_eq!(l[1].3, 10_050 + 100);
    assert!(svc.registry.get(&k).is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn close_key_writes_logout_and_unknown_key_writes_nothing() {
    let (svc, _c, writer, _r, _d) = setup(100).await;
    let a = admin(1);
    let k = ModKey::Session("s".into());
    assert!(!svc
        .close_key(k.clone(), ModeOffReason::Logout)
        .await
        .unwrap());
    svc.mode_enable(&a, k.clone()).await.unwrap();
    assert!(svc
        .close_key(k.clone(), ModeOffReason::NoAdminRights)
        .await
        .unwrap());
    let l = log(&writer).await;
    assert_eq!(l.len(), 2);
    assert_eq!(l[1].2.as_deref(), Some(r#"{"reason":"no_admin_rights"}"#));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn restore_unpaired_writes_restart_at_last_known_time() {
    let (svc, clock, writer, _r, _d) = setup(100).await;
    let a = admin(1);
    svc.mode_enable(&a, ModKey::Desktop).await.unwrap();
    clock.0.store(10_030, Ordering::SeqCst);
    // «Перезапуск»: новый реестр, журнал остаётся.
    svc.registry.remove(&ModKey::Desktop);
    assert_eq!(svc.restore_unpaired().await.unwrap(), 1);
    assert_eq!(svc.restore_unpaired().await.unwrap(), 0);
    let l = log(&writer).await;
    assert_eq!(l.len(), 2);
    assert_eq!(l[1].2.as_deref(), Some(r#"{"reason":"restart"}"#));
    assert_eq!(l[1].3, 10_000);
}

fn link(device: &str, instance: &str, user_id: i64) -> ModKey {
    ModKey::Link {
        device_id: device.into(),
        instance: instance.into(),
        user_id,
    }
}

/// Второй администратор (id = 2).
async fn add_second_admin(w: &WriterHandle) {
    w.execute(|c| {
        c.execute(
            "INSERT INTO users (login, full_name, role, created_at_utc, updated_at_utc) \
             VALUES ('mod_admin2', 'Петров П.П.', 'admin', 1700000000, 1700000000)",
            [],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    })
    .await
    .unwrap();
}

async fn rows(svc: &ImModerationService, actor_user_id: Option<i64>) -> Vec<ModLogRowDto> {
    svc.log_list(
        &admin(1),
        ModLogListRequestDto {
            actor_user_id,
            ..Default::default()
        },
    )
    .await
    .unwrap()
    .rows
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn link_key_writes_via_link_with_suffixed_label() {
    let (svc, _c, writer, _r, _d) = setup(100).await;
    add_second_admin(&writer).await;
    let k = link("dev-1", "inst-1", 2);
    let st = svc.mode_set(&admin(2), k, true).await.unwrap();
    assert_eq!(st.via.as_deref(), Some("link"));
    let l = rows(&svc, None).await;
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].via, "link");
    assert_eq!(l[0].actor_label, "Петров П.П. (Link)");
    assert_eq!(l[0].actor_name, "Петров П.П.");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn link_mode_is_isolated_from_browser_and_desktop() {
    let (svc, _c, _w, _r, _d) = setup(100).await;
    let a = admin(1);
    let l = link("dev-1", "inst-1", 1);
    let others = [ModKey::Session("s".into()), ModKey::Desktop];
    svc.mode_enable(&a, l.clone()).await.unwrap();
    for k in &others {
        assert!(svc.require_mode(&a, k, Touch::No).is_err(), "{k:?}");
        assert!(!svc.mode_get(&a, k.clone()).await.unwrap().active);
    }
    svc.mode_disable(&a, l.clone(), ModeOffReason::Button)
        .await
        .unwrap();
    for k in &others {
        svc.mode_enable(&a, k.clone()).await.unwrap();
    }
    assert!(svc.require_mode(&a, &l, Touch::No).is_err());
    assert!(!svc.mode_get(&a, l).await.unwrap().active);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn close_link_modes_closes_only_stale_modes_of_device() {
    let (svc, _c, writer, _r, _d) = setup(100).await;
    add_second_admin(&writer).await;
    let stale = [
        (1, link("dev-1", "inst-old", 1)),
        (2, link("dev-1", "inst-new", 2)),
    ];
    let kept = [
        (1, link("dev-1", "inst-new", 1)),
        (1, link("dev-2", "inst-old", 1)),
        (1, ModKey::Session("s".into())),
        (1, ModKey::Desktop),
    ];
    for (user, k) in stale.iter().chain(kept.iter()) {
        svc.mode_enable(&admin(*user), k.clone()).await.unwrap();
    }
    let keep = Some(("inst-new", 1));
    assert_eq!(svc.close_link_modes("dev-1", keep).await.unwrap(), 2);
    assert_eq!(svc.close_link_modes("dev-1", keep).await.unwrap(), 0);
    for (_, k) in &stale {
        assert!(svc.registry.get(k).is_none(), "{k:?}");
    }
    for (_, k) in &kept {
        assert!(svc.registry.get(k).is_some(), "{k:?}");
    }
    let off: Vec<ModLogRowDto> = rows(&svc, None)
        .await
        .into_iter()
        .filter(|r| r.action == "mode_off")
        .collect();
    assert_eq!(off.len(), 2);
    for r in &off {
        assert_eq!(r.via, "link");
        assert_eq!(r.second_line.as_deref(), Some("Link был закрыт"));
    }
    let detail = log(&writer).await.pop().unwrap().2;
    assert_eq!(detail.as_deref(), Some(r#"{"reason":"link_closed"}"#));
    // без keep закрывается и оставшийся режим этого устройства
    assert_eq!(svc.close_link_modes("dev-1", None).await.unwrap(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn close_link_modes_records_expired_mode_as_timeout() {
    let (svc, clock, writer, _r, _d) = setup(100).await;
    let k = link("dev-1", "inst-old", 1);
    svc.mode_enable(&admin(1), k.clone()).await.unwrap();
    clock.0.store(10_500, Ordering::SeqCst);
    assert_eq!(svc.close_link_modes("dev-1", None).await.unwrap(), 1);
    let l = log(&writer).await;
    assert_eq!(l[1].2.as_deref(), Some(r#"{"reason":"timeout"}"#));
    assert_eq!(l[1].3, 10_000 + 100);
    assert!(svc.registry.get(&k).is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn actor_filter_returns_all_three_channels() {
    let (svc, _c, writer, _r, _d) = setup(100).await;
    add_second_admin(&writer).await;
    for k in [
        ModKey::Session("s".into()),
        ModKey::Desktop,
        link("dev-1", "inst-1", 2),
    ] {
        svc.mode_enable(&admin(2), k).await.unwrap();
    }
    svc.mode_enable(&admin(1), ModKey::Session("other".into()))
        .await
        .unwrap();
    let mut got: Vec<(String, String)> = rows(&svc, Some(2))
        .await
        .into_iter()
        .map(|r| (r.via, r.actor_label))
        .collect();
    got.sort();
    let want = [
        ("browser", "Петров П.П."),
        ("desktop", DESKTOP_ACTOR_LABEL),
        ("link", "Петров П.П. (Link)"),
    ]
    .map(|(v, l)| (v.to_string(), l.to_string()));
    assert_eq!(got, want);
}
