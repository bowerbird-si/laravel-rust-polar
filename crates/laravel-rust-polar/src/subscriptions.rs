use std::collections::BTreeMap;

use crate::{PolarError, PolarWebhookEvent};

/// The state of a subscription, preserving status strings added by Polar.
///
/// ```
/// use laravel_rust_polar::SubscriptionStatus;
/// assert!(SubscriptionStatus::Revoked.is_inactive());
/// assert_eq!(SubscriptionStatus::PastDue.as_str(), "past_due");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SubscriptionStatus {
    /// The subscription is awaiting activation.
    Incomplete,
    /// The subscription expired before activation.
    IncompleteExpired,
    /// The subscription is in its trial period.
    Trialing,
    /// The subscription is active.
    Active,
    /// The subscription has an overdue payment.
    PastDue,
    /// The subscription was canceled.
    Canceled,
    /// The subscription is unpaid.
    Unpaid,
    /// The subscription is paused.
    Paused,
    /// The subscription was revoked.
    Revoked,
    /// The raw status, or an empty string when the event supplies none.
    Unknown(String),
}

impl SubscriptionStatus {
    /// Return the Polar status string.
    ///
    /// ```
    /// use laravel_rust_polar::SubscriptionStatus;
    /// assert_eq!(SubscriptionStatus::IncompleteExpired.as_str(), "incomplete_expired");
    /// ```
    pub fn as_str(&self) -> &str {
        match self {
            Self::Incomplete => "incomplete",
            Self::IncompleteExpired => "incomplete_expired",
            Self::Trialing => "trialing",
            Self::Active => "active",
            Self::PastDue => "past_due",
            Self::Canceled => "canceled",
            Self::Unpaid => "unpaid",
            Self::Paused => "paused",
            Self::Revoked => "revoked",
            Self::Unknown(raw) => raw,
        }
    }

    /// Report whether tier mapping uses the configured inactive tier for this status.
    ///
    /// ```
    /// use laravel_rust_polar::SubscriptionStatus;
    /// assert!(SubscriptionStatus::Unpaid.is_inactive());
    /// assert!(!SubscriptionStatus::Canceled.is_inactive());
    /// ```
    pub fn is_inactive(&self) -> bool {
        matches!(
            self,
            Self::Revoked | Self::Paused | Self::IncompleteExpired | Self::Unpaid
        )
    }

    fn from_status(raw: String) -> Self {
        match raw.as_str() {
            "incomplete" => Self::Incomplete,
            "incomplete_expired" => Self::IncompleteExpired,
            "trialing" => Self::Trialing,
            "active" => Self::Active,
            "past_due" => Self::PastDue,
            "canceled" => Self::Canceled,
            "unpaid" => Self::Unpaid,
            "paused" => Self::Paused,
            "revoked" => Self::Revoked,
            _ => Self::Unknown(raw),
        }
    }
}

/// Configurable product-to-tier mapping and customer ID extraction.
///
/// ```
/// use laravel_rust_polar::ProductTierMap;
/// let map = ProductTierMap::new().map_product("product-example", "tier-example");
/// assert_eq!(map.tier_for_product("product-example"), Some("tier-example"));
/// ```
#[derive(Clone, Debug)]
#[must_use]
pub struct ProductTierMap {
    products: BTreeMap<String, String>,
    default_tier: Option<String>,
    inactive_tier: Option<String>,
    metadata_customer_keys: Vec<String>,
}

impl Default for ProductTierMap {
    fn default() -> Self {
        Self {
            products: BTreeMap::new(),
            default_tier: None,
            inactive_tier: None,
            metadata_customer_keys: vec!["user_id".to_owned(), "userId".to_owned()],
        }
    }
}

impl ProductTierMap {
    /// Create a map with no products or fallback tiers.
    ///
    /// ```
    /// let map = laravel_rust_polar::ProductTierMap::new();
    /// ```
    pub fn new() -> Self {
        Self::default()
    }

    /// Associate a product with a tier, replacing any previous mapping.
    ///
    /// ```
    /// let map = laravel_rust_polar::ProductTierMap::new()
    ///     .map_product("product-example", "tier-example");
    /// ```
    pub fn map_product(mut self, product_id: impl Into<String>, tier: impl Into<String>) -> Self {
        self.products.insert(product_id.into(), tier.into());
        self
    }

    /// Set the fallback for subscriptions whose product has no mapping.
    ///
    /// ```
    /// let map = laravel_rust_polar::ProductTierMap::new().with_default_tier("tier-example");
    /// ```
    pub fn with_default_tier(mut self, tier: impl Into<String>) -> Self {
        self.default_tier = Some(tier.into());
        self
    }

