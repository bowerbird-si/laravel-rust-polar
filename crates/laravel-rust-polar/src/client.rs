use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use serde::Serialize;
use serde::de::DeserializeOwned;
use url::Url;

use crate::{
    CheckoutSession, CreateCheckoutRequest, CreateCustomerSessionRequest, CustomerSession, PolarError,
};

/// Built-in Polar API environments.
///
/// ```
/// use laravel_rust_polar::{PolarClient, PolarEnvironment};
/// let client = PolarClient::builder("example-token").with_environment(PolarEnvironment::Sandbox);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum PolarEnvironment {
    /// The live API at `https://api.polar.sh`.
    #[default]
    Production,
    /// The test API at `https://sandbox-api.polar.sh`.
    Sandbox,
}

impl PolarEnvironment {
    fn base_url(self) -> &'static str {
        match self {
            Self::Production => "https://api.polar.sh",
            Self::Sandbox => "https://sandbox-api.polar.sh",
        }
    }
}

/// A reusable asynchronous client for Polar checkout and customer sessions.
///
/// ```
/// let client = laravel_rust_polar::PolarClient::sandbox("example-token")?;
/// # Ok::<(), laravel_rust_polar::PolarError>(())
/// ```
#[derive(Clone)]
pub struct PolarClient {
    http: reqwest::Client,
    base_url: Url,
    max_response_bytes: usize,
}

impl fmt::Debug for PolarClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PolarClient")
            .field("max_response_bytes", &self.max_response_bytes)
            .finish_non_exhaustive()
    }
}

/// Configures a [`PolarClient`]. Input validation takes place in [`Self::build`].
///
/// ```
/// let client = laravel_rust_polar::PolarClient::builder("example-token")
///     .with_max_response_bytes(64 * 1024)
///     .build()?;
/// # Ok::<(), laravel_rust_polar::PolarError>(())
/// ```
#[must_use]
pub struct PolarClientBuilder {
    access_token: String,
    environment: PolarEnvironment,
    base_url: Option<(String, bool)>,
    api_version: Option<String>,
    timeout: Duration,
    connect_timeout: Duration,
    max_response_bytes: usize,
}

impl fmt::Debug for PolarClientBuilder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PolarClientBuilder")
            .field("environment", &self.environment)
            .field("timeout", &self.timeout)
            .field("connect_timeout", &self.connect_timeout)
            .field("max_response_bytes", &self.max_response_bytes)
            .finish_non_exhaustive()
    }
}

impl PolarClientBuilder {
    /// Select the built-in API used when there is no explicit base URL.
    ///
    /// ```
    /// # use laravel_rust_polar::{PolarClient, PolarEnvironment};
    /// let builder = PolarClient::builder("example-token").with_environment(PolarEnvironment::Sandbox);
    /// ```
    pub fn with_environment(mut self, environment: PolarEnvironment) -> Self {
        self.environment = environment;
        self
    }

    /// Override the API base URL with an HTTPS URL without userinfo, query, or fragment.
    ///
    /// ```
    /// # use laravel_rust_polar::PolarClient;
    /// let builder = PolarClient::builder("example-token").with_base_url("https://api.example.test");
    /// ```
    pub fn with_base_url(mut self, url: &str) -> Self {
        self.base_url = Some((url.to_owned(), false));
        self
    }

    /// Override the API base URL for local tests, allowing HTTP on `127.0.0.1`,
    /// `[::1]`, or `localhost`. Plaintext connections bypass proxies.
    ///
    /// ```
    /// # use laravel_rust_polar::PolarClient;
    /// let builder = PolarClient::builder("example-token")
    ///     .with_insecure_loopback_base_url("http://127.0.0.1:8080");
    /// ```
    pub fn with_insecure_loopback_base_url(mut self, url: &str) -> Self {
        self.base_url = Some((url.to_owned(), true));
        self
    }

    /// Set the optional `Polar-Version` request header using visible ASCII characters.
    ///
    /// ```
    /// # use laravel_rust_polar::PolarClient;
    /// let builder = PolarClient::builder("example-token").with_api_version("2026-01-01");
    /// ```
    pub fn with_api_version(mut self, version: impl Into<String>) -> Self {
        self.api_version = Some(version.into());
        self
    }

