//! WS-клиент Link: тот же пин-конфиг, что и у HTTP (LNK-08), служебные кадры и сторож (D-23).
//!
//! TLS поднимается вручную поверх tokio-rustls (ring): у tokio-tungstenite в этом крейте
//! нет TLS-фич, чтобы в граф не попал aws-lc-rs. Конфиг берётся у `LinkHttp::tls_config`.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::sync::watch;
use tokio::time::Instant;
use tokio_rustls::client::TlsStream;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Error as TgError;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;

use link_proto::dto::{HEADER_DEVICE, HEADER_SECRET, REVOKED_CLOSE_CODE};
use link_proto::update::FRAME_UPDATE_NOW;

use crate::http_client::LinkHttp;
use crate::pin::classify_tls_error;

/// Ожидание любого кадра после пробного ping (как PROBE_TIMEOUT_MS в packages/transport).
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
/// Пока hello не пришёл: серверный IDLE_TIMEOUT по умолчанию.
const DEFAULT_IDLE: Duration = Duration::from_secs(60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// LNK-09 / A6: период проверки сна ПК.
const CLOCK_CHECK_PERIOD: Duration = Duration::from_secs(5);
/// Сон дольше этого порога считается разрывом: сокет мёртв, нужно переподключение.
pub const CLOCK_GAP_THRESHOLD: Duration = Duration::from_secs(30);

/// «Полные» часы (идут и во сне) убежали от «бодрых» (только пока ПК не спит) больше чем
/// на `threshold`: ПК спал. Отрицательный дрейф и малые значения дают ложь; паники при
/// `total < awake` нет.
pub fn clock_gap(total_delta: Duration, awake_delta: Duration, threshold: Duration) -> bool {
    total_delta.saturating_sub(awake_delta) > threshold
}

/// Отсчёт двух часов от произвольного начала (R-WR-05).
///
/// - Windows: `total` — `Instant` (QPC, во сне идёт), `awake` — `QueryUnbiasedInterruptTime`
///   (сон исключён). Стенные часы не участвуют, поэтому шаг времени по NTP/домену
///   переподключения не вызывает.
/// - macOS/Linux: `awake` — `Instant` (mach_absolute_time / CLOCK_MONOTONIC, сон исключён),
///   `total` — стенные часы. Здесь шаг стенных часов вперёд больше порога тоже даёт
///   переподключение (безвредно: одно лишнее переподключение).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockStamp {
    pub total: Duration,
    pub awake: Duration,
}

fn process_origin() -> std::time::Instant {
    static ORIGIN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    *ORIGIN.get_or_init(std::time::Instant::now)
}

/// Текущий отсчёт часов платформы.
#[cfg(windows)]
pub fn clock_now() -> ClockStamp {
    let total = std::time::Instant::now().saturating_duration_since(process_origin());
    let mut ticks: u64 = 0;
    // SAFETY: указатель на локальную u64; функция только пишет в неё (100-нс единицы).
    let ok = unsafe {
        windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime(&mut ticks)
    };
    if !ok.as_bool() {
        // Нет «бодрых» часов: без сторожа сна (сработают idle + проба).
        return ClockStamp {
            total,
            awake: total,
        };
    }
    ClockStamp {
        total,
        awake: Duration::from_nanos(ticks.saturating_mul(100)),
    }
}

/// Текущий отсчёт часов платформы.
#[cfg(not(windows))]
pub fn clock_now() -> ClockStamp {
    let total = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    ClockStamp {
        total,
        awake: std::time::Instant::now().saturating_duration_since(process_origin()),
    }
}

/// Сторож сна: база живёт всё время соединения и не сбрасывается кадрами (R-WR-05).
#[derive(Debug, Clone, Copy)]
pub struct SleepWatch {
    last: ClockStamp,
}

impl SleepWatch {
    pub fn new(now: ClockStamp) -> Self {
        Self { last: now }
    }

