use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::PolarError;
use crate::client::parse_http_url;

/// A metadata value attached to a checkout request.
///
/// ```
/// use laravel_rust_polar::MetadataValue;
/// assert_eq!(serde_json::to_value(MetadataValue::Boolean(true))?, true);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MetadataValue {
    /// A JSON string.
    String(String),
    /// A signed JSON integer.
    Integer(i64),
    /// A JSON boolean.
    Boolean(bool),
}

/// Parameters for a new checkout session.
///
/// ```
/// use laravel_rust_polar::CreateCheckoutRequest;
/// let request = CreateCheckoutRequest::new(["product-example", "product-other"]);
/// ```
#[derive(Clone, Serialize)]
#[must_use]
pub struct CreateCheckoutRequest {
    products: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    external_customer_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    customer_email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    customer_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    success_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    return_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    allow_discount_codes: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    discount_id: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    metadata: BTreeMap<String, MetadataValue>,
}

impl CreateCheckoutRequest {
    /// Create a request with an ordered list of product IDs. Polar selects the first initially.
    ///
    /// ```
    /// let request = laravel_rust_polar::CreateCheckoutRequest::new(["product-example"]);
    /// ```
    pub fn new(products: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            products: products.into_iter().map(Into::into).collect(),
            external_customer_id: None,
            customer_email: None,
            customer_name: None,
            success_url: None,
            return_url: None,
            allow_discount_codes: None,
            discount_id: None,
            metadata: BTreeMap::new(),
        }
    }

    /// Create a request for one product.
    ///
    /// ```
    /// let request = laravel_rust_polar::CreateCheckoutRequest::single_product("product-example");
    /// ```
    pub fn single_product(product_id: impl Into<String>) -> Self {
        Self::new([product_id])
    }

    /// Set the customer ID used by your application.
    ///
    /// ```
    /// # use laravel_rust_polar::CreateCheckoutRequest;
    /// let request = CreateCheckoutRequest::single_product("product-example")
    ///     .with_external_customer_id("customer-example");
    /// ```
    pub fn with_external_customer_id(mut self, value: impl Into<String>) -> Self {
        self.external_customer_id = Some(value.into());
        self
    }

    /// Prefill the customer email address.
    ///
    /// ```
    /// # use laravel_rust_polar::CreateCheckoutRequest;
    /// let request = CreateCheckoutRequest::single_product("product-example")
    ///     .with_customer_email("customer@example.test");
    /// ```
    pub fn with_customer_email(mut self, value: impl Into<String>) -> Self {
        self.customer_email = Some(value.into());
        self
    }

    /// Prefill the customer name.
    ///
    /// ```
    /// # use laravel_rust_polar::CreateCheckoutRequest;
    /// let request = CreateCheckoutRequest::single_product("product-example")
    ///     .with_customer_name("Jane Van Placeholder");
    /// ```
    pub fn with_customer_name(mut self, value: impl Into<String>) -> Self {
        self.customer_name = Some(value.into());
        self
    }

    /// Set the post-payment URL. The URL may include a `{CHECKOUT_ID}` placeholder.
    ///
    /// ```
    /// # use laravel_rust_polar::CreateCheckoutRequest;
    /// let request = CreateCheckoutRequest::single_product("product-example")
    ///     .with_success_url("https://example.test/success?checkout_id={CHECKOUT_ID}");
    /// ```
    pub fn with_success_url(mut self, value: impl Into<String>) -> Self {
        self.success_url = Some(value.into());
        self
    }

    /// Set the URL for returning from checkout.
    ///
    /// ```
    /// # use laravel_rust_polar::CreateCheckoutRequest;
    /// let request = CreateCheckoutRequest::single_product("product-example")
    ///     .with_return_url("https://example.test/account");
    /// ```
    pub fn with_return_url(mut self, value: impl Into<String>) -> Self {
        self.return_url = Some(value.into());
        self
    }

    /// Choose whether customers can enter discount codes.
    ///
    /// ```
    /// # use laravel_rust_polar::CreateCheckoutRequest;
    /// let request = CreateCheckoutRequest::single_product("product-example")
    ///     .with_allow_discount_codes(false);
    /// ```
    pub fn with_allow_discount_codes(mut self, value: bool) -> Self {
        self.allow_discount_codes = Some(value);
        self
    }

    /// Apply a discount by its Polar ID.
    ///
    /// ```
    /// # use laravel_rust_polar::CreateCheckoutRequest;
    /// let request = CreateCheckoutRequest::single_product("product-example")
    ///     .with_discount_id("discount-example");
    /// ```
    pub fn with_discount_id(mut self, value: impl Into<String>) -> Self {
        self.discount_id = Some(value.into());
        self
    }

    /// Set a metadata value, replacing any previous value for the same key.
    ///
    /// ```
    /// use laravel_rust_polar::{CreateCheckoutRequest, MetadataValue};
    /// let request = CreateCheckoutRequest::single_product("product-example")
    ///     .with_metadata("example", MetadataValue::Boolean(true));
    /// ```
    pub fn with_metadata(mut self, key: impl Into<String>, value: MetadataValue) -> Self {
        self.metadata.insert(key.into(), value);
        self
    }

    pub(crate) fn validate(&self) -> Result<(), PolarError> {
        if self.products.is_empty() || self.products.iter().any(|id| id.trim().is_empty()) {
            return Err(PolarError::InvalidRequest { field: "products" });
        }
        if let Some(raw) = &self.success_url {
            parse_http_url(&raw.replace("{CHECKOUT_ID}", "checkout-id"), "success_url")?;
        }
        validate_return_url(self.return_url.as_deref())
    }
}

