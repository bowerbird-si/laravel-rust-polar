# Specification: `laravel-rust-polar`

## Purpose

`laravel-rust-polar` provides a hardened Polar.sh REST client for checkout sessions and customer portal sessions, Standard Webhooks signature verification (and explicit legacy UTF-8 Polar secrets), configurable product-to-tier subscription mapping, and Laravel for Rust 0.3 route middleware and redirect helpers.

## Design goals

- **Real REST client with strict transport controls.** `PolarClient` targets Polar Production (`https://api.polar.sh`) or Sandbox (`https://sandbox-api.polar.sh`), disables HTTP redirects so `Authorization: Bearer` tokens are never forwarded cross-origin, enforces connect and request timeouts, streams responses incrementally up to a configurable byte cap (default 1 MiB), validates access tokens and URLs before sending, and redacts credentials and session tokens from `Debug` output.
- **Authenticated webhook handling.** `PolarWebhookVerifier` builds on `laravel-rust-webhooks` to verify Standard Webhooks `whsec_<base64>` secrets (and explicitly configured legacy UTF-8 Polar secrets) in constant time before decoding JSON payloads via `verify_and_parse`.
- **Configurable subscription normalization.** `ProductTierMap` resolves Polar subscription event statuses, product-to-tier mappings, optional default/inactive tiers, and external customer identifiers strictly from caller configuration, with zero hardcoded application tiers or product IDs.
- **Laravel 0.3 integration + framework-free core.** Default feature `laravel` adds `VerifyPolarWebhook` route middleware (re-exporting `VerifiedWebhookId`) and HTTPS-only `303 See Other` `Cache-Control: no-store` redirect helpers on `CheckoutSession` and `CustomerSession`. Disabling default features (`--no-default-features`) keeps the full REST client, webhook verifier, and tier mapper without depending on `laravel-rust`.
- **Security-sensitive posture.** `#![forbid(unsafe_code)]`, `#![deny(missing_docs)]`, denied library `unwrap`/`expect`, non-exhaustive `PolarError`, documented threat model (`design/threat-model.md`), and three libFuzzer targets with committed synthetic corpora.
