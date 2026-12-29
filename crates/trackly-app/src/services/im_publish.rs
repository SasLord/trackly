//! Публикация сигналов чата: канал выбирается здесь и только здесь (Phase 56).
//!
//! Беседа заявки сигналит через `WsEvent` (браузер и мост в окно десктопа) и никогда
//! через `ImHub`: его слушают Link и список бесед, где заявок быть не должно. Остальные
//! виды сигналят только через `ImHub`, кадры прежние.
//!
//! Вид беседы определяет `RequestAudience`, прочитанный в транзакции записи. Вызывать
//! только ПОСЛЕ `.await` писателя; сам издатель к БД не обращается.

use std::sync::Arc;

use tokio::sync::broadcast::Sender;
use trackly_infra::repos::im_ops::{ImEffect, RequestAudience};
use trackly_infra::repos::request_chat::ClearedDrafts;

use super::im_hub::{ImHub, ImSignal};
use crate::dto::im::TypingState;
use crate::dto::printer::{RequestChatScope, WsEvent};

/// Что изменилось в состоянии беседы, пока лента прежняя.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateScope {
    Read,
    Reaction,
    Draft,
    Mute,
    /// Прочитанные события заявки; у остальных видов событий нет.
    Events,
    /// Список бесед пользователя; заявок в нём нет.
    List,
    /// Оформление Link, беседы не касается.
    Prefs,
    /// Пометка об отсутствующем адресате; в заявке такое упоминание отклоняется.
    MentionNotice,
}

impl StateScope {
    /// `None` - у бесед `ImHub` такого состояния не бывает.
    fn im(self) -> Option<&'static str> {
        Some(match self {
            Self::Read => "read",
            Self::Reaction => "reaction",
            Self::Draft => "draft",
            Self::Mute => "mute",
            Self::List => "list",
            Self::Prefs => "prefs",
            Self::MentionNotice => "mention_notice",
            Self::Events => return None,
        })
    }

    /// `None` - у заявки такого состояния не бывает.
    fn request(self) -> Option<RequestChatScope> {
        match self {
            Self::Read => Some(RequestChatScope::Read),
            Self::Reaction => Some(RequestChatScope::Reaction),
            Self::Draft => Some(RequestChatScope::Draft),
            Self::Mute => Some(RequestChatScope::Mute),
            Self::Events => Some(RequestChatScope::Events),
            Self::List | Self::Prefs | Self::MentionNotice => None,
        }
    }
}

/// Издатель сигналов чата. `default()` молчит: так живут фикстуры без каналов.
#[derive(Clone, Default)]
pub struct ImPublisher {
    hub: Option<Arc<ImHub>>,
    ws: Option<Arc<Sender<WsEvent>>>,
}

impl ImPublisher {
    pub fn new(hub: Arc<ImHub>, ws: Arc<Sender<WsEvent>>) -> Self {
        Self {
            hub: Some(hub),
            ws: Some(ws),
        }
    }

    fn to_hub(&self, recipients: &[i64], signal: ImSignal) {
        if let Some(hub) = &self.hub {
            hub.publish(recipients, signal);
        }
    }

    /// Ошибка отправки означает «подписчиков нет» и не важна.
    fn to_ws(&self, event: WsEvent) {
        if let Some(ws) = &self.ws {
            let _ = ws.send(event);
        }
    }

    /// Лента беседы изменилась до `rev`.
    pub fn changed(&self, effect: &ImEffect, actor_user_id: Option<i64>) {
        match &effect.request {
            Some(a) => self.to_ws(WsEvent::RequestChatChanged {
                request_id: a.request_id,
                conversation_id: effect.conversation_id,
                rev: effect.rev,
                actor_user_id,
                requested_by_user_id: a.requested_by_user_id,
                participant_user_ids: a.participant_user_ids.clone(),
            }),
            None => self.to_hub(
                &effect.recipients,
                ImSignal::Changed {
                    conversation_id: effect.conversation_id,
                    rev: effect.rev,
                },
            ),
        }
    }