    /// Set the tier used for revoked, paused, unpaid, and expired incomplete subscriptions.
    ///
    /// ```
    /// let map = laravel_rust_polar::ProductTierMap::new().with_inactive_tier("tier-example");
    /// ```
    pub fn with_inactive_tier(mut self, tier: impl Into<String>) -> Self {
        self.inactive_tier = Some(tier.into());
        self
    }

    /// Replace the ordered metadata lookup keys. The defaults are `user_id` and `userId`.
    ///
    /// ```
    /// let map = laravel_rust_polar::ProductTierMap::new()
    ///     .with_metadata_customer_keys(["example_customer_id"]);
    /// ```
    pub fn with_metadata_customer_keys(mut self, keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.metadata_customer_keys = keys.into_iter().map(Into::into).collect();
        self
    }

    /// Look up the tier explicitly associated with a product.
    ///
    /// ```
    /// let map = laravel_rust_polar::ProductTierMap::new().with_default_tier("tier-example");
    /// assert_eq!(map.tier_for_product("product-example"), None);
    /// ```
    pub fn tier_for_product(&self, product_id: &str) -> Option<&str> {
        self.products.get(product_id).map(String::as_str)
    }

    /// Resolve status, customer IDs and tier from an authenticated subscription event.
    ///
    /// ```
    /// use laravel_rust_polar::{PolarWebhookEvent, ProductTierMap};
    /// let event = PolarWebhookEvent::parse(
    ///     br#"{"type":"subscription.active","data":{"id":"subscription-example"}}"#,
    /// )?;
    /// let sync = ProductTierMap::new().normalize_subscription(&event)?;
    /// assert_eq!(sync.external_id, "subscription-example");
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn normalize_subscription(
        &self,
        event: &PolarWebhookEvent,
    ) -> Result<NormalizedSubscriptionSync, PolarError> {
        let data = event.as_subscription()?;
        let status = match event.event_type.as_str() {
            "subscription.revoked" => SubscriptionStatus::Revoked,
            "subscription.paused" => SubscriptionStatus::Paused,
            "subscription.canceled" => SubscriptionStatus::Canceled,
            "subscription.active" => SubscriptionStatus::Active,
            "subscription.resumed" => match data.status.as_deref() {
                Some("trialing") => SubscriptionStatus::Trialing,
                Some(other) if other != "paused" && !other.is_empty() => {
                    SubscriptionStatus::from_status(other.to_owned())
                }
                _ => SubscriptionStatus::Active,
            },
            _ => SubscriptionStatus::from_status(data.status.unwrap_or_default()),
        };
        let tier = if status.is_inactive() {
            self.inactive_tier.clone()
        } else {
            data.product_id
                .as_deref()
                .and_then(|id| self.tier_for_product(id).map(str::to_owned))
                .or_else(|| self.default_tier.clone())
        };

        let customer_id = data.customer_id.or_else(|| data.customer.as_ref()?.id.clone());
        let external_customer_id = data
            .customer
            .and_then(|customer| customer.external_id)
            .or(data.external_customer_id)
            .or_else(|| {
                self.metadata_customer_keys.iter().find_map(|key| {
                    data.metadata
                        .get(key)?
                        .as_str()
                        .filter(|id| !id.is_empty())
                        .map(str::to_owned)
                })
            });

        Ok(NormalizedSubscriptionSync {
            external_id: data.id,
            customer_id,
            external_customer_id,
            product_id: data.product_id,
            status,
            tier,
            current_period_end: data.current_period_end,
            cancel_at_period_end: data.cancel_at_period_end.unwrap_or_default(),
        })
    }
}

/// Subscription data ready to apply to an application's own records.
///
/// ```
/// # use laravel_rust_polar::{PolarWebhookEvent, ProductTierMap};
/// let event = PolarWebhookEvent::parse(
///     br#"{"type":"subscription.canceled","data":{"id":"subscription-example","cancel_at_period_end":true}}"#,
/// )?;
/// let sync = ProductTierMap::new().normalize_subscription(&event)?;
/// assert!(sync.cancel_at_period_end);
/// # Ok::<(), laravel_rust_polar::PolarError>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizedSubscriptionSync {
    /// Polar subscription ID.
    pub external_id: String,
    /// Polar customer ID.
    pub customer_id: Option<String>,
    /// Customer ID used by your application.
    pub external_customer_id: Option<String>,
    /// Polar product ID.
    pub product_id: Option<String>,
    /// Resolved subscription status.
    pub status: SubscriptionStatus,
    /// Tier selected by the configured product mapping and fallbacks.
    pub tier: Option<String>,
    /// End of the current billing period, as reported by Polar.
    pub current_period_end: Option<String>,
    /// Whether the subscription will cancel at period end. Defaults to false.
    pub cancel_at_period_end: bool,
}
