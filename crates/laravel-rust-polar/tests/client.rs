//! Test request construction and response handling against loopback servers.
#![allow(clippy::unwrap_used, reason = "invalid fixtures should fail their tests")]

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::{any, post};
use axum::{Json, Router};
use laravel_rust_polar::{
    CheckoutSession, CreateCheckoutRequest, CreateCustomerSessionRequest, CustomerSession, MetadataValue,
    PolarClient, PolarError,
};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

const CHECKOUT_PATH: &str = "/v1/checkouts/";
const CUSTOMER_PATH: &str = "/v1/customer-sessions/";
const TOKEN: &str = "example-test-access-token";
const CHECKOUT: &str = r#"{"id":"checkout-example","url":"https://example.test/checkout","status":"open"}"#;

struct MockApi {
    address: SocketAddr,
    task: JoinHandle<()>,
}

impl MockApi {
    async fn serve(router: Router) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        Self {
            address: listener.local_addr().unwrap(),
            task: tokio::spawn(async move { axum::serve(listener, router).await.unwrap() }),
        }
    }

    fn client(&self) -> PolarClient {
        PolarClient::builder(TOKEN)
            .with_insecure_loopback_base_url(&format!("http://{}", self.address))
            .with_api_version("2026-01-01")
            .build()
            .unwrap()
    }
}

