//! Связь устройства Link (Phase 45.1 план 09, D-01/D-06/D-10/D-13).
//!
//! Публичный WS-маршрут `GET /api/v1/link_device_ws`: устройство представляется
//! заголовками `x-link-device` и `x-link-secret`, пользовательской сессии нет.
//! Проверка устройства идёт ДО апгрейда (401 / 403 JSON). По каналу ходят только
//! служебные кадры: hello, update_hint, update_now, ping/pong и клиентский
//! client_state. Чата, событий пользователя и общего broadcast здесь нет.
//!
//! Безопасность: `device_id` берётся только из проверки заголовков, поля кадра
//! client_state валидируются сервисом; секреты, заголовки и содержимое кадров
//! не логируются.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, WebSocket};
use axum::extract::{ConnectInfo, Extension, State, WebSocketUpgrade};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::context::AppCtx;
use crate::http::link::{peer_ip, verify_device_headers};
use crate::http::ws::{
    is_client_ping, send_msg, send_text, WsTimings, CLOSE_SEND_TIMEOUT, WS_PROTOCOL_VERSION,
};
use crate::server::link_hub::{LinkRegistration, LinkSignal};
use crate::server::ServerShutdown;
use link_proto::update::{CLIENT_STATE_MAX_BYTES, FRAME_CLIENT_STATE};

/// Скользящее окно лимита клиентских кадров client_state.
const STATE_WINDOW: Duration = Duration::from_secs(10);
/// Сколько кадров client_state принимается за окно; остальные молча игнорируются.
const STATE_MAX_PER_WINDOW: usize = 20;

pub async fn handler_device_ws(
    State(ctx): State<AppCtx>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    server_shutdown: Option<Extension<ServerShutdown>>,
    timings: Option<Extension<WsTimings>>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let ip = peer_ip(&connect_info);
    let device_id = match verify_device_headers(&ctx, &headers, ip.as_deref()).await {
        Ok(id) => id,
        Err(resp) => return *resp,
    };
    let reg = ctx.link_hub.register_device(&device_id);
    let shutdown = server_shutdown.map(|Extension(ServerShutdown(t))| t);
    let timings = timings.map(|Extension(t)| t).unwrap_or_default();
    ws.on_upgrade(move |socket| async move {
        device_ws_loop(socket, ctx.clone(), device_id, reg, shutdown, timings).await;
        // Закрытие связи меняет присутствие (запись в хабе снимается при дропе).
        ctx.link.notify_device_change();
    })
    .into_response()
}

/// Разбор клиентского кадра client_state; `None` — кадр не наш или невалиден.
struct ClientState {
    version: String,
    state: Option<String>,
    reason: Option<String>,
    build: Option<String>,
}

fn parse_client_state(text: &str) -> Option<ClientState> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    if v.get("type")?.as_str()? != FRAME_CLIENT_STATE {
        return None;
    }
    let opt = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
    Some(ClientState {
        version: v.get("version")?.as_str()?.to_string(),
        state: opt("state"),
        reason: opt("reason"),
        build: opt("build"),
    })
}

