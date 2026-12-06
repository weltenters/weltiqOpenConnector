# WELTiQ Open Connectors — Rust

One interface to WELTiQ paper trading, with market-data adapters behind the server.

**Version 0.1.0-alpha.1 · Apache-2.0 · GitHub source prerelease.**

[Website](https://weltiq-open-connectors.unolee535140.chatgpt.site) ·
[Release](https://github.com/weltenters/weltiqOpenConnector/releases/tag/v0.1.0-alpha.1) ·
[Specification](docs/rust-sdk-2026-12-06-v1.1.md) · [한국어](README.ko.md)

This alpha is distributed through GitHub, not crates.io. The production WELTiQ
connector API rollout and provider credential certification are separate from this
source release. Use the paper example only with a compatible, provisioned server.

Your program uses one WELTiQ API key. The private WELTiQ service owns paper accounts,
normalizes provider quotes, applies its existing approval rules, and records simulated
orders in its existing ledger. Broker credentials stay on the server.

```rust
use weltiq_connectors::{Client, Market};
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
let client = Client::new(
    &std::env::var("WELTIQ_BASE_URL")?,
    &std::env::var("WELTIQ_API_KEY")?,
)?;
let account = client.create_account(Market::BinanceSpot).await?;
let balance = client.account(&account).await?;
let quote = client.quote(Market::BinanceSpot, "BTCUSDT").await?;
println!("Account: {account:?}\nBalance: {balance:?}\nQuote: {quote:?}");
Ok(())
}
```

## Install and try

Pin the release in your application's `Cargo.toml`:

```toml
[dependencies]
weltiq-connectors = { git = "https://github.com/weltenters/weltiqOpenConnector", tag = "v0.1.0-alpha.1" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

To build and run the credential-free HTTP contract tests:

```sh
git clone --branch v0.1.0-alpha.1 --depth 1 https://github.com/weltenters/weltiqOpenConnector.git
cd weltiqOpenConnector
cargo test --locked
```

Read public Binance market-data snapshots without a WELTiQ account or API key:

```sh
cargo run --locked --bin weltiq-market-data -- binance BTCUSDT
```

Press Ctrl-C to stop polling. Provider availability and network restrictions apply.
This operator-facing feed example only reads quotes; the unified paper account API
is demonstrated separately by `cargo run --locked --example paper_cycle`.
The paper example reads
`WELTIQ_BASE_URL`, `WELTIQ_API_KEY` and optional `WELTIQ_MARKET`.
Without `WELTIQ_ORDER_JSON` it only ensures and reads an account. With that variable,
it places a simulated order, verifies idempotency with the same request, and requests
cancellation. The server must have enabled this API and granted `read-data` and
`operate-sim`; order approval envelopes and market entitlements still apply.

## Markets and providers

| WELTiQ market | Provider | Implementation |
|---|---|---|
| `krx` | Korea Investment & Securities (KIS) | Rust REST BBO |
| `krx` | NH Investment & Securities (NH PLUG) | Rust REST BBO |
| `krx` | Kiwoom Securities | Rust REST BBO |
| `binance-spot` | Binance | Rust REST BBO, USDT pairs |
| `bybit-spot` | Bybit | Rust REST BBO, USDT pairs |
| `us-equity` | Interactive Brokers | Private server bridge using existing IBKR OAuth session |
| `cme` | AMP Futures via Rithmic | Private server bridge using Rithmic ticker plant |

All seven use the same Rust account/order interface. IBKR and Rithmic authentication
and sessions remain private integrations; this crate does not contain their wire
clients. Provider fixtures and local server integration are tested. Live credential,
entitlement and conformance validation are separate release requirements.

`MarketDataConnector` is for the server operator. `weltiq-market-data <provider>
<symbol>...` emits normalized JSON lines. Domestic adapters read `WELTIQ_FEED_KEY`
and `WELTIQ_FEED_SECRET`; Binance and Bybit public quotes do not need keys.
It only reads market data and has no provider order or withdrawal methods.

## Contract

- `create_account` ensures the active paper account for a settlement currency. It
  reuses an existing account, preserves balances and obeys server account limits.
  KRW, USD and USDT are never silently converted. A new account starts empty; the
  existing server allocates paper capital to execution sleeves when provisioned.
- `account` reports `paper_allocated_cash`. `available` and `equity` are nullable;
  unknown values are not represented as zero.
- Amounts use decimal strings on the wire and `rust_decimal::Decimal` in Rust.
- `place_order` requires an account ID, stable `client_order_id`, thesis,
  invalidation condition and UTC `client_ts`. The execution target is always `paper`.
- Accepted means durably queued. Query `order` for execution state.
- No automatic request retries. A transport failure after a write is
  `UnknownOutcome`; reconcile the same client order ID before any new submission.
  Reusing an ID with changed data is rejected by the server.
- Cancellation acknowledgement is not proof of terminal cancellation; query the
  order afterwards. Orders created by managed strategies are read-only here.
- `quote.status`, `delay_seconds` and observation time remain visible. REST polls
  do not pretend to be exchange trade events. No bars are synthesized from BBO.
- HTTPS is required, except literal loopback for local tests. Redirects are disabled.
  Credentials and raw provider response messages are omitted from errors and Debug.

## License and boundaries

The code in this release is licensed under **Apache-2.0**, matching the existing
SDK source license. See `LICENSE`. No WELTiQ strategy, backtester, matching engine,
account database, private session integration or commercial server source is included.
The software license does not grant exchange market-data redistribution rights or
rights to WELTiQ/provider trademarks. Provider access and data agreements still apply.


## Feedback and maintenance

WELTiQ / Weltenters maintains this project. Use
[Issues](https://github.com/weltenters/weltiqOpenConnector/issues) for reproducible
SDK problems and [Discussions](https://github.com/weltenters/weltiqOpenConnector/discussions)
for questions and connector requests. See [CONTRIBUTING.md](CONTRIBUTING.md) and
[SECURITY.md](SECURITY.md). External source pull requests are not accepted at this stage.
