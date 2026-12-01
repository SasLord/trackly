//! G-1 (фаза 44): сбой старта сервера не валит приложение, причина сохраняется.
//! Пути и адреса вымышленные.

use trackly_app::context::AppCtx;
use trackly_app::server::start_configured_server;

async fn ctx_with(
    f: impl FnOnce(&mut trackly_infra::AppConfig),
) -> (AppCtx, tempfile::TempDir) {
    let dir = tempfile::TempDir::new().unwrap();
    let paths = trackly_infra::Paths::resolve_for_exe_dir(dir.path().to_path_buf()).unwrap();
    let mut config = trackly_infra::AppConfig::default();
    config.server.enabled = true;
    config.server.host = "127.0.0.1".into();
    config.server.port = 0;
    f(&mut config);
    let guard = {
        let (_nb, g) = tracing_appender::non_blocking(std::io::sink());
        g
    };
    let ctx = AppCtx::build(paths, config, guard).await.unwrap();
    (ctx, dir)
}

async fn err(ctx: &AppCtx) -> Option<String> {
    ctx.server_last_error.lock().await.clone()
}

async fn running(ctx: &AppCtx) -> bool {
    ctx.server_ctl.lock().await.is_some()
}

async fn stop(ctx: &AppCtx) {
    if let Some(h) = ctx.server_ctl.lock().await.take() {
        h.cancel.cancel();
        let _ = h.task.await;
    }
}

#[tokio::test]
async fn missing_cert_files_do_not_abort_start() {
    let (ctx, _d) = ctx_with(|c| {
        c.server.cert_path = "/nonexistent/server.crt".into();
        c.server.key_path = "/nonexistent/server.key".into();
    })
    .await;
    start_configured_server(&ctx).await;
    assert!(!running(&ctx).await);
    let e = err(&ctx).await.expect("причина записана");
    assert!(e.contains("Сервер не запущен"), "{e}");
    assert!(e.contains("сертификат"), "{e}");
}

#[tokio::test]
async fn self_signed_starts_and_clears_error() {
    let (ctx, _d) = ctx_with(|_| {}).await;
    *ctx.server_last_error.lock().await = Some("старая ошибка".into());
    start_configured_server(&ctx).await;
    assert!(running(&ctx).await);
    assert!(err(&ctx).await.is_none());
    stop(&ctx).await;
}

#[tokio::test]
async fn unparsable_host_does_not_abort_start() {
    let (ctx, _d) = ctx_with(|c| c.server.host = "not a host".into()).await;
    start_configured_server(&ctx).await;
    assert!(!running(&ctx).await);
    assert!(err(&ctx).await.is_some());
}

#[tokio::test]
async fn busy_port_reports_bind_error() {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let (ctx, _d) = ctx_with(|c| c.server.port = port).await;
    start_configured_server(&ctx).await;
    assert!(!running(&ctx).await);
    let e = err(&ctx).await.expect("причина записана");
    assert!(e.contains("не удалось занять"), "{e}");
    drop(l);
}
