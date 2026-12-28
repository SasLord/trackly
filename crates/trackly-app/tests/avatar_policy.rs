//! Матрица прав на аватарку (55.3-06): D-04, D-05, D-07.

mod avatar_support;

use avatar_support as fx;
use trackly_app::context::AppCtx;
use trackly_app::dto::avatar::AvatarSaveDto;
use trackly_app::dto::printer::WsEvent;
use trackly_app::services::avatar_store::AvatarKind;
use trackly_app::tauri_cmds::settings_org::{
    build_settings_get_avatars, build_settings_set_avatars,
};
use trackly_core::auth::{Identity, Role};
use trackly_core::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Want {
    Done,
    Disabled,
    Forbidden,
}
use Want::{Disabled, Done, Forbidden};

#[derive(Debug, Clone, Copy)]
enum Whose {
    Own,
    Foreign,
}
use Whose::{Foreign, Own};

/// Значения настройки: строки нет, `1`, `0`.
const POLICIES: [Option<&str>; 3] = [None, Some("1"), Some("0")];
const ACTIONS: [&str; 3] = ["save", "crop_set", "delete"];

/// Роль, чьё фото и ожидание для каждого значения `POLICIES`. Для всех трёх
/// действий ожидание одинаково: 6 строк x 3 настройки x 3 действия = 54.
const MATRIX: [(Role, Whose, [Want; 3]); 6] = [
    (Role::Admin, Own, [Done, Done, Done]),
    (Role::Admin, Foreign, [Done, Done, Done]),
    (Role::Manager, Own, [Done, Done, Disabled]),
    (Role::Manager, Foreign, [Forbidden, Forbidden, Forbidden]),
    (Role::Employee, Own, [Done, Done, Disabled]),
    (Role::Employee, Foreign, [Forbidden, Forbidden, Forbidden]),
];

struct Env {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    admin: Identity,
    manager: Identity,
    employee: Identity,
    /// Чужой для всех троих.
    other: i64,
}

impl Env {
    fn who(&self, role: &Role) -> &Identity {
        match role {
            Role::Admin => &self.admin,
            Role::Manager => &self.manager,
            Role::Employee => &self.employee,
        }
    }

    /// Ключ стоящего фото; если фото нет, ставит его.
    async fn ensure_photo(&self, user: i64) -> String {
        if let Some((_, Some(key), _)) = fx::row(&self.ctx, user).await {
            return key;
        }
        let dto = self
            .ctx
            .avatars
            .save(
                &Identity::trusted_admin(),
                Some(user),
                fx::photo(),
                None,
                fx::top_left(),
            )
            .await;
        fx::saved(dto.unwrap()).0
    }
}

async fn env() -> Env {
    let (ctx, dir) = fx::make_test_ctx().await;
    let admin = fx::seed_user(&ctx, "pol_admin", "Иванов И.И.", Role::Admin).await;
    let manager = fx::seed_user(&ctx, "pol_manager", "Петров П.П.", Role::Manager).await;
    let employee = fx::seed_user(&ctx, "pol_employee", "Сидоров С.С.", Role::Employee).await;
    let other = fx::seed_user(&ctx, "pol_other", "Кузнецов К.К.", Role::Employee).await;
    Env {
        ctx,
        _dir: dir,
        admin: fx::ident(admin, Role::Admin),
        manager: fx::ident(manager, Role::Manager),
        employee: fx::ident(employee, Role::Employee),
        other,
    }
}

