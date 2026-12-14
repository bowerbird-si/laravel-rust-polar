//! Verify a synthetic event, resolve its tier, and prepare a checkout request.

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
