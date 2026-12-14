use std::fmt;

use laravel_rust_webhooks::StandardWebhookVerifier;
use serde::Deserialize;
use serde_json::Value;

use crate::PolarError;

/// Authenticates Polar deliveries using the configured endpoint key.
///
/// ```
/// use laravel_rust_polar::PolarWebhookVerifier;
/// let verifier = PolarWebhookVerifier::from_standard_secret("whsec_ZXhhbXBsZS1rZXk=")?;
/// # Ok::<(), laravel_rust_polar::PolarError>(())
/// ```
#[derive(Clone)]
pub struct PolarWebhookVerifier(StandardWebhookVerifier);

impl fmt::Debug for PolarWebhookVerifier {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PolarWebhookVerifier")
            .finish_non_exhaustive()
    }
}

impl PolarWebhookVerifier {
    /// Configure an endpoint using a Standard Webhooks `whsec_<base64>` secret.
    ///
    /// ```
    /// let verifier = laravel_rust_polar::PolarWebhookVerifier::from_standard_secret(
    ///     "whsec_ZXhhbXBsZS1rZXk=",
    /// )?;
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn from_standard_secret(secret: &str) -> Result<Self, PolarError> {
        Ok(Self(StandardWebhookVerifier::from_serialized_secret(secret)?))
    }

    /// Configure an endpoint using a nonempty legacy Polar secret as its exact UTF-8 bytes.
    ///
    /// ```
    /// let verifier = laravel_rust_polar::PolarWebhookVerifier::from_legacy_utf8_secret(
    ///     "polar_whs_example",
    /// )?;
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn from_legacy_utf8_secret(secret: &str) -> Result<Self, PolarError> {
        Ok(Self(StandardWebhookVerifier::from_raw_key(secret.as_bytes())?))
    }

    /// Set the inclusive clock tolerance for past and future deliveries, in seconds.
    ///
    /// ```
    /// let verifier = laravel_rust_polar::PolarWebhookVerifier::from_standard_secret(
    ///     "whsec_ZXhhbXBsZS1rZXk=",
    /// )?.with_tolerance_secs(60);
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    #[must_use]
    pub fn with_tolerance_secs(self, secs: u64) -> Self {
        Self(self.0.with_tolerance_secs(secs))
    }

    /// Sign a delivery ID, Unix timestamp and exact body bytes for testing.
    ///
    /// ```
    /// # use laravel_rust_polar::PolarWebhookVerifier;
    /// # let verifier = PolarWebhookVerifier::from_standard_secret("whsec_ZXhhbXBsZS1rZXk=")?;
    /// let signature = verifier.sign("msg_example", 1_750_000_000, b"{}")?;
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn sign(&self, id: &str, timestamp: i64, body: &[u8]) -> Result<String, PolarError> {
        Ok(self.0.sign(id, timestamp, body)?)
    }

    /// Verify the original header values and exact body against the supplied Unix clock.
    /// HTTP receivers must reject duplicate signature, timestamp and ID headers.
    ///
    /// ```
    /// # use laravel_rust_polar::PolarWebhookVerifier;
    /// # let verifier = PolarWebhookVerifier::from_standard_secret("whsec_ZXhhbXBsZS1rZXk=")?;
    /// let signature = verifier.sign("msg_example", 1_750_000_000, b"{}")?;
    /// verifier.verify("msg_example", "1750000000", &signature, b"{}", 1_750_000_000)?;
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn verify(
        &self,
        id: &str,
        timestamp: &str,
        signatures: &str,
        body: &[u8],
        now_unix_secs: i64,
    ) -> Result<(), PolarError> {
        Ok(self.0.verify(id, timestamp, signatures, body, now_unix_secs)?)
    }

    /// Authenticate a delivery before parsing its Polar event envelope.
    ///
    /// ```
    /// # use laravel_rust_polar::PolarWebhookVerifier;
    /// # let verifier = PolarWebhookVerifier::from_standard_secret("whsec_ZXhhbXBsZS1rZXk=")?;
    /// let body = br#"{"type":"subscription.active","data":{"id":"subscription-example"}}"#;
    /// let signature = verifier.sign("msg_example", 1_750_000_000, body)?;
    /// let event = verifier.verify_and_parse(
    ///     "msg_example", "1750000000", &signature, body, 1_750_000_000,
    /// )?;
    /// assert!(event.is_subscription_event());
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn verify_and_parse(
        &self,
        id: &str,
        timestamp: &str,
        signatures: &str,
        body: &[u8],
        now_unix_secs: i64,
    ) -> Result<PolarWebhookEvent, PolarError> {
        self.verify(id, timestamp, signatures, body, now_unix_secs)?;
        PolarWebhookEvent::parse(body)
    }

    /// Borrow the underlying Standard Webhooks verifier.
    ///
    /// ```
    /// # use laravel_rust_polar::PolarWebhookVerifier;
    /// # let verifier = PolarWebhookVerifier::from_standard_secret("whsec_ZXhhbXBsZS1rZXk=")?;
    /// let signature = verifier.as_standard_verifier().sign("msg_example", 0, b"{}")?;
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub const fn as_standard_verifier(&self) -> &StandardWebhookVerifier {
        &self.0
    }

