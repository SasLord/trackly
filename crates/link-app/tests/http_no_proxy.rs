//! W-4: HTTP-клиент Link не ходит через системный прокси (LAN-сервер с пином,
//! ADR 0002). Тест в отдельном бинарнике: меняет переменные окружения процесса.

use link_app::http_client::LinkHttp;

#[tokio::test]
async fn http_client_ignores_system_proxy() {
    let proxy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    proxy.set_nonblocking(true).unwrap();
    let proxy_addr = proxy.local_addr().unwrap();
    // Свободный порт: сервера на нём нет.
    let free = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    for k in ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"] {
        std::env::set_var(k, format!("http://{proxy_addr}"));
    }
    for k in ["NO_PROXY", "no_proxy"] {
        std::env::remove_var(k);
    }
    let http = LinkHttp::new("127.0.0.1", free, [0u8; 32], None).unwrap();
    let r = http
        .post_json::<_, serde_json::Value>("/api/v1/link_device_status", &serde_json::json!({}))
        .await;
    assert!(r.is_err(), "сервера нет, запрос обязан упасть");
    assert!(
        proxy.accept().is_err(),
        "запрос ушёл на системный прокси: no_proxy не применён"
    );
}
