//! ImHub — доставка сигналов мессенджера по каналу на пользователя (Phase 43, D-04).
//!
//! Старый `WsEvent`/`ws_broadcast` для IM не расширяется и `is_visible_to` не
//! используется: получатели определяются списком участников беседы, прочитанным
//! в транзакции записи. Сигнал не содержит тела сообщения — только «беседа
//! изменилась до rev N»; содержимое клиент забирает через sync.

use std::collections::HashMap;
use std::sync::Mutex;

use tokio::sync::broadcast;

use crate::dto::im::{PresenceState, TypingState};

/// Ёмкость канала одного пользователя; при переполнении подписчик получает Lagged
/// и обязан сделать resync.
pub const IM_CHANNEL_CAPACITY: usize = 256;

/// Одно изменение в пачке присутствия ([`ImSignal::PresenceBatch`]).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenceChange {
    pub user_id: i64,
    pub state: Option<PresenceState>,
}

/// Сигнал об изменении беседы.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "type")]
pub enum ImSignal {
    #[serde(rename = "im_changed", rename_all = "camelCase")]
    Changed { conversation_id: i64, rev: i64 },
    /// Личное состояние изменилось (курсор прочтения и т.п.), без тела (Phase 48 D-07).
    #[serde(rename = "im_state_changed", rename_all = "camelCase")]
    StateChanged {
        conversation_id: Option<i64>,
        scope: String,
    },
    /// Присутствие пользователя изменилось; `null` — кружка нет (Phase 55.2, D-12).
    #[serde(rename = "im_presence", rename_all = "camelCase")]
    Presence {
        user_id: i64,
        state: Option<PresenceState>,
    },
    /// Много изменений присутствия за один тик одним кадром (WR-01 ревью 55.2): иначе
    /// всплеск после запуска сервера переполняет канал (`Lagged` -> ресинк у всех).
    #[serde(rename = "im_presence_batch", rename_all = "camelCase")]
    PresenceBatch { users: Vec<PresenceChange> },
    /// Набор сообщения в беседе (Phase 55.2, D-14..D-17).
    #[serde(rename = "im_typing", rename_all = "camelCase")]
    Typing {
        conversation_id: i64,
        user_id: i64,
        user_name: String,
        state: TypingState,
    },
}

/// Каналы по пользователям.
#[derive(Debug, Default)]
pub struct ImHub {
    chans: Mutex<HashMap<i64, broadcast::Sender<ImSignal>>>,
}

impl ImHub {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<i64, broadcast::Sender<ImSignal>>> {
        self.chans.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Подписка пользователя; канал создаётся лениво.
    pub fn subscribe(&self, user_id: i64) -> broadcast::Receiver<ImSignal> {
        self.lock()
            .entry(user_id)
            .or_insert_with(|| broadcast::channel(IM_CHANNEL_CAPACITY).0)
            .subscribe()
    }

    /// Публикация только в существующие каналы получателей; отсутствие
    /// подписчиков — не ошибка.
    pub fn publish(&self, recipients: &[i64], signal: ImSignal) {
        let map = self.lock();
        for uid in recipients {
            if let Some(tx) = map.get(uid) {
                let _ = tx.send(signal.clone());
            }
        }
    }

    /// Публикация во все существующие каналы (присутствие видно всем вошедшим).
    pub fn publish_all(&self, signal: ImSignal) {
        for tx in self.lock().values() {
            let _ = tx.send(signal.clone());
        }
    }

    /// Удаляет каналы без подписчиков.
    pub fn prune(&self) {
        self.lock().retain(|_, tx| tx.receiver_count() > 0);
    }