    /// Состояние беседы изменилось. `recipients` - адресаты `ImHub`; `owner` - владелец
    /// личного состояния заявки: `None` только там, где событие нужно всем с доступом
    /// (прочтение ради ✓✓), черновик и заглушение без владельца не увидит никто.
    pub fn state(
        &self,
        scope: StateScope,
        conversation_id: Option<i64>,
        owner: Option<i64>,
        recipients: &[i64],
        request: Option<&RequestAudience>,
    ) {
        let Some(a) = request else {
            let Some(im_scope) = scope.im() else {
                tracing::warn!(?scope, "im_publish: состояние бывает только у чата заявки");
                return;
            };
            self.to_hub(
                recipients,
                ImSignal::StateChanged {
                    conversation_id,
                    scope: im_scope.to_string(),
                },
            );
            return;
        };
        let (Some(scope), Some(conversation_id)) = (scope.request(), conversation_id) else {
            tracing::warn!(?scope, "im_publish: у чата заявки нет такого состояния");
            return;
        };
        self.to_ws(WsEvent::RequestChatState {
            request_id: a.request_id,
            conversation_id,
            scope,
            user_id: owner,
            requested_by_user_id: a.requested_by_user_id,
            participant_user_ids: a.participant_user_ids.clone(),
        });
    }

    /// Заявка закрыта или удалена: каждому, чей черновик стёрт, чтобы текст исчез и на
    /// других его местах.
    pub fn drafts_cleared(&self, cleared: Option<&ClearedDrafts>) {
        let Some(c) = cleared else {
            return;
        };
        for user in &c.user_ids {
            self.state(
                StateScope::Draft,
                Some(c.conversation_id),
                Some(*user),
                &[],
                Some(&c.audience),
            );
        }
    }

    /// Набор текста. `recipients` уже без самого пишущего.
    pub fn typing(
        &self,
        conversation_id: i64,
        user_id: i64,
        user_name: String,
        state: TypingState,
        recipients: &[i64],
        request: Option<&RequestAudience>,
    ) {
        match request {
            Some(a) => self.to_ws(WsEvent::RequestChatTyping {
                request_id: a.request_id,
                conversation_id,
                user_id,
                user_name,
                state,
                requested_by_user_id: a.requested_by_user_id,
                participant_user_ids: a.participant_user_ids.clone(),
            }),
            None => self.to_hub(
                recipients,
                ImSignal::Typing {
                    conversation_id,
                    user_id,
                    user_name,
                    state,
                },
            ),
        }
    }

