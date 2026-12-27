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
use crate::dto::im::PresenceState;
use crate::services::im_hub::{ImHub, ImSignal, PresenceChange};
use crate::services::presence_hub::PRESENCE_GRACE;

/// Период сверки.
const PRESENCE_PERIOD: Duration = Duration::from_secs(1);

/// Столько изменений за тик ещё уходят отдельными кадрами `im_presence`; больше —
/// одним кадром `im_presence_batch` (WR-01 ревью 55.2). Порог много меньше
/// `IM_CHANNEL_CAPACITY`: массовый тик (первый после запуска, импорт, отключение группы)
/// не должен переполнять канал и вызывать ресинк у всех клиентов.
pub const PRESENCE_SINGLE_FRAMES_MAX: usize = 16;

/// Рассылает изменения одного тика всем каналам.
pub fn publish_presence_changes(im_hub: &ImHub, changes: Vec<(i64, Option<PresenceState>)>) {
    if changes.is_empty() {
        return;
    }
    if changes.len() <= PRESENCE_SINGLE_FRAMES_MAX {
        for (user_id, state) in changes {
            im_hub.publish_all(ImSignal::Presence { user_id, state });
        }
        return;
    }
    let users = changes
        .into_iter()
        .map(|(user_id, state)| PresenceChange { user_id, state })
        .collect();
    im_hub.publish_all(ImSignal::PresenceBatch { users });
}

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
                Ok(Ok(ids)) => publish_presence_changes(&im_hub, hub.tick(Instant::now(), &ids)),
                Ok(Err(e)) => tracing::warn!("presence: список учётных записей не прочитан: {e}"),
                Err(e) => tracing::warn!("presence: задача чтения прервана: {e}"),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::im_hub::IM_CHANNEL_CAPACITY;
    use tokio::sync::broadcast::error::TryRecvError;

    fn drain(rx: &mut tokio::sync::broadcast::Receiver<ImSignal>) -> Vec<ImSignal> {
        let mut out = Vec::new();
        loop {
            match rx.try_recv() {
                Ok(s) => out.push(s),
                Err(TryRecvError::Empty) => return out,
                Err(e) => panic!("канал присутствия переполнен: {e:?}"),
            }
        }
    }

    /// WR-01: тик с изменениями больше ёмкости канала не даёт `Lagged`, а каждое
    /// изменение доходит до клиента ровно в исходном порядке.
    #[test]
    fn mass_tick_does_not_lag_channel() {
        let hub = ImHub::new();
        let mut rx = hub.subscribe(1);
        let n = IM_CHANNEL_CAPACITY as i64 + 50;
        let changes: Vec<_> = (1..=n)
            .map(|id| (id, Some(PresenceState::Offline)))
            .collect();
        publish_presence_changes(&hub, changes.clone());
        let got = drain(&mut rx);
        assert_eq!(got.len(), 1, "массовый тик — один кадр");
        let ImSignal::PresenceBatch { users } = &got[0] else {
            panic!("ожидался im_presence_batch: {got:?}");
        };
        let flat: Vec<_> = users.iter().map(|c| (c.user_id, c.state)).collect();
        assert_eq!(flat, changes);
    }

    /// Обычный тик (несколько изменений) идёт прежними кадрами `im_presence`.
    #[test]
    fn small_tick_keeps_single_frames() {
        let hub = ImHub::new();
        let mut rx = hub.subscribe(1);
        publish_presence_changes(&hub, vec![(5, Some(PresenceState::Away)), (6, None)]);
        assert_eq!(
            drain(&mut rx),
            vec![
                ImSignal::Presence {
                    user_id: 5,
                    state: Some(PresenceState::Away),
                },
                ImSignal::Presence {
                    user_id: 6,
                    state: None,
                },
            ]
        );
    }
}
