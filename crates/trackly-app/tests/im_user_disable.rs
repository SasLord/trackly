//! Каскад отключения пользователя в чате (Phase 47-07, CHT-04/05/12, D-03/05/06/10).
//! Три пути отключения: update_user(is_active=false), delete_user, отклонение
//! принятой AD-регистрации. Имена вымышленные.

mod im_support;
use im_support::{build_ctx, drain, seed_room, seed_user, seed_user_with, system_messages};
use rusqlite::params;
use trackly_app::context::AppCtx;
use trackly_app::dto::auth::UserPatch;
use trackly_app::dto::request::RequestTransitionPayload;
use trackly_app::services::im_hub::ImSignal;
use trackly_core::auth::{Identity, Role};
use trackly_infra::error_conversions::map_rusqlite;

fn admin() -> Identity {
    Identity {
        user_id: None,
        role: Role::Admin,
    }
}

fn deactivate_patch() -> UserPatch {
    UserPatch {
        full_name: None,
        role: None,
        email: None,
        is_active: Some(false),
        password: None,
    }
}

async fn version_of(ctx: &AppCtx, id: i64) -> i64 {
    ctx.auth.get_user_by_id(id).await.unwrap().version
}

async fn disable_via_update(ctx: &AppCtx, id: i64) {
    let v = version_of(ctx, id).await;
    ctx.auth
        .update_user(id, v, deactivate_patch(), &admin())
        .await
        .expect("update_user");
}

async fn disable_via_delete(ctx: &AppCtx, id: i64) {
    let v = version_of(ctx, id).await;
    ctx.auth
        .delete_user(id, v, &admin())
        .await
        .expect("delete_user");
}

/// Принятая AD-регистрация (пользователь активен) и её отклонение.
async fn disable_via_reject(ctx: &AppCtx, id: i64) {
    let request_id: i64 = ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO requests \
                 (request_type, status, requested_by_user_id, description, ad_subtype, \
                  created_at_utc, updated_at_utc, version) \
                 VALUES ('ad_register', 'open', ?1, 'рег', 'register', 1700000000, 1700000000, 1)",
                params![id],
            )
            .map_err(map_rusqlite)?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .unwrap();
    ctx.requests
        .transition(
            RequestTransitionPayload::Reject {
                request_id,
                version: 1,
                notes: None,
            },
            &admin(),
        )
        .await
        .expect("reject ad_register");
}

