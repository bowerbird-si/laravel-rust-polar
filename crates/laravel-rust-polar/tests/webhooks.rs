//! Test webhook authentication and configurable subscription normalization.
#![allow(clippy::unwrap_used, reason = "invalid fixtures should fail their tests")]

use laravel_rust_polar::{
    PolarError, PolarWebhookEvent, PolarWebhookVerifier, ProductTierMap, SubscriptionStatus,
};
use serde_json::{Value, json};

const SECRET: &str = "whsec_ZXhhbXBsZS1rZXk=";
const LEGACY: &str = "polar_whs_example";
const BODY: &[u8] = br#"{"type":"subscription.updated","data":{"id":"subscription-example"}}"#;
const ID: &str = "msg_example";
const NOW: i64 = 1_750_000_000;
const STAMP: &str = "1750000000";

fn event(event_type: &str, data: Value) -> PolarWebhookEvent {
    serde_json::from_value(json!({"type": event_type, "data": data})).unwrap()
}

#[test]
fn verifies_standard_secret_and_preserves_envelope() {
    let verifier = PolarWebhookVerifier::from_standard_secret(SECRET).unwrap();
    // Independently computed HMAC-SHA256 of the Standard Webhooks signing input.
    let signature = "v1,m6eKhHZfzSnNkUULElbWVpr2PJRfwrii9Fwd5PxYp0M=";
    assert_eq!(verifier.sign(ID, NOW, BODY).unwrap(), signature);
    let parsed = verifier
        .verify_and_parse(ID, STAMP, signature, BODY, NOW)
        .unwrap();
    assert_eq!(parsed.event_type, "subscription.updated");
    assert_eq!(parsed.timestamp, None);
    assert_eq!(parsed.as_subscription().unwrap().id, "subscription-example");
}

#[test]
fn verifies_explicit_legacy_key_and_exposes_the_underlying_verifier() {
    let verifier = PolarWebhookVerifier::from_legacy_utf8_secret(LEGACY).unwrap();
    let signature = "v1,s/2KNptGPL/lauOMNbWekCD1S6r3VDrluNgBJlzy9/0=";
    assert_eq!(
        verifier.as_standard_verifier().sign(ID, NOW, BODY).unwrap(),
        signature
    );
    assert!(verifier.verify(ID, STAMP, signature, BODY, NOW).is_ok());
    let standard = verifier.into_standard_verifier();
    assert!(standard.verify(ID, STAMP, signature, BODY, NOW).is_ok());
}

#[test]
fn requires_strict_standard_encoding_and_redacts_secrets() {
    for invalid in [LEGACY, "", "whsec_", "whsec_!", "whsec_ZQ", "whsec_ZQ==\n"] {
        assert!(matches!(
            PolarWebhookVerifier::from_standard_secret(invalid),
            Err(PolarError::Webhook(_))
        ));
    }
    assert!(PolarWebhookVerifier::from_legacy_utf8_secret("").is_err());
    let legacy = PolarWebhookVerifier::from_legacy_utf8_secret(LEGACY).unwrap();
    let standard = PolarWebhookVerifier::from_standard_secret(SECRET).unwrap();
    assert!(!format!("{legacy:?}").contains(LEGACY));
    assert!(!format!("{standard:?}").contains(SECRET));
    assert!(!format!("{standard:?}").contains("example-key"));
}

#[test]
fn verifies_before_parsing_even_when_json_is_invalid() {
    let verifier = PolarWebhookVerifier::from_standard_secret(SECRET).unwrap();
    let invalid_json = b"{";
    let signature = verifier.sign(ID, NOW, invalid_json).unwrap();
    assert!(matches!(
        verifier.verify_and_parse(ID, STAMP, &signature, invalid_json, NOW),
        Err(PolarError::InvalidJson)
    ));
    assert!(matches!(
        verifier.verify_and_parse(ID, STAMP, "v1,invalid", invalid_json, NOW),
        Err(PolarError::Webhook(_))
    ));
    assert!(matches!(
        verifier.verify_and_parse(ID, STAMP, &signature, BODY, NOW),
        Err(PolarError::Webhook(_))
    ));
}