    /// Set the total request timeout, including reading the body. The default is 15 seconds.
    ///
    /// ```
    /// # use laravel_rust_polar::PolarClient;
    /// use std::time::Duration;
    /// let builder = PolarClient::builder("example-token").with_timeout(Duration::from_secs(10));
    /// ```
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Set the connection timeout. The default is five seconds.
    ///
    /// ```
    /// # use laravel_rust_polar::PolarClient;
    /// use std::time::Duration;
    /// let builder = PolarClient::builder("example-token")
    ///     .with_connect_timeout(Duration::from_secs(2));
    /// ```
    pub fn with_connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// Limit successful response bodies to this many bytes, inclusive. The default is 1 MiB.
    ///
    /// ```
    /// # use laravel_rust_polar::PolarClient;
    /// let builder = PolarClient::builder("example-token").with_max_response_bytes(4096);
    /// ```
    pub fn with_max_response_bytes(mut self, max_bytes: usize) -> Self {
        self.max_response_bytes = max_bytes;
        self
    }

    /// Validate the configuration and construct a client with redirects disabled.
    ///
    /// ```
    /// let client = laravel_rust_polar::PolarClient::builder("example-token").build()?;
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn build(self) -> Result<PolarClient, PolarError> {
        let (raw_url, allow_loopback) = self
            .base_url
            .as_ref()
            .map_or((self.environment.base_url(), false), |(url, allow_loopback)| {
                (url.as_str(), *allow_loopback)
            });
        let base_url = parse_base_url(raw_url, allow_loopback)?;
        if self.max_response_bytes == 0 {
            return Err(PolarError::InvalidResponseLimit);
        }
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, bearer_header(&self.access_token)?);
        if let Some(version) = &self.api_version {
            if version.is_empty() || !version.bytes().all(|byte| byte.is_ascii_graphic()) {
                return Err(PolarError::InvalidApiVersion);
            }
            let value = HeaderValue::from_str(version).map_err(|_| PolarError::InvalidApiVersion)?;
            headers.insert("polar-version", value);
        }

        let mut http = reqwest::Client::builder()
            .default_headers(headers)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(self.timeout)
            .connect_timeout(self.connect_timeout);
        if base_url.scheme() == "http" {
            http = http.no_proxy().resolve_to_addrs(
                "localhost",
                &[
                    SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
                    SocketAddr::from((Ipv6Addr::LOCALHOST, 0)),
                ],
            );
        }
        Ok(PolarClient {
            http: http.build().map_err(|_| PolarError::ClientSetup)?,
            base_url,
            max_response_bytes: self.max_response_bytes,
        })
    }
}

impl PolarClient {
    /// Create a production client with default settings.
    ///
    /// ```
    /// let client = laravel_rust_polar::PolarClient::new("example-token")?;
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn new(access_token: impl Into<String>) -> Result<Self, PolarError> {
        Self::builder(access_token).build()
    }

    /// Create a sandbox client with default settings.
    ///
    /// ```
    /// let client = laravel_rust_polar::PolarClient::sandbox("example-token")?;
    /// # Ok::<(), laravel_rust_polar::PolarError>(())
    /// ```
    pub fn sandbox(access_token: impl Into<String>) -> Result<Self, PolarError> {
        Self::builder(access_token)
            .with_environment(PolarEnvironment::Sandbox)
            .build()
    }

    /// Start configuring a client. The default environment is production.
    ///
    /// ```
    /// let builder = laravel_rust_polar::PolarClient::builder("example-token");
    /// ```
    pub fn builder(access_token: impl Into<String>) -> PolarClientBuilder {
        PolarClientBuilder {
            access_token: access_token.into(),
            environment: PolarEnvironment::Production,
            base_url: None,
            api_version: None,
            timeout: Duration::from_secs(15),
            connect_timeout: Duration::from_secs(5),
            max_response_bytes: 1_048_576,
        }
    }