async fn members(ctx: &AppCtx, conv: i64) -> Vec<(i64, String, bool)> {
    ctx.writer
        .execute(move |conn| {
            let mut st = conn
                .prepare(
                    "SELECT user_id, role, left_at_utc IS NOT NULL FROM im_members \
                     WHERE conversation_id = ?1 ORDER BY user_id",
                )
                .map_err(map_rusqlite)?;
            let rows = st
                .query_map([conv], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(map_rusqlite)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
        })
        .await
        .unwrap()
}

async fn archived(ctx: &AppCtx, conv: i64) -> bool {
    ctx.writer
        .execute(move |conn| {
            conn.query_row(
                "SELECT archived_at_utc IS NOT NULL FROM im_conversations WHERE id = ?1",
                [conv],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)
        })
        .await
        .unwrap()
}

async fn set_joined(ctx: &AppCtx, conv: i64, user: i64, at: i64) {
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE im_members SET joined_at_utc = ?3 \
                 WHERE conversation_id = ?1 AND user_id = ?2",
                params![conv, user, at],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
}

#[derive(Clone, Copy, Debug)]
enum Path {
    Update,
    Delete,
    Reject,
}

async fn disable(ctx: &AppCtx, p: Path, id: i64) {
    match p {
        Path::Update => disable_via_update(ctx, id).await,
        Path::Delete => disable_via_delete(ctx, id).await,
        Path::Reject => disable_via_reject(ctx, id).await,
    }
}

const PATHS: [Path; 3] = [Path::Update, Path::Delete, Path::Reject];

#[tokio::test]
async fn member_leaves_rooms_with_line_and_signal_on_every_path() {
    for (n, p) in PATHS.into_iter().enumerate() {
        let (ctx, _d) = build_ctx().await;
        let author = seed_user(&ctx, &format!("dis_a{n}"), "Иванов И.И.", "employee").await;
        let m = seed_user(&ctx, &format!("dis_m{n}"), "Петров П.П.", "employee").await;
        let rest = seed_user(&ctx, &format!("dis_r{n}"), "Сидорова А.В.", "employee").await;
        let conv = seed_room(&ctx, author, "Отдел", &[m, rest]).await;
        let mut rx = ctx.im_hub.subscribe(rest);
        drain(&mut rx);

        disable(&ctx, p, m).await;

        let mem = members(&ctx, conv).await;
        assert!(mem.iter().any(|(u, _, left)| *u == m && *left), "{p:?}");
        let msgs = system_messages(&ctx, conv).await;
        assert_eq!(
            msgs.last().map(|x| x.1.as_str()),
            Some("Участник отключён: Петров П.П."),
            "{p:?}: {msgs:?}"
        );
        let sig = drain(&mut rx);
        assert!(
            sig.iter()
                .any(|s| matches!(s, ImSignal::Changed { conversation_id, .. } if *conversation_id == conv)),
            "{p:?}: оставшийся участник обязан получить im_changed"
        );
    }
}

#[tokio::test]
async fn disabled_author_hands_role_to_oldest_member_after_disable_line() {
    for (n, p) in PATHS.into_iter().enumerate() {
        let (ctx, _d) = build_ctx().await;
        let author = seed_user(&ctx, &format!("dia_a{n}"), "Иванов И.И.", "employee").await;
        let old = seed_user(&ctx, &format!("dia_o{n}"), "Петров П.П.", "employee").await;
        let young = seed_user(&ctx, &format!("dia_y{n}"), "Сидорова А.В.", "employee").await;
        let conv = seed_room(&ctx, author, "Отдел", &[old, young]).await;
        set_joined(&ctx, conv, old, 1_700_000_100).await;
        set_joined(&ctx, conv, young, 1_700_000_200).await;

        disable(&ctx, p, author).await;

        let msgs: Vec<String> = system_messages(&ctx, conv)
            .await
            .into_iter()
            .map(|x| x.1)
            .collect();
        let i_dis = msgs
            .iter()
            .position(|t| t == "Участник отключён: Иванов И.И.")
            .unwrap_or_else(|| panic!("{p:?}: нет строки отключения: {msgs:?}"));
        let i_new = msgs
            .iter()
            .position(|t| t == "Новый Автор: Петров П.П.")
            .unwrap_or_else(|| panic!("{p:?}: нет строки нового Автора: {msgs:?}"));
        assert!(i_dis < i_new, "{p:?}: порядок строк: {msgs:?}");
        let mem = members(&ctx, conv).await;
        let creators: Vec<_> = mem
            .iter()
            .filter(|(_, r, left)| r == "creator" && !*left)
            .collect();
        assert_eq!(creators.len(), 1, "{p:?}: {mem:?}");
        assert_eq!(creators[0].0, old, "{p:?}");
    }
}

#[tokio::test]
async fn tie_on_joined_at_goes_to_smaller_user_id() {
    let (ctx, _d) = build_ctx().await;
    let author = seed_user(&ctx, "tie_a", "Иванов И.И.", "employee").await;
    let x = seed_user(&ctx, "tie_x", "Петров П.П.", "employee").await;
    let y = seed_user(&ctx, "tie_y", "Сидорова А.В.", "employee").await;
    let conv = seed_room(&ctx, author, "Отдел", &[y, x]).await;
    set_joined(&ctx, conv, x, 1_700_000_100).await;
    set_joined(&ctx, conv, y, 1_700_000_100).await;
    disable_via_update(&ctx, author).await;
    let mem = members(&ctx, conv).await;
    let creator = mem.iter().find(|(_, r, l)| r == "creator" && !*l).unwrap();
    assert_eq!(creator.0, x.min(y));
}

#[tokio::test]
async fn sole_member_disabled_archives_room() {
    for (n, p) in PATHS.into_iter().enumerate() {
        let (ctx, _d) = build_ctx().await;
        let author = seed_user(&ctx, &format!("sol_a{n}"), "Иванов И.И.", "employee").await;
        let conv = seed_room(&ctx, author, "Один", &[]).await;

        disable(&ctx, p, author).await;

        let msgs: Vec<String> = system_messages(&ctx, conv)
            .await
            .into_iter()
            .map(|x| x.1)
            .collect();
        assert!(
            msgs.iter().any(|t| t == "Участник отключён: Иванов И.И."),
            "{p:?}: {msgs:?}"
        );
        assert_eq!(
            msgs.last().map(String::as_str),
            Some("Комната перенесена в архив"),
            "{p:?}: {msgs:?}"
        );
        assert!(archived(&ctx, conv).await, "{p:?}");
    }
}

#[tokio::test]
async fn dialog_untouched_and_no_auto_return_on_revival() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "dlg_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "dlg_b", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "dlg_c", "Сидорова А.В.", "employee").await;
    let dialog = im_support::create_conversation(&ctx, a, "dialog", None, &[b])
        .await
        .unwrap();
    let room = seed_room(&ctx, a, "Отдел", &[b, c]).await;

    disable_via_update(&ctx, b).await;

    let dm = members(&ctx, dialog).await;
    assert!(
        dm.iter().all(|(_, _, left)| !*left),
        "диалог тронут: {dm:?}"
    );
    assert!(members(&ctx, room)
        .await
        .iter()
        .any(|(u, _, left)| *u == b && *left));

    // Обратное включение: участие в комнате не возвращается.
    let v = version_of(&ctx, b).await;
    ctx.auth
        .update_user(
            b,
            v,
            UserPatch {
                is_active: Some(true),
                ..deactivate_patch()
            },
            &admin(),
        )
        .await
        .expect("re-enable");
    assert!(members(&ctx, room)
        .await
        .iter()
        .any(|(u, _, left)| *u == b && *left));
    assert!(members(&ctx, dialog)
        .await
        .iter()
        .all(|(_, _, left)| !*left));
}

