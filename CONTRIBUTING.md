# Questions, feedback, and maintenance

WELTiQ Open Connectors publishes the Rust SDK, selected market-data adapters,
examples, and synthetic tests under Apache-2.0. WELTiQ / Weltenters maintains the
project. External source pull requests are not accepted at this stage.

Use [Discussions](https://github.com/weltenters/weltiqOpenConnector/discussions) for
questions, use cases, and connector suggestions. Include official API documentation
and the operations you need. Use [Issues](https://github.com/weltenters/weltiqOpenConnector/issues)
for reproducible problems with the released SDK or documentation. Include the SDK
version, Rust version, operating system, and a minimal redacted reproduction.

Please do not submit source patches through issues as a workaround for the pull
request policy. Suggestions do not commit the maintainers to dates or integrations.
Korean and English feedback are welcome. Keep discussions respectful and focused.
Never post API keys, tokens, passwords, account numbers, or personal order histories.
Report vulnerabilities privately using [SECURITY.md](SECURITY.md).

## Reproduce the public checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The contract tests use synthetic local HTTP responses and do not require broker
credentials or access to WELTiQ's private server. Private server integration and live
provider verification have separate deployment requirements documented in README.md.