async fn device_ws_loop(
    mut socket: WebSocket,
    ctx: AppCtx,
    device_id: String,
    reg: LinkRegistration,
    shutdown: Option<CancellationToken>,
    timings: WsTimings,
) {
    let LinkRegistration {
        token: revoked,
        signals: mut hub_signals,
    } = reg;
    let shutdown = shutdown.unwrap_or_default();

    let hello = serde_json::json!({
        "type": "hello",
        "protocol": WS_PROTOCOL_VERSION,
        "pingIntervalSecs": timings.ping_interval.as_secs_f64().ceil() as u64,
        "idleTimeoutSecs": timings.idle_timeout.as_secs_f64().ceil() as u64,
    });
    if !send_text(&mut socket, &hello.to_string()).await {
        return;
    }

    // D-16/D-06: открытие связи снимает скрытие и сообщает об отметке «обновить сразу».
    let pending_now = match ctx.link.device_channel_opened(&device_id).await {
        Ok(flag) => flag,
        Err(e) => {
            tracing::warn!("link_device_ws: device_channel_opened failed: {e}");
            false
        }
    };
    ctx.link.notify_device_change();
    if pending_now
        && send_update_now(&mut socket, &ctx, &device_id)
            .await
            .is_err()
    {
        return;
    }

    let mut ping_tick = tokio::time::interval_at(
        Instant::now() + timings.ping_interval,
        timings.ping_interval,
    );
    ping_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let idle = tokio::time::sleep(timings.idle_timeout);
    tokio::pin!(idle);
    let mut recent: VecDeque<Instant> = VecDeque::new();
    // Хаб при запрете отменяет токен и тут же дропает отправителя сигналов:
    // обе ветки select! готовы одновременно. Закрытие канала НЕ повод выходить —
    // иначе случайный выбор рвёт сокет без Close 4401. Ветка просто гаснет,
    // выход по отмене идёт через `revoked` (как в cookie-WS, ws.rs).
    let mut signals_open = true;

    loop {
        tokio::select! {
            () = revoked.cancelled() => {
                let frame = CloseFrame {
                    code: link_proto::dto::REVOKED_CLOSE_CODE,
                    reason: "revoked".into(),
                };
                let _ = tokio::time::timeout(
                    CLOSE_SEND_TIMEOUT,
                    socket.send(Message::Close(Some(frame))),
                )
                .await;
                break;
            }
            () = shutdown.cancelled() => {
                let _ = tokio::time::timeout(
                    CLOSE_SEND_TIMEOUT,
                    socket.send(Message::Close(None)),
                )
                .await;
                break;
            }
            sig = hub_signals.recv(), if signals_open => {
                match sig {
                    Some(LinkSignal::UpdateHint) => {
                        if !send_text(&mut socket, r#"{"type":"update_hint"}"#).await {
                            break;
                        }
                    }
                    Some(LinkSignal::UpdateNow) => {
                        if send_update_now(&mut socket, &ctx, &device_id).await.is_err() {
                            break;
                        }
                    }
                    None => signals_open = false,
                }
            }
            () = &mut idle => {
                let _ = tokio::time::timeout(
                    CLOSE_SEND_TIMEOUT,
                    socket.send(Message::Close(None)),
                )
                .await;
                break;
            }
            _ = ping_tick.tick() => {
                if !send_msg(&mut socket, Message::Ping(Vec::new().into())).await {
                    break;
                }
            }
            msg = socket.recv() => {
                match msg {
                    None | Some(Err(_)) | Some(Ok(Message::Close(_))) => break,
                    Some(Ok(other)) => {
                        idle.as_mut().reset(Instant::now() + timings.idle_timeout);
                        let Message::Text(t) = other else { continue };
                        let text = t.as_str();
                        if is_client_ping(text) {
                            if !send_text(&mut socket, r#"{"type":"pong"}"#).await {
                                break;
                            }
                            continue;
                        }
                        if text.len() > CLIENT_STATE_MAX_BYTES {
                            continue;
                        }
                        let Some(cs) = parse_client_state(text) else { continue };
                        // Скользящий лимит: лишние кадры молча игнорируются.
                        let now = Instant::now();
                        while recent
                            .front()
                            .is_some_and(|t0| now.duration_since(*t0) > STATE_WINDOW)
                        {
                            recent.pop_front();
                        }
                        if recent.len() >= STATE_MAX_PER_WINDOW {
                            continue;
                        }
                        recent.push_back(now);
                        match ctx
                            .link_builds
                            .record_client_state(
                                &device_id,
                                &cs.version,
                                cs.state.as_deref(),
                                cs.reason.as_deref(),
                                cs.build.as_deref(),
                            )
                            .await
                        {
                            Ok(true) => ctx.link.notify_device_change(),
                            Ok(false) => {}
                            Err(e) => tracing::debug!("link_device_ws: client_state rejected: {e}"),
                        }
                    }
                }
            }
        }
    }
}

/// Кадр update_now; отметка снимается только при успешной передаче.
async fn send_update_now(socket: &mut WebSocket, ctx: &AppCtx, device_id: &str) -> Result<(), ()> {
    if !send_text(socket, r#"{"type":"update_now"}"#).await {
        return Err(());
    }
    match ctx.link_builds.clear_update_now(device_id).await {
        Ok(true) => ctx.link.notify_device_change(),
        Ok(false) => {}
        Err(e) => tracing::warn!("link_device_ws: clear_update_now failed: {e}"),
    }
    Ok(())
}
