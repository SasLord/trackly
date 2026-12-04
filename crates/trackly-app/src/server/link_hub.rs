//! LinkHub — разрыв WebSocket-соединений Link по устройству или пользователю
//! (Phase 44, D-14). Хаб не знает про БД: сервис отзыва зовёт его после коммита.

use std::sync::Mutex;

use tokio_util::sync::CancellationToken;

/// Адресный сигнал устройству (D-08). Кадр наружу не несёт ни версии, ни слов о канале.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkSignal {
    /// Назначение сборки изменилось: устройству стоит проверить обновление.
    UpdateHint,
    /// «Обновить сейчас» (D-05): кадр без версий и слов о каналах.
    UpdateNow,
}

/// Результат регистрации соединения: токен отзыва и приёмник адресных сигналов.
#[derive(Debug)]
pub struct LinkRegistration {
    pub token: CancellationToken,
    pub signals: tokio::sync::mpsc::UnboundedReceiver<LinkSignal>,
}

#[derive(Debug)]
struct Entry {
    device_id: String,
    user_id: Option<i64>,
    token: CancellationToken,
    signals: tokio::sync::mpsc::UnboundedSender<LinkSignal>,
}

/// Реестр живых соединений Link.
#[derive(Debug, Default)]
pub struct LinkHub {
    entries: Mutex<Vec<Entry>>,
}

impl LinkHub {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Entry>> {
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Запись жива: токен не отменён и приёмник сигналов (WS-обработчик) не закрыт.
    fn is_live(e: &Entry) -> bool {
        !e.token.is_cancelled() && !e.signals.is_closed()
    }

    /// Регистрирует соединение; WS-обработчик ждёт отмены токена и читает сигналы.
    pub fn register(&self, device_id: &str, user_id: i64) -> LinkRegistration {
        self.register_inner(device_id, Some(user_id))
    }

    /// Служебное соединение устройства без пользователя (до входа сотрудника, D-01).
    pub fn register_device(&self, device_id: &str) -> LinkRegistration {
        self.register_inner(device_id, None)
    }

    fn register_inner(&self, device_id: &str, user_id: Option<i64>) -> LinkRegistration {
        let token = CancellationToken::new();
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let mut g = self.lock();
        g.retain(Self::is_live);
        g.push(Entry {
            device_id: device_id.to_string(),
            user_id,
            token: token.clone(),
            signals: tx,
        });
        LinkRegistration { token, signals: rx }
    }

    /// Есть ли у устройства живое соединение (D-13).
    pub fn is_online(&self, device_id: &str) -> bool {
        let mut g = self.lock();
        g.retain(Self::is_live);
        g.iter().any(|e| e.device_id == device_id)
    }

    /// Идентификаторы устройств с живыми соединениями, без дублей (D-13).
    pub fn online_device_ids(&self) -> Vec<String> {
        let mut g = self.lock();
        g.retain(Self::is_live);
        let mut ids: Vec<String> = Vec::new();
        for e in g.iter() {
            if !ids.contains(&e.device_id) {
                ids.push(e.device_id.clone());
            }
        }
        ids
    }

    /// Адресно будит перечисленные устройства (только их живые соединения);
    /// возвращает число отправленных сигналов. Общий broadcast не используется (UPD-05).
    pub fn hint_devices(&self, device_ids: &[String]) -> usize {
        self.signal_devices(device_ids, LinkSignal::UpdateHint)
    }

    /// Шлёт сигнал живым соединениям перечисленных устройств; возвращает число доставленных.
    pub fn signal_devices(&self, device_ids: &[String], signal: LinkSignal) -> usize {
        let mut g = self.lock();
        // Обычное закрытие WS токен не отменяет — закрытые записи чистим тут же.
        g.retain(Self::is_live);
        let mut n = 0;
        for e in g.iter().filter(|e| device_ids.contains(&e.device_id)) {
            if e.signals.send(signal).is_ok() {
                n += 1;
            }
        }
        n
    }

    /// Разрывает все соединения устройства; возвращает их число.
    pub fn revoke_device(&self, device_id: &str) -> usize {
        self.cancel_where(|e| e.device_id == device_id)
    }

    /// Разрывает все соединения пользователя; возвращает их число.
    pub fn revoke_user(&self, user_id: i64) -> usize {
        self.cancel_where(|e| e.user_id == Some(user_id))
    }

    fn cancel_where(&self, pred: impl Fn(&Entry) -> bool) -> usize {
        let mut g = self.lock();
        let mut n = 0;
        for e in g.iter().filter(|e| pred(e)) {
            e.token.cancel();
            n += 1;
        }
        g.retain(|e| !e.token.is_cancelled());
        n
    }

