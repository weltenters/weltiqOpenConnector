// 합성 HTTP로 기관별 변환과 모의주문의 경계를 검증한다.
// SPDX-License-Identifier: Apache-2.0
use serde_json::{json, Value};
use weltiq_connectors::{
    market_data::{MarketDataConnector, Provider},
    *,
};
use wiremock::{
    matchers::{body_partial_json, header, method, path, query_param},
    Mock, MockServer, ResponseTemplate,
};

async fn stub(server: &MockServer, verb: &str, p: &str, body: Value) {
    Mock::given(method(verb))
        .and(path(p))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}
#[tokio::test]
async fn five_provider_quotes_preserve_symbols_decimals_and_auth_cache() {
    let cases = [
        (
            Provider::Kis,
            "GET",
            "/uapi/domestic-stock/v1/quotations/inquire-asking-price-exp-ccn",
            json!({"rt_cd":"0","output1":{"bidp1":"99","askp1":"101","bidp_rsqn1":"7","askp_rsqn1":"8"}}),
        ),
        (
            Provider::Nh,
            "POST",
            "/krstock/quote/v1/currentPrice",
            json!({"Output_0":{"iem_cd":"005930","stck_prpr":"100","bidp1":"99","askp1":"101","bidp_rsqn1":"7","askp_rsqn1":"8"}}),
        ),
        (
            Provider::Kiwoom,
            "POST",
            "/api/dostk/mrkcond",
            json!({"return_code":0,"buy_fpr_bid":"-99","sel_fpr_bid":"+101","buy_fpr_req":"7","sel_fpr_req":"8"}),
        ),
        (
            Provider::Binance,
            "GET",
            "/api/v3/ticker/bookTicker",
            json!({"symbol":"ADAUSDT","bidPrice":"0.123456789123456789","askPrice":"0.2","bidQty":"7","askQty":"8"}),
        ),
        (
            Provider::Bybit,
            "GET",
            "/v5/market/tickers",
            json!({"retCode":0,"result":{"list":[{"symbol":"ADAUSDT","lastPrice":"0.15","bid1Price":"0.123456789123456789","ask1Price":"0.2","bid1Size":"7","ask1Size":"8"}]}}),
        ),
    ];
    for (provider, verb, p, response) in cases {
        let server = MockServer::start().await;
        let domestic = provider.market() == Market::Krx;
        let auth_path = if provider == Provider::Kis {
            "/oauth2/tokenP"
        } else {
            "/oauth2/token"
        };
        if domestic {
            let mut auth = Mock::given(method("POST")).and(path(auth_path));
            auth = match provider {
                Provider::Nh => auth
                    .and(query_param("appkey", "key"))
                    .and(query_param("appsecretkey", "secret"))
                    .and(query_param("scope", "oob")),
                Provider::Kis => auth.and(body_partial_json(
                    json!({"appkey":"key","appsecret":"secret"}),
                )),
                _ => auth.and(body_partial_json(
                    json!({"appkey":"key","secretkey":"secret"}),
                )),
            };
            auth.respond_with(ResponseTemplate::new(200).set_body_json(
                json!({"access_token":"test-token","token":"test-token","expires_in":86400}),
            ))
            .expect(1)
            .mount(&server)
            .await;
        }
        let mut quote = Mock::given(method(verb)).and(path(p));
        if domestic {
            quote = quote.and(header("authorization", "Bearer test-token"));
        }
        quote = match provider {
            Provider::Kis => quote
                .and(header("tr_id", "FHKST01010200"))
                .and(query_param("FID_INPUT_ISCD", "005930")),
            Provider::Nh => quote.and(body_partial_json(
                json!({"Input_0":{"market_cd":"KRX","iem_cd":"005930"}}),
            )),
            Provider::Kiwoom => quote
                .and(header("api-id", "ka10004"))
                .and(body_partial_json(json!({"stk_cd":"005930"}))),
            Provider::Bybit => quote
                .and(query_param("category", "spot"))
                .and(query_param("symbol", "ADAUSDT")),
            _ => quote.and(query_param("symbol", "ADAUSDT")),
        };
        quote
            .respond_with(ResponseTemplate::new(200).set_body_json(response))
            .expect(2)
            .mount(&server)
            .await;
        let c =
            MarketDataConnector::with_endpoint(provider, "key", "secret", &server.uri()).unwrap();
        for _ in 0..2 {
            let q = c
                .quote(if domestic { "005930" } else { "ADAUSDT" })
                .await
                .unwrap();
            assert_eq!(
                q.bid.unwrap().to_string(),
                if domestic {
                    "99"
                } else {
                    "0.123456789123456789"
                }
            );
            assert_eq!(q.ask_quantity.unwrap(), Decimal::from(8));
            assert_eq!(q.source_time_ms, None);
        }
        server.verify().await;
    }
}
fn request() -> OrderRequest {
    OrderRequest {
        account_id: "acc_test".into(),
        venue: Market::BinanceSpot,
        symbol: "BTCUSDT".into(),
        side: Side::Buy,
        client_order_id: "stable-1".into(),
        quantity: Decimal::new(1, 3),
        limit_price: Some(Decimal::from(100)),
        thesis: json!({"why":"test hypothesis"}),
        invalidation: json!({"px_below":"80"}),
        client_ts: "2026-12-06T00:00:00Z".into(),
    }
}
#[tokio::test]
async fn unified_account_order_and_cancel_contract() {
    let s = MockServer::start().await;
    Mock::given(method("POST")).and(path("/v1/connector/paper/accounts")).and(body_partial_json(json!({"venue":"binance-spot"}))).and(header("authorization","Bearer test-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"account_id":"acc_test","venue":"binance-spot","base_ccy":"USDT","created":true}))).mount(&s).await;
    stub(&s,"GET","/v1/connector/paper/account",json!({"account_id":"acc_test","venue":"binance-spot","balance_basis":"paper_allocated_cash","balances":[{"currency":"USDT","total":"100.123456789123456789","available":null,"equity":null}],"positions":[]})).await;
    Mock::given(method("POST")).and(path("/v1/orders/oneoff")).and(body_partial_json(json!({"account_id":"acc_test","target":"paper","qty":"0.001","price":"100","client_order_id":"stable-1"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"queue_id":"dq_1","command_id":"cmd_1","target":"paper","status":"accepted"}))).expect(1).mount(&s).await;
    stub(&s,"GET","/v1/connector/paper/orders/dq_1",json!({"order_id":"dq_1","client_order_id":"stable-1","symbol":"BTCUSDT","side":"buy","status":"queued","quantity":"0.001","filled_quantity":"0","price":"100","routing":{"account_id":"acc_test","venue":"binance-spot","paper_readonly":false,"execution_id":"dq_1"}})).await;
    stub(
        &s,
        "POST",
        "/v1/orders/oneoff/dq_1/cancel",
        json!({"status":"canceled"}),
    )
    .await;
    let c = Client::new(&s.uri(), "test-key").unwrap();
    let a = c.create_account(Market::BinanceSpot).await.unwrap();
    assert_eq!(
        c.account(&a).await.unwrap().balances[0].total.to_string(),
        "100.123456789123456789"
    );
    let submit = c.place_order(&request()).await.unwrap();
    assert_eq!(
        c.cancel_order(Market::BinanceSpot, "BTCUSDT", &submit.queue_id)
            .await
            .unwrap()["status"],
        "canceled"
    );
    s.verify().await;
}
#[tokio::test]
async fn writes_never_retry_or_follow_redirects_and_debug_redacts_keys() {
    for status in [503, 307] {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/orders/oneoff"))
            .respond_with(
                ResponseTemplate::new(status)
                    .insert_header("Location", "https://example.com/secret"),
            )
            .expect(1)
            .mount(&s)
            .await;
        let c = Client::new(&s.uri(), "secret-key").unwrap();
        assert_eq!(
            c.place_order(&request()).await.unwrap_err().kind,
            ErrorKind::UnknownOutcome
        );
        assert!(!format!("{c:?}").contains("secret-key"));
        s.verify().await;
    }
}
#[tokio::test]
async fn invalid_scope_prices_and_rate_limits_fail_explicitly() {
    let s = MockServer::start().await;
    let c = MarketDataConnector::with_endpoint(Provider::Binance, "", "", &s.uri()).unwrap();
    stub(
        &s,
        "GET",
        "/api/v3/ticker/bookTicker",
        json!({"symbol":"BTCUSDT","bidPrice":"-1","askPrice":"2","bidQty":"1","askQty":"1"}),
    )
    .await;
    assert_eq!(
        c.quote("BTCUSDT").await.unwrap_err().kind,
        ErrorKind::InvalidResponse
    );
    assert_eq!(
        c.quote("BTC/USDT").await.unwrap_err().kind,
        ErrorKind::Validation
    );
    s.reset().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "7"))
        .expect(1)
        .mount(&s)
        .await;
    assert_eq!(
        c.quote("BTCUSDT").await.unwrap_err().retry_after_seconds,
        Some(7)
    );
    assert!(Client::new("http://example.com", "key").is_err());
    assert!(Client::new("https://user:password@example.com", "key").is_err());
    assert!(MarketDataConnector::with_endpoint(
        Provider::Kis,
        "key",
        "secret",
        "https://example.com"
    )
    .is_err());
}
