#![no_main]
#![forbid(unsafe_code)]

use laravel_rust_polar::{CheckoutSession, CustomerSession};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    let _ = serde_json::from_slice::<CheckoutSession>(input);
    let _ = serde_json::from_slice::<CustomerSession>(input);
});
