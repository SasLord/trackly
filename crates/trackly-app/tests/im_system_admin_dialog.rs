//! GIN-01 (Фаза 47/52-22): системный «Администратор» (users.is_system) не открывает
//! диалог, не создаёт комнату и не добавляется участником. Имена вымышленные.

use std::time::Duration;

use trackly_core::auth::Role;
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::{build_ctx, ident, seed_room, seed_user};

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_system_admin_cannot_open_dialog_create_room_or_be_added() {
    timed!(async {
        let (ctx, _dir) = build_ctx().await;
        let ivanov = seed_user(&ctx, "sa_ivanov", "Иванов И.И.", "employee").await;
        // Системный пользователь уникален (UNIQUE по is_system): берём заведённого миграцией.
        let sys: i64 = ctx
            .writer
            .execute(|c| {
                c.query_row("SELECT id FROM users WHERE is_system = 1", [], |r| r.get(0))
                    .map_err(map_rusqlite)
            })
            .await
            .expect("системный пользователь есть");
        let sys_id = ident(sys, Role::Admin);

        // Системный открывает диалог с сотрудником - отказ, строк в БД не появляется.
        let r = ctx.im.open_dialog(&sys_id, ivanov).await;
        assert!(r.is_err(), "системный открыл диалог: {r:?}");
        // Сотрудник открывает диалог с системным - отказ.
        let r = ctx
            .im
            .open_dialog(&ident(ivanov, Role::Employee), sys)
            .await;
        assert!(r.is_err(), "диалог с системным создан: {r:?}");

        // Системный создаёт комнату - отказ.
        let r = ctx.im.room_create(&sys_id, "Общая", &[ivanov], false).await;
        assert!(r.is_err(), "системный создал комнату: {r:?}");

        // Системного нельзя добавить участником существующей комнаты.
        let conv = seed_room(&ctx, ivanov, "Рабочая", &[]).await;
        let r = ctx
            .im
            .members_add(&ident(ivanov, Role::Employee), conv, &[sys])
            .await;
        assert!(
            matches!(r, Err(AppError::Validation { .. })),
            "системный добавлен участником: {r:?}"
        );
    })
}