    /// Новый отсчёт: `true`, если с прошлого ПК спал дольше порога. База сдвигается всегда
    /// (часы, ушедшие назад, дают нулевую разницу, а не панику).
    pub fn check(&mut self, now: ClockStamp) -> bool {
        let total = now.total.saturating_sub(self.last.total);
        let awake = now.awake.saturating_sub(self.last.awake);
        self.last = now;
        clock_gap(total, awake, CLOCK_GAP_THRESHOLD)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WsFrame {
    Hello {
        idle_timeout_secs: u64,
        /// Версия протокола из hello сервера; `None` у старых серверов без поля.
        protocol: Option<u32>,
    },
    ResyncRequired,
    /// Серверный сигнал «проверь обновление» (D-08). В webview не уходит (D-07).
    UpdateHint,
    /// Серверный сигнал «обнови сейчас» (D-05). В webview не уходит.
    UpdateNow,
    Event(serde_json::Value),
    /// Сервер закрыл соединение; `revoked` — код REVOKED_CLOSE_CODE (вход/устройство отозваны).
    Closed {
        revoked: bool,
    },
    /// Сторож: тишина и нет ответа на пробу, либо запись не прошла.
    Dead,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WsError {
    #[error("отпечаток сервера не совпал с закреплённым")]
    PinMismatch { expected: String, got: String },
    /// 401 на апгрейде: нужна повторная аутентификация, а не «нет связи» (Pitfall 8).
    #[error("сервер не принял сессию")]
    Unauthorized,
    #[error("нет связи с сервером")]
    Network,
}

/// Ошибки связи устройства (без cookie, по ключу устройства).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DeviceWsError {
    #[error("отпечаток сервера не совпал с закреплённым")]
    PinMismatch { expected: String, got: String },
    /// 401: устройство неизвестно серверу (удалено).
    #[error("сервер не знает это устройство")]
    Unknown,
    /// 403: устройству не разрешено подключаться.
    #[error("подключение устройства запрещено")]
    Banned,
    /// 404: сервер старой версии, маршрута связи нет.
    #[error("сервер не поддерживает связь устройства")]
    NotSupported,
    #[error("нет связи с сервером")]
    Network,
}

pub type TlsWsConn = WsConn<TlsStream<TcpStream>>;

pub struct WsConn<S> {
    ws: WebSocketStream<S>,
    idle: Duration,
    deadline: Instant,
    probe_deadline: Option<Instant>,
    /// Сторож сна и момент следующей проверки: переживают вызовы `next_frame` (R-WR-05).
    watch: SleepWatch,
    next_clock_check: Instant,
    clock: fn() -> ClockStamp,
    /// «Отошёл»: источник и последнее значение, уже отправленное в это соединение.
    activity: Option<watch::Receiver<bool>>,
    sent_away: Option<bool>,
}

/// Ждать смены значения; без источника — никогда.
async fn activity_changed(
    rx: &mut Option<watch::Receiver<bool>>,
) -> Result<(), watch::error::RecvError> {
    match rx {
        Some(rx) => rx.changed().await,
        None => std::future::pending().await,
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> WsConn<S> {
    pub fn new(ws: WebSocketStream<S>) -> Self {
        Self::with_clock(ws, clock_now)
    }

    /// Как [`WsConn::new`], но с заданным источником часов (тесты сторожа сна).
    pub fn with_clock(ws: WebSocketStream<S>, clock: fn() -> ClockStamp) -> Self {
        Self {
            ws,
            idle: DEFAULT_IDLE,
            deadline: Instant::now() + DEFAULT_IDLE,
            probe_deadline: None,
            watch: SleepWatch::new(clock()),
            next_clock_check: Instant::now() + CLOCK_CHECK_PERIOD,
            clock,
            activity: None,
            sent_away: None,
        }
    }

    /// Сообщать серверу «отошёл»/«в сети» по `away`: сразу после подключения и при смене.
    pub fn with_activity(mut self, away: watch::Receiver<bool>) -> Self {
        self.activity = Some(away);
        self
    }

    /// Отправить текстовый кадр.
    pub async fn send_text(&mut self, text: String) -> Result<(), ()> {
        self.ws.send(Message::text(text)).await.map_err(|_| ())
    }

    /// Послать пробный ping (`{"type":"ping"}`); сервер отвечает `pong`.
    pub async fn send_ping(&mut self) -> Result<(), WsError> {
        self.ws
            .send(Message::text(r#"{"type":"ping"}"#))
            .await
            .map_err(|_| WsError::Network)
    }

    /// Следующий кадр. Внутри сторож: за `idle` тишины после hello шлёт ping и ждёт любой
    /// кадр `PROBE_TIMEOUT`; не дождался — `Dead`. Отменяема на `.await`.
    pub async fn next_frame(&mut self) -> WsFrame {
        loop {
            let wake = self.probe_deadline.unwrap_or(self.deadline);
            // Проверка сна по расписанию соединения: частые кадры её не откладывают.
            if Instant::now() >= self.next_clock_check {
                self.next_clock_check = Instant::now() + CLOCK_CHECK_PERIOD;
                if self.watch.check((self.clock)()) {
                    return WsFrame::Dead;
                }
            }
            let away = self.activity.as_mut().map(|rx| *rx.borrow_and_update());
            if let Some(away) = away.filter(|a| self.sent_away != Some(*a)) {
                let state = if away { "away" } else { "active" };
                let text = format!(r#"{{"type":"activity","state":"{state}"}}"#);
                let sent = tokio::time::timeout(PROBE_TIMEOUT, self.send_text(text)).await;
                if !matches!(sent, Ok(Ok(()))) {
                    return WsFrame::Dead;
                }
                // Отметка только после успешной записи: при отмене на `.await` кадр
                // уйдёт повторно (безвредно), но не потеряется.
                self.sent_away = Some(away);
            }
            tokio::select! {
                changed = activity_changed(&mut self.activity) => {
                    // Значение отправится в начале следующего круга.
                    if changed.is_err() {
                        self.activity = None;
                    }
                }
                () = tokio::time::sleep_until(self.next_clock_check) => {
                    // Проверка — в начале следующего круга.
                }
                msg = self.ws.next() => {
                    let Some(Ok(msg)) = msg else {
                        return WsFrame::Closed { revoked: false };
                    };
                    self.deadline = Instant::now() + self.idle;
                    self.probe_deadline = None;
                    match msg {
                        Message::Text(t) => {
                            if let Some(frame) = self.parse_text(t.as_str()) {
                                return frame;
                            }
                        }
                        Message::Close(frame) => {
                            let revoked = frame
                                .is_some_and(|f| u16::from(f.code) == REVOKED_CLOSE_CODE);
                            return WsFrame::Closed { revoked };
                        }
                        // Ping/Pong/Binary: живость подтверждена; pong на ping отправит сам tungstenite.
                        _ => {}
                    }
                }
                () = tokio::time::sleep_until(wake) => {
                    if self.probe_deadline.is_some() {
                        return WsFrame::Dead;
                    }
                    let sent = tokio::time::timeout(PROBE_TIMEOUT, self.send_ping()).await;
                    if !matches!(sent, Ok(Ok(()))) {
                        return WsFrame::Dead;
                    }
                    self.probe_deadline = Some(Instant::now() + PROBE_TIMEOUT);
                }
            }
        }
    }

    /// `None` — служебный кадр, наружу не отдаётся (pong, мусор).
    fn parse_text(&mut self, text: &str) -> Option<WsFrame> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        match v.get("type").and_then(|t| t.as_str()) {
            Some("hello") => {
                let secs = v
                    .get("idleTimeoutSecs")
                    .and_then(serde_json::Value::as_u64)
                    .filter(|s| *s > 0)
                    .unwrap_or(DEFAULT_IDLE.as_secs());
                self.idle = Duration::from_secs(secs);
                self.deadline = Instant::now() + self.idle;
                let protocol = v
                    .get("protocol")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|p| u32::try_from(p).ok());
                Some(WsFrame::Hello {
                    idle_timeout_secs: secs,
                    protocol,
                })
            }
            Some("pong") => None,
            Some("resync_required") => Some(WsFrame::ResyncRequired),
            Some("update_hint") => Some(WsFrame::UpdateHint),
            Some(t) if t == FRAME_UPDATE_NOW => Some(WsFrame::UpdateNow),
            _ => Some(WsFrame::Event(v)),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Cookie из jar и заголовок устройства.
    Session,
    /// Только заголовки устройства, без cookie.
    Device,
}

enum InnerError {
    Pin { expected: String, got: String },
    Status(u16),
    Network,
}

/// Подключиться к `wss://host:port{path}` с пином, Cookie из jar и заголовком устройства.
/// Токены и куки не логируются.
pub async fn connect(http: &LinkHttp, path: &str) -> Result<TlsWsConn, WsError> {
    let r = tokio::time::timeout(CONNECT_TIMEOUT, connect_inner(http, path, Mode::Session))
        .await
        .map_err(|_| WsError::Network)?;
    r.map_err(|e| match e {
        InnerError::Pin { expected, got } => WsError::PinMismatch { expected, got },
        InnerError::Status(401) => WsError::Unauthorized,
        _ => WsError::Network,
    })
}

/// Подключиться по ключу устройства (заголовки `x-link-device` и `x-link-secret`), без cookie.
/// Секрет и заголовки не логируются.
pub async fn connect_device(http: &LinkHttp, path: &str) -> Result<TlsWsConn, DeviceWsError> {
    let r = tokio::time::timeout(CONNECT_TIMEOUT, connect_inner(http, path, Mode::Device))
        .await
        .map_err(|_| DeviceWsError::Network)?;
    r.map_err(|e| match e {
        InnerError::Pin { expected, got } => DeviceWsError::PinMismatch { expected, got },
        InnerError::Status(401) => DeviceWsError::Unknown,
        InnerError::Status(403) => DeviceWsError::Banned,
        InnerError::Status(404) => DeviceWsError::NotSupported,
        _ => DeviceWsError::Network,
    })
}

async fn connect_inner(http: &LinkHttp, path: &str, mode: Mode) -> Result<TlsWsConn, InnerError> {
    let base = http.base();
    let host = base.host_str().ok_or(InnerError::Network)?;
    let port = base.port_or_known_default().ok_or(InnerError::Network)?;
    let bare_host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_string();

    let mut req = format!("wss://{host}:{port}{path}")
        .into_client_request()
        .map_err(|_| InnerError::Network)?;
    if mode == Mode::Session {
        if let Some(cookie) = http.cookie_header() {
            if let Ok(mut v) = HeaderValue::from_str(&cookie) {
                v.set_sensitive(true);
                req.headers_mut().insert("cookie", v);
            }
        }
    }
    if let Some(d) = http.device() {
        if let Ok(v) = HeaderValue::from_str(&d.device_id) {
            req.headers_mut().insert(HEADER_DEVICE, v);
        }
        if mode == Mode::Device {
            if let Ok(mut v) = HeaderValue::from_str(&d.secret) {
                v.set_sensitive(true);
                req.headers_mut().insert(HEADER_SECRET, v);
            }
        }
    }

    http.probe().clear();
    let tcp = TcpStream::connect((bare_host.as_str(), port))
        .await
        .map_err(|_| InnerError::Network)?;
    let name =
        rustls::pki_types::ServerName::try_from(bare_host).map_err(|_| InnerError::Network)?;
    let tls = TlsConnector::from(http.tls_config())
        .connect(name, tcp)
        .await
        .map_err(|e| match classify_tls_error(&e, http.probe()) {
            Some(crate::pin::PinError::Mismatch { expected, got }) => {
                InnerError::Pin { expected, got }
            }
            None => InnerError::Network,
        })?;

    match tokio_tungstenite::client_async(req, tls).await {
        Ok((ws, _resp)) => Ok(WsConn::new(ws)),
        Err(TgError::Http(resp)) => Err(InnerError::Status(resp.status().as_u16())),
        Err(_) => Err(InnerError::Network),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn_parse(text: &str) -> Option<WsFrame> {
        // parse_text не использует сокет; собираем пустой WsConn через дуплекс.
        let (a, _b) = tokio::io::duplex(64);
        let ws = WebSocketStream::from_raw_socket(
            a,
            tokio_tungstenite::tungstenite::protocol::Role::Client,
            None,
        );
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let mut c = WsConn::new(ws.await);
            c.parse_text(text)
        })
    }

    fn st(total: u64, awake: u64) -> ClockStamp {
        ClockStamp {
            total: Duration::from_secs(total),
            awake: Duration::from_secs(awake),
        }
    }

    #[test]
    fn sleep_watch_keeps_baseline_and_survives_backward_clocks() {
        let mut w = SleepWatch::new(st(1000, 10));
        assert!(!w.check(st(1005, 15)), "обычный тик");
        assert!(w.check(st(4605, 20)), "сон на час");
        assert!(!w.check(st(4610, 25)), "после сна база сдвинулась");
        // полные часы ушли назад (шаг времени назад): нулевая разница, без паники
        assert!(!w.check(st(10, 30)));
        assert!(!w.check(st(15, 35)));
        // «бодрые» часы ушли назад: тоже без паники; ложное срабатывание допустимо
        let _ = w.check(st(20, 0));
    }

    #[test]
    fn clock_now_is_monotone_enough() {
        let a = clock_now();
        let b = clock_now();
        assert!(b.awake >= a.awake);
        let mut w = SleepWatch::new(a);
        assert!(!w.check(b));
    }

    static FAKE_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    /// Первый отсчёт — база; каждый следующий: полные часы +1 ч (ПК «спал»).
    fn sleeping_clock() -> ClockStamp {
        let n = FAKE_CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        st(n * 3600, n)
    }

    /// R-WR-05: частые кадры (чаще периода проверки) не откладывают проверку сна.
    #[test]
    fn chatty_socket_still_detects_sleep() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .unwrap();
        rt.block_on(async {
            let (a, b) = tokio::io::duplex(1 << 16);
            let client = WebSocketStream::from_raw_socket(
                a,
                tokio_tungstenite::tungstenite::protocol::Role::Client,
                None,
            )
            .await;
            let mut server = WebSocketStream::from_raw_socket(
                b,
                tokio_tungstenite::tungstenite::protocol::Role::Server,
                None,
            )
            .await;
            FAKE_CALLS.store(0, std::sync::atomic::Ordering::SeqCst);
            let mut c = WsConn::with_clock(client, sleeping_clock);
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    if server
                        .send(Message::text(r#"{"type":"event","n":1}"#))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            });
            let mut events = 0;
            loop {
                match c.next_frame().await {
                    WsFrame::Event(_) => events += 1,
                    WsFrame::Dead => break,
                    other => panic!("неожиданный кадр {other:?}"),
                }
                assert!(events < 20, "сторож сна так и не сработал");
            }
            assert!(events >= 3, "кадры шли до проверки: {events}");
        });
    }

    #[test]
    fn clock_gap_table() {
        let s = Duration::from_secs;
        let t = CLOCK_GAP_THRESHOLD;
        assert!(!clock_gap(s(5), s(5), t));
        assert!(!clock_gap(s(35), s(5), t), "ровно порог — ещё норма");
        assert!(clock_gap(s(36), s(5), t));
        assert!(clock_gap(s(3600), s(5), t), "сон на час");
        assert!(!clock_gap(s(1), s(5), t), "стенные отстали: не паникует");
        assert!(!clock_gap(Duration::ZERO, s(100), t));
    }

    /// Кадр `activity` уходит сразу после подключения и при смене значения; без смены — нет.
    /// Новое соединение повторяет текущее состояние.
    #[tokio::test(start_paused = true)]
    async fn activity_is_sent_on_connect_and_on_change_only() {
        use tokio_tungstenite::tungstenite::protocol::Role;

        async fn pair(rx: watch::Receiver<bool>) -> WebSocketStream<tokio::io::DuplexStream> {
            let (a, b) = tokio::io::duplex(1 << 16);
            let client = WebSocketStream::from_raw_socket(a, Role::Client, None).await;
            let server = WebSocketStream::from_raw_socket(b, Role::Server, None).await;
            let mut c = WsConn::new(client).with_activity(rx);
            tokio::spawn(async move {
                while !matches!(c.next_frame().await, WsFrame::Closed { .. } | WsFrame::Dead) {}
            });
            server
        }

        async fn frame(server: &mut WebSocketStream<tokio::io::DuplexStream>) -> Option<String> {
            let msg = tokio::time::timeout(Duration::from_secs(2), server.next())
                .await
                .ok()??
                .ok()?;
            msg.into_text().ok().map(|t| t.as_str().to_string())
        }

        const ACTIVE: &str = r#"{"type":"activity","state":"active"}"#;
        const AWAY: &str = r#"{"type":"activity","state":"away"}"#;

        let (tx, rx) = watch::channel(false);
        let mut server = pair(rx.clone()).await;
        assert_eq!(frame(&mut server).await.as_deref(), Some(ACTIVE));
        tx.send(false).unwrap();
        assert_eq!(frame(&mut server).await, None, "без смены кадра нет");
        tx.send(true).unwrap();
        assert_eq!(frame(&mut server).await.as_deref(), Some(AWAY));

        let mut again = pair(rx).await;
        assert_eq!(frame(&mut again).await.as_deref(), Some(AWAY));
    }

    #[test]
    fn parses_update_now_and_hint() {
        assert_eq!(
            conn_parse(r#"{"type":"update_now"}"#),
            Some(WsFrame::UpdateNow)
        );
        assert_eq!(
            conn_parse(r#"{"type":"update_hint"}"#),
            Some(WsFrame::UpdateHint)
        );
        assert_eq!(conn_parse(r#"{"type":"pong"}"#), None);
    }
}