    /// Transfer the underlying verifier into another Standard Webhooks integration.
    ///
    /// ```
    /// # use laravel_rust_polar::PolarWebhookVerifier;
    /// # let verifier = PolarWebhookVerifier::from_standard_secret("whsec_ZXhhbXBsZS1rZXk=")?;
    /// let standard = verifier.into_standard_verifier();
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn into_standard_verifier(self) -> StandardWebhookVerifier {
        self.0
    }
}

/// The Polar webhook envelope. Unknown event types retain their JSON data.
///
/// ```
/// use laravel_rust_polar::PolarWebhookEvent;
/// let event = PolarWebhookEvent::parse(br#"{"type":"checkout.created","data":{}}"#)?;
/// assert_eq!(event.event_type, "checkout.created");
/// # Ok::<(), laravel_rust_polar::PolarError>(())
/// ```
#[derive(Clone, Debug, Deserialize)]
pub struct PolarWebhookEvent {
    /// Event name as reported by Polar.
    #[serde(rename = "type")]
    pub event_type: String,
    /// Event timestamp supplied in the JSON envelope.
    pub timestamp: Option<String>,
    /// Event-specific payload.
    pub data: Value,
}

impl PolarWebhookEvent {
    /// Parse an authenticated body or trusted fixture.
    ///
    /// For untrusted bodies, authenticate first with [`PolarWebhookVerifier::verify_and_parse`]
    /// or the Laravel `VerifyPolarWebhook` middleware.
    ///
    /// ```
    /// use laravel_rust_polar::PolarWebhookEvent;
    /// let event = PolarWebhookEvent::parse(br#"{"type":"checkout.created","data":{}}"#)?;
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn parse(body: &[u8]) -> Result<Self, PolarError> {
        serde_json::from_slice(body).map_err(|_| PolarError::InvalidJson)
    }

    /// Identify events in the `subscription.` namespace.
    ///
    /// ```
    /// # use laravel_rust_polar::PolarWebhookEvent;
    /// let event = PolarWebhookEvent::parse(br#"{"type":"subscription.updated","data":{}}"#)?;
    /// assert!(event.is_subscription_event());
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn is_subscription_event(&self) -> bool {
        self.event_type
            .strip_prefix("subscription.")
            .is_some_and(|name| !name.is_empty())
    }

    /// Decode subscription data, returning [`PolarError::UnexpectedEventType`] for other events.
    ///
    /// ```
    /// # use laravel_rust_polar::PolarWebhookEvent;
    /// let event = PolarWebhookEvent::parse(
    ///     br#"{"type":"subscription.updated","data":{"id":"subscription-example"}}"#,
    /// )?;
    /// assert_eq!(event.as_subscription()?.id, "subscription-example");
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn as_subscription(&self) -> Result<PolarSubscriptionData, PolarError> {
        if !self.is_subscription_event() {
            return Err(PolarError::UnexpectedEventType);
        }
        PolarSubscriptionData::deserialize(&self.data).map_err(|_| PolarError::InvalidJson)
    }
}

/// Customer fields included in a subscription payload.
///
/// ```
/// use laravel_rust_polar::PolarCustomerRef;
/// let customer: PolarCustomerRef = serde_json::from_str(r#"{"id":"customer-example"}"#)?;
/// assert_eq!(customer.id.as_deref(), Some("customer-example"));
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, Deserialize)]
pub struct PolarCustomerRef {
    /// Polar customer ID.
    pub id: Option<String>,
    /// Customer ID used by your application.
    pub external_id: Option<String>,
    /// Email address reported by Polar.
    pub email: Option<String>,
}

/// Typed data from a Polar subscription webhook.
///
/// ```
/// use laravel_rust_polar::PolarSubscriptionData;
/// let subscription: PolarSubscriptionData = serde_json::from_str(r#"{"id":"subscription-example"}"#)?;
/// assert_eq!(subscription.id, "subscription-example");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, Deserialize)]
pub struct PolarSubscriptionData {
    /// Polar subscription ID.
    pub id: String,
    /// Subscription status reported in the payload.
    pub status: Option<String>,
    /// Polar product ID.
    pub product_id: Option<String>,
    /// Polar customer ID from the subscription.
    pub customer_id: Option<String>,
    /// Customer ID used by your application, when provided on the subscription.
    pub external_customer_id: Option<String>,
    /// Nested customer details.
    pub customer: Option<PolarCustomerRef>,
    /// End of the current billing period, as reported by Polar.
    pub current_period_end: Option<String>,
    /// Whether cancellation is scheduled for the end of the billing period.
    pub cancel_at_period_end: Option<bool>,
    /// Subscription metadata. Omitted metadata is represented as JSON null.
    #[serde(default)]
    pub metadata: Value,
}