impl Drop for MockApi {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[tokio::test]
async fn creates_checkout_with_headers_and_all_request_fields() {
    let mock = MockApi::serve(Router::new().route(
        CHECKOUT_PATH,
        post(|headers: HeaderMap, Json(body): Json<Value>| async move {
            assert_eq!(headers[header::AUTHORIZATION], format!("Bearer {TOKEN}"));
            assert_eq!(headers["polar-version"], "2026-01-01");
            assert_eq!(
                body,
                json!({
                    "products": ["product-example", "product-other"],
                    "external_customer_id": "customer-example",
                    "customer_email": "customer@example.test",
                    "customer_name": "Jane Van Placeholder",
                    "success_url": "https://example.test/success?checkout_id={CHECKOUT_ID}",
                    "return_url": "http://example.test/account",
                    "allow_discount_codes": false,
                    "discount_id": "discount-example",
                    "metadata": {"text": "example", "number": -2, "flag": true}
                }),
            );
            (
                StatusCode::CREATED,
                Json(json!({
                    "id": "checkout-example",
                    "url": "https://example.test/checkout",
                    "client_secret": "example-checkout-secret",
                    "status": "open",
                    "customer_id": "customer-polar",
                    "external_customer_id": "customer-example",
                    "success_url": "https://example.test/success",
                    "expires_at": "2026-01-01T00:00:00Z",
                    "amount": 2000,
                    "currency": "usd",
                    "future_field": true
                })),
            )
        }),
    ))
    .await;

    let request = CreateCheckoutRequest::new(["product-example", "product-other"])
        .with_external_customer_id("customer-example")
        .with_customer_email("customer@example.test")
        .with_customer_name("Jane Van Placeholder")
        .with_success_url("https://example.test/success?checkout_id={CHECKOUT_ID}")
        .with_return_url("http://example.test/account")
        .with_allow_discount_codes(false)
        .with_discount_id("discount-example")
        .with_metadata("text", MetadataValue::String("example".into()))
        .with_metadata("number", MetadataValue::Integer(-2))
        .with_metadata("flag", MetadataValue::Boolean(true));
    let checkout = mock.client().create_checkout_session(&request).await.unwrap();
    assert_eq!(checkout.amount, Some(2000));
    assert_eq!(checkout.client_secret.as_deref(), Some("example-checkout-secret"));
    assert_eq!(checkout.currency.as_deref(), Some("usd"));
}

#[tokio::test]
async fn creates_customer_session_with_either_identifier() {
    let mock = MockApi::serve(Router::new().route(
        CUSTOMER_PATH,
        post(|Json(body): Json<Value>| async move {
            let expected = if body.get("customer_id").is_some() {
                json!({"customer_id": "customer-example"})
            } else {
                json!({
                    "external_customer_id": "customer-example",
                    "return_url": "https://example.test/account"
                })
            };
            assert_eq!(body, expected);
            Json(json!({
                "id": "session-example",
                "token": "example-session-token",
                "customer_id": "customer-example",
                "customer_portal_url": "https://example.test/portal"
            }))
        }),
    ))
    .await;

    let client = mock.client();
    let requests = [
        CreateCustomerSessionRequest::for_customer_id("customer-example"),
        CreateCustomerSessionRequest::for_external_customer_id("customer-example")
            .with_return_url("https://example.test/account"),
    ];
    for request in requests {
        let session = client.create_customer_session(&request).await.unwrap();
        assert_eq!(session.customer_id, "customer-example");
        assert_eq!(session.expires_at, None);
    }
}

#[tokio::test]
async fn rejects_invalid_requests_before_connecting() {
    let client = PolarClient::new(TOKEN).unwrap();
    let checkout = [
        CreateCheckoutRequest::new(Vec::<String>::new()),
        CreateCheckoutRequest::new(["product-example", " \t"]),
        CreateCheckoutRequest::single_product("product-example").with_success_url("https:/relative"),
        CreateCheckoutRequest::single_product("product-example").with_success_url("https://example.test/\n"),
        CreateCheckoutRequest::single_product("product-example").with_return_url("//example.test/"),
    ];
    for request in checkout {
        assert!(matches!(
            client.create_checkout_session(&request).await,
            Err(PolarError::InvalidRequest { .. } | PolarError::InvalidUrl { .. })
        ));
    }
    let customers = [
        CreateCustomerSessionRequest::for_customer_id(" "),
        CreateCustomerSessionRequest::for_external_customer_id(""),
        CreateCustomerSessionRequest::for_customer_id("customer-example").with_return_url("file:///example"),
    ];
    for request in customers {
        assert!(matches!(
            client.create_customer_session(&request).await,
            Err(PolarError::InvalidRequest { .. } | PolarError::InvalidUrl { .. })
        ));
    }
}

#[tokio::test]
async fn redirect_does_not_contact_a_second_origin() {
    let hits = Arc::new(AtomicUsize::new(0));
    let receiver_hits = hits.clone();
    let receiver = MockApi::serve(Router::new().route(
        "/receive",
        any(move || async move {
            receiver_hits.fetch_add(1, Ordering::Relaxed);
            StatusCode::OK
        }),
    ))
    .await;
    let location = format!("http://{}/receive", receiver.address);
    let redirect = MockApi::serve(Router::new().route(
        CHECKOUT_PATH,
        post(move || async move { (StatusCode::TEMPORARY_REDIRECT, [(header::LOCATION, location)]) }),
    ))
    .await;

    let result = redirect
        .client()
        .create_checkout_session(&CreateCheckoutRequest::single_product("product-example"))
        .await;
    assert!(matches!(result, Err(PolarError::ApiStatus { status: 307 })));
    assert_eq!(hits.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn response_cap_accepts_exact_size_and_rejects_larger_body() {
    let mock = MockApi::serve(Router::new().route(
        CHECKOUT_PATH,
        post(|headers: HeaderMap, Json(body): Json<Value>| async move {
            assert!(!headers.contains_key("polar-version"));
            assert_eq!(body, json!({"products": ["product-example"]}));
            CHECKOUT
        }),
    ))
    .await;
    let builder = || {
        PolarClient::builder(TOKEN)
            .with_insecure_loopback_base_url(&format!("http://localhost:{}", mock.address.port()))
    };
    let request = CreateCheckoutRequest::single_product("product-example");
    let session = builder()
        .with_max_response_bytes(CHECKOUT.len())
        .build()
        .unwrap()
        .create_checkout_session(&request)
        .await
        .unwrap();
    assert_eq!(session.id, "checkout-example");
    let max = CHECKOUT.len() - 1;
    let result = builder()
        .with_max_response_bytes(max)
        .build()
        .unwrap()
        .create_checkout_session(&request)
        .await;
    assert!(matches!(result, Err(PolarError::ResponseTooLarge { max_bytes }) if max_bytes == max));
}

#[tokio::test]
async fn oversized_chunked_response_returns_before_end_of_stream() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = MockApi {
        address,
        task: tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\n1234\r\n4\r\n5678\r\n")
                .await
                .unwrap();
            std::future::pending::<()>().await;
        }),
    };
    let client = PolarClient::builder(TOKEN)
        .with_insecure_loopback_base_url(&format!("http://{}", server.address))
        .with_max_response_bytes(7)
        .with_timeout(Duration::from_secs(3))
        .build()
        .unwrap();
    let result = client
        .create_checkout_session(&CreateCheckoutRequest::single_product("product-example"))
        .await;
    assert!(matches!(
        result,
        Err(PolarError::ResponseTooLarge { max_bytes: 7 })
    ));
}

