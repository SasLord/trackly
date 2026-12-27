//! Серверный режим — lifecycle управление axum HTTP/HTTPS сервером.
//!
//! ## Архитектура
//!
//! Горячий старт/стоп (D-Server-01) реализован через дочерний `CancellationToken`
//! (никогда не отменяет мастер `AppCtx.shutdown`):
//!
//! ```text
//! AppCtx.shutdown (master)
//!   └── server token (child, per-run)
//!         └── start_server() listen loop
//! ```
//!
//! `ServerHandle` хранит cancel-token и JoinHandle для управления lifecycle.
//!
//! ## TLS
//!
//! Использует `tokio-rustls::TlsAcceptor` поверх `TcpListener::bind`.
//! axum 0.8 не поддерживает TLS напрямую через `axum::serve` — используем
//! ручной accept-loop + `hyper::server::conn::http1`.
//!
//! ## Submodules
//!
//! - [`tls`] — генерация self-signed, загрузка из PEM, fingerprint
//! - [`rusqlite_session_store`] — tower-sessions SessionStore impl

pub mod link_hub;
pub mod presence_ticker;
pub mod rusqlite_session_store;
pub mod tls;

use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Router;
use hyper_util::rt::TokioIo;
use std::net::SocketAddr;
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use tower::ServiceExt;

/// Потолок ожидания начатого запроса после остановки сервера (D-11).
///
/// Это не ожидаемая длительность запроса, а защита только от зависших
/// соединений: очередь записи не отменяема, и прежние 3 секунды бросали запрос,
/// пока писатель был занят. Цикл `accept` по-прежнему обрывается сразу, новые
/// запросы на живых соединениях не принимаются (`graceful_shutdown`).
pub const IN_FLIGHT_CEILING: std::time::Duration = std::time::Duration::from_secs(60);

/// Токен остановки ЭТОГО инстанса сервера, прокинутый в расширения запроса.
///
/// Нужен обработчикам, которые переживают сам запрос. Главный потребитель —
/// `http::ws::ws_handler`: апгрейженный WebSocket живёт в ОТДЕЛЬНОЙ задаче,
/// которую axum спаунит внутри `on_upgrade`, и дроп future hyper-соединения её
/// сокет НЕ закрывает (`hyper::upgrade::on` уже отдал туда владение IO).
/// Поэтому единственный способ закрыть живой WS при остановке серверного
/// режима — отдать токен внутрь цикла сокета (отладочная сессия
/// `ws-disconnect-toast-no-show`, GAP-1 фазы 41.7).
///
/// Newtype, а не голый `CancellationToken`, чтобы расширение нельзя было спутать
/// с чужим токеном в том же наборе extensions.
#[derive(Clone)]
pub struct ServerShutdown(pub CancellationToken);

/// Публичные сведения о TLS запущенного сервера (D-06).
///
/// Только отпечатки и адрес: PEM и приватный ключ сюда не попадают (T-44-09).
#[derive(Clone, Debug)]
pub struct TlsInfo {
    /// SHA-256 DER-сертификата (XX:XX:..., 95 символов).
    pub fingerprint_hex: String,
    /// SHA-256 SPKI листа (XX:XX:..., 95 символов) — пин клиентов Link.
    pub spki_fingerprint_hex: String,
    /// DNS-имена из SAN работающего сертификата (G-5).
    pub san_dns_names: Vec<String>,
    /// Самоподписанный сертификат Trackly: его SAN — имя машины сервера.
    pub self_signed: bool,
    /// Bind-адрес сервера.
    pub host: String,
    /// Порт сервера.
    pub port: u16,
}

impl TlsInfo {
    /// Собрать из bundle и эффективных host/port.
    pub fn from_bundle(bundle: &tls::TlsBundle, host: &str, port: u16) -> Self {
        Self {
            fingerprint_hex: bundle.fingerprint_hex.clone(),
            spki_fingerprint_hex: bundle.spki_fingerprint_hex.clone(),
            san_dns_names: bundle.san_dns_names.clone(),
            self_signed: bundle.self_signed,
            host: host.to_string(),
            port,
        }
    }

