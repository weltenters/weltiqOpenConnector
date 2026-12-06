// 모든 기관 시장에 동일한 WELTiQ 모의계좌·주문 API를 호출한다.
// SPDX-License-Identifier: Apache-2.0
use crate::{
    http::{header, Http, Result},
    models::{identifier, symbol},
    *,
};
use reqwest::{
    header::{HeaderMap, AUTHORIZATION},
    Method,
};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

#[derive(Clone)]
pub struct Client {
    http: Http,
    authorization: reqwest::header::HeaderValue,
}
impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Client { credentials: [REDACTED] }")
    }
}
impl Client {
    pub fn new(base_url: &str, api_key: &str) -> Result<Self> {
        if api_key.trim().is_empty() {
            return Err(Error::new(ErrorKind::Validation, "missing_api_key"));
        }
        Ok(Self {
            http: Http::new(base_url)?,
            authorization: header(&format!("Bearer {api_key}"))?,
        })
    }
    async fn call<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        query: Vec<(String, String)>,
        body: Option<Value>,
        write: bool,
    ) -> Result<T> {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, self.authorization.clone());
        let (data, _) = self
            .http
            .send(method, path, headers, &query, body, write)
            .await?;
        serde_json::from_value(data).map_err(|_| {
            Error::new(
                if write {
                    ErrorKind::UnknownOutcome
                } else {
                    ErrorKind::InvalidResponse
                },
                "invalid_response_schema",
            )
        })
    }
    /// Ensure one active WELTiQ-owned account for the market's settlement currency.
    /// Repeating this request returns that account; it never resets or funds it.
    pub async fn create_account(&self, market: Market) -> Result<PaperAccount> {
        let a: PaperAccount = self
            .call(
                Method::POST,
                "/v1/connector/paper/accounts",
                vec![],
                Some(json!({"venue":market})),
                true,
            )
            .await?;
        if a.venue != market
            || a.base_ccy != market.currency()
            || identifier(&a.account_id).is_err()
        {
            return Err(Error::new(
                ErrorKind::UnknownOutcome,
                "account_scope_mismatch",
            ));
        }
        Ok(a)
    }
    pub async fn account(&self, account: &PaperAccount) -> Result<AccountSnapshot> {
        identifier(&account.account_id)?;
        let a: AccountSnapshot = self
            .call(
                Method::GET,
                "/v1/connector/paper/account",
                vec![
                    ("venue".into(), account.venue.as_str().into()),
                    ("account_id".into(), account.account_id.clone()),
                ],
                None,
                false,
            )
            .await?;
        if a.account_id != account.account_id
            || a.venue != account.venue
            || a.balance_basis != "paper_allocated_cash"
        {
            return Err(Error::new(
                ErrorKind::InvalidResponse,
                "account_scope_mismatch",
            ));
        }
        Ok(a)
    }
    pub async fn quote(&self, market: Market, instrument: &str) -> Result<Quote> {
        symbol(market, instrument)?;
        let q: Quote = self
            .call(
                Method::GET,
                "/v1/connector/paper/quote",
                vec![
                    ("venue".into(), market.as_str().into()),
                    ("symbol".into(), instrument.into()),
                ],
                None,
                false,
            )
            .await?;
        if q.venue != market || q.symbol != instrument {
            return Err(Error::new(
                ErrorKind::InvalidResponse,
                "quote_scope_mismatch",
            ));
        }
        Ok(q)
    }
    pub async fn place_order(&self, request: &OrderRequest) -> Result<Submission> {
        request.validate()?;
        let body = json!({"venue":request.venue,"account_id":request.account_id,"symbol":request.symbol,
            "side":request.side,"type":if request.limit_price.is_some(){"limit"}else{"market"},
            "qty":request.quantity.to_string(),"price":request.limit_price.map(|p|p.to_string()),
            "client_order_id":request.client_order_id,"client_ts":request.client_ts,
            "thesis":request.thesis,"invalidation":request.invalidation,"target":"paper"});
        let s: Submission = self
            .call(Method::POST, "/v1/orders/oneoff", vec![], Some(body), true)
            .await?;
        if s.target != "paper"
            || s.status != "accepted"
            || identifier(&s.queue_id).is_err()
            || identifier(&s.command_id).is_err()
        {
            return Err(Error::new(
                ErrorKind::UnknownOutcome,
                "submission_scope_mismatch",
            ));
        }
        Ok(s)
    }
    pub async fn order(&self, market: Market, instrument: &str, order_id: &str) -> Result<Order> {
        identifier(order_id)?;
        symbol(market, instrument)?;
        let order: Order = self
            .call(
                Method::GET,
                &format!("/v1/connector/paper/orders/{order_id}"),
                vec![
                    ("venue".into(), market.as_str().into()),
                    ("symbol".into(), instrument.into()),
                ],
                None,
                false,
            )
            .await?;
        if order.order_id != order_id
            || order.symbol != instrument
            || order.routing.venue != market
            || order.quantity <= Decimal::ZERO
            || order.filled_quantity < Decimal::ZERO
            || order.filled_quantity > order.quantity
            || (matches!(order.status, OrderStatus::Filled)
                && order.quantity != order.filled_quantity)
        {
            return Err(Error::new(
                ErrorKind::InvalidResponse,
                "order_scope_or_quantity_mismatch",
            ));
        }
        Ok(order)
    }
    /// A cancellation acknowledgement is not a terminal order state. Read `order` afterwards.
    pub async fn cancel_order(
        &self,
        market: Market,
        instrument: &str,
        order_id: &str,
    ) -> Result<Value> {
        let order = self.order(market, instrument, order_id).await?;
        if order.routing.paper_readonly || order.routing.execution_id.as_deref() != Some(order_id) {
            return Err(Error::new(
                ErrorKind::Validation,
                "order_not_cancelable_by_sdk",
            ));
        }
        self.call(
            Method::POST,
            &format!("/v1/orders/oneoff/{order_id}/cancel"),
            vec![],
            None,
            true,
        )
        .await
    }
}