    /// Validate and submit a checkout session request.
    ///
    /// ```
    /// # use laravel_rust_polar::{CreateCheckoutRequest, PolarClient, PolarError};
    /// async fn checkout(client: &PolarClient) -> Result<String, PolarError> {
    ///     let request = CreateCheckoutRequest::single_product("product-example");
    ///     Ok(client.create_checkout_session(&request).await?.url)
    /// }
    /// ```
    pub async fn create_checkout_session(
        &self,
        request: &CreateCheckoutRequest,
    ) -> Result<CheckoutSession, PolarError> {
        request.validate()?;
        self.post("/v1/checkouts/", request).await
    }

    /// Validate and submit a customer portal session request.
    ///
    /// ```
    /// # use laravel_rust_polar::{CreateCustomerSessionRequest, PolarClient, PolarError};
    /// async fn portal(client: &PolarClient) -> Result<String, PolarError> {
    ///     let request = CreateCustomerSessionRequest::for_external_customer_id("customer-example");
    ///     Ok(client.create_customer_session(&request).await?.customer_portal_url)
    /// }
    /// ```
    pub async fn create_customer_session(
        &self,
        request: &CreateCustomerSessionRequest,
    ) -> Result<CustomerSession, PolarError> {
        request.validate()?;
        self.post("/v1/customer-sessions/", request).await
    }

    async fn post<T: DeserializeOwned>(&self, path: &str, request: &impl Serialize) -> Result<T, PolarError> {
        let mut url = self.base_url.clone();
        url.set_path(path);
        let mut response = self
            .http
            .post(url)
            .json(request)
            .send()
            .await
            .map_err(|_| PolarError::Transport)?;
        let status = response.status();
        if !status.is_success() {
            return Err(PolarError::ApiStatus {
                status: status.as_u16(),
            });
        }

        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| PolarError::Transport)? {
            if chunk.len() > self.max_response_bytes - body.len() {
                return Err(PolarError::ResponseTooLarge {
                    max_bytes: self.max_response_bytes,
                });
            }
            body.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&body).map_err(|_| PolarError::InvalidJson)
    }
}

fn bearer_header(token: &str) -> Result<HeaderValue, PolarError> {
    if token.trim().is_empty() || token.bytes().any(|byte| byte.is_ascii_control()) {
        return Err(PolarError::InvalidAccessToken);
    }
    let mut value =
        HeaderValue::from_str(&format!("Bearer {token}")).map_err(|_| PolarError::InvalidAccessToken)?;
    value.set_sensitive(true);
    Ok(value)
}

fn parse_base_url(raw: &str, allow_loopback: bool) -> Result<Url, PolarError> {
    let invalid = PolarError::InvalidUrl { field: "base_url" };
    let (url, authority) = parse_http_url(raw, "base_url")?;
    if authority.contains('@') || url.query().is_some() || url.fragment().is_some() {
        return Err(invalid);
    }
    if url.scheme() == "https" {
        return Ok(url);
    }
    // Compare the input host as well as relying on URL parsing, which accepts aliases
    // such as integer and octal IPv4 addresses.
    let loopback = ["127.0.0.1", "[::1]", "localhost"].iter().any(|host| {
        authority
            .get(..host.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(host))
            && matches!(authority.as_bytes().get(host.len()), None | Some(b':'))
    });
    if allow_loopback && loopback {
        return Ok(url);
    }
    Err(invalid)
}

pub(crate) fn parse_http_url<'a>(raw: &'a str, field: &'static str) -> Result<(Url, &'a str), PolarError> {
    let invalid = || PolarError::InvalidUrl { field };
    if raw
        .chars()
        .any(|ch| ch.is_control() || ch.is_whitespace() || ch == '\\')
    {
        return Err(invalid());
    }
    let (scheme, rest) = raw.split_once("://").ok_or_else(invalid)?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return Err(invalid());
    }
    let authority = rest
        .split(['/', '?', '#'])
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(invalid)?;
    let url = Url::parse(raw).map_err(|_| invalid())?;
    if !url.has_host() {
        return Err(invalid());
    }
    Ok((url, authority))
}
