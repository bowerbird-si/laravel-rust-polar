#![no_main]
#![forbid(unsafe_code)]

use laravel_rust_polar::{PolarError, PolarWebhookEvent, ProductTierMap};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    let Ok(event) = PolarWebhookEvent::parse(input) else {
        return;
    };
    let map = ProductTierMap::new()
        .map_product("product-example", "tier-example")
        .with_default_tier("tier-default")
        .with_inactive_tier("tier-inactive");

    let normalized = map.normalize_subscription(&event);
    if !event.is_subscription_event() {
        assert!(matches!(normalized, Err(PolarError::UnexpectedEventType)));
    }
    if let Ok(sync) = normalized {
        assert_eq!(
            sync.tier.as_deref() == Some("tier-inactive"),
            sync.status.is_inactive()
        );
    }
});
