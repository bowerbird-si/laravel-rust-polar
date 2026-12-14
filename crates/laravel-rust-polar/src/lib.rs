//! Polar.sh REST checkout and customer-portal client, verified webhooks, and configurable subscription mapping for Laravel for Rust.
//!
//! ```
//! assert_eq!(laravel_rust_polar::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]
mod client;
mod error;
mod sessions;
mod subscriptions;
mod webhook;

#[cfg(feature = "laravel")]
mod integration;

pub use client::{PolarClient, PolarClientBuilder, PolarEnvironment};
pub use error::PolarError;
pub use sessions::{
    CheckoutSession, CreateCheckoutRequest, CreateCustomerSessionRequest, CustomerIdentifier,
    CustomerSession, MetadataValue,
};
pub use subscriptions::{NormalizedSubscriptionSync, ProductTierMap, SubscriptionStatus};
pub use webhook::{PolarCustomerRef, PolarSubscriptionData, PolarWebhookEvent, PolarWebhookVerifier};

#[cfg(feature = "laravel")]
pub use integration::{VerifiedWebhookId, VerifyPolarWebhook};

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_polar::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
