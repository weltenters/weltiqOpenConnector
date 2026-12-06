// 계좌·주문·시세의 기관 독립 자료형과 입력 검증을 정의한다.
// SPDX-License-Identifier: Apache-2.0
use crate::{Error, ErrorKind};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Market {
    #[serde(rename = "krx")]
    Krx,
    #[serde(rename = "us-equity")]
    UsEquity,
    #[serde(rename = "cme")]
    Cme,
    #[serde(rename = "binance-spot")]
    BinanceSpot,
    #[serde(rename = "bybit-spot")]
    BybitSpot,
}
impl Market {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Krx => "krx",
            Self::UsEquity => "us-equity",
            Self::Cme => "cme",
            Self::BinanceSpot => "binance-spot",
            Self::BybitSpot => "bybit-spot",
        }
    }
    pub fn currency(self) -> &'static str {
        match self {
            Self::Krx => "KRW",
            Self::UsEquity | Self::Cme => "USD",
            _ => "USDT",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaperAccount {
    pub account_id: String,
    pub venue: Market,
    pub base_ccy: String,
    pub created: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Balance {
    pub currency: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub total: Decimal,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub available: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub equity: Option<Decimal>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub venue: String,
    pub symbol: String,
    pub currency: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub entry_price: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub unrealized_pnl: Option<Decimal>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSnapshot {
    pub account_id: String,
    pub venue: Market,
    pub balance_basis: String,
    pub balances: Vec<Balance>,
    pub positions: Vec<Position>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderRequest {
    pub account_id: String,
    pub venue: Market,
    pub symbol: String,
    pub side: Side,
    pub client_order_id: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub limit_price: Option<Decimal>,
    pub thesis: Value,
    pub invalidation: Value,
    pub client_ts: String,
}
impl OrderRequest {
    pub(crate) fn validate(&self) -> Result<(), Error> {
        identifier(&self.account_id)?;
        identifier(&self.client_order_id)?;
        symbol(self.venue, &self.symbol)?;
        if self.quantity <= Decimal::ZERO
            || self.limit_price.is_some_and(|x| x <= Decimal::ZERO)
            || (matches!(self.venue, Market::Krx | Market::Cme)
                && self.quantity.fract() != Decimal::ZERO)
            || !self.thesis.is_object()
            || self.thesis.as_object().is_none_or(|x| x.is_empty())
            || !self.invalidation.is_object()
            || self.client_ts.is_empty()
        {
            return Err(Error::new(ErrorKind::Validation, "invalid_order"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Submission {
    pub command_id: String,
    pub queue_id: String,
    pub status: String,
    pub target: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub order_id: String,
    pub client_order_id: String,
    pub symbol: String,
    pub side: Side,
    pub status: OrderStatus,
    #[serde(with = "rust_decimal::serde::str")]
    pub quantity: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub filled_quantity: Decimal,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub price: Option<Decimal>,
    pub routing: Routing,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    Queued,
    Accepted,
    Open,
    Partial,
    Filled,
    Canceled,
    Expired,
    Rejected,
    Unknown,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Routing {
    pub account_id: Option<String>,
    pub venue: Market,
    pub paper_readonly: bool,
    pub execution_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Quote {
    pub source: String,
    pub venue: Market,
    pub symbol: String,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub last: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub bid: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub ask: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub bid_quantity: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub ask_quantity: Option<Decimal>,
    pub source_time_ms: Option<u64>,
    pub received_at_ms: u64,
    pub status: String,
    pub delay_seconds: u64,
}
pub(crate) fn identifier(s: &str) -> Result<(), Error> {
    if matches!(s, "." | "..")
        || s.is_empty()
        || s.len() > 128
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_:-.".contains(&b))
    {
        Err(Error::new(ErrorKind::Validation, "invalid_identifier"))
    } else {
        Ok(())
    }
}
pub(crate) fn symbol(market: Market, s: &str) -> Result<(), Error> {
    let ok = match market {
        Market::Krx => s.len() == 6 && s.bytes().all(|b| b.is_ascii_digit()),
        Market::UsEquity => {
            !s.is_empty()
                && s.len() <= 16
                && s.bytes()
                    .all(|b| b.is_ascii_uppercase() || b".-".contains(&b))
        }
        Market::Cme => {
            s.len() >= 3
                && s.len() <= 24
                && s.bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        }
        _ => {
            s.len() > 4
                && s.len() <= 32
                && s.ends_with("USDT")
                && s.bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        }
    };
    if ok {
        Ok(())
    } else {
        Err(Error::new(ErrorKind::Validation, "invalid_symbol"))
    }
}
