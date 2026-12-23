# laravel-rust-polar

<!-- kit:badges -->
[![CI](https://img.shields.io/github/actions/workflow/status/bowerbird-si/laravel-rust-polar/ci.yml?branch=main&style=flat&logo=githubactions&logoColor=white&label=CI)](https://github.com/bowerbird-si/laravel-rust-polar/actions/workflows/ci.yml) [![status: alpha](https://img.shields.io/badge/status-alpha-orange?style=flat)](#status-and-licence) [![crates.io](https://img.shields.io/crates/v/laravel-rust-polar?style=flat&logo=rust&label=crates.io)](https://crates.io/crates/laravel-rust-polar) [![docs.rs](https://img.shields.io/docsrs/laravel-rust-polar?style=flat&logo=docsdotrs&label=docs.rs)](https://docs.rs/laravel-rust-polar) [![MSRV 1.99](https://img.shields.io/badge/MSRV-1.99-blue?style=flat&logo=rust)](#compatibility) [![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue?style=flat)](LICENSE) [![Discord](https://img.shields.io/badge/community-Discord-5865F2?style=flat&logo=discord)](https://bowerbird.si/community)
<!-- /kit:badges -->

Polar.sh REST checkout and customer-portal client, verified webhooks, and configurable subscription mapping for Laravel for Rust. Create checkout sessions (`POST /v1/checkouts/`) and customer portal sessions (`POST /v1/customer-sessions/`) over a redirect-disabled, response-bounded HTTPS client, authenticate Standard Webhooks or explicit legacy UTF-8 Polar deliveries before parsing JSON, and map subscription products to application tiers with `ProductTierMap`.

## Quick start

```shellscript
cargo add laravel-rust-polar
```

```rust
use laravel_rust_polar::{CreateCheckoutRequest, PolarError, PolarWebhookVerifier, ProductTierMap};

fn main() -> Result<(), PolarError> {
    let verifier = PolarWebhookVerifier::from_standard_secret("whsec_ZXhhbXBsZS1rZXk=")?;
    let timestamp = 1_750_000_000;
    let body = br#"{
        "type":"subscription.active",
        "data":{"id":"subscription-example","product_id":"product-example"}
    }"#;
    let signature = verifier.sign("msg_example", timestamp, body)?;
    let event =
        verifier.verify_and_parse("msg_example", &timestamp.to_string(), &signature, body, timestamp)?;

    let tiers = ProductTierMap::new().map_product("product-example", "tier-example");
    let subscription = tiers.normalize_subscription(&event)?;
    assert_eq!(subscription.tier.as_deref(), Some("tier-example"));

    let _checkout = CreateCheckoutRequest::single_product("product-example")
        .with_success_url("https://example.test/success?checkout_id={CHECKOUT_ID}")
        .with_return_url("https://example.test/account");
    Ok(())
}
```

See the [compiled quick-start example](https://github.com/bowerbird-si/laravel-rust-polar/blob/main/crates/laravel-rust-polar/examples/quickstart.rs) and the [Laravel route example](https://github.com/bowerbird-si/laravel-rust-polar/blob/main/crates/laravel-rust-polar/examples/laravel.rs).

## Installation and configuration

See the [getting started guide](https://github.com/bowerbird-si/laravel-rust-polar/blob/main/docs/getting-started.md) for Laravel 0.5 setup, [cookbook](https://github.com/bowerbird-si/laravel-rust-polar/blob/main/docs/cookbook.md) for tier mapping and `--no-default-features` standalone use, and [security guide](https://github.com/bowerbird-si/laravel-rust-polar/blob/main/docs/security.md) for credential and replay hardening.

## Compatibility

<!-- kit:compatibility -->
| Crate | Framework | Lowest supported | Latest tested | MSRV |
| --- | --- | --- | --- | --- |
| `laravel-rust-polar` | `laravel-rust` 0.5 | 0.5.0 | 0.5.0 | 1.99 |
<!-- /kit:compatibility -->

<!-- kit:counts -->
26 tests · 3 fuzz targets (counted by `kit readme`)
<!-- /kit:counts -->

<!-- kit:related -->
## Related packages

- [`laravel-go-polar`](https://github.com/bowerbird-si/laravel-go-polar): the Go version of this package.
- [`laravel-rust-webhooks`](https://github.com/bowerbird-si/laravel-rust-webhooks): standard Webhooks HMAC-SHA256 verification and Laravel route middleware.
<!-- /kit:related -->

## Contributing

Issues and pull requests are welcome, of any size: bug reports, failing test cases, docs fixes, new
features. Contributions written with AI coding agents are welcome too; please say what you checked. Run
`scripts/kit ci` before opening a pull request, and see [CONTRIBUTING.md](https://github.com/bowerbird-si/laravel-rust-polar/blob/main/CONTRIBUTING.md). If you aren't
sure, open an issue first.

## Credits

Built for Laravel for Rust. Webhook authentication builds on [laravel-rust-webhooks](https://github.com/bowerbird-si/laravel-rust-webhooks) and the [Standard Webhooks specification](https://github.com/standard-webhooks/standard-webhooks).

## Status and licence

Maintenance status: active. MIT licensed, see [LICENSE](LICENSE).

Community package, not affiliated with Laravel.