    /// Набор файлов сообщений заявки изменился: блок «Вложения» перечитывает список.
    /// У остальных видов такого блока нет.
    pub fn attachments_changed(&self, request: Option<&RequestAudience>) {
        let Some(a) = request else {
            return;
        };
        self.to_ws(WsEvent::AttachmentsChanged {
            parent_kind: "request".to_string(),
            parent_id: a.request_id,
            requested_by_user_id: a.requested_by_user_id,
            participant_user_ids: a.participant_user_ids.clone(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::broadcast::{channel, Receiver};

    const CONV: i64 = 70;
    const OWNER: i64 = 1;
    const PEER: i64 = 2;

    struct Bench {
        publisher: ImPublisher,
        hub: [Receiver<ImSignal>; 2],
        ws: Receiver<WsEvent>,
    }

    fn bench() -> Bench {
        let hub = Arc::new(ImHub::new());
        let (tx, ws) = channel(16);
        Bench {
            hub: [hub.subscribe(OWNER), hub.subscribe(PEER)],
            publisher: ImPublisher::new(hub, Arc::new(tx)),
            ws,
        }
    }

    impl Bench {
        fn hub_signals(&mut self) -> Vec<ImSignal> {
            self.hub
                .iter_mut()
                .flat_map(|rx| std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>())
                .collect()
        }

        fn ws_events(&mut self) -> Vec<serde_json::Value> {
            std::iter::from_fn(|| self.ws.try_recv().ok())
                .map(|e| serde_json::to_value(e).unwrap())
                .collect()
        }
    }

    fn audience() -> RequestAudience {
        RequestAudience {
            request_id: 5,
            requested_by_user_id: Some(OWNER),
            participant_user_ids: vec![PEER],
        }
    }

    fn effect(request: Option<RequestAudience>) -> ImEffect {
        ImEffect {
            conversation_id: CONV,
            rev: 9,
            recipients: vec![OWNER, PEER],
            request,
        }
    }

    /// Все виды сигналов одной беседы.
    fn publish_all(p: &ImPublisher, request: Option<RequestAudience>) {
        let a = request.as_ref();
        p.changed(&effect(request.clone()), Some(PEER));
        for scope in [
            StateScope::Read,
            StateScope::Reaction,
            StateScope::Draft,
            StateScope::Mute,
            StateScope::Events,
            StateScope::List,
            StateScope::Prefs,
            StateScope::MentionNotice,
        ] {
            p.state(scope, Some(CONV), Some(OWNER), &[OWNER], a);
        }
        p.typing(
            CONV,
            PEER,
            "Иванов И.И.".into(),
            TypingState::Typing,
            &[OWNER],
            a,
        );
        p.attachments_changed(a);
    }

    #[tokio::test]
    async fn request_goes_to_ws_only() {
        let mut b = bench();
        publish_all(&b.publisher, Some(audience()));
        assert_eq!(b.hub_signals(), vec![], "заявка не сигналит через ImHub");
        let events = b.ws_events();
        let kinds: Vec<_> = events
            .iter()
            .map(|e| (e["type"].as_str().unwrap(), e["scope"].as_str()))
            .collect();
        assert_eq!(
            kinds,
            [
                ("request_chat_changed", None),
                ("request_chat_state", Some("read")),
                ("request_chat_state", Some("reaction")),
                ("request_chat_state", Some("draft")),
                ("request_chat_state", Some("mute")),
                ("request_chat_state", Some("events")),
                ("request_chat_typing", None),
                ("attachments_changed", None),
            ]
        );
        for e in &events {
            assert_eq!(e["requestedByUserId"], OWNER, "{e}");
            assert_eq!(e["participantUserIds"], serde_json::json!([PEER]), "{e}");
        }
        assert_eq!(events[0]["requestId"], 5);
        assert_eq!(events[0]["conversationId"], CONV);
        assert_eq!(events[0]["rev"], 9);
        assert_eq!(events[0]["actorUserId"], PEER);
        assert_eq!(events[1]["userId"], OWNER);
        assert_eq!(events[7]["parentKind"], "request");
        assert_eq!(events[7]["parentId"], 5);
    }

    #[tokio::test]
    async fn room_goes_to_hub_only() {
        let mut b = bench();
        publish_all(&b.publisher, None);
        assert_eq!(b.ws_events(), Vec::<serde_json::Value>::new());
        let state = |scope: &str| ImSignal::StateChanged {
            conversation_id: Some(CONV),
            scope: scope.to_string(),
        };
        let changed = ImSignal::Changed {
            conversation_id: CONV,
            rev: 9,
        };
        assert_eq!(
            b.hub_signals(),
            [
                changed.clone(),
                state("read"),
                state("reaction"),
                state("draft"),
                state("mute"),
                state("list"),
                state("prefs"),
                state("mention_notice"),
                ImSignal::Typing {
                    conversation_id: CONV,
                    user_id: PEER,
                    user_name: "Иванов И.И.".into(),
                    state: TypingState::Typing,
                },
                // второй получатель видит только изменение ленты
                changed,
            ]
        );
    }

    #[test]
    fn default_publisher_is_silent() {
        publish_all(&ImPublisher::default(), Some(audience()));
        publish_all(&ImPublisher::default(), None);
    }
}
