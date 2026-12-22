//! Связь устройства на мок-транспорте и виртуальном времени (D-01, D-09, D-10).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use link_app::connection::EventSink;
use link_app::device_channel::{run, DeviceConn, DeviceLink, BANNED_PAUSE, NOT_SUPPORTED_PAUSE};
use link_app::state::LinkEvent;
use link_app::update::{Jitter, UpdateStateKind, UpdateStatus};
use link_app::ws_client::{DeviceWsError, WsFrame};
use tokio::sync::watch;
use tokio::time::Instant;

struct MidJitter;
impl Jitter for MidJitter {
    fn unit(&self) -> f64 {
        0.5
    }
}

#[derive(Default)]
struct Sink {
    hints: Mutex<usize>,
    nows: Mutex<usize>,
}

impl EventSink for Sink {
    fn state_changed(&self, _ev: &LinkEvent) {}
    fn bridge_event(&self, _payload: serde_json::Value) {}
    fn resync(&self) {}
    fn update_hint(&self) {
        *self.hints.lock().unwrap() += 1;
    }
    fn update_now(&self) {
        *self.nows.lock().unwrap() += 1;
    }
}

type Sent = Arc<Mutex<Vec<serde_json::Value>>>;

struct Conn {
    frames: VecDeque<WsFrame>,
    sent: Sent,
}

impl DeviceConn for Conn {
    async fn next_frame(&mut self) -> WsFrame {
        match self.frames.pop_front() {
            Some(f) => f,
            None => std::future::pending().await,
        }
    }
    async fn send_text(&mut self, text: String) -> Result<(), ()> {
        self.sent
            .lock()
            .unwrap()
            .push(serde_json::from_str(&text).unwrap());
        Ok(())
    }
}

#[derive(Default)]
struct Link {
    script: Mutex<VecDeque<Result<Vec<WsFrame>, DeviceWsError>>>,
    times: Mutex<Vec<Instant>>,
    sent: Sent,
}

impl DeviceLink for Link {
    type Conn = Conn;
    async fn connect(&self) -> Result<Conn, DeviceWsError> {
        self.times.lock().unwrap().push(Instant::now());
        match self.script.lock().unwrap().pop_front() {
            Some(Ok(frames)) => Ok(Conn {
                frames: frames.into(),
                sent: self.sent.clone(),
            }),
            Some(Err(e)) => Err(e),
            None => Err(DeviceWsError::Unknown),
        }
    }
}

fn hello() -> WsFrame {
    WsFrame::Hello {
        idle_timeout_secs: 60,
        protocol: None,
    }
}

struct Rig {
    link: Arc<Link>,
    sink: Arc<Sink>,
    tx: watch::Sender<UpdateStatus>,
    task: tokio::task::JoinHandle<()>,
}

fn start(script: Vec<Result<Vec<WsFrame>, DeviceWsError>>) -> Rig {
    let link = Arc::new(Link::default());
    *link.script.lock().unwrap() = script.into();
    let sink = Arc::new(Sink::default());
    let (tx, rx) = watch::channel(UpdateStatus::default());
    let task = tokio::spawn(run(
        link.clone(),
        "0.0.1".into(),
        rx,
        sink.clone(),
        Arc::new(MidJitter),
    ));
    Rig {
        link,
        sink,
        tx,
        task,
    }
}

async fn ms(n: u64) {
    tokio::time::sleep(Duration::from_millis(n)).await;
}

fn gaps(r: &Rig) -> Vec<Duration> {
    let t = r.link.times.lock().unwrap();
    t.windows(2).map(|w| w[1] - w[0]).collect()
}

#[tokio::test(start_paused = true)]
async fn version_is_first_frame_after_hello_with_empty_status() {
    let r = start(vec![Ok(vec![hello()])]);
    ms(100).await;
    let sent = r.link.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["type"], "client_state");
    assert_eq!(sent[0]["version"], "0.0.1");
    assert!(sent[0]["state"].is_null());
    assert!(sent[0]["reason"].is_null());
    assert!(sent[0]["build"].is_null());
    r.task.abort();
}