#[test]
fn verifies_signed_fields_and_inclusive_clock_boundaries() {
    let verifier = PolarWebhookVerifier::from_standard_secret(SECRET)
        .unwrap()
        .with_tolerance_secs(5);
    let signature = verifier.sign(ID, NOW, BODY).unwrap();
    let signatures = format!("v2,ignored v1,invalid {signature}");
    for clock in [NOW - 5, NOW, NOW + 5] {
        assert!(verifier.verify(ID, STAMP, &signatures, BODY, clock).is_ok());
    }
    for clock in [NOW - 6, NOW + 6] {
        assert!(verifier.verify(ID, STAMP, &signature, BODY, clock).is_err());
    }
    assert!(
        verifier
            .verify("msg_other", STAMP, &signature, BODY, NOW)
            .is_err()
    );
    assert!(verifier.verify(ID, "+1750000000", &signature, BODY, NOW).is_err());
    assert!(verifier.verify(ID, "01750000000", &signature, BODY, NOW).is_err());
}

#[test]
fn preserves_unknown_events_and_rejects_invalid_typed_data() {
    let event = PolarWebhookEvent::parse(
        br#"{"type":"future.event","timestamp":"2026-01-01T00:00:00Z","data":{"example":true}}"#,
    )
    .unwrap();
    assert_eq!(event.timestamp.as_deref(), Some("2026-01-01T00:00:00Z"));
    assert_eq!(event.data["example"], true);
    assert!(!event.is_subscription_event());
    assert!(matches!(
        event.as_subscription(),
        Err(PolarError::UnexpectedEventType)
    ));

    for body in [br#"{}"#.as_slice(), br#"{"type":"subscription.updated"}"#] {
        assert!(matches!(
            PolarWebhookEvent::parse(body),
            Err(PolarError::InvalidJson)
        ));
    }
    let invalid = self::event("subscription.updated", json!({"id": 3}));
    assert!(matches!(invalid.as_subscription(), Err(PolarError::InvalidJson)));
}

#[test]
fn normalizes_lifecycle_overrides_and_product_tier() {
    let map = ProductTierMap::new()
        .map_product("product-example", "tier-other")
        .map_product("product-example", "tier-example")
        .with_inactive_tier("tier-inactive")
        .with_default_tier("tier-fallback");

    for (event_type, status, tier) in [
        ("subscription.active", SubscriptionStatus::Active, "tier-example"),
        (
            "subscription.canceled",
            SubscriptionStatus::Canceled,
            "tier-example",
        ),
        (
            "subscription.revoked",
            SubscriptionStatus::Revoked,
            "tier-inactive",
        ),
        (
            "subscription.updated",
            SubscriptionStatus::Unpaid,
            "tier-inactive",
        ),
    ] {
        let event = event(
            event_type,
            json!({
                "id": "subscription-example", "status": "unpaid", "product_id": "product-example",
                "current_period_end": "2026-01-01T00:00:00Z", "cancel_at_period_end": true,
            }),
        );
        let sync = map.normalize_subscription(&event).unwrap();
        assert_eq!(sync.external_id, "subscription-example");
        assert_eq!(sync.product_id.as_deref(), Some("product-example"));
        assert_eq!(sync.status, status);
        assert_eq!(sync.tier.as_deref(), Some(tier));
        assert_eq!(sync.current_period_end.as_deref(), Some("2026-01-01T00:00:00Z"));
        assert!(sync.cancel_at_period_end);
    }
}

#[test]
fn uses_tier_fallback_only_for_noninactive_states() {
    let map = ProductTierMap::default().with_default_tier("tier-fallback");
    let missing = event("subscription.updated", json!({"id": "subscription-example"}));
    let missing = map.normalize_subscription(&missing).unwrap();
    assert_eq!(missing.status, SubscriptionStatus::Unknown(String::new()));
    assert_eq!(missing.tier.as_deref(), Some("tier-fallback"));
    assert!(!missing.cancel_at_period_end);

    let inactive = event("subscription.revoked", json!({"id": "subscription-example"}));
    assert_eq!(map.normalize_subscription(&inactive).unwrap().tier, None);
    assert_eq!(map.tier_for_product("product-example"), None);
}