#[tokio::test]
async fn distinguishes_http_errors_and_malformed_json_without_exposing_bodies() {
    let mock = MockApi::serve(
        Router::new()
            .route(
                CHECKOUT_PATH,
                post(|| async { (StatusCode::UNAUTHORIZED, TOKEN) }),
            )
            .route(CUSTOMER_PATH, post(|| async { "{invalid" })),
    )
    .await;
    let client = mock.client();
    let error = client
        .create_checkout_session(&CreateCheckoutRequest::single_product("product-example"))
        .await
        .unwrap_err();
    assert!(matches!(error, PolarError::ApiStatus { status: 401 }));
    assert!(!format!("{error} {error:?}").contains(TOKEN));
    let result = client
        .create_customer_session(&CreateCustomerSessionRequest::for_customer_id("customer-example"))
        .await;
    assert!(matches!(result, Err(PolarError::InvalidJson)));
}

#[test]
fn rejects_blank_tokens_controls_invalid_versions_and_zero_cap() {
    for token in ["", " \u{2003}", "token\0", "token\r", "token\n", "token\u{7f}"] {
        assert!(matches!(
            PolarClient::new(token),
            Err(PolarError::InvalidAccessToken)
        ));
    }
    for version in ["", " ", "v 1", "v\n1", "v\t1", "é"] {
        assert!(matches!(
            PolarClient::builder(TOKEN).with_api_version(version).build(),
            Err(PolarError::InvalidApiVersion)
        ));
    }
    assert!(matches!(
        PolarClient::builder(TOKEN).with_max_response_bytes(0).build(),
        Err(PolarError::InvalidResponseLimit)
    ));
}

#[test]
fn validates_raw_base_url_and_loopback_hosts() {
    for url in [
        "http://127.0.0.1",
        "https:///example.test",
        "https://",
        "https://user:pass@example.test",
        "https://@example.test",
        "https://example.test?",
        "https://example.test#",
        "https://example.test\n",
    ] {
        assert!(
            matches!(
                PolarClient::builder(TOKEN).with_base_url(url).build(),
                Err(PolarError::InvalidUrl { field: "base_url" })
            ),
            "{url:?}"
        );
    }
    for url in [
        "http://127.0.0.2",
        "http://127.1",
        "http://2130706433",
        "http://%6cocalhost",
        "http://localhost.",
        "http://localhost.example.test",
        "http://localhost@example.test",
        "http://[::ffff:127.0.0.1]",
        "http://127.0.0.1/?q=test",
        "http://localhost/#fragment",
    ] {
        assert!(
            matches!(
                PolarClient::builder(TOKEN)
                    .with_insecure_loopback_base_url(url)
                    .build(),
                Err(PolarError::InvalidUrl { field: "base_url" })
            ),
            "{url:?}"
        );
    }
    for url in ["http://[::1]:8080", "http://127.0.0.1:8080", "http://localhost"] {
        assert!(
            PolarClient::builder(TOKEN)
                .with_insecure_loopback_base_url(url)
                .build()
                .is_ok()
        );
    }
    assert!(
        PolarClient::builder(TOKEN)
            .with_base_url("https://api.example.test")
            .build()
            .is_ok()
    );
}

#[test]
fn credential_fields_are_omitted_from_debug() {
    let builder = PolarClient::builder(TOKEN);
    assert!(!format!("{builder:?}").contains(TOKEN));
    assert!(!format!("{:?}", builder.build().unwrap()).contains(TOKEN));
    let checkout: CheckoutSession = serde_json::from_value(json!({
        "id":"checkout-example","url":"https://example.test/example-checkout-secret",
        "status":"open","client_secret":"example-checkout-secret",
    }))
    .unwrap();
    assert!(!format!("{checkout:?}").contains("example-checkout-secret"));
    let customer: CustomerSession = serde_json::from_value(json!({
        "id":"session-example","token":"example-session-token","customer_id":"customer-example",
        "customer_portal_url":"https://example.test/example-portal-secret"
    }))
    .unwrap();
    let debug = format!("{customer:?}");
    assert!(!debug.contains("example-session-token"));
    assert!(!debug.contains("example-portal-secret"));
}
