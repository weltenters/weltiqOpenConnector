// 서버가 요청한 종목의 정규화 시세를 표준 출력으로 스트리밍한다.
// SPDX-License-Identifier: Apache-2.0
use std::{env, time::Duration};
use weltiq_connectors::market_data::{MarketDataConnector, Provider};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let provider: Provider = serde_json::from_value(serde_json::Value::String(
        args.next()
            .ok_or("usage: weltiq-market-data <provider> <symbol>...")?,
    ))?;
    let symbols: Vec<String> = args.collect();
    if symbols.is_empty() {
        return Err("at least one symbol is required".into());
    }
    let connector = MarketDataConnector::new(
        provider,
        &env::var("WELTIQ_FEED_KEY").unwrap_or_default(),
        &env::var("WELTIQ_FEED_SECRET").unwrap_or_default(),
    )?;
    loop {
        for symbol in &symbols {
            match connector.quote(symbol).await {
                Ok(quote) => println!("{}", serde_json::to_string(&quote)?),
                Err(e) => eprintln!("quote unavailable: {}", e),
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}
