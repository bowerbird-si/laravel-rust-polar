use laravel::http::{HeaderValue, Middleware, Next, Request, Response, StatusCode, header};
use laravel_rust_webhooks::VerifyWebhook;

pub use laravel_rust_webhooks::VerifiedWebhookId;

use crate::client::parse_http_url;
use crate::{CheckoutSession, CustomerSession, PolarError, PolarWebhookVerifier};

/// Laravel route middleware that authenticates a Polar webhook and restores its exact body.
///
/// Register it before middleware that consumes the JSON body. On success the request
/// carries a [`VerifiedWebhookId`] extension. Use that ID to deduplicate deliveries
/// before applying effects in the handler.
///
/// ```
/// use laravel::routing::Router;
/// use laravel_rust_polar::{PolarWebhookVerifier, VerifyPolarWebhook};
/// fn routes(router: &mut Router, verifier: PolarWebhookVerifier) {
///     router.post("/webhooks/polar", || async { "received" })
///         .middleware(VerifyPolarWebhook::new(verifier));
/// }
/// ```
#[derive(Clone, Debug)]
pub struct VerifyPolarWebhook(VerifyWebhook);

impl VerifyPolarWebhook {
    /// Bind an endpoint verifier. The default webhook body cap is 1 MiB.
    ///
    /// ```
    /// # use laravel_rust_polar::{PolarWebhookVerifier, VerifyPolarWebhook};
    /// let verifier = PolarWebhookVerifier::from_standard_secret("whsec_ZXhhbXBsZS1rZXk=")?;
    /// let middleware = VerifyPolarWebhook::new(verifier);
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn new(verifier: PolarWebhookVerifier) -> Self {
        Self(VerifyWebhook::new(verifier.into_standard_verifier()))
    }

    /// Set the inclusive body size limit. A limit of zero permits only an empty body.
    ///
    /// ```
    /// # use laravel_rust_polar::{PolarWebhookVerifier, VerifyPolarWebhook};
    /// # let verifier = PolarWebhookVerifier::from_standard_secret("whsec_ZXhhbXBsZS1rZXk=")?;
    /// let middleware = VerifyPolarWebhook::new(verifier).with_max_body_bytes(64 * 1024);
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    #[must_use]
    pub fn with_max_body_bytes(self, bytes: usize) -> Self {
        Self(self.0.with_max_body_bytes(bytes))
    }
}

impl Middleware for VerifyPolarWebhook {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        self.0.handle(request, next).await
    }
}

impl CheckoutSession {
    /// Build a non-cacheable 303 redirect to the HTTPS checkout URL.
    ///
    /// ```
    /// # use laravel_rust_polar::CheckoutSession;
    /// fn redirect(session: &CheckoutSession) -> Result<laravel::http::Response, laravel_rust_polar::PolarError> {
    ///     session.into_redirect_response()
    /// }
    /// ```
    pub fn into_redirect_response(&self) -> Result<Response, PolarError> {
        https_redirect(&self.url, "url")
    }
}

impl CustomerSession {
    /// Build a non-cacheable 303 redirect to the HTTPS customer portal URL.
    ///
    /// ```
    /// # use laravel_rust_polar::CustomerSession;
    /// fn redirect(session: &CustomerSession) -> Result<laravel::http::Response, laravel_rust_polar::PolarError> {
    ///     session.into_redirect_response()
    /// }
    /// ```
    pub fn into_redirect_response(&self) -> Result<Response, PolarError> {
        https_redirect(&self.customer_portal_url, "customer_portal_url")
    }
}

fn https_redirect(raw: &str, field: &'static str) -> Result<Response, PolarError> {
    let (url, authority) = parse_http_url(raw, field)?;
    if url.scheme() != "https" || authority.contains('@') {
        return Err(PolarError::InvalidUrl { field });
    }
    let mut location = HeaderValue::from_str(url.as_str()).map_err(|_| PolarError::InvalidUrl { field })?;
    location.set_sensitive(true);
    Ok(Response::new(StatusCode::SEE_OTHER)
        .with_header(header::LOCATION, location)
        .with_header(header::CACHE_CONTROL, HeaderValue::from_static("no-store")))
}
