// 다섯 기관의 읽기 전용 시세를 공통 Quote 형식으로 변환한다.
// SPDX-License-Identifier: Apache-2.0
use crate::{
    http::{header, text, Http, Result},
    models::symbol,
    *,
};
use reqwest::{
    header::{HeaderMap, AUTHORIZATION},
    Method,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Kis,
    Nh,
    Kiwoom,
    Binance,
    Bybit,
}
impl Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Kis => "kis",
            Self::Nh => "nh",
            Self::Kiwoom => "kiwoom",
            Self::Binance => "binance",
            Self::Bybit => "bybit",
        }
    }
    pub fn market(self) -> Market {
        match self {
            Self::Binance => Market::BinanceSpot,
            Self::Bybit => Market::BybitSpot,
            _ => Market::Krx,
        }
    }
    fn base(self) -> &'static str {
        match self {
            Self::Kis => "https://openapi.koreainvestment.com:9443",
            Self::Nh => "https://api.nhplug.com:8443",
            Self::Kiwoom => "https://api.kiwoom.com",
            Self::Binance => "https://api.binance.com",
            Self::Bybit => "https://api.bybit.com",
        }
    }
}
/// Server-side, read-only connection. Paper trading uses real-market quotes,
/// not the broker's own simulated account. No provider order endpoints exist here.
pub struct MarketDataConnector {
    provider: Provider,
    http: Http,
    key: String,
    secret: String,
    token: Mutex<Option<(String, u64)>>,
}
impl std::fmt::Debug for MarketDataConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MarketDataConnector")
            .field("provider", &self.provider)
            .finish_non_exhaustive()
    }
}
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn number(value: &Value) -> Result<Option<Decimal>> {
    if value.is_null() || value.as_str() == Some("") {
        return Ok(None);
    }
    let s = match value {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        _ => return Err(Error::new(ErrorKind::InvalidResponse, "invalid_number")),
    };
    Decimal::from_str_exact(&s)
        .map(Some)
        .map_err(|_| Error::new(ErrorKind::InvalidResponse, "invalid_decimal"))
}
fn price(v: &Value) -> Result<Option<Decimal>> {
    let n = number(v)?;
    if n.is_some_and(|d| d < Decimal::ZERO) {
        return Err(Error::new(ErrorKind::InvalidResponse, "negative_price"));
    }
    Ok(n.filter(|d| *d > Decimal::ZERO))
}
fn signed_price(v: &Value) -> Result<Option<Decimal>> {
    Ok(number(v)?.map(|d| d.abs()).filter(|d| *d > Decimal::ZERO))
}
impl MarketDataConnector {
    pub fn new(provider: Provider, key: &str, secret: &str) -> Result<Self> {
        Self::with_endpoint(provider, key, secret, provider.base())
    }
    /// Override for a local contract server or NH's N2 brand. Never pass user input here.
    pub fn with_endpoint(
        provider: Provider,
        key: &str,
        secret: &str,
        endpoint: &str,
    ) -> Result<Self> {
        let parsed = reqwest::Url::parse(endpoint)
            .map_err(|_| Error::new(ErrorKind::Validation, "invalid_endpoint"))?;
        let local = parsed.scheme() == "http"
            && matches!(parsed.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
        if !local
            && endpoint != provider.base()
            && !(provider == Provider::Nh && endpoint == "https://api.n2plug.com:8443")
        {
            return Err(Error::new(
                ErrorKind::Validation,
                "provider_endpoint_mismatch",
            ));
        }
        if matches!(provider, Provider::Kis | Provider::Nh | Provider::Kiwoom)
            && (key.is_empty() || secret.is_empty())
        {
            return Err(Error::new(
                ErrorKind::Validation,
                "missing_provider_credentials",
            ));
        }
        Ok(Self {
            provider,
            http: Http::new(endpoint)?,
            key: key.into(),
            secret: secret.into(),
            token: Mutex::new(None),
        })
    }
    async fn headers(&self) -> Result<HeaderMap> {
        let mut h = HeaderMap::new();
        if matches!(self.provider, Provider::Binance | Provider::Bybit) {
            return Ok(h);
        }
        let mut cached = self.token.lock().await;
        if cached
            .as_ref()
            .is_none_or(|(_, until)| *until <= now_ms() + 60_000)
        {
            let (path, body, query) = match self.provider {
                Provider::Kis => (
                    "/oauth2/tokenP",
                    Some(
                        json!({"grant_type":"client_credentials","appkey":self.key,"appsecret":self.secret}),
                    ),
                    vec![],
                ),
                Provider::Kiwoom => (
                    "/oauth2/token",
                    Some(
                        json!({"grant_type":"client_credentials","appkey":self.key,"secretkey":self.secret}),
                    ),
                    vec![],
                ),
                Provider::Nh => (
                    "/oauth2/token",
                    None,
                    vec![
                        ("grant_type".into(), "client_credentials".into()),
                        ("scope".into(), "oob".into()),
                        ("appkey".into(), self.key.clone()),
                        ("appsecretkey".into(), self.secret.clone()),
                    ],
                ),
                _ => unreachable!(),
            };
            let mut auth_headers = HeaderMap::new();
            if self.provider == Provider::Nh {
                auth_headers.insert("content-type", header("application/x-www-form-urlencoded")?);
            }
            let (v, _) = self
                .http
                .send(Method::POST, path, auth_headers, &query, body, false)
                .await?;
            let token = text(
                &v,
                if self.provider == Provider::Kiwoom {
                    "token"
                } else {
                    "access_token"
                },
            )?
            .to_owned();
            // Kiwoom exposes a KST expiry string. A short cache is conservative;
            // the next request after auth rejection refreshes, never retries the failed call.
            let ttl = v["expires_in"].as_u64().unwrap_or(300).min(86400);
            *cached = Some((token, now_ms() + ttl * 1000));
        }
        h.insert(
            AUTHORIZATION,
            header(&format!("Bearer {}", cached.as_ref().unwrap().0))?,
        );
        if self.provider == Provider::Kis {
            h.insert("appkey", header(&self.key)?);
            h.insert("appsecret", header(&self.secret)?);
            h.insert("custtype", header("P")?);
        }
        Ok(h)
    }
    pub async fn quote(&self, instrument: &str) -> Result<Quote> {
        let venue = self.provider.market();
        symbol(venue, instrument)?;
        let mut h = self.headers().await?;
        let (method, path, query, body) = match self.provider {
            Provider::Kis => {
                h.insert("tr_id", header("FHKST01010200")?);
                (
                    Method::GET,
                    "/uapi/domestic-stock/v1/quotations/inquire-asking-price-exp-ccn",
                    vec![
                        ("FID_COND_MRKT_DIV_CODE".into(), "J".into()),
                        ("FID_INPUT_ISCD".into(), instrument.into()),
                    ],
                    None,
                )
            }
            Provider::Nh => (
                Method::POST,
                "/krstock/quote/v1/currentPrice",
                vec![],
                Some(json!({"Input_0":{"market_cd":"KRX","iem_cd":instrument}})),
            ),
            Provider::Kiwoom => {
                h.insert("api-id", header("ka10004")?);
                (
                    Method::POST,
                    "/api/dostk/mrkcond",
                    vec![],
                    Some(json!({"stk_cd":instrument})),
                )
            }
            Provider::Binance => (
                Method::GET,
                "/api/v3/ticker/bookTicker",
                vec![("symbol".into(), instrument.into())],
                None,
            ),
            Provider::Bybit => (
                Method::GET,
                "/v5/market/tickers",
                vec![
                    ("category".into(), "spot".into()),
                    ("symbol".into(), instrument.into()),
                ],
                None,
            ),
        };
        let response = self.http.send(method, path, h, &query, body, false).await;
        let (v, _) = match response {
            Err(e) => {
                if e.kind == ErrorKind::Authentication {
                    *self.token.lock().await = None;
                }
                return Err(e);
            }
            Ok(r) => r,
        };
        let code_ok = match self.provider {
            Provider::Kis => v["rt_cd"] == "0",
            Provider::Kiwoom => v["return_code"] == 0,
            Provider::Bybit => v["retCode"] == 0,
            Provider::Nh | Provider::Binance => true,
        };
        if !code_ok {
            return Err(Error::new(ErrorKind::Rejected, "provider_query_rejected"));
        }
        let row = match self.provider {
            Provider::Kis => &v["output1"],
            Provider::Nh => &v["Output_0"],
            Provider::Bybit => v.pointer("/result/list/0").unwrap_or(&Value::Null),
            _ => &v,
        };
        let returned = match self.provider {
            Provider::Nh => Some(text(row, "iem_cd")?),
            Provider::Binance | Provider::Bybit => Some(text(row, "symbol")?),
            _ => None,
        };
        if returned.is_some_and(|s| s != instrument) {
            return Err(Error::new(
                ErrorKind::InvalidResponse,
                "provider_symbol_mismatch",
            ));
        }
        let (last, bid, ask, bq, aq) = match self.provider {
            Provider::Kis => (
                None,
                price(&row["bidp1"])?,
                price(&row["askp1"])?,
                number(&row["bidp_rsqn1"])?,
                number(&row["askp_rsqn1"])?,
            ),
            Provider::Kiwoom => (
                None,
                signed_price(&row["buy_fpr_bid"])?,
                signed_price(&row["sel_fpr_bid"])?,
                number(&row["buy_fpr_req"])?,
                number(&row["sel_fpr_req"])?,
            ),
            Provider::Nh => (
                price(&row["stck_prpr"])?,
                price(&row["bidp1"])?,
                price(&row["askp1"])?,
                number(&row["bidp_rsqn1"])?,
                number(&row["askp_rsqn1"])?,
            ),
            Provider::Binance => (
                None,
                price(&row["bidPrice"])?,
                price(&row["askPrice"])?,
                number(&row["bidQty"])?,
                number(&row["askQty"])?,
            ),
            Provider::Bybit => (
                price(&row["lastPrice"])?,
                price(&row["bid1Price"])?,
                price(&row["ask1Price"])?,
                number(&row["bid1Size"])?,
                number(&row["ask1Size"])?,
            ),
        };
        if bid.is_none()
            || ask.is_none()
            || bq.is_none()
            || aq.is_none()
            || bid.zip(ask).is_some_and(|(b, a)| b > a)
            || bq.is_some_and(|n| n < Decimal::ZERO)
            || aq.is_some_and(|n| n < Decimal::ZERO)
        {
            return Err(Error::new(ErrorKind::InvalidResponse, "invalid_quote"));
        }
        Ok(Quote {
            source: self.provider.as_str().into(),
            venue,
            symbol: instrument.into(),
            last,
            bid,
            ask,
            bid_quantity: bq,
            ask_quantity: aq,
            source_time_ms: None,
            received_at_ms: now_ms(),
            status: "snapshot".into(),
            delay_seconds: 0,
        })
    }
}
