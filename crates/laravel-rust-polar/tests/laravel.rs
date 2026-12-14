//! Exercise the middleware and redirect helpers through Laravel 0.3.
#![cfg(feature = "laravel")]
#![allow(clippy::unwrap_used, reason = "invalid fixtures should fail their tests")]

use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt as _;
use laravel::Application;
use laravel_rust_polar::{
    CheckoutSession, CustomerSession, PolarError, PolarWebhookEvent, PolarWebhookVerifier, VerifiedWebhookId,
    VerifyPolarWebhook,
};
use serde_json::json;
use tower::ServiceExt as _;

const BODY: &[u8] = b"{ \"type\":\"subscription.active\", \"data\":{\"id\":\"subscription-example\"} }\n";
const ID: &str = "msg_example";
const PATH: &str = "/webhooks/polar";

fn receiver() -> (axum::Router, PolarWebhookVerifier) {
    let verifier = PolarWebhookVerifier::from_standard_secret("whsec_ZXhhbXBsZS1rZXk=").unwrap();
    let middleware = VerifyPolarWebhook::new(verifier.clone()).with_max_body_bytes(BODY.len());
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_routing(move |routing, _| {
            routing.routes(move |router| {
                router.post(PATH, receive).middleware(middleware);
            });
        })
        .create();
    (app.into_router(), verifier)
}

async fn receive(request: laravel::http::Request) -> (StatusCode, Vec<u8>) {
    assert_eq!(request.extension::<VerifiedWebhookId>().unwrap().as_str(), ID);
    let body = request.content().unwrap();
    assert_eq!(
        PolarWebhookEvent::parse(body).unwrap().event_type,
        "subscription.active"
    );
    (StatusCode::OK, body.to_vec())
}

fn signed(verifier: &PolarWebhookVerifier, body: &[u8], signed_bytes: &[u8]) -> Request<Body> {
    let stamp = i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()).unwrap();
    Request::post(PATH)
        .header(header::CONTENT_TYPE, "application/json")
        .header("webhook-id", ID)
        .header("webhook-timestamp", stamp.to_string())
        .header(
            "webhook-signature",
            verifier.sign(ID, stamp, signed_bytes).unwrap(),
        )
        .body(Body::from(body.to_vec()))
        .unwrap()
}

#[tokio::test]
async fn authenticated_route_receives_id_and_unchanged_body() {
    let (router, verifier) = receiver();
    let response = router.oneshot(signed(&verifier, BODY, BODY)).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body.as_ref(), BODY);
}

#[tokio::test]
async fn route_rejects_tampering_duplicate_headers_and_oversize() {
    let (router, verifier) = receiver();
    let tampered = signed(&verifier, b"{}", BODY);
    let mut duplicate = signed(&verifier, BODY, BODY);
    duplicate.headers_mut().append("webhook-id", ID.parse().unwrap());
    let oversized_body = vec![b' '; BODY.len() + 1];
    let oversized = signed(&verifier, &oversized_body, &oversized_body);

    for (request, status) in [
        (tampered, StatusCode::UNAUTHORIZED),
        (duplicate, StatusCode::UNAUTHORIZED),
        (oversized, StatusCode::PAYLOAD_TOO_LARGE),
    ] {
        assert_eq!(router.clone().oneshot(request).await.unwrap().status(), status);
    }
}

fn checkout(url: &str) -> CheckoutSession {
    serde_json::from_value(json!({"id":"checkout-example","status":"open","url":url})).unwrap()
}

fn customer(url: &str) -> CustomerSession {
    serde_json::from_value(json!({
        "id":"session-example","token":"example-session-token","customer_id":"customer-example",
        "customer_portal_url":url,
    }))
    .unwrap()
}

#[test]
fn checkout_and_portal_redirect_to_https_without_caching() {
    let url = "https://example.test/checkout?session=example";
    for response in [
        checkout(url).into_redirect_response().unwrap(),
        customer(url).into_redirect_response().unwrap(),
    ] {
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()[header::LOCATION], url);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    }
}

#[test]
fn redirects_reject_unsafe_urls() {
    for url in [
        "//example.test/",
        "http://example.test/",
        "javascript:alert(1)",
        "https:///example.test/",
        "https://user@example.test/",
        "https://example.test/\r\n",
    ] {
        assert!(matches!(
            checkout(url).into_redirect_response(),
            Err(PolarError::InvalidUrl { field: "url" })
        ));
        assert!(matches!(
            customer(url).into_redirect_response(),
            Err(PolarError::InvalidUrl {
                field: "customer_portal_url"
            })
        ));
    }
}