#[tokio::test(start_paused = true)]
async fn status_change_sends_exactly_one_frame_and_repeat_sends_none() {
    let r = start(vec![Ok(vec![hello()])]);
    ms(100).await;
    let st = UpdateStatus::with_state(UpdateStateKind::Downloaded, "0.0.2");
    r.tx.send(st.clone()).unwrap();
    ms(100).await;
    r.tx.send(st).unwrap();
    ms(100).await;
    let sent = r.link.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 2, "версия + одно изменение");
    assert_eq!(sent[1]["state"], "downloaded");
    assert_eq!(sent[1]["build"], "0.0.2");
    assert!(sent[1]["reason"].is_null());
    r.task.abort();
}

#[tokio::test(start_paused = true)]
async fn hint_and_now_frames_reach_sink_once_each() {
    let r = start(vec![Ok(vec![
        hello(),
        WsFrame::UpdateHint,
        WsFrame::UpdateNow,
    ])]);
    ms(100).await;
    assert_eq!(*r.sink.hints.lock().unwrap(), 1);
    assert_eq!(*r.sink.nows.lock().unwrap(), 1);
    r.task.abort();
}

#[tokio::test(start_paused = true)]
async fn network_errors_follow_backoff() {
    let r = start(vec![
        Err(DeviceWsError::Network),
        Err(DeviceWsError::Network),
        Err(DeviceWsError::Network),
        Err(DeviceWsError::Unknown),
    ]);
    ms(20_000).await;
    assert_eq!(
        gaps(&r),
        vec![
            Duration::from_secs(1),
            Duration::from_secs(2),
            Duration::from_secs(4)
        ]
    );
    assert!(r.task.is_finished(), "401 завершает задачу");
}

#[tokio::test(start_paused = true)]
async fn banned_upgrade_pauses_sixty_seconds_then_retries() {
    let r = start(vec![Err(DeviceWsError::Banned), Ok(vec![hello()])]);
    ms(59_000).await;
    assert_eq!(r.link.times.lock().unwrap().len(), 1, "до 60 с повтора нет");
    ms(2_000).await;
    assert_eq!(gaps(&r), vec![BANNED_PAUSE]);
    assert_eq!(
        r.link.sent.lock().unwrap().len(),
        1,
        "после разрешения связь вернулась"
    );
    r.task.abort();
}

#[tokio::test(start_paused = true)]
async fn revoked_close_is_treated_as_ban() {
    let r = start(vec![
        Ok(vec![hello(), WsFrame::Closed { revoked: true }]),
        Ok(vec![hello()]),
    ]);
    ms(30_000).await;
    assert_eq!(r.link.times.lock().unwrap().len(), 1);
    ms(31_000).await;
    assert_eq!(gaps(&r), vec![BANNED_PAUSE]);
    r.task.abort();
}

#[tokio::test(start_paused = true)]
async fn unknown_device_stops_without_retries() {
    let r = start(vec![Err(DeviceWsError::Unknown), Ok(vec![hello()])]);
    ms(3_600_000).await;
    assert!(r.task.is_finished());
    assert_eq!(r.link.times.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn old_server_pauses_ten_minutes() {
    let r = start(vec![Err(DeviceWsError::NotSupported), Ok(vec![hello()])]);
    ms(599_000).await;
    assert_eq!(r.link.times.lock().unwrap().len(), 1);
    ms(2_000).await;
    assert_eq!(gaps(&r), vec![NOT_SUPPORTED_PAUSE]);
    r.task.abort();
}

#[tokio::test(start_paused = true)]
async fn reconnect_reports_version_and_current_status_again() {
    let r = start(vec![Ok(vec![hello(), WsFrame::Dead]), Ok(vec![hello()])]);
    ms(100).await;
    r.tx.send(UpdateStatus::with_state(
        UpdateStateKind::Downloading,
        "0.0.2",
    ))
    .unwrap();
    // Первое соединение уже оборвалось (Dead): статус увидит второе.
    ms(5_000).await;
    let sent = r.link.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[1]["version"], "0.0.1");
    assert_eq!(sent[1]["state"], "downloading");
    r.task.abort();
}
