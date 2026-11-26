//! Platform contract: HTTP through the native stacks (`URLSession` + `URLCache` on iOS, OkHttp with
//! its cache on Android), so system proxies, VPN, HTTP/3, certificate rules and the HTTP cache work as
//! in any native app (ADR-0012). The adapters only send requests; JSON, auth headers and errors are
//! handled here, in Rust.
use realnative::rn;
use std::sync::{Arc, RwLock};

uniffi::setup_scaffolding!();

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct HttpHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct HttpRequest {
    /// `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, ...
    pub method: String,
    pub url: String,
    pub headers: Vec<HttpHeader>,
    pub body: Option<Vec<u8>>,
    /// `None`: the platform default.
    pub timeout_ms: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<HttpHeader>,
    pub body: Vec<u8>,
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum HttpError {
    /// No connection, DNS, TLS, cancelled: the request did not get an HTTP response.
    #[error("network: {detail}")]
    Network { detail: String },
    #[error("timed out")]
    Timeout,
    /// An HTTP response with a status outside 200..=299 (from the helpers below; `send` returns any
    /// status as a response).
    #[error("HTTP {status}")]
    Status { status: u16, body: String },
    /// The response body is not the expected JSON.
    #[error("bad response: {detail}")]
    Decode { detail: String },
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

impl From<uniffi::UnexpectedUniFFICallbackError> for HttpError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

#[rn::platform]
pub trait HttpClient: Send + Sync {
    /// Sends one request and returns the response with any status. Errors only when there is no
    /// HTTP response.
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, HttpError>;
}

impl HttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .map(|h| h.value.as_str())
    }
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// A JSON API client over the platform contract: base URL, default headers, bearer token.
/// One per app (clone it: it is cheap and shares the token).
#[derive(Clone)]
pub struct Api {
    base: String,
    headers: Vec<HttpHeader>,
    token: Arc<RwLock<Option<String>>>,
    client: Option<Arc<dyn HttpClient>>,
}

impl Api {
    /// Uses the adapter installed by the host app.
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base: base_url.into().trim_end_matches('/').to_string(),
            headers: vec![HttpHeader {
                name: "Accept".into(),
                value: "application/json".into(),
            }],
            token: Arc::default(),
            client: None,
        }
    }

    /// Uses `client` instead of the installed adapter (tests).
    pub fn with_client(mut self, client: Arc<dyn HttpClient>) -> Self {
        self.client = Some(client);
        self
    }

    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push(HttpHeader {
            name: name.into(),
            value: value.into(),
        });
        self
    }

    /// `Authorization: Bearer <token>` on every request; `None` removes it.
    pub fn set_token(&self, token: Option<String>) {
        *self.token.write().unwrap() = token;
    }

    pub async fn get<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T, HttpError> {
        self.json("GET", path, None::<&()>).await
    }

    pub async fn post<B: serde::Serialize, T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, HttpError> {
        self.json("POST", path, Some(body)).await
    }

    pub async fn delete(&self, path: &str) -> Result<(), HttpError> {
        self.request("DELETE", path, None).await.map(|_| ())
    }

    /// Any method with an optional JSON body; the response body is decoded as `T` (use
    /// `serde_json::Value` or `()` via [`Api::request`] when there is none).
    pub async fn json<B: serde::Serialize, T: serde::de::DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        body: Option<&B>,
    ) -> Result<T, HttpError> {
        let body = match body {
            Some(b) => Some(serde_json::to_vec(b).map_err(|e| HttpError::Decode {
                detail: e.to_string(),
            })?),
            None => None,
        };
        let r = self.request(method, path, body).await?;
        decode(&r.body)
    }

    /// Sends the request; a status outside 2xx is `HttpError::Status`.
    pub async fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
    ) -> Result<HttpResponse, HttpError> {
        let client = match &self.client {
            Some(c) => c.clone(),
            None => http_client().ok_or_else(|| HttpError::Platform {
                detail: "no HttpClient installed: pass one to RealNative.install(Platform(..))".into(),
            })?,
        };
        let mut headers = self.headers.clone();
        if body.is_some() {
            headers.push(HttpHeader {
                name: "Content-Type".into(),
                value: "application/json".into(),
            });
        }
        if let Some(t) = self.token.read().unwrap().as_ref() {
            headers.push(HttpHeader {
                name: "Authorization".into(),
                value: format!("Bearer {t}"),
            });
        }
        let url = if path.starts_with("http://") || path.starts_with("https://") {
            path.to_string()
        } else {
            format!("{}/{}", self.base, path.trim_start_matches('/'))
        };
        let r = client
            .send(HttpRequest {
                method: method.into(),
                url,
                headers,
                body,
                timeout_ms: None,
            })
            .await?;
        if !(200..=299).contains(&r.status) {
            return Err(HttpError::Status {
                status: r.status,
                body: r.text(),
            });
        }
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fake(Mutex<Vec<HttpRequest>>, u16, &'static str);

    #[async_trait::async_trait]
    impl HttpClient for Fake {
        async fn send(&self, request: HttpRequest) -> Result<HttpResponse, HttpError> {
            self.0.lock().unwrap().push(request);
            Ok(HttpResponse {
                status: self.1,
                headers: vec![],
                body: self.2.as_bytes().to_vec(),
            })
        }
    }

    #[derive(serde::Deserialize, serde::Serialize, PartialEq, Debug)]
    struct Set {
        id: String,
    }

    #[test]
    fn json_token_and_status() {
        let fake = Arc::new(Fake(Mutex::default(), 200, r#"{"id":"animals"}"#));
        let api = Api::new("https://api.example.com/v1/").with_client(fake.clone());
        api.set_token(Some("t0k".into()));
        let s: Set = pollster::block_on(api.post("/sets", &Set { id: "x".into() })).unwrap();
        assert_eq!(s, Set { id: "animals".into() });
        let req = fake.0.lock().unwrap()[0].clone();
        assert_eq!((req.method.as_str(), req.url.as_str()), ("POST", "https://api.example.com/v1/sets"));
        assert!(req.headers.contains(&HttpHeader { name: "Authorization".into(), value: "Bearer t0k".into() }));
        assert_eq!(req.body.unwrap(), br#"{"id":"x"}"#);

        let api = Api::new("https://a").with_client(Arc::new(Fake(Mutex::default(), 401, "no")));
        assert!(matches!(pollster::block_on(api.get::<Set>("me")), Err(HttpError::Status { status: 401, .. })));
        let api = Api::new("https://a").with_client(Arc::new(Fake(Mutex::default(), 200, "<html>")));
        assert!(matches!(pollster::block_on(api.get::<Set>("me")), Err(HttpError::Decode { .. })));
    }
}

/// A response body as JSON; an empty one (204, or a mutation that answers nothing) reads as `null`, so
/// `()` and `serde_json::Value` accept it.
fn decode<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, HttpError> {
    let body: &[u8] = if body.iter().all(u8::is_ascii_whitespace) { b"null" } else { body };
    serde_json::from_slice(body).map_err(|e| HttpError::Decode { detail: e.to_string() })
}

#[cfg(test)]
mod decode_tests {
    use super::decode;

    #[test]
    fn an_empty_body_is_null() {
        assert!(decode::<()>(b"").is_ok());
        assert_eq!(decode::<serde_json::Value>(b" \n").unwrap(), serde_json::Value::Null);
        assert_eq!(decode::<Vec<i32>>(b"[1]").unwrap(), vec![1]);
        assert!(decode::<Vec<i32>>(b"").is_err());
    }
}