fn verdict(result: &Result<AvatarSaveDto, AppError>) -> Want {
    match result {
        Ok(dto) => match dto.reject_code.as_deref() {
            None => Done,
            Some("changes_disabled") => Disabled,
            Some(other) => panic!("неожиданный код {other}"),
        },
        Err(AppError::Forbidden) => Forbidden,
        Err(e) => panic!("неожиданная ошибка {e:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn matrix_role_target_policy_action() {
    let env = env().await;
    let svc = &env.ctx.avatars;
    let mut checked = 0;
    for (role, whose, wants) in &MATRIX {
        let who = env.who(role);
        let user = match whose {
            Own => who.user_id.unwrap(),
            Foreign => env.other,
        };
        for (policy, want) in POLICIES.iter().zip(wants) {
            fx::set_policy(&env.ctx, *policy).await;
            for action in ACTIONS {
                let case = format!("{role:?} {whose:?} запрет={policy:?} {action}");
                let key = env.ensure_photo(user).await;
                let before = (fx::row(&env.ctx, user).await, fx::files(&env.ctx));

                let ahead = match svc.begin_change(who, Some(user)).await {
                    Ok(Ok(id)) => {
                        assert_eq!(id, user, "{case}");
                        Done
                    }
                    Ok(Err("changes_disabled")) => Disabled,
                    Err(AppError::Forbidden) => Forbidden,
                    e => panic!("{case}: {e:?}"),
                };
                assert_eq!(ahead, *want, "begin_change: {case}");

                let result = match action {
                    "save" => {
                        svc.save(who, Some(user), fx::photo(), None, fx::top_left())
                            .await
                    }
                    "crop_set" => svc.crop_set(who, Some(user), key, fx::bottom_right()).await,
                    _ => svc.delete(who, Some(user)).await,
                };
                assert_eq!(verdict(&result), *want, "{case}");
                let after = (fx::row(&env.ctx, user).await, fx::files(&env.ctx));
                assert_eq!(after != before, *want == Done, "следы: {case}");
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 54);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ban_switched_on_during_upload_wins() {
    let env = env().await;
    let svc = &env.ctx.avatars;
    let who = &env.employee;
    let ahead = svc.begin_change(who, None).await.unwrap();
    assert_eq!(ahead, Ok(who.user_id.unwrap()));
    fx::set_policy(&env.ctx, Some("0")).await;
    let mut rx = env.ctx.ws_broadcast.subscribe();
    let dto = svc
        .save(who, None, fx::photo(), None, fx::top_left())
        .await
        .unwrap();
    assert_eq!(dto.reject_code.as_deref(), Some("changes_disabled"));
    assert!(fx::files(&env.ctx).is_empty());
    assert_eq!(fx::row(&env.ctx, who.user_id.unwrap()).await, None);
    assert!(fx::changes(&mut rx).is_empty());
}

/// Личность взята в начале запроса, а к записи автора понизили, отключили или
/// удалили: решает его состояние в транзакции.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn caller_state_at_write_time_wins() {
    let env = env().await;
    let svc = &env.ctx.avatars;
    let admin = env.admin.user_id.unwrap();
    let foreign = Some(env.other);
    let own = Some(admin);
    env.ensure_photo(env.other).await;
    env.ensure_photo(admin).await;

    for (change, targets) in [
        (
            "UPDATE users SET role = 'manager' WHERE login = 'pol_admin'",
            vec![foreign],
        ),
        (
            "UPDATE users SET role = 'admin', is_active = 0 WHERE login = 'pol_admin'",
            vec![foreign, own],
        ),
        (
            "UPDATE users SET is_active = 1, deleted_at_utc = 1700000000 WHERE login = 'pol_admin'",
            vec![foreign, own],
        ),
    ] {
        fx::sql(&env.ctx, change).await;
        for target in targets {
            let user = target.unwrap();
            let before = (fx::row(&env.ctx, user).await, fx::files(&env.ctx));
            let key = env.ensure_photo(user).await;
            let results = [
                svc.save(&env.admin, target, fx::photo(), None, fx::top_left())
                    .await,
                svc.delete(&env.admin, target).await,
            ];
            for r in results {
                assert!(matches!(r, Err(AppError::Forbidden)), "{change}: {r:?}");
            }
            // Удалённого владельца `crop_set` отсеивает раньше, кодом `user_gone`.
            let crop = svc
                .crop_set(&env.admin, target, key, fx::bottom_right())
                .await;
            assert!(!crop.is_ok_and(|d| d.reject_code.is_none()), "{change}");
            let after = (fx::row(&env.ctx, user).await, fx::files(&env.ctx));
            assert_eq!(after, before, "{change}");
        }
    }

    // Понижен при запрете: своё фото он больше не меняет.
    fx::sql(
        &env.ctx,
        "UPDATE users SET role = 'manager', deleted_at_utc = NULL WHERE login = 'pol_admin'",
    )
    .await;
    fx::set_policy(&env.ctx, Some("0")).await;
    let late = svc.delete(&env.admin, None).await.unwrap();
    assert_eq!(late.reject_code.as_deref(), Some("changes_disabled"));
}

/// Десктоп без входа действует от системного «Администратора» (`is_system`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn desktop_system_admin_keeps_working() {
    let env = env().await;
    let svc = &env.ctx.avatars;
    let system = env.ctx.auth.system_admin_identity().await.unwrap();
    assert!(system.user_id.is_some());
    for target in [None, Some(env.other)] {
        let save = svc
            .save(&system, target, fx::photo(), None, fx::top_left())
            .await;
        let (key, _) = fx::saved(save.unwrap());
        let crop = svc.crop_set(&system, target, key, fx::bottom_right()).await;
        fx::saved(crop.unwrap());
        let gone = svc.delete(&system, target).await.unwrap();
        assert_eq!(gone.reject_code, None);
    }
    assert!(fx::files(&env.ctx).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_owner_and_admin_read_the_source() {
    let env = env().await;
    let svc = &env.ctx.avatars;
    let owner = env.employee.user_id.unwrap();
    let key = env.ensure_photo(owner).await;
    // При запрете владелец читает свой исходник, но менять не может.
    fx::set_policy(&env.ctx, Some("0")).await;

    for who in [&env.employee, &env.admin, &Identity::trusted_admin()] {
        svc.open_for_read(who, owner, &key, AvatarKind::Source)
            .await
            .unwrap();
        let crop = svc.crop_get(who, Some(owner)).await.unwrap();
        assert_eq!(crop.version.as_deref(), Some(key.as_str()));
    }
    let stranger = fx::ident(env.other, Role::Employee);
    for who in [&env.manager, &stranger] {
        let source = svc
            .open_for_read(who, owner, &key, AvatarKind::Source)
            .await;
        assert!(matches!(source, Err(AppError::Forbidden)), "{source:?}");
        let crop = svc.crop_get(who, Some(owner)).await;
        assert!(matches!(crop, Err(AppError::Forbidden)), "{crop:?}");
        for kind in [AvatarKind::Small, AvatarKind::Large] {
            svc.open_for_read(who, owner, &key, kind).await.unwrap();
        }
    }
    let can_change = |who: Identity| async move { svc.snapshot(&who).await.unwrap().can_change };
    assert!(!can_change(env.employee.clone()).await);
    assert!(!can_change(env.manager.clone()).await);
    assert!(can_change(env.admin.clone()).await);
    fx::set_policy(&env.ctx, None).await;
    assert!(can_change(env.employee.clone()).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn target_must_exist_and_blocked_one_is_allowed() {
    let env = env().await;
    let svc = &env.ctx.avatars;
    let key = env.ensure_photo(env.other).await;
    fx::sql(
        &env.ctx,
        "UPDATE users SET is_active = 0 WHERE login = 'pol_other'",
    )
    .await;
    let blocked = svc
        .crop_set(&env.admin, Some(env.other), key, fx::bottom_right())
        .await
        .unwrap();
    let (key, _) = fx::saved(blocked);

    fx::sql(
        &env.ctx,
        "UPDATE users SET deleted_at_utc = 1700000000 WHERE login = 'pol_other'",
    )
    .await;
    for target in [env.other, 999_999] {
        let ahead = svc.begin_change(&env.admin, Some(target)).await.unwrap();
        assert_eq!(ahead, Err("user_gone"));
        let results = [
            svc.save(&env.admin, Some(target), fx::photo(), None, fx::top_left())
                .await,
            svc.crop_set(&env.admin, Some(target), key.clone(), fx::top_left())
                .await,
            svc.delete(&env.admin, Some(target)).await,
        ];
        for r in results {
            assert_eq!(r.unwrap().reject_code.as_deref(), Some("user_gone"));
        }
        // Чужому без права не сообщается, есть ли такой пользователь.
        let probe = svc.begin_change(&env.employee, Some(target)).await;
        assert!(matches!(probe, Err(AppError::Forbidden)), "{probe:?}");
    }
    assert_eq!(fx::files(&env.ctx), fx::files_of(&key));
}

/// Десктоп без входа: своего фото нет, чужое доступно.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn caller_without_id_needs_an_explicit_target() {
    let env = env().await;
    let svc = &env.ctx.avatars;
    let desktop = Identity::trusted_admin();
    let own = svc.begin_change(&desktop, None).await;
    assert!(matches!(own, Err(AppError::Forbidden)), "{own:?}");
    let own = svc.crop_get(&desktop, None).await;
    assert!(matches!(own, Err(AppError::Forbidden)), "{own:?}");
    assert!(!svc.snapshot(&desktop).await.unwrap().can_change);
    let foreign = svc.begin_change(&desktop, Some(env.other)).await.unwrap();
    assert_eq!(foreign, Ok(env.other));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn conversion_follows_the_ban_and_stores_nothing() {
    use base64::Engine as _;
    let env = env().await;
    let svc = &env.ctx.avatars;
    let ok = svc.heic_convert(&env.employee, fx::photo()).await.unwrap();
    assert_eq!(ok.reject_code, None);
    let jpeg = base64::engine::general_purpose::STANDARD
        .decode(ok.jpeg_base64.unwrap())
        .unwrap();
    let img = image::load_from_memory(&jpeg).unwrap();
    assert_eq!((img.width(), img.height()), (fx::PHOTO_W, fx::PHOTO_H));

    let bad = svc
        .heic_convert(&env.employee, fx::images::tiny_gif())
        .await
        .unwrap();
    assert_eq!(bad.reject_code.as_deref(), Some("gif"));

    fx::set_policy(&env.ctx, Some("0")).await;
    let denied = svc.heic_convert(&env.employee, fx::photo()).await.unwrap();
    assert_eq!(denied.reject_code.as_deref(), Some("changes_disabled"));
    assert_eq!(denied.jpeg_base64, None);
    let desktop = Identity::trusted_admin();
    let admin = svc.heic_convert(&desktop, fx::photo()).await.unwrap();
    assert_eq!(admin.reject_code, None);
    assert!(fx::files(&env.ctx).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn switch_is_admin_only_and_announced_once() {
    let env = env().await;
    let ctx = &env.ctx;
    let mut rx = ctx.ws_broadcast.subscribe();
    let mut announced = || {
        let mut n = 0;
        while let Ok(e) = rx.try_recv() {
            n += usize::from(matches!(e, WsEvent::AvatarPolicyChanged {}));
        }
        n
    };
    let allowed = || async {
        let dto = build_settings_get_avatars(ctx, &env.admin).await.unwrap();
        dto.user_change_allowed
    };
    let can_change = || async {
        ctx.avatars
            .snapshot(&env.employee)
            .await
            .unwrap()
            .can_change
    };

    // Строки в app_settings нет.
    assert!(allowed().await && can_change().await);
    build_settings_set_avatars(ctx, &env.admin, true)
        .await
        .unwrap();
    assert_eq!(announced(), 0, "значение не изменилось");

    for who in [&env.manager, &env.employee] {
        let set = build_settings_set_avatars(ctx, who, false).await;
        assert!(matches!(set, Err(AppError::Forbidden)), "{set:?}");
        let get = build_settings_get_avatars(ctx, who).await;
        assert!(matches!(get, Err(AppError::Forbidden)), "{get:?}");
    }
    assert!(allowed().await);
    assert_eq!(announced(), 0);

    for value in [false, true] {
        for expected in [1, 0] {
            build_settings_set_avatars(ctx, &env.admin, value)
                .await
                .unwrap();
            assert_eq!(announced(), expected, "{value}");
            assert_eq!((allowed().await, can_change().await), (value, value));
        }
    }
}
