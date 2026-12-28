//! HTTP-клиент Link: reqwest на том же пин-конфиге, что и WS (LNK-08).
//!
//! Не логируем и не кладём в Debug: Authorization, Cookie, X-Link-Secret, тела входа.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use reqwest::cookie::{CookieStore, Jar};
use reqwest::header::{HeaderName, HeaderValue};
use reqwest::redirect::Policy;
use reqwest::{Method, Response, StatusCode, Url};
use serde::de::DeserializeOwned;
use serde::Serialize;

use link_proto::dto::{HEADER_DEVICE, HEADER_INSTANCE, HEADER_SECRET};

use crate::pin::{build_client_config, classify_tls_error, PinError, PinProbe};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Отметка запуска (D-25): случайна, одна на процесс, живёт только в памяти — ни на диск,
/// ни в журнал не пишется. По ней сервер отличает перезапуск Link от переподключения.
static LAUNCH_INSTANCE: LazyLock<String> = LazyLock::new(|| uuid::Uuid::new_v4().to_string());

/// Учётные данные устройства (D-03): идентификатор и секрет. Debug секрет скрывает.
#[derive(Clone)]
pub struct DeviceCreds {
    pub device_id: String,
    pub secret: String,
}

impl std::fmt::Debug for DeviceCreds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceCreds")
            .field("device_id", &self.device_id)
            .field("secret", &"<скрыт>")
            .finish()
    }
}

/// Ошибки HTTP. «Нет связи» и «вход недействителен» различаются (D-25).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HttpError {
    #[error("отпечаток сервера не совпал с закреплённым")]
    PinMismatch { expected: String, got: String },
    #[error("нет связи с сервером")]
    Network,
    #[error("ошибка сервера: {0}")]
    Server(u16),
    #[error("сервер отклонил запрос: {status}")]
    Api {
        status: u16,
        code: Option<String>,
        message: Option<String>,
    },
    #[error("не удалось разобрать ответ сервера")]
    Decode,
}

/// Ошибка сырого вызова: транспорт либо статус не 2xx с телом как есть.
#[derive(Debug, Clone, PartialEq)]
pub enum RawApiError {
    Transport(HttpError),
    Status {
        status: u16,
        body: Option<serde_json::Value>,
    },
}

impl From<HttpError> for RawApiError {
    fn from(e: HttpError) -> Self {
        RawApiError::Transport(e)
    }
}

impl From<PinError> for HttpError {
    fn from(e: PinError) -> Self {
        let PinError::Mismatch { expected, got } = e;
        HttpError::PinMismatch { expected, got }
    }
}

pub struct LinkHttp {
    client: reqwest::Client,
    jar: Arc<Jar>,
    base: Url,
    probe: PinProbe,
    tls: Arc<rustls::ClientConfig>,
    device: Option<DeviceCreds>,
}

impl std::fmt::Debug for LinkHttp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinkHttp")
            .field("base", &self.base.as_str())
            .field("device", &self.device)
            .finish_non_exhaustive()
    }
}

