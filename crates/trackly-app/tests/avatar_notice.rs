//! Уведомление о действии Администратора над чужим фото (55.3-08): D-20, D-21.

mod avatar_support;

use avatar_support as fx;
use trackly_app::context::AppCtx;
use trackly_core::auth::{Identity, Role};

struct Env {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    admin: Identity,
    owner: Identity,
}

impl Env {
    async fn put(&self, who: &Identity, target: Option<i64>) {
        let dto = self
            .ctx
            .avatars
            .save(who, target, fx::photo(), None, fx::top_left())
            .await;
        fx::saved(dto.unwrap());
    }

    async fn take(&self, who: &Identity) -> Option<String> {
        self.ctx.avatars.notice_take(who).await.unwrap().kind
    }
}

async fn env() -> Env {
    let (ctx, dir) = fx::make_test_ctx().await;
    let admin = fx::seed_user(&ctx, "ntc_admin", "Иванов И.И.", Role::Admin).await;
    let owner = fx::seed_user(&ctx, "ntc_owner", "Петров П.П.", Role::Employee).await;
    Env {
        ctx,
        _dir: dir,
        admin: fx::ident(admin, Role::Admin),
        owner: fx::ident(owner, Role::Employee),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn avatar_notice_is_given_to_the_owner_once() {
    let e = env().await;
    assert_eq!(e.take(&e.owner).await, None, "строки ещё нет");
    e.put(&e.admin, e.owner.user_id).await;
    let mut rx = e.ctx.ws_broadcast.subscribe();
    let rev = fx::row(&e.ctx, e.owner.user_id.unwrap()).await.unwrap().0;

    // Чужие вызовы уведомление не забирают.
    assert_eq!(e.take(&e.admin).await, None);
    assert_eq!(e.take(&Identity::trusted_admin()).await, None);
    assert_eq!(e.take(&e.owner).await.as_deref(), Some("changed"));
    assert_eq!(e.take(&e.owner).await, None);

    let after = fx::row(&e.ctx, e.owner.user_id.unwrap()).await.unwrap();
    assert_eq!(after.0, rev);
    assert!(rx.try_recv().is_err(), "событий быть не должно");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_last_action_is_kept() {
    let e = env().await;
    e.put(&e.admin, e.owner.user_id).await;
    let deleted = e.ctx.avatars.delete(&e.admin, e.owner.user_id).await;
    assert_eq!(deleted.unwrap().reject_code, None);
    assert_eq!(e.take(&e.owner).await.as_deref(), Some("deleted"));
    assert_eq!(e.take(&e.owner).await, None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn admin_gets_nothing_for_his_own_photo() {
    let e = env().await;
    e.put(&e.admin, None).await;
    // Та же цель, названная явно.
    e.put(&e.admin, e.admin.user_id).await;
    assert_eq!(e.take(&e.admin).await, None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn own_change_after_the_admin_clears_the_notice() {
    let e = env().await;
    e.put(&e.admin, e.owner.user_id).await;
    e.put(&e.owner, None).await;
    assert_eq!(e.take(&e.owner).await, None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_devices_at_once_get_it_exactly_once() {
    let e = env().await;
    for round in 0..5 {
        e.put(&e.admin, e.owner.user_id).await;
        let spawn = || {
            let (svc, who) = (e.ctx.avatars.clone(), e.owner.clone());
            tokio::spawn(async move { svc.notice_take(&who).await.unwrap().kind })
        };
        let (a, b) = (spawn(), spawn());
        let got = [a.await.unwrap(), b.await.unwrap()];
        let given: Vec<_> = got.iter().flatten().collect();
        assert_eq!(given, ["changed"], "круг {round}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_ban_does_not_hide_the_notice() {
    let e = env().await;
    fx::set_policy(&e.ctx, Some("0")).await;
    e.put(&e.admin, e.owner.user_id).await;
    assert_eq!(e.take(&e.owner).await.as_deref(), Some("changed"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn desktop_system_admin_leaves_a_notice() {
    let e = env().await;
    let desktop = e.ctx.auth.system_admin_identity().await.unwrap();
    assert!(desktop.user_id.is_some());
    e.put(&desktop, e.owner.user_id).await;
    assert_eq!(e.take(&desktop).await, None);
    assert_eq!(e.take(&e.owner).await.as_deref(), Some("changed"));
}