    /// Адрес для кода-приглашения (G-5): первое DNS-имя SAN, не `localhost`,
    /// не IP-литерал и не wildcard. Доменный вход возможен только по имени (SPN).
    ///
    /// Только для собственного сертификата (`cert_path`): SAN самоподписанного
    /// содержит имя машины сервера (например `<ноутбук>.local`), которое клиенты в
    /// сети не разрешат, поэтому для него — `None` и прежний адрес сервера.
    pub fn invite_host(&self) -> Option<String> {
        if self.self_signed {
            return None;
        }
        self.san_dns_names
            .iter()
            .find(|n| {
                !n.is_empty()
                    && !n.eq_ignore_ascii_case("localhost")
                    && !n.contains('*')
                    && n.parse::<std::net::IpAddr>().is_err()
            })
            .cloned()
    }
}

/// Handle для управления жизненным циклом запущенного сервера.
///
/// Хранит cancel-token (дочерний к AppCtx.shutdown) и JoinHandle.
pub struct ServerHandle {
    /// Публичные TLS-сведения запущенного сервера (без ключа и PEM).
    pub tls: TlsInfo,
    /// Дочерний CancellationToken для этого инстанса сервера.
    /// `cancel()` останавливает сервер, не трогая мастер-shutdown.
    pub cancel: CancellationToken,
    /// JoinHandle фоновой задачи сервера.
    pub task: tokio::task::JoinHandle<()>,
}

/// Запустить HTTPS сервер.
///
/// Принимает уже забинженный `TcpListener` (caller отвечает за bind и получение
/// локального адреса до вызова этой функции), принимает TLS соединения через
/// `tls_acceptor`, раздаёт их hyper HTTP/1.1 сервис из `app` (axum Router).
///
/// Завершается при `shutdown.cancelled()` — цикл accept прерывается, функция
/// возвращает `Ok(())`. JoinHandle в `ServerHandle` завершится следом.
///
/// Новое соединение спаунится как независимая tokio-задача, но ПОЛУЧАЕТ клон
/// `shutdown`. По отмене токена соединение ЗАКРЫВАЕТСЯ — это обязательная часть
/// контракта: WS-клиент в LAN-браузере узнаёт об остановке сервера ТОЛЬКО из
/// события `onclose`. Пока соединения оставались жить, браузер не видел ничего
/// (см. отладочную сессию `ws-disconnect-toast-no-show`, GAP-1 фазы 41.7).
///
/// Закрытие при этом НЕ мгновенное для уже начатого запроса: ему даётся
/// [`IN_FLIGHT_CEILING`] на то, чтобы доехать до ответа (WR-02 — очередь записи не
/// отменяема, и мгновенный дроп коммитил запись, оставляя клиента с
/// транспортной ошибкой). Новые запросы на живых соединениях не принимаются с
/// самого момента отмены. Подробности — в [`serve_connection_inner`].
///
/// # Convenience
///
/// Для стандартного сценария используй [`start_server_on_addr`] — он сам
/// биндит `SocketAddr` и вызывает эту функцию.
pub async fn start_server(
    app: Router,
    listener: TcpListener,
    tls_acceptor: TlsAcceptor,
    shutdown: CancellationToken,
) -> anyhow::Result<()> {
    start_server_with_drain(
        app,
        listener,
        tls_acceptor,
        shutdown,
        TaskTracker::new(),
        IN_FLIGHT_CEILING,
    )
    .await
}

/// [`start_server`] с внешним трекером задач и потолком ожидания (D-11, D-15).
///
/// В `tracker` порождаются и задачи соединений, и задачи обработчиков запросов:
/// выход из приложения ждёт их через `tracker.wait()`. Задача соединения нужна
/// там же, чтобы готовый ответ успел уйти клиенту. При остановке сервера трекер
/// не закрывается — после повторного включения он используется снова.
pub async fn start_server_with_drain(
    app: Router,
    listener: TcpListener,
    tls_acceptor: TlsAcceptor,
    shutdown: CancellationToken,
    tracker: TaskTracker,
    ceiling: std::time::Duration,
) -> anyhow::Result<()> {
    let addr = listener.local_addr()?;
    tracing::info!("HTTPS server listening on {addr}");

    loop {
        tokio::select! {
            biased;

            _ = shutdown.cancelled() => {
                tracing::info!("server shutdown signal received, stopping accept loop");
                break;
            }

            result = listener.accept() => {
                match result {
                    Ok((stream, peer_addr)) => {
                        let tls = tls_acceptor.clone();
                        let app_clone = app.clone();
                        // Токен ЭТОГО инстанса сервера уезжает внутрь задачи
                        // соединения — без него «Остановить сервер» гасило лишь
                        // цикл accept, а уже установленные соединения жили
                        // вечно (детали — в `serve_connection_inner`).
                        let conn_shutdown = shutdown.clone();
                        let request_tracker = tracker.clone();
                        tracker.spawn(async move {
                            // Реакция на отмену токена живёт ВНУТРИ
                            // `serve_connection_inner`: она разная на разных
                            // стадиях соединения (рукопожатие бросаем, начатый
                            // запрос доводим до ответа). Снаружи гонки больше
                            // нет — иначе дроп future убивал бы и запрос,
                            // который уже успел что-то записать в БД (WR-02).
                            serve_connection_inner(
                                tls,
                                stream,
                                app_clone,
                                peer_addr,
                                conn_shutdown,
                                request_tracker,
                                ceiling,
                            )
                            .await;
                        });
                    }
                    Err(e) => {
                        tracing::error!("TCP accept error: {e}");
                    }
                }
            }
        }
    }

    tracing::info!("HTTPS server stopped");
    Ok(())
}

