# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.4.0] - 2026-12-27

Requires `laravel-rust` 0.7 (was 0.5) and `laravel-rust-webhooks` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `laravel-rust` 0.7 (was 0.5) and `laravel-rust-webhooks` 0.4 (was 0.3).

### Migration from 0.3
Update your dependencies in `Cargo.toml`.
Before:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-webhooks = "0.3"
laravel-rust-polar = "0.3"
```

After:

```toml
[dependencies]
laravel-rust = "0.7"
laravel-rust-webhooks = "0.4"
laravel-rust-polar = "0.4"
```

## [0.3.0] - 2026-12-23

Requires `laravel-rust` 0.5 (was 0.4) and `laravel-rust-webhooks` 0.3 (was 0.2).

### Changed

- **Breaking:** requires `laravel-rust` 0.5 (was 0.4) and `laravel-rust-webhooks` 0.3 (was 0.2).

### Added

- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Fixed

- The framework version mentions in the README and the guides name the current version.

### Migration from 0.2

Update your dependencies in `Cargo.toml`.

Before:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-webhooks = "0.2"
laravel-rust-polar = "0.2"
```

After:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-webhooks = "0.3"
laravel-rust-polar = "0.3"
```

## [0.2.0] - 2026-12-17

Requires `laravel-rust` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `laravel-rust` 0.4 (was 0.3).

### Migration from 0.1

Update your dependencies in `Cargo.toml`.

Before:

```toml
[dependencies]
laravel-rust = "0.3"
laravel-rust-polar = "0.1"
```

After:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-polar = "0.2"
```


## [0.1.0] - 2026-12-14

### Added

- `PolarClient`, `PolarClientBuilder`, and `PolarEnvironment` (`Production` / `Sandbox`) implementing Polar REST checkout sessions (`POST /v1/checkouts/`) and customer portal sessions (`POST /v1/customer-sessions/`) with redirects disabled, bounded response streaming, HTTPS base-URL validation, and redacted `Debug` output.
- `CreateCheckoutRequest`, `CheckoutSession`, `CreateCustomerSessionRequest`, `CustomerSession`, `CustomerIdentifier`, and `MetadataValue` request and response types.
- `PolarWebhookVerifier` (built on `laravel-rust-webhooks`) supporting Standard Webhooks `whsec_<base64>` secrets and explicit legacy UTF-8 Polar secrets, verifying raw bodies before JSON decoding in `verify_and_parse`.
- `PolarWebhookEvent`, `PolarSubscriptionData`, `PolarCustomerRef`, `ProductTierMap`, `SubscriptionStatus`, and `NormalizedSubscriptionSync` for caller-configured subscription status, tier, and external customer ID normalization.
- Default `laravel` feature adding `VerifyPolarWebhook` route middleware (re-exporting `VerifiedWebhookId`) and non-cacheable HTTPS `303 See Other` redirect helpers (`CheckoutSession::into_redirect_response`, `CustomerSession::into_redirect_response`).
- Threat model (`design/threat-model.md`) and three libFuzzer targets (`verify_and_parse`, `normalize_subscription`, `api_responses`) with committed synthetic seed corpora.
