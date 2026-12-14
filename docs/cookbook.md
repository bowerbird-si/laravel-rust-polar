# Cookbook

## Map Polar products to application tiers

`ProductTierMap` keeps all product IDs and tier names in your application configuration:

```rust
use laravel_rust_polar::{PolarError, PolarWebhookEvent, ProductTierMap, SubscriptionStatus};

fn map_event(event: &PolarWebhookEvent) -> Result<(), PolarError> {
    let tiers = ProductTierMap::new()
        .map_product("prod_basic_monthly", "basic")
        .map_product("prod_team_monthly", "team")
        .with_default_tier("basic")
        .with_inactive_tier("free")
        .with_metadata_customer_keys(["account_id", "user_id"]);

    let sync = tiers.normalize_subscription(event)?;
    if sync.status == SubscriptionStatus::Active {
        let _active = (sync.external_customer_id, sync.tier);
    }
    Ok(())
}
```

When a subscription is `Revoked`, `Paused`, `IncompleteExpired`, or `Unpaid`, `normalize_subscription` uses `inactive_tier` (or `None` if unset) instead of the product mapping.

## Use without Laravel (`--no-default-features`)

Disable default features to use the REST client, webhook verifier, and tier mapper without pulling in `laravel-rust`:

```shellscript
cargo add laravel-rust-polar --no-default-features
```

```rust
use laravel_rust_polar::{PolarError, PolarWebhookVerifier, ProductTierMap};

fn handle_raw_delivery(
    secret: &str,
    id: &str,
    timestamp: &str,
    signatures: &str,
    body: &[u8],
    now_unix_secs: i64,
) -> Result<(), PolarError> {
    let verifier = PolarWebhookVerifier::from_standard_secret(secret)?;
    let event = verifier.verify_and_parse(id, timestamp, signatures, body, now_unix_secs)?;
    if event.is_subscription_event() {
        let tiers = ProductTierMap::new().map_product("prod_team", "team");
        let _sync = tiers.normalize_subscription(&event)?;
    }
    Ok(())
}
```

## Migrate a legacy Polar webhook secret

Polar determines the signing scheme from when the **signing secret** was generated or reset (as shown on your Polar webhook endpoint page), not when the endpoint itself was created. Resetting the secret on an older endpoint can switch it to Standard Webhooks (`whsec_<base64>`), while older unrotated secrets sign using the entire secret string verbatim as UTF-8 bytes (including any `whsec_` prefix). Choose the matching constructor explicitly:

```rust
use laravel_rust_polar::{PolarError, PolarWebhookVerifier};

fn build_verifier(secret: &str, uses_standard_webhooks: bool) -> Result<PolarWebhookVerifier, PolarError> {
    if uses_standard_webhooks {
        PolarWebhookVerifier::from_standard_secret(secret)
    } else {
        PolarWebhookVerifier::from_legacy_utf8_secret(secret)
    }
}
```

Polar invalidates the previous signing secret immediately when you reset it in the dashboard. Update your configuration to the new secret and switch to `PolarWebhookVerifier::from_standard_secret` at the same time (removing any legacy verifier), or create a second endpoint first if you need zero-downtime cutover.

## Pin an API version and response limit

```rust
use std::time::Duration;
use laravel_rust_polar::{PolarClient, PolarEnvironment, PolarError};

fn custom_client(token: &str) -> Result<PolarClient, PolarError> {
    PolarClient::builder(token)
        .with_environment(PolarEnvironment::Production)
        .with_api_version("2026-10")
        .with_connect_timeout(Duration::from_secs(5))
        .with_timeout(Duration::from_secs(15))
        .with_max_response_bytes(256 * 1024)
        .build()
}
```
