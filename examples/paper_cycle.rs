// 동일한 SDK로 계좌를 조회하고 명시적으로 전달한 모의주문을 접수·취소한다.
// SPDX-License-Identifier: Apache-2.0
use std::env;
use weltiq_connectors::{Client, Market, OrderRequest};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(&env::var("WELTIQ_BASE_URL")?, &env::var("WELTIQ_API_KEY")?)?;
    let market: Market = serde_json::from_value(serde_json::Value::String(
        env::var("WELTIQ_MARKET").unwrap_or("binance-spot".into()),
    ))?;
    let account = client.create_account(market).await?;
    let snapshot = client.account(&account).await?;
    println!("{}", serde_json::to_string(&snapshot)?);
    if let Ok(body) = env::var("WELTIQ_ORDER_JSON") {
        let mut request: OrderRequest = serde_json::from_str(&body)?;
        request.account_id = account.account_id;
        request.venue = market;
        let submission = client.place_order(&request).await?;
        let duplicate = client.place_order(&request).await?;
        assert_eq!(submission.command_id, duplicate.command_id);
        println!("{}", serde_json::to_string(&submission)?);
        client
            .cancel_order(market, &request.symbol, &submission.queue_id)
            .await?;
        println!(
            "{}",
            serde_json::to_string(
                &client
                    .order(market, &request.symbol, &submission.queue_id)
                    .await?
            )?
        );
    }
    Ok(())
}
