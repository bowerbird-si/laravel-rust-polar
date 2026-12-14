use laravel_rust_webhooks::WebhookError;

/// Errors from client configuration, requests, responses, and webhook handling.
///
/// ```
/// use laravel_rust_polar::{PolarClient, PolarError};
/// assert!(matches!(PolarClient::new(""), Err(PolarError::InvalidAccessToken)));
/// ```
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PolarError {
    /// The access token is blank or cannot be sent in an HTTP header.
    #[error("invalid Polar access token")]
    InvalidAccessToken,
    /// The API version is empty or contains bytes outside visible ASCII.
    #[error("invalid Polar API version")]
    InvalidApiVersion,
    /// The configured response cap is zero.
    #[error("Polar response byte limit must be positive")]
    InvalidResponseLimit,
    /// An API, return, success, or redirect URL failed validation.
    #[error("invalid URL for {field}")]
    InvalidUrl {
        /// The name of the input that failed validation.
        field: &'static str,
    },
    /// A request is missing a required value.
    #[error("missing or blank Polar request value for {field}")]
    InvalidRequest {
        /// The name of the input that failed validation.
        field: &'static str,
    },
    /// The HTTP client could not be initialized.
    #[error("could not initialize the Polar HTTP client")]
    ClientSetup,
    /// The HTTP request or response body transfer failed.
    #[error("Polar HTTP request failed")]
    Transport,
    /// Polar returned a status outside the 2xx range.
    #[error("Polar API returned HTTP {status}")]
    ApiStatus {
        /// The numeric HTTP status.
        status: u16,
    },
    /// The API response would exceed the configured byte cap.
    #[error("Polar API response exceeds {max_bytes} bytes")]
    ResponseTooLarge {
        /// The configured maximum number of response bytes.
        max_bytes: usize,
    },
    /// A payload did not match the expected JSON shape.
    #[error("invalid Polar JSON payload")]
    InvalidJson,
    /// Standard Webhooks signing or verification failed.
    #[error("Polar webhook: {0}")]
    Webhook(#[from] WebhookError),
    /// A subscription operation was attempted on a different kind of event.
    #[error("expected a Polar subscription event")]
    UnexpectedEventType,
}
