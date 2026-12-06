# WELTiQ Open Connectors — Rust.

**0.1.0-alpha.1 · Apache-2.0 · GitHub 소스 알파 릴리스.**

상세 계약과 예제는 [영문 README](README.md)와
[Rust 명세서](docs/rust-sdk-2026-12-06-v1.1.md)를 참고해 주세요.

개발자는 하나의 WELTiQ API 키로 모의계좌 생성·잔고·시세·모의 주문·조회·취소를
호출합니다. 기관별 인증과 시세 변환, 계좌 원장과 체결은 서버에서 처리합니다.

한국투자증권·NH투자증권·키움증권·Binance·Bybit의 Rust 시세 어댑터를 포함합니다.
IBKR과 AMP Futures/Rithmic은 비공개 서버 세션을 통해 연결하며, 이 저장소에는
해당 프로토콜 클라이언트나 모의 체결·전략·백테스트 엔진을 포함하지 않습니다.

```toml
[dependencies]
weltiq-connectors = { git = "https://github.com/weltenters/weltiqOpenConnector", tag = "v0.1.0-alpha.1" }
```

```sh
git clone --branch v0.1.0-alpha.1 --depth 1 https://github.com/weltenters/weltiqOpenConnector.git
cd weltiqOpenConnector
cargo test --locked
cargo run --locked --bin weltiq-market-data -- binance BTCUSDT
```

시세 예제는 키 없이 공개 Binance 시세를 조회하며 Ctrl-C로 종료합니다.
`paper_cycle` 예제는 해당 API가 활성화된 WELTiQ 서버와 발급받은 키가 필요합니다.
이번 릴리스는 crates.io 배포나 운영 서버 API 배포, 기관별 실계정 인증 완료를
의미하지 않습니다. 공개 범위·지원 상태·실행 조건은 영문 문서에 명시되어 있습니다.

상업적 재사용은 [Apache-2.0](LICENSE) 조건에 따릅니다. 시장 데이터 재배포 권리와
기관 API 이용 권한은 별개입니다. [기여 안내](CONTRIBUTING.md)와
[보안 신고 안내](SECURITY.md)를 확인해 주세요.
