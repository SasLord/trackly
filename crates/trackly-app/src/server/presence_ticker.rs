//! Тикер присутствия (Phase 55.2): раз в период сверяет [`PresenceHub`] со списком
//! годных учётных записей и рассылает изменения всем открытым каналам IM.
//!
//! Запускается вместе с сервером приложения (все места вызова
//! `start_server_with_drain`, гейт `tests/presence_ticker_gate.rs`) и гаснет по
//! токену инстанса. Из `AppCtx::build` и `build_router` не запускается: иначе
//! кадры присутствия появлялись бы в тестах роутера, читающих «следующий кадр».
//!
//! [`PresenceHub`]: crate::services::presence_hub::PresenceHub

use std::time::{Duration, Instant};

use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;
use trackly_infra::repos::im_access;

use crate::context::AppCtx;
use crate::services::im_hub::ImSignal;
use crate::services::presence_hub::PRESENCE_GRACE;

/// Период сверки.
const PRESENCE_PERIOD: Duration = Duration::from_secs(1);

/// Запускает тикер с боевыми значениями.
pub fn spawn_presence_ticker(ctx: &AppCtx, token: CancellationToken) {
    spawn_presence_ticker_with(ctx, token, PRESENCE_PERIOD, PRESENCE_GRACE);
}

/// То же с заданными периодом и паузой до offline (для тестов).
pub fn spawn_presence_ticker_with(
    ctx: &AppCtx,
    token: CancellationToken,
    period: Duration,
    grace: Duration,
) {
    let hub = ctx.presence_hub.clone();
    let im_hub = ctx.im_hub.clone();
    let readers = ctx.readers.clone();
    hub.mark_started(Instant::now(), grace);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(period);
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                () = token.cancelled() => break,
                _ = interval.tick() => {}
            }
            let readers = readers.clone();
            // Условие годности исключает системного, отключённых и удалённых (D-03, D-12).
            let eligible = tokio::task::spawn_blocking(move || {
                im_access::eligible_user_ids_on(&readers.acquire())
            })
            .await;
            match eligible {
                Ok(Ok(ids)) => {
                    for (user_id, state) in hub.tick(Instant::now(), &ids) {
                        im_hub.publish_all(ImSignal::Presence { user_id, state });
                    }
                }
                Ok(Err(e)) => tracing::warn!("presence: список учётных записей не прочитан: {e}"),
                Err(e) => tracing::warn!("presence: задача чтения прервана: {e}"),
            }
        }
    });
}