    #[cfg(test)]
    fn channel_count(&self) -> usize {
        self.lock().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sig(rev: i64) -> ImSignal {
        ImSignal::Changed {
            conversation_id: 1,
            rev,
        }
    }

    #[tokio::test]
    async fn delivers_only_to_listed_recipients() {
        let hub = ImHub::new();
        let mut a = hub.subscribe(1);
        let mut b = hub.subscribe(2);
        let mut c = hub.subscribe(3);
        hub.publish(&[1, 2], sig(5));
        assert_eq!(a.try_recv().unwrap(), sig(5));
        assert_eq!(b.try_recv().unwrap(), sig(5));
        assert!(matches!(
            c.try_recv(),
            Err(broadcast::error::TryRecvError::Empty)
        ));
    }

    #[tokio::test]
    async fn publish_does_not_create_channel() {
        let hub = ImHub::new();
        hub.publish(&[42], sig(1));
        assert_eq!(hub.channel_count(), 0);
    }

    #[tokio::test]
    async fn prune_drops_dead_channels() {
        let hub = ImHub::new();
        let rx = hub.subscribe(1);
        let _keep = hub.subscribe(2);
        drop(rx);
        hub.prune();
        assert_eq!(hub.channel_count(), 1);
    }

    #[tokio::test]
    async fn overflow_yields_lagged() {
        let hub = ImHub::new();
        let mut rx = hub.subscribe(1);
        for i in 0..300 {
            hub.publish(&[1], sig(i));
        }
        assert!(matches!(
            rx.try_recv(),
            Err(broadcast::error::TryRecvError::Lagged(_))
        ));
    }

    #[tokio::test]
    async fn publish_all_reaches_every_channel_without_creating_new() {
        let hub = ImHub::new();
        let mut a = hub.subscribe(1);
        let mut b = hub.subscribe(2);
        hub.publish_all(sig(3));
        assert_eq!(a.try_recv().unwrap(), sig(3));
        assert_eq!(b.try_recv().unwrap(), sig(3));
        assert_eq!(hub.channel_count(), 2);
    }

    #[test]
    fn presence_and_typing_serialize_exact_json() {
        let s = serde_json::to_string(&ImSignal::Presence {
            user_id: 5,
            state: None,
        })
        .unwrap();
        assert_eq!(s, r#"{"type":"im_presence","userId":5,"state":null}"#);
        let s = serde_json::to_string(&ImSignal::Presence {
            user_id: 5,
            state: Some(PresenceState::Away),
        })
        .unwrap();
        assert_eq!(s, r#"{"type":"im_presence","userId":5,"state":"away"}"#);
        let s = serde_json::to_string(&ImSignal::PresenceBatch {
            users: vec![
                PresenceChange {
                    user_id: 5,
                    state: Some(PresenceState::Offline),
                },
                PresenceChange {
                    user_id: 6,
                    state: None,
                },
            ],
        })
        .unwrap();
        assert_eq!(
            s,
            r#"{"type":"im_presence_batch","users":[{"userId":5,"state":"offline"},{"userId":6,"state":null}]}"#
        );
        let s = serde_json::to_string(&ImSignal::Typing {
            conversation_id: 7,
            user_id: 5,
            user_name: "Иванов И.И.".into(),
            state: TypingState::Sticker,
        })
        .unwrap();
        assert_eq!(
            s,
            r#"{"type":"im_typing","conversationId":7,"userId":5,"userName":"Иванов И.И.","state":"sticker"}"#
        );
    }

    #[test]
    fn signal_serializes_exact_json() {
        let s = serde_json::to_string(&ImSignal::Changed {
            conversation_id: 7,
            rev: 9,
        })
        .unwrap();
        assert_eq!(s, r#"{"type":"im_changed","conversationId":7,"rev":9}"#);
        let s = serde_json::to_string(&ImSignal::StateChanged {
            conversation_id: Some(7),
            scope: "read".into(),
        })
        .unwrap();
        assert_eq!(
            s,
            r#"{"type":"im_state_changed","conversationId":7,"scope":"read"}"#
        );
        let s = serde_json::to_string(&ImSignal::StateChanged {
            conversation_id: None,
            scope: "prefs".into(),
        })
        .unwrap();
        assert_eq!(
            s,
            r#"{"type":"im_state_changed","conversationId":null,"scope":"prefs"}"#
        );
    }
}