#[test]
fn resolves_ids_in_order_and_skips_empty_or_nonstring_metadata() {
    let map = ProductTierMap::default();
    let mut payload = json!({
        "id": "subscription-example",
        "customer_id": "customer-top",
        "external_customer_id": "external-top",
        "customer": {"id": "customer-nested", "external_id": "external-nested"},
        "metadata": {"user_id": 5, "userId": "external-metadata", "example_customer": "custom"},
    });

    let sync = map
        .normalize_subscription(&event("subscription.updated", payload.clone()))
        .unwrap();
    assert_eq!(sync.customer_id.as_deref(), Some("customer-top"));
    assert_eq!(sync.external_customer_id.as_deref(), Some("external-nested"));

    payload["customer"]["external_id"] = Value::Null;
    payload["customer_id"] = Value::Null;
    let sync = map
        .normalize_subscription(&event("subscription.updated", payload.clone()))
        .unwrap();
    assert_eq!(sync.customer_id.as_deref(), Some("customer-nested"));
    assert_eq!(sync.external_customer_id.as_deref(), Some("external-top"));

    payload["external_customer_id"] = Value::Null;
    for ignored in [json!(false), json!(""), json!(5), Value::Null] {
        payload["metadata"]["user_id"] = ignored;
        let sync = map
            .normalize_subscription(&event("subscription.updated", payload.clone()))
            .unwrap();
        assert_eq!(sync.external_customer_id.as_deref(), Some("external-metadata"));
    }
    let map = map.with_metadata_customer_keys(["example_customer"]);
    let sync = map
        .normalize_subscription(&event("subscription.updated", payload))
        .unwrap();
    assert_eq!(sync.external_customer_id.as_deref(), Some("custom"));
}

#[test]
fn paused_and_resumed_subscriptions_switch_between_inactive_and_paid_tier() {
    let map = ProductTierMap::new()
        .map_product("product-example", "tier-paid")
        .with_inactive_tier("tier-inactive");

    let paused = event(
        "subscription.paused",
        json!({
            "id": "subscription-example",
            "status": "active",
            "product_id": "product-example",
        }),
    );
    let paused_sync = map.normalize_subscription(&paused).unwrap();
    assert_eq!(paused_sync.status, SubscriptionStatus::Paused);
    assert_eq!(paused_sync.tier.as_deref(), Some("tier-inactive"));

    let no_inactive_map = ProductTierMap::new().map_product("product-example", "tier-paid");
    assert_eq!(
        no_inactive_map.normalize_subscription(&paused).unwrap().tier,
        None
    );

    let resumed = event(
        "subscription.resumed",
        json!({
            "id": "subscription-example",
            "status": "active",
            "product_id": "product-example",
        }),
    );
    let resumed_sync = map.normalize_subscription(&resumed).unwrap();
    assert_eq!(resumed_sync.status, SubscriptionStatus::Active);
    assert_eq!(resumed_sync.tier.as_deref(), Some("tier-paid"));

    let resumed_stale = event(
        "subscription.resumed",
        json!({
            "id": "subscription-example",
            "status": "paused",
            "product_id": "product-example",
        }),
    );
    let resumed_stale_sync = map.normalize_subscription(&resumed_stale).unwrap();
    assert_eq!(resumed_stale_sync.status, SubscriptionStatus::Active);
    assert_eq!(resumed_stale_sync.tier.as_deref(), Some("tier-paid"));
}

#[test]
fn round_trips_known_and_future_status_strings() {
    let map = ProductTierMap::new();
    for (raw, inactive) in [
        ("incomplete", false),
        ("incomplete_expired", true),
        ("trialing", false),
        ("active", false),
        ("past_due", false),
        ("canceled", false),
        ("unpaid", true),
        ("paused", true),
        ("revoked", true),
        ("future_status", false),
    ] {
        let event = event(
            "subscription.updated",
            json!({"id": "subscription-example", "status": raw}),
        );
        let status = map.normalize_subscription(&event).unwrap().status;
        assert_eq!(status.as_str(), raw);
        assert_eq!(status.is_inactive(), inactive);
    }
}
