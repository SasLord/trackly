//! WS-клиент Link: тот же пин-конфиг, что и у HTTP (LNK-08), служебные кадры и сторож (D-23).
//!
//! TLS поднимается вручную поверх tokio-rustls (ring): у tokio-tungstenite в этом крейте
//! нет TLS-фич, чтобы в граф не попал aws-lc-rs. Конфиг берётся у `LinkHttp::tls_config`.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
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
/// LNK-09 / A6: период проверки скачка часов (после сна стенные часы уходят вперёд).
const CLOCK_CHECK_PERIOD: Duration = Duration::from_secs(5);
/// Разрыв стенных и монотонных часов, после которого сокет считается мёртвым.
pub const CLOCK_GAP_THRESHOLD: Duration = Duration::from_secs(30);

/// Стенные часы убежали от монотонных больше чем на `threshold` (сон ПК). Отрицательный
/// дрейф и малые значения дают ложь; паники при `wall < mono` нет.
pub fn clock_gap(wall_delta: Duration, mono_delta: Duration, threshold: Duration) -> bool {
    wall_delta.saturating_sub(mono_delta) > threshold
}

#[derive(Debug, Clone, PartialEq)]
pub enum WsFrame {
    Hello {
        idle_timeout_secs: u64,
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
}

impl<S: AsyncRead + AsyncWrite + Unpin> WsConn<S> {
    pub fn new(ws: WebSocketStream<S>) -> Self {
        Self {
            ws,
            idle: DEFAULT_IDLE,
            deadline: Instant::now() + DEFAULT_IDLE,
            probe_deadline: None,
        }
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
        let mut clock =
            tokio::time::interval_at(Instant::now() + CLOCK_CHECK_PERIOD, CLOCK_CHECK_PERIOD);
        clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut last_wall = std::time::SystemTime::now();
        let mut last_mono = std::time::Instant::now();
        loop {
            let wake = self.probe_deadline.unwrap_or(self.deadline);
            tokio::select! {
                _ = clock.tick() => {
                    let now_wall = std::time::SystemTime::now();
                    let now_mono = std::time::Instant::now();
                    let wall = now_wall.duration_since(last_wall).unwrap_or_default();
                    let mono = now_mono.duration_since(last_mono);
                    last_wall = now_wall;
                    last_mono = now_mono;
                    if clock_gap(wall, mono, CLOCK_GAP_THRESHOLD) {
                        return WsFrame::Dead;
                    }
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
                Some(WsFrame::Hello {
                    idle_timeout_secs: secs,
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
