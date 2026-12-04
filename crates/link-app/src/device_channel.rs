//! Связь устройства (D-01): WS по ключу устройства, без cookie и без входа сотрудника.
//!
//! Работает отдельной задачей и ничего не знает об автомате состояний, поэтому живёт и в
//! состоянии `NeedsLogin`. По ней приходят только `update_hint` и `update_now`, а уходит
//! только отчёт `client_state` (версия, состояние, причина, номер сборки; D-09, D-10).
//! Задача не завязана на Windows: версия и присутствие нужны и на macOS/Linux.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use link_proto::update::{FRAME_CLIENT_STATE, PATH_DEVICE_WS};
use tokio::sync::watch;

use crate::backoff::Backoff;
use crate::connection::EventSink;
use crate::http_client::LinkHttp;
use crate::update::{Jitter, UpdateStatus};
use crate::ws_client::{connect_device, DeviceWsError, WsConn, WsFrame};

/// Пауза после запрета (403 или закрытие с кодом отзыва): после «Разрешить» связь вернётся сама.
pub const BANNED_PAUSE: Duration = Duration::from_secs(60);
/// Пауза, если сервер старой версии и маршрута связи нет (404).
pub const NOT_SUPPORTED_PAUSE: Duration = Duration::from_secs(10 * 60);

/// Живое соединение устройства (абстракция над `WsConn` для тестов).
pub trait DeviceConn: Send {
    fn next_frame(&mut self) -> impl Future<Output = WsFrame> + Send;
    fn send_text(&mut self, text: String) -> impl Future<Output = Result<(), ()>> + Send;
}

impl<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send> DeviceConn for WsConn<S> {
    fn next_frame(&mut self) -> impl Future<Output = WsFrame> + Send {
        WsConn::next_frame(self)
    }
    fn send_text(&mut self, text: String) -> impl Future<Output = Result<(), ()>> + Send {
        WsConn::send_text(self, text)
    }
}

/// Подключение устройства к серверу.
pub trait DeviceLink: Send + Sync + 'static {
    type Conn: DeviceConn;
    fn connect(&self) -> impl Future<Output = Result<Self::Conn, DeviceWsError>> + Send;
}

/// Реальное подключение: пин и ключ устройства берутся из `LinkHttp`.
pub struct HttpDeviceLink {
    pub http: Arc<LinkHttp>,
}

impl DeviceLink for HttpDeviceLink {
    type Conn = crate::ws_client::TlsWsConn;
    fn connect(&self) -> impl Future<Output = Result<Self::Conn, DeviceWsError>> + Send {
        connect_device(&self.http, PATH_DEVICE_WS)
    }
}

/// Кадр отчёта: только факты о себе, значения кодами, без времени и имён каналов.
pub fn client_state_frame(version: &str, st: &UpdateStatus) -> String {
    serde_json::json!({
        "type": FRAME_CLIENT_STATE,
        "version": version,
        "state": st.state.map(|s| s.as_str()),
        "reason": st.reason.map(|r| r.as_str()),
        "build": st.build,
    })
    .to_string()
}

enum SessionEnd {
    Banned,
    Lost,
}

async fn session<C: DeviceConn>(
    mut conn: C,
    version: &str,
    status: &mut watch::Receiver<UpdateStatus>,
    sink: &dyn EventSink,
    backoff: &mut Backoff,
) -> SessionEnd {
    let mut greeted = false;
    let mut last: Option<UpdateStatus> = None;
    loop {
        tokio::select! {
            frame = conn.next_frame() => match frame {
                WsFrame::Hello { .. } => {
                    backoff.reset();
                    greeted = true;
                    // D-10: версия уходит при каждом подключении, первым кадром.
                    let cur = status.borrow_and_update().clone();
                    if conn.send_text(client_state_frame(version, &cur)).await.is_err() {
                        return SessionEnd::Lost;
                    }
                    last = Some(cur);
                }
                WsFrame::UpdateHint => sink.update_hint(),
                WsFrame::UpdateNow => sink.update_now(),
                WsFrame::Closed { revoked: true } => return SessionEnd::Banned,
                WsFrame::Closed { revoked: false } | WsFrame::Dead => return SessionEnd::Lost,
                WsFrame::ResyncRequired | WsFrame::Event(_) => {}
            },
            changed = status.changed(), if greeted => {
                if changed.is_err() {
                    // Отправитель статуса закрыт: отчётов больше не будет, слушаем сигналы дальше.
                    greeted = false;
                    continue;
                }
                let cur = status.borrow_and_update().clone();
                if last.as_ref() != Some(&cur) {
                    if conn.send_text(client_state_frame(version, &cur)).await.is_err() {
                        return SessionEnd::Lost;
                    }
                    last = Some(cur);
                }
            }
        }
    }
}

/// Цикл связи устройства. Завершается только на 401 (устройство удалено) или отменой задачи.
pub async fn run<L: DeviceLink>(
    link: Arc<L>,
    version: String,
    mut status: watch::Receiver<UpdateStatus>,
    sink: Arc<dyn EventSink>,
    jitter: Arc<dyn Jitter>,
) {
    let mut backoff = Backoff::new();
    loop {
        let pause = match link.connect().await {
            Err(DeviceWsError::Unknown) => return,
            Err(DeviceWsError::Banned) => BANNED_PAUSE,
            Err(DeviceWsError::NotSupported) => NOT_SUPPORTED_PAUSE,
            Err(DeviceWsError::PinMismatch { .. } | DeviceWsError::Network) => {
                backoff.next_delay(jitter.unit())
            }
            Ok(conn) => match session(conn, &version, &mut status, &*sink, &mut backoff).await {
                SessionEnd::Banned => BANNED_PAUSE,
                SessionEnd::Lost => backoff.next_delay(jitter.unit()),
            },
        };
        tokio::time::sleep(pause).await;
    }
}