/// A checkout session created by Polar.
///
/// ```
/// use laravel_rust_polar::CheckoutSession;
/// let session: CheckoutSession = serde_json::from_str(
///     r#"{"id":"checkout-example","url":"https://example.test/checkout","status":"open"}"#,
/// )?;
/// assert_eq!(session.status, "open");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Deserialize)]
pub struct CheckoutSession {
    /// Polar checkout session ID.
    pub id: String,
    /// Hosted checkout URL.
    pub url: String,
    /// Credential used to update or complete this checkout.
    pub client_secret: Option<String>,
    /// Status reported by Polar.
    pub status: String,
    /// Polar customer ID, when associated.
    pub customer_id: Option<String>,
    /// Customer ID used by your application.
    pub external_customer_id: Option<String>,
    /// Configured post-payment URL.
    pub success_url: Option<String>,
    /// Expiration timestamp as returned by Polar.
    pub expires_at: Option<String>,
    /// Amount before discounts and taxes, in minor currency units.
    pub amount: Option<i64>,
    /// Currency code reported by Polar.
    pub currency: Option<String>,
}

impl fmt::Debug for CheckoutSession {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CheckoutSession")
            .field("id", &self.id)
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

/// The identifier used to look up a customer for a portal session.
///
/// ```
/// use laravel_rust_polar::CustomerIdentifier;
/// let identifier = CustomerIdentifier::ExternalCustomerId("customer-example".into());
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[non_exhaustive]
#[serde(rename_all = "snake_case")]
pub enum CustomerIdentifier {
    /// The customer ID issued by Polar.
    CustomerId(String),
    /// The customer ID used by your application.
    ExternalCustomerId(String),
}

/// Parameters for a new customer portal session.
///
/// ```
/// use laravel_rust_polar::CreateCustomerSessionRequest;
/// let request = CreateCustomerSessionRequest::for_customer_id("customer-example");
/// ```
#[derive(Clone, Serialize)]
#[must_use]
pub struct CreateCustomerSessionRequest {
    #[serde(flatten)]
    identifier: CustomerIdentifier,
    #[serde(skip_serializing_if = "Option::is_none")]
    return_url: Option<String>,
}

impl CreateCustomerSessionRequest {
    /// Identify the customer by their Polar customer ID.
    ///
    /// ```
    /// use laravel_rust_polar::CreateCustomerSessionRequest;
    /// let request = CreateCustomerSessionRequest::for_customer_id("customer-example");
    /// ```
    pub fn for_customer_id(id: impl Into<String>) -> Self {
        Self {
            identifier: CustomerIdentifier::CustomerId(id.into()),
            return_url: None,
        }
    }

    /// Identify the customer by the ID used by your application.
    ///
    /// ```
    /// use laravel_rust_polar::CreateCustomerSessionRequest;
    /// let request = CreateCustomerSessionRequest::for_external_customer_id("customer-example");
    /// ```
    pub fn for_external_customer_id(id: impl Into<String>) -> Self {
        Self {
            identifier: CustomerIdentifier::ExternalCustomerId(id.into()),
            return_url: None,
        }
    }

    /// Set the URL for returning from the customer portal.
    ///
    /// ```
    /// use laravel_rust_polar::CreateCustomerSessionRequest;
    /// let request = CreateCustomerSessionRequest::for_customer_id("customer-example")
    ///     .with_return_url("https://example.test/account");
    /// ```
    pub fn with_return_url(mut self, url: impl Into<String>) -> Self {
        self.return_url = Some(url.into());
        self
    }

    pub(crate) fn validate(&self) -> Result<(), PolarError> {
        let (id, field) = match &self.identifier {
            CustomerIdentifier::CustomerId(id) => (id, "customer_id"),
            CustomerIdentifier::ExternalCustomerId(id) => (id, "external_customer_id"),
        };
        if id.trim().is_empty() {
            return Err(PolarError::InvalidRequest { field });
        }
        validate_return_url(self.return_url.as_deref())
    }
}

fn validate_return_url(raw: Option<&str>) -> Result<(), PolarError> {
    if let Some(raw) = raw {
        parse_http_url(raw, "return_url")?;
    }
    Ok(())
}

/// A customer portal session created by Polar.
///
/// ```
/// use laravel_rust_polar::CustomerSession;
/// let session: CustomerSession = serde_json::from_str(r#"{
///     "id":"session-example","token":"example-token","customer_id":"customer-example",
///     "customer_portal_url":"https://example.test/portal"
/// }"#)?;
/// assert_eq!(session.id, "session-example");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Deserialize)]
pub struct CustomerSession {
    /// Polar customer session ID.
    pub id: String,
    /// Authentication credential for the session.
    pub token: String,
    /// Expiration timestamp as returned by Polar.
    pub expires_at: Option<String>,
    /// URL granting the customer access to the portal session.
    pub customer_portal_url: String,
    /// Polar customer ID.
    pub customer_id: String,
}

impl fmt::Debug for CustomerSession {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CustomerSession")
            .field("id", &self.id)
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}
