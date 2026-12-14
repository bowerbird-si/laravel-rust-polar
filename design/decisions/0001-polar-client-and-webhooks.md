# ADR 0001: Polar REST Client, Webhook Verification, and Tier Mapping

## Status

Accepted

## Context

Integrations with Polar.sh need three distinct capabilities: creating hosted checkout and self-service customer portal sessions over Polar's REST API, authenticating incoming webhook deliveries, and mapping Polar subscription events and product IDs into application billing state. Hardcoding query-string checkout URLs or application tier names creates brittle integrations, while silently guessing webhook secret encodings or following redirects with Bearer credentials introduces security risks.

## Decision

1. **REST client (`PolarClient`).** Call `POST /v1/checkouts/` and `POST /v1/customer-sessions/` via `reqwest` (`rustls` + `json`), disabling HTTP redirects (`Policy::none()`), bounding response reads chunk-by-chunk (default 1 MiB), enforcing HTTPS for production/custom endpoints (with explicit loopback-only plaintext support for local tests), and redacting access tokens and session tokens in `Debug`.
2. **Explicit webhook secret constructors.** Delegate HMAC-SHA256 verification and Laravel route middleware to `laravel-rust-webhooks`, exposing `PolarWebhookVerifier::from_standard_secret` for Standard Webhooks `whsec_<base64>` keys and `PolarWebhookVerifier::from_legacy_utf8_secret` for legacy raw UTF-8 Polar secrets.
3. **Caller-configured tier mapping.** Provide `ProductTierMap` so callers explicitly map Polar `product_id` values, optional `default_tier`, optional `inactive_tier`, and fallback metadata customer keys instead of embedding application-specific tier rules.

## Consequences

- Callers upgrading legacy Polar endpoints explicitly choose the matching constructor and can switch to `from_standard_secret` during key rotation without silent fallback ambiguity.
- Redirect helpers (`into_redirect_response`) reject non-HTTPS URLs and set `Cache-Control: no-store`, protecting sensitive customer portal links.