    /// Удаляет записи с отменёнными токенами (соединение закрылось само).
    pub fn prune(&self) {
        self.lock().retain(Self::is_live);
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.lock().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Регистрация с живым приёмником (иначе запись считается закрытой).
    fn reg(
        hub: &LinkHub,
        dev: &str,
        user: i64,
    ) -> (
        CancellationToken,
        tokio::sync::mpsc::UnboundedReceiver<LinkSignal>,
    ) {
        let r = hub.register(dev, user);
        (r.token, r.signals)
    }

    #[test]
    fn closed_connections_are_pruned_on_register_and_hint() {
        let hub = LinkHub::new();
        // обычное закрытие: приёмник дропнут, токен НЕ отменён
        let a = hub.register("dev-a", 1);
        let b = hub.register("dev-b", 1);
        assert_eq!(hub.len(), 2);
        drop((a, b));
        let live = hub.register("dev-c", 1);
        assert_eq!(hub.len(), 1, "register вычистил закрытые записи");
        drop(live);
        assert_eq!(hub.hint_devices(&["dev-c".to_string()]), 0);
        assert_eq!(hub.len(), 0, "hint_devices вычистил закрытую запись");
    }

    #[test]
    fn revoke_device_cancels_only_that_device() {
        let hub = LinkHub::new();
        let (a1, _r1) = reg(&hub, "dev-a", 1);
        let (a2, _r2) = reg(&hub, "dev-a", 2);
        let (b, _r3) = reg(&hub, "dev-b", 1);
        assert_eq!(hub.revoke_device("dev-a"), 2);
        assert!(a1.is_cancelled() && a2.is_cancelled());
        assert!(!b.is_cancelled());
    }

    #[test]
    fn revoke_user_cancels_all_user_devices() {
        let hub = LinkHub::new();
        let (a, _r1) = reg(&hub, "dev-a", 7);
        let (b, _r2) = reg(&hub, "dev-b", 7);
        let (c, _r3) = reg(&hub, "dev-c", 8);
        assert_eq!(hub.revoke_user(7), 2);
        assert!(a.is_cancelled() && b.is_cancelled());
        assert!(!c.is_cancelled());
    }

    #[test]
    fn revoke_prunes_and_repeat_is_harmless() {
        let hub = LinkHub::new();
        hub.register("dev-a", 1);
        assert_eq!(hub.revoke_device("dev-a"), 1);
        assert_eq!(hub.len(), 0);
        assert_eq!(hub.revoke_device("dev-a"), 0);
        hub.prune();
    }

    #[test]
    fn new_connection_survives_old_revoke() {
        let hub = LinkHub::new();
        let old = hub.register("dev-a", 1).token;
        hub.revoke_device("dev-a");
        let fresh = hub.register("dev-a", 1).token;
        assert!(old.is_cancelled());
        assert!(!fresh.is_cancelled());
        assert_eq!(hub.len(), 1);
    }

    #[test]
    fn poisoned_mutex_does_not_break_hub() {
        let hub = std::sync::Arc::new(LinkHub::new());
        let h2 = hub.clone();
        let _ = std::thread::spawn(move || {
            let _g = h2.entries.lock().unwrap();
            panic!("poison");
        })
        .join();
        let t = hub.register("dev-a", 1).token;
        assert_eq!(hub.revoke_device("dev-a"), 1);
        assert!(t.is_cancelled());
    }

    #[test]
    fn hint_devices_reaches_only_listed_devices() {
        let hub = LinkHub::new();
        let mut a = hub.register("dev-a", 1);
        let mut b = hub.register("dev-b", 2);
        assert_eq!(hub.hint_devices(&["dev-a".to_string()]), 1);
        assert_eq!(a.signals.try_recv(), Ok(LinkSignal::UpdateHint));
        assert!(b.signals.try_recv().is_err());
        assert_eq!(hub.hint_devices(&[]), 0);
    }

    #[test]
    fn hint_devices_with_closed_receiver_does_not_panic() {
        let hub = LinkHub::new();
        let reg = hub.register("dev-a", 1);
        drop(reg.signals);
        assert_eq!(hub.hint_devices(&["dev-a".to_string()]), 0);
    }

    #[test]
    fn device_registration_online_until_drop() {
        let hub = LinkHub::new();
        let r = hub.register_device("dev-example-a");
        assert!(hub.is_online("dev-example-a"));
        assert!(!hub.is_online("dev-example-b"));
        drop(r);
        assert!(!hub.is_online("dev-example-a"));
        assert_eq!(hub.len(), 0);
    }

    #[test]
    fn revoke_device_cancels_userless_registration() {
        let hub = LinkHub::new();
        let r = hub.register_device("dev-example-a");
        assert_eq!(hub.revoke_device("dev-example-a"), 1);
        assert!(r.token.is_cancelled());
        assert!(!hub.is_online("dev-example-a"));
    }

    #[test]
    fn revoke_user_skips_userless_and_other_users() {
        let hub = LinkHub::new();
        let svc = hub.register_device("dev-example-a");
        let (mine, _r1) = reg(&hub, "dev-example-b", 7);
        let (other, _r2) = reg(&hub, "dev-example-c", 8);
        assert_eq!(hub.revoke_user(7), 1);
        assert!(mine.is_cancelled());
        assert!(!svc.token.is_cancelled());
        assert!(!other.is_cancelled());
    }

    #[test]
    fn signal_devices_delivers_update_now_to_listed_only() {
        let hub = LinkHub::new();
        let mut a = hub.register_device("dev-example-a");
        let mut a2 = hub.register("dev-example-a", 1);
        let mut b = hub.register("dev-example-b", 2);
        let n = hub.signal_devices(&["dev-example-a".to_string()], LinkSignal::UpdateNow);
        assert_eq!(n, 2);
        assert_eq!(a.signals.try_recv(), Ok(LinkSignal::UpdateNow));
        assert_eq!(a2.signals.try_recv(), Ok(LinkSignal::UpdateNow));
        assert!(b.signals.try_recv().is_err());
    }

    #[test]
    fn online_device_ids_has_no_duplicates() {
        let hub = LinkHub::new();
        let _a1 = hub.register_device("dev-example-a");
        let _a2 = hub.register("dev-example-a", 1);
        let _b = hub.register("dev-example-b", 2);
        let mut ids = hub.online_device_ids();
        ids.sort();
        assert_eq!(ids, vec!["dev-example-a", "dev-example-b"]);
    }
}