impl LinkHttp {
    pub fn new(
        host: &str,
        port: u16,
        pin: [u8; 32],
        device: Option<DeviceCreds>,
    ) -> Result<Self, HttpError> {
        let host = if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]") // IPv6-литерал
        } else {
            host.to_string()
        };
        let base =
            Url::parse(&format!("https://{host}:{port}/")).map_err(|_| HttpError::Network)?;
        let (config, probe) = build_client_config(pin);
        let tls = Arc::new(config);
        let jar = Arc::new(Jar::default());
        // LAN-сервер с закреплённым отпечатком (ADR 0002): системный прокси не
        // используется, как и для WS (W-4).
        let client = reqwest::Client::builder()
            .no_proxy()
            .tls_backend_preconfigured((*tls).clone())
            .http1_only()
            .cookie_provider(jar.clone())
            .redirect(Policy::none())
            .timeout(REQUEST_TIMEOUT)
            .connect_timeout(CONNECT_TIMEOUT)
            .build()
            .map_err(|_| HttpError::Network)?;
        Ok(Self {
            client,
            jar,
            base,
            probe,
            tls,
            device,
        })
    }

    /// Общий TLS-конфиг (с пином) для WS-клиента.
    pub fn tls_config(&self) -> Arc<rustls::ClientConfig> {
        self.tls.clone()
    }

    pub fn probe(&self) -> &PinProbe {
        &self.probe
    }

    pub fn base(&self) -> &Url {
        &self.base
    }

    /// Положить cookie сессии в jar (восстановление сессии и тесты WS без входа).
    #[doc(hidden)]
    pub fn seed_cookie(&self, cookie: &str) {
        self.jar.add_cookie_str(cookie, &self.base);
    }

    pub fn device(&self) -> Option<&DeviceCreds> {
        self.device.as_ref()
    }

    /// Значение заголовка Cookie для WS-апгрейда (сессия из jar).
    pub fn cookie_header(&self) -> Option<String> {
        self.jar
            .cookies(&self.base)
            .and_then(|v| v.to_str().ok().map(str::to_owned))
    }

    fn url(&self, path: &str) -> Result<Url, HttpError> {
        self.base
            .join(path.trim_start_matches('/'))
            .map_err(|_| HttpError::Network)
    }

    fn map_transport(&self, err: reqwest::Error) -> HttpError {
        if let Some(p) = classify_tls_error(&err, &self.probe) {
            return p.into();
        }
        HttpError::Network
    }

    /// Заголовки устройства (секрет помечен чувствительным) и отметка запуска. Отметку
    /// сервер читает только при входе, но ставится она на все запросы: ни один путь входа
    /// не может её пропустить.
    fn with_device(&self, mut req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if let Ok(v) = HeaderValue::from_str(&LAUNCH_INSTANCE) {
            req = req.header(HeaderName::from_static(HEADER_INSTANCE), v);
        }
        if let Some(d) = &self.device {
            if let Ok(v) = HeaderValue::from_str(&d.device_id) {
                req = req.header(HeaderName::from_static(HEADER_DEVICE), v);
            }
            if let Ok(mut v) = HeaderValue::from_str(&d.secret) {
                v.set_sensitive(true);
                req = req.header(HeaderName::from_static(HEADER_SECRET), v);
            }
        }
        req
    }

    /// GET для больших тел (установщик): тот же клиент, пин и заголовки устройства, но
    /// собственный общий лимит времени `total_timeout` вместо 10 с на обычный запрос.
    /// Тело читает вызывающий по частям. Не 2xx -> ошибка, как у `classify`.
    pub async fn get_stream(
        &self,
        path_and_query: &str,
        total_timeout: Duration,
    ) -> Result<Response, HttpError> {
        let req = self
            .with_device(self.client.get(self.url(path_and_query)?))
            .timeout(total_timeout);
        self.probe.clear();
        let resp = req.send().await.map_err(|e| self.map_transport(e))?;
        Self::classify(resp).await
    }

    /// Как `get_stream`, плюс заголовок `Range` (вложения: просмотр видео/PDF по частям).
    /// Ответ 416 не ошибка канала: в его `Content-Range` размер файла, он нужен проигрывателю.
    pub async fn get_stream_range(
        &self,
        path_and_query: &str,
        total_timeout: Duration,
        range: Option<&str>,
    ) -> Result<Response, HttpError> {
        let mut req = self
            .with_device(self.client.get(self.url(path_and_query)?))
            .timeout(total_timeout);
        if let Some(r) = range {
            let v = HeaderValue::from_str(r).map_err(|_| HttpError::Decode)?;
            req = req.header(reqwest::header::RANGE, v);
        }
        self.probe.clear();
        let resp = req.send().await.map_err(|e| self.map_transport(e))?;
        if resp.status() == StatusCode::RANGE_NOT_SATISFIABLE {
            return Ok(resp);
        }
        Self::classify(resp).await
    }

    /// Сырой JSON-вызов для прокси webview: тело ошибки сохраняется целиком (code, message,
    /// details), `timeout` переопределяет обычные 10 с. Статус 2xx без тела даёт `Null`.
    pub async fn post_json_raw(
        &self,
        path: &str,
        body: serde_json::Value,
        timeout: Option<Duration>,
    ) -> Result<serde_json::Value, RawApiError> {
        let mut req = self
            .with_device(self.client.post(self.url(path)?))
            .json(&body);
        if let Some(t) = timeout {
            req = req.timeout(t);
        }
        self.finish_raw(req).await
    }

    /// Multipart-загрузка одного файла (поле `file`); query-параметры передаются как есть.
    pub async fn post_file_raw(
        &self,
        path: &str,
        query: &[(&str, String)],
        file_name: String,
        bytes: Vec<u8>,
        timeout: Duration,
    ) -> Result<serde_json::Value, RawApiError> {
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(file_name)
            .mime_str("application/octet-stream")
            .map_err(|_| RawApiError::Transport(HttpError::Decode))?;
        let form = reqwest::multipart::Form::new().part("file", part);
        let mut url = self.url(path)?;
        url.query_pairs_mut()
            .extend_pairs(query.iter().map(|(k, v)| (*k, v.as_str())));
        let req = self
            .with_device(self.client.post(url))
            .multipart(form)
            .timeout(timeout);
        self.finish_raw(req).await
    }

    async fn finish_raw(
        &self,
        req: reqwest::RequestBuilder,
    ) -> Result<serde_json::Value, RawApiError> {
        self.probe.clear();
        let resp = req.send().await.map_err(|e| self.map_transport(e))?;
        let status = resp.status();
        if status.is_success() {
            let bytes = resp.bytes().await.map_err(|_| HttpError::Decode)?;
            if bytes.is_empty() {
                return Ok(serde_json::Value::Null);
            }
            return serde_json::from_slice(&bytes)
                .map_err(|_| RawApiError::Transport(HttpError::Decode));
        }
        let body = resp.json::<serde_json::Value>().await.ok();
        Err(RawApiError::Status {
            status: status.as_u16(),
            body,
        })
    }

    /// Запрос цели обновления: 204 -> `None` (обновлять нечего), 200 -> цель.
    pub async fn check_update(
        &self,
        current_version: &str,
    ) -> Result<Option<link_proto::UpdateTarget>, HttpError> {
        let body = serde_json::to_value(link_proto::UpdateCheckRequest {
            current_version: current_version.to_string(),
        })
        .map_err(|_| HttpError::Decode)?;
        let resp = self
            .request(Method::POST, link_proto::PATH_UPDATE_CHECK, Some(body), &[])
            .await?;
        if resp.status() == StatusCode::NO_CONTENT {
            return Ok(None);
        }
        resp.json().await.map(Some).map_err(|_| HttpError::Decode)
    }

    /// Отправить запрос; ошибки только транспортные, статус не классифицируется.
    /// `extra` — доп. заголовки (например Authorization: Negotiate), значение чувствительное.
    pub async fn send_raw(
        &self,
        method: Method,
        path: &str,
        json: Option<serde_json::Value>,
        extra: &[(HeaderName, String)],
    ) -> Result<Response, HttpError> {
        let mut req = self.with_device(self.client.request(method, self.url(path)?));
        for (name, value) in extra {
            let mut v = HeaderValue::from_str(value).map_err(|_| HttpError::Decode)?;
            v.set_sensitive(true);
            req = req.header(name.clone(), v);
        }
        if let Some(body) = json {
            req = req.json(&body);
        }
        self.probe.clear();
        req.send().await.map_err(|e| self.map_transport(e))
    }

    /// Классифицировать ответ: 2xx — как есть, 5xx — Server, прочее — Api с кодом из тела.
    pub async fn classify(resp: Response) -> Result<Response, HttpError> {
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        if status.is_server_error() {
            return Err(HttpError::Server(status.as_u16()));
        }
        Err(api_error(status, resp).await)
    }

    pub async fn request(
        &self,
        method: Method,
        path: &str,
        json: Option<serde_json::Value>,
        extra: &[(HeaderName, String)],
    ) -> Result<Response, HttpError> {
        Self::classify(self.send_raw(method, path, json, extra).await?).await
    }

    pub async fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, HttpError> {
        let resp = self.request(Method::GET, path, None, &[]).await?;
        resp.json().await.map_err(|_| HttpError::Decode)
    }

    pub async fn post_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, HttpError> {
        let body = serde_json::to_value(body).map_err(|_| HttpError::Decode)?;
        let resp = self.request(Method::POST, path, Some(body), &[]).await?;
        resp.json().await.map_err(|_| HttpError::Decode)
    }

    /// GET с одним дополнительным заголовком (Authorization: Negotiate); значение не логируется.
    pub async fn get_with_header(
        &self,
        path: &str,
        name: HeaderName,
        value: String,
    ) -> Result<Response, HttpError> {
        self.request(Method::GET, path, None, &[(name, value)])
            .await
    }
}

async fn api_error(status: StatusCode, resp: Response) -> HttpError {
    let body: Option<serde_json::Value> = resp.json().await.ok();
    let field = |k: &str| {
        body.as_ref()
            .and_then(|b| b.get(k))
            .and_then(|v| v.as_str())
            .map(str::to_owned)
    };
    HttpError::Api {
        status: status.as_u16(),
        code: field("code"),
        message: field("message"),
    }
}
