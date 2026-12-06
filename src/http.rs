// 비밀을 출력하지 않고 HTTP 실패와 주문 결과 불확실성을 구분한다.
// SPDX-License-Identifier: Apache-2.0
use reqwest::{header::HeaderMap, Method, Url};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Validation,
    Authentication,
    RateLimited,
    Rejected,
    NotFound,
    Unavailable,
    UnknownOutcome,
    InvalidResponse,
}

#[derive(Debug, thiserror::Error)]
#[error("{kind:?}: {code}")]
pub struct Error {
    pub kind: ErrorKind,
    pub code: String,
    pub retry_after_seconds: Option<u64>,
}
impl Error {
    pub(crate) fn new(kind: ErrorKind, code: &str) -> Self {
        Self {
            kind,
            code: code.into(),
            retry_after_seconds: None,
        }
    }
}
pub(crate) type Result<T> = std::result::Result<T, Error>;

#[derive(Clone)]
pub(crate) struct Http {
    client: reqwest::Client,
    base: Url,
}
impl Http {
    pub fn new(base: &str) -> Result<Self> {
        let base =
            Url::parse(base).map_err(|_| Error::new(ErrorKind::Validation, "invalid_base_url"))?;
        let local = matches!(base.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        if (base.scheme() != "https" && !(base.scheme() == "http" && local))
            || base.host_str().is_none()
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
            || base.path() != "/"
        {
            return Err(Error::new(ErrorKind::Validation, "https_origin_required"));
        }
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .timeout(Duration::from_secs(10))
            .connect_timeout(Duration::from_secs(5))
            .user_agent("weltiq-connectors-rust/0.1.0-alpha.1")
            .build()
            .map_err(|_| Error::new(ErrorKind::Unavailable, "http_client_initialization"))?;
        Ok(Self { client, base })
    }

    pub async fn send(
        &self,
        method: Method,
        path: &str,
        headers: HeaderMap,
        query: &[(String, String)],
        body: Option<Value>,
        write: bool,
    ) -> Result<(Value, HeaderMap)> {
        let url = self
            .base
            .join(path)
            .map_err(|_| Error::new(ErrorKind::Validation, "invalid_path"))?;
        let mut request = self
            .client
            .request(method, url)
            .headers(headers)
            .query(query);
        if let Some(body) = body {
            request = request.json(&body);
        }
        let failure = || {
            Error::new(
                if write {
                    ErrorKind::UnknownOutcome
                } else {
                    ErrorKind::Unavailable
                },
                "request_failed",
            )
        };
        let response = request.send().await.map_err(|_| failure())?;
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        if status == 429 || status == 418 {
            let mut e = Error::new(ErrorKind::RateLimited, "rate_limited");
            e.retry_after_seconds = headers
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse().ok());
            return Err(e);
        }
        if status == 401 || status == 403 {
            return Err(Error::new(
                ErrorKind::Authentication,
                "authentication_or_permission",
            ));
        }
        if status >= 500 || (300..400).contains(&status) {
            return Err(failure());
        }
        let mut bytes = Vec::new();
        let mut response = response;
        while let Some(chunk) = response.chunk().await.map_err(|_| failure())? {
            if bytes.len() + chunk.len() > 4 * 1024 * 1024 {
                return Err(failure());
            }
            bytes.extend_from_slice(&chunk);
        }
        let data: Value = serde_json::from_slice(&bytes).map_err(|_| {
            Error::new(
                if write {
                    ErrorKind::UnknownOutcome
                } else {
                    ErrorKind::InvalidResponse
                },
                "invalid_json",
            )
        })?;
        if status >= 400 {
            // Only a bounded machine code is retained; response messages can contain credentials.
            let code = data
                .pointer("/detail/code")
                .and_then(Value::as_str)
                .filter(|s| {
                    s.len() <= 80 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                })
                .unwrap_or("request_rejected");
            return Err(Error::new(
                if status == 404 {
                    ErrorKind::NotFound
                } else {
                    ErrorKind::Rejected
                },
                code,
            ));
        }
        Ok((data, headers))
    }
}

pub(crate) fn header(value: &str) -> Result<reqwest::header::HeaderValue> {
    let mut h = reqwest::header::HeaderValue::from_str(value)
        .map_err(|_| Error::new(ErrorKind::Validation, "invalid_credential"))?;
    h.set_sensitive(true);
    Ok(h)
}
pub(crate) fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| Error::new(ErrorKind::InvalidResponse, "missing_field"))
}