#[tokio::test]
async fn refused_disable_leaves_rooms_untouched() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ref_a", "Иванов И.И.", "employee").await;
    // Последний активный администратор: отключить и удалить его нельзя.
    let sys = seed_user_with(&ctx, "ref_adm", "Смирнов С.С.", "admin", true, false).await;
    let conv = seed_room(&ctx, a, "Отдел", &[sys]).await;
    let before = system_messages(&ctx, conv).await;

    let v = version_of(&ctx, sys).await;
    let r = ctx
        .auth
        .update_user(sys, v, deactivate_patch(), &admin())
        .await;
    assert!(r.is_err(), "последнего администратора нельзя отключить");
    let v = version_of(&ctx, sys).await;
    assert!(ctx.auth.delete_user(sys, v, &admin()).await.is_err());

    assert_eq!(system_messages(&ctx, conv).await, before);
    assert!(members(&ctx, conv).await.iter().all(|(_, _, l)| !*l));
}

#[tokio::test]
async fn update_without_deactivation_does_not_touch_rooms() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "nod_a", "Иванов И.И.", "employee").await;
    let m = seed_user(&ctx, "nod_m", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, a, "Отдел", &[m]).await;
    let before = system_messages(&ctx, conv).await;
    let v = version_of(&ctx, m).await;
    ctx.auth
        .update_user(
            m,
            v,
            UserPatch {
                full_name: Some("Петров П.П.".to_string()),
                is_active: None,
                ..deactivate_patch()
            },
            &admin(),
        )
        .await
        .unwrap();
    assert_eq!(system_messages(&ctx, conv).await, before);
    assert!(members(&ctx, conv).await.iter().all(|(_, _, l)| !*l));
}