/// Обслужить ОДНО принятое TCP-соединение: TLS-рукопожатие → hyper HTTP/1.1
/// сервис из axum `Router`.
///
/// Вынесено из `start_server` отдельной функцией, чтобы вся реакция на
/// `shutdown.cancelled()` жила в одном месте. Реакция РАЗНАЯ по стадиям:
///
/// * **TLS-рукопожатие** — бросаем немедленно. Запроса ещё нет, терять нечего,
///   а зависший handshake переживать остановку сервера не должен.
/// * **Обслуживание HTTP** — `graceful_shutdown()` (он же
///   `disable_keep_alive`): УЖЕ НАЧАТЫЙ запрос доезжает до ответа, НОВЫЕ на
///   этом соединении не принимаются, после ответа соединение закрывается.
///   Ограничено сверху `ceiling` ([`IN_FLIGHT_CEILING`]), чтобы зависшее
///   соединение не держало задачу вечно.
///
/// Почему не дроп future соединения (как было до WR-02): очередь записи
/// НЕ ОТМЕНЯЕМА. `WriterHandle::execute` отправляет замыкание в mpsc и ждёт
/// oneshot; дроп ожидающей стороны замыкание не отменяет — оно исполняется на
/// writer-потоке и коммитит, а `let _ = reply_tx.send(...)` молча съедает
/// недоставленный ответ. Поэтому «бросить соединение» означало: акт, его
/// `act_items`, смены мест и строки аудита ЗАКОММИЧЕНЫ, но браузер получил
/// транспортную ошибку, а рассылки `EntitiesChanged`/`NumberSpaceChanged`,
/// живущие ПОСЛЕ `.await?`, не выполнились. Пользователь повторяет отправку —
/// второй акт на ту же передачу.
///
/// Апгрейженных WebSocket'ов это не касается ни до, ни после: при апгрейде
/// future соединения становится `Ready` (hyper отдаёт владение IO задаче из
/// `on_upgrade`), поэтому задача соединения выходит ещё до остановки сервера, а
/// `graceful_shutdown` на апгрейженном соединении — no-op (`inner` уже `None`).
/// WS закрывается ветвью `ServerShutdown` внутри `http::ws::handle_ws_socket`,
/// и именно поэтому ожидание запроса НЕ возвращает GAP-1 (гарантия закреплена
/// тестом `ws_close_on_server_stop`).
///
/// Обработчик выполняется отдельной задачей из `tracker` (D-11): hyper роняет
/// future сервиса при обрыве клиента и по потолку ожидания, а задача при этом
/// доводит запись и всё, что идёт после `.await`, до конца. Паника задачи
/// превращается в ответ 500.
async fn serve_connection_inner(
    tls: TlsAcceptor,
    stream: tokio::net::TcpStream,
    app: Router,
    peer_addr: SocketAddr,
    shutdown: CancellationToken,
    tracker: TaskTracker,
    ceiling: std::time::Duration,
) {
    let handshake = tokio::select! {
        _ = shutdown.cancelled() => {
            tracing::debug!("server stopped during TLS handshake from {peer_addr} — dropping");
            return;
        }
        res = tls.accept(stream) => res,
    };
    match handshake {
        Ok(tls_stream) => {
            let io = TokioIo::new(tls_stream);
            // Клон для расширений запроса: сам `shutdown` нужен ниже, в гонке с
            // future соединения.
            let shutdown_for_req = shutdown.clone();
            // Use ServiceExt::oneshot to consume Router per-request
            let hyper_service = hyper::service::service_fn(move |mut req: hyper::Request<_>| {
                // Inject ConnectInfo so tower_governor's PeerIpKeyExtractor
                // can derive the client IP for per-IP rate limiting on
                // /auth_login. The manual hyper accept-loop (no axum::serve)
                // otherwise leaves ConnectInfo absent → the extractor fails
                // with "Unable to extract key!" → 500 on every login.
                req.extensions_mut()
                    .insert(axum::extract::ConnectInfo(peer_addr));
                // Токен остановки этого инстанса сервера — для обработчиков,
                // переживающих запрос (WS-сокет, см. `ServerShutdown`).
                req.extensions_mut()
                    .insert(ServerShutdown(shutdown_for_req.clone()));
                // Clone Router for each request — Router is cheap Clone
                let handler = tracker.spawn(app.clone().oneshot(req));
                async move {
                    Ok::<_, std::convert::Infallible>(match handler.await {
                        Ok(Ok(response)) => response,
                        Ok(Err(never)) => match never {},
                        Err(e) => {
                            tracing::error!("request task failed: {e}");
                            StatusCode::INTERNAL_SERVER_ERROR.into_response()
                        }
                    })
                }
            });
            // `.with_upgrades()` is REQUIRED for WebSocket support.
            // axum's `WebSocketUpgrade` emits a 101 response and then
            // awaits `hyper::upgrade::on(req)` inside `on_upgrade` to
            // obtain the upgraded stream. That upgrade future only ever
            // resolves when the hyper connection is driven with
            // `.with_upgrades()`. Without it, hyper writes the 101, the
            // connection future completes, and the socket is closed ~1s
            // later — the client sees "101 Switching Protocols" then
            // "network connection was lost", on a reconnect loop, and the
            // server-side `handle_ws_socket` never runs. (See debug
            // session ui-ws-toast-reports-flicker, Bug A.)
            let conn = hyper::server::conn::http1::Builder::new()
                .serve_connection(io, hyper_service)
                .with_upgrades();
            tokio::pin!(conn);

            let outcome = tokio::select! {
                res = conn.as_mut() => Some(res),
                _ = shutdown.cancelled() => {
                    // Новые запросы на этом соединении больше не принимаются,
                    // но начатый доводим до ответа — иначе уже закоммиченная
                    // запись осталась бы без ответа клиенту (WR-02).
                    conn.as_mut().graceful_shutdown();
                    match tokio::time::timeout(ceiling, conn.as_mut()).await {
                        Ok(res) => Some(res),
                        Err(_elapsed) => {
                            tracing::debug!(
                                "server stopped — in-flight ceiling expired, dropping connection from {peer_addr}"
                            );
                            None
                        }
                    }
                }
            };
            if let Some(Err(e)) = outcome {
                tracing::debug!("HTTP connection error from {peer_addr}: {e}");
            }
        }
        Err(e) => {
            tracing::warn!("TLS accept error from {peer_addr}: {e}");
        }
    }
}

