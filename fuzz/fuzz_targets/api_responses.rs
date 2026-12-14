#![no_main]
#![forbid(unsafe_code)]

use laravel_rust_polar::{CheckoutSession, CustomerSession};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    if let Ok(session) = serde_json::from_slice::<CheckoutSession>(input) {
        let _ = session.into_redirect_response();
    }
    if let Ok(session) = serde_json::from_slice::<CustomerSession>(input) {
        let _ = session.into_redirect_response();
    }
    if let Ok(raw_url) = std::str::from_utf8(input) {
        let checkout = CheckoutSession {
            id: "checkout-example".to_owned(),
            url: raw_url.to_owned(),
            client_secret: None,
            status: "open".to_owned(),
            customer_id: None,
            external_customer_id: None,
            success_url: None,
            expires_at: None,
            amount: None,
            currency: None,
        };
        let _ = checkout.into_redirect_response();

        let portal = CustomerSession {
            id: "session-example".to_owned(),
            token: "token-example".to_owned(),
            expires_at: None,
            customer_portal_url: raw_url.to_owned(),
            customer_id: "customer-example".to_owned(),
        };
        let _ = portal.into_redirect_response();
    }
});