fn changed_for(sig: &[ImSignal], conv: i64) -> usize {
    sig.iter()
        .filter(
            |s| matches!(s, ImSignal::Changed { conversation_id, .. } if *conversation_id == conv),
        )
        .count()
}

#[tokio::test]
async fn dialog_peer_gets_changed_on_every_disable_path_and_disabled_gets_none() {
    for (n, p) in PATHS.into_iter().enumerate() {
        let (ctx, _d) = build_ctx().await;
        let a = seed_user(&ctx, &format!("dsg_a{n}"), "Иванов И.И.", "employee").await;
        let b = seed_user(&ctx, &format!("dsg_b{n}"), "Петров П.П.", "employee").await;
        let lone = seed_user(&ctx, &format!("dsg_l{n}"), "Сидорова А.В.", "employee").await;
        let dialog = im_support::create_conversation(&ctx, a, "dialog", None, &[b])
            .await
            .unwrap();
        let mut rx_a = ctx.im_hub.subscribe(a);
        let mut rx_b = ctx.im_hub.subscribe(b);
        let mut rx_l = ctx.im_hub.subscribe(lone);
        drain(&mut rx_a);
        drain(&mut rx_b);
        drain(&mut rx_l);

        disable(&ctx, p, b).await;

        let sa = drain(&mut rx_a);
        assert_eq!(changed_for(&sa, dialog), 1, "{p:?}: собеседник: {sa:?}");
        let sb = drain(&mut rx_b);
        assert_eq!(
            changed_for(&sb, dialog),
            0,
            "{p:?}: отключённому сигнала нет"
        );
        assert!(drain(&mut rx_l).is_empty(), "{p:?}: посторонний");
    }
}

#[tokio::test]
async fn dialog_peer_gets_changed_on_reenable_via_update() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "ren_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "ren_b", "Петров П.П.", "employee").await;
    let dialog = im_support::create_conversation(&ctx, a, "dialog", None, &[b])
        .await
        .unwrap();
    disable_via_update(&ctx, b).await;
    let mut rx_a = ctx.im_hub.subscribe(a);
    drain(&mut rx_a);
    let v = version_of(&ctx, b).await;
    ctx.auth
        .update_user(
            b,
            v,
            UserPatch {
                is_active: Some(true),
                ..deactivate_patch()
            },
            &admin(),
        )
        .await
        .unwrap();
    assert_eq!(changed_for(&drain(&mut rx_a), dialog), 1);
}

#[tokio::test]
async fn dialog_peer_gets_changed_on_create_user_revive() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "rev_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "rev_b", "Петров П.П.", "employee").await;
    let dialog = im_support::create_conversation(&ctx, a, "dialog", None, &[b])
        .await
        .unwrap();
    disable_via_delete(&ctx, b).await;
    let mut rx_a = ctx.im_hub.subscribe(a);
    drain(&mut rx_a);
    ctx.auth
        .create_user(
            trackly_app::dto::auth::UserNew {
                login: "rev_b".to_string(),
                full_name: "Петров П.П.".to_string(),
                password: "correct-horse-1".to_string(),
                role: "employee".to_string(),
                email: None,
            },
            &admin(),
        )
        .await
        .expect("revive");
    assert_eq!(changed_for(&drain(&mut rx_a), dialog), 1);
}

#[tokio::test]
async fn refused_disable_sends_no_dialog_signal() {
    let (ctx, _d) = build_ctx().await;
    let a = seed_user(&ctx, "rfd_a", "Иванов И.И.", "employee").await;
    let sys = seed_user_with(&ctx, "rfd_adm", "Смирнов С.С.", "admin", true, false).await;
    let dialog = im_support::create_conversation(&ctx, a, "dialog", None, &[sys])
        .await
        .unwrap();
    let mut rx_a = ctx.im_hub.subscribe(a);
    drain(&mut rx_a);
    let v = version_of(&ctx, sys).await;
    assert!(ctx
        .auth
        .update_user(sys, v, deactivate_patch(), &admin())
        .await
        .is_err());
    assert_eq!(changed_for(&drain(&mut rx_a), dialog), 0);
}