/// Вспомогательная функция: биндит `addr`, затем запускает [`start_server`].
///
/// Удобно для продакшена когда адрес известен заранее и получать `local_addr`
/// не нужно. В тестах предпочтительнее использовать `start_server` напрямую
/// с предварительно забинженным `TcpListener::bind("127.0.0.1:0")`.
pub async fn start_server_on_addr(
    app: Router,
    addr: SocketAddr,
    tls_acceptor: TlsAcceptor,
    shutdown: CancellationToken,
) -> anyhow::Result<()> {
    let listener = TcpListener::bind(addr).await?;
    start_server_with_drain(
        app,
        listener,
        tls_acceptor,
        shutdown,
        TaskTracker::new(),
        IN_FLIGHT_CEILING,
    )
    .await
}

/// Запустить сервер по настройкам приложения при старте (G-1, фаза 44).
///
/// Ни одна ошибка (неверные пути сертификата, битый адрес, занятый порт) не
/// покидает функцию: причина пишется в `ctx.server_last_error` и в лог, а
/// приложение продолжает старт — иначе из-за опечатки в конфиге нельзя открыть
/// даже «Настройки → Сеть». `bind` выполняется ДО `tokio::spawn`, чтобы его
/// ошибка попала в слот, а не потерялась в фоновой задаче.
pub async fn start_configured_server(ctx: &crate::context::AppCtx) {
    match try_start_configured_server(ctx).await {
        Ok(handle) => {
            *ctx.server_last_error.lock().await = None;
            *ctx.server_ctl.lock().await = Some(handle);
        }
        Err(e) => {
            tracing::error!("server start failed: {e}");
            *ctx.server_last_error.lock().await = Some(format!("Сервер не запущен: {e}"));
        }
    }
}

async fn try_start_configured_server(ctx: &crate::context::AppCtx) -> anyhow::Result<ServerHandle> {
    use anyhow::Context;

    let net = crate::http::settings::resolve_effective_network(ctx)
        .await
        .map_err(|e| anyhow::anyhow!("не удалось прочитать сетевые настройки ({e})"))?;
    let host = net.host.clone();
    let port = net.port;

    // Пустой cert_path — самоподписанный рядом с exe; иначе файлы пользователя.
    // Сбой загрузки НЕ подменяется самоподписанным молча (D-06: пин клиентов —
    // SPKI запущенного сервера).
    let tls_bundle = if net.cert_path.is_empty() {
        tls::load_or_generate_self_signed(ctx.paths.exe_dir(), &host)
            .map_err(|e| anyhow::anyhow!("не удалось подготовить сертификат ({e})"))?
    } else {
        tls::load_from_files(&net.cert_path, &net.key_path)
            .map_err(|e| anyhow::anyhow!("не удалось загрузить сертификат ({e})"))?
    };

    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .with_context(|| format!("неверный адрес {host}:{port}"))?;
    // Синхронный bind до spawn: ошибка (порт занят и т.п.) возвращается вызывающему.
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("не удалось занять {addr}"))?;

    let session_store =
        rusqlite_session_store::RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone());
    if let Err(e) = session_store.background_cleanup().await {
        tracing::warn!("session cleanup failed: {e}");
    }
    let router = crate::http::build_router(ctx, session_store);
    let child_token = ctx.shutdown.child_token();
    presence_ticker::spawn_presence_ticker(ctx, child_token.clone());
    let cancel = child_token.clone();
    let tls_info = TlsInfo::from_bundle(&tls_bundle, &host, port);
    let tracker = ctx.request_tracker.clone();
    let task = tokio::spawn(async move {
        if let Err(e) = start_server_with_drain(
            router,
            listener,
            tls_bundle.acceptor,
            child_token,
            tracker,
            IN_FLIGHT_CEILING,
        )
        .await
        {
            tracing::error!("server error: {e}");
        }
    });
    tracing::info!("axum HTTPS server started on https://{}:{}", host, port);
    Ok(ServerHandle {
        tls: tls_info,
        cancel,
        task,
    })
}

#[cfg(test)]
mod invite_host_tests {
    use super::*;

    fn info(names: &[&str]) -> TlsInfo {
        TlsInfo {
            fingerprint_hex: String::new(),
            spki_fingerprint_hex: String::new(),
            san_dns_names: names.iter().map(|s| s.to_string()).collect(),
            self_signed: false,
            host: "192.0.2.10".into(),
            port: 8443,
        }
    }

    #[test]
    fn skips_localhost_ip_wildcard() {
        let i = info(&[
            "localhost",
            "192.0.2.10",
            "*.example.local",
            "trackly.example.local",
        ]);
        assert_eq!(i.invite_host().as_deref(), Some("trackly.example.local"));
        assert_eq!(info(&["localhost", "*.example.local"]).invite_host(), None);
    }

    #[test]
    fn self_signed_flag_suppresses_san_name() {
        let mut i = info(&["machine-name.local"]);
        assert_eq!(i.invite_host().as_deref(), Some("machine-name.local"));
        i.self_signed = true;
        assert_eq!(i.invite_host(), None);
    }

    #[test]
    fn self_signed_bundles_are_flagged() {
        tls::ensure_crypto_provider();
        let b = tls::generate_self_signed("192.0.2.10").unwrap();
        assert!(b.self_signed);
        let dir = tempfile::tempdir().unwrap();
        let first = tls::load_or_generate_self_signed(dir.path(), "192.0.2.10").unwrap();
        assert!(first.self_signed);
        // Повторный старт: сертификат загружен с диска — признак сохраняется.
        let reloaded = tls::load_or_generate_self_signed(dir.path(), "192.0.2.10").unwrap();
        assert!(reloaded.self_signed);
        assert_eq!(
            TlsInfo::from_bundle(&reloaded, "192.0.2.10", 8443).invite_host(),
            None
        );
    }

    #[test]
    fn self_signed_for_ip_has_no_invite_host() {
        tls::ensure_crypto_provider();
        let b = tls::generate_self_signed("192.0.2.10").unwrap();
        assert_eq!(
            TlsInfo::from_bundle(&b, "192.0.2.10", 8443).invite_host(),
            None
        );
    }
}
